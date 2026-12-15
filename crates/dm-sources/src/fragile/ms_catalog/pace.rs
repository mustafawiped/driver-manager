//! Pacing of Catalog searches (`Search.aspx`).
//!
//! Measured on 2026-12-15: the Catalog answers about 20 searches sent one after another
//! within a minute, then only its search header (no results part, no "no results" text)
//! for every query, until it has had about a minute without searches. Spaced 4 or 6
//! seconds apart it still stopped every few minutes (about 4 searches a minute over a
//! whole Detailed check), and answered again after 2 minutes (1 minute was too short).
//! Details pages (`ScopedViewInline.aspx`) do not count: 25 in a row left searches working. 0.1.1 read that page
//! as "no results" and cached it. Searches are therefore spaced out, and a header-only page
//! for a query without braces makes every search wait before the Catalog is asked again.

use std::time::{Duration, Instant};

/// The least time between two searches (10 a minute): short bursts stay under the
/// Catalog's limit, and the holds below absorb the rest.
pub(crate) const SEARCH_SPACING: Duration = Duration::from_secs(6);
/// The first wait after a header-only page; each one after it in the same search doubles,
/// up to `MAX_COOLDOWN`.
pub(crate) const FIRST_COOLDOWN: Duration = Duration::from_secs(120);
pub(crate) const MAX_COOLDOWN: Duration = Duration::from_secs(300);
/// The longest one search waits for the Catalog to answer again; after it the page counts
/// as an incident (the device stays partly covered).
pub(crate) const MAX_THROTTLE_WAIT: Duration = Duration::from_secs(15 * 60);

/// When the next search may be sent. Shared by every search of one adapter.
#[derive(Debug, Default)]
pub(crate) struct SearchGate {
    next: Option<Instant>,
}

impl SearchGate {
    /// Takes the next slot: how long to wait from `now` before sending.
    pub(crate) fn reserve(&mut self, now: Instant) -> Duration {
        let at = self.next.map_or(now, |next| next.max(now));
        self.next = Some(at + SEARCH_SPACING);
        at - now
    }

    /// The Catalog is limiting searches: none before `now + cooldown`.
    pub(crate) fn hold(&mut self, now: Instant, cooldown: Duration) {
        let until = now + cooldown;
        self.next = Some(self.next.map_or(until, |next| next.max(until)));
    }
}

/// The wait after `previous` (none yet: `FIRST_COOLDOWN`).
pub(crate) fn next_cooldown(previous: Option<Duration>) -> Duration {
    previous.map_or(FIRST_COOLDOWN, |d| (d * 2).min(MAX_COOLDOWN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_are_spaced_out() {
        let t0 = Instant::now();
        let mut gate = SearchGate::default();
        assert_eq!(gate.reserve(t0), Duration::ZERO);
        assert_eq!(gate.reserve(t0), SEARCH_SPACING);
        assert_eq!(gate.reserve(t0), SEARCH_SPACING * 2);
        // After a quiet spell the next search goes at once.
        assert_eq!(gate.reserve(t0 + Duration::from_secs(60)), Duration::ZERO);
    }

    #[test]
    fn a_hold_delays_every_search_and_never_shortens_a_wait() {
        let t0 = Instant::now();
        let mut gate = SearchGate::default();
        gate.reserve(t0);
        gate.hold(t0, FIRST_COOLDOWN);
        assert_eq!(gate.reserve(t0), FIRST_COOLDOWN);
        assert_eq!(gate.reserve(t0), FIRST_COOLDOWN + SEARCH_SPACING);
        gate.hold(t0, Duration::from_secs(1));
        assert_eq!(gate.reserve(t0), FIRST_COOLDOWN + SEARCH_SPACING * 2);
    }

    #[test]
    fn cooldowns_double_up_to_the_cap() {
        let c1 = next_cooldown(None);
        assert_eq!(c1, Duration::from_secs(120));
        assert_eq!(next_cooldown(Some(c1)), Duration::from_secs(240));
        assert_eq!(next_cooldown(Some(Duration::from_secs(240))), MAX_COOLDOWN);
        assert_eq!(next_cooldown(Some(Duration::from_secs(200))), MAX_COOLDOWN);
        assert_eq!(next_cooldown(Some(MAX_COOLDOWN)), MAX_COOLDOWN);
    }
}
