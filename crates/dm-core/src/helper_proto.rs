use serde::{Deserialize, Serialize};

use crate::{
    ids::{CandidateId, DeviceId, HistoryId, JobId, SourceId},
    job::{ItemOutcome, JobEvent},
    lang::Language,
    plan::RiskFlag,
    version::{DriverDate, DriverVersion},
};

/// 2: `HelperJob::language`. 3: `HelperItem::Remove` and `HelperItem::Reinstall`.
pub const HELPER_PROTOCOL_VERSION: u32 = 3;

/// Largest pipe message either side accepts: 16 MiB. The app checks the serialized job
/// against it before it launches the helper.
pub const MAX_MESSAGE_BYTES: usize = 16 << 20;

/// One job. It carries no policy: the helper reads `UpdatePolicy`, including
/// `UpdatePolicy::allow_attestation_signed`, from HKLM itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperJob {
    pub protocol: u32,
    /// Log field only; the helper never builds a path from it.
    pub job_id: JobId,
    /// Description for the restore point the helper creates before the first change. A job
    /// whose items are all `DeleteBackup` changes no driver: the helper creates no point
    /// and ignores `proceed_without_restore_point` (`RestorePointPlan::NotNeeded`).
    pub restore_point_description: String,
    /// The app's language: the helper's dialog, log lines and outcome messages use it.
    pub language: Language,
    /// The user agreed (`Confirmation`) to continue if Windows creates no new restore
    /// point. When `false` and no new point is created, the helper changes nothing. A job
    /// whose items are all `DeleteBackup` tries no point, so it ignores this field
    /// (`RestorePointPlan::NotNeeded`). The helper's own dialog (D21) shows this choice.
    pub proceed_without_restore_point: bool,
    pub items: Vec<HelperItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDigest {
    /// Path relative to the order's `source_dir`, `/`-separated. No `..`, root, drive,
    /// colon or control characters; the helper rejects the whole order otherwise. On a
    /// hash mismatch the helper reports this path only, never the hash it computed.
    pub path: String,
    /// Lowercase hex SHA-256 of the whole file (not the catalog's member hash).
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOrder {
    pub candidate_id: CandidateId,
    /// Absolute path of the verified package in the app's per-user work directory.
    /// Untrusted: the helper accepts it only inside the app user's
    /// `%LOCALAPPDATA%\DriverManager\work\` on a fixed local drive, and reads it while
    /// impersonating that user (ARCHITECTURE.md 12.1). It copies the listed files into its
    /// admin-only staging directory, hashing while it copies, and verifies the copy.
    pub source_dir: String,
    /// INF path relative to `source_dir`; also listed in `files`.
    pub inf: String,
    /// Complete file list: the INF, its catalog and every file the INF references.
    /// The helper copies nothing else and fails the item on a missing file or a
    /// hash mismatch.
    pub files: Vec<FileDigest>,
    pub devices: Vec<DeviceId>,
    /// Other present devices the confirmed plan showed (`PlanItem::also_affected`). The
    /// helper ranks every present device. If the package would take a device outside
    /// `devices` and `also_affected`, the item ends `Blocked(PlanChanged)`.
    pub also_affected: Vec<DeviceId>,
    /// Risk flags the user acknowledged. If the package would take a `BootCritical`
    /// device and `BootCritical` is not here, the item ends `Blocked(PlanChanged)`.
    pub acknowledged_risks: Vec<RiskFlag>,
    /// `DriverVer` the app read; the helper reads the staged INF again and compares.
    pub expected_version: DriverVersion,
    pub expected_date: DriverDate,
    /// Reported by the app; written to history for audit only, never used for a decision.
    pub source: SourceId,
    /// Reported by the app; written to history for audit only, never used for a decision.
    pub package_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackOrder {
    /// The helper looks this entry up in its own history file. The app sends no paths.
    pub history_id: HistoryId,
    /// Must be the entry's `device_id`; the helper rejects the order otherwise.
    pub device: DeviceId,
    /// Other present devices that use the package, as the rollback plan showed them.
    /// Method 3 (`RollbackMethod::RemoveNewPackage`) moves them too. The helper checks the
    /// set again, ends the item `Blocked(PlanChanged)` when it differs, and writes a
    /// history entry for every device it moved. It refuses method 3 when the oracle finds
    /// no other matching driver for one of these devices (ARCHITECTURE.md 12.4).
    pub also_affected: Vec<DeviceId>,
    /// Risk flags the user acknowledged; the same `BootCritical` rule as `InstallOrder`.
    pub acknowledged_risks: Vec<RiskFlag>,
}

/// Runs a vendor installer (`InstallMethod::VendorInstaller`). The helper copies the EXE
/// into its admin-only `vendor\` directory, hashing while it copies. It checks the copy's
/// signer against the vendor-installer pins compiled into the helper, on a handle opened
/// with `FILE_SHARE_READ` only and kept open until the process has started. After its
/// dialog (D21), a restore point and an export of each target device's driver, it starts
/// the installer visibly and waits for it to exit. It then reads each target device's
/// driver, writes one `HistoryAction::VendorInstall` entry per device, and deletes the copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorInstallOrder {
    pub candidate_id: CandidateId,
    /// Directory of the verified installer; the same rules as `InstallOrder::source_dir`.
    pub source_dir: String,
    /// The installer EXE, relative to `source_dir`.
    pub file: FileDigest,
    pub devices: Vec<DeviceId>,
    /// Reported by the app; written to history for audit only, never used for a decision.
    pub source: SourceId,
    /// Reported by the app; written to history for audit only, never used for a decision.
    pub package_sha256: String,
}

/// Deletes the exported backup of one history entry, then appends a
/// `HistoryAction::BackupDeleted` entry. The helper derives the path from its own entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteBackupOrder {
    pub history_id: HistoryId,
}

/// Removes the driver package a device uses. Windows moves every device on the package to
/// its next-best driver, or leaves it without one. The helper exports the package first and
/// writes one `HistoryAction::Remove` entry per device (ARCHITECTURE.md 12.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveOrder {
    pub device: DeviceId,
    /// The INF the plan showed. Only compared: the helper reads the device's INF itself and
    /// ends the item `Blocked(PlanChanged)` when it is another one.
    pub inf_name: String,
    /// Other present devices on the package, as the plan showed them. The helper checks the
    /// set again and ends the item `Blocked(PlanChanged)` when it differs.
    pub also_affected: Vec<DeviceId>,
    /// Risk flags the user acknowledged; every risk the helper finds must be here.
    pub acknowledged_risks: Vec<RiskFlag>,
}

/// Installs the driver a device already uses once more, on this device only, from the INF
/// Windows already has (ARCHITECTURE.md 12.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReinstallOrder {
    pub device: DeviceId,
    /// The INF the plan showed; the same rule as `RemoveOrder::inf_name`.
    pub inf_name: String,
    /// Risk flags the user acknowledged; every risk the helper finds must be here.
    pub acknowledged_risks: Vec<RiskFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum HelperItem {
    Install(InstallOrder),
    Rollback(RollbackOrder),
    VendorInstall(VendorInstallOrder),
    DeleteBackup(DeleteBackupOrder),
    Remove(RemoveOrder),
    Reinstall(ReinstallOrder),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperResult {
    /// Same order as `HelperJob::items`.
    pub outcomes: Vec<ItemOutcome>,
    pub restore_point_sequence: Option<i64>,
    /// Windows reused an existing restore point instead of creating a new one.
    pub restore_point_reused: bool,
}

/// App-to-helper messages. Struct variants keep the internal `type` tag unambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToHelper {
    /// `nonce` is the value the app passed on the helper's command line.
    Hello {
        protocol: u32,
        nonce: String,
    },
    Job {
        job: HelperJob,
    },
    /// Stop before the next irreversible step. Refused once a vendor installer has started.
    Cancel,
}

/// Helper-to-app messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FromHelper {
    Hello { protocol: u32, pid: u32 },
    Event { event: JobEvent },
    Result { result: HelperResult },
}
