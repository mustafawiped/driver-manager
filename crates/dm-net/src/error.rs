//! The crate's error type and its mapping into [`dm_core::error::SourceError`].

use dm_core::ts;
use std::time::Duration;

use dm_core::{
    candidate::HashAlgorithm,
    error::{AppError, BlockReason, ErrorCode, SourceError},
};
use url::Url;

/// Everything that can go wrong with one request. Every URL inside is redacted with
/// [`redact_url`]: query strings carry hardware IDs and never reach an error message or a
/// log line.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NetError {
    /// The URL, or a redirect target, failed the allow-list check: not `https`, not port
    /// 443, a host that is not on the list for this purpose, or user info in the URL.
    /// Nothing was sent to that URL.
    #[error("blocked `{url}`: {reason}")]
    Blocked { url: String, reason: BlockReason },
    /// The response is larger than the request's size cap; reading stopped at the cap.
    #[error("response from `{url}` exceeds the {limit}-byte limit")]
    TooLarge { url: String, limit: u64 },
    /// Connecting, TLS, sending or reading failed on every attempt.
    #[error("network error at `{url}` after {attempts} attempt(s): {detail}")]
    Network {
        url: String,
        attempts: u32,
        detail: String,
    },
    /// The server kept answering with a retryable status (408, 429, 5xx), or with a body
    /// the request's retry check flagged, on every attempt.
    #[error("`{url}` still failing after {attempts} attempt(s), last HTTP status {status}")]
    Unavailable {
        url: String,
        status: u16,
        attempts: u32,
    },
    /// The server asked to retry later than the client is allowed to wait.
    #[error("`{url}` asked to retry after {retry_after:?}, longer than the {limit:?} limit")]
    RetryAfterTooLong {
        url: String,
        retry_after: Duration,
        limit: Duration,
    },
    /// More redirect hops than `NetConfig::max_redirects`.
    #[error("too many redirects, last at `{url}`")]
    TooManyRedirects { url: String },
    /// A 3xx answer without a `Location` that resolves to a URL.
    #[error("redirect from `{url}` has no usable Location header")]
    BadRedirect { url: String },
    /// [`crate::Response::text`] on a body that is not UTF-8.
    #[error("response from `{url}` is not valid UTF-8")]
    NotUtf8 { url: String },
    /// The caller's cancel future completed first.
    #[error("request cancelled")]
    Cancelled,
    /// The request cannot be sent as built, for example a header value with control
    /// characters.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// The allow-list, rewrite table or `NetConfig` is invalid.
    #[error("invalid network configuration: {0}")]
    Config(String),
    /// A download got a final status it cannot use: not 200 or 206, and not retryable
    /// (for example 403 or 404).
    #[error("`{url}` answered HTTP {status}")]
    Status { url: String, status: u16 },
    /// The download's size differs from the size the source published (ARCHITECTURE.md
    /// 11.2 step 2). Checked against `Content-Length` before the body and against the
    /// bytes received after it.
    #[error("`{url}` has {actual} bytes, the source published {expected}")]
    SizeMismatch {
        url: String,
        expected: u64,
        actual: u64,
    },
    /// A hash of the downloaded bytes differs from the one the source published
    /// (ARCHITECTURE.md 11.2 step 3). The file was deleted.
    #[error("{algorithm:?} of `{url}` is {actual}, the source published {expected}")]
    HashMismatch {
        url: String,
        algorithm: HashAlgorithm,
        expected: String,
        actual: String,
    },
    /// Writing, renaming or removing the download's file failed. `file` is the file name
    /// only: the folder contains the Windows account name (ARCHITECTURE.md 16).
    #[error("file `{file}`: {detail}")]
    File { file: String, detail: String },
    /// The download's deadline passed before it finished, or a streamed response
    /// ([`crate::NetClient::send_stream`]) ran past its overall time.
    #[error("the download ran out of time")]
    DeadlineExceeded,
    /// A streamed request ([`crate::NetClient::send_stream`]) got a 3xx answer. Streamed
    /// requests never follow redirects: they may carry a secret header.
    #[error("`{url}` answered with a redirect (HTTP {status}), which this request does not follow")]
    RedirectRefused { url: String, status: u16 },
}

impl NetError {
    /// True for transient failures a caller may try again later.
    pub fn is_retriable(&self) -> bool {
        matches!(
            self,
            Self::Network { .. } | Self::Unavailable { .. } | Self::RetryAfterTooLong { .. }
        )
    }

    /// The policy reason when the request was refused by the allow-list or the size cap.
    pub fn block_reason(&self) -> Option<BlockReason> {
        match self {
            Self::Blocked { reason, .. } => Some(*reason),
            Self::TooLarge { .. } => Some(BlockReason::TooLarge),
            _ => None,
        }
    }
}

impl From<NetError> for SourceError {
    fn from(e: NetError) -> Self {
        match e {
            NetError::Blocked { url, reason } => SourceError::Blocked { url, reason },
            NetError::TooLarge { url, .. } => SourceError::Blocked {
                url,
                reason: BlockReason::TooLarge,
            },
            e @ NetError::Network { .. } => SourceError::Network(e.to_string()),
            e @ NetError::NotUtf8 { .. } => SourceError::FormatChanged {
                context: "dm-net response body",
                detail: e.to_string(),
            },
            // `SourceError` has no cancellation or configuration variant (yet); these
            // surface as "source unavailable", which is transient and never a security block.
            e => SourceError::Unavailable(e.to_string()),
        }
    }
}

/// For package downloads, which reach the UI as an item outcome (`ItemOutcome::Blocked` or
/// `Failed`). Metadata requests keep going through [`SourceError`], whose messages speak
/// about sources. Verification and policy refusals map to the security-block codes
/// (CONTRACTS.md 13), so the UI never offers "retry" for them.
impl From<NetError> for AppError {
    fn from(e: NetError) -> Self {
        let (code, message) = match &e {
            NetError::Blocked {
                reason: BlockReason::NotHttps,
                ..
            } => (
                ErrorCode::InsecureUrl,
                ts!(tr: "İndirme adresi HTTPS değil, bu yüzden engellendi.", en: "The download address is not HTTPS, so it was blocked."),
            ),
            NetError::Blocked { .. } => (
                ErrorCode::HostNotAllowed,
                ts!(tr: "İndirme adresi izin listesinde değil, bu yüzden engellendi.", en: "The download address is not on the allow-list, so it was blocked."),
            ),
            NetError::TooLarge { .. } => (
                ErrorCode::PackageInvalid,
                ts!(tr: "İndirilen dosya izin verilenden büyük, bu yüzden engellendi.", en: "The downloaded file is larger than allowed, so it was blocked."),
            ),
            NetError::SizeMismatch { .. } | NetError::HashMismatch { .. } => (
                ErrorCode::HashMismatch,
                ts!(tr: "İndirilen dosya kaynağın yayımladığıyla eşleşmiyor, bu yüzden engellendi.", en: "The downloaded file does not match what the source published, so it was blocked."),
            ),
            NetError::Network { .. } | NetError::DeadlineExceeded => (
                ErrorCode::Network,
                ts!(tr: "İndirme başarısız oldu.", en: "The download failed."),
            ),
            NetError::Unavailable { .. }
            | NetError::RetryAfterTooLong { .. }
            | NetError::Status { .. }
            | NetError::TooManyRedirects { .. }
            | NetError::BadRedirect { .. }
            | NetError::RedirectRefused { .. } => (
                ErrorCode::SourceUnavailable,
                ts!(tr: "İndirme sunucusu dosyayı vermedi.", en: "The download server did not provide the file."),
            ),
            NetError::NotUtf8 { .. } => (
                ErrorCode::SourceFormatChanged,
                ts!(tr: "İndirme sunucusu beklenmeyen bir biçimde yanıt verdi.", en: "The download server answered in an unexpected way."),
            ),
            NetError::Cancelled => (
                ErrorCode::Cancelled,
                ts!(tr: "İndirme iptal edildi.", en: "The download was cancelled."),
            ),
            NetError::File { .. } => (
                ErrorCode::Internal,
                ts!(tr: "İndirilen dosya kaydedilemedi.", en: "The downloaded file could not be saved."),
            ),
            NetError::InvalidRequest(_) | NetError::Config(_) => (
                ErrorCode::Internal,
                ts!(tr: "İndirme başlatılamadı.", en: "The download could not start."),
            ),
        };
        AppError::new(code, message).with_detail(e.to_string())
    }
}

/// `scheme://host[:port]/path` for messages and logs. The query is replaced by `?...`, and
/// user info and the fragment are dropped.
pub fn redact_url(url: &Url) -> String {
    let mut out = String::with_capacity(url.as_str().len().min(256));
    out.push_str(url.scheme());
    out.push_str("://");
    out.push_str(url.host_str().unwrap_or(""));
    if let Some(port) = url.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    out.push_str(url.path());
    if url.query().is_some() {
        out.push_str("?...");
    }
    out
}

#[cfg(test)]
mod tests {
    use dm_core::error::{AppError, ErrorCode};

    use super::*;

    #[test]
    fn download_errors_follow_the_language() {
        let english = dm_core::lang::with(dm_core::lang::Language::En, || {
            AppError::from(NetError::Cancelled)
        });
        assert_eq!(english.message, "The download was cancelled.");
        assert_eq!(
            AppError::from(NetError::Cancelled).message,
            "İndirme iptal edildi."
        );
    }

    #[test]
    fn redaction_drops_query_user_info_and_fragment() {
        let url = Url::parse(
            "https://user:pw@www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10EC#x",
        )
        .unwrap();
        assert_eq!(
            redact_url(&url),
            "https://www.catalog.update.microsoft.com/Search.aspx?..."
        );
        let plain = Url::parse("http://example.com:8080/a/b").unwrap();
        assert_eq!(redact_url(&plain), "http://example.com:8080/a/b");
    }

    #[test]
    fn maps_into_source_error_and_app_error_codes() {
        let blocked: SourceError = NetError::Blocked {
            url: "http://x.example.com/".into(),
            reason: BlockReason::NotHttps,
        }
        .into();
        assert!(matches!(
            blocked,
            SourceError::Blocked {
                reason: BlockReason::NotHttps,
                ..
            }
        ));
        assert_eq!(AppError::from(blocked).code, ErrorCode::InsecureUrl);

        let redirect: SourceError = NetError::Blocked {
            url: "https://evil.example.com/".into(),
            reason: BlockReason::RedirectNotAllowed,
        }
        .into();
        assert_eq!(AppError::from(redirect).code, ErrorCode::HostNotAllowed);

        let large: SourceError = NetError::TooLarge {
            url: "https://x.example.com/".into(),
            limit: 10,
        }
        .into();
        assert!(matches!(
            large,
            SourceError::Blocked {
                reason: BlockReason::TooLarge,
                ..
            }
        ));

        let net: SourceError = NetError::Network {
            url: "https://x.example.com/".into(),
            attempts: 3,
            detail: "connection refused".into(),
        }
        .into();
        let app = AppError::from(net);
        assert_eq!(app.code, ErrorCode::Network);
        assert!(app.retriable);

        let busy: SourceError = NetError::Unavailable {
            url: "https://x.example.com/".into(),
            status: 503,
            attempts: 4,
        }
        .into();
        assert_eq!(AppError::from(busy).code, ErrorCode::SourceUnavailable);

        let text: SourceError = NetError::NotUtf8 {
            url: "https://x.example.com/".into(),
        }
        .into();
        assert_eq!(AppError::from(text).code, ErrorCode::SourceFormatChanged);
    }

    #[test]
    fn retriable_and_block_reason() {
        assert!(
            NetError::Unavailable {
                url: String::new(),
                status: 503,
                attempts: 1
            }
            .is_retriable()
        );
        assert!(!NetError::Cancelled.is_retriable());
        assert_eq!(
            NetError::TooLarge {
                url: String::new(),
                limit: 1
            }
            .block_reason(),
            Some(BlockReason::TooLarge)
        );
        assert_eq!(NetError::Cancelled.block_reason(), None);
    }
}
