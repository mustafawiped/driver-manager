use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::{InstallMethod, LinkKind, PackageRef},
    device::Device,
    error::SourceError,
    ids::{DeviceId, SourceId},
    plan::RiskFlag,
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
}

/// Static facts about a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDescriptor {
    pub id: SourceId,
    pub name: &'static str,
    pub tier: TrustTier,
    /// 1 = Microsoft, 2 = OEM, 3 = chip vendor (the spec's priority order).
    pub priority: u8,
    /// What the source receives from this PC, from the per-source table in
    /// ARCHITECTURE.md 9.11.
    pub sends: &'static str,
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
    pub devices: &'a [Device],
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
    /// Risks the source knows at search time, for example `NotOfferedByWindowsUpdate` from
    /// the Catalog or `FragileSource` from a fragile source.
    pub risks: Vec<RiskFlag>,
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

    /// Network search. Implementations receive an allow-list-enforcing HTTP client at
    /// construction and must not return packages hosted outside the allow-list. They build
    /// URLs from device data only with the patterns in ARCHITECTURE.md section 9, and they
    /// check each value's shape and percent-encode it first.
    async fn search(&self, query: SourceQuery<'_>) -> Result<Vec<CandidateDraft>, SourceError>;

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
