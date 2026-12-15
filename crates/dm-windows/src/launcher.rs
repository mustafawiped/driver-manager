//! `HelperLauncher` for Windows: the app's end of the helper pipe (ARCHITECTURE.md 4.2,
//! CONTRACTS.md 17).
//!
//! 1. Release builds check that the helper lives under `%ProgramFiles%` where only
//!    administrators can change it (D10, `hardening::check_install_location`).
//! 2. The app creates `\\.\pipe\DriverManager-<uuid v4>` ([`pipe::PIPE_SDDL`]: only
//!    elevated administrators can open it), then starts the helper with
//!    `ShellExecuteExW("runas")`, arguments `--pipe <name> --nonce <32 hex> --parent-pid
//!    <pid>`. A declined UAC prompt (`ERROR_CANCELLED`) is `InstallError::ElevationDenied`.
//! 3. It waits up to five minutes for the helper to connect, and checks that the client's
//!    PID is the started process's PID.
//! 4. [`run_session`] runs the exchange: app `Hello{nonce}`, helper `Hello{protocol, pid}`,
//!    app `Job`, then helper `Event`s until its `Result`. `Cancel` is sent once when the
//!    cancel flag is set. A helper that exits or disconnects without a result fails the
//!    run.

use std::{
    os::windows::io::{AsRawHandle, OwnedHandle},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use dm_core::{
    error::{InstallError, PlatformError},
    helper_proto::{FromHelper, HELPER_PROTOCOL_VERSION, HelperJob, HelperResult, ToHelper},
    job::JobEvent,
    platform::HelperLauncher,
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        System::Threading::{GetProcessId, WaitForSingleObject},
    },
    core::w,
};

use crate::{
    pipe::{self, MessagePipe, PIPE_NAME_PREFIX, PIPE_SDDL},
    wide::path_to_wide,
};

/// How long the helper has to connect after the UAC prompt was accepted (the prompt
/// itself is answered before `ShellExecuteExW` returns).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// How long the helper has to answer `Hello`.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(30);
/// How often the session checks the cancel flag and whether the helper still runs.
const POLL: Duration = Duration::from_millis(250);
/// `ERROR_CANCELLED`: the user declined the UAC prompt.
const ERROR_CANCELLED: u32 = 1223;

/// One end of the helper conversation, so the protocol logic runs against a fake in tests.
pub trait HelperTransport {
    fn send(&self, message: &ToHelper) -> Result<(), PlatformError>;
    /// `Ok(None)` when nothing arrived within `timeout`.
    fn receive(&self, timeout: Duration) -> Result<Option<FromHelper>, PlatformError>;
}

impl HelperTransport for MessagePipe {
    fn send(&self, message: &ToHelper) -> Result<(), PlatformError> {
        self.send_json(message)
    }

    fn receive(&self, timeout: Duration) -> Result<Option<FromHelper>, PlatformError> {
        self.receive_json(Some(timeout))
    }
}

fn helper_error(e: PlatformError) -> InstallError {
    if pipe::is_disconnect(&e) {
        InstallError::Helper("the helper closed the connection before it sent a result".into())
    } else {
        InstallError::Helper(e.to_string())
    }
}

/// The app side of the exchange (CONTRACTS.md 17). `helper_pid` is the PID of the process
/// the app started; `helper_running` tells whether it still runs.
pub fn run_session(
    transport: &dyn HelperTransport,
    job: &HelperJob,
    nonce: &str,
    helper_pid: u32,
    on_event: &mut dyn FnMut(JobEvent),
    cancel: &AtomicBool,
    helper_running: &dyn Fn() -> bool,
) -> Result<HelperResult, InstallError> {
    transport
        .send(&ToHelper::Hello {
            protocol: HELPER_PROTOCOL_VERSION,
            nonce: nonce.to_owned(),
        })
        .map_err(helper_error)?;
    let deadline = Instant::now() + HELLO_TIMEOUT;
    let hello = loop {
        match transport.receive(POLL).map_err(helper_error)? {
            Some(message) => break message,
            None if Instant::now() >= deadline || !helper_running() => {
                return Err(InstallError::Helper("the helper did not answer".into()));
            }
            None => {}
        }
    };
    match hello {
        FromHelper::Hello { protocol, pid } => {
            if protocol != HELPER_PROTOCOL_VERSION {
                return Err(InstallError::Helper(format!(
                    "the helper speaks protocol {protocol}, the app {HELPER_PROTOCOL_VERSION}; reinstall the app"
                )));
            }
            if pid != helper_pid {
                return Err(InstallError::Helper(
                    "the pipe client is not the helper the app started".into(),
                ));
            }
        }
        _ => {
            return Err(InstallError::Helper(
                "the helper did not start with Hello".into(),
            ));
        }
    }
    transport
        .send(&ToHelper::Job { job: job.clone() })
        .map_err(helper_error)?;
    let mut cancel_sent = false;
    loop {
        if !cancel_sent && cancel.load(Ordering::Acquire) {
            transport.send(&ToHelper::Cancel).map_err(helper_error)?;
            cancel_sent = true;
        }
        match transport.receive(POLL).map_err(helper_error)? {
            Some(FromHelper::Event { event }) => on_event(event),
            Some(FromHelper::Result { result }) => return Ok(result),
            Some(FromHelper::Hello { .. }) => {
                return Err(InstallError::Helper("the helper sent Hello twice".into()));
            }
            None if !helper_running() => {
                return Err(InstallError::Helper(
                    "the helper exited without a result".into(),
                ));
            }
            None => {}
        }
    }
}

/// A fresh 128-bit nonce as 32 lowercase hex digits.
pub fn new_nonce() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// A fresh helper pipe name.
pub fn new_pipe_name() -> String {
    format!("{PIPE_NAME_PREFIX}{}", uuid::Uuid::new_v4())
}

/// Pure. The helper's command line arguments.
pub fn helper_arguments(pipe_name: &str, nonce: &str, parent_pid: u32) -> String {
    format!("--pipe {pipe_name} --nonce {nonce} --parent-pid {parent_pid}")
}

fn still_running(process: &OwnedHandle) -> bool {
    // SAFETY: the handle is open (SEE_MASK_NOCLOSEPROCESS gives full access).
    let state = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) };
    state != WAIT_OBJECT_0
}

/// `HelperLauncher` for Windows. Construct with the helper's path, normally
/// `<install dir>\dm-helper.exe` next to the app.
#[derive(Debug, Clone)]
pub struct WindowsHelperLauncher {
    helper: PathBuf,
}

impl WindowsHelperLauncher {
    pub fn new(helper_path: PathBuf) -> Self {
        Self {
            helper: helper_path,
        }
    }

    fn check_location(&self) -> Result<(), InstallError> {
        if cfg!(debug_assertions) {
            // Development builds run the helper from the build folder (it then needs
            // DM_UNSAFE_DEV_HELPER=1 to accept its own location).
            return Ok(());
        }
        crate::hardening::check_install_location(&self.helper).map_err(|why| {
            InstallError::Helper(format!("the helper is not installed safely: {why}"))
        })
    }
}

impl HelperLauncher for WindowsHelperLauncher {
    fn run(
        &self,
        job: &HelperJob,
        on_event: &mut dyn FnMut(JobEvent),
        cancel: &AtomicBool,
    ) -> Result<HelperResult, InstallError> {
        self.check_location()?;
        if !self.helper.is_file() {
            return Err(InstallError::Helper(format!(
                "{} is missing",
                self.helper.display()
            )));
        }
        let name = new_pipe_name();
        let nonce = new_nonce();
        let server = MessagePipe::create_server(&name, PIPE_SDDL)
            .map_err(|e| InstallError::Helper(e.to_string()))?;
        let args = helper_arguments(&name, &nonce, std::process::id());
        let process = crate::shell::shell_execute(
            w!("runas"),
            &path_to_wide(&self.helper),
            Some(crate::wide::to_wide(&args)),
            true,
        )
        .map_err(|e| {
            if e.code == ERROR_CANCELLED {
                InstallError::ElevationDenied
            } else {
                InstallError::Helper(e.to_string())
            }
        })?
        .ok_or_else(|| {
            InstallError::Helper("the shell did not return the helper process".into())
        })?;
        // SAFETY: the handle is open.
        let helper_pid = unsafe { GetProcessId(HANDLE(process.as_raw_handle())) };
        tracing::info!(helper_pid, "helper started");

        server
            .wait_for_client(Instant::now() + CONNECT_TIMEOUT, &mut || {
                if cancel.load(Ordering::Acquire) {
                    return Err(PlatformError {
                        api: "ConnectNamedPipe",
                        code: ERROR_CANCELLED,
                        message: "cancelled".into(),
                    });
                }
                if !still_running(&process) {
                    return Err(PlatformError {
                        api: "ConnectNamedPipe",
                        code: 109,
                        message: "the helper exited before it connected".into(),
                    });
                }
                Ok(())
            })
            .map_err(|e| InstallError::Helper(e.to_string()))?;
        let client = server
            .client_process_id()
            .map_err(|e| InstallError::Helper(e.to_string()))?;
        if client != helper_pid {
            return Err(InstallError::Helper(
                "the pipe client is not the helper the app started".into(),
            ));
        }
        let result = run_session(&server, job, &nonce, helper_pid, on_event, cancel, &|| {
            still_running(&process)
        });
        tracing::info!(ok = result.is_ok(), "helper session ended");
        result
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::VecDeque};

    use dm_core::{
        helper_proto::HelperItem,
        ids::JobId,
        job::{JobStage, StageEvent},
    };

    use super::*;

    struct Fake {
        sent: RefCell<Vec<ToHelper>>,
        replies: RefCell<VecDeque<Option<FromHelper>>>,
    }

    impl HelperTransport for Fake {
        fn send(&self, message: &ToHelper) -> Result<(), PlatformError> {
            self.sent.borrow_mut().push(message.clone());
            Ok(())
        }
        fn receive(&self, _: Duration) -> Result<Option<FromHelper>, PlatformError> {
            Ok(self.replies.borrow_mut().pop_front().flatten())
        }
    }

    fn fake(replies: Vec<Option<FromHelper>>) -> Fake {
        Fake {
            sent: RefCell::new(Vec::new()),
            replies: RefCell::new(replies.into()),
        }
    }

    fn job() -> HelperJob {
        HelperJob {
            protocol: HELPER_PROTOCOL_VERSION,
            job_id: JobId("0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10".into()),
            restore_point_description: "x".into(),
            language: dm_core::lang::Language::Tr,
            proceed_without_restore_point: false,
            items: Vec::<HelperItem>::new(),
        }
    }

    fn result() -> HelperResult {
        HelperResult {
            outcomes: Vec::new(),
            restore_point_sequence: None,
            restore_point_reused: false,
        }
    }

    #[test]
    fn a_full_session_streams_events_and_returns_the_result() {
        let stage = JobEvent::Stage(StageEvent {
            item: None,
            stage: JobStage::Staging,
        });
        let t = fake(vec![
            Some(FromHelper::Hello {
                protocol: HELPER_PROTOCOL_VERSION,
                pid: 7,
            }),
            None,
            Some(FromHelper::Event {
                event: stage.clone(),
            }),
            Some(FromHelper::Result { result: result() }),
        ]);
        let mut events = Vec::new();
        let cancel = AtomicBool::new(false);
        let got = run_session(
            &t,
            &job(),
            "ab",
            7,
            &mut |e| events.push(e),
            &cancel,
            &|| true,
        )
        .expect("result");
        assert_eq!(got, result());
        assert_eq!(events, vec![stage]);
        let sent = t.sent.borrow();
        assert!(matches!(&sent[0], ToHelper::Hello { nonce, .. } if nonce == "ab"));
        assert!(matches!(&sent[1], ToHelper::Job { .. }));
        assert_eq!(sent.len(), 2);
    }

    #[test]
    fn cancel_is_sent_once() {
        let t = fake(vec![
            Some(FromHelper::Hello {
                protocol: HELPER_PROTOCOL_VERSION,
                pid: 7,
            }),
            None,
            None,
            Some(FromHelper::Result { result: result() }),
        ]);
        let cancel = AtomicBool::new(true);
        run_session(&t, &job(), "ab", 7, &mut |_| {}, &cancel, &|| true).expect("result");
        let cancels = t
            .sent
            .borrow()
            .iter()
            .filter(|m| matches!(m, ToHelper::Cancel))
            .count();
        assert_eq!(cancels, 1);
    }

    #[test]
    fn bad_helpers_fail_the_session() {
        let cancel = AtomicBool::new(false);
        let run = |replies, pid, alive: bool| {
            run_session(
                &fake(replies),
                &job(),
                "ab",
                pid,
                &mut |_| {},
                &cancel,
                &|| alive,
            )
        };
        // Wrong protocol version.
        assert!(
            run(
                vec![Some(FromHelper::Hello {
                    protocol: 99,
                    pid: 7
                })],
                7,
                true
            )
            .is_err()
        );
        // Another process answered.
        assert!(
            run(
                vec![Some(FromHelper::Hello {
                    protocol: HELPER_PROTOCOL_VERSION,
                    pid: 8
                })],
                7,
                true
            )
            .is_err()
        );
        // A result before Hello.
        assert!(run(vec![Some(FromHelper::Result { result: result() })], 7, true).is_err());
        // The helper exited without a result.
        assert!(
            run(
                vec![
                    Some(FromHelper::Hello {
                        protocol: HELPER_PROTOCOL_VERSION,
                        pid: 7
                    }),
                    None
                ],
                7,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn arguments_and_names_have_the_contract_shape() {
        let name = new_pipe_name();
        assert!(pipe::is_helper_pipe_name(&name));
        let nonce = new_nonce();
        assert_eq!(nonce.len(), 32);
        assert!(
            nonce
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(
            helper_arguments(r"\\.\pipe\DriverManager-x", "ab", 12),
            r"--pipe \\.\pipe\DriverManager-x --nonce ab --parent-pid 12"
        );
    }
}
