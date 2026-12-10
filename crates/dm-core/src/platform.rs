use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::{
    device::Device,
    error::{InstallError, PlatformError, VerifyError},
    helper_proto::{HelperJob, HelperResult},
    ids::DeviceId,
    ipc::{RestoreStatus, ScanOptions},
    job::{InstallReport, JobEvent},
    rank::DriverRank,
    signature::SignatureInfo,
    system::SystemInfo,
    version::{DriverDate, DriverVersion},
};

/// Hardware inventory. Blocking; async callers use `tokio::task::spawn_blocking`.
pub trait HardwareInventory: Send + Sync {
    fn system_info(&self) -> Result<SystemInfo, PlatformError>;
    fn devices(&self, options: &ScanOptions) -> Result<Vec<Device>, PlatformError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageVerification {
    pub inf_path: PathBuf,
    pub catalog_path: PathBuf,
    pub catalog_signature: SignatureInfo,
    /// Every file the INF references (its `[SourceDisksFiles*]` sections), relative to the
    /// INF's directory. Each one is a member of the catalog. Only these files, the INF and
    /// the catalog are staged; anything else in the directory is left behind.
    pub files: Vec<PathBuf>,
}

pub trait PackageVerifier: Send + Sync {
    /// Authenticode check of one signed file (.exe, .msi, .cab).
    fn verify_file(&self, path: &Path) -> Result<SignatureInfo, VerifyError>;

    /// Verifies the catalog's signature and its signing policy (WHQL; attestation only when
    /// `allow_attestation`, which is `UpdatePolicy::allow_attestation_signed`), then that the
    /// INF and every file it references are members of that catalog. A referenced file that
    /// is missing or not a member fails the package.
    fn verify_driver_package(
        &self,
        inf_path: &Path,
        allow_attestation: bool,
    ) -> Result<PackageVerification, VerifyError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleMatch {
    pub rank: DriverRank,
    pub matched_id: String,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    pub provider: Option<String>,
}

/// Asks Windows itself how it would rank a candidate INF for a device, without installing.
pub trait RankingOracle: Send + Sync {
    /// `Ok(None)`: the INF does not match the device at all.
    fn rank(
        &self,
        device: &DeviceId,
        inf_path: &Path,
    ) -> Result<Option<OracleMatch>, PlatformError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestorePointStart {
    pub sequence: i64,
    /// Windows returned an existing point instead of creating a new one (it does this
    /// silently when a point was created recently; see ARCHITECTURE.md, section 12).
    /// `begin` reads the highest sequence number from WMI first; `reused` is
    /// `sequence <= that value`.
    pub reused: bool,
}

pub trait RestorePoints: Send + Sync {
    /// Unprivileged, best effort: fields the app cannot read come back as `None`.
    fn status(&self) -> Result<RestoreStatus, PlatformError>;
    /// Elevated. Opens a restore point. `InstallError::RestorePointDisabled` when
    /// System Protection is off; never turns protection on.
    fn begin(&self, description: &str) -> Result<RestorePointStart, InstallError>;
    /// Elevated. Commits or cancels a point this helper created. Never called when begin()
    /// returned `reused == true`, because cancelling would remove a restore point this
    /// helper did not create.
    fn end(&self, sequence: i64, committed: bool) -> Result<(), InstallError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackMethod {
    /// Windows' own "Roll Back Driver" backup (one level deep, kept by Windows).
    WindowsBackup,
    /// Add the package exported before the update back to the driver store
    /// (`SetupCopyOEMInfW`; never `DiInstallDriverW`, which would also install it on other
    /// devices), then install it on this device only with `DiInstallDevice`.
    ExportedPackage { inf_path: PathBuf },
    /// No earlier third-party driver to return to: remove the package the update added
    /// and let Windows pick the best remaining driver (often the in-box one). Affects every
    /// device that uses `published_inf`, not only `device`. Only for a package the job
    /// added (`HistoryEntry::package_added_by_job`).
    RemoveNewPackage { published_inf: String },
}

/// Elevated driver-store operations. Implemented and called only inside `dm-helper`.
pub trait DriverInstaller: Send + Sync {
    /// Copies an installed third-party package (`oemNN.inf`) out of the driver store and
    /// returns the exported INF path. In-box drivers are not exported: Windows keeps them.
    fn export_package(&self, published_inf: &str, dest_dir: &Path)
    -> Result<PathBuf, InstallError>;

    /// Stages the package, then asks Windows to install it on these devices, with no force
    /// flags: Windows still applies its own ranking. Windows also updates every other present
    /// device the package matches better (`PlanItem::also_affected`). The report lists which
    /// devices use the package afterwards.
    fn install(&self, inf_path: &Path, devices: &[DeviceId])
    -> Result<InstallReport, InstallError>;

    /// With `RemoveNewPackage`, every device on the package moves; the report lists them all.
    fn rollback(
        &self,
        device: &DeviceId,
        method: &RollbackMethod,
    ) -> Result<InstallReport, InstallError>;

    /// Removes a published package from the driver store. With `uninstall`, devices using
    /// it are switched to their next-best driver first. Called only for a package the job
    /// added (`HistoryEntry::package_added_by_job`).
    fn delete_package(&self, published_inf: &str, uninstall: bool) -> Result<(), InstallError>;
}

/// Starts the elevated helper for one job and runs the pipe exchange (section 17).
/// Blocking; async callers use `tokio::task::spawn_blocking`.
pub trait HelperLauncher: Send + Sync {
    /// The caller has already checked the serialized job against `MAX_MESSAGE_BYTES`.
    /// Passes every streamed `JobEvent` to `on_event`, sends `ToHelper::Cancel` once
    /// `cancel` is set, and returns the helper's result. `InstallError::ElevationDenied`
    /// when the user declines the UAC prompt.
    fn run(
        &self,
        job: &HelperJob,
        on_event: &mut dyn FnMut(JobEvent),
        cancel: &AtomicBool,
    ) -> Result<HelperResult, InstallError>;
}

/// Runs a vendor EXE in its extract-only mode for `InstallMethod::ExtractedInf`:
/// unelevated, in a Job Object, with a timeout (ARCHITECTURE.md 11.4). Blocking.
pub trait VendorExtractor: Send + Sync {
    /// Runs the verified `exe` with exactly `args`, from the source's compiled-in switch
    /// table, into `out_dir`, which must exist and be empty. When `timeout` passes, the
    /// whole process tree is ended and the call fails.
    fn extract(
        &self,
        exe: &Path,
        args: &[String],
        out_dir: &Path,
        timeout: Duration,
    ) -> Result<(), PlatformError>;
}
