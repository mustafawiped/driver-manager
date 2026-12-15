//! Pure policy functions: retry and backoff, `Retry-After`, redirect decisions and the size
//! cap. The client calls these; the unit tests below pin them without any network.

use std::time::{Duration, SystemTime};

use dm_core::{error::BlockReason, ipc::HostPurpose};
use url::Url;

use crate::{
    allow::{AllowList, Transport},
    error::{NetError, redact_url},
    rewrite::RewriteTable,
};

/// Retry with backoff for 408, 429, 5xx, network failures and bodies a request's retry
/// check flags (D22). Retries go back to the request's first URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Attempts in total, including the first. At least 1.
    pub max_attempts: u32,
    /// Backoff before retry `n` is `base_delay * 2^(n-1)`, capped at `max_delay`, with
    /// "equal jitter": half fixed, half random.
    pub base_delay: Duration,
    pub max_delay: Duration,
    /// A `Retry-After` up to this long is honoured (the wait is at least that long); a
    /// longer one ends the request with `NetError::RetryAfterTooLong` instead of waiting.
    pub max_retry_after: Duration,
}

impl Default for RetryPolicy {
    /// 4 attempts, 1 s base, 30 s cap, `Retry-After` honoured up to 2 minutes.
    fn default() -> Self {
        Self {
            max_attempts: 4,
            base_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
            max_retry_after: Duration::from_secs(120),
        }
    }
}

/// 408 Request Timeout, 429 Too Many Requests and every 5xx.
pub fn is_retryable_status(status: u16) -> bool {
    status == 408 || status == 429 || (500..=599).contains(&status)
}

/// A `Retry-After` value: delta-seconds or an HTTP date (RFC 9110 10.2.3). A date in the
/// past is zero; anything unparsable is `None` (ignored). An absurdly long number
/// saturates, so it is refused by the cap rather than overflowing.
pub fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Duration::from_secs(
            value.parse::<u64>().unwrap_or(u64::MAX),
        ));
    }
    let when = httpdate::parse_http_date(value).ok()?;
    Some(when.duration_since(now).unwrap_or(Duration::ZERO))
}

/// The backoff before retry number `retry` (1 for the first retry). `jitter` in `[0, 1]`
/// picks a point in the upper half of the exponential delay.
pub fn backoff_delay(policy: &RetryPolicy, retry: u32, jitter: f64) -> Duration {
    let shift = retry.saturating_sub(1).min(20);
    let exp = policy
        .base_delay
        .saturating_mul(1u32 << shift)
        .min(policy.max_delay);
    let half = exp / 2;
    half + half.mul_f64(jitter.clamp(0.0, 1.0))
}

/// What to do after a failed attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RetryDecision {
    /// Wait this long, then try again.
    Retry(Duration),
    /// The server asked for a longer wait than the policy allows.
    RetryAfterTooLong(Duration),
    /// No attempts left.
    Exhausted,
}

pub(crate) fn decide_retry(
    policy: &RetryPolicy,
    attempts_done: u32,
    retry_after: Option<Duration>,
    jitter: f64,
) -> RetryDecision {
    if let Some(wait) = retry_after
        && wait > policy.max_retry_after
    {
        return RetryDecision::RetryAfterTooLong(wait);
    }
    if attempts_done >= policy.max_attempts {
        return RetryDecision::Exhausted;
    }
    let backoff = backoff_delay(policy, attempts_done, jitter);
    RetryDecision::Retry(backoff.max(retry_after.unwrap_or(Duration::ZERO)))
}

pub(crate) fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Everything a redirect decision depends on besides the response itself.
pub(crate) struct HopRules<'a> {
    pub allow: &'a AllowList,
    pub rewrites: &'a RewriteTable,
    pub purpose: HostPurpose,
    pub max_redirects: u8,
    pub transport: Transport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hop {
    /// Not a redirect: this response is the answer.
    Final,
    /// Follow to `url`; `switch_to_get` when the method becomes GET without a body
    /// (303, or 301/302 after a POST, as browsers do).
    Follow { url: Url, switch_to_get: bool },
}

/// Decides one redirect hop. The target is resolved against the current URL, rewritten by
/// the table, then must pass the same allow-list check for the same purpose; otherwise the
/// request fails and nothing is sent to the target.
pub(crate) fn next_hop(
    rules: &HopRules<'_>,
    current: &Url,
    status: u16,
    location: Option<&str>,
    is_post: bool,
    hops_done: u8,
) -> Result<Hop, NetError> {
    if !is_redirect_status(status) {
        return Ok(Hop::Final);
    }
    let bad = || NetError::BadRedirect {
        url: redact_url(current),
    };
    let location = location.map(str::trim).filter(|l| !l.is_empty());
    let target = current.join(location.ok_or_else(bad)?).map_err(|_| bad())?;
    if hops_done >= rules.max_redirects {
        return Err(NetError::TooManyRedirects {
            url: redact_url(current),
        });
    }
    let target = rules.rewrites.apply(target);
    rules
        .allow
        .check_with(&target, rules.purpose, rules.transport)
        .map_err(|reason| NetError::Blocked {
            url: redact_url(&target),
            reason: match reason {
                BlockReason::NotHttps => BlockReason::NotHttps,
                _ => BlockReason::RedirectNotAllowed,
            },
        })?;
    let switch_to_get = status == 303 || (is_post && matches!(status, 301 | 302));
    Ok(Hop::Follow {
        url: target,
        switch_to_get,
    })
}

/// True when a declared `Content-Length` is already over the cap.
pub(crate) fn content_length_exceeds(content_length: Option<u64>, limit: u64) -> bool {
    content_length.is_some_and(|len| len > limit)
}

/// True when `received` bytes so far plus a `next` chunk would pass the cap.
pub(crate) fn chunk_exceeds(received: usize, next: usize, limit: u64) -> bool {
    (received as u64).saturating_add(next as u64) > limit
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = "www.catalog.update.microsoft.com";

    fn policy() -> RetryPolicy {
        RetryPolicy::default()
    }

    #[test]
    fn retryable_statuses() {
        for s in [408, 429, 500, 502, 503, 504, 599] {
            assert!(is_retryable_status(s), "{s}");
        }
        for s in [200, 204, 301, 302, 304, 400, 401, 403, 404, 410, 600] {
            assert!(!is_retryable_status(s), "{s}");
        }
    }

    #[test]
    fn retry_after_parsing() {
        let now = httpdate::parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
        assert_eq!(
            parse_retry_after("120", now),
            Some(Duration::from_secs(120))
        );
        assert_eq!(parse_retry_after(" 0 ", now), Some(Duration::ZERO));
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:30 GMT", now),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:00:00 GMT", now),
            Some(Duration::ZERO)
        );
        assert_eq!(
            parse_retry_after("99999999999999999999999", now),
            Some(Duration::from_secs(u64::MAX))
        );
        for bad in ["", "-1", "1.5", "soon", "Wed, 99 Foo 2015"] {
            assert_eq!(parse_retry_after(bad, now), None, "{bad:?}");
        }
    }

    #[test]
    fn backoff_grows_is_capped_and_jittered_within_bounds() {
        let p = policy();
        assert_eq!(backoff_delay(&p, 1, 0.0), Duration::from_millis(500));
        assert_eq!(backoff_delay(&p, 1, 1.0), Duration::from_secs(1));
        assert_eq!(backoff_delay(&p, 2, 1.0), Duration::from_secs(2));
        assert_eq!(backoff_delay(&p, 3, 0.0), Duration::from_secs(2));
        assert_eq!(backoff_delay(&p, 30, 1.0), Duration::from_secs(30));
        assert_eq!(backoff_delay(&p, u32::MAX, 0.0), Duration::from_secs(15));
        // Out-of-range jitter is clamped.
        assert_eq!(backoff_delay(&p, 1, 7.0), Duration::from_secs(1));
        for i in 0..=10 {
            let d = backoff_delay(&p, 4, f64::from(i) / 10.0);
            assert!(d >= Duration::from_secs(4) && d <= Duration::from_secs(8));
        }
    }

    #[test]
    fn retry_decisions() {
        let p = policy();
        assert_eq!(
            decide_retry(&p, 1, None, 1.0),
            RetryDecision::Retry(Duration::from_secs(1))
        );
        // Retry-After wins over a shorter backoff...
        assert_eq!(
            decide_retry(&p, 1, Some(Duration::from_secs(10)), 1.0),
            RetryDecision::Retry(Duration::from_secs(10))
        );
        // ...but never shortens it.
        assert_eq!(
            decide_retry(&p, 3, Some(Duration::ZERO), 1.0),
            RetryDecision::Retry(Duration::from_secs(4))
        );
        assert_eq!(
            decide_retry(&p, 1, Some(Duration::from_secs(121)), 0.0),
            RetryDecision::RetryAfterTooLong(Duration::from_secs(121))
        );
        assert_eq!(decide_retry(&p, 4, None, 0.0), RetryDecision::Exhausted);
        let once = RetryPolicy {
            max_attempts: 1,
            ..p
        };
        assert_eq!(decide_retry(&once, 1, None, 0.0), RetryDecision::Exhausted);
    }

    fn rules<'a>(
        allow: &'a AllowList,
        rewrites: &'a RewriteTable,
        purpose: HostPurpose,
    ) -> HopRules<'a> {
        HopRules {
            allow,
            rewrites,
            purpose,
            max_redirects: 5,
            transport: Transport::Https,
        }
    }

    fn allow() -> AllowList {
        AllowList::new([
            (CATALOG, HostPurpose::Metadata),
            (
                "catalog.s.download.windowsupdate.com",
                HostPurpose::Download,
            ),
        ])
        .unwrap()
    }

    fn here() -> Url {
        Url::parse("https://www.catalog.update.microsoft.com/DownloadDialog.aspx").unwrap()
    }

    #[test]
    fn non_redirects_are_final() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let rules = rules(&a, &r, HostPurpose::Metadata);
        for s in [200, 204, 304, 300, 305, 404] {
            assert_eq!(
                next_hop(&rules, &here(), s, Some("/x"), false, 0).unwrap(),
                Hop::Final
            );
        }
    }

    #[test]
    fn relative_and_absolute_redirects_on_allowed_hosts_are_followed() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let rules = rules(&a, &r, HostPurpose::Metadata);
        assert_eq!(
            next_hop(
                &rules,
                &here(),
                302,
                Some("/ErrorInline.aspx?id=1"),
                false,
                0
            )
            .unwrap(),
            Hop::Follow {
                url: Url::parse("https://www.catalog.update.microsoft.com/ErrorInline.aspx?id=1")
                    .unwrap(),
                switch_to_get: false
            }
        );
        assert_eq!(
            next_hop(
                &rules,
                &here(),
                307,
                Some("https://www.catalog.update.microsoft.com/b"),
                true,
                4
            )
            .unwrap(),
            Hop::Follow {
                url: Url::parse("https://www.catalog.update.microsoft.com/b").unwrap(),
                switch_to_get: false
            }
        );
    }

    #[test]
    fn method_switches_like_a_browser() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let rules = rules(&a, &r, HostPurpose::Metadata);
        let switched = |status, post| match next_hop(&rules, &here(), status, Some("/n"), post, 0) {
            Ok(Hop::Follow { switch_to_get, .. }) => switch_to_get,
            other => panic!("{other:?}"),
        };
        assert!(switched(303, false));
        assert!(switched(303, true));
        assert!(switched(301, true));
        assert!(switched(302, true));
        assert!(!switched(302, false));
        assert!(!switched(307, true));
        assert!(!switched(308, true));
    }

    #[test]
    fn redirects_off_the_list_or_to_plaintext_are_refused() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let meta = rules(&a, &r, HostPurpose::Metadata);
        let reason = |rules: &HopRules<'_>, loc: &str| {
            next_hop(rules, &here(), 302, Some(loc), false, 0)
                .unwrap_err()
                .block_reason()
        };
        assert_eq!(
            reason(&meta, "https://evil.example.com/"),
            Some(BlockReason::RedirectNotAllowed)
        );
        assert_eq!(
            reason(&meta, "http://www.catalog.update.microsoft.com/x"),
            Some(BlockReason::NotHttps)
        );
        assert_eq!(
            reason(&meta, "https://www.catalog.update.microsoft.com:444/x"),
            Some(BlockReason::RedirectNotAllowed)
        );
        // Same host, wrong purpose: the download host is not a metadata host.
        assert_eq!(
            reason(&meta, "https://catalog.s.download.windowsupdate.com/a.cab"),
            Some(BlockReason::RedirectNotAllowed)
        );
        assert_eq!(
            reason(&meta, "//evil.example.com/x"),
            Some(BlockReason::RedirectNotAllowed)
        );
    }

    #[test]
    fn redirect_targets_are_rewritten_before_the_check() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let dl = rules(&a, &r, HostPurpose::Download);
        assert_eq!(
            next_hop(
                &dl,
                &here(),
                302,
                Some("http://download.windowsupdate.com/d/a.cab"),
                false,
                0
            )
            .unwrap(),
            Hop::Follow {
                url: Url::parse("https://catalog.s.download.windowsupdate.com/d/a.cab").unwrap(),
                switch_to_get: false
            }
        );
        // Without the rule the same Location is plaintext and refused.
        let none = RewriteTable::empty();
        let dl = rules(&a, &none, HostPurpose::Download);
        assert_eq!(
            next_hop(
                &dl,
                &here(),
                302,
                Some("http://download.windowsupdate.com/d/a.cab"),
                false,
                0
            )
            .unwrap_err()
            .block_reason(),
            Some(BlockReason::NotHttps)
        );
    }

    #[test]
    fn hop_limit_and_missing_location() {
        let (a, r) = (allow(), RewriteTable::builtin());
        let rules = rules(&a, &r, HostPurpose::Metadata);
        assert!(matches!(
            next_hop(&rules, &here(), 302, Some("/x"), false, 5),
            Err(NetError::TooManyRedirects { .. })
        ));
        assert!(matches!(
            next_hop(&rules, &here(), 302, None, false, 0),
            Err(NetError::BadRedirect { .. })
        ));
        assert!(matches!(
            next_hop(&rules, &here(), 301, Some("  "), false, 0),
            Err(NetError::BadRedirect { .. })
        ));
        assert!(matches!(
            next_hop(&rules, &here(), 301, Some("https://[::1"), false, 0),
            Err(NetError::BadRedirect { .. })
        ));
    }

    #[test]
    fn size_cap() {
        assert!(!content_length_exceeds(None, 10));
        assert!(!content_length_exceeds(Some(10), 10));
        assert!(content_length_exceeds(Some(11), 10));
        assert!(!chunk_exceeds(5, 5, 10));
        assert!(chunk_exceeds(5, 6, 10));
        assert!(chunk_exceeds(usize::MAX, usize::MAX, u64::MAX - 1));
    }
}
