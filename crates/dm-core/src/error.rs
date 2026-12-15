use crate::ts;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::search::StopReason;

/// Stable, machine-readable error codes. The UI switches on these, never on messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ErrorCode {
    Internal,
    /// The request cannot run as sent. Examples: a search before the privacy notice is
    /// accepted, a plan candidate that the `PlanRequest` rule refuses, or a helper job
    /// larger than `MAX_MESSAGE_BYTES`.
    InvalidInput,
    NotFound,
    Cancelled,
    NotSupported,
    Busy,
    Platform,
    Network,
    HostNotAllowed,
    InsecureUrl,
    SourceFormatChanged,
    SourceUnavailable,
    HashMismatch,
    SignatureInvalid,
    SignatureUntrusted,
    CatalogMismatch,
    PackageInvalid,
    RankNotBetter,
    ElevationDenied,
    HelperFailed,
    /// System Protection is off; the user may continue without a restore point or turn it on.
    RestorePointDisabled,
    RestorePointFailed,
    InstallFailed,
    RollbackFailed,
    PlanChanged,
    /// Organization policy manages driver updates or restricts device installation. The
    /// helper checks this again itself at job start.
    ManagedByPolicy,
}

impl ErrorCode {
    /// Verification and policy refusals. The UI shows "blocked", never "retry" or "install anyway".
    pub fn is_security_block(self) -> bool {
        matches!(
            self,
            Self::HostNotAllowed
                | Self::InsecureUrl
                | Self::HashMismatch
                | Self::SignatureInvalid
                | Self::SignatureUntrusted
                | Self::CatalogMismatch
                | Self::PackageInvalid
                | Self::RankNotBetter
                | Self::ManagedByPolicy
        )
    }

    fn is_transient(self) -> bool {
        matches!(self, Self::Network | Self::SourceUnavailable | Self::Busy)
    }
}

/// The only error type that crosses the IPC boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{code:?}: {message}")]
#[ts(export)]
pub struct AppError {
    pub code: ErrorCode,
    /// One short user-facing sentence.
    pub message: String,
    /// Technical detail for the Log tab and the log files: API name, Win32/HRESULT code,
    /// URL host.
    pub detail: Option<String>,
    /// True only for transient failures.
    pub retriable: bool,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
            retriable: code.is_transient(),
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// A failed OS call: API name plus the raw Win32 error or HRESULT (errno on Linux).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{api} failed with 0x{code:08X}: {message}")]
pub struct PlatformError {
    pub api: &'static str,
    pub code: u32,
    pub message: String,
}

impl PlatformError {
    /// Win32 `ERROR_CANCELLED`: the work stopped because the caller cancelled it.
    pub const CANCELLED: u32 = 1223;
    /// Win32 `ERROR_TIMEOUT`: the work stopped because its time budget ran out.
    pub const TIMED_OUT: u32 = 1460;

    /// The error a budgeted platform call returns when its `Budget` stops it (D37).
    pub fn stopped(api: &'static str, reason: StopReason) -> Self {
        let (code, message) = match reason {
            StopReason::Cancelled => (Self::CANCELLED, "cancelled"),
            StopReason::OutOfTime => (Self::TIMED_OUT, "time budget ran out"),
        };
        Self {
            api,
            code,
            message: message.to_owned(),
        }
    }

    /// `Some` when the call stopped because of its budget, not because it failed.
    pub fn stop_reason(&self) -> Option<StopReason> {
        match self.code {
            Self::CANCELLED => Some(StopReason::Cancelled),
            Self::TIMED_OUT => Some(StopReason::OutOfTime),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BlockReason {
    #[error("not an https URL")]
    NotHttps,
    #[error("host is not on the allow-list")]
    HostNotAllowed,
    #[error("redirect left the allow-list")]
    RedirectNotAllowed,
    #[error("response exceeds the size limit")]
    TooLarge,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SourceError {
    #[error("network error: {0}")]
    Network(String),
    #[error("blocked `{url}`: {reason}")]
    Blocked { url: String, reason: BlockReason },
    /// A fragile parser met a page or document it no longer understands.
    #[error("response format changed at {context}: {detail}")]
    FormatChanged {
        context: &'static str,
        detail: String,
    },
    #[error("source unavailable: {0}")]
    Unavailable(String),
    /// A signed source document (a vendor catalog CAB, ARCHITECTURE.md 9.3) failed its
    /// Authenticode check or carries another signer than the source's pin. Fails closed:
    /// nothing from the document is used.
    #[error("signature check failed: {detail}")]
    SignatureInvalid { detail: String },
    #[error(transparent)]
    Platform(#[from] PlatformError),
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum VerifyError {
    #[error("hash mismatch for {file}: expected {expected}, got {actual}")]
    HashMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    #[error("invalid signature on {file}: {detail}")]
    SignatureInvalid { file: String, detail: String },
    #[error("signer of {file} is not trusted: {signer}")]
    Untrusted { file: String, signer: String },
    #[error("{file} is not covered by catalog {catalog}")]
    NotInCatalog { file: String, catalog: String },
    #[error("malformed package: {0}")]
    Malformed(String),
    #[error(transparent)]
    Platform(#[from] PlatformError),
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InstallError {
    #[error("the user declined elevation")]
    ElevationDenied,
    #[error("System Protection is turned off")]
    RestorePointDisabled,
    #[error("restore point failed: {0}")]
    RestorePoint(PlatformError),
    #[error("blocked by organization policy: {0}")]
    ManagedByPolicy(String),
    #[error("driver install failed: {0}")]
    Install(PlatformError),
    #[error("rollback failed: {0}")]
    Rollback(PlatformError),
    #[error("Windows ranks the candidate no better than the installed driver")]
    NotBetter,
    #[error("elevated helper failed: {0}")]
    Helper(String),
    #[error(transparent)]
    Verify(#[from] VerifyError),
}

impl From<PlatformError> for AppError {
    fn from(e: PlatformError) -> Self {
        AppError::new(
            ErrorCode::Platform,
            ts!(tr: "Bir Windows API çağrısı başarısız oldu.", en: "A Windows API call failed."),
        )
        .with_detail(e.to_string())
    }
}

impl From<SourceError> for AppError {
    fn from(e: SourceError) -> Self {
        let code = match &e {
            SourceError::Network(_) => ErrorCode::Network,
            SourceError::Blocked {
                reason: BlockReason::NotHttps,
                ..
            } => ErrorCode::InsecureUrl,
            SourceError::Blocked {
                reason: BlockReason::TooLarge,
                ..
            } => ErrorCode::PackageInvalid,
            SourceError::Blocked { .. } => ErrorCode::HostNotAllowed,
            SourceError::FormatChanged { .. } => ErrorCode::SourceFormatChanged,
            SourceError::Unavailable(_) => ErrorCode::SourceUnavailable,
            SourceError::SignatureInvalid { .. } => ErrorCode::SignatureInvalid,
            SourceError::Platform(_) => ErrorCode::Platform,
        };
        AppError::new(
            code,
            ts!(tr: "Bir sürücü kaynağı başarısız oldu.", en: "A driver source failed."),
        )
        .with_detail(e.to_string())
    }
}

impl From<VerifyError> for AppError {
    fn from(e: VerifyError) -> Self {
        let code = match &e {
            VerifyError::HashMismatch { .. } => ErrorCode::HashMismatch,
            VerifyError::SignatureInvalid { .. } => ErrorCode::SignatureInvalid,
            VerifyError::Untrusted { .. } => ErrorCode::SignatureUntrusted,
            VerifyError::NotInCatalog { .. } => ErrorCode::CatalogMismatch,
            VerifyError::Malformed(_) => ErrorCode::PackageInvalid,
            VerifyError::Platform(_) => ErrorCode::Platform,
        };
        AppError::new(code, ts!(tr: "Paket doğrulamadan geçemedi ve engellendi.", en: "The package failed verification and was blocked.")).with_detail(e.to_string())
    }
}

impl From<InstallError> for AppError {
    fn from(e: InstallError) -> Self {
        let detail = e.to_string();
        let code = match e {
            InstallError::Verify(v) => return AppError::from(v),
            InstallError::ElevationDenied => ErrorCode::ElevationDenied,
            InstallError::RestorePointDisabled => ErrorCode::RestorePointDisabled,
            InstallError::RestorePoint(_) => ErrorCode::RestorePointFailed,
            InstallError::ManagedByPolicy(_) => ErrorCode::ManagedByPolicy,
            InstallError::Install(_) => ErrorCode::InstallFailed,
            InstallError::Rollback(_) => ErrorCode::RollbackFailed,
            InstallError::NotBetter => ErrorCode::RankNotBetter,
            InstallError::Helper(_) => ErrorCode::HelperFailed,
        };
        AppError::new(
            code,
            ts!(tr: "Sürücü değişikliği tamamlanmadı.", en: "The driver change did not complete."),
        )
        .with_detail(detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_source_signature_is_a_security_block() {
        let e = AppError::from(SourceError::SignatureInvalid {
            detail: "the catalog is not signed by Dell Technologies Inc.".into(),
        });
        assert_eq!(e.code, ErrorCode::SignatureInvalid);
        assert!(e.code.is_security_block());
        assert!(!e.retriable);
        assert!(e.detail.unwrap().contains("Dell Technologies Inc."));
    }

    #[test]
    fn stopped_platform_calls_keep_their_reason() {
        for reason in [StopReason::Cancelled, StopReason::OutOfTime] {
            let e = PlatformError::stopped("IUpdateSearcher::EndSearch", reason);
            assert_eq!(e.stop_reason(), Some(reason));
        }
        let failed = PlatformError {
            api: "SetupDiBuildDriverInfoList",
            code: 5,
            message: "access denied".into(),
        };
        assert_eq!(failed.stop_reason(), None);
    }
}
