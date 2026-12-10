use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::{DriverCandidate, VendorLink},
    device::{Device, DeviceStatus},
    error::AppError,
    history::HistoryEntry,
    ids::{CandidateId, DeviceId, HistoryId, JobId, SourceId},
    job::LogLevel,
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
    /// The best offered candidate (ARCHITECTURE.md 10.5); never a to-be-confirmed one.
    /// It can be a `WindowsUpdateOnly` offer, which is not installable and gets no checkbox.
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
    pub candidates: u32,
    #[ts(type = "number")]
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceUpdate {
    pub device_id: DeviceId,
    pub status: DeviceStatus,
    /// Same rule as `DeviceView::best_candidate`.
    pub best_candidate: Option<CandidateId>,
    /// Same rule as `DeviceView::best_candidate_installable`.
    pub best_candidate_installable: bool,
}

/// Streamed over a Tauri `Channel<SearchEvent>` during `search_updates`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
#[ts(export)]
pub enum SearchEvent {
    SourceStarted(SourceId),
    SourceFinished(SourceReport),
    DeviceUpdated(DeviceUpdate),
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
    pub candidates: Vec<DriverCandidate>,
    pub history: Vec<HistoryEntry>,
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
