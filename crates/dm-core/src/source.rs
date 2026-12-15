use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::{InstallMethod, LinkKind, NotApplicableReason, OsLabelClass, PackageRef},
    device::Device,
    error::SourceError,
    ids::{DeviceId, SourceId},
    plan::RiskFlag,
    platform::Budget,
    rank::DriverRank,
    search::{SourceCoverage, StopReason},
    signature::SignatureKind,
    system::{Arch, SystemInfo},
    version::{DriverDate, DriverVersion},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TrustTier {
    /// Documented vendor API.
    OfficialApi,
    /// Machine-readable catalog a vendor publishes for its own update tools.
    OfficialCatalog,
    /// Undocumented endpoint, URL pattern or HTML: the Microsoft Update Catalog, NVIDIA and
    /// Lenovo. Lives in `dm-sources::fragile`. The UI labels these results "from an
    /// undocumented source", and they carry `RiskFlag::FragileSource`. Defaults per source
    /// in `Settings::default`.
    FragileScrape,
    /// The app only links to the vendor's official page.
    LinkOnly,
    /// A package already on this PC (D24). The Driver Store's copy is protected by Windows
    /// and was trusted when it was staged, but staging accepts vendor signatures too, so
    /// D8 and every pre-screen still apply. `WindowsOld` and `LocalFolder` content is of
    /// unknown origin ("from a folder you chose; origin unknown").
    LocalCopy,
}

/// Static facts about a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDescriptor {
    pub id: SourceId,
    pub name: &'static str,
    pub tier: TrustTier,
    /// 1 = Microsoft, 2 = OEM, 3 = chip vendor (the spec's priority order), 4 = a copy
    /// already on this PC (D24).
    pub priority: u8,
    /// What the source receives from this PC, from the per-source table in
    /// ARCHITECTURE.md 9.11.
    pub sends: crate::lang::Text,
}

/// What the UI sees about a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceInfo {
    pub id: SourceId,
    pub name: String,
    pub tier: TrustTier,
    pub priority: u8,
    pub enabled: bool,
    /// What the source receives from this PC; the first-run notice lists it (D14).
    pub sends: String,
}

/// Input to a search. Borrowed: sources never mutate the inventory.
#[derive(Debug, Clone, Copy)]
pub struct SourceQuery<'a> {
    pub system: &'a SystemInfo,
    /// The devices this source should search, already filtered by the search policy (D31,
    /// D37 skip list) and in priority order (ARCHITECTURE.md 17). A source works through
    /// them in this order, so that a budget that runs out leaves the least important ones.
    pub devices: &'a [Device],
    /// "Search deeper" (D22): go past the ladder's stop rule and query every level and
    /// partition. Set for a request about one device.
    pub deeper: bool,
    /// The source's share of the search budget (D37). The source checks it between
    /// requests and stops when it says so, keeping what it delivered.
    pub budget: &'a Budget,
}

/// A raw result, before the matching engine judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateDraft {
    pub device_id: DeviceId,
    /// Source-stable key (Windows Update UpdateID, Dell package ID, ...) for de-duplication.
    pub source_key: String,
    pub title: String,
    pub provider: Option<String>,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    /// The ID string the source says it matched, if it says.
    pub matched_id: Option<String>,
    pub os_applicability: Option<String>,
    pub arch: Option<Arch>,
    /// INF class as the source reports it (WUA `DriverClass`). Screens `Firmware`,
    /// `Extension` and `SoftwareComponent` packages before download (D16).
    pub inf_class: Option<String>,
    /// WUA `BrowseOnly`: an optional update.
    pub optional: bool,
    pub package: Option<PackageRef>,
    pub install_method: InstallMethod,
    /// What the source guarantees before download (Windows Update: WHQL).
    pub expected_signature: SignatureKind,
    /// Risks the source knows at search time, for example `NotOfferedByWindowsUpdate` and
    /// `MadeForOtherMaker` from the Catalog, `BuiltForOlderWindows` from a legacy label, or
    /// `FragileSource` from a fragile source.
    pub risks: Vec<RiskFlag>,
    /// The Catalog label class (D22); `None` for other sources.
    pub os_label_class: Option<OsLabelClass>,
    /// The source already knows the draft cannot apply (a never-offered label, the details
    /// gate, a wrong architecture). It is returned anyway, as D30 evidence; the pipeline
    /// makes it a `NotApplicable` candidate.
    pub screened_out: Option<NotApplicableReason>,
    /// The rank Windows itself computed for this device (Driver Store). When set, the
    /// pipeline's verdict is definitive, not an estimate.
    pub windows_rank: Option<DriverRank>,
    /// RFC 3339 UTC time of the data this draft rests on (D39).
    pub data_as_of: Option<String>,
}

/// What a source found for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceResult {
    pub device_id: DeviceId,
    pub drafts: Vec<CandidateDraft>,
    pub coverage: SourceCoverage,
}

/// Where a source delivers its results while it searches, device by device, so that the
/// pipeline can stream `DeviceUpdated` events and keep partial results (D37).
pub trait SearchSink: Send {
    /// Called once per device, as soon as the source is done with it. A device the
    /// source never delivers counts as not reached.
    fn device_done(&mut self, result: DeviceResult);
}

/// How a search ended when it did not fail as a whole.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchOutcome {
    /// `Some` when the budget stopped the search before every device was delivered.
    pub stopped: Option<StopReason>,
    /// RFC 3339 UTC time of the oldest data used (D39).
    pub data_as_of: Option<String>,
    /// What this search saw, for the D39 freshness check.
    pub freshness: Option<FreshnessRecord>,
}

/// What the app last saw from one source (D39). Kept with the metadata cache, never sent
/// to the UI. A source's data "went backwards" when it is older than what the app saw
/// before: the results are still shown, and `SourceReport::metadata_went_back` warns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreshnessRecord {
    pub source: SourceId,
    /// RFC 3339 UTC time of the search that saw this.
    pub checked_at: String,
    /// A version or timestamp the source publishes for its metadata, when it has one.
    pub metadata_version: Option<String>,
    /// The newest driver date in the source's answer for the devices searched.
    pub newest_driver: Option<DriverDate>,
}

impl FreshnessRecord {
    /// This record is older than `previous`, for the same source: its metadata version or
    /// its newest driver date went down. Absent values never count as going back.
    pub fn went_back_from(&self, previous: &Self) -> bool {
        let version_back = match (&self.metadata_version, &previous.metadata_version) {
            (Some(now), Some(before)) => now < before,
            _ => false,
        };
        let newest_back = match (self.newest_driver, previous.newest_driver) {
            (Some(now), Some(before)) => now < before,
            _ => false,
        };
        self.source == previous.source && (version_back || newest_back)
    }
}

/// An official vendor page a source suggests, for one device or (with `device_id: None`)
/// for the whole system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDraft {
    pub device_id: Option<DeviceId>,
    pub kind: LinkKind,
    pub label: String,
    /// From the source's compiled-in table of fixed, allow-listed URLs. Never built
    /// from device data or from network responses.
    pub url: String,
}

#[async_trait]
pub trait DriverSource: Send + Sync {
    fn descriptor(&self) -> SourceDescriptor;

    /// Cheap pre-check, e.g. the Dell source applies to Dell systems only.
    fn applies_to(&self, system: &SystemInfo) -> bool;

    /// Searches the devices of `query` in order and hands each device's drafts and
    /// coverage to `sink` as soon as it has them. Stops when `query.budget` says so and
    /// returns `Ok` with `SearchOutcome::stopped` set; devices it delivered keep their
    /// results. `Err` only when the source failed as a whole.
    ///
    /// Network sources receive an allow-list-enforcing HTTP client at construction and must
    /// not return packages hosted outside the allow-list. They build URLs from device data
    /// only with the patterns in ARCHITECTURE.md section 9, and they check each value's
    /// shape and percent-encode it first.
    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError>;

    /// Download location (file URL and published hashes; metadata only) for a draft whose
    /// `package` is `None`, looked up by `source_key`. During `search_updates`, right after
    /// the Windows Update search and only while the Microsoft Update Catalog source is on,
    /// `dm-pipeline` asks the Catalog adapter to resolve each Windows Update draft by its
    /// update ID (with the source off, every Windows Update draft becomes
    /// `InstallMethod::WindowsUpdateOnly`). Catalog search results, and
    /// drafts whose lookup failed with an `Err`, are resolved when a job downloads them.
    /// Ok(None): the source has no public download for this key (Microsoft Update Catalog:
    /// DownloadDialog.aspx answered HTTP 302). Not an error; never retried. A Windows Update
    /// candidate then gets `InstallMethod::WindowsUpdateOnly` (ARCHITECTURE.md 9.2); in a
    /// job, its item ends `ItemOutcome::Skipped`.
    async fn resolve_package(&self, source_key: &str) -> Result<Option<PackageRef>, SourceError> {
        let _ = source_key;
        Ok(None)
    }

    /// Official vendor pages for devices this source cannot check automatically.
    /// No network access.
    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        let _ = query;
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(version: Option<&str>, newest: Option<(u16, u8, u8)>) -> FreshnessRecord {
        FreshnessRecord {
            source: SourceId::MicrosoftUpdateCatalog,
            checked_at: "2026-12-10T10:00:00Z".into(),
            metadata_version: version.map(str::to_owned),
            newest_driver: newest.and_then(|(y, m, d)| DriverDate::new(y, m, d)),
        }
    }

    #[test]
    fn freshness_goes_back_only_on_older_data() {
        let before = record(Some("2026-12-01"), Some((2026, 11, 1)));
        assert!(!record(Some("2026-12-02"), Some((2026, 11, 1))).went_back_from(&before));
        assert!(record(Some("2026-11-30"), Some((2026, 11, 1))).went_back_from(&before));
        assert!(record(None, Some((2025, 1, 1))).went_back_from(&before));
        // Missing values never count as going back.
        assert!(!record(None, None).went_back_from(&before));
        let other = FreshnessRecord {
            source: SourceId::WindowsUpdate,
            ..record(Some("2020-01-01"), None)
        };
        assert!(!other.went_back_from(&before));
    }
}
