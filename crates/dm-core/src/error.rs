use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
        AppError::new(ErrorCode::Platform, "A Windows API call failed.").with_detail(e.to_string())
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
            SourceError::Platform(_) => ErrorCode::Platform,
        };
        AppError::new(code, "A driver source failed.").with_detail(e.to_string())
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
        AppError::new(code, "The package failed verification and was blocked.")
            .with_detail(e.to_string())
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
        AppError::new(code, "The driver change did not complete.").with_detail(detail)
    }
}
