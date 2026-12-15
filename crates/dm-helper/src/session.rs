//! The helper's side of the pipe exchange (CONTRACTS.md 17, ARCHITECTURE.md 4.2):
//!
//! 1. receive `ToHelper::Hello`, compare its nonce with the one on the command line and
//!    its protocol with ours; on any difference answer nothing and exit;
//! 2. answer `FromHelper::Hello { protocol, pid }`;
//! 3. receive `ToHelper::Job`;
//! 4. stream `FromHelper::Event`s, end with one `FromHelper::Result`, exit.
//!
//! While the job runs a watcher thread reads `ToHelper::Cancel` (or a closed pipe) and
//! sets the cancel flag the flow polls.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use dm_core::helper_proto::{FromHelper, HELPER_PROTOCOL_VERSION, HelperJob, ToHelper};

/// How long the app has to send `Hello` once connected, and then the job.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(30);
pub const JOB_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(250);

/// Why a receive gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// The app closed the pipe.
    Closed,
    /// Anything else (a malformed or oversized message, an I/O error).
    Failed(String),
}

/// The pipe to the app, so the exchange is tested with a fake.
pub trait AppLink: Send + Sync {
    fn send(&self, message: &FromHelper) -> Result<(), String>;
    /// `Ok(None)` when nothing arrived within `timeout`.
    fn receive(&self, timeout: Duration) -> Result<Option<ToHelper>, LinkError>;
}

/// Byte comparison whose time does not depend on where the first difference is.
fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn receive_within(link: &dyn AppLink, limit: Duration) -> Result<ToHelper, String> {
    let deadline = Instant::now() + limit;
    loop {
        match link.receive(POLL) {
            Ok(Some(m)) => return Ok(m),
            Ok(None) if Instant::now() >= deadline => {
                return Err("the app sent nothing in time".into());
            }
            Ok(None) => {}
            Err(LinkError::Closed) => return Err("the app closed the pipe".into()),
            Err(LinkError::Failed(e)) => return Err(e),
        }
    }
}

/// Steps 1 to 3. Returns the job, or why the helper must exit without running anything.
pub fn handshake(link: &dyn AppLink, nonce: &str, pid: u32) -> Result<HelperJob, String> {
    match receive_within(link, HELLO_TIMEOUT)? {
        ToHelper::Hello {
            protocol,
            nonce: got,
        } => {
            if !same_secret(&got, nonce) {
                return Err("the app's nonce does not match the command line".into());
            }
            if protocol != HELPER_PROTOCOL_VERSION {
                return Err(format!(
                    "the app speaks protocol {protocol}, the helper {HELPER_PROTOCOL_VERSION}"
                ));
            }
        }
        _ => return Err("the app did not start with Hello".into()),
    }
    link.send(&FromHelper::Hello {
        protocol: HELPER_PROTOCOL_VERSION,
        pid,
    })?;
    match receive_within(link, JOB_TIMEOUT)? {
        ToHelper::Job { job } => Ok(job),
        _ => Err("the app did not send a job after Hello".into()),
    }
}

/// Reads the pipe until `done`; sets `cancel` on `ToHelper::Cancel` or a closed pipe.
/// Ignores anything else the app sends after the job.
pub fn watch_cancel(
    link: Arc<dyn AppLink>,
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while !done.load(Ordering::Acquire) {
            match link.receive(POLL) {
                Ok(Some(ToHelper::Cancel)) => {
                    tracing::info!("the app asked to cancel");
                    cancel.store(true, Ordering::Release);
                }
                Ok(Some(other)) => {
                    tracing::warn!(?other, "unexpected message after the job ignored")
                }
                Ok(None) => {}
                Err(LinkError::Closed) => {
                    tracing::warn!("the app closed the pipe: cancelling");
                    cancel.store(true, Ordering::Release);
                    return;
                }
                Err(LinkError::Failed(e)) => {
                    tracing::warn!(error = %e, "pipe read failed: cancelling");
                    cancel.store(true, Ordering::Release);
                    return;
                }
            }
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{collections::VecDeque, sync::Mutex};

    use dm_core::ids::JobId;

    use super::*;

    /// Scripted incoming messages; records what the helper sent.
    #[derive(Default)]
    pub(crate) struct FakeLink {
        pub incoming: Mutex<VecDeque<Result<ToHelper, LinkError>>>,
        pub sent: Mutex<Vec<FromHelper>>,
    }

    impl AppLink for FakeLink {
        fn send(&self, message: &FromHelper) -> Result<(), String> {
            self.sent.lock().expect("lock").push(message.clone());
            Ok(())
        }
        fn receive(&self, _timeout: Duration) -> Result<Option<ToHelper>, LinkError> {
            match self.incoming.lock().expect("lock").pop_front() {
                Some(r) => r.map(Some),
                None => Err(LinkError::Closed),
            }
        }
    }

    const NONCE: &str = "0123456789abcdef0123456789abcdef";

    fn job() -> HelperJob {
        HelperJob {
            protocol: HELPER_PROTOCOL_VERSION,
            job_id: JobId("j".into()),
            restore_point_description: "d".into(),
            language: dm_core::lang::Language::Tr,
            proceed_without_restore_point: false,
            items: vec![],
        }
    }

    fn link(messages: Vec<ToHelper>) -> FakeLink {
        let link = FakeLink::default();
        *link.incoming.lock().expect("lock") = messages.into_iter().map(Ok).collect();
        link
    }

    #[test]
    fn the_exchange_follows_the_contract() {
        let l = link(vec![
            ToHelper::Hello {
                protocol: HELPER_PROTOCOL_VERSION,
                nonce: NONCE.into(),
            },
            ToHelper::Job { job: job() },
        ]);
        assert_eq!(handshake(&l, NONCE, 77), Ok(job()));
        assert_eq!(
            l.sent.lock().expect("lock").as_slice(),
            [FromHelper::Hello {
                protocol: HELPER_PROTOCOL_VERSION,
                pid: 77
            }]
        );
    }

    #[test]
    fn a_wrong_nonce_or_protocol_gets_no_answer() {
        let wrong_nonce = link(vec![ToHelper::Hello {
            protocol: HELPER_PROTOCOL_VERSION,
            nonce: "f".repeat(32),
        }]);
        assert!(handshake(&wrong_nonce, NONCE, 1).is_err());
        assert!(wrong_nonce.sent.lock().expect("lock").is_empty());
        let wrong_protocol = link(vec![ToHelper::Hello {
            protocol: HELPER_PROTOCOL_VERSION + 1,
            nonce: NONCE.into(),
        }]);
        assert!(handshake(&wrong_protocol, NONCE, 1).is_err());
        assert!(wrong_protocol.sent.lock().expect("lock").is_empty());
        let job_first = link(vec![ToHelper::Job { job: job() }]);
        assert!(handshake(&job_first, NONCE, 1).is_err());
        let no_job = link(vec![
            ToHelper::Hello {
                protocol: HELPER_PROTOCOL_VERSION,
                nonce: NONCE.into(),
            },
            ToHelper::Cancel,
        ]);
        assert!(handshake(&no_job, NONCE, 1).is_err());
        assert!(!same_secret(NONCE, &NONCE[1..]));
    }

    #[test]
    fn cancel_and_a_closed_pipe_set_the_flag() {
        for script in [vec![Ok(ToHelper::Cancel)], vec![Err(LinkError::Closed)]] {
            let l = FakeLink::default();
            *l.incoming.lock().expect("lock") = script.into_iter().collect();
            let cancel = Arc::new(AtomicBool::new(false));
            let done = Arc::new(AtomicBool::new(false));
            let link: Arc<dyn AppLink> = Arc::new(l);
            let handle = watch_cancel(link, Arc::clone(&cancel), Arc::clone(&done));
            // An empty script reads as closed, so the thread ends by itself.
            handle.join().expect("join");
            assert!(cancel.load(Ordering::Acquire));
        }
    }
}
