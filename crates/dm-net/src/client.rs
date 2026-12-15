//! [`NetClient`]: the allow-list-enforcing HTTPS client.

use std::{
    fmt,
    future::Future,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use dm_core::{error::BlockReason, ipc::HostPurpose};
use reqwest::header::{
    ACCEPT, CONTENT_TYPE, ETAG, HeaderMap, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED,
    LOCATION, RETRY_AFTER,
};
use tracing::{Instrument, field};
use url::Url;

use crate::{
    allow::{AllowList, Transport, normalize_host},
    error::{NetError, redact_url},
    gate::{HostGates, HostLimits},
    policy::{
        Hop, HopRules, RetryDecision, RetryPolicy, chunk_exceeds, content_length_exceeds,
        decide_retry, is_retryable_status, next_hop, parse_retry_after,
    },
    request::{RedirectMode, Request, Response, Validators},
    rewrite::RewriteTable,
};

/// An honest User-Agent with no personal or machine data (ARCHITECTURE.md 11.1).
pub const USER_AGENT: &str = concat!("DriverManager/", env!("CARGO_PKG_VERSION"), " (Windows)");

/// Size cap for metadata responses (ARCHITECTURE.md 11.1), and the highest
/// `NetConfig::max_body_bytes` this phase accepts.
pub const METADATA_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// Redirect hops allowed by default (ARCHITECTURE.md 11.1).
pub const DEFAULT_MAX_REDIRECTS: u8 = 5;

/// Longest path kept in a log line.
const LOG_PATH_MAX: usize = 200;

/// Client settings. `Default` gives the ARCHITECTURE.md 11.1 values.
#[derive(Debug, Clone)]
pub struct NetConfig {
    /// Names the client in log lines (`client` field), for example `"catalog"`.
    pub label: &'static str,
    /// Sent as `User-Agent`. Default [`USER_AGENT`]; never put personal data here.
    pub user_agent: String,
    /// TCP and TLS connect timeout. Default 15 s.
    pub connect_timeout: Duration,
    /// Total time for one attempt, connect to end of body. Default 60 s.
    pub request_timeout: Duration,
    /// Redirect hops followed in `RedirectMode::Follow`. Default 5, at most 10.
    pub max_redirects: u8,
    /// Size cap for one response body. Default and maximum [`METADATA_MAX_BYTES`].
    pub max_body_bytes: u64,
    pub retry: RetryPolicy,
    /// Limits for hosts without an entry in `host_limits`.
    pub default_limits: HostLimits,
    /// Per-host limits, for example the Catalog host with [`HostLimits::catalog`].
    pub host_limits: Vec<(String, HostLimits)>,
    /// Applied to every URL, and every redirect target, before the allow-list check.
    pub rewrites: RewriteTable,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            label: "net",
            user_agent: USER_AGENT.to_owned(),
            connect_timeout: Duration::from_secs(15),
            request_timeout: Duration::from_secs(60),
            max_redirects: DEFAULT_MAX_REDIRECTS,
            max_body_bytes: METADATA_MAX_BYTES,
            retry: RetryPolicy::default(),
            default_limits: HostLimits::default(),
            host_limits: Vec::new(),
            rewrites: RewriteTable::default(),
        }
    }
}

impl NetConfig {
    /// Adds (or replaces) the limits for one host.
    pub fn with_host_limits(mut self, host: impl Into<String>, limits: HostLimits) -> Self {
        let host = host.into();
        self.host_limits
            .retain(|(h, _)| !h.eq_ignore_ascii_case(&host));
        self.host_limits.push((host, limits));
        self
    }

    fn validated(mut self) -> Result<Self, NetError> {
        let bad = |what: &str| Err(NetError::Config(what.to_owned()));
        if self.user_agent.is_empty() || !self.user_agent.bytes().all(|b| (0x20..0x7f).contains(&b))
        {
            return bad("the User-Agent must be printable ASCII");
        }
        if self.connect_timeout.is_zero() || self.request_timeout.is_zero() {
            return bad("timeouts must be above zero");
        }
        if self.max_redirects > 10 {
            return bad("at most 10 redirect hops");
        }
        if self.max_body_bytes == 0 || self.max_body_bytes > METADATA_MAX_BYTES {
            return bad("the body cap must be between 1 byte and 64 MiB");
        }
        if self.retry.max_attempts == 0 {
            return bad("at least one attempt");
        }
        let limits =
            std::iter::once(&self.default_limits).chain(self.host_limits.iter().map(|(_, l)| l));
        if limits.into_iter().any(|l| l.max_concurrent == 0) {
            return bad("host concurrency must be at least 1");
        }
        for (host, _) in &mut self.host_limits {
            *host = normalize_host(host)?;
        }
        Ok(self)
    }
}

/// The HTTP client every driver source uses. Cheap to clone (shared state behind an `Arc`);
/// clones share connection pools and per-host limits.
///
/// Every request, and every redirect hop, is rewritten by the [`RewriteTable`] and then
/// must pass the [`AllowList`] check for the request's purpose before anything is sent:
/// `https` only, port 443 only, exact host names. Redirects are handled here, never by
/// `reqwest`, so no hop escapes the check. There are no cookies, no `Referer` and no
/// automatic decompression; TLS is the Windows stack (SChannel through `native-tls`) with
/// TLS 1.2 as the minimum; the system proxy is used.
///
/// Cancellation: drop the future returned by [`NetClient::send`] (a source's time budget
/// does this), or pass a cancel future to [`NetClient::send_cancellable`]. Either way the
/// connection, the host slot and any wait are released at once.
///
/// # Tests
///
/// The loopback tests in this crate need a server without a certificate. Production code
/// has no way to turn the HTTPS rule off: the only other transport, plain HTTP to
/// 127.0.0.1, is constructed by a `#[cfg(test)]` constructor that exists only when this
/// crate's own unit tests are compiled, never in a build another crate or the app links.
/// A cargo feature was rejected because any crate in the workspace could enable it, and
/// feature unification would then weaken the shipped client. Even in tests the host names
/// still pass the exact allow-list check; the client resolves the allowed names to
/// 127.0.0.1 and uses no proxy, so a test never reaches the internet.
#[derive(Clone)]
pub struct NetClient {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) http: reqwest::Client,
    pub(crate) allow: AllowList,
    pub(crate) config: NetConfig,
    pub(crate) gates: HostGates,
    pub(crate) transport: Transport,
}

impl fmt::Debug for NetClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NetClient")
            .field("label", &self.inner.config.label)
            .field("allow", &self.inner.allow)
            .finish_non_exhaustive()
    }
}

/// Why one attempt failed in a way that may be retried.
#[derive(Debug)]
enum Cause {
    Status(u16),
    Network(String),
    /// The request's retry check matched a response with this status.
    Flagged(u16),
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(s) => write!(f, "HTTP {s}"),
            Self::Network(d) => write!(f, "network: {d}"),
            Self::Flagged(s) => write!(f, "retry check matched an HTTP {s} response"),
        }
    }
}

#[derive(Debug)]
struct Failure {
    host: String,
    url: String,
    cause: Cause,
    retry_after: Option<Duration>,
}

impl Failure {
    fn into_error(self, attempts: u32) -> NetError {
        match self.cause {
            Cause::Network(detail) => NetError::Network {
                url: self.url,
                attempts,
                detail,
            },
            Cause::Status(status) | Cause::Flagged(status) => NetError::Unavailable {
                url: self.url,
                status,
                attempts,
            },
        }
    }
}

enum AttemptError {
    Retry(Failure),
    Fatal(NetError),
}

/// One HTTP exchange, before redirect handling.
struct Exchange {
    status: u16,
    location: Option<String>,
    retry_after: Option<Duration>,
    content_type: Option<String>,
    validators: Validators,
    body: Vec<u8>,
}

impl NetClient {
    /// The production client: HTTPS on port 443 to the hosts in `allow` only.
    pub fn new(allow: AllowList, config: NetConfig) -> Result<Self, NetError> {
        Self::build(allow, config, Transport::Https)
    }

    /// Plain HTTP to a loopback server at `port`, for this crate's unit tests only (see
    /// "Tests" above). Every allowed host name resolves to 127.0.0.1; no proxy.
    #[cfg(test)]
    pub(crate) fn loopback_for_tests(
        allow: AllowList,
        config: NetConfig,
        port: u16,
    ) -> Result<Self, NetError> {
        Self::build(allow, config, Transport::LoopbackPlain { port })
    }

    fn build(allow: AllowList, config: NetConfig, transport: Transport) -> Result<Self, NetError> {
        let config = config.validated()?;
        let builder = reqwest::Client::builder()
            .tls_backend_native()
            .tls_version_min(reqwest::tls::Version::TLS_1_2)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .referer(false)
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .user_agent(config.user_agent.as_str());
        #[cfg(test)]
        let builder = match transport {
            Transport::Https => builder,
            Transport::LoopbackPlain { port } => {
                let loopback = std::net::SocketAddr::from(([127, 0, 0, 1], port));
                allow
                    .hosts()
                    .fold(builder.https_only(false).no_proxy(), |b, (host, _)| {
                        b.resolve(host, loopback)
                    })
            }
        };
        let http = builder.build().map_err(|e| NetError::Config(describe(e)))?;
        let gates = HostGates::new(config.default_limits, config.host_limits.clone());
        Ok(Self {
            inner: Arc::new(Inner {
                http,
                allow,
                config,
                gates,
                transport,
            }),
        })
    }

    pub fn allow_list(&self) -> &AllowList {
        &self.inner.allow
    }

    pub fn config(&self) -> &NetConfig {
        &self.inner.config
    }

    /// Rewrites `url` with the client's table and checks it for `purpose`, without sending
    /// anything. Sources use this for URLs they store rather than fetch now, for example a
    /// package URL from the Catalog's `DownloadDialog.aspx` (`HostPurpose::Download`), or a
    /// link-out page (`HostPurpose::LinkOut`).
    pub fn normalize_url(&self, url: Url, purpose: HostPurpose) -> Result<Url, NetError> {
        let url = self.inner.config.rewrites.apply(url);
        self.inner
            .allow
            .check_with(&url, purpose, self.inner.transport)
            .map_err(|reason| NetError::Blocked {
                url: redact_url(&url),
                reason,
            })?;
        Ok(url)
    }

    /// Sends `request` with retries, redirects (per its mode) and the size cap. A final
    /// status that is not retryable (2xx, 304, 4xx other than 408/429, or a 3xx in `Manual`
    /// mode) is `Ok`; check [`Response::status`].
    pub async fn send(&self, request: Request) -> Result<Response, NetError> {
        if request.purpose == HostPurpose::LinkOut {
            return Err(NetError::Blocked {
                url: redact_url(&request.url),
                reason: BlockReason::HostNotAllowed,
            });
        }
        let first = self
            .normalize_url(request.url.clone(), request.purpose)
            .inspect_err(|e| {
                tracing::warn!(client = self.inner.config.label, error = %e, "request blocked");
            })?;
        request.check_headers()?;
        let limit = request
            .max_bytes
            .map_or(self.inner.config.max_body_bytes, |m| {
                m.min(self.inner.config.max_body_bytes)
            });
        let policy = self.inner.config.retry;
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            let failure = match self.attempt(&request, &first, attempt, limit).await {
                Ok(response) => {
                    let flagged = request
                        .retry_check
                        .as_ref()
                        .is_some_and(|check| check(&response));
                    if !flagged {
                        return Ok(response);
                    }
                    Failure {
                        host: response.url.host_str().unwrap_or_default().to_owned(),
                        url: redact_url(&response.url),
                        cause: Cause::Flagged(response.status),
                        retry_after: None,
                    }
                }
                Err(AttemptError::Fatal(e)) => {
                    tracing::warn!(client = self.inner.config.label, attempt, error = %e, "request failed");
                    return Err(e);
                }
                Err(AttemptError::Retry(failure)) => failure,
            };
            match decide_retry(&policy, attempt, failure.retry_after, fastrand::f64()) {
                RetryDecision::Retry(delay) => {
                    tracing::info!(
                        client = self.inner.config.label,
                        host = %failure.host,
                        attempt,
                        delay_ms = duration_ms(delay),
                        cause = %failure.cause,
                        "retrying request"
                    );
                    self.inner
                        .gates
                        .push_back(&failure.host, Instant::now() + delay);
                    tokio::time::sleep(delay).await;
                }
                RetryDecision::RetryAfterTooLong(retry_after) => {
                    let e = NetError::RetryAfterTooLong {
                        url: failure.url,
                        retry_after,
                        limit: policy.max_retry_after,
                    };
                    tracing::warn!(client = self.inner.config.label, attempt, error = %e, "request failed");
                    return Err(e);
                }
                RetryDecision::Exhausted => {
                    let e = failure.into_error(attempt);
                    tracing::warn!(client = self.inner.config.label, attempt, error = %e, "request failed");
                    return Err(e);
                }
            }
        }
    }

    /// [`NetClient::send`], ended early with `NetError::Cancelled` when `cancel` completes,
    /// for example `token.cancelled()` or `async { let _ = rx.wait_for(|c| *c).await; }`
    /// for a `tokio::sync::watch` flag (ARCHITECTURE.md 17).
    pub async fn send_cancellable<C>(
        &self,
        request: Request,
        cancel: C,
    ) -> Result<Response, NetError>
    where
        C: Future<Output = ()>,
    {
        tokio::select! {
            biased;
            () = cancel => {
                tracing::info!(client = self.inner.config.label, "request cancelled");
                Err(NetError::Cancelled)
            }
            result = self.send(request) => result,
        }
    }

    /// One attempt: the first URL and any redirect hops.
    async fn attempt(
        &self,
        request: &Request,
        first: &Url,
        attempt: u32,
        limit: u64,
    ) -> Result<Response, AttemptError> {
        let rules = HopRules {
            allow: &self.inner.allow,
            rewrites: &self.inner.config.rewrites,
            purpose: request.purpose,
            max_redirects: self.inner.config.max_redirects,
            transport: self.inner.transport,
        };
        let mut url = first.clone();
        let mut post = request.form.is_some();
        let mut hops: u8 = 0;
        loop {
            let host = url.host_str().unwrap_or_default().to_owned();
            let permit = self
                .inner
                .gates
                .acquire(&host)
                .await
                .map_err(AttemptError::Fatal)?;
            let span = tracing::info_span!(
                "net.request",
                client = self.inner.config.label,
                method = if post { "POST" } else { "GET" },
                host = %host,
                path = %log_path(&url),
                attempt,
                hop = hops,
                status = field::Empty,
                bytes = field::Empty,
                elapsed_ms = field::Empty,
            );
            let exchange = self
                .exchange(request, &url, post, hops == 0, limit)
                .instrument(span)
                .await;
            drop(permit);
            let exchange = exchange?;
            if is_retryable_status(exchange.status) {
                return Err(AttemptError::Retry(Failure {
                    host,
                    url: redact_url(&url),
                    cause: Cause::Status(exchange.status),
                    retry_after: exchange.retry_after,
                }));
            }
            if request.redirects == RedirectMode::Follow {
                let hop = next_hop(
                    &rules,
                    &url,
                    exchange.status,
                    exchange.location.as_deref(),
                    post,
                    hops,
                )
                .map_err(AttemptError::Fatal)?;
                if let Hop::Follow {
                    url: next,
                    switch_to_get,
                } = hop
                {
                    tracing::debug!(
                        client = self.inner.config.label,
                        from_host = %host,
                        to_host = next.host_str().unwrap_or_default(),
                        to_path = %log_path(&next),
                        status = exchange.status,
                        "following redirect"
                    );
                    post &= !switch_to_get;
                    url = next;
                    hops += 1;
                    continue;
                }
            }
            return Ok(Response {
                status: exchange.status,
                url,
                location: exchange.location,
                content_type: exchange.content_type,
                validators: exchange.validators,
                body: exchange.body,
                attempts: attempt,
            });
        }
    }

    /// One HTTP exchange; runs inside the `net.request` span and records its fields.
    async fn exchange(
        &self,
        request: &Request,
        url: &Url,
        post: bool,
        first_hop: bool,
        limit: u64,
    ) -> Result<Exchange, AttemptError> {
        let started = Instant::now();
        let span = tracing::Span::current();
        let retry = |cause: Cause| {
            AttemptError::Retry(Failure {
                host: url.host_str().unwrap_or_default().to_owned(),
                url: redact_url(url),
                cause,
                retry_after: None,
            })
        };

        let http = &self.inner.http;
        let mut builder = if post {
            http.post(url.clone())
        } else {
            http.get(url.clone())
        };
        if let Some(accept) = &request.accept {
            builder = builder.header(ACCEPT, accept.as_str());
        }
        if first_hop {
            if let Some(etag) = &request.validators.etag {
                builder = builder.header(IF_NONE_MATCH, etag.as_str());
            }
            if let Some(since) = &request.validators.last_modified {
                builder = builder.header(IF_MODIFIED_SINCE, since.as_str());
            }
            builder = with_extra_headers(builder, request);
        }
        if post && let Some(json) = &request.json {
            builder = builder
                .header(CONTENT_TYPE, "application/json")
                .body(json.clone());
        }
        if post && let Some(form) = &request.form {
            let body = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(form.iter())
                .finish();
            builder = builder
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(body);
        }
        if let Some(timeout) = request.timeout {
            builder = builder.timeout(timeout);
        }

        let mut response = match builder.send().await {
            Ok(r) => r,
            Err(e) if e.is_builder() => {
                return Err(AttemptError::Fatal(NetError::InvalidRequest(describe(e))));
            }
            Err(e) => {
                let detail = describe(e);
                span.record("elapsed_ms", duration_ms(started.elapsed()));
                tracing::info!(error = %detail, "http request failed");
                return Err(retry(Cause::Network(detail)));
            }
        };

        let status = response.status().as_u16();
        span.record("status", status);
        let headers = response.headers();
        let location = header_string(headers, &LOCATION);
        let retry_after = header_string(headers, &RETRY_AFTER)
            .and_then(|v| parse_retry_after(&v, SystemTime::now()));
        let content_type = header_string(headers, &CONTENT_TYPE);
        let validators = Validators {
            etag: header_string(headers, &ETAG),
            last_modified: header_string(headers, &LAST_MODIFIED),
        };

        let mut body = Vec::new();
        if !is_retryable_status(status) {
            let too_large = || {
                AttemptError::Fatal(NetError::TooLarge {
                    url: redact_url(url),
                    limit,
                })
            };
            let declared = response.content_length();
            if content_length_exceeds(declared, limit) {
                tracing::warn!(status, declared, limit, "response over the size cap");
                return Err(too_large());
            }
            body.reserve(usize::try_from(declared.unwrap_or(0).min(1 << 20)).unwrap_or(0));
            loop {
                match response.chunk().await {
                    Ok(Some(chunk)) => {
                        if chunk_exceeds(body.len(), chunk.len(), limit) {
                            tracing::warn!(status, limit, "response over the size cap");
                            return Err(too_large());
                        }
                        body.extend_from_slice(&chunk);
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let detail = describe(e);
                        span.record("elapsed_ms", duration_ms(started.elapsed()));
                        tracing::info!(status, error = %detail, "http body read failed");
                        return Err(retry(Cause::Network(detail)));
                    }
                }
            }
        }

        let elapsed_ms = duration_ms(started.elapsed());
        span.record("bytes", body.len());
        span.record("elapsed_ms", elapsed_ms);
        tracing::info!(status, bytes = body.len(), elapsed_ms, "http response");
        Ok(Exchange {
            status,
            location,
            retry_after,
            content_type,
            validators,
            body,
        })
    }
}

/// The request's extra and secret headers (first hop only). Secret values are marked
/// sensitive, so `reqwest` and `http` never show them in their own `Debug` output.
pub(crate) fn with_extra_headers(
    mut builder: reqwest::RequestBuilder,
    request: &Request,
) -> reqwest::RequestBuilder {
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    for (name, secret) in &request.secret_headers {
        // `check_headers` ran first, so the value is printable ASCII; a failure here
        // surfaces as a builder error when the request is sent, without the value.
        match reqwest::header::HeaderValue::from_str(secret.expose()) {
            Ok(mut value) => {
                value.set_sensitive(true);
                builder = builder.header(name.as_str(), value);
            }
            Err(_) => {
                builder = builder.header(name.as_str(), "\u{7f}");
            }
        }
    }
    builder
}

pub(crate) fn header_string(
    headers: &HeaderMap,
    name: &reqwest::header::HeaderName,
) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// A `reqwest` error and its causes, without the URL (it carries the query string).
pub(crate) fn describe(e: reqwest::Error) -> String {
    let e = e.without_url();
    let mut out = e.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(cause) = source {
        let text = cause.to_string();
        if !out.contains(&text) {
            out.push_str(": ");
            out.push_str(&text);
        }
        source = cause.source();
    }
    out
}

/// The URL path for log lines: no query, at most `LOG_PATH_MAX` bytes.
pub(crate) fn log_path(url: &Url) -> &str {
    let path = url.path();
    if path.len() <= LOG_PATH_MAX {
        return path;
    }
    let mut end = LOG_PATH_MAX;
    while !path.is_char_boundary(end) {
        end -= 1;
    }
    &path[..end]
}

pub(crate) fn duration_ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_the_architecture() {
        let c = NetConfig::default();
        assert_eq!(c.user_agent, USER_AGENT);
        assert!(USER_AGENT.starts_with("DriverManager/"));
        assert!(USER_AGENT.ends_with(" (Windows)"));
        assert_eq!(c.connect_timeout, Duration::from_secs(15));
        assert_eq!(c.max_redirects, 5);
        assert_eq!(c.max_body_bytes, 64 * 1024 * 1024);
        assert_eq!(c.rewrites, RewriteTable::builtin());
    }

    #[test]
    fn invalid_configs_are_refused() {
        let allow = || AllowList::new([("a.example.com", HostPurpose::Metadata)]).unwrap();
        let cases = [
            NetConfig {
                max_body_bytes: METADATA_MAX_BYTES + 1,
                ..NetConfig::default()
            },
            NetConfig {
                max_redirects: 11,
                ..NetConfig::default()
            },
            NetConfig {
                user_agent: "Driver\nManager".into(),
                ..NetConfig::default()
            },
            NetConfig {
                retry: RetryPolicy {
                    max_attempts: 0,
                    ..RetryPolicy::default()
                },
                ..NetConfig::default()
            },
            NetConfig::default().with_host_limits("*.example.com", HostLimits::default()),
            NetConfig::default().with_host_limits(
                "a.example.com",
                HostLimits::new(0, Duration::ZERO, Duration::ZERO),
            ),
            NetConfig {
                request_timeout: Duration::ZERO,
                ..NetConfig::default()
            },
        ];
        for config in cases {
            assert!(
                matches!(NetClient::new(allow(), config), Err(NetError::Config(_))),
                "config should be refused"
            );
        }
    }

    #[test]
    fn host_limits_replace_by_host() {
        let c = NetConfig::default()
            .with_host_limits("a.example.com", HostLimits::catalog(2))
            .with_host_limits("A.example.com", HostLimits::catalog(1));
        assert_eq!(c.host_limits.len(), 1);
        assert_eq!(c.host_limits[0].1, HostLimits::catalog(1));
    }

    #[test]
    fn log_paths_are_bounded() {
        let long = format!("https://a.example.com/{}", "é".repeat(300));
        let url = Url::parse(&long).unwrap();
        assert!(log_path(&url).len() <= LOG_PATH_MAX);
        let short = Url::parse("https://a.example.com/Search.aspx?q=secret").unwrap();
        assert_eq!(log_path(&short), "/Search.aspx");
    }

    #[tokio::test]
    async fn production_client_refuses_before_connecting() {
        // These never reach the network: the check fails before any connection.
        let client = NetClient::new(
            AllowList::new([
                ("www.catalog.update.microsoft.com", HostPurpose::Metadata),
                ("www.nvidia.com", HostPurpose::LinkOut),
            ])
            .unwrap(),
            NetConfig::default(),
        )
        .unwrap();
        let reason = |url: &str, purpose| {
            let client = client.clone();
            let url = Url::parse(url).unwrap();
            async move {
                client
                    .send(Request::get(url).purpose(purpose))
                    .await
                    .unwrap_err()
                    .block_reason()
            }
        };
        assert_eq!(
            reason(
                "http://www.catalog.update.microsoft.com/Search.aspx?q=x",
                HostPurpose::Metadata
            )
            .await,
            Some(BlockReason::NotHttps)
        );
        assert_eq!(
            reason(
                "https://www.catalog.update.microsoft.com:8443/",
                HostPurpose::Metadata
            )
            .await,
            Some(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            reason(
                "https://catalog.update.microsoft.com/",
                HostPurpose::Metadata
            )
            .await,
            Some(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            reason(
                "https://www.catalog.update.microsoft.com/",
                HostPurpose::Download
            )
            .await,
            Some(BlockReason::HostNotAllowed)
        );
        // Link-out pages are checked but never fetched.
        assert_eq!(
            reason("https://www.nvidia.com/", HostPurpose::LinkOut).await,
            Some(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            client
                .normalize_url(
                    Url::parse("https://www.nvidia.com/x").unwrap(),
                    HostPurpose::LinkOut
                )
                .unwrap()
                .as_str(),
            "https://www.nvidia.com/x"
        );
    }

    #[test]
    fn normalize_url_rewrites_then_checks() {
        let client = NetClient::new(
            AllowList::new([(
                "catalog.s.download.windowsupdate.com",
                HostPurpose::Download,
            )])
            .unwrap(),
            NetConfig::default(),
        )
        .unwrap();
        let url = Url::parse("http://download.windowsupdate.com/d/x_0123.cab").unwrap();
        assert_eq!(
            client
                .normalize_url(url.clone(), HostPurpose::Download)
                .unwrap()
                .as_str(),
            "https://catalog.s.download.windowsupdate.com/d/x_0123.cab"
        );
        assert!(client.normalize_url(url, HostPurpose::Metadata).is_err());
        let other = Url::parse("https://dl.example.com/x.cab").unwrap();
        assert_eq!(
            client
                .normalize_url(other, HostPurpose::Download)
                .unwrap_err()
                .block_reason(),
            Some(BlockReason::HostNotAllowed)
        );
    }
}
