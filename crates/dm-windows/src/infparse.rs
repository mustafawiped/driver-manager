//! Reads what the install path needs from a driver package's INF (ARCHITECTURE.md 11.2
//! step 6): the `[Version]` header and the files listed in `[SourceDisksFiles]` and
//! `[SourceDisksFiles.amd64]`, placed by `[SourceDisksNames]` /
//! `[SourceDisksNames.amd64]`. SetupAPI parses the INF (`SetupOpenInfFileW`,
//! `INF_STYLE_WIN4`), so string substitution and line continuation follow Windows' own
//! rules. Every relative path is checked by the pure [`clean_relative`] before use.

use std::{
    ffi::c_void,
    path::{Path, PathBuf},
};

use dm_core::{
    error::{PlatformError, VerifyError},
    version::{DriverDate, DriverVersion},
};
use windows::{
    Win32::Devices::DeviceAndDriverInstallation::{
        INF_STYLE_WIN4, INFCONTEXT, SetupCloseInfFile, SetupFindFirstLineW, SetupFindNextLine,
        SetupGetStringFieldW, SetupOpenInfFileW,
    },
    core::PCWSTR,
};

use crate::wide::{from_wide, path_to_wide, to_wide};

/// INF files larger than this are refused before SetupAPI parses them.
pub const MAX_INF_BYTES: u64 = 16 << 20;
/// Packages listing more files than this are refused (ARCHITECTURE.md 4.3 caps).
pub const MAX_PACKAGE_FILES: usize = 4096;

/// Classes the app never installs (ARCHITECTURE.md 11.2 step 6): firmware capsules,
/// extension INFs and software components change more than the device they name.
const FORBIDDEN_CLASSES: [&str; 3] = ["Firmware", "Extension", "SoftwareComponent"];

/// The `[Version]` section of an INF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfHeader {
    pub class: Option<String>,
    pub provider: Option<String>,
    pub version: DriverVersion,
    pub date: DriverDate,
    /// The catalog file name for this platform: `CatalogFile.ntamd64` when present, else
    /// `CatalogFile`. A bare file name in the INF's directory.
    pub catalog: String,
}

/// Opens INFs with SetupAPI and closes them on drop.
struct Inf(*mut c_void);

impl Drop for Inf {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a handle from SetupOpenInfFileW that nothing else closes.
        unsafe { SetupCloseInfFile(self.0) };
    }
}

/// `INVALID_HANDLE_VALUE` as SetupOpenInfFileW returns it.
const INVALID: *mut c_void = -1isize as *mut c_void;

fn malformed(inf: &Path, what: impl std::fmt::Display) -> VerifyError {
    VerifyError::Malformed(format!(
        "{}: {what}",
        inf.file_name().unwrap_or_default().to_string_lossy()
    ))
}

impl Inf {
    fn open(path: &Path) -> Result<Self, VerifyError> {
        let size = std::fs::metadata(path)
            .map_err(|e| VerifyError::Platform(crate::acl::io_error("GetFileAttributesExW", &e)))?
            .len();
        if size > MAX_INF_BYTES {
            return Err(malformed(path, "the INF is too large"));
        }
        let wide = path_to_wide(path);
        let mut error_line = 0u32;
        // SAFETY: `wide` is NUL-terminated and outlives the call; no class filter;
        // `error_line` is a valid out pointer.
        let handle = unsafe {
            SetupOpenInfFileW(
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                INF_STYLE_WIN4,
                Some(&mut error_line),
            )
        };
        if handle == INVALID || handle.is_null() {
            let e = windows::core::Error::from_thread();
            return Err(VerifyError::Platform(PlatformError {
                api: "SetupOpenInfFileW",
                code: crate::drvlist::win32_code(&e),
                message: format!("cannot parse the INF (line {error_line})"),
            }));
        }
        Ok(Self(handle))
    }

    /// Every line of `section` as its string fields (field 0 is the key).
    fn lines(&self, section: &str) -> Vec<Vec<String>> {
        let section = to_wide(section);
        let mut ctx = INFCONTEXT::default();
        let mut out = Vec::new();
        // SAFETY: the handle is open; `section` is NUL-terminated; a null key means the
        // first line of the section; `ctx` is a valid out pointer.
        let mut found = unsafe {
            SetupFindFirstLineW(self.0, PCWSTR(section.as_ptr()), PCWSTR::null(), &mut ctx)
        }
        .is_ok();
        while found {
            let mut fields = Vec::new();
            for index in 0..8 {
                match field(&ctx, index) {
                    Some(value) => fields.push(value),
                    None if index == 0 => fields.push(String::new()),
                    None => break,
                }
            }
            out.push(fields);
            if out.len() > MAX_PACKAGE_FILES {
                break;
            }
            let current = ctx;
            // SAFETY: `current` is a context SetupAPI filled in for this open INF.
            found = unsafe { SetupFindNextLine(&current, &mut ctx) }.is_ok();
        }
        out
    }

    /// The first field of `key` in `section`.
    fn value(&self, section: &str, key: &str) -> Option<String> {
        self.values(section, key).into_iter().next()
    }

    /// Fields 1.. of `key` in `section`.
    fn values(&self, section: &str, key: &str) -> Vec<String> {
        let section = to_wide(section);
        let key = to_wide(key);
        let mut ctx = INFCONTEXT::default();
        // SAFETY: the handle is open; both strings are NUL-terminated; `ctx` is a valid
        // out pointer.
        let found = unsafe {
            SetupFindFirstLineW(
                self.0,
                PCWSTR(section.as_ptr()),
                PCWSTR(key.as_ptr()),
                &mut ctx,
            )
        };
        if found.is_err() {
            return Vec::new();
        }
        (1..8).map_while(|i| field(&ctx, i)).collect()
    }
}

/// Field `index` of the line at `ctx`, `None` when the line has no such field.
fn field(ctx: &INFCONTEXT, index: u32) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut needed = 0u32;
    // SAFETY: `ctx` is a context SetupAPI filled in; `buf` is writable; `needed` is a
    // valid out pointer.
    let ok = unsafe { SetupGetStringFieldW(ctx, index, Some(&mut buf), Some(&mut needed)) };
    if ok.is_err() {
        if needed as usize > buf.len() && needed <= 32_768 {
            buf.resize(needed as usize, 0);
            // SAFETY: as above, with a buffer of the size SetupAPI asked for.
            unsafe { SetupGetStringFieldW(ctx, index, Some(&mut buf), None) }.ok()?;
        } else {
            return None;
        }
    }
    Some(from_wide(&buf).trim().to_owned())
}

/// Reads and checks the `[Version]` section of `inf` (11.2 step 6).
pub fn read_inf_header(inf: &Path) -> Result<InfHeader, VerifyError> {
    let file = Inf::open(inf)?;
    let signature = file.value("Version", "Signature").unwrap_or_default();
    let class = file.value("Version", "Class").filter(|c| !c.is_empty());
    let provider = file.value("Version", "Provider").filter(|p| !p.is_empty());
    let driver_ver = file.values("Version", "DriverVer");
    let catalog = file
        .value("Version", "CatalogFile.ntamd64")
        .filter(|c| !c.is_empty())
        .or_else(|| file.value("Version", "CatalogFile"))
        .unwrap_or_default();
    check_header(inf, &signature, class, provider, &driver_ver, catalog)
}

/// Pure part of [`read_inf_header`].
fn check_header(
    inf: &Path,
    signature: &str,
    class: Option<String>,
    provider: Option<String>,
    driver_ver: &[String],
    catalog: String,
) -> Result<InfHeader, VerifyError> {
    if !signature.eq_ignore_ascii_case("$Windows NT$")
        && !signature.eq_ignore_ascii_case("$Chicago$")
    {
        return Err(malformed(
            inf,
            "the INF signature is not $Windows NT$ or $Chicago$",
        ));
    }
    if let Some(c) = &class
        && FORBIDDEN_CLASSES.iter().any(|f| f.eq_ignore_ascii_case(c))
    {
        return Err(malformed(
            inf,
            format_args!("class {c} is not installed by this app"),
        ));
    }
    let (Some(date), Some(version)) = (driver_ver.first(), driver_ver.get(1)) else {
        return Err(malformed(inf, "DriverVer is missing"));
    };
    let date =
        DriverDate::from_inf(date).map_err(|_| malformed(inf, "DriverVer date is invalid"))?;
    let version: DriverVersion = version
        .parse()
        .map_err(|_| malformed(inf, "DriverVer version is invalid"))?;
    if catalog.is_empty() || !is_bare_file_name(&catalog) {
        return Err(malformed(inf, "the INF names no usable catalog file"));
    }
    Ok(InfHeader {
        class,
        provider,
        version,
        date,
        catalog,
    })
}

/// `true` for a plain file name: no separators, colon, `..` or control characters.
pub fn is_bare_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.chars().any(|c| {
            matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
        })
}

/// Pure. Turns an INF-relative path (`x64\sub\file.sys`, possibly with leading `\` or `.\`
/// parts) into a clean relative path, or `None` when it would leave the package directory:
/// `..`, a drive, a root (other than the leading `\` INFs use for "package root"), a
/// colon, wildcards or control characters.
pub fn clean_relative(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in raw.split(['\\', '/']) {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if !is_bare_file_name(p) => return None,
            p => out.push(p),
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Pure. Places each `[SourceDisksFiles*]` entry with its disk's path. `names` are lines of
/// `[SourceDisksNames*]` (`diskid = description, tag, unused, path, ...`), `files` lines of
/// `[SourceDisksFiles*]` (`file = diskid, subdir, size`). Platform-decorated lines come
/// after undecorated ones and win for the same disk ID. Duplicates (case-insensitive) are
/// listed once. A path that would leave the package fails.
pub fn package_files(names: &[Vec<String>], files: &[Vec<String>]) -> Result<Vec<PathBuf>, String> {
    let mut disks: Vec<(String, String)> = Vec::new();
    for line in names {
        let id = line.first().cloned().unwrap_or_default();
        let path = line.get(4).cloned().unwrap_or_default();
        disks.retain(|(d, _)| d != &id);
        disks.push((id, path));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for line in files {
        let name = line.first().map(String::as_str).unwrap_or_default();
        if !is_bare_file_name(name) {
            return Err(format!(
                "file name {name:?} in [SourceDisksFiles] is not allowed"
            ));
        }
        let disk = line.get(1).map(String::as_str).unwrap_or_default();
        let disk_path = disks
            .iter()
            .find(|(d, _)| d == disk)
            .map(|(_, p)| p.as_str())
            .unwrap_or_default();
        let subdir = line.get(2).map(String::as_str).unwrap_or_default();
        let joined = format!("{disk_path}\\{subdir}\\{name}");
        let Some(rel) = clean_relative(&joined) else {
            return Err(format!("the path of {name:?} leaves the package directory"));
        };
        let lower = rel.to_string_lossy().to_lowercase();
        if !out
            .iter()
            .any(|p| p.to_string_lossy().to_lowercase() == lower)
        {
            out.push(rel);
        }
        if out.len() > MAX_PACKAGE_FILES {
            return Err("the package lists too many files".into());
        }
    }
    Ok(out)
}

/// The files `inf` references, relative to its directory (11.2 step 8).
pub fn referenced_files(inf: &Path) -> Result<Vec<PathBuf>, VerifyError> {
    let file = Inf::open(inf)?;
    let mut names = file.lines("SourceDisksNames");
    names.extend(file.lines("SourceDisksNames.amd64"));
    let mut files = file.lines("SourceDisksFiles");
    files.extend(file.lines("SourceDisksFiles.amd64"));
    package_files(&names, &files).map_err(|e| malformed(inf, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(fields: &[&str]) -> Vec<String> {
        fields.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn relative_paths_stay_inside_the_package() {
        assert_eq!(
            clean_relative(r"\x64\a.sys"),
            Some(PathBuf::from(r"x64\a.sys"))
        );
        assert_eq!(clean_relative(r".\a.sys"), Some(PathBuf::from("a.sys")));
        assert_eq!(
            clean_relative(r"a/b\c.dll"),
            Some(PathBuf::from(r"a\b\c.dll"))
        );
        for bad in [
            r"..\a.sys",
            r"x\..\..\a",
            r"C:\a.sys",
            r"a:b",
            "a\u{1}b",
            "",
            r"\",
            "*.sys",
        ] {
            assert_eq!(clean_relative(bad), None, "{bad:?}");
        }
        assert!(is_bare_file_name("pkg.cat"));
        assert!(!is_bare_file_name(r"..\pkg.cat"));
        assert!(!is_bare_file_name("c:pkg.cat"));
    }

    #[test]
    fn files_are_placed_by_their_disk() {
        let names = vec![
            line(&["1", "Disk", "", "", r"\drivers"]),
            line(&["2", "Disk 2"]),
            // The .amd64 line for disk 1 comes later and wins.
            line(&["1", "Disk", "", "", r"\amd64"]),
        ];
        let files = vec![
            line(&["a.sys", "1"]),
            line(&["b.dll", "1", "sub"]),
            line(&["c.bin", "2"]),
            line(&["A.SYS", "1"]),
            line(&["d.dat", "9"]),
        ];
        assert_eq!(
            package_files(&names, &files).expect("files"),
            vec![
                PathBuf::from(r"amd64\a.sys"),
                PathBuf::from(r"amd64\sub\b.dll"),
                PathBuf::from("c.bin"),
                PathBuf::from("d.dat"),
            ]
        );
        let escape = vec![line(&["a.sys", "1", r"..\.."])];
        assert!(package_files(&names, &escape).is_err());
        let bad_name = vec![line(&[r"..\a.sys", "1"])];
        assert!(package_files(&names, &bad_name).is_err());
    }

    #[test]
    fn headers_are_checked() {
        let inf = Path::new("x.inf");
        let ver = line(&["10/01/2024", "1.2.3.4"]);
        let ok = check_header(
            inf,
            "$WINDOWS NT$",
            Some("Net".into()),
            None,
            &ver,
            "x.cat".into(),
        )
        .expect("header");
        assert_eq!(ok.version, DriverVersion([1, 2, 3, 4]));
        assert!(check_header(inf, "$Windows 95$", None, None, &ver, "x.cat".into()).is_err());
        assert!(
            check_header(
                inf,
                "$Windows NT$",
                Some("firmware".into()),
                None,
                &ver,
                "x.cat".into()
            )
            .is_err()
        );
        assert!(check_header(inf, "$Windows NT$", None, None, &ver[..1], "x.cat".into()).is_err());
        assert!(check_header(inf, "$Windows NT$", None, None, &ver, String::new()).is_err());
        assert!(check_header(inf, "$Windows NT$", None, None, &ver, r"..\x.cat".into()).is_err());
    }

    /// Live, read-only: in-box INFs name no `CatalogFile` (Windows signs them through
    /// system catalogs), so the install path refuses them; their file lists still parse.
    #[test]
    fn inbox_infs_parse_but_name_no_catalog() {
        let windir = crate::known::windows_directory().expect("windir");
        let inf = windir.join(r"INF\machine.inf");
        let err = read_inf_header(&inf).unwrap_err();
        assert!(err.to_string().contains("catalog"), "{err}");
        assert!(referenced_files(&inf).is_ok());
    }
}
