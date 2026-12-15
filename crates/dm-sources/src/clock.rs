//! Wall-clock time as the sources record it: RFC 3339 UTC with whole seconds, for example
//! `2026-12-10T10:00:00Z`. Every timestamp has the same width, so two of them compare
//! correctly as strings (oldest "data as of" first).

use std::time::{Duration, Instant};

use dm_core::{platform::Budget, search::StopReason};
use time::{
    OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339, macros::format_description,
};

pub(crate) fn now_utc() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

/// `t` as `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn rfc3339(t: OffsetDateTime) -> String {
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");
    t.to_offset(UtcOffset::UTC)
        .format(&format)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

pub(crate) fn now_rfc3339() -> String {
    rfc3339(now_utc())
}

pub(crate) fn parse_rfc3339(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &Rfc3339).ok()
}

/// The older of two optional timestamps in the format above.
pub(crate) fn oldest(a: Option<String>, b: Option<&str>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) if b < a.as_str() => Some(b.to_owned()),
        (Some(a), _) => Some(a),
        (None, b) => b.map(str::to_owned),
    }
}

/// Completes when `budget` says stop (cancel or deadline), with the reason. Used as the
/// cancel future of a network request, so a request in flight ends with the budget.
pub(crate) async fn until_stopped(budget: &Budget) -> StopReason {
    loop {
        let now = Instant::now();
        if let Some(reason) = budget.stop_reason(now) {
            return reason;
        }
        let wait = budget
            .deadline
            .saturating_duration_since(now)
            .min(Duration::from_millis(100))
            .max(Duration::from_millis(1));
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_have_one_width_and_order_as_strings() {
        let t = OffsetDateTime::from_unix_timestamp(1_765_360_800).unwrap();
        assert_eq!(rfc3339(t), "2025-12-10T10:00:00Z");
        let later = rfc3339(t + time::Duration::seconds(5));
        assert!(rfc3339(t) < later);
        assert_eq!(parse_rfc3339(&later), Some(t + time::Duration::seconds(5)));
        assert_eq!(
            oldest(Some(later.clone()), Some("2025-12-10T10:00:00Z")).as_deref(),
            Some("2025-12-10T10:00:00Z")
        );
        assert_eq!(oldest(None, Some(&later)), Some(later.clone()));
        assert_eq!(oldest(Some(later.clone()), None), Some(later));
    }
}
