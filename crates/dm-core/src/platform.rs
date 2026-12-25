use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::{
    device::Device,
    error::{InstallError, PlatformError, VerifyError},
    helper_proto::{HelperJob, HelperResult},
    ids::DeviceId,
    ipc::{RestoreStatus, ScanOptions},
    job::{InstallReport, JobEvent},
    rank::DriverRank,
    search::StopReason,
    signature::SignatureInfo,
    system::SystemInfo,
    version::{DriverDate, DriverVersion},
};

/// A time budget with a cancel flag, for blocking platform calls and source searches
/// (D37). Cancellation wins over time.
#[derive(Debug, Clone)]
pub struct Budget {
    /// Set by the caller when the user cancels.
    pub cancel: Arc<AtomicBool>,
    /// The call gives up at this moment and keeps what it has.
    pub deadline: Instant,
}

impl Budget {
    pub fn new(cancel: Arc<AtomicBool>, deadline: Instant) -> Self {
        Self { cancel, deadline }
    }

    /// Why work must stop at `now`, if it must. Takes the time as an argument, so this
    /// crate never reads the clock.
    pub fn stop_reason(&self, now: Instant) -> Option<StopReason> {
        if self.cancel.load(Ordering::Relaxed) {
            Some(StopReason::Cancelled)
        } else if now >= self.deadline {
            Some(StopReason::OutOfTime)
        } else {
            None
        }
    }

    /// The same cancel flag with a deadline no later than `deadline`: a part of the work
    /// (one device, one request) gets a share of the whole budget.
    pub fn narrowed(&self, deadline: Instant) -> Self {
        Self {
            cancel: Arc::clone(&self.cancel),
            deadline: deadline.min(self.deadline),
        }
    }
}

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

/// Where a Windows Update Agent search goes (`IUpdateSearcher::ServerSelection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WuaServer {
    /// `ssWindowsUpdate` (2). Returns drivers without registering the Microsoft Update
    /// service [verified locally, 2026-12-10, ARCHITECTURE.md 3].
    WindowsUpdate,
    /// `ssDefault` (0): the server the PC is set up for, such as WSUS on a managed PC (D9).
    Default,
}

/// One Windows Update driver search (D34: the app runs two, automatic and optional).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WuaQuery {
    /// `BrowseOnly=1`: optional updates. `BrowseOnly=0`: the ones Windows Update would
    /// install by itself.
    pub optional: bool,
    pub server: WuaServer,
}

impl WuaQuery {
    /// The search criteria string, exactly as `IUpdateSearcher::BeginSearch` gets it.
    pub fn criteria(&self) -> String {
        format!(
            "IsInstalled=0 and Type='Driver' and IsHidden=0 and BrowseOnly={}",
            u8::from(self.optional)
        )
    }
}

/// One driver entry of one Windows Update driver update: an entry of
/// `IWindowsDriverUpdate4::WindowsDriverUpdateEntries`, or, when the update has none, the
/// update's own `IWindowsDriverUpdate` fields. An update that serves several hardware IDs
/// gives one value per entry, all with the same `update_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WuaDriverOffer {
    /// `IUpdate::Identity.UpdateID`, a lowercase GUID without braces.
    pub update_id: String,
    /// `IUpdate::Identity.RevisionNumber`.
    pub revision: i32,
    /// `IUpdate::Title`.
    pub title: String,
    /// `DriverHardwareID`: the hardware or compatible ID the entry targets.
    pub hardware_id: String,
    /// `DriverProvider`.
    pub provider: Option<String>,
    /// `DriverManufacturer`.
    pub manufacturer: Option<String>,
    /// `DriverModel`.
    pub model: Option<String>,
    /// `DriverClass`: the INF class.
    pub class: Option<String>,
    /// `DriverVerDate`, date part only. WUA reports no driver version.
    pub date: Option<DriverDate>,
    /// `IUpdate::BrowseOnly`: an optional update.
    pub browse_only: bool,
}

/// The Windows Update Agent's driver search. Unelevated; never registers a service and
/// never calls WUA Download or Install (ARCHITECTURE.md 9.2).
pub trait WindowsUpdateAgent: Send + Sync {
    /// Blocking. Runs on its own thread with its own COM apartment (D37) and never blocks
    /// the device list. Uses `IUpdateSearcher::BeginSearch` and, when `budget` stops the
    /// search, `ISearchJob::RequestAbort`; it then returns `PlatformError::stopped`. Other
    /// failures carry the HRESULT in `PlatformError::code`. The implementation retries
    /// `0x80248001` and `0x8024402D` with backoff, within the budget; callers must not retry.
    fn search_drivers(
        &self,
        query: &WuaQuery,
        budget: &Budget,
    ) -> Result<Vec<WuaDriverOffer>, PlatformError>;
}

/// One driver node of a device's compatible-driver list, as Windows ranks it (D24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreDriver {
    /// Full path of the INF Windows read: a published `%windir%\INF\oem<N>.inf` or an
    /// in-box INF. Stays in the backend; never sent to the UI.
    pub inf_path: PathBuf,
    /// The same INF inside the driver store (`%windir%\System32\DriverStore\FileRepository\
    /// <name>_<hash>\<name>.inf`, `SetupGetInfDriverStoreLocationW`): its folder holds every
    /// file of the package, which `%windir%\INF` does not. `None` when Windows did not say.
    /// Installing or checking a Driver Store candidate reads the package from here.
    pub package_inf: Option<PathBuf>,
    pub inf_section: Option<String>,
    /// The driver node's description (`SP_DRVINFO_DATA.Description`).
    pub description: Option<String>,
    pub provider: Option<String>,
    pub manufacturer: Option<String>,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    /// `SP_DRVINSTALL_PARAMS.Rank`: Windows' own rank for this device.
    pub rank: DriverRank,
    /// The device's own ID the node matched, read from the rank's match type and index
    /// (`DriverRank::matched_id`); `None` when the match type is undefined.
    pub matched_id: Option<String>,
    /// The device uses this driver node now. Listed too: it is a rollback target.
    pub installed: bool,
    /// Windows will not use the node (`DNF_BAD_DRIVER`). `DNF_EXCLUDEFROMLIST`
    /// (`ExcludeFromSelect`) does not count: it only hides a node from manual selection, and
    /// Windows still installs such nodes automatically.
    pub excluded: bool,
    /// The INF's signature, from the same check and cache as the installed drivers
    /// (ARCHITECTURE.md 8.2); `None` when the check could not run.
    pub signature: Option<SignatureInfo>,
}

/// Pure. What Windows would choose from `list` (best first) without the package `removed`:
/// `None` when no other usable driver matches.
pub fn next_best<'a>(list: &'a [StoreDriver], removed: &str) -> Option<&'a StoreDriver> {
    list.iter().find(|d| {
        !d.excluded
            && d.inf_path
                .file_name()
                .is_some_and(|n| !n.to_string_lossy().eq_ignore_ascii_case(removed))
    })
}

/// The Driver Store as a source: what Windows itself would choose from the packages
/// already on this PC (D24, ARCHITECTURE.md 9.12).
pub trait DriverStoreSearch: Send + Sync {
    /// Blocking and unprivileged. Builds the device's compatible-driver list from the
    /// published INFs (`DI_FLAGSEX_SEARCH_PUBLISHED_INFS`) and in-box INFs, and returns it
    /// best first by the Windows rule (`SelectionKey::preference`). All SetupAPI work runs on
    /// one dedicated thread, and no `HDEVINFO` is shared between threads (D37). When
    /// `budget` stops it, a watchdog calls `SetupDiCancelDriverInfoSearch` and the call
    /// returns `PlatformError::stopped`. Never `DIF_SELECTBESTCOMPATDRV` (10.3).
    fn compatible_drivers(
        &self,
        device: &DeviceId,
        budget: &Budget,
    ) -> Result<Vec<StoreDriver>, PlatformError>;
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

    /// Removes a package the user chose to remove (`HelperItem::Remove`), whoever installed
    /// it: every device on it moves to its next-best driver. The helper has exported it
    /// before. Returns whether Windows needs a restart to finish; the helper reads which
    /// devices moved itself.
    fn remove_package(&self, published_inf: &str) -> Result<bool, InstallError>;

    /// Installs the driver of `%windir%\INF\<inf_name>` with exactly this version and date on
    /// `device` alone, though the device uses it already. `inf_name` may be an in-box INF.
    /// Returns whether Windows needs a restart to finish.
    fn reinstall(
        &self,
        device: &DeviceId,
        inf_name: &str,
        version: DriverVersion,
        date: DriverDate,
    ) -> Result<bool, InstallError>;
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

/// Free space on a volume, for the check before each download (ARCHITECTURE.md 11.1).
/// Unprivileged and blocking.
pub trait DiskSpace: Send + Sync {
    /// Bytes the current user may still write on the volume that holds `path`, an existing
    /// folder (`GetDiskFreeSpaceExW`, `FreeBytesAvailableToCaller`: quotas count).
    fn available_bytes(&self, path: &Path) -> Result<u64, PlatformError>;
}

/// The current user's credential store (Windows Credential Manager), for secrets such as
/// the assistant's API key ([`crate::assistant::API_KEY_SECRET`]). Values never appear in
/// logs or errors. Blocking.
pub trait SecretStore: Send + Sync {
    /// The stored value, or `None` when there is none.
    fn get(&self, name: &str) -> Result<Option<String>, PlatformError>;
    /// Stores `value` for this user on this PC only (not roaming), replacing any earlier one.
    fn set(&self, name: &str, value: &str) -> Result<(), PlatformError>;
    /// Removes the value; `Ok` when there was none.
    fn delete(&self, name: &str) -> Result<(), PlatformError>;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets_stop_on_cancel_first_then_on_time() {
        let start = Instant::now();
        let budget = Budget::new(
            Arc::new(AtomicBool::new(false)),
            start + Duration::from_secs(10),
        );
        assert_eq!(budget.stop_reason(start), None);
        assert_eq!(
            budget.stop_reason(start + Duration::from_secs(10)),
            Some(StopReason::OutOfTime)
        );
        let part = budget.narrowed(start + Duration::from_secs(60));
        assert_eq!(part.deadline, budget.deadline);
        let part = budget.narrowed(start + Duration::from_secs(2));
        assert_eq!(
            part.stop_reason(start + Duration::from_secs(3)),
            Some(StopReason::OutOfTime)
        );
        budget.cancel.store(true, Ordering::Relaxed);
        // The narrowed budget shares the flag.
        assert_eq!(part.stop_reason(start), Some(StopReason::Cancelled));
        assert_eq!(
            budget.stop_reason(start + Duration::from_secs(99)),
            Some(StopReason::Cancelled)
        );
    }

    #[test]
    fn wua_criteria_cover_automatic_and_optional_drivers() {
        let automatic = WuaQuery {
            optional: false,
            server: WuaServer::WindowsUpdate,
        };
        assert_eq!(
            automatic.criteria(),
            "IsInstalled=0 and Type='Driver' and IsHidden=0 and BrowseOnly=0"
        );
        let optional = WuaQuery {
            optional: true,
            ..automatic
        };
        assert!(optional.criteria().ends_with("BrowseOnly=1"));
    }
}
