//! `%ProgramData%\DriverManager` (ARCHITECTURE.md 4.3, 18): its layout, the security each
//! object must have, and what to do when it does not.
//!
//! | Object | Kind | DACL (protected; owner Administrators) |
//! | --- | --- | --- |
//! | root | folder | SYSTEM, Administrators: full |
//! | `staging`, `vendor`, `backups`, `logs` | folder | SYSTEM, Administrators: full |
//! | `logs\helper` | folder | SYSTEM, Administrators: full; Users: read |
//! | `history.jsonl` | file | SYSTEM, Administrators: full; Users: read |
//!
//! Every object passes when it is no reparse point, is owned by SYSTEM or Administrators,
//! and no ACE gives anyone else a right to change it (`dm_windows::acl::admin_only`).
//! The decisions are pure ([`prepare_action`], [`job_action`]); [`DataFs`] does the file
//! system work, so the orchestration is tested with a fake.
//!
//! - `--prepare-data-dir` (MSI): a root that fails, a child that fails, or a reparse point
//!   anywhere below the root, and the whole folder is deleted without following reparse
//!   points (a junction is removed itself, never its target), then recreated.
//! - A job: a root or child that fails stops the helper (`HelperFailed`, exit code 4); a
//!   missing one is created with its DACL, then checked again.

use std::path::{Path, PathBuf};

use dm_core::error::PlatformError;
use dm_windows::acl::{self, SID_ADMINISTRATORS, SID_SYSTEM, SecurityFacts};

/// Admin-only folders: SYSTEM and Administrators, inherited by everything inside.
pub const ADMIN_DIR_SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";
/// `logs\helper`: also readable by Users, so the app can show helper logs.
pub const USERS_READ_DIR_SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FR;;;BU)";
/// `history.jsonl`: also readable by Users, so the app can show history.
pub const USERS_READ_FILE_SDDL: &str = "O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;BU)";

/// Whether an object is a folder or a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
}

/// One fixed object below the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Child {
    pub rel: &'static str,
    pub kind: Kind,
    pub sddl: &'static str,
}

/// The fixed children, parents before their children.
pub const CHILDREN: [Child; 6] = [
    Child {
        rel: "staging",
        kind: Kind::Dir,
        sddl: ADMIN_DIR_SDDL,
    },
    Child {
        rel: "vendor",
        kind: Kind::Dir,
        sddl: ADMIN_DIR_SDDL,
    },
    Child {
        rel: "backups",
        kind: Kind::Dir,
        sddl: ADMIN_DIR_SDDL,
    },
    Child {
        rel: "logs",
        kind: Kind::Dir,
        sddl: ADMIN_DIR_SDDL,
    },
    Child {
        rel: r"logs\helper",
        kind: Kind::Dir,
        sddl: USERS_READ_DIR_SDDL,
    },
    Child {
        rel: "history.jsonl",
        kind: Kind::File,
        sddl: USERS_READ_FILE_SDDL,
    },
];

/// The paths of the data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    /// `<ProgramData>\DriverManager`.
    pub fn under(program_data: &Path) -> Self {
        Self {
            root: program_data.join("DriverManager"),
        }
    }
    pub fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }
    /// `backups\<history-id>`; the caller passes an ID the helper validated or made.
    pub fn backup(&self, history_id: &str) -> PathBuf {
        self.backups().join(history_id)
    }
    pub fn helper_logs(&self) -> PathBuf {
        self.root.join(r"logs\helper")
    }
    pub fn history(&self) -> PathBuf {
        self.root.join("history.jsonl")
    }
}

/// What the checks say about one object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Missing,
    Safe,
    Unsafe(String),
}

/// Pure. The state of an object from its security facts (`None`: nothing there).
pub fn assess(facts: Option<&SecurityFacts>, kind: Kind) -> State {
    let Some(facts) = facts else {
        return State::Missing;
    };
    let admins = [SID_SYSTEM, SID_ADMINISTRATORS];
    if let Err(why) = acl::admin_only(facts, &admins, &admins) {
        return State::Unsafe(why.to_string());
    }
    match (kind, facts.directory) {
        (Kind::Dir, true) | (Kind::File, false) => State::Safe,
        (Kind::Dir, false) => State::Unsafe("it is a file, not a folder".into()),
        (Kind::File, true) => State::Unsafe("it is a folder, not a file".into()),
    }
}

/// What `--prepare-data-dir` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareAction {
    /// No folder yet: create the root and every child.
    Create,
    /// The folder passes: create the children that are missing.
    Fill,
    /// The folder fails: delete it without following reparse points, then create it.
    DeleteAndRecreate(String),
}

/// Pure. `children` are in [`CHILDREN`] order; `reparse_below` names a reparse point found
/// anywhere under the root.
pub fn prepare_action(
    root: &State,
    children: &[State],
    reparse_below: Option<&Path>,
) -> PrepareAction {
    match root {
        State::Missing => return PrepareAction::Create,
        State::Unsafe(why) => {
            return PrepareAction::DeleteAndRecreate(format!("the folder: {why}"));
        }
        State::Safe => {}
    }
    for (child, state) in CHILDREN.iter().zip(children) {
        if let State::Unsafe(why) = state {
            return PrepareAction::DeleteAndRecreate(format!("{}: {why}", child.rel));
        }
    }
    if let Some(path) = reparse_below {
        return PrepareAction::DeleteAndRecreate(format!("{} is a reparse point", path.display()));
    }
    PrepareAction::Fill
}

/// Pure. For a job: which children to create, or why the helper must stop. A missing root
/// is created like a missing child.
pub fn job_action(root: &State, children: &[State]) -> Result<Vec<Child>, String> {
    if let State::Unsafe(why) = root {
        return Err(format!(
            "{why}; reinstall Driver Manager to repair the folder"
        ));
    }
    let mut create = Vec::new();
    for (child, state) in CHILDREN.iter().zip(children) {
        match state {
            State::Unsafe(why) => {
                return Err(format!(
                    "{}: {why}; reinstall Driver Manager to repair the folder",
                    child.rel
                ));
            }
            State::Missing => create.push(*child),
            State::Safe => {}
        }
    }
    Ok(create)
}

/// The file system work, so the orchestration can be tested with a fake.
pub trait DataFs {
    /// Attributes, owner and DACL, without following a reparse point; `None` if absent.
    fn facts(&self, path: &Path) -> Result<Option<SecurityFacts>, PlatformError>;
    /// The first reparse point under `root` (not following any), if one exists.
    fn reparse_below(&self, root: &Path) -> Result<Option<PathBuf>, PlatformError>;
    fn create_dir(&self, path: &Path, sddl: &str) -> Result<(), PlatformError>;
    fn create_file(&self, path: &Path, sddl: &str) -> Result<(), PlatformError>;
    /// Deletes `path` without following reparse points: a reparse point is removed
    /// itself; a real folder is removed with everything in it.
    fn remove_no_follow(&self, path: &Path, facts: &SecurityFacts) -> Result<(), PlatformError>;
}

fn state_of(fs: &dyn DataFs, path: &Path, kind: Kind) -> Result<State, String> {
    let facts = fs
        .facts(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(assess(facts.as_ref(), kind))
}

fn create(fs: &dyn DataFs, path: &Path, kind: Kind, sddl: &str) -> Result<(), String> {
    match kind {
        Kind::Dir => fs.create_dir(path, sddl),
        Kind::File => fs.create_file(path, sddl),
    }
    .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    match state_of(fs, path, kind)? {
        State::Safe => Ok(()),
        State::Missing => Err(format!("{} vanished after it was created", path.display())),
        State::Unsafe(why) => Err(format!("{} was created but {why}", path.display())),
    }
}

fn create_all(
    fs: &dyn DataFs,
    layout: &Layout,
    root_too: bool,
    children: &[Child],
) -> Result<(), String> {
    if root_too {
        create(fs, &layout.root, Kind::Dir, ADMIN_DIR_SDDL)?;
    }
    for child in children {
        create(fs, &layout.root.join(child.rel), child.kind, child.sddl)?;
    }
    Ok(())
}

fn states(fs: &dyn DataFs, layout: &Layout) -> Result<(State, Vec<State>), String> {
    let root = state_of(fs, &layout.root, Kind::Dir)?;
    let mut children = Vec::with_capacity(CHILDREN.len());
    for child in &CHILDREN {
        // Children of a missing or failing root are not looked at.
        children.push(if root == State::Safe {
            state_of(fs, &layout.root.join(child.rel), child.kind)?
        } else {
            State::Missing
        });
    }
    Ok((root, children))
}

/// `--prepare-data-dir`: makes the folder pass, deleting and recreating it if needed.
/// Returns what it did, for the log.
pub fn prepare(fs: &dyn DataFs, layout: &Layout) -> Result<PrepareAction, String> {
    let (root, children) = states(fs, layout)?;
    let reparse = if root == State::Safe {
        fs.reparse_below(&layout.root).map_err(|e| e.to_string())?
    } else {
        None
    };
    let action = prepare_action(&root, &children, reparse.as_deref());
    match &action {
        PrepareAction::Create => create_all(fs, layout, true, &CHILDREN)?,
        PrepareAction::Fill => {
            let missing: Vec<Child> = CHILDREN
                .iter()
                .zip(&children)
                .filter(|(_, s)| **s == State::Missing)
                .map(|(c, _)| *c)
                .collect();
            create_all(fs, layout, false, &missing)?;
        }
        PrepareAction::DeleteAndRecreate(_) => {
            let facts = fs
                .facts(&layout.root)
                .map_err(|e| e.to_string())?
                .ok_or("the folder vanished before it could be deleted")?;
            fs.remove_no_follow(&layout.root, &facts)
                .map_err(|e| format!("cannot delete {}: {e}", layout.root.display()))?;
            create_all(fs, layout, true, &CHILDREN)?;
        }
    }
    Ok(action)
}

/// Before a job: every fixed object must pass; missing ones are created.
pub fn ensure_for_job(fs: &dyn DataFs, layout: &Layout) -> Result<(), String> {
    let (root, children) = states(fs, layout)?;
    let create = job_action(&root, &children)?;
    create_all(fs, layout, root == State::Missing, &create)
}

/// Checks one object the helper is about to open (a fixed child or `backups\<id>`).
pub fn check(fs: &dyn DataFs, path: &Path, kind: Kind) -> Result<State, String> {
    state_of(fs, path, kind)
}

/// Creates an admin-only folder of the helper's own naming (`staging\<uuid>`,
/// `staging\<uuid>\<index>`, `backups\<history-id>`) and checks it.
pub fn create_private_dir(fs: &dyn DataFs, path: &Path) -> Result<(), String> {
    create(fs, path, Kind::Dir, ADMIN_DIR_SDDL)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{cell::RefCell, collections::BTreeMap};

    use dm_windows::acl::AceFact;

    use super::*;

    pub(crate) fn safe(directory: bool) -> SecurityFacts {
        SecurityFacts {
            reparse_point: false,
            directory,
            owner: Some(SID_ADMINISTRATORS.into()),
            dacl: Some(vec![
                AceFact {
                    deny: false,
                    sid: Some(SID_SYSTEM.into()),
                    mask: 0x001F_01FF,
                    inherit_only: false,
                },
                AceFact {
                    deny: false,
                    sid: Some(SID_ADMINISTRATORS.into()),
                    mask: 0x001F_01FF,
                    inherit_only: false,
                },
                AceFact {
                    deny: false,
                    sid: Some("S-1-5-32-545".into()),
                    mask: 0x0012_0089,
                    inherit_only: false,
                },
            ]),
        }
    }

    /// An in-memory file system: path → facts. Creation gives safe facts.
    #[derive(Default)]
    pub(crate) struct FakeFs {
        pub objects: RefCell<BTreeMap<PathBuf, SecurityFacts>>,
        pub log: RefCell<Vec<String>>,
    }

    impl DataFs for FakeFs {
        fn facts(&self, path: &Path) -> Result<Option<SecurityFacts>, PlatformError> {
            Ok(self.objects.borrow().get(path).cloned())
        }
        fn reparse_below(&self, root: &Path) -> Result<Option<PathBuf>, PlatformError> {
            Ok(self
                .objects
                .borrow()
                .iter()
                .find(|(p, f)| p.starts_with(root) && p.as_path() != root && f.reparse_point)
                .map(|(p, _)| p.clone()))
        }
        fn create_dir(&self, path: &Path, sddl: &str) -> Result<(), PlatformError> {
            self.log
                .borrow_mut()
                .push(format!("mkdir {} {sddl}", path.display()));
            self.objects
                .borrow_mut()
                .insert(path.to_path_buf(), safe(true));
            Ok(())
        }
        fn create_file(&self, path: &Path, sddl: &str) -> Result<(), PlatformError> {
            self.log
                .borrow_mut()
                .push(format!("create {} {sddl}", path.display()));
            self.objects
                .borrow_mut()
                .insert(path.to_path_buf(), safe(false));
            Ok(())
        }
        fn remove_no_follow(
            &self,
            path: &Path,
            facts: &SecurityFacts,
        ) -> Result<(), PlatformError> {
            self.log.borrow_mut().push(format!(
                "remove {} reparse={}",
                path.display(),
                facts.reparse_point
            ));
            self.objects
                .borrow_mut()
                .retain(|p, _| !p.starts_with(path));
            Ok(())
        }
    }

    fn layout() -> Layout {
        Layout::under(Path::new(r"C:\ProgramData"))
    }

    fn full(fs: &FakeFs) {
        let l = layout();
        fs.objects.borrow_mut().insert(l.root.clone(), safe(true));
        for c in &CHILDREN {
            fs.objects
                .borrow_mut()
                .insert(l.root.join(c.rel), safe(c.kind == Kind::Dir));
        }
    }

    #[test]
    fn states_come_from_the_facts() {
        assert_eq!(assess(None, Kind::Dir), State::Missing);
        assert_eq!(assess(Some(&safe(true)), Kind::Dir), State::Safe);
        assert!(matches!(
            assess(Some(&safe(true)), Kind::File),
            State::Unsafe(_)
        ));
        let mut junction = safe(true);
        junction.reparse_point = true;
        assert!(matches!(
            assess(Some(&junction), Kind::Dir),
            State::Unsafe(_)
        ));
        let mut user_owned = safe(true);
        user_owned.owner = Some("S-1-5-21-1-2-3-1001".into());
        assert!(matches!(
            assess(Some(&user_owned), Kind::Dir),
            State::Unsafe(_)
        ));
        let mut writable = safe(true);
        writable.dacl.as_mut().expect("dacl").push(AceFact {
            deny: false,
            sid: Some("S-1-5-11".into()),
            mask: 0x4,
            inherit_only: false,
        });
        assert!(matches!(
            assess(Some(&writable), Kind::Dir),
            State::Unsafe(_)
        ));
    }

    #[test]
    fn prepare_decisions() {
        let ok = vec![State::Safe; CHILDREN.len()];
        assert_eq!(
            prepare_action(&State::Missing, &ok, None),
            PrepareAction::Create
        );
        assert_eq!(prepare_action(&State::Safe, &ok, None), PrepareAction::Fill);
        let mut missing = ok.clone();
        missing[2] = State::Missing;
        assert_eq!(
            prepare_action(&State::Safe, &missing, None),
            PrepareAction::Fill
        );
        assert!(matches!(
            prepare_action(&State::Unsafe("x".into()), &ok, None),
            PrepareAction::DeleteAndRecreate(_)
        ));
        let mut bad_child = ok.clone();
        bad_child[5] = State::Unsafe("x".into());
        assert!(matches!(
            prepare_action(&State::Safe, &bad_child, None),
            PrepareAction::DeleteAndRecreate(_)
        ));
        assert!(matches!(
            prepare_action(
                &State::Safe,
                &ok,
                Some(Path::new(r"C:\ProgramData\DriverManager\staging\x"))
            ),
            PrepareAction::DeleteAndRecreate(_)
        ));
    }

    #[test]
    fn job_decisions() {
        let ok = vec![State::Safe; CHILDREN.len()];
        assert_eq!(job_action(&State::Safe, &ok), Ok(vec![]));
        assert_eq!(
            job_action(&State::Missing, &vec![State::Missing; 6]).map(|c| c.len()),
            Ok(6)
        );
        let mut missing = ok.clone();
        missing[4] = State::Missing;
        assert_eq!(job_action(&State::Safe, &missing), Ok(vec![CHILDREN[4]]));
        assert!(job_action(&State::Unsafe("x".into()), &ok).is_err());
        let mut bad = ok.clone();
        bad[0] = State::Unsafe("x".into());
        assert!(job_action(&State::Safe, &bad).is_err());
    }

    #[test]
    fn prepare_creates_fills_and_replaces() {
        // Nothing there: everything is created with its own DACL.
        let fs = FakeFs::default();
        assert_eq!(prepare(&fs, &layout()), Ok(PrepareAction::Create));
        let log = fs.log.borrow().join("\n");
        assert!(log.contains(&format!(
            r"mkdir C:\ProgramData\DriverManager {ADMIN_DIR_SDDL}"
        )));
        assert!(log.contains(&format!(
            r"mkdir C:\ProgramData\DriverManager\logs\helper {USERS_READ_DIR_SDDL}"
        )));
        assert!(log.contains(&format!(
            r"create C:\ProgramData\DriverManager\history.jsonl {USERS_READ_FILE_SDDL}"
        )));
        assert!(log.contains(&format!(
            r"mkdir C:\ProgramData\DriverManager\staging {ADMIN_DIR_SDDL}"
        )));

        // A planted junction for the root: removed itself, then recreated.
        let fs = FakeFs::default();
        let mut junction = safe(true);
        junction.reparse_point = true;
        fs.objects.borrow_mut().insert(layout().root, junction);
        assert!(matches!(
            prepare(&fs, &layout()),
            Ok(PrepareAction::DeleteAndRecreate(_))
        ));
        assert!(
            fs.log.borrow()[0].contains("remove") && fs.log.borrow()[0].contains("reparse=true")
        );
        assert_eq!(ensure_for_job(&fs, &layout()), Ok(()));

        // A safe folder with a junction deep inside is replaced too.
        let fs = FakeFs::default();
        full(&fs);
        let mut link = safe(true);
        link.reparse_point = true;
        fs.objects
            .borrow_mut()
            .insert(layout().staging().join("x"), link);
        assert!(matches!(
            prepare(&fs, &layout()),
            Ok(PrepareAction::DeleteAndRecreate(_))
        ));
        assert!(
            !fs.objects
                .borrow()
                .contains_key(&layout().staging().join("x"))
        );

        // A safe folder missing one child is filled.
        let fs = FakeFs::default();
        full(&fs);
        fs.objects.borrow_mut().remove(&layout().history());
        assert_eq!(prepare(&fs, &layout()), Ok(PrepareAction::Fill));
        assert!(fs.objects.borrow().contains_key(&layout().history()));
    }

    #[test]
    fn jobs_refuse_a_failing_folder_and_fill_missing_children() {
        let fs = FakeFs::default();
        full(&fs);
        fs.objects.borrow_mut().remove(&layout().helper_logs());
        assert_eq!(ensure_for_job(&fs, &layout()), Ok(()));
        assert!(fs.objects.borrow().contains_key(&layout().helper_logs()));
        let mut loose = safe(true);
        loose.owner = Some("S-1-5-21-9".into());
        fs.objects.borrow_mut().insert(layout().backups(), loose);
        assert!(ensure_for_job(&fs, &layout()).is_err());
        // Nothing was deleted in job mode.
        assert!(fs.log.borrow().iter().all(|l| !l.starts_with("remove")));
    }
}
