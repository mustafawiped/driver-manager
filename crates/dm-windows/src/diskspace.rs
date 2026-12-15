//! Free space for the check before each download (ARCHITECTURE.md 11.1). Unprivileged,
//! blocking and read-only.

use std::path::Path;

use dm_core::{error::PlatformError, platform::DiskSpace};
use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::PCWSTR};

use crate::wide::path_to_wide;

/// `GetDiskFreeSpaceExW`, `FreeBytesAvailableToCaller`: what the current user may still
/// write on the volume, so disk quotas count.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsDiskSpace;

impl WindowsDiskSpace {
    pub fn new() -> Self {
        Self
    }
}

impl DiskSpace for WindowsDiskSpace {
    fn available_bytes(&self, path: &Path) -> Result<u64, PlatformError> {
        let wide = path_to_wide(path);
        let mut available = 0u64;
        // SAFETY: `wide` is NUL-terminated and outlives the call; the one out pointer is a
        // valid u64; the two totals are not asked for.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut available), None, None) }
            .map_err(|e| crate::drvlist::platform_error("GetDiskFreeSpaceExW", &e))?;
        Ok(available)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live, read-only.
    #[test]
    fn the_temp_folder_has_free_space_and_missing_folders_fail() {
        let space = WindowsDiskSpace::new();
        assert!(space.available_bytes(&std::env::temp_dir()).expect("temp") > 0);
        let err = space
            .available_bytes(Path::new(r"C:\no-such-folder-dm\x"))
            .unwrap_err();
        assert_eq!(err.api, "GetDiskFreeSpaceExW");
        assert_ne!(err.code, 0);
    }
}
