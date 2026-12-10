use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ids::{CandidateId, DeviceId, LinkId, SourceId},
    plan::RiskFlag,
    rank::DriverRank,
    signature::SignatureKind,
    source::TrustTier,
    system::Arch,
    version::{DriverDate, DriverVersion},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MatchKind {
    HardwareId,
    CompatibleId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchInfo {
    /// The device's own ID string that matched.
    pub id: String,
    pub kind: MatchKind,
    /// Index in the device's hardware-ID or compatible-ID list; 0 = most specific.
    pub position: u16,
}

/// The package formats v1 sources deliver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PackageFormat {
    Cab,
    Exe,
    Msi,
}

impl PackageFormat {
    /// Extension of the saved download, which is always named `package.<ext>`
    /// (ARCHITECTURE.md 11.1).
    pub fn extension(self) -> &'static str {
        match self {
            Self::Cab => "cab",
            Self::Exe => "exe",
            Self::Msi => "msi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HashAlgorithm {
    Sha512,
    Sha256,
    Sha1,
    Md5,
}

impl HashAlgorithm {
    /// SHA-1 and MD5 are still checked, but only as corruption checks, never as authentication.
    pub fn is_strong(self) -> bool {
        matches!(self, Self::Sha512 | Self::Sha256)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublishedHash {
    pub algorithm: HashAlgorithm,
    /// Lowercase hex. Sources convert other encodings first: the Catalog's base64 digests
    /// are decoded by a small decoder in `dm-sources::fragile::ms_catalog`.
    pub hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackageRef {
    /// Absolute `https://` URL on an allow-listed host.
    pub url: String,
    /// Display only; never used to build a path. Must pass `is_valid_file_name`, else the
    /// source reports `SourceError::FormatChanged`.
    pub file_name: String,
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
    /// Hashes the source published; empty when it publishes none.
    pub hashes: Vec<PublishedHash>,
    pub format: PackageFormat,
}

impl PackageRef {
    /// `^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$`, and not a DOS device name such as `CON` or
    /// `COM1`, with or without an extension.
    pub fn is_valid_file_name(name: &str) -> bool {
        let shape = name.len() <= 100
            && name
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric())
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit());
        shape && !device
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InstallMethod {
    /// Unpack the CAB ourselves, verify the catalog, and let the elevated helper install it
    /// through PnP.
    InfPackage,
    /// Run the vendor's signed package unelevated, in a Job Object, with the extract-only
    /// switches from a compiled-in table per source (never a command line taken from
    /// metadata), then continue as `InfPackage`. Runs vendor code, so it needs consent
    /// (`RiskFlag::RunsVendorCode`).
    ExtractedInf,
    /// The elevated helper starts the vendor's signed installer visibly (its own UI, no
    /// silent switches), after consent, the helper's dialog (D21), a restore point and an
    /// export of each target device's driver. Rollback uses that export (ARCHITECTURE.md 12.4).
    /// Only the installer's pinned signer is checked first, and its verdict is an estimate
    /// that a dry run cannot confirm. Disabled until the user signs off that deviation
    /// (ARCHITECTURE.md section 2, D5); until then NVIDIA is link-out only.
    VendorInstaller,
    /// Windows Update has this driver for this PC, but there is no public download: the
    /// Microsoft Update Catalog has no public entry for its update ID (`resolve_package`
    /// returned `Ok(None)`, HTTP 302), or the Catalog source is turned off. `package` stays
    /// `None` and the verdict stays the estimate. A `ReasonKind::Source` reason tells the
    /// user to install it from Settings > Windows Update; when the Catalog source is off, it
    /// adds that turning the source on may let the app download it. Never in a plan
    /// (ARCHITECTURE.md 9.2).
    WindowsUpdateOnly,
}

/// Result of comparing a candidate with the installed driver the way PnP does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Verdict {
    /// The device has no working driver and the candidate matches it.
    FillsMissing,
    /// Ranks better than the installed driver (lower rank value).
    BetterRank,
    /// Same rank; newer date, or same date and higher version.
    Newer,
    /// Same rank, date and version.
    Same,
    /// Same rank but older.
    Older,
    /// Ranks worse than the installed driver; Windows would not select it. Never offered.
    LowerRank,
    /// Architecture or OS version does not fit, or the INF class is `Firmware`, `Extension`
    /// or `SoftwareComponent` (D16).
    NotApplicable,
    /// The rank cannot be known before download. Shown in the detail panel as "possible
    /// update, to be confirmed", never offered. For a candidate that
    /// `DriverCandidate::is_checkable`, a dry run runs the oracle and replaces this verdict.
    NeedsPackage,
}

impl Verdict {
    /// Shown as an available update: sets `DeviceStatus::UpdateAvailable`, can be the best
    /// candidate, and can go into an install plan when the candidate `is_installable`.
    pub fn is_offer(self) -> bool {
        matches!(self, Self::FillsMissing | Self::BetterRank | Self::Newer)
    }

    /// "Possible update, to be confirmed": the detail panel shows it, with a Check button
    /// that makes a dry-run plan when the candidate `is_checkable`. Never sets
    /// `UpdateAvailable`; never the best candidate.
    pub fn is_pending(self) -> bool {
        matches!(self, Self::NeedsPackage)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReasonKind {
    Match,
    Signature,
    Version,
    Compatibility,
    Source,
    Warning,
}

/// One line of the "why this driver" explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Reason {
    pub kind: ReasonKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DriverCandidate {
    pub id: CandidateId,
    pub device_id: DeviceId,
    pub source: SourceId,
    pub trust: TrustTier,
    pub title: String,
    pub provider: Option<String>,
    #[ts(type = "string | null")]
    pub version: Option<DriverVersion>,
    #[ts(type = "string | null")]
    pub date: Option<DriverDate>,
    pub matched: Option<MatchInfo>,
    /// OS applicability exactly as the source published it.
    pub os_applicability: Option<String>,
    pub arch: Option<Arch>,
    /// INF class as the source reports it (WUA `DriverClass`). Screens `Firmware`,
    /// `Extension` and `SoftwareComponent` packages before download (D16).
    pub inf_class: Option<String>,
    /// WUA `BrowseOnly`: an optional update.
    pub optional: bool,
    pub package: Option<PackageRef>,
    pub install_method: InstallMethod,
    /// Before download: what the source guarantees. After a dry run: the verified kind
    /// (`DryRunReport::signature`).
    pub signature: SignatureKind,
    pub estimated_rank: Option<DriverRank>,
    /// After a dry run: `DryRunReport::verdict`.
    pub verdict: Verdict,
    /// Candidate-level risks; `plan_install` copies them into `PlanItem::risks`.
    pub risks: Vec<RiskFlag>,
    /// Most important first.
    pub reasons: Vec<Reason>,
}

impl DriverCandidate {
    /// Can go into an install plan: an offer that this app can download and install.
    /// A `WindowsUpdateOnly` offer is shown as an available update, but only Windows
    /// Update can install it (ARCHITECTURE.md 9.2).
    pub fn is_installable(&self) -> bool {
        self.verdict.is_offer() && self.install_method != InstallMethod::WindowsUpdateOnly
    }

    /// Gets a Check button: a to-be-confirmed candidate that a dry run can confirm.
    /// A dry run cannot confirm a `VendorInstaller` candidate (no INF to rank) or a
    /// `WindowsUpdateOnly` one (nothing to download).
    pub fn is_checkable(&self) -> bool {
        self.verdict.is_pending()
            && !matches!(
                self.install_method,
                InstallMethod::VendorInstaller | InstallMethod::WindowsUpdateOnly
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LinkKind {
    /// The vendor's official driver page, from a source the app cannot check automatically.
    DriverPage,
    /// Optional companion software for an input device that needs no driver.
    CompanionSoftware,
}

/// A pointer to an official vendor page. Not a package: the app downloads and verifies nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VendorLink {
    pub id: LinkId,
    /// `None` for companion-software links, which come from a curated table, not a source.
    pub source: Option<SourceId>,
    pub kind: LinkKind,
    pub label: String,
    /// Display only. Opening goes through `open_link(id)`, which re-reads the URL from backend state.
    pub url: String,
}
