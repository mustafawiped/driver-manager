//! What a source asks for ([`Request`]) and what it gets back ([`Response`]).

use std::{fmt, sync::Arc, time::Duration};

use dm_core::ipc::HostPurpose;
use url::Url;

use crate::error::{NetError, redact_url};

/// Whether 3xx answers are followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RedirectMode {
    /// Follow up to `NetConfig::max_redirects` hops; each target must pass the allow-list
    /// check for the request's purpose.
    #[default]
    Follow,
    /// Return the 3xx response itself, with its `Location` unchecked and unfollowed. For
    /// requests whose redirect is the answer (the Catalog's `DownloadDialog.aspx`: 302 means
    /// "no public entry").
    Manual,
}

/// Conditional-GET validators: send them to get `304 Not Modified` when a cached copy is
/// still current; read them from a response to store with the cached copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    /// The `ETag` header, sent back as `If-None-Match`.
    pub etag: Option<String>,
    /// The `Last-Modified` header, sent back as `If-Modified-Since`.
    pub last_modified: Option<String>,
}

impl Validators {
    pub fn is_empty(&self) -> bool {
        self.etag.is_none() && self.last_modified.is_none()
    }
}

/// A check run on every final response that would otherwise succeed. `true` treats the
/// response as a transient failure and retries it with backoff. The Catalog adapter uses
/// it for its `8DDD0010` error page, which arrives as HTTP 200.
pub type RetryCheck = Arc<dyn Fn(&Response) -> bool + Send + Sync>;

/// A header value that must never appear in a log line, an error or `Debug` output, such
/// as an API key. Its bytes are overwritten when the value is dropped.
#[derive(Clone)]
pub struct SecretValue(String);

impl SecretValue {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(<redacted>)")
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

/// Header names a request may not set itself: the client owns them.
const RESERVED_HEADERS: [&str; 9] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "user-agent",
    "cookie",
    "referer",
    "accept-encoding",
    "content-type",
];

/// One request: a GET, a POST of an `application/x-www-form-urlencoded` form, or a POST of
/// a JSON body ([`Request::post_json`], for [`crate::NetClient::send_stream`]).
#[derive(Clone)]
pub struct Request {
    pub(crate) url: Url,
    pub(crate) purpose: HostPurpose,
    pub(crate) form: Option<Vec<(String, String)>>,
    pub(crate) json: Option<Vec<u8>>,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) secret_headers: Vec<(String, SecretValue)>,
    pub(crate) idle_timeout: Option<Duration>,
    pub(crate) redirects: RedirectMode,
    pub(crate) max_bytes: Option<u64>,
    pub(crate) validators: Validators,
    pub(crate) timeout: Option<Duration>,
    pub(crate) accept: Option<String>,
    pub(crate) retry_check: Option<RetryCheck>,
}

impl Request {
    /// A GET for metadata. Build the URL with `Url::parse_with_params` or
    /// `query_pairs_mut` so every value is percent-encoded.
    pub fn get(url: Url) -> Self {
        Self {
            url,
            purpose: HostPurpose::Metadata,
            form: None,
            json: None,
            headers: Vec::new(),
            secret_headers: Vec::new(),
            idle_timeout: None,
            redirects: RedirectMode::Follow,
            max_bytes: None,
            validators: Validators::default(),
            timeout: None,
            accept: None,
            retry_check: None,
        }
    }

    /// A form POST for metadata; the pairs are form-urlencoded in order.
    pub fn post_form<K, V, I>(url: Url, form: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut req = Self::get(url);
        req.form = Some(
            form.into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        );
        req
    }

    /// A POST of `body` as `application/json`. The body is never logged.
    pub fn post_json(url: Url, body: Vec<u8>) -> Self {
        let mut req = Self::get(url);
        req.json = Some(body);
        req
    }

    /// An extra request header, sent on the first hop only. Names are HTTP tokens, values
    /// printable ASCII; the client's own headers (`Host`, `Content-Type`, `User-Agent` and
    /// similar) cannot be set. A bad header fails the request with
    /// `NetError::InvalidRequest` before anything is sent.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// A header whose value is a secret (an API key): sent like [`Request::header`], but
    /// shown as `<redacted>` in `Debug` output and never logged.
    pub fn secret_header(mut self, name: impl Into<String>, value: SecretValue) -> Self {
        self.secret_headers.push((name.into(), value));
        self
    }

    /// For [`crate::NetClient::send_stream`]: the longest wait for the response head or
    /// for the next body chunk. Default [`crate::STREAM_IDLE_TIMEOUT`].
    pub fn idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = Some(timeout);
        self
    }

    /// Checks the extra headers (see [`Request::header`]). The error never contains a
    /// header value.
    pub(crate) fn check_headers(&self) -> Result<(), NetError> {
        let all = self
            .headers
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .chain(
                self.secret_headers
                    .iter()
                    .map(|(n, v)| (n.as_str(), v.expose())),
            );
        for (name, value) in all {
            let token = !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
            if !token
                || RESERVED_HEADERS
                    .iter()
                    .any(|r| r.eq_ignore_ascii_case(name))
            {
                return Err(NetError::InvalidRequest(format!(
                    "header name `{name}` is not allowed"
                )));
            }
            if value.is_empty() || !value.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                return Err(NetError::InvalidRequest(format!(
                    "header `{name}` has an empty value or characters outside printable ASCII"
                )));
            }
        }
        Ok(())
    }

    /// The allow-list purpose the URL (and every redirect hop) is checked for. Default
    /// `Metadata`. `LinkOut` is refused by the client: link-out pages open in the browser.
    pub fn purpose(mut self, purpose: HostPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    /// Return 3xx answers instead of following them ([`RedirectMode::Manual`]).
    pub fn no_redirects(mut self) -> Self {
        self.redirects = RedirectMode::Manual;
        self
    }

    /// A lower size cap for this response. It cannot raise `NetConfig::max_body_bytes`.
    pub fn max_bytes(mut self, limit: u64) -> Self {
        self.max_bytes = Some(limit);
        self
    }

    /// Send `If-None-Match` / `If-Modified-Since` from a cached copy (first hop only).
    pub fn conditional(mut self, validators: Validators) -> Self {
        self.validators = validators;
        self
    }

    /// Total time for one attempt (connect to end of body), instead of
    /// `NetConfig::request_timeout`.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// The `Accept` header.
    pub fn accept(mut self, value: impl Into<String>) -> Self {
        self.accept = Some(value.into());
        self
    }

    /// Retry a final response for which `check` returns true (see [`RetryCheck`]).
    pub fn retry_when(mut self, check: impl Fn(&Response) -> bool + Send + Sync + 'static) -> Self {
        self.retry_check = Some(Arc::new(check));
        self
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    pub fn request_purpose(&self) -> HostPurpose {
        self.purpose
    }

    pub fn is_post(&self) -> bool {
        self.form.is_some() || self.json.is_some()
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The URL is redacted; form values, bodies and header values are left out: they
        // can carry hardware IDs or secrets.
        let header_names: Vec<&str> = self
            .headers
            .iter()
            .map(|(n, _)| n.as_str())
            .chain(self.secret_headers.iter().map(|(n, _)| n.as_str()))
            .collect();
        f.debug_struct("Request")
            .field("url", &redact_url(&self.url))
            .field("purpose", &self.purpose)
            .field("post", &self.is_post())
            .field("json_bytes", &self.json.as_ref().map(Vec::len))
            .field("headers", &header_names)
            .field("redirects", &self.redirects)
            .field("max_bytes", &self.max_bytes)
            .field("conditional", &!self.validators.is_empty())
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// A complete response: status, a few headers and the whole body (at most the size cap).
#[derive(Clone)]
pub struct Response {
    pub(crate) status: u16,
    pub(crate) url: Url,
    pub(crate) location: Option<String>,
    pub(crate) content_type: Option<String>,
    pub(crate) validators: Validators,
    pub(crate) body: Vec<u8>,
    pub(crate) attempts: u32,
}

impl Response {
    pub fn status(&self) -> u16 {
        self.status
    }

    /// 2xx.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// 304: the cached copy named by the request's validators is still current. The body
    /// is empty.
    pub fn is_not_modified(&self) -> bool {
        self.status == 304
    }

    /// 301, 302, 303, 307 or 308. Only seen with [`RedirectMode::Manual`] (or a redirect
    /// without a `Location`, which is an error in `Follow` mode).
    pub fn is_redirect(&self) -> bool {
        crate::policy::is_redirect_status(self.status)
    }

    /// The URL that answered, after redirects and rewrites.
    pub fn url(&self) -> &Url {
        &self.url
    }

    /// The raw `Location` header. Never followed or checked in `Manual` mode; resolve it
    /// with [`Response::location_url`] and check it before using it for anything else.
    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    /// `Location` resolved against [`Response::url`].
    pub fn location_url(&self) -> Option<Url> {
        self.url.join(self.location.as_deref()?).ok()
    }

    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    /// `ETag` and `Last-Modified` of this response, for a later conditional request.
    pub fn validators(&self) -> &Validators {
        &self.validators
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn into_body(self) -> Vec<u8> {
        self.body
    }

    /// The body as UTF-8, without a leading byte-order mark. Strict: invalid UTF-8 is an
    /// error, never replaced, so a parser never works on a guessed text.
    pub fn text(&self) -> Result<&str, NetError> {
        let bytes = self
            .body
            .strip_prefix(b"\xEF\xBB\xBF".as_slice())
            .unwrap_or(&self.body);
        std::str::from_utf8(bytes).map_err(|_| NetError::NotUtf8 {
            url: redact_url(&self.url),
        })
    }

    /// Attempts it took, including the first (retries go back to the first URL).
    pub fn attempts(&self) -> u32 {
        self.attempts
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("url", &redact_url(&self.url))
            .field("content_type", &self.content_type)
            .field("bytes", &self.body.len())
            .field("attempts", &self.attempts)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(body: &[u8]) -> Response {
        Response {
            status: 200,
            url: Url::parse("https://www.catalog.update.microsoft.com/Search.aspx?q=PCI").unwrap(),
            location: Some("/ErrorInline.aspx?id=1".into()),
            content_type: Some("text/html; charset=utf-8".into()),
            validators: Validators::default(),
            body: body.to_vec(),
            attempts: 1,
        }
    }

    #[test]
    fn text_is_strict_utf8_and_strips_a_bom() {
        assert_eq!(response(b"\xEF\xBB\xBFabc").text().unwrap(), "abc");
        assert_eq!(response("Grüße".as_bytes()).text().unwrap(), "Grüße");
        assert!(matches!(
            response(b"\xFF\xFEa\0").text(),
            Err(NetError::NotUtf8 { .. })
        ));
    }

    #[test]
    fn location_resolves_against_the_response_url() {
        assert_eq!(
            response(b"").location_url().unwrap().as_str(),
            "https://www.catalog.update.microsoft.com/ErrorInline.aspx?id=1"
        );
    }

    #[test]
    fn debug_output_never_shows_queries_or_form_values() {
        let url =
            Url::parse("https://www.catalog.update.microsoft.com/Search.aspx?q=SECRET").unwrap();
        let req = Request::post_form(url, [("updateIDs", "SECRET")]).no_redirects();
        let text = format!("{req:?} {:?}", response(b"x"));
        assert!(!text.contains("SECRET"), "{text}");
        assert!(!text.contains("q=PCI"), "{text}");
        assert!(req.is_post());
        assert_eq!(req.request_purpose(), HostPurpose::Metadata);
    }

    #[test]
    fn secret_headers_and_json_bodies_never_show_in_debug_output() {
        let url = Url::parse("https://api.anthropic.com/v1/messages").unwrap();
        let req = Request::post_json(url, br#"{"messages":"HELLO-BODY"}"#.to_vec())
            .purpose(HostPurpose::Assistant)
            .header("anthropic-version", "2026-10-21")
            .secret_header("x-api-key", SecretValue::new("sk-ant-SECRET-KEY"));
        let text = format!("{req:?} {:?}", SecretValue::new("sk-ant-SECRET-KEY"));
        assert!(!text.contains("SECRET-KEY"), "{text}");
        assert!(!text.contains("HELLO-BODY"), "{text}");
        assert!(!text.contains("2026-10-21"), "{text}");
        assert!(text.contains("x-api-key"), "{text}");
        assert!(req.is_post());
        assert!(req.check_headers().is_ok());
    }

    #[test]
    fn bad_or_reserved_headers_are_refused_without_echoing_values() {
        let url = Url::parse("https://api.anthropic.com/v1/messages").unwrap();
        let base = || Request::post_json(url.clone(), b"{}".to_vec());
        for req in [
            base().header("Host", "evil.example.com"),
            base().header("content-type", "text/plain"),
            base().header("bad name", "x"),
            base().header("x-ok", "line\r\nbreak"),
            base().secret_header("x-api-key", SecretValue::new("sk-ant-\nSECRET")),
            base().secret_header("x-api-key", SecretValue::new("")),
        ] {
            let err = req.check_headers().unwrap_err();
            assert!(matches!(err, NetError::InvalidRequest(_)), "{err}");
            assert!(!err.to_string().contains("SECRET"), "{err}");
        }
    }
}
