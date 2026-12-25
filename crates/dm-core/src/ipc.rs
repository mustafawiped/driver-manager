use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::{DriverCandidate, VendorLink},
    device::{Device, DeviceStatus, DriverWarning},
    error::AppError,
    history::HistoryEntry,
    ids::{CandidateId, DeviceId, HistoryId, JobId, SourceId},
    job::LogLevel,
    search::{
        CheckState, NoDriverExplanation, NoDriverReason, QueryRecord, SourceCoverage, StopReason,
    },
    system::SystemInfo,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScanOptions {
    /// Also list devices that are installed but not connected ("phantoms"), located with
    /// `CM_LOCATE_DEVNODE_PHANTOM` (ARCHITECTURE.md 8.1).
    pub include_not_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceView {
    pub device: Device,
    pub status: DeviceStatus,
    /// How far the latest search got for this device (D37); `NotSearched` before any.
    pub check: CheckState,
    /// Why no driver is offered (D30), once a search found none for a device that is
    /// missing its driver or runs on a driver that ships with Windows. The device detail
    /// has the evidence (`DeviceDetail::no_driver`).
    pub no_driver_reason: Option<NoDriverReason>,
    /// Risks of the driver already installed (D29). Computed at scan time.
    pub driver_warnings: Vec<DriverWarning>,
    /// The best offered candidate (ARCHITECTURE.md 10.5, `DriverCandidate::can_be_best`);
    /// never a to-be-confirmed one. It can be a `WindowsUpdateOnly` offer, which is not
    /// installable and gets no checkbox.
    pub best_candidate: Option<CandidateId>,
    /// `best_candidate` is set and that candidate `is_installable()`. The device list shows
    /// a checkbox, which selects `best_candidate`, only when this is true. The backend
    /// computes it, so the list needs no `DeviceDetail` (ARCHITECTURE.md 10.5).
    pub best_candidate_installable: bool,
    /// The device no longer uses the driver this history entry installed (D12).
    pub changed_since_install: Option<HistoryId>,
    /// Official vendor pages for this device: driver pages for sources that are link-out
    /// only, and companion-software pages (for example for keyboards and mice that need
    /// no driver). Opened through `open_link`.
    pub links: Vec<VendorLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InventorySnapshot {
    pub taken_at: String,
    pub system: SystemInfo,
    pub devices: Vec<DeviceView>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchRequest {
    /// `None` = every device in the current snapshot. `NoDriverNeeded` devices (D17,
    /// ARCHITECTURE.md 8.3) are always left out.
    pub devices: Option<Vec<DeviceId>>,
    /// `None` = every enabled source.
    pub sources: Option<Vec<SourceId>>,
    /// "Search deeper" (D22, D31): every Catalog ID level and OS partition, past the
    /// ladder's stop rule, and the per-device Catalog lookup for a device on a generic
    /// driver. The device detail sends it for that one device.
    pub search_deeper: bool,
    /// Quick or Detailed check (`SearchDepth`); a request without it is a Quick check.
    #[serde(default)]
    pub depth: SearchDepth,
}

/// How much of the PC a whole-PC search covers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SearchDepth {
    /// The Catalog and the other network sources ask only for devices whose drivers are
    /// often updated (graphics, audio, network, Bluetooth, camera, vendor system drivers),
    /// in the network budget (5 minutes). A device the Catalog did not reach in it is
    /// checked there when the user opens it.
    #[default]
    Quick,
    /// The network sources ask for every searched device, generic drivers included, with
    /// no time limit: the search waits until every source finishes or the user stops it.
    Detailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", content = "detail", rename_all = "camelCase")]
#[ts(export)]
pub enum SourceOutcome {
    Ok,
    Skipped(String),
    Failed(AppError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceReport {
    pub source: SourceId,
    pub outcome: SourceOutcome,
    /// Candidates kept after screening, `NotApplicable` ones included.
    pub candidates: u32,
    #[ts(type = "number")]
    pub elapsed_ms: u64,
    /// RFC 3339 UTC.
    pub started_at: String,
    /// RFC 3339 UTC.
    pub finished_at: String,
    /// Set when cancel or the source's time budget stopped it early (D37).
    pub stopped: Option<StopReason>,
    /// Devices the source was asked to search, after the search policy (D31, D37).
    pub devices_planned: u32,
    /// Per-device coverage counts (`CoverageState`); devices never delivered count as not
    /// reached. The four add up to `devices_planned`.
    pub devices_complete: u32,
    pub devices_partial: u32,
    pub devices_failed: u32,
    pub devices_not_reached: u32,
    /// Of `devices_complete`: devices with more results than the Catalog shows, of which
    /// only the newest were read (`SourceCoverage::too_many_results`).
    #[serde(default)]
    pub devices_too_many_results: u32,
    /// Raw results before screening: WUA driver entries, Catalog rows, Driver Store nodes.
    pub results: u32,
    /// Every Catalog query of this search, in order (D22); empty for other sources.
    pub queries: Vec<QueryRecord>,
    /// RFC 3339 UTC time of the oldest data used (D39 "data as of").
    pub data_as_of: Option<String>,
    /// The source's data is older than what the app saw before (D39,
    /// `FreshnessRecord::went_back_from`). Results are shown, with this warning.
    pub metadata_went_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceUpdate {
    pub device_id: DeviceId,
    pub status: DeviceStatus,
    /// Same rule as `DeviceView::check`.
    pub check: CheckState,
    /// Same rule as `DeviceView::no_driver_reason`.
    pub no_driver_reason: Option<NoDriverReason>,
    /// Same rule as `DeviceView::best_candidate`.
    pub best_candidate: Option<CandidateId>,
    /// Same rule as `DeviceView::best_candidate_installable`.
    pub best_candidate_installable: bool,
}

/// Streamed over a Tauri `Channel<SearchEvent>` during `search_updates`. `DeviceUpdated`
/// comes per device as soon as a source is done with it, not after the whole source
/// (D37); a device can get several, one per source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
#[ts(export)]
pub enum SearchEvent {
    SourceStarted(SourceId),
    SourceFinished(SourceReport),
    DeviceUpdated(DeviceUpdate),
    /// How far the search is, sent at its start and whenever a source finishes a device
    /// or finishes as a whole.
    Progress(SearchProgress),
}

/// Device lookups done out of all planned ones, over every source of the search. A
/// source that finishes (or stops) counts all of its devices as done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchProgress {
    pub done: u32,
    pub total: u32,
}

/// A newer release of the app (`check_update`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    /// The new version, such as `0.1.2`.
    pub version: String,
    /// The running version.
    pub current_version: String,
    /// The release notes, as published.
    pub notes: Option<String>,
}

/// Streamed while `install_update` runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
#[ts(export)]
pub enum UpdateEvent {
    /// Bytes of the installer downloaded so far, and its size when the server sent it.
    Downloading { done: u32, total: Option<u32> },
    /// The installer is verified and starts; Windows closes the app to install it.
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchSummary {
    pub sources: Vec<SourceReport>,
    pub devices: Vec<DeviceUpdate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceDetail {
    pub view: DeviceView,
    /// Every candidate of the latest search, the all-candidates view included
    /// (`DriverCandidate::hidden_by_default`).
    pub candidates: Vec<DriverCandidate>,
    pub history: Vec<HistoryEntry>,
    /// What each source covered for this device in the latest search (D22, D30); empty
    /// before any search.
    pub coverage: Vec<SourceCoverage>,
    /// Set together with `DeviceView::no_driver_reason`: the reason, its evidence and
    /// whether the search was complete (D30).
    pub no_driver: Option<NoDriverExplanation>,
}

/// An install plan (`dry_run: false`) accepts only candidates that
/// `DriverCandidate::is_installable`. A dry-run plan accepts candidates that
/// `is_installable` or `is_checkable`; the detail panel's Check button sends one. Anything
/// else fails with `InvalidInput`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanRequest {
    pub candidates: Vec<CandidateId>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RollbackRequest {
    pub history_id: HistoryId,
    pub dry_run: bool,
}

/// `plan_remove` and `plan_reinstall`: the change applies to the driver `device` uses now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceDriverRequest {
    pub device: DeviceId,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryQuery {
    pub device: Option<DeviceId>,
    pub limit: Option<u32>,
}

/// Filter for `list_log`, which reads the app and helper JSON logs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogQuery {
    pub job: Option<JobId>,
    pub device: Option<DeviceId>,
    pub limit: Option<u32>,
}

/// One log line, as the History view's Log tab shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogRecord {
    /// RFC 3339 UTC.
    pub at: String,
    pub level: LogLevel,
    pub message: String,
    pub job_id: Option<JobId>,
    pub device_id: Option<DeviceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestoreStatus {
    /// System Protection on for the system drive. `None` when the unprivileged app
    /// cannot tell; the helper finds out when it tries to create a point.
    pub enabled: Option<bool>,
    /// RFC 3339 time of the newest restore point, if known.
    pub last_created: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HostPurpose {
    Metadata,
    Download,
    LinkOut,
    /// The assistant's Messages API (D45): a JSON POST with the user's key, streamed.
    Assistant,
}

/// One row of `crates/dm-sources/allowlist.json`, which is compiled in with `include_str!`
/// and parsed with `serde_json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AllowedHost {
    pub host: String,
    /// None for companion-software hosts (ARCHITECTURE.md 9.9), which belong to no source.
    pub source: Option<SourceId>,
    pub purpose: HostPurpose,
    /// True when a vendor page or document names this host as official.
    pub verified: bool,
}
