//! The app's pipeline: inventory and status (Phase 2), search fan-out, matching and
//! explanations (Phase 3), plans, jobs, history and log reading (Phase 4). Platform access
//! goes only through the `dm-core` traits, so everything here runs against fakes in tests.
//! The Tauri commands of Phase 4 call [`jobs::Jobs`].

#![forbid(unsafe_code)]

pub mod explain;
pub mod extract;
pub mod fetch;
pub mod history;
pub mod inf;
pub mod inventory;
pub mod jobs;
pub mod links;
pub mod logs;
pub mod matching;
pub mod package;
pub mod persist;
pub mod plan;
pub mod recheck;
pub mod search;
pub mod settings;
pub mod status;
#[cfg(test)]
mod testkit;

/// Now, UTC, to the second, as RFC 3339.
pub(crate) fn now_rfc3339() -> String {
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};
    let now = OffsetDateTime::now_utc();
    let now = now.replace_nanosecond(0).unwrap_or(now);
    now.format(&Rfc3339)
        .unwrap_or_else(|_| now.unix_timestamp().to_string())
}
