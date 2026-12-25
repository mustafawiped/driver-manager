//! Schema checks of a job before anything else happens (ARCHITECTURE.md 4.3, 12.1 step 1).
//! Pure: what needs Windows (device presence, the user's `%LOCALAPPDATA%`, the full path
//! and drive type of `source_dir`) is asked through `HelperSystem` by `flow`.

use std::path::{Component, Path, PathBuf, Prefix};

use dm_core::helper_proto::{HELPER_PROTOCOL_VERSION, HelperItem, HelperJob};

/// The most items one job may carry.
pub const MAX_ITEMS: usize = 64;
/// The most files one install order may list.
pub const MAX_FILES: usize = 4096;
/// The most devices one order may name (targets plus also-affected).
pub const MAX_DEVICES: usize = 256;
/// The longest relative path accepted, in UTF-16 units, and the deepest.
pub const MAX_RELATIVE_CHARS: usize = 240;
pub const MAX_DEPTH: usize = 16;
/// The longest device instance ID (`MAX_DEVICE_ID_LEN`).
pub const MAX_DEVICE_ID_CHARS: usize = 200;
/// The longest restore point description (the API's buffer holds 256 with the NUL).
pub const MAX_DESCRIPTION_CHARS: usize = 255;

/// `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`.
pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            14 => c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}

/// 64 lowercase hex digits.
pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Names Windows reserves for devices (ARCHITECTURE.md 11.3), compared per path component
/// without extension and trailing spaces, ignoring ASCII case: `nul.txt` and `COM1.sys`
/// name devices too. The same rule as the app's extraction check
/// (`dm-pipeline/src/extract.rs`), repeated here because the helper does not trust the app.
pub fn is_reserved_dos_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or_default().trim_end();
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    let numbered = |prefix: &str| {
        upper.strip_prefix(prefix).is_some_and(|rest| {
            let mut chars = rest.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        })
    };
    numbered("COM") || numbered("LPT")
}

/// A relative path from an order: no `..`, `.`, root, drive, colon, wildcard, quote,
/// control character, empty component or reserved DOS device name
/// ([`is_reserved_dos_name`]); at most [`MAX_DEPTH`] parts and [`MAX_RELATIVE_CHARS`]
/// characters. Separators may be `\` or `/`.
pub fn relative_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.encode_utf16().count() > MAX_RELATIVE_CHARS {
        return Err("a relative path is empty or too long".into());
    }
    let mut out = PathBuf::new();
    let mut depth = 0;
    for part in raw.split(['\\', '/']) {
        let bad = part.is_empty()
            || part == "."
            || part == ".."
            || part.ends_with(['.', ' '])
            || is_reserved_dos_name(part)
            || part
                .chars()
                .any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'));
        if bad {
            return Err(format!("the relative path {raw:?} is not allowed"));
        }
        depth += 1;
        out.push(part);
    }
    if depth > MAX_DEPTH {
        return Err(format!("the relative path {raw:?} is too deep"));
    }
    Ok(out)
}

/// A device instance ID: printable, no control characters, at most 200 characters.
pub fn is_device_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_DEVICE_ID_CHARS
        && s.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

/// The raw `source_dir` string before any OS call: no UNC, device, verbatim or NT
/// prefixes (`\\`, `\\?\`, `\\.\`, `\??\`), no control characters, and a drive letter.
pub fn source_dir_syntax(raw: &str) -> Result<(), String> {
    if raw.starts_with(r"\\") || raw.starts_with(r"\??\") || raw.starts_with("//") {
        return Err("source_dir must be a local drive path".into());
    }
    if raw.chars().any(char::is_control) || raw.len() > 1024 {
        return Err("source_dir has control characters or is too long".into());
    }
    match Path::new(raw).components().next() {
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)) => Ok(()),
        _ => Err("source_dir must start with a drive letter".into()),
    }
}

/// After `GetFullPathNameW`: `full` must lie strictly inside `<work_root>\<job folder>\`
/// (12.1 step 1), compared by component, ignoring ASCII case.
pub fn source_dir_inside(full: &Path, work_root: &Path) -> Result<(), String> {
    let parts = |p: &Path| -> Option<Vec<String>> {
        p.components()
            .map(|c| match c {
                Component::Prefix(x) => Some(x.as_os_str().to_string_lossy().to_ascii_lowercase()),
                Component::RootDir => Some(String::from("\\")),
                Component::Normal(n) => Some(n.to_string_lossy().to_ascii_lowercase()),
                _ => None,
            })
            .collect()
    };
    let (Some(full), Some(root)) = (parts(full), parts(work_root)) else {
        return Err("source_dir is not a plain absolute path".into());
    };
    if full.len() > root.len() && full[..root.len()] == root[..] {
        Ok(())
    } else {
        Err(r"source_dir is not inside %LOCALAPPDATA%\DriverManager\work\<job>".into())
    }
}

/// Every schema check that needs no OS call. Any failure rejects the whole job.
pub fn check_job(job: &HelperJob) -> Result<(), String> {
    if job.protocol != HELPER_PROTOCOL_VERSION {
        return Err(format!(
            "the job uses protocol {}, the helper {HELPER_PROTOCOL_VERSION}",
            job.protocol
        ));
    }
    if !is_uuid_v4(&job.job_id.0) {
        return Err("the job ID is not a lowercase UUID v4".into());
    }
    if job.items.is_empty() || job.items.len() > MAX_ITEMS {
        return Err("the job has no items or too many".into());
    }
    if job.restore_point_description.chars().count() > MAX_DESCRIPTION_CHARS
        || job.restore_point_description.chars().any(char::is_control)
    {
        return Err("the restore point description is too long or has control characters".into());
    }
    for item in &job.items {
        check_item(item)?;
    }
    Ok(())
}

fn check_devices<'a>(
    devices: impl Iterator<Item = &'a dm_core::ids::DeviceId>,
) -> Result<usize, String> {
    let mut n = 0;
    for d in devices {
        if !is_device_id(&d.0) {
            return Err("a device ID is not valid".into());
        }
        n += 1;
    }
    if n > MAX_DEVICES {
        return Err("an order names too many devices".into());
    }
    Ok(n)
}

/// A bare INF file name, as Windows reports a device's driver. Only compared with the
/// helper's own read, but refused early when it could be anything else.
fn check_inf_name(name: &str) -> Result<(), String> {
    let rel = relative_path(name)?;
    if rel.components().count() != 1
        || !rel
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("inf"))
    {
        return Err("an order's INF name is not a bare .inf file name".into());
    }
    Ok(())
}

fn check_item(item: &HelperItem) -> Result<(), String> {
    match item {
        HelperItem::Install(o) => {
            source_dir_syntax(&o.source_dir)?;
            let inf = relative_path(&o.inf)?;
            if !inf
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("inf"))
            {
                return Err("the INF path does not name an .inf file".into());
            }
            if o.files.is_empty() || o.files.len() > MAX_FILES {
                return Err("an install order lists no files or too many".into());
            }
            let mut seen: Vec<String> = Vec::with_capacity(o.files.len());
            for f in &o.files {
                let rel = relative_path(&f.path)?;
                if !is_sha256_hex(&f.sha256) {
                    return Err(format!(
                        "the digest of {} is not lowercase SHA-256 hex",
                        f.path
                    ));
                }
                let key = rel.to_string_lossy().to_lowercase();
                if seen.contains(&key) {
                    return Err(format!("{} is listed twice", f.path));
                }
                seen.push(key);
            }
            if !seen.contains(&inf.to_string_lossy().to_lowercase()) {
                return Err("the INF is not among the listed files".into());
            }
            if !is_sha256_hex(&o.package_sha256) {
                return Err("the package digest is not lowercase SHA-256 hex".into());
            }
            if check_devices(o.devices.iter())? == 0 {
                return Err("an install order names no device".into());
            }
            check_devices(o.devices.iter().chain(&o.also_affected))?;
        }
        HelperItem::Rollback(o) => {
            if !is_uuid_v4(&o.history_id.0) {
                return Err("a history ID is not a lowercase UUID v4".into());
            }
            check_devices(std::iter::once(&o.device).chain(&o.also_affected))?;
        }
        HelperItem::VendorInstall(o) => {
            source_dir_syntax(&o.source_dir)?;
            relative_path(&o.file.path)?;
            if !is_sha256_hex(&o.file.sha256) || !is_sha256_hex(&o.package_sha256) {
                return Err("a vendor installer digest is not lowercase SHA-256 hex".into());
            }
            check_devices(o.devices.iter())?;
        }
        HelperItem::DeleteBackup(o) => {
            if !is_uuid_v4(&o.history_id.0) {
                return Err("a history ID is not a lowercase UUID v4".into());
            }
        }
        HelperItem::Remove(o) => {
            check_inf_name(&o.inf_name)?;
            check_devices(std::iter::once(&o.device).chain(&o.also_affected))?;
        }
        HelperItem::Reinstall(o) => {
            check_inf_name(&o.inf_name)?;
            check_devices(std::iter::once(&o.device))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use dm_core::{
        helper_proto::{
            DeleteBackupOrder, FileDigest, InstallOrder, ReinstallOrder, RemoveOrder, RollbackOrder,
        },
        ids::{CandidateId, DeviceId, HistoryId, JobId, SourceId},
        version::{DriverDate, DriverVersion},
    };

    use super::*;

    pub(crate) const UUID: &str = "0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10";

    fn install() -> InstallOrder {
        InstallOrder {
            candidate_id: CandidateId("c".into()),
            source_dir: r"C:\Users\u\AppData\Local\DriverManager\work\j\pkg".into(),
            inf: r"x64\a.inf".into(),
            files: vec![
                FileDigest {
                    path: r"x64\a.inf".into(),
                    sha256: "a".repeat(64),
                },
                FileDigest {
                    path: r"x64\a.cat".into(),
                    sha256: "b".repeat(64),
                },
            ],
            devices: vec![DeviceId(r"PCI\VEN_1&DEV_2\3".into())],
            also_affected: vec![],
            acknowledged_risks: vec![],
            expected_version: DriverVersion([1, 0, 0, 0]),
            expected_date: DriverDate::new(2024, 1, 2).expect("date"),
            source: SourceId::DriverStore,
            package_sha256: "c".repeat(64),
        }
    }

    fn job(items: Vec<HelperItem>) -> HelperJob {
        HelperJob {
            protocol: HELPER_PROTOCOL_VERSION,
            job_id: JobId(UUID.into()),
            restore_point_description: "Driver Manager".into(),
            language: dm_core::lang::Language::Tr,
            proceed_without_restore_point: false,
            items,
        }
    }

    #[test]
    fn ids_and_digests() {
        assert!(is_uuid_v4(UUID));
        assert!(!is_uuid_v4(&UUID.to_uppercase()));
        assert!(!is_uuid_v4("0b0e7a8e-6c2f-5c39-8d1a-3f5e2b7c9d10"));
        assert!(is_sha256_hex(&"0f".repeat(32)));
        assert!(!is_sha256_hex(&"0F".repeat(32)));
        assert!(is_device_id(r"USB\VID_1&PID_2\5&1A2B&0&1"));
        assert!(!is_device_id("a\u{0}b"));
    }

    #[test]
    fn relative_paths_are_strict() {
        assert_eq!(relative_path(r"x64\a.sys"), Ok(PathBuf::from(r"x64\a.sys")));
        assert_eq!(relative_path("x64/a.sys"), Ok(PathBuf::from(r"x64\a.sys")));
        for bad in [
            "", r"..\a", r"a\..\b", r"\a", r"C:\a", "C:a", r"a\\b", r"a\.\b", "a\u{7}", "a*",
            "con.", "a ", "a:stream",
        ] {
            assert!(relative_path(bad).is_err(), "{bad:?}");
        }
        assert!(relative_path("a\\".repeat(17).trim_end_matches('\\')).is_err());
    }

    #[test]
    fn reserved_dos_names_are_refused_in_every_component() {
        for bad in [
            "CON",
            "con",
            "nul.txt",
            "NUL.inf",
            r"x64\aux.inf",
            "x64/Aux.cat",
            r"prn\a.inf",
            "com1.sys",
            "COM9",
            "lpt1",
            r"x64\LPT9.cat",
            "con .txt",
            "COM\u{b9}.sys",
            "conin$",
            "CLOCK$.dll",
        ] {
            assert!(relative_path(bad).is_err(), "{bad:?}");
        }
        for good in [
            "console.dll",
            r"x64\Console.inf",
            "com10.sys",
            "lpt.inf",
            "comx.sys",
            "nul_driver.sys",
            "a.con",
            r"auxiliary\a.inf",
        ] {
            assert!(relative_path(good).is_ok(), "{good:?}");
        }
        // The whole job is rejected for a reserved name in any listed file.
        let mut bad = install();
        bad.files[1].path = r"x64\nul.cat".into();
        assert!(check_job(&job(vec![HelperItem::Install(bad)])).is_err());
    }

    #[test]
    fn source_dirs_must_be_local_and_inside_the_work_folder() {
        assert!(source_dir_syntax(r"C:\Users\u\AppData\Local\DriverManager\work\j").is_ok());
        for bad in [
            r"\\server\share\x",
            r"\\?\C:\x",
            r"\\.\C:\x",
            r"\??\C:\x",
            "relative",
            r"\x",
            "//server/x",
        ] {
            assert!(source_dir_syntax(bad).is_err(), "{bad}");
        }
        let root = Path::new(r"C:\Users\u\AppData\Local\DriverManager\work");
        assert!(
            source_dir_inside(
                Path::new(r"c:\users\U\appdata\local\drivermanager\WORK\job1\pkg"),
                root
            )
            .is_ok()
        );
        assert!(
            source_dir_inside(
                Path::new(r"C:\Users\u\AppData\Local\DriverManager\work"),
                root
            )
            .is_err()
        );
        assert!(
            source_dir_inside(
                Path::new(r"C:\Users\u\AppData\Local\DriverManager\workx\j"),
                root
            )
            .is_err()
        );
        assert!(
            source_dir_inside(
                Path::new(r"C:\Users\u\AppData\Local\DriverManager\cache\j"),
                root
            )
            .is_err()
        );
    }

    #[test]
    fn jobs_are_checked_item_by_item() {
        assert_eq!(
            check_job(&job(vec![HelperItem::Install(install())])),
            Ok(())
        );
        assert_eq!(
            check_job(&job(vec![
                HelperItem::Rollback(RollbackOrder {
                    history_id: HistoryId(UUID.into()),
                    device: DeviceId("ROOT\\X\\0000".into()),
                    also_affected: vec![],
                    acknowledged_risks: vec![],
                }),
                HelperItem::DeleteBackup(DeleteBackupOrder {
                    history_id: HistoryId(UUID.into())
                }),
            ])),
            Ok(())
        );
        let mut wrong_protocol = job(vec![HelperItem::Install(install())]);
        wrong_protocol.protocol += 1;
        assert!(check_job(&wrong_protocol).is_err());
        assert!(check_job(&job(vec![])).is_err());
        let mut bad = install();
        bad.inf = r"x64\b.inf".into();
        assert!(
            check_job(&job(vec![HelperItem::Install(bad)])).is_err(),
            "INF not listed"
        );
        let mut bad = install();
        bad.files.push(bad.files[0].clone());
        assert!(
            check_job(&job(vec![HelperItem::Install(bad)])).is_err(),
            "duplicate"
        );
        let mut bad = install();
        bad.devices.clear();
        assert!(
            check_job(&job(vec![HelperItem::Install(bad)])).is_err(),
            "no device"
        );
        let mut bad = install();
        bad.source_dir = r"\\server\share".into();
        assert!(
            check_job(&job(vec![HelperItem::Install(bad)])).is_err(),
            "UNC"
        );
        let mut bad = install();
        bad.files[1].path = r"..\x.cat".into();
        assert!(
            check_job(&job(vec![HelperItem::Install(bad)])).is_err(),
            "escape"
        );
        let bad_history = HelperItem::DeleteBackup(DeleteBackupOrder {
            history_id: HistoryId("x".into()),
        });
        assert!(check_job(&job(vec![bad_history])).is_err());
        for (name, ok) in [
            ("oem3.inf", true),
            ("machine.inf", true),
            (r"x\oem3.inf", false),
            (r"..\oem3.inf", false),
            ("oem3.sys", false),
            ("", false),
        ] {
            let device = DeviceId("ROOT\\X\\0000".into());
            let remove = HelperItem::Remove(RemoveOrder {
                device: device.clone(),
                inf_name: name.into(),
                also_affected: vec![],
                acknowledged_risks: vec![],
            });
            let reinstall = HelperItem::Reinstall(ReinstallOrder {
                device,
                inf_name: name.into(),
                acknowledged_risks: vec![],
            });
            assert_eq!(check_job(&job(vec![remove])).is_ok(), ok, "{name:?}");
            assert_eq!(check_job(&job(vec![reinstall])).is_ok(), ok, "{name:?}");
        }
    }
}
