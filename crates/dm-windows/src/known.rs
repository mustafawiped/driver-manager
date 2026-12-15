//! Folders and drives as Windows reports them, never from environment variables, which an
//! elevated process inherits from an unelevated caller (ARCHITECTURE.md 4.3, 12.1).

use std::path::{Component, Path, PathBuf, Prefix};

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::GetDriveTypeW,
        System::{Com::CoTaskMemFree, SystemInformation::GetSystemWindowsDirectoryW},
        UI::Shell::{
            FOLDERID_LocalAppData, FOLDERID_ProgramData, FOLDERID_ProgramFiles, KF_FLAG_DEFAULT,
            SHGetKnownFolderPath,
        },
    },
    core::{GUID, PCWSTR},
};

use crate::wide::{from_wide, to_wide};

/// `DRIVE_FIXED`.
pub const DRIVE_FIXED: u32 = 3;

/// The known folders this crate looks up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownFolder {
    /// `%ProgramData%`, the root of the helper's admin-only data folder.
    ProgramData,
    /// `%ProgramFiles%` (64-bit), where a per-machine install puts the app and helper.
    ProgramFiles,
    /// `%LOCALAPPDATA%` of the calling user (or of a token, [`known_folder_for`]).
    LocalAppData,
}

impl KnownFolder {
    fn id(self) -> GUID {
        match self {
            Self::ProgramData => FOLDERID_ProgramData,
            Self::ProgramFiles => FOLDERID_ProgramFiles,
            Self::LocalAppData => FOLDERID_LocalAppData,
        }
    }
}

/// `SHGetKnownFolderPath(folder)` for this process's user.
pub fn known_folder(folder: KnownFolder) -> Result<PathBuf, PlatformError> {
    known_folder_with(folder, None)
}

/// `SHGetKnownFolderPath(folder, 0, token)`. The token needs `TOKEN_QUERY` and
/// `TOKEN_IMPERSONATE`.
pub(crate) fn known_folder_with(
    folder: KnownFolder,
    token: Option<HANDLE>,
) -> Result<PathBuf, PlatformError> {
    let id = folder.id();
    // SAFETY: `id` outlives the call; the token, when given, is an open token handle with
    // the documented rights; the returned string is freed below.
    let path = unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, token) }
        .map_err(|e| crate::drvlist::platform_error("SHGetKnownFolderPath", &e))?;
    // SAFETY: on success `path` is a NUL-terminated string from the COM allocator.
    let text = unsafe { path.to_string() };
    // SAFETY: freed exactly once, after the last read.
    unsafe { CoTaskMemFree(Some(path.0 as *const _)) };
    let text = text.map_err(|_| PlatformError {
        api: "SHGetKnownFolderPath",
        code: crate::frame::ERROR_INVALID_DATA,
        message: "the folder path is not valid UTF-16".into(),
    })?;
    Ok(PathBuf::from(text))
}

/// `%windir%` from `GetSystemWindowsDirectoryW`.
pub fn windows_directory() -> Result<PathBuf, PlatformError> {
    let mut buf = [0u16; 260];
    // SAFETY: the slice gives the API its buffer and length.
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(PlatformError {
            api: "GetSystemWindowsDirectoryW",
            code: 3,
            message: "the Windows directory is unknown".into(),
        });
    }
    Ok(PathBuf::from(from_wide(&buf[..len])))
}

/// `GetSystemDirectoryW`, usually `C:\Windows\System32`.
pub fn system_directory() -> Result<PathBuf, PlatformError> {
    crate::syslib::system_directory()
}

/// The drive root of an absolute `C:\...` path (`C:\`), or `None` for any other form
/// (UNC, device, verbatim or relative paths). Pure.
pub fn drive_root(path: &Path) -> Option<PathBuf> {
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) => Some(PathBuf::from(format!("{}:\\", letter as char))),
            _ => None,
        },
        _ => None,
    }
}

/// `GetDriveTypeW` of the drive `path` lies on; `None` when the path has no drive letter.
pub fn drive_type(path: &Path) -> Option<u32> {
    let root = drive_root(path)?;
    let wide = to_wide(&root.to_string_lossy());
    // SAFETY: `wide` is a NUL-terminated root path such as `C:\` that outlives the call.
    Some(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_roots_only_for_drive_letter_paths() {
        assert_eq!(
            drive_root(Path::new(r"C:\Users\x")),
            Some(PathBuf::from(r"C:\"))
        );
        assert_eq!(drive_root(Path::new(r"\\server\share\x")), None);
        assert_eq!(drive_root(Path::new(r"\\?\C:\x")), None);
        assert_eq!(drive_root(Path::new(r"\\.\pipe\x")), None);
        assert_eq!(drive_root(Path::new(r"relative\x")), None);
    }

    /// Live, read-only.
    #[test]
    fn folders_and_drives_of_this_pc() {
        let windir = windows_directory().expect("windir");
        assert!(windir.join("INF").is_dir());
        assert_eq!(drive_type(&windir), Some(DRIVE_FIXED));
        let data = known_folder(KnownFolder::ProgramData).expect("ProgramData");
        assert!(data.is_absolute() && data.is_dir());
        let files = known_folder(KnownFolder::ProgramFiles).expect("ProgramFiles");
        assert!(files.is_dir());
        let local = known_folder(KnownFolder::LocalAppData).expect("LocalAppData");
        assert!(local.is_dir());
    }
}
