//! The shell calls the app makes: open an `https` link in the default browser
//! (`open_link`), open a folder in Explorer (`open_logs_folder`), and start the helper
//! with the `runas` verb (`launcher`). `ShellExecuteExW` runs on a dedicated thread that
//! joins a single-threaded apartment with OLE1 DDE turned off, as the shell requires
//! (ARCHITECTURE.md 4.2 step 3).

use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::Path,
    process::Command,
};

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{
                SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{PCWSTR, w},
};

use crate::wide::to_wide;

/// `ERROR_INVALID_PARAMETER`.
const ERROR_INVALID_PARAMETER: u32 = 87;
/// The longest link the app opens.
const MAX_URL_CHARS: usize = 2048;

fn invalid(api: &'static str, message: &str) -> PlatformError {
    PlatformError {
        api,
        code: ERROR_INVALID_PARAMETER,
        message: message.into(),
    }
}

/// Pure. `true` for a plain `https://host/...` link: no user info, no whitespace,
/// quotes, backslashes or control characters, at most 2048 characters.
pub fn is_safe_https_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    url.len() <= MAX_URL_CHARS
        && !authority.is_empty()
        && !authority.contains('@')
        && !authority.starts_with([':', '.'])
        && url.chars().all(|c| {
            c.is_ascii_graphic()
                && !matches!(c, '"' | '\\' | '<' | '>' | '`' | '^' | '{' | '}' | '|')
        })
}

/// One `ShellExecuteExW` call on a fresh STA thread. Returns the process handle when
/// `want_process` (`SEE_MASK_NOCLOSEPROCESS`) and the shell started one.
pub(crate) fn shell_execute(
    verb: PCWSTR,
    file: &[u16],
    parameters: Option<Vec<u16>>,
    want_process: bool,
) -> Result<Option<OwnedHandle>, PlatformError> {
    let verb_text = verb.0 as usize;
    let file = file.to_vec();
    std::thread::Builder::new()
        .name("dm-shell".into())
        .spawn(move || -> Result<Option<OwnedHandle>, PlatformError> {
            // SAFETY: a new thread with no apartment; balanced by CoUninitialize below.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                .ok()
                .map_err(|e| crate::drvlist::platform_error("CoInitializeEx", &e))?;
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC
                    | if want_process {
                        SEE_MASK_NOCLOSEPROCESS
                    } else {
                        0
                    },
                hwnd: HWND::default(),
                lpVerb: PCWSTR(verb_text as *const u16),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: parameters
                    .as_ref()
                    .map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: `info` names its size; the verb is a static string and the file and
            // parameters are NUL-terminated buffers owned by this closure, alive for the
            // call.
            let result = unsafe { ShellExecuteExW(&mut info) };
            let process = info.hProcess;
            // SAFETY: balances the CoInitializeEx above on this thread.
            unsafe { CoUninitialize() };
            result.map_err(|e| crate::drvlist::platform_error("ShellExecuteExW", &e))?;
            Ok((want_process && !process.is_invalid())
                // SAFETY: with SEE_MASK_NOCLOSEPROCESS the caller owns the handle.
                .then(|| unsafe { OwnedHandle::from_raw_handle(process.0) }))
        })
        .map_err(|e| crate::acl::io_error("CreateThread", &e))?
        .join()
        .unwrap_or_else(|_| Err(invalid("ShellExecuteExW", "the shell thread panicked")))
}

/// Opens `url` in the default browser. Only plain `https` links ([`is_safe_https_url`]).
pub fn open_https_url(url: &str) -> Result<(), PlatformError> {
    if !is_safe_https_url(url) {
        return Err(invalid(
            "ShellExecuteExW",
            "only plain https links are opened",
        ));
    }
    shell_execute(w!("open"), &to_wide(url), None, false).map(|_| ())
}

/// Opens an existing folder in Explorer (`<windir>\explorer.exe <folder>`).
pub fn open_folder(folder: &Path) -> Result<(), PlatformError> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(invalid("explorer.exe", "the folder does not exist"));
    }
    let explorer = crate::known::windows_directory()?.join("explorer.exe");
    // Explorer exits with 1 even when it opened the window; only a failed start counts.
    Command::new(explorer)
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|e| crate::acl::io_error("CreateProcessW", &e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_links_pass() {
        assert!(is_safe_https_url(
            "https://www.catalog.update.microsoft.com/Search.aspx?q=x"
        ));
        assert!(is_safe_https_url("https://example.com"));
        for bad in [
            "http://example.com",
            "https://",
            "https://user@example.com/",
            "https://example.com/a b",
            "https://example.com/\"x",
            "file:///C:/Windows",
            "https://example.com\\..\\x",
            "https://:443/",
            "HTTPS://example.com",
            "javascript:alert(1)",
        ] {
            assert!(!is_safe_https_url(bad), "{bad}");
        }
        assert!(!is_safe_https_url(&format!(
            "https://e.com/{}",
            "a".repeat(3000)
        )));
    }

    #[test]
    fn bad_inputs_are_refused_before_the_shell() {
        assert!(open_https_url("http://example.com").is_err());
        assert!(open_folder(Path::new(r"C:\no\such\folder")).is_err());
        assert!(open_folder(Path::new("relative")).is_err());
    }
}
