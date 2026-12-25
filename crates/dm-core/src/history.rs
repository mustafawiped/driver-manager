use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ids::{DeviceId, HistoryId, JobId, SourceId},
    job::ItemOutcome,
    plan::DriverSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HistoryAction {
    Install,
    Rollback,
    /// The helper ran a vendor installer (`InstallMethod::VendorInstaller`). One entry per
    /// target device.
    VendorInstall,
    /// The user deleted the backup of the entry in `reverts`.
    BackupDeleted,
    /// The helper removed the driver package the device used (`from`). `to` is the driver
    /// Windows chose instead, `None` without one. One entry per device that was on the
    /// package.
    Remove,
    /// The helper installed the device's own driver again: `from` and `to` are the same.
    Reinstall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export)]
pub enum RollbackAvailability {
    Available,
    Unavailable { reason: String },
}

/// One line of `history.jsonl`, the audit trail. Append-only: no line is ever deleted or
/// rewritten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryEntry {
    pub id: HistoryId,
    pub job_id: JobId,
    /// RFC 3339 UTC.
    pub at: String,
    pub action: HistoryAction,
    /// For `Rollback` and `BackupDeleted`: the entry acted on.
    pub reverts: Option<HistoryId>,
    pub device_id: DeviceId,
    pub device_name: String,
    /// As the app reported it; audit only.
    pub source: Option<SourceId>,
    pub from: Option<DriverSnapshot>,
    pub to: Option<DriverSnapshot>,
    /// SHA-256 of the downloaded package file, as the app reported it; audit only.
    pub package_sha256: Option<String>,
    /// `oemNN.inf` the package has in the driver store after the install.
    pub published_inf: Option<String>,
    /// The install added the package to the driver store: before it, no
    /// `%windir%\INF\oem*.inf` had the staged INF's SHA-256. For a `VendorInstall` entry:
    /// the device's new `oem<N>.inf` name was not in `%windir%\INF` before the installer
    /// started (ARCHITECTURE.md 12.6). Only then may the helper delete the package again
    /// (ARCHITECTURE.md 12.1, and 12.4 method 3).
    pub package_added_by_job: bool,
    /// Display only. The helper derives the backup path (`backups\<id>`) from its own entry.
    pub backup_dir: Option<String>,
    #[ts(type = "number | null")]
    pub restore_point_sequence: Option<i64>,
    pub outcome: ItemOutcome,
    /// As written with the entry. The app derives the current availability from later
    /// entries whose `reverts` names this one.
    pub rollback: RollbackAvailability,
}
