//! System32 DLLs reached at run time by full path (ARCHITECTURE.md 4.3).
//!
//! The elevated helper must take no DLL from anywhere but System32. Static imports (the
//! `windows` crate's raw-dylib bindings, including `wintrust` and `crypt32`) are covered by
//! the helper's `/DEPENDENTLOADFLAG:0x800` (`LOAD_LIBRARY_SEARCH_SYSTEM32` for the loader's
//! own import resolution). The functions that change the system, from `newdev.dll` and
//! `srclient.dll`, are not imported at all: they are resolved here, at run time, from
//! `LoadLibraryExW(<GetSystemDirectoryW>\<name>, LOAD_LIBRARY_SEARCH_SYSTEM32)` and
//! `GetProcAddress`, through tables declared with [`system_functions!`]. So the
//! unelevated app, which links the same crate, never has them in its import table either.
//! A library stays loaded for the life of the process.
//!
//! `comctl32.dll` is the one exception that is loaded by base name: version 6 is a
//! side-by-side assembly that only the activation context of the helper's manifest can
//! select (`dialog`).

use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::{FARPROC, HMODULE},
        System::{
            LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            SystemInformation::GetSystemDirectoryW,
        },
    },
    core::{PCSTR, PCWSTR},
};

use crate::wide::{from_wide, path_to_wide, to_wide};

/// `ERROR_PROC_NOT_FOUND`.
pub(crate) const ERROR_PROC_NOT_FOUND: u32 = 127;
/// `ERROR_PATH_NOT_FOUND`.
const ERROR_PATH_NOT_FOUND: u32 = 3;

/// Libraries loaded so far: name and module address. Never freed.
static LOADED: Mutex<Vec<(&'static str, usize)>> = Mutex::new(Vec::new());

/// `GetSystemDirectoryW`: `C:\Windows\System32` on x64 for a 64-bit process.
pub(crate) fn system_directory() -> Result<PathBuf, PlatformError> {
    let mut buf = [0u16; 260];
    // SAFETY: the slice gives the API its buffer and length.
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(PlatformError {
            api: "GetSystemDirectoryW",
            code: ERROR_PATH_NOT_FOUND,
            message: "the system directory is unknown".into(),
        });
    }
    Ok(PathBuf::from(from_wide(&buf[..len])))
}

/// A loaded System32 library.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SystemLibrary {
    name: &'static str,
    module: usize,
}

impl SystemLibrary {
    /// Loads `name` (for example `wintrust.dll`) from System32 by full path, once per
    /// process.
    pub(crate) fn load(name: &'static str) -> Result<Self, PlatformError> {
        let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&(_, module)) = loaded.iter().find(|(n, _)| *n == name) {
            return Ok(Self { name, module });
        }
        let path = path_to_wide(&system_directory()?.join(name));
        // SAFETY: `path` is NUL-terminated and outlives the call; no file handle is passed
        // (reserved); the flag restricts the search, and the path is absolute anyway.
        let module =
            unsafe { LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|e| PlatformError {
                    api: "LoadLibraryExW",
                    code: crate::drvlist::win32_code(&e),
                    message: format!("{name}: {}", e.message()),
                })?;
        let module = module.0 as usize;
        loaded.push((name, module));
        tracing::debug!(library = name, "System32 library loaded");
        Ok(Self { name, module })
    }

    /// Loads a library by base name, so that the process's activation context (its
    /// manifest) can redirect it to a side-by-side assembly. Used for `comctl32.dll` only.
    pub(crate) fn load_side_by_side(name: &'static str) -> Result<Self, PlatformError> {
        let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&(_, module)) = loaded.iter().find(|(n, _)| *n == name) {
            return Ok(Self { name, module });
        }
        let wide = to_wide(name);
        // SAFETY: `wide` is NUL-terminated and outlives the call. Side-by-side redirection
        // applies before any search; without it, only System32 is searched.
        let module =
            unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|e| PlatformError {
                    api: "LoadLibraryExW",
                    code: crate::drvlist::win32_code(&e),
                    message: format!("{name}: {}", e.message()),
                })?;
        let module = module.0 as usize;
        loaded.push((name, module));
        Ok(Self { name, module })
    }

    /// The address of `symbol`, which must end with a NUL byte.
    pub(crate) fn symbol(
        &self,
        symbol: &'static str,
    ) -> Result<unsafe extern "system" fn() -> isize, PlatformError> {
        debug_assert!(symbol.ends_with('\0'));
        let module = HMODULE(self.module as *mut core::ffi::c_void);
        // SAFETY: `module` is a library this process loaded and never frees; `symbol` is a
        // NUL-terminated ASCII string with static lifetime.
        let proc: FARPROC = unsafe { GetProcAddress(module, PCSTR(symbol.as_ptr())) };
        proc.ok_or_else(|| PlatformError {
            api: "GetProcAddress",
            code: ERROR_PROC_NOT_FOUND,
            message: format!(
                "{} does not export {}",
                self.name,
                symbol.trim_end_matches('\0')
            ),
        })
    }
}

/// Declares a table of functions resolved from one System32 DLL:
///
/// ```ignore
/// system_functions! {
///     pub(crate) struct NewDev from "newdev.dll" {
///         fn DiInstallDriverW(HWND, PCWSTR, u32, *mut BOOL) -> BOOL;
///     }
/// }
/// ```
///
/// `NewDev::get()` loads the DLL on first use and resolves every function, or fails with
/// the API name and code. The fields are `unsafe extern "system" fn` pointers with exactly
/// the signatures given, which must match the Windows SDK declarations.
macro_rules! system_functions {
    (
        $vis:vis struct $table:ident from $dll:literal {
            $( fn $func:ident ( $( $arg:ty ),* $(,)? ) -> $ret:ty ; )*
        }
    ) => {
        #[allow(non_snake_case)]
        $vis struct $table {
            $( pub $func: unsafe extern "system" fn( $( $arg ),* ) -> $ret, )*
        }

        impl $table {
            /// Loads the DLL and resolves the table, once per process.
            $vis fn get() -> Result<&'static Self, dm_core::error::PlatformError> {
                static TABLE: std::sync::OnceLock<
                    Result<$table, dm_core::error::PlatformError>,
                > = std::sync::OnceLock::new();
                TABLE
                    .get_or_init(|| {
                        let library = $crate::syslib::SystemLibrary::load($dll)?;
                        Ok($table {
                            $(
                                $func: {
                                    let raw = library
                                        .symbol(concat!(stringify!($func), "\0"))?;
                                    // SAFETY: `raw` is the export of that name from the
                                    // System32 DLL, and the declared signature is the
                                    // SDK's; both are `extern "system"` function
                                    // pointers of the same size.
                                    unsafe {
                                        std::mem::transmute::<
                                            unsafe extern "system" fn() -> isize,
                                            unsafe extern "system" fn( $( $arg ),* ) -> $ret,
                                        >(raw)
                                    }
                                },
                            )*
                        })
                    })
                    .as_ref()
                    .map_err(Clone::clone)
            }
        }
    };
}

pub(crate) use system_functions;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system32_libraries_load_by_full_path() {
        let dir = system_directory().expect("system directory");
        assert!(dir.join("kernel32.dll").is_file(), "{}", dir.display());
        let lib = SystemLibrary::load("wintrust.dll").expect("wintrust");
        assert!(lib.symbol("WinVerifyTrust\0").is_ok());
        let missing = lib.symbol("NoSuchExport\0").unwrap_err();
        assert_eq!(missing.code, ERROR_PROC_NOT_FOUND);
        // The second load reuses the module.
        let again = SystemLibrary::load("wintrust.dll").expect("wintrust");
        assert_eq!(again.module, lib.module);
    }
}
