//! The one dedicated SetupAPI thread (D37, ARCHITECTURE.md 17). The Driver Store list and
//! the ranking oracle run their SetupAPI work here, one job at a time, so no `HDEVINFO` is
//! ever used by two threads. The only call another thread makes on a device information set
//! is `SetupDiCancelDriverInfoSearch`, which exists for exactly that ([`CancelSlot`]).

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use dm_core::{error::PlatformError, platform::Budget};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    HDEVINFO, SetupDiCancelDriverInfoSearch,
};

/// How often a waiting caller checks its budget.
const WATCH_TICK: Duration = Duration::from_millis(25);

/// `ERROR_INTERNAL_ERROR`: the thread could not start or a job died.
const ERROR_INTERNAL_ERROR: u32 = 1359;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct SetupApiThread {
    jobs: Mutex<Sender<Job>>,
}

static THREAD: OnceLock<Option<SetupApiThread>> = OnceLock::new();

fn thread() -> Option<&'static SetupApiThread> {
    THREAD
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let spawned = std::thread::Builder::new()
                .name("dm-setupapi".into())
                .spawn(move || {
                    for job in rx {
                        // A panicking job loses its own reply (the caller sees a closed
                        // channel); the thread keeps serving the others.
                        if catch_unwind(AssertUnwindSafe(job)).is_err() {
                            tracing::error!("a SetupAPI job panicked");
                        }
                    }
                });
            match spawned {
                Ok(_) => Some(SetupApiThread {
                    jobs: Mutex::new(tx),
                }),
                Err(e) => {
                    tracing::error!(error = %e, "cannot start the SetupAPI thread");
                    None
                }
            }
        })
        .as_ref()
}

fn internal(api: &'static str, message: &str) -> PlatformError {
    PlatformError {
        api,
        code: ERROR_INTERNAL_ERROR,
        message: message.to_owned(),
    }
}

/// Queues `job` on the SetupAPI thread and returns the channel its result arrives on.
fn submit<T: Send + 'static>(
    api: &'static str,
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<Receiver<T>, PlatformError> {
    let thread = thread().ok_or_else(|| internal(api, "the SetupAPI thread is not running"))?;
    let (tx, rx) = mpsc::sync_channel(1);
    let job: Job = Box::new(move || {
        // The caller may have stopped waiting; a failed send is fine.
        let _ = tx.send(job());
    });
    thread
        .jobs
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(job)
        .map_err(|_| internal(api, "the SetupAPI thread has stopped"))?;
    Ok(rx)
}

/// Runs `job` on the SetupAPI thread and waits for it without a time limit.
pub(crate) fn run<T: Send + 'static>(
    api: &'static str,
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, PlatformError> {
    submit(api, job)?
        .recv()
        .map_err(|_| internal(api, "the SetupAPI job failed"))
}

/// Runs `job` on the SetupAPI thread while this thread watches `budget`. When the budget
/// stops the work, this thread cancels the driver search through `slot` and returns
/// `PlatformError::stopped` at once; the job finishes on its own and its result is dropped.
pub(crate) fn run_watched<T: Send + 'static>(
    api: &'static str,
    budget: &Budget,
    slot: Arc<CancelSlot>,
    job: impl FnOnce() -> Result<T, PlatformError> + Send + 'static,
) -> Result<T, PlatformError> {
    let rx = submit(api, job)?;
    loop {
        match rx.recv_timeout(WATCH_TICK) {
            Ok(result) => return result,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(internal(api, "the SetupAPI job failed"));
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(reason) = budget.stop_reason(Instant::now()) {
                    slot.cancel();
                    return Err(PlatformError::stopped(api, reason));
                }
            }
        }
    }
}

/// The device information set a job is building a driver list on, so that a watchdog on
/// another thread can cancel the search. The owner clears the slot before it destroys the
/// set, under the same lock the watchdog holds while it cancels, so the watchdog never
/// passes a destroyed handle.
#[derive(Debug, Default)]
pub(crate) struct CancelSlot {
    handle: Mutex<Option<isize>>,
    cancelled: AtomicBool,
}

impl CancelSlot {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Called by the owner after it created `set`. A slot cancelled before it was armed
    /// stays cancelled; the job checks [`CancelSlot::is_cancelled`] before each step.
    pub(crate) fn arm(&self, set: HDEVINFO) {
        *self.handle.lock().unwrap_or_else(PoisonError::into_inner) = Some(set.0);
    }

    /// Called by the owner before it destroys the set.
    pub(crate) fn disarm(&self) {
        *self.handle.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Called by the watchdog.
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        let handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(set) = *handle {
            // SAFETY: `set` is a live device information set: its owner clears the slot,
            // under this lock, before destroying it. SetupDiCancelDriverInfoSearch is the
            // documented call for cancelling, from another thread, a driver search running
            // on that set; it fails harmlessly when no search is running.
            let result = unsafe { SetupDiCancelDriverInfoSearch(HDEVINFO(set)) };
            match result {
                Ok(()) => tracing::info!("driver search cancelled"),
                Err(e) => tracing::debug!(error = %e, "no driver search to cancel"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_run_in_order_on_one_thread() {
        let first = run("test", || std::thread::current().id()).expect("job");
        let second = run("test", || std::thread::current().id()).expect("job");
        assert_eq!(first, second);
        assert_ne!(first, std::thread::current().id());
    }

    #[test]
    fn a_panicking_job_fails_alone() {
        let failed = run("test", || -> u32 { panic!("boom") });
        assert_eq!(failed.unwrap_err().code, ERROR_INTERNAL_ERROR);
        assert_eq!(run("test", || 7).expect("job"), 7);
    }

    #[test]
    fn the_watchdog_stops_a_job_at_its_deadline() {
        let budget = Budget::new(Arc::new(AtomicBool::new(false)), Instant::now());
        let slot = CancelSlot::new();
        let started = Instant::now();
        let result = run_watched("test", &budget, Arc::clone(&slot), || {
            std::thread::sleep(Duration::from_millis(300));
            Ok(())
        });
        let err = result.unwrap_err();
        assert_eq!(err.code, PlatformError::TIMED_OUT);
        assert!(slot.is_cancelled());
        assert!(started.elapsed() < Duration::from_millis(250));
    }
}
