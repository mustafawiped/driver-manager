//! Signature of a file through the system catalog database (CatRoot), for in-box INFs whose
//! own `CatalogFile=` is not installed (review DMW-02). `SetupVerifyInfFileW` fails on them
//! with `CRYPT_E_FILE_ERROR`; Windows still signs them through a package catalog that the
//! catalog database finds by the file's hash.
//!
//! Steps: `CryptCATAdminAcquireContext2` (driver subsystem, SHA-256),
//! `CryptCATAdminCalcHashFromFileHandle2`, `CryptCATAdminEnumCatalogFromHash` (first
//! catalog only), `CryptCATCatalogInfoFromContext`, then `WinVerifyTrust` with
//! `DRIVER_ACTION_VERIFY` and `WTD_CHOICE_CATALOG` (the driver signing policy, which only
//! accepts Microsoft roots), no UI, no revocation and no network retrieval. Every context
//! and state handle is released by a guard. Unprivileged and read-only.

use std::{
    fs::File,
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{HANDLE, HWND},
        Security::{
            Cryptography::Catalog::{
                CATALOG_INFO, CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
                CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
                CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext,
            },
            WinTrust::{
                DRIVER_ACTION_VERIFY, WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0,
                WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG, WTD_REVOCATION_CHECK_NONE,
                WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
                WinVerifyTrust,
            },
        },
    },
    core::{GUID, PCWSTR, w},
};

use crate::wide::{from_wide, path_to_wide, to_wide};

/// The outcome of a catalog database lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SystemCatalog {
    /// The file's hash is in `catalog`, and `WinVerifyTrust` accepted that catalog's
    /// signature under the driver signing policy.
    Verified { catalog: PathBuf },
    /// The lookup ran: no installed catalog lists the file's hash.
    NotFound,
    /// A catalog lists the hash, but `WinVerifyTrust` rejected it with `code`.
    Rejected { code: u32 },
    /// The lookup could not run (the file or the catalog database could not be read).
    Error { code: u32 },
}

/// Releases a catalog administrator context on drop.
struct Admin(isize);

impl Drop for Admin {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a context from CryptCATAdminAcquireContext2 that nothing
        // else releases; every catalog context taken from it was released before (the
        // `CatInfo` guard borrows `Admin`, so it is dropped first).
        let _ = unsafe { CryptCATAdminReleaseContext(self.0, 0) };
    }
}

/// Releases a catalog context from `CryptCATAdminEnumCatalogFromHash` on drop.
struct CatInfo<'a> {
    admin: &'a Admin,
    info: isize,
}

impl Drop for CatInfo<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.info` is a non-zero catalog context that `self.admin` returned and
        // that nothing else releases; the admin context is still open (borrowed).
        let _ = unsafe { CryptCATAdminReleaseCatalogContext(self.admin.0, self.info, 0) };
    }
}

/// Looks `file` up in the system catalog database and verifies the catalog that lists it.
pub(crate) fn verify(file: &Path) -> SystemCatalog {
    let handle = match File::open(file) {
        Ok(f) => f,
        Err(e) => {
            return SystemCatalog::Error {
                code: e.raw_os_error().map_or(u32::MAX, |c| c as u32),
            };
        }
    };
    let raw = HANDLE(handle.as_raw_handle());

    let mut admin = 0isize;
    let subsystem: GUID = DRIVER_ACTION_VERIFY;
    // SAFETY: `admin` is a valid out pointer; `subsystem` outlives the call; the hash
    // algorithm name is a static NUL-terminated string; no strong-hash policy; flags 0.
    if let Err(e) = unsafe {
        CryptCATAdminAcquireContext2(&mut admin, Some(&subsystem), w!("SHA256"), None, None)
    } {
        return SystemCatalog::Error {
            code: e.code().0 as u32,
        };
    }
    let admin = Admin(admin);

    // SHA-256 is 32 bytes; 64 leaves room for any algorithm the context might choose.
    let mut hash = [0u8; 64];
    let mut hash_len = hash.len() as u32;
    // SAFETY: `admin.0` is open; `raw` is the handle of `handle`, an open file that
    // outlives the call; `hash` has `hash_len` writable bytes; flags 0.
    if let Err(e) = unsafe {
        CryptCATAdminCalcHashFromFileHandle2(
            admin.0,
            raw,
            &mut hash_len,
            Some(hash.as_mut_ptr()),
            None,
        )
    } {
        return SystemCatalog::Error {
            code: e.code().0 as u32,
        };
    }
    let Some(hash) = hash.get(..hash_len as usize).filter(|h| !h.is_empty()) else {
        return SystemCatalog::Error { code: u32::MAX };
    };

    // SAFETY: `admin.0` is open; `hash` is a valid slice for the call; flags 0; no
    // previous context (only the first catalog is used, so no enumeration hand-over).
    let info = unsafe { CryptCATAdminEnumCatalogFromHash(admin.0, hash, None, None) };
    if info == 0 {
        return SystemCatalog::NotFound;
    }
    let info = CatInfo {
        admin: &admin,
        info,
    };

    let mut cat = CATALOG_INFO {
        cbStruct: size_of::<CATALOG_INFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info.info` is a live catalog context; `cat` is writable and its `cbStruct`
    // names its size; flags 0.
    if let Err(e) = unsafe { CryptCATCatalogInfoFromContext(info.info, &mut cat, 0) } {
        return SystemCatalog::Error {
            code: e.code().0 as u32,
        };
    }
    let catalog = PathBuf::from(from_wide(&cat.wszCatalogFile));

    let tag: String = hash.iter().map(|b| format!("{b:02X}")).collect();
    let tag = to_wide(&tag);
    let catalog_w = path_to_wide(&catalog);
    let member_w = path_to_wide(file);
    let mut catalog_info = WINTRUST_CATALOG_INFO {
        cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
        pcwszCatalogFilePath: PCWSTR(catalog_w.as_ptr()),
        pcwszMemberTag: PCWSTR(tag.as_ptr()),
        pcwszMemberFilePath: PCWSTR(member_w.as_ptr()),
        hMemberFile: raw,
        pbCalculatedFileHash: hash.as_ptr() as *mut u8,
        cbCalculatedFileHash: hash.len() as u32,
        hCatAdmin: admin.0,
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_CATALOG,
        Anonymous: WINTRUST_DATA_0 {
            pCatalog: &mut catalog_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = DRIVER_ACTION_VERIFY;
    // SAFETY: `data` is a WINTRUST_DATA whose `cbStruct` names its size and whose catalog
    // member points to `catalog_info`; every string, the hash and the file handle it
    // refers to are alive until after the CLOSE call below; `admin.0` is open; no UI is
    // requested, so a null window is allowed.
    let status = unsafe {
        WinVerifyTrust(
            HWND::default(),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut _,
        )
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: the same structure, now with WTD_STATEACTION_CLOSE, frees the state data
    // the VERIFY call stored in `hWVTStateData`; the docs require this after every
    // VERIFY, whatever its result.
    let _ = unsafe {
        WinVerifyTrust(
            HWND::default(),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut _,
        )
    };
    drop(info);
    drop(handle);

    if status == 0 {
        SystemCatalog::Verified { catalog }
    } else {
        SystemCatalog::Rejected {
            code: status as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live: `machine.inf` ships with every Windows installation and is listed in a
    /// system catalog.
    #[test]
    fn machine_inf_is_in_the_catalog_database() {
        let dir = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let result = verify(&dir.join("INF").join("machine.inf"));
        assert!(
            matches!(result, SystemCatalog::Verified { .. }),
            "{result:?}"
        );
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let result = verify(Path::new(r"C:\no\such\dir\x.inf"));
        assert!(matches!(result, SystemCatalog::Error { .. }), "{result:?}");
    }
}
