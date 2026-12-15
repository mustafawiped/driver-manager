//! The helper's view of the app process that started it (ARCHITECTURE.md 4.2 step 5 and
//! 12.1 steps 1 and 2): its image path, its user's `%LOCALAPPDATA%`, and impersonation of
//! its token while the helper reads the user's files. The helper holds the process handle
//! for its whole run, so the PID cannot be reused under it.

use std::{
    marker::PhantomData,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::PathBuf,
};

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::HANDLE,
        Security::{
            DuplicateTokenEx, GetTokenInformation, RevertToSelf, SecurityImpersonation,
            TOKEN_DUPLICATE, TOKEN_ELEVATION, TOKEN_IMPERSONATE, TOKEN_QUERY, TokenElevation,
            TokenImpersonation,
        },
        System::Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
            SetThreadToken,
        },
    },
    core::PWSTR,
};

use crate::{
    drvlist::platform_error,
    known::{KnownFolder, known_folder_with},
    wide::from_wide,
};

fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: callers pass a handle they just received from Windows and own alone.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

/// Whether this process runs elevated (`TokenElevation`). `false` when it cannot tell.
pub fn current_process_is_elevated() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process; `token` is a valid out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let token = owned(token);
    let mut elevation = TOKEN_ELEVATION::default();
    let mut len = 0u32;
    // SAFETY: the token is open with TOKEN_QUERY; the buffer is a TOKEN_ELEVATION of the
    // stated size.
    let ok = unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
    };
    ok.is_ok() && elevation.TokenIsElevated != 0
}

/// The process that started the helper, opened by PID.
#[derive(Debug)]
pub struct ParentProcess {
    pid: u32,
    process: OwnedHandle,
}

impl ParentProcess {
    /// Opens `pid` with `PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE`.
    pub fn open(pid: u32) -> Result<Self, PlatformError> {
        // SAFETY: plain call; the returned handle is owned below.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )
        }
        .map_err(|e| platform_error("OpenProcess", &e))?;
        Ok(Self {
            pid,
            process: owned(handle),
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.process.as_raw_handle())
    }

    /// The full Win32 path of the process's image.
    pub fn image_path(&self) -> Result<PathBuf, PlatformError> {
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        // SAFETY: the handle has PROCESS_QUERY_LIMITED_INFORMATION; `buf` holds `len`
        // UTF-16 units.
        unsafe {
            QueryFullProcessImageNameW(
                self.raw(),
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        }
        .map_err(|e| platform_error("QueryFullProcessImageNameW", &e))?;
        Ok(PathBuf::from(from_wide(&buf[..len as usize])))
    }

    fn token(&self) -> Result<OwnedHandle, PlatformError> {
        let mut token = HANDLE::default();
        // SAFETY: the process handle has PROCESS_QUERY_LIMITED_INFORMATION, which
        // OpenProcessToken needs; `token` is a valid out pointer.
        unsafe {
            OpenProcessToken(
                self.raw(),
                TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_DUPLICATE,
                &mut token,
            )
        }
        .map_err(|e| platform_error("OpenProcessToken", &e))?;
        Ok(owned(token))
    }

    /// `%LOCALAPPDATA%` of the process's user:
    /// `SHGetKnownFolderPath(FOLDERID_LocalAppData, 0, token)` (12.1 step 1).
    pub fn local_app_data(&self) -> Result<PathBuf, PlatformError> {
        let token = self.token()?;
        known_folder_with(
            KnownFolder::LocalAppData,
            Some(HANDLE(token.as_raw_handle())),
        )
    }

    /// Impersonates the process's user on this thread until the guard drops (12.1 step 2):
    /// `DuplicateTokenEx` to `SecurityImpersonation`, then `SetThreadToken`.
    pub fn impersonate(&self) -> Result<Impersonation, PlatformError> {
        let token = self.token()?;
        let mut dup = HANDLE::default();
        // SAFETY: `token` is open with TOKEN_DUPLICATE; `dup` is a valid out pointer.
        unsafe {
            DuplicateTokenEx(
                HANDLE(token.as_raw_handle()),
                TOKEN_IMPERSONATE | TOKEN_QUERY,
                None,
                SecurityImpersonation,
                TokenImpersonation,
                &mut dup,
            )
        }
        .map_err(|e| platform_error("DuplicateTokenEx", &e))?;
        let dup = owned(dup);
        // SAFETY: `None` means the current thread; `dup` is an impersonation token with
        // TOKEN_IMPERSONATE.
        unsafe { SetThreadToken(None, Some(HANDLE(dup.as_raw_handle()))) }
            .map_err(|e| platform_error("SetThreadToken", &e))?;
        Ok(Impersonation {
            _token: dup,
            _thread_bound: PhantomData,
        })
    }
}

/// Reverts the thread to the helper's own token on drop.
#[derive(Debug)]
pub struct Impersonation {
    _token: OwnedHandle,
    /// Neither Send nor Sync: impersonation belongs to the thread that started it.
    _thread_bound: PhantomData<*const ()>,
}

impl Drop for Impersonation {
    fn drop(&mut self) {
        // SAFETY: ends the impersonation this thread started; no arguments.
        if let Err(e) = unsafe { RevertToSelf() } {
            // Continuing as the user would be wrong, and continuing as the helper is what
            // a failed revert cannot guarantee: stop the process.
            tracing::error!(error = %e, "RevertToSelf failed; stopping");
            std::process::abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live, read-only: this test process opens itself like the helper opens its parent.
    #[test]
    fn a_process_reads_its_own_image_and_folders() {
        let me = ParentProcess::open(std::process::id()).expect("open");
        let image = me.image_path().expect("image");
        let exe = std::env::current_exe().expect("current exe");
        assert!(
            image
                .to_string_lossy()
                .eq_ignore_ascii_case(&exe.to_string_lossy()),
            "{} vs {}",
            image.display(),
            exe.display()
        );
        let local = me.local_app_data().expect("local app data");
        assert_eq!(
            local,
            crate::known::known_folder(KnownFolder::LocalAppData).expect("own")
        );
        {
            let _as_me = me.impersonate().expect("impersonate");
            assert!(std::fs::metadata(&local).is_ok());
        }
    }
}
