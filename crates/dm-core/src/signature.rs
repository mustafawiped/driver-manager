use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SignatureKind {
    /// Ships with Windows. Reported only for INFs that are not `oem<N>.inf`.
    Inbox,
    /// Microsoft-signed after Windows Hardware Lab Kit testing.
    Whql,
    /// Microsoft-signed through attestation (no HLK testing).
    Attestation,
    /// Valid Authenticode signature from a publisher pinned for that source.
    /// Applies to vendor installers only, never to INF installs.
    TrustedPublisher,
    /// Signed, but chain, EKU or publisher is not acceptable, or the signature or its
    /// catalog is broken.
    Untrusted,
    /// No signature: no catalog lists the file, or the catalog of an `oem<N>.inf` is
    /// missing or unusable.
    Unsigned,
    /// Not determined: not checked yet (before download), or the check could not run
    /// (I/O, INF syntax, revocation or provider error). The UI shows "Could not be verified".
    Unknown,
}

impl SignatureKind {
    /// Policy for the INF install path. `allow_attestation` is
    /// `UpdatePolicy::allow_attestation_signed`, an administrator's HKLM policy; the helper
    /// reads it itself and never takes it from the job.
    pub fn acceptable_for_inf(self, allow_attestation: bool) -> bool {
        match self {
            Self::Whql => true,
            Self::Attestation => allow_attestation,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SignatureInfo {
    pub kind: SignatureKind,
    /// Subject CN of the signing certificate.
    pub signer: Option<String>,
    pub issuer: Option<String>,
    /// SHA-256 thumbprint of the signing certificate, lowercase hex.
    pub cert_sha256: Option<String>,
    /// RFC 3339 time from the countersignature, if timestamped.
    pub signed_at: Option<String>,
    /// Enhanced key usage OIDs of the signing certificate.
    pub ekus: Vec<String>,
}
