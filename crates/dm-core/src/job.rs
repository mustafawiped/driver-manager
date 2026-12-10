use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::Verdict,
    error::AppError,
    ids::{CandidateId, DeviceId, JobId},
    signature::SignatureInfo,
};

/// The app reports the stages up to `AwaitingElevation`; the helper reports the rest.
/// Step numbers are the rows of ARCHITECTURE.md 11.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JobStage {
    /// 11.2 step 1: download over HTTPS from allow-listed hosts.
    Downloading,
    /// 11.2 steps 2 to 4: size, published hash, container signature.
    Verifying,
    /// 11.2 step 5.
    Extracting,
    /// 11.2 steps 6 to 9: INF sanity, catalog signature, membership, `SetupVerifyInfFileW`.
    VerifyingCatalog,
    /// 11.2 step 10: the ranking oracle.
    Ranking,
    AwaitingElevation,
    /// The helper copies the package into its admin-only directory and checks the copy
    /// again: 11.2 steps 6 to 10, or the signer pin of a vendor installer. Its own
    /// confirmation dialog (D21) follows.
    Staging,
    CreatingRestorePoint,
    BackingUp,
    Installing,
    Finalizing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StageEvent {
    /// Index into the plan's items; `None` for job-wide stages.
    pub item: Option<u32>,
    pub stage: JobStage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProgressEvent {
    pub item: u32,
    #[ts(type = "number")]
    pub done_bytes: u64,
    #[ts(type = "number | null")]
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogEvent {
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallReport {
    /// `oemNN.inf` name the package has in the driver store after the install
    /// (ARCHITECTURE.md 12.1).
    pub published_inf: Option<String>,
    /// Selected devices that use the new driver afterwards.
    pub devices_updated: Vec<DeviceId>,
    /// Devices the user did not select that Windows moved to the package as well. Each
    /// gets its own history entry.
    pub also_updated: Vec<DeviceId>,
    pub reboot_required: bool,
}

/// What a dry run found after download, verification and the oracle. `execute_plan`
/// copies `verdict` and `signature.kind` into the stored `DriverCandidate` and recomputes
/// the device status, so a candidate the oracle confirms becomes an offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DryRunReport {
    /// Selected devices the package would update.
    pub devices: Vec<DeviceId>,
    /// The exact set of other present devices it would update.
    pub also_affected: Vec<DeviceId>,
    pub verdict: Verdict,
    pub signature: SignatureInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "result", content = "detail", rename_all = "camelCase")]
#[ts(export)]
pub enum ItemOutcome {
    Installed(InstallReport),
    RolledBack(InstallReport),
    /// Dry run: downloaded and verified; nothing on the system changed.
    WouldInstall(DryRunReport),
    /// Refused by policy or verification. Never retried automatically.
    Blocked(AppError),
    Failed(AppError),
    Skipped(String),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItemDoneEvent {
    pub item: u32,
    pub candidate: Option<CandidateId>,
    pub outcome: ItemOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobStarted {
    /// The ID `cancel_job` takes.
    pub job_id: JobId,
    pub dry_run: bool,
}

/// Streamed over a Tauri `Channel<JobEvent>` while a job runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
#[ts(export)]
pub enum JobEvent {
    /// Always the first event `execute_plan` sends; never forwarded from the helper.
    Started(JobStarted),
    Stage(StageEvent),
    Progress(ProgressEvent),
    Log(LogEvent),
    ItemDone(ItemDoneEvent),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobSummary {
    pub job_id: JobId,
    pub dry_run: bool,
    /// Same order as the plan's items.
    pub outcomes: Vec<ItemOutcome>,
    pub reboot_required: bool,
    #[ts(type = "number | null")]
    pub restore_point_sequence: Option<i64>,
    /// Windows reused an existing restore point instead of creating a new one.
    pub restore_point_reused: bool,
}
