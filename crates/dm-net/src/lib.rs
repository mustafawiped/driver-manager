//! The allow-listed HTTPS client every driver source uses (ARCHITECTURE.md 5, 9.10, 11.1).
//!
//! Metadata requests (GET and form POST of small HTML, JSON and XML responses) go through
//! [`NetClient::send`]; package downloads, with resume and the published hashes checked
//! while the body streams, through [`NetClient::download`] (Phase 4, `download.rs`).
//!
//! Rules enforced on every request and every redirect hop, before anything is sent:
//!
//! - the [`RewriteTable`] runs first: explicit rules turn official `http://` links (and the
//!   Windows Update download hosts) into `https://` URLs (D36). Nothing else is upgraded;
//! - then the [`AllowList`] check: scheme `https`, port 443, no user info, an exact host
//!   name allowed for the request's [`HostPurpose`]. Link-out hosts are never fetched;
//! - redirects are handled here, never by `reqwest`, so each hop passes the same check,
//!   at most 5 hops; [`Request::no_redirects`] returns the 3xx itself;
//! - a size cap (64 MiB at most), connect and per-attempt timeouts, a per-host concurrency
//!   limit with jittered spacing, and retries with backoff on 408, 429, 5xx, network
//!   failures and bodies a [`RetryCheck`] flags, honouring `Retry-After` up to a bound.
//!
//! Logging: one `net.request` span per HTTP exchange with `client`, `method`, `host`,
//! `path`, `attempt`, `hop`, `status`, `bytes` and `elapsed_ms`. Query strings, form
//! values and full URLs are never logged (they carry hardware IDs).
//!
//! ```no_run
//! # async fn demo(rows: &[dm_core::ipc::AllowedHost]) -> Result<(), dm_net::NetError> {
//! use dm_core::ids::SourceId;
//! use dm_net::{AllowList, HostLimits, NetClient, NetConfig, Request, Url};
//!
//! let allow = AllowList::for_source(rows, SourceId::MicrosoftUpdateCatalog)?;
//! let config = NetConfig { label: "catalog", ..NetConfig::default() }
//!     .with_host_limits("www.catalog.update.microsoft.com", HostLimits::catalog(1));
//! let client = NetClient::new(allow, config)?;
//! let url = Url::parse_with_params(
//!     "https://www.catalog.update.microsoft.com/Search.aspx",
//!     &[("q", r"PCI\VEN_10EC&DEV_8168")],
//! )
//! .map_err(|e| dm_net::NetError::InvalidRequest(e.to_string()))?;
//! let page = client
//!     .send(Request::get(url).retry_when(|r| r.text().is_ok_and(|t| t.contains("8DDD0010"))))
//!     .await?;
//! let _html = page.text()?;
//! # Ok(())
//! # }
//! ```
#![forbid(unsafe_code)]

mod allow;
mod client;
mod download;
mod error;
mod gate;
mod policy;
mod request;
mod rewrite;
mod stream;

#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod loopback_tests;
#[cfg(test)]
mod stream_tests;
#[cfg(test)]
mod testing;

pub use allow::AllowList;
pub use client::{DEFAULT_MAX_REDIRECTS, METADATA_MAX_BYTES, NetClient, NetConfig, USER_AGENT};
pub use dm_core::ipc::HostPurpose;
pub use download::{
    DEFAULT_ATTEMPT_TIMEOUT, DEFAULT_IDLE_TIMEOUT, DOWNLOAD_MAX_BYTES, DownloadProgress,
    DownloadRequest, Downloaded, normalize_hashes, part_path,
};
pub use error::{NetError, redact_url};
pub use gate::HostLimits;
pub use policy::{RetryPolicy, backoff_delay, is_retryable_status, parse_retry_after};
pub use request::{RedirectMode, Request, Response, RetryCheck, SecretValue, Validators};
pub use rewrite::{CATALOG_DOWNLOAD_HOST, RewriteRule, RewriteTable};
pub use stream::{
    CancelSignal, STREAM_ERROR_BODY_MAX, STREAM_IDLE_TIMEOUT, STREAM_MAX_DURATION, StreamResponse,
};
pub use url::Url;
