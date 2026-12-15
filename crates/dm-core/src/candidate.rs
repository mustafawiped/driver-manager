use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ids::{CandidateId, DeviceId, LinkId, SourceId},
    plan::RiskFlag,
    rank::DriverRank,
    search::NoDriverReason,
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
    /// The package is already on this PC (`SourceId::DriverStore`; from Phase 5 also
    /// `WindowsOld` and `LocalFolder`, D24). `package` is `None`: nothing is downloaded.
    /// The backend keeps the INF path; the UI never sends it. Phase 4 copies the package
    /// files into the job folder and runs 11.2 from step 6, like an extracted download, so
    /// D8 and every pre-screen still apply (ARCHITECTURE.md 9.12).
    LocalPackage,
}

/// The Windows generation a Catalog product label names (D22). The label map that turns
/// labels into classes is data (`dm-sources`), not code, because Microsoft does not
/// document the labels (V-19). Labels never decide OS applicability; the INF does (D26 P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OsLabelClass {
    /// Windows 10 or 11.
    Current,
    /// An S mode twin of a current label; collapsed into its twin.
    Smode,
    /// Windows 8.1 or 8.1 and later.
    Legacy81,
    /// Windows 7 or 8.
    Legacy7,
    /// Windows Vista or older. Never offered.
    PreVista,
    /// A product the app never offers, such as a "... Dynamic update" publication.
    Excluded,
}

impl OsLabelClass {
    /// Never offered, not even in the all-candidates view: `Verdict::NotApplicable`.
    pub fn is_never_offered(self) -> bool {
        matches!(self, Self::PreVista | Self::Excluded)
    }

    /// Built for Windows 7, 8 or 8.1: the candidate carries `RiskFlag::BuiltForOlderWindows`.
    pub fn is_legacy(self) -> bool {
        matches!(self, Self::Legacy81 | Self::Legacy7)
    }
}

/// Why a candidate is `Verdict::NotApplicable` (D26). Phase 3 sets the metadata reasons;
/// the package reasons come from the Phase 4 pre-screens P1 to P5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NotApplicableReason {
    /// The INF class is `Firmware`, `Extension` or `SoftwareComponent` (D16).
    InfClass,
    /// The source says the package is not built for x64.
    Architecture,
    /// Only never-offered Catalog labels (`OsLabelClass::is_never_offered`, D22).
    OsLabel,
    /// P0, the Catalog details gate: none of the device's IDs equals an ID on the details
    /// page, or the languages do not fit (D22).
    DetailsGate,
    /// The ranking oracle found no match between the INF and the device.
    NoMatch,
    /// P1: the INF has no amd64 Models section.
    NoX64Package,
    /// P3: a kernel binary is not x64 native code.
    NoX64Binary,
    /// P1: the INF excludes this Windows build.
    OsExcluded,
    /// P5: the package uses a driver model Windows removed (NDIS 5.x, XDDM and similar).
    DriverModelRemoved,
    /// P1: a declared install section is missing (case ZB).
    PackageDefective,
}

impl NotApplicableReason {
    /// The D30 reason a device gets when every candidate failed this way.
    pub fn no_driver_reason(self) -> NoDriverReason {
        match self {
            Self::Architecture | Self::NoX64Package | Self::NoX64Binary => {
                NoDriverReason::NoX64Package
            }
            Self::OsLabel | Self::OsExcluded => NoDriverReason::OsExcluded,
            Self::DriverModelRemoved => NoDriverReason::DriverModelRemoved,
            Self::PackageDefective => NoDriverReason::PackageDefective,
            Self::InfClass | Self::DetailsGate | Self::NoMatch => NoDriverReason::NoOfficialSource,
        }
    }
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
    /// The package cannot serve this device here; `DriverCandidate::not_applicable` says why
    /// (D26). Listed only in the all-candidates view, and as D30 evidence.
    NotApplicable,
    /// The rank cannot be known before download. Shown in the detail panel as "possible
    /// update, to be confirmed", never offered. For a candidate that
    /// `DriverCandidate::is_checkable`, a dry run runs the oracle and replaces this verdict.
    NeedsPackage,
}

impl Verdict {
    /// An offer: Windows would select it. It sets `DeviceStatus::UpdateAvailable` and can be
    /// the best candidate when the candidate also `counts_as_update` (and `can_be_best`), and
    /// it can go into an install plan when the candidate `is_installable`.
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
    /// WUA `BrowseOnly`: an optional update, shown as "Optional update from Windows Update"
    /// (D34).
    pub optional: bool,
    pub package: Option<PackageRef>,
    pub install_method: InstallMethod,
    /// Before download: what the source guarantees (for the Driver Store: the INF's checked
    /// signature). After a dry run: the verified kind (`DryRunReport::signature`).
    pub signature: SignatureKind,
    /// An estimate from the matched ID (10.2), or, for a `DriverStore` candidate, the rank
    /// Windows itself computed, which makes its verdict definitive (9.12).
    pub estimated_rank: Option<DriverRank>,
    /// After a dry run: `DryRunReport::verdict`.
    pub verdict: Verdict,
    /// Candidate-level risks; `plan_install` copies them into `PlanItem::risks`.
    pub risks: Vec<RiskFlag>,
    /// Most important first.
    pub reasons: Vec<Reason>,
    /// Set exactly when `verdict` is `NotApplicable`.
    pub not_applicable: Option<NotApplicableReason>,
    /// The Catalog label class (D22); `None` for other sources.
    pub os_label_class: Option<OsLabelClass>,
    /// Listed only in the device's all-candidates view, never preselected and never the
    /// best candidate: a possibly withdrawn driver (D34), a `BuiltForOlderWindows` one when
    /// an unflagged candidate for the device passes every check (D23), or a `NotApplicable`
    /// one.
    pub hidden_by_default: bool,
    /// RFC 3339 UTC time of the source data this candidate rests on (D39 "data as of"): the
    /// search time, or for a cached Catalog answer the time it was fetched.
    pub data_as_of: Option<String>,
    /// RFC 3339 UTC time a dry run on this PC confirmed `verdict` with the ranking oracle
    /// (ARCHITECTURE.md 7.3): the verdict is then Windows' own, not an estimate from the
    /// source's data. `None` until a dry run checks the candidate.
    pub checked_at: Option<String>,
}

impl DriverCandidate {
    /// Sets `DeviceStatus::UpdateAvailable` (ARCHITECTURE.md 10.6): an offer that is listed by
    /// default and not built for older Windows. A `BuiltForOlderWindows` offer appears only
    /// after the per-device opt-in (D23), so it never changes the badge.
    pub fn counts_as_update(&self) -> bool {
        self.verdict.is_offer()
            && !self.hidden_by_default
            && !self.risks.contains(&RiskFlag::BuiltForOlderWindows)
    }

    /// May be the device's best candidate (ARCHITECTURE.md 10.5): it `counts_as_update` and is
    /// not a chip-vendor driver that would replace the PC maker's (`ReplacesOemDriver`).
    /// Such offers stay selectable by hand.
    pub fn can_be_best(&self) -> bool {
        self.counts_as_update() && !self.risks.contains(&RiskFlag::ReplacesOemDriver)
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(verdict: Verdict, risks: Vec<RiskFlag>) -> DriverCandidate {
        DriverCandidate {
            id: CandidateId::from("c"),
            device_id: DeviceId::from("d"),
            source: SourceId::MicrosoftUpdateCatalog,
            trust: TrustTier::FragileScrape,
            title: "t".into(),
            provider: None,
            version: None,
            date: None,
            matched: None,
            os_applicability: None,
            arch: None,
            inf_class: None,
            optional: false,
            package: None,
            install_method: InstallMethod::InfPackage,
            signature: SignatureKind::Whql,
            estimated_rank: None,
            verdict,
            risks,
            reasons: vec![],
            not_applicable: None,
            os_label_class: None,
            hidden_by_default: false,
            data_as_of: None,
            checked_at: None,
        }
    }

    #[test]
    fn older_windows_hidden_and_oem_replacing_offers_are_never_best() {
        let plain = candidate(
            Verdict::FillsMissing,
            vec![RiskFlag::NotOfferedByWindowsUpdate],
        );
        assert!(plain.counts_as_update() && plain.can_be_best());

        let legacy = candidate(Verdict::FillsMissing, vec![RiskFlag::BuiltForOlderWindows]);
        assert!(!legacy.counts_as_update() && !legacy.can_be_best());
        // Still an offer the user can pick after the per-device opt-in (D23).
        assert!(legacy.verdict.is_offer() && legacy.is_installable());

        let withdrawn = DriverCandidate {
            hidden_by_default: true,
            ..candidate(Verdict::Newer, vec![RiskFlag::PossiblyWithdrawn])
        };
        assert!(!withdrawn.counts_as_update() && !withdrawn.can_be_best());

        let chip = candidate(Verdict::BetterRank, vec![RiskFlag::ReplacesOemDriver]);
        assert!(chip.counts_as_update() && !chip.can_be_best());

        assert!(!candidate(Verdict::NeedsPackage, vec![]).counts_as_update());
    }

    #[test]
    fn label_classes_and_not_applicable_reasons() {
        assert!(OsLabelClass::PreVista.is_never_offered());
        assert!(OsLabelClass::Excluded.is_never_offered());
        assert!(!OsLabelClass::Legacy7.is_never_offered());
        assert!(OsLabelClass::Legacy81.is_legacy() && OsLabelClass::Legacy7.is_legacy());
        assert!(!OsLabelClass::Current.is_legacy() && !OsLabelClass::Smode.is_legacy());

        use NotApplicableReason as N;
        assert_eq!(
            N::NoX64Binary.no_driver_reason(),
            NoDriverReason::NoX64Package
        );
        assert_eq!(N::OsLabel.no_driver_reason(), NoDriverReason::OsExcluded);
        assert_eq!(
            N::DriverModelRemoved.no_driver_reason(),
            NoDriverReason::DriverModelRemoved
        );
        assert_eq!(
            N::PackageDefective.no_driver_reason(),
            NoDriverReason::PackageDefective
        );
        assert_eq!(
            N::DetailsGate.no_driver_reason(),
            NoDriverReason::NoOfficialSource
        );
    }
}
