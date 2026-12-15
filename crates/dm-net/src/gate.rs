//! Per-host politeness (D22, D37): a concurrency limit and a jittered minimum spacing
//! between request starts. A retryable failure pushes the host's next start back, so a
//! struggling host gets a pause from every request, not only the one that failed.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::error::NetError;

/// Limits for one host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostLimits {
    /// Requests in flight at once (connect to end of body). At least 1.
    pub max_concurrent: usize,
    /// Minimum time between two request starts.
    pub min_spacing: Duration,
    /// A random extra wait in `[0, jitter]` added to each spacing.
    pub jitter: Duration,
}

impl HostLimits {
    pub const fn new(max_concurrent: usize, min_spacing: Duration, jitter: Duration) -> Self {
        Self {
            max_concurrent,
            min_spacing,
            jitter,
        }
    }

    /// The Microsoft Update Catalog (D22, research/benchmark_plan.md "Catalog politeness"):
    /// `concurrency` requests at once, clamped to 1 (the default) or 2 (the opt-in setting),
    /// and starts 2 to 3 s apart. The Catalog publishes no rate terms, so this is a
    /// self-imposed rule.
    pub fn catalog(concurrency: u8) -> Self {
        Self::new(
            usize::from(concurrency.clamp(1, 2)),
            Duration::from_secs(2),
            Duration::from_secs(1),
        )
    }
}

impl Default for HostLimits {
    /// 2 at once, starts 250 to 500 ms apart.
    fn default() -> Self {
        Self::new(2, Duration::from_millis(250), Duration::from_millis(250))
    }
}

/// The start time for the next request and the host's new "next free" time.
pub(crate) fn reserve_slot(
    now: Instant,
    next_free: Instant,
    limits: &HostLimits,
    jitter_unit: f64,
) -> (Instant, Instant) {
    let start = now.max(next_free);
    let gap = limits.min_spacing + limits.jitter.mul_f64(jitter_unit.clamp(0.0, 1.0));
    (start, start + gap)
}

struct Gate {
    limits: HostLimits,
    permits: Arc<Semaphore>,
    next_free: Mutex<Instant>,
}

pub(crate) struct HostGates {
    default: HostLimits,
    overrides: Vec<(String, HostLimits)>,
    gates: Mutex<HashMap<String, Arc<Gate>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while holding these locks leaves plain data behind; keep going.
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl HostGates {
    /// `overrides` hosts must already be normalized (lowercase).
    pub(crate) fn new(default: HostLimits, overrides: Vec<(String, HostLimits)>) -> Self {
        Self {
            default,
            overrides,
            gates: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn limits_for(&self, host: &str) -> HostLimits {
        self.overrides
            .iter()
            .find(|(h, _)| h.eq_ignore_ascii_case(host))
            .map_or(self.default, |(_, l)| *l)
    }

    fn gate(&self, host: &str) -> Arc<Gate> {
        let key = host.to_ascii_lowercase();
        let mut gates = lock(&self.gates);
        Arc::clone(gates.entry(key).or_insert_with(|| {
            let limits = self.limits_for(host);
            Arc::new(Gate {
                limits,
                permits: Arc::new(Semaphore::new(limits.max_concurrent.max(1))),
                next_free: Mutex::new(Instant::now()),
            })
        }))
    }

    /// Waits for a free slot on `host`, then for its spacing. The permit is held until the
    /// response body is read. Dropping the future gives everything back.
    pub(crate) async fn acquire(&self, host: &str) -> Result<OwnedSemaphorePermit, NetError> {
        let gate = self.gate(host);
        let permit = Arc::clone(&gate.permits)
            .acquire_owned()
            .await
            .map_err(|_| NetError::InvalidRequest("host gate closed".into()))?;
        let start = {
            let mut next = lock(&gate.next_free);
            let (start, new_next) =
                reserve_slot(Instant::now(), *next, &gate.limits, fastrand::f64());
            *next = new_next;
            start
        };
        tokio::time::sleep_until(tokio::time::Instant::from_std(start)).await;
        Ok(permit)
    }

    /// No new request to `host` starts before `until`.
    pub(crate) fn push_back(&self, host: &str, until: Instant) {
        let gate = self.gate(host);
        let mut next = lock(&gate.next_free);
        if *next < until {
            *next = until;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_spaced_with_bounded_jitter() {
        let limits = HostLimits::new(1, Duration::from_millis(100), Duration::from_millis(50));
        let t0 = Instant::now();
        // Idle host: start now.
        let (s, n) = reserve_slot(t0, t0 - Duration::from_secs(1), &limits, 0.0);
        assert_eq!(s, t0);
        assert_eq!(n, t0 + Duration::from_millis(100));
        // Busy host: start at its next free time, then add spacing plus jitter.
        let (s2, n2) = reserve_slot(t0, n, &limits, 1.0);
        assert_eq!(s2, n);
        assert_eq!(n2, n + Duration::from_millis(150));
        let (_, n3) = reserve_slot(t0, t0, &limits, 9.0);
        assert_eq!(n3, t0 + Duration::from_millis(150));
    }

    #[test]
    fn catalog_limits_clamp_concurrency() {
        assert_eq!(HostLimits::catalog(0).max_concurrent, 1);
        assert_eq!(HostLimits::catalog(1).max_concurrent, 1);
        assert_eq!(HostLimits::catalog(2).max_concurrent, 2);
        assert_eq!(HostLimits::catalog(9).max_concurrent, 2);
        assert_eq!(HostLimits::catalog(1).min_spacing, Duration::from_secs(2));
    }

    #[test]
    fn overrides_are_per_host() {
        let gates = HostGates::new(
            HostLimits::default(),
            vec![("a.example.com".into(), HostLimits::catalog(1))],
        );
        assert_eq!(gates.limits_for("A.example.com"), HostLimits::catalog(1));
        assert_eq!(gates.limits_for("b.example.com"), HostLimits::default());
    }

    #[tokio::test]
    async fn push_back_delays_the_next_start() {
        let gates = HostGates::new(HostLimits::new(1, Duration::ZERO, Duration::ZERO), vec![]);
        let t0 = Instant::now();
        drop(gates.acquire("a.example.com").await.unwrap());
        gates.push_back("a.example.com", Instant::now() + Duration::from_millis(80));
        drop(gates.acquire("a.example.com").await.unwrap());
        assert!(t0.elapsed() >= Duration::from_millis(80));
        // Another host is unaffected.
        let t1 = Instant::now();
        drop(gates.acquire("b.example.com").await.unwrap());
        assert!(t1.elapsed() < Duration::from_millis(80));
    }
}
