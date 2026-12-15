//! `VendorExtractor` for Windows (ARCHITECTURE.md 11.4): runs a verified vendor EXE in
//! its extract-only mode, unelevated, inside a Job Object, with a timeout.
//!
//! The process is created suspended, assigned to a new job (kill on close, die on
//! unhandled exception, at most 32 processes), then resumed, so neither it nor any child
//! escapes the job. When the timeout passes, the whole job is terminated. The command line
//! is built with the quoting rules of the Microsoft C runtime ([`quote_arg`]), so each
//! argument arrives exactly as given.

use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    time::Duration,
};

use dm_core::{error::PlatformError, platform::VendorExtractor};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
                JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject, TerminateJobObject,
            },
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW, GetExitCodeProcess,
                PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, TerminateProcess,
                WaitForSingleObject,
            },
        },
    },
    core::{PCWSTR, PWSTR},
};

use crate::{
    drvlist::platform_error,
    wide::{path_to_wide, to_wide},
};

/// The most processes the extractor may run at once (itself and its children).
const MAX_PROCESSES: u32 = 32;
/// `ERROR_INVALID_PARAMETER`.
const ERROR_INVALID_PARAMETER: u32 = 87;
/// `ERROR_DIR_NOT_EMPTY`.
const ERROR_DIR_NOT_EMPTY: u32 = 145;

/// Pure. Quotes one argument for `CommandLineToArgvW` and the Microsoft C runtime:
/// arguments without spaces, tabs or quotes stay as they are; others are wrapped in
/// quotes, with backslashes doubled before a quote and at the end.
pub fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return arg.to_owned();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// Pure. The whole command line: the quoted program path, then each quoted argument.
pub fn command_line(exe: &str, args: &[String]) -> String {
    std::iter::once(quote_arg(exe))
        .chain(args.iter().map(|a| quote_arg(a)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: callers pass a handle they just received from Windows and own alone.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

fn invalid(message: &str, code: u32) -> PlatformError {
    PlatformError {
        api: "VendorExtractor",
        code,
        message: message.into(),
    }
}

/// `VendorExtractor` for Windows. Unprivileged.
#[derive(Debug, Clone, Default)]
pub struct WindowsVendorExtractor;

impl WindowsVendorExtractor {
    pub fn new() -> Self {
        Self
    }
}

impl VendorExtractor for WindowsVendorExtractor {
    fn extract(
        &self,
        exe: &Path,
        args: &[String],
        out_dir: &Path,
        timeout: Duration,
    ) -> Result<(), PlatformError> {
        if !exe.is_absolute() || !exe.is_file() {
            return Err(invalid(
                "the extractor is not an existing absolute path",
                ERROR_INVALID_PARAMETER,
            ));
        }
        if !out_dir.is_absolute() || !out_dir.is_dir() {
            return Err(invalid(
                "the output folder does not exist",
                ERROR_INVALID_PARAMETER,
            ));
        }
        let empty = std::fs::read_dir(out_dir)
            .map_err(|e| crate::acl::io_error("FindFirstFileW", &e))?
            .next()
            .is_none();
        if !empty {
            return Err(invalid(
                "the output folder is not empty",
                ERROR_DIR_NOT_EMPTY,
            ));
        }

        // SAFETY: no security attributes and no name: a private, unnamed job.
        let job = owned(
            unsafe { CreateJobObjectW(None, PCWSTR::null()) }
                .map_err(|e| platform_error("CreateJobObjectW", &e))?,
        );
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = MAX_PROCESSES;
        // SAFETY: the job handle is open; `limits` is the structure of this information
        // class, with its size.
        unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .map_err(|e| platform_error("SetInformationJobObject", &e))?;

        let app = path_to_wide(exe);
        let mut line = to_wide(&command_line(&exe.to_string_lossy(), args));
        let dir = path_to_wide(out_dir);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: `app`, `dir` are NUL-terminated; `line` is a writable NUL-terminated
        // buffer, as CreateProcessW requires; no handles are inherited; the default
        // environment; `startup` names its size; `info` is a valid out pointer.
        unsafe {
            CreateProcessW(
                PCWSTR(app.as_ptr()),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_SUSPENDED | CREATE_NO_WINDOW,
                None,
                PCWSTR(dir.as_ptr()),
                &startup,
                &mut info,
            )
        }
        .map_err(|e| platform_error("CreateProcessW", &e))?;
        let process = owned(info.hProcess);
        let thread = owned(info.hThread);

        // SAFETY: both handles are open; the process is still suspended.
        if let Err(e) = unsafe { AssignProcessToJobObject(raw(&job), raw(&process)) } {
            // SAFETY: the suspended process never ran; end it.
            let _ = unsafe { TerminateProcess(raw(&process), 1) };
            return Err(platform_error("AssignProcessToJobObject", &e));
        }
        // SAFETY: the thread handle is open; the thread was created suspended.
        if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
            // SAFETY: the job holds the process; end everything in it.
            let _ = unsafe { TerminateJobObject(raw(&job), 1) };
            return Err(platform_error(
                "ResumeThread",
                &windows::core::Error::from_thread(),
            ));
        }
        drop(thread);

        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the process handle is open and has SYNCHRONIZE.
        let waited = unsafe { WaitForSingleObject(raw(&process), ms) };
        if waited == WAIT_TIMEOUT {
            // SAFETY: the job handle is open; ends the extractor and every child.
            let _ = unsafe { TerminateJobObject(raw(&job), PlatformError::TIMED_OUT) };
            return Err(PlatformError {
                api: "VendorExtractor",
                code: PlatformError::TIMED_OUT,
                message: format!(
                    "the extractor did not finish within {} s",
                    timeout.as_secs()
                ),
            });
        }
        if waited != WAIT_OBJECT_0 {
            // SAFETY: as above.
            let _ = unsafe { TerminateJobObject(raw(&job), 1) };
            return Err(platform_error(
                "WaitForSingleObject",
                &windows::core::Error::from_thread(),
            ));
        }
        let mut code = 0u32;
        // SAFETY: the process handle is open; `code` is a valid out pointer.
        unsafe { GetExitCodeProcess(raw(&process), &mut code) }
            .map_err(|e| platform_error("GetExitCodeProcess", &e))?;
        // Children still running are ended when `job` closes (kill on close).
        drop(job);
        if code != 0 {
            return Err(PlatformError {
                api: "VendorExtractor",
                code,
                message: format!("the extractor exited with code {code}"),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_quoted_like_the_c_runtime() {
        assert_eq!(quote_arg("/s"), "/s");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(
            quote_arg(r"C:\Program Files\x.exe"),
            r#""C:\Program Files\x.exe""#
        );
        assert_eq!(quote_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote_arg(r"dir with space\"), r#""dir with space\\""#);
        assert_eq!(quote_arg(r#"x\"y z"#), r#""x\\\"y z""#);
        assert_eq!(
            command_line(r"C:\a b\e.exe", &["/extract".into(), r"C:\out dir".into()]),
            r#""C:\a b\e.exe" /extract "C:\out dir""#
        );
    }

    fn cmd() -> std::path::PathBuf {
        crate::syslib::system_directory()
            .expect("system dir")
            .join("cmd.exe")
    }

    fn empty_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dm-extract-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).expect("mkdir");
        dir
    }

    /// Live, harmless: `cmd.exe` stands in for an extractor. Exit codes come back, the
    /// output folder must be empty, and a process that runs too long is ended.
    #[test]
    fn extractors_run_in_a_job_with_a_timeout() {
        let extractor = WindowsVendorExtractor::new();
        let dir = empty_dir();
        let run = |args: &[&str], timeout| {
            let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
            extractor.extract(&cmd(), &args, &dir, timeout)
        };
        assert!(run(&["/d", "/c", "exit 0"], Duration::from_secs(30)).is_ok());
        assert_eq!(
            run(&["/d", "/c", "exit 3"], Duration::from_secs(30))
                .unwrap_err()
                .code,
            3
        );
        let started = std::time::Instant::now();
        let err = run(
            &["/d", "/c", "for /l %i in (0,0,1) do rem"],
            Duration::from_millis(500),
        )
        .unwrap_err();
        assert_eq!(err.code, PlatformError::TIMED_OUT);
        assert!(started.elapsed() < Duration::from_secs(20));
        std::fs::write(dir.join("x"), b"x").expect("write");
        assert_eq!(
            run(&["/d", "/c", "exit 0"], Duration::from_secs(30))
                .unwrap_err()
                .code,
            ERROR_DIR_NOT_EMPTY
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
