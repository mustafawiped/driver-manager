//! The helper's traits over `dm-windows` and `std` (ARCHITECTURE.md 4.2, 4.3, 12.1, 18).
//! Only `main.rs` and the read-only tests below use these; the flow sees the traits.

use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use dm_core::{
    error::{PlatformError, VerifyError},
    helper_proto::{FromHelper, ToHelper},
    ids::DeviceId,
    signature::SignatureKind,
    system::UpdatePolicy,
};
use dm_windows::{
    acl::{
        self, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, SecurityFacts,
    },
    devinfo,
    dialog::{self as wdialog, ConfirmDialog},
    infparse, install,
    known::{self, DRIVE_FIXED},
    pipe::{self, MessagePipe},
    token::ParentProcess,
};
use sha2::{Digest, Sha256};

use crate::{
    datadir::DataFs,
    dialog::DialogText,
    session::{AppLink, LinkError},
    stage::{SourceFiles, StageError},
    system::{DeviceFacts, HelperSystem, InfFacts},
    validate,
};

/// `FILE_SHARE_READ`: while the helper reads or holds a file, nobody may write, rename or
/// delete it.
const FILE_SHARE_READ: u32 = 0x1;

fn is_reparse(meta: &std::fs::Metadata) -> bool {
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// The name of the app's executable, next to the helper (ARCHITECTURE.md 4.2 step 5).
pub const APP_EXE: &str = "driver-manager.exe";

/// [`HelperSystem`] over `dm-windows`.
pub struct WindowsSystem<'p> {
    parent: &'p ParentProcess,
    windir: PathBuf,
}

impl<'p> WindowsSystem<'p> {
    pub fn new(parent: &'p ParentProcess) -> Result<Self, PlatformError> {
        Ok(Self {
            parent,
            windir: known::windows_directory()?,
        })
    }
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            return Some(hex::encode(hasher.finalize()));
        }
        hasher.update(&buf[..n]);
    }
}

fn find_infs(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // `symlink_metadata` never follows a reparse point.
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if is_reparse(&meta) {
            continue;
        }
        if meta.is_dir() && depth > 0 {
            find_infs(&path, depth - 1, out);
        } else if meta.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("inf"))
        {
            out.push(path);
        }
    }
}

impl HelperSystem for WindowsSystem<'_> {
    fn update_policy(&self) -> UpdatePolicy {
        devinfo::update_policy()
    }

    fn work_root(&self) -> Result<PathBuf, String> {
        let local = self.parent.local_app_data().map_err(|e| e.to_string())?;
        Ok(local.join("DriverManager").join("work"))
    }

    fn full_source_path(&self, raw: &str) -> Result<PathBuf, String> {
        validate::source_dir_syntax(raw)?;
        // `std::path::absolute` is `GetFullPathNameW` on Windows.
        let full = std::path::absolute(raw).map_err(|e| format!("GetFullPathNameW: {e}"))?;
        let text = full.to_string_lossy();
        validate::source_dir_syntax(&text)?;
        if known::drive_type(&full) != Some(DRIVE_FIXED) {
            return Err("source_dir is not on a fixed local drive".into());
        }
        Ok(full)
    }

    fn device(&self, id: &DeviceId) -> Option<DeviceFacts> {
        devinfo::device_state(id).map(|s| DeviceFacts {
            name: s.name,
            class: s.class,
            inf_name: s.inf_name,
            provider: s.provider,
            version: s.version,
            date: s.date,
            rank: s.rank,
            problem: s.problem,
        })
    }

    fn present_devices(&self) -> Result<Vec<(DeviceId, Option<String>)>, String> {
        install::present_driver_infs().map_err(|e| e.to_string())
    }

    fn installed_signature(&self, inf_name: &str) -> SignatureKind {
        if !infparse::is_bare_file_name(inf_name) {
            return SignatureKind::Unknown;
        }
        devinfo::installed_signature(&self.windir, inf_name)
    }

    fn inf_facts(&self, inf: &Path) -> Result<InfFacts, VerifyError> {
        let header = infparse::read_inf_header(inf)?;
        Ok(InfFacts {
            provider: header.provider,
            version: header.version,
            date: header.date,
        })
    }

    fn published_copy(&self, inf: &Path) -> Option<String> {
        let size = std::fs::metadata(inf).map(|m| m.len()).ok()?;
        let digest = sha256_file(inf)?;
        let entries = std::fs::read_dir(self.windir.join("INF")).ok()?;
        entries.flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            (dm_core::device::is_third_party_inf(&name)
                && e.metadata().is_ok_and(|m| m.len() == size)
                && sha256_file(&e.path()).as_deref() == Some(digest.as_str()))
            .then_some(name)
        })
    }

    fn find_inf(&self, dir: &Path) -> Option<PathBuf> {
        let mut infs = Vec::new();
        find_infs(dir, 3, &mut infs);
        install::single_export(infs).ok()
    }

    fn confirm(&self, text: &DialogText) -> Result<bool, String> {
        wdialog::confirm(&ConfirmDialog {
            title: text.title.clone(),
            instruction: text.instruction.clone(),
            content: text.content.clone(),
            details: text.details.clone(),
            confirm_label: text.confirm_label.clone(),
        })
        .map_err(|e| e.to_string())
    }

    fn now(&self) -> String {
        time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default()
    }

    fn new_uuid(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

/// [`SourceFiles`]: sources are opened while impersonating the app's user; copies are
/// written as the helper into its own admin-only folder.
pub struct WindowsSourceFiles<'p> {
    parent: &'p ParentProcess,
}

impl<'p> WindowsSourceFiles<'p> {
    pub fn new(parent: &'p ParentProcess) -> Self {
        Self { parent }
    }
}

fn refused(rel: &Path, why: impl Into<String>) -> StageError {
    StageError::Refused {
        path: rel.display().to_string(),
        why: why.into(),
    }
}

fn open_no_follow(path: &Path, directory: bool) -> std::io::Result<File> {
    let flags = FILE_FLAG_OPEN_REPARSE_POINT
        | if directory {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            0
        };
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(flags)
        .open(path)
}

impl SourceFiles for WindowsSourceFiles<'_> {
    fn open_source(
        &self,
        source_dir: &Path,
        rel: &Path,
    ) -> Result<(Box<dyn Read>, u64), StageError> {
        let _as_user = self
            .parent
            .impersonate()
            .map_err(|e| StageError::Io(format!("cannot act as the app's user: {e}")))?;
        // No reparse point on the way down from source_dir (inclusive).
        let mut walk = source_dir.to_path_buf();
        let mut steps = vec![walk.clone()];
        for part in rel.components() {
            let Component::Normal(name) = part else {
                return Err(refused(rel, "the path is not relative"));
            };
            walk.push(name);
            steps.push(walk.clone());
        }
        for step in &steps {
            let meta = std::fs::symlink_metadata(step)
                .map_err(|e| refused(rel, format!("cannot read: {e}")))?;
            if is_reparse(&meta) {
                return Err(refused(rel, "a reparse point is on the way to the file"));
            }
        }
        let dir = open_no_follow(source_dir, true)
            .map_err(|e| refused(rel, format!("cannot open source_dir: {e}")))?;
        let file =
            open_no_follow(&walk, false).map_err(|e| refused(rel, format!("cannot open: {e}")))?;
        let meta = file.metadata().map_err(|e| refused(rel, e.to_string()))?;
        if is_reparse(&meta) || !meta.is_file() {
            return Err(refused(rel, "not a regular file"));
        }
        let dir_final = acl::final_path(&dir).map_err(|e| refused(rel, e.to_string()))?;
        let file_final = acl::final_path(&file).map_err(|e| refused(rel, e.to_string()))?;
        validate::source_dir_inside(&file_final, &dir_final)
            .map_err(|_| refused(rel, "the file resolves outside source_dir"))?;
        Ok((Box::new(file), meta.len()))
    }

    fn create_dest(&self, root: &Path, dest: &Path) -> Result<Box<dyn Write>, StageError> {
        let rel = dest
            .strip_prefix(root)
            .map_err(|_| StageError::Io("the copy is outside the staging folder".into()))?;
        let mut dir = root.to_path_buf();
        if let Some(parent) = rel.parent() {
            for part in parent.components() {
                dir.push(part);
                match std::fs::symlink_metadata(&dir) {
                    Ok(m) if m.is_dir() && !is_reparse(&m) => {}
                    Ok(_) => {
                        return Err(StageError::Io(format!(
                            "{} is not a plain folder",
                            dir.display()
                        )));
                    }
                    // Inherits the staging folder's admin-only DACL.
                    Err(_) => std::fs::create_dir(&dir)
                        .map_err(|e| StageError::Io(format!("{}: {e}", dir.display())))?,
                }
            }
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(dest)
            .map_err(|e| StageError::Io(format!("{}: {e}", rel.display())))?;
        Ok(Box::new(file))
    }

    fn remove_dest(&self, dest: &Path) {
        if let Err(e) = std::fs::remove_file(dest) {
            tracing::warn!(path = %dest.display(), error = %e, "a partial copy could not be deleted");
        }
    }

    fn lock(&self, dest: &Path) -> Result<Box<dyn std::any::Any>, StageError> {
        let file = open_no_follow(dest, false)
            .map_err(|e| StageError::Io(format!("{}: {e}", dest.display())))?;
        Ok(Box::new(file))
    }
}

/// [`DataFs`] over `dm_windows::acl` and `std`.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsDataFs;

fn first_reparse(dir: &Path) -> std::io::Result<Option<PathBuf>> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if is_reparse(&meta) {
            return Ok(Some(path));
        }
        if meta.is_dir()
            && let Some(found) = first_reparse(&path)?
        {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

impl DataFs for WindowsDataFs {
    fn facts(&self, path: &Path) -> Result<Option<SecurityFacts>, PlatformError> {
        acl::read_security(path)
    }

    fn reparse_below(&self, root: &Path) -> Result<Option<PathBuf>, PlatformError> {
        first_reparse(root).map_err(|e| acl::io_error("FindFirstFileExW", &e))
    }

    fn create_dir(&self, path: &Path, sddl: &str) -> Result<(), PlatformError> {
        acl::create_directory(path, sddl)
    }

    fn create_file(&self, path: &Path, sddl: &str) -> Result<(), PlatformError> {
        acl::create_new_file(path, sddl)
    }

    fn remove_no_follow(&self, path: &Path, facts: &SecurityFacts) -> Result<(), PlatformError> {
        let result = match (facts.reparse_point, facts.directory) {
            // A junction or directory symlink: `RemoveDirectoryW` removes the link itself
            // and never touches its target.
            (true, true) => std::fs::remove_dir(path),
            (true, false) | (false, false) => std::fs::remove_file(path),
            // std's `remove_dir_all` on Windows works through handles and never follows
            // a link inside the tree: links are removed, not traversed (Rust 1.58.1+).
            (false, true) => std::fs::remove_dir_all(path),
        };
        result.map_err(|e| acl::io_error("DeleteFileW", &e))
    }
}

/// [`AppLink`] over the client end of the app's pipe.
pub struct PipeLink(pub MessagePipe);

impl AppLink for PipeLink {
    fn send(&self, message: &FromHelper) -> Result<(), String> {
        self.0.send_json(message).map_err(|e| e.to_string())
    }

    fn receive(&self, timeout: Duration) -> Result<Option<ToHelper>, LinkError> {
        self.0.receive_json(Some(timeout)).map_err(|e| {
            if pipe::is_disconnect(&e) {
                LinkError::Closed
            } else {
                LinkError::Failed(e.to_string())
            }
        })
    }
}

/// Connects to the app's pipe and checks that its server is the `--parent-pid` process
/// and that this process is `driver-manager.exe` next to the helper (4.2 step 5).
/// `check_image` is false only for an explicitly unsafe development run.
pub fn connect(
    pipe_name: &str,
    parent: &ParentProcess,
    check_image: bool,
) -> Result<MessagePipe, String> {
    let link =
        MessagePipe::connect_client(pipe_name).map_err(|e| format!("cannot open the pipe: {e}"))?;
    let server = link.server_process_id().map_err(|e| e.to_string())?;
    if server != parent.pid() {
        return Err(format!(
            "the pipe server is process {server}, not the parent {}",
            parent.pid()
        ));
    }
    if check_image {
        let image = parent.image_path().map_err(|e| e.to_string())?;
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let expected = me.parent().ok_or("the helper has no folder")?.join(APP_EXE);
        if !image.as_os_str().eq_ignore_ascii_case(expected.as_os_str()) {
            return Err(format!(
                "the parent is {}, not {}",
                image.display(),
                expected.display()
            ));
        }
    }
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datadir::{self, Kind, State};

    /// Live, read-only: this PC's ProgramData data folder state can be read (it may be
    /// missing on a development PC, or admin-only once the MSI is installed). Nothing is
    /// created or deleted.
    #[test]
    fn the_data_folder_state_reads() {
        let program_data =
            known::known_folder(known::KnownFolder::ProgramData).expect("ProgramData");
        let layout = datadir::Layout::under(&program_data);
        match datadir::check(&WindowsDataFs, &layout.root, Kind::Dir) {
            Ok(state) => assert!(matches!(
                state,
                State::Missing | State::Safe | State::Unsafe(_)
            )),
            // Once the MSI has made the folder admin-only, an unelevated test cannot open it
            // (ERROR_ACCESS_DENIED); the helper runs elevated.
            Err(e) => assert!(e.to_string().contains("0x00000005"), "state: {e}"),
        }
        // System32 passes the same checks as an admin-only folder.
        let sys = known::system_directory().expect("system32");
        let facts = WindowsDataFs.facts(&sys).expect("facts").expect("exists");
        assert!(facts.directory && !facts.reparse_point);
    }

    /// Live, harmless (temp files only): staging reads, hashes and locks real files as
    /// this user, and refuses a junction inside the source.
    #[test]
    fn source_files_refuse_links_and_lock_copies() {
        let base = std::env::temp_dir().join(format!("dm-stage-{}", uuid::Uuid::new_v4()));
        let src = base.join("src");
        std::fs::create_dir_all(src.join("x64")).expect("src");
        std::fs::write(src.join(r"x64\a.inf"), b"[Version]").expect("inf");
        let elsewhere = base.join("elsewhere");
        std::fs::create_dir(&elsewhere).expect("elsewhere");
        std::fs::write(elsewhere.join("b.sys"), b"x").expect("b");
        // A directory junction needs no privilege (mklink /J).
        let status =
            std::process::Command::new(known::system_directory().expect("sys").join("cmd.exe"))
                .args(["/c", "mklink", "/J"])
                .arg(src.join("link"))
                .arg(&elsewhere)
                .output()
                .expect("mklink");
        assert!(status.status.success());

        let parent = ParentProcess::open(std::process::id()).expect("self");
        let files = WindowsSourceFiles::new(&parent);
        let (mut reader, len) = files
            .open_source(&src, Path::new(r"x64\a.inf"))
            .expect("open");
        let mut body = Vec::new();
        reader.read_to_end(&mut body).expect("read");
        assert_eq!((len, body.as_slice()), (9, &b"[Version]"[..]));
        drop(reader);
        assert!(matches!(
            files.open_source(&src, Path::new(r"link\b.sys")),
            Err(StageError::Refused { .. })
        ));

        let root = base.join("staging");
        std::fs::create_dir(&root).expect("root");
        let dest = root.join(r"x64\a.inf");
        let mut w = files.create_dest(&root, &dest).expect("dest");
        w.write_all(b"[Version]").expect("write");
        drop(w);
        assert!(files.create_dest(&root, &dest).is_err(), "CREATE_NEW");
        let guard = files.lock(&dest).expect("lock");
        assert!(
            OpenOptions::new().append(true).open(&dest).is_err(),
            "writers are denied"
        );
        assert!(std::fs::remove_file(&dest).is_err(), "delete is denied");
        drop(guard);

        // The junction is removed itself; its target survives.
        let link_facts = WindowsDataFs
            .facts(&src.join("link"))
            .expect("facts")
            .expect("exists");
        assert!(link_facts.reparse_point);
        WindowsDataFs
            .remove_no_follow(&src.join("link"), &link_facts)
            .expect("unlink");
        assert!(elsewhere.join("b.sys").is_file());
        std::fs::remove_dir_all(&base).expect("cleanup");
    }

    /// Live, read-only.
    #[test]
    fn system_reads_work_unelevated() {
        let parent = ParentProcess::open(std::process::id()).expect("self");
        let system = WindowsSystem::new(&parent).expect("system");
        assert!(
            system
                .work_root()
                .expect("work")
                .ends_with(r"DriverManager\work")
        );
        let windir = known::windows_directory().expect("windir");
        let machine = windir.join(r"INF\machine.inf");
        let facts = system.inf_facts(&machine);
        // In-box INFs have no CatalogFile, which staging requires; the read itself works.
        assert!(facts.is_err());
        assert!(
            !system.package_in_store(&machine),
            "machine.inf is not an oemN.inf"
        );
        assert_eq!(
            system.installed_signature("machine.inf"),
            SignatureKind::Inbox
        );
        assert_eq!(
            system.installed_signature(r"..\x.inf"),
            SignatureKind::Unknown
        );
        assert!(system.full_source_path(r"\\server\share").is_err());
        assert!(
            system
                .full_source_path(&std::env::temp_dir().to_string_lossy())
                .is_ok()
        );
        assert!(validate::is_uuid_v4(&system.new_uuid()));
        assert!(system.now().ends_with('Z'));
        let _ = system.update_policy();
    }

    /// VM only: creates `%ProgramData%\DriverManager` for real, as `--prepare-data-dir`
    /// does. Needs an elevated test process.
    #[test]
    #[ignore = "VM only: changes the system"]
    fn prepare_the_real_data_folder() {
        let program_data =
            known::known_folder(known::KnownFolder::ProgramData).expect("ProgramData");
        let layout = datadir::Layout::under(&program_data);
        datadir::prepare(&WindowsDataFs, &layout).expect("prepare");
        datadir::ensure_for_job(&WindowsDataFs, &layout).expect("checks pass afterwards");
    }
}
