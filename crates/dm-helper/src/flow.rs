//! One job, start to finish (ARCHITECTURE.md 12.1 to 12.4, CONTRACTS.md 17). Everything
//! reaches Windows through [`Deps`]: the `dm-core` platform traits, [`HelperSystem`],
//! [`SourceFiles`] and [`DataFs`]; the tests below run the whole flow with fakes.
//!
//! Order: validate the job; read the policy; prepare every item without changing anything
//! (stage, verify, rank, read history); show the dialog (D21); create the restore point;
//! run the items (backup, install, post-check, health check, history); finish the point.
//!
//! The dialog and the risk checks use only the helper's own facts: its ranking of every
//! present device, its own device reads, the signature it verified and its own history.
//! The job's `also_affected` and `acknowledged_risks` are only compared against them.
//!
//! Once Windows may have changed a device, the backups of that item are never deleted and
//! history is always written; anything the helper could not confirm turns the outcome into
//! `Failed` with the reason in its detail.

use dm_core::{t, ts};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use dm_core::{
    device::DeviceCategory,
    error::{AppError, ErrorCode, InstallError},
    helper_proto::{
        DeleteBackupOrder, HelperItem, HelperJob, HelperResult, InstallOrder, ReinstallOrder,
        RemoveOrder, RollbackOrder,
    },
    history::{HistoryAction, HistoryEntry, RollbackAvailability},
    ids::{CandidateId, DeviceId, HistoryId},
    job::{
        InstallReport, ItemDoneEvent, ItemOutcome, JobEvent, JobStage, LogEvent, LogLevel,
        ProgressEvent, StageEvent,
    },
    plan::{DriverSnapshot, RiskFlag},
    platform::{
        Budget, DriverInstaller, DriverStoreSearch, PackageVerifier, RankingOracle, RestorePoints,
        RollbackMethod, next_best,
    },
    rank::{DriverRank, SelectionKey, verdict},
    signature::SignatureKind,
    version::{DriverDate, DriverVersion},
};

use crate::{
    datadir::{self, DataFs, Kind, Layout, State},
    dialog::{self, Compared, DeviceLine, ItemSummary, RestoreLine},
    history,
    stage::{self, SourceFiles, StageError, Staged},
    system::{DeviceFacts, HelperSystem, InfFacts},
    validate,
};

/// Problem codes that mean the new driver does not work (12.1 step 9): 10 failed start,
/// 28 failed install, 31 failed to load, 37 failed driver entry, 39 driver corrupt or
/// missing, 43 device reported a failure, 52 signature.
pub const FAILING_PROBLEMS: [u32; 7] = [10, 28, 31, 37, 39, 43, 52];
/// "Not configured" and "failed install": the device has no working driver, so any
/// matching package fills it.
const NO_DRIVER_PROBLEMS: [u32; 2] = [1, 28];
/// The restore point description when the job sends an empty one.
const DEFAULT_DESCRIPTION: &str = "Driver Manager";
/// How long the driver store search for rollback method 3 may take per device.
const STORE_SEARCH: Duration = Duration::from_secs(60);
/// `ERROR_TIMEOUT` in a `RestorePoints::begin` error: `BEGIN_SYSTEM_CHANGE` did not return
/// in time and a restore point may still be pending (`dm_windows::restore::ERROR_TIMEOUT`).
const ERROR_TIMEOUT: u32 = 1460;

/// What the flow runs on.
pub struct Deps<'a> {
    pub system: &'a dyn HelperSystem,
    pub verifier: &'a dyn PackageVerifier,
    pub oracle: &'a dyn RankingOracle,
    pub store: &'a dyn DriverStoreSearch,
    pub restore: &'a dyn RestorePoints,
    pub installer: &'a dyn DriverInstaller,
    pub files: &'a dyn SourceFiles,
    pub fs: &'a dyn DataFs,
    pub layout: &'a Layout,
}

fn same_id(a: &DeviceId, b: &DeviceId) -> bool {
    a.0.eq_ignore_ascii_case(&b.0)
}

fn contains(list: &[DeviceId], id: &DeviceId) -> bool {
    list.iter().any(|d| same_id(d, id))
}

fn same_inf(a: Option<&str>, b: &str) -> bool {
    a.is_some_and(|a| a.eq_ignore_ascii_case(b))
}

fn blocked(code: ErrorCode, message: impl Into<String>) -> ItemOutcome {
    ItemOutcome::Blocked(AppError::new(code, message))
}

fn failed(code: ErrorCode, message: impl Into<String>) -> ItemOutcome {
    ItemOutcome::Failed(AppError::new(code, message))
}

/// Why an item stops before it changes anything: its final outcome, boxed because
/// `ItemOutcome` is large and these results travel through many `?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop(pub Box<ItemOutcome>);

impl From<ItemOutcome> for Stop {
    fn from(outcome: ItemOutcome) -> Self {
        Self(Box::new(outcome))
    }
}

fn stop<T>(outcome: ItemOutcome) -> Result<T, Stop> {
    Err(Stop(Box::new(outcome)))
}

/// Pure (12.1 step 4). `takes` are the present devices the package ranks better for,
/// with whether each is boot-critical.
pub fn check_takes(
    targets: &[DeviceId],
    also_affected: &[DeviceId],
    takes: &[(DeviceId, bool)],
    acknowledged: &[RiskFlag],
) -> Result<(), Stop> {
    if let Some(t) = targets
        .iter()
        .find(|t| !takes.iter().any(|(d, _)| same_id(d, t)))
    {
        return stop(ItemOutcome::Blocked(
            AppError::new(
                ErrorCode::RankNotBetter,
                ts!(tr: "Windows bu sürücüyü mevcut sürücüye tercih etmez.", en: "Windows does not prefer this driver to the current one."),
            )
            .with_detail(format!("not better for {}", t.redacted())),
        ));
    }
    if let Some((d, _)) = takes
        .iter()
        .find(|(d, _)| !contains(targets, d) && !contains(also_affected, d))
    {
        return stop(ItemOutcome::Blocked(
            AppError::new(
                ErrorCode::PlanChanged,
                ts!(tr: "Sürücü, planda gösterilmeyen bir cihazı da değiştirir.", en: "The driver also changes a device the plan did not show."),
            )
            .with_detail(format!("unplanned device {}", d.redacted())),
        ));
    }
    if takes.iter().any(|(_, boot)| *boot) && !acknowledged.contains(&RiskFlag::BootCritical) {
        return stop(blocked(
            ErrorCode::PlanChanged,
            ts!(tr: "Sürücü, Windows'un başlaması için kritik bir cihazı değiştirir ve plan bunu göstermedi.", en: "The driver changes a device Windows needs to start, and the plan did not show this."),
        ));
    }
    Ok(())
}

/// Pure. The installed driver's selection key; `None` when the device has no working
/// driver.
pub fn installed_key(facts: &DeviceFacts) -> Option<SelectionKey> {
    if facts.inf_name.is_none()
        || facts
            .problem
            .is_some_and(|p| NO_DRIVER_PROBLEMS.contains(&p))
    {
        return None;
    }
    Some(SelectionKey {
        // An unknown rank counts as the best possible, so only a newer driver of the same
        // rank can win: the cautious side.
        rank: facts.rank.unwrap_or(DriverRank(0)),
        date: facts.date,
        version: facts.version,
    })
}

/// Pure (D21). The risks the helper finds itself for an item that changes `devices` (every
/// device it moves, as the helper read them): a boot-critical device (and with it a likely
/// restart), a device besides the targets, a display or network device, and an
/// attestation signature on the package it verified. The same rules the app's plan uses.
pub fn found_risks(
    devices: &[&DeviceFacts],
    affects_others: bool,
    signature: Option<SignatureKind>,
) -> Vec<RiskFlag> {
    let mut risks = Vec::new();
    if devices.iter().any(|f| f.is_boot_critical()) {
        risks.extend([RiskFlag::BootCritical, RiskFlag::RebootLikely]);
    }
    if affects_others {
        risks.push(RiskFlag::AffectsOtherDevices);
    }
    if devices
        .iter()
        .any(|f| category(f) == DeviceCategory::Display)
    {
        risks.push(RiskFlag::DisplayFlicker);
    }
    if devices
        .iter()
        .any(|f| category(f) == DeviceCategory::Network)
    {
        risks.push(RiskFlag::NetworkDrop);
    }
    if signature == Some(SignatureKind::Attestation) {
        risks.push(RiskFlag::AttestationSigned);
    }
    risks
}

fn category(f: &DeviceFacts) -> DeviceCategory {
    f.class
        .as_deref()
        .map_or(DeviceCategory::Other, DeviceCategory::from_class_name)
}

/// Pure (12.7). The risks of removing the package `devices` use, by the same rules as the
/// app's plan: [`found_risks`], with the possible loss of the network instead of a short
/// drop, a device Windows has no other driver for, and a device that carries input.
pub fn removal_risks(devices: &[&DeviceFacts], no_other_driver: bool) -> Vec<RiskFlag> {
    let mut risks = found_risks(devices, devices.len() > 1, None);
    risks.retain(|r| *r != RiskFlag::NetworkDrop);
    if no_other_driver {
        risks.push(RiskFlag::NoOtherDriver);
    }
    if devices.iter().any(|f| category(f).carries_input()) {
        risks.push(RiskFlag::MayLoseInput);
    }
    if devices
        .iter()
        .any(|f| category(f) == DeviceCategory::Network)
    {
        risks.push(RiskFlag::MayLoseNetwork);
    }
    risks
}

/// Pure. Every risk the helper found that the user did not acknowledge in the app: the
/// item is blocked, because the user agreed to something else (D21).
pub fn check_acknowledged(found: &[RiskFlag], acknowledged: &[RiskFlag]) -> Result<(), Stop> {
    let missing: Vec<RiskFlag> = found
        .iter()
        .copied()
        .filter(|r| !acknowledged.contains(r))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    stop(ItemOutcome::Blocked(
        AppError::new(
            ErrorCode::PlanChanged,
            ts!(tr: "Değişikliğin, planda gösterilmeyen riskleri var. Yeniden plan oluşturun.", en: "The change has risks the plan did not show. Create the plan again."),
        )
        .with_detail(format!("not acknowledged: {missing:?}")),
    ))
}

/// Pure (D21). How the staged driver's version compares with what `facts` shows installed.
pub fn compare(facts: &DeviceFacts, version: DriverVersion) -> Compared {
    if installed_key(facts).is_none() {
        return Compared::NoDriver;
    }
    match facts.version {
        None => Compared::Unknown,
        Some(v) if v > version => Compared::OlderVersion,
        Some(v) if v == version => Compared::SameVersion,
        Some(_) => Compared::Newer,
    }
}

/// Pure (D21). The dialog's summary of an install, from the helper's own facts only: the
/// devices its ranking says the package takes (`takes`, targets included) as it read them,
/// the staged INF and the signature it verified, and the risks it found.
pub fn install_summary(
    targets: &[DeviceId],
    takes: &[(DeviceId, DeviceFacts)],
    inf: &InfFacts,
    signature: SignatureKind,
    risks: Vec<RiskFlag>,
) -> ItemSummary {
    let line = |f: &DeviceFacts| DeviceLine {
        name: f.name.clone(),
        current: snapshot_text(&f.snapshot(SignatureKind::Unknown)),
        compared: compare(f, inf.version),
    };
    let (devices, also): (Vec<_>, Vec<_>) = takes.iter().partition(|(d, _)| contains(targets, d));
    ItemSummary::Install {
        devices: devices.iter().map(|(_, f)| line(f)).collect(),
        also_affected: also.iter().map(|(_, f)| line(f)).collect(),
        provider: inf.provider.clone(),
        version: inf.version,
        date: inf.date,
        signature,
        risks,
    }
}

fn same_inf_opt(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, None) => true,
        _ => false,
    }
}

/// Pure (12.1 step 8). Devices that moved to the package between the helper's two reads
/// of every present device. With the published name, those whose INF became it (a device
/// that appeared in between counts too); without it, devices present in both reads whose
/// INF changed.
pub fn moved_between(
    before: &[(DeviceId, Option<String>)],
    after: &[(DeviceId, Option<String>)],
    published: Option<&str>,
) -> Vec<DeviceId> {
    let was = |id: &DeviceId| before.iter().find(|(b, _)| same_id(b, id)).map(|(_, i)| i);
    after
        .iter()
        .filter(|(id, now)| match published {
            Some(p) => {
                same_inf(now.as_deref(), p)
                    && !was(id).is_some_and(|inf| same_inf(inf.as_deref(), p))
            }
            None => was(id).is_some_and(|inf| !same_inf_opt(inf.as_deref(), now.as_deref())),
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Pure. The one published third-party INF every device in `moved` uses in `after`: names
/// the package when Windows did not.
pub fn common_inf(after: &[(DeviceId, Option<String>)], moved: &[DeviceId]) -> Option<String> {
    let mut name: Option<&str> = None;
    for id in moved {
        let inf = after
            .iter()
            .find(|(a, _)| same_id(a, id))
            .and_then(|(_, i)| i.as_deref())
            .filter(|i| dm_core::device::is_third_party_inf(i))?;
        match name {
            Some(n) if !n.eq_ignore_ascii_case(inf) => return None,
            _ => name = Some(inf),
        }
    }
    name.map(|n| n.to_ascii_lowercase())
}

/// What an install did, from the installer's answer and the helper's own reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallFacts {
    /// The published `oemN.inf`, if anything names it.
    pub published: Option<String>,
    /// Devices now on the package: the installer's report and the helper's reads together.
    pub moved: Vec<DeviceId>,
    /// Which devices changed is unknown: the helper could not read the devices afterwards
    /// and the installer reported none, though it may have changed some.
    pub unknown: bool,
    /// What went wrong after the install API may have changed something; empty when the
    /// helper confirmed everything itself.
    pub problems: Vec<String>,
}

/// Pure (12.1 steps 7 and 8). Combines the installer's `result` with the helper's reads
/// of every present device `before` and `after` the install. `store_copy` looks up the
/// published copy of the staged INF; it runs only when the installer named none.
/// `NotBetter` is Windows' own "no device takes it": nothing changed.
pub fn install_facts(
    result: &Result<InstallReport, InstallError>,
    before: &[(DeviceId, Option<String>)],
    after: &Result<Vec<(DeviceId, Option<String>)>, String>,
    store_copy: impl FnOnce() -> Option<String>,
) -> InstallFacts {
    let mut problems = Vec::new();
    let report = result.as_ref().ok();
    let not_better = matches!(result, Err(InstallError::NotBetter));
    if let Err(e) = result
        && !not_better
    {
        problems.push(format!("the installer reported an error: {e}"));
    }
    let mut published = report.and_then(|r| r.published_inf.clone());
    if report.is_some() && published.is_none() {
        problems.push("Windows did not name the installed package".into());
    }
    if published.is_none() {
        published = store_copy();
    }
    let mut moved: Vec<DeviceId> = Vec::new();
    let add = |id: &DeviceId, moved: &mut Vec<DeviceId>| {
        if !contains(moved, id) {
            moved.push(id.clone());
        }
    };
    if let Some(r) = report {
        for id in r.devices_updated.iter().chain(&r.also_updated) {
            add(id, &mut moved);
        }
    }
    match after {
        Ok(after) => {
            let mut own = moved_between(before, after, published.as_deref());
            if published.is_none()
                && let Some(name) = common_inf(after, &own)
            {
                own = moved_between(before, after, Some(&name));
                published = Some(name);
            }
            for id in &own {
                add(id, &mut moved);
            }
        }
        // The installer's report is the helper's own read too (it runs in this process);
        // only when it names no package or no device is the failed second read a problem.
        Err(_) if not_better => {}
        Err(e) if published.is_some() && !moved.is_empty() => {
            tracing::warn!(error = %e, "the devices could not be read again; the installer's report is used");
        }
        Err(e) => problems.push(format!("the devices could not be read afterwards: {e}")),
    }
    let unknown = after.is_err() && moved.is_empty() && !not_better;
    InstallFacts {
        published,
        moved,
        unknown,
        problems,
    }
}

/// Pure (12.3). The outcome to report when the history entries of a change could not be
/// written: a change that happened becomes `Failed`, so the app does not show it as
/// recorded; `what` says what happened ("The driver was installed", in the job's language); `kept` lists the
/// backup folders the helper kept for it.
pub fn not_recorded(outcome: ItemOutcome, what: &str, error: &str, kept: &[String]) -> ItemOutcome {
    let mut detail = format!("history.jsonl was not written: {error}");
    if !kept.is_empty() {
        detail.push_str(&format!("; backups kept: {}", kept.join(", ")));
    }
    match outcome {
        ItemOutcome::Installed(_) | ItemOutcome::RolledBack(_) => ItemOutcome::Failed(
            AppError::new(
                ErrorCode::HelperFailed,
                {
                    let kept = if kept.is_empty() {
                        ""
                    } else {
                        ts!(tr: " Önceki sürücülerin yedekleri saklandı.", en: " The previous drivers' backups were kept.")
                    };
                    t!(
                        tr: "{what}, ancak Geçmiş bu değişikliği kaydedemedi. Bu yüzden uygulama değişikliği gösteremez ve geri alamaz.{kept}",
                        en: "{what}, but History could not record this change. So the app cannot show or roll back the change.{kept}",
                    )
                },
            )
            .with_detail(detail),
        ),
        ItemOutcome::Failed(e) => ItemOutcome::Failed(append_detail(e, detail)),
        ItemOutcome::Blocked(e) => ItemOutcome::Blocked(append_detail(e, detail)),
        other => other,
    }
}

fn append_detail(e: AppError, more: String) -> AppError {
    let detail = match &e.detail {
        Some(d) => format!("{d}; {more}"),
        None => more,
    };
    e.with_detail(detail)
}

/// Pure (12.4). The rollback methods worth trying, in order.
pub fn rollback_methods(
    entry: &HistoryEntry,
    current_inf: Option<&str>,
    backup_inf: Option<PathBuf>,
) -> Vec<RollbackMethod> {
    let mut methods = Vec::new();
    let from_oem = entry
        .from
        .as_ref()
        .and_then(|f| f.inf_name.as_deref())
        .is_some_and(dm_core::device::is_third_party_inf);
    if let Some(published) = entry.published_inf.as_deref()
        && entry.from.is_some()
        && same_inf(current_inf, published)
    {
        methods.push(RollbackMethod::WindowsBackup);
    }
    if let (true, Some(inf_path)) = (from_oem, backup_inf) {
        methods.push(RollbackMethod::ExportedPackage { inf_path });
    }
    if let (false, true, Some(published)) = (
        from_oem,
        entry.package_added_by_job,
        entry.published_inf.as_ref(),
    ) {
        methods.push(RollbackMethod::RemoveNewPackage {
            published_inf: published.clone(),
        });
    }
    methods
}

/// Pure. Whether `now` shows that `method` restored the entry's earlier driver.
pub fn rolled_back(method: &RollbackMethod, entry: &HistoryEntry, now: &DeviceFacts) -> bool {
    match method {
        RollbackMethod::RemoveNewPackage { published_inf } => {
            !same_inf(now.inf_name.as_deref(), published_inf)
        }
        RollbackMethod::WindowsBackup | RollbackMethod::ExportedPackage { .. } => {
            entry.from.as_ref().is_some_and(|from| {
                from.version.is_some()
                    && now.version == from.version
                    && now.date == from.date
                    && match (&now.provider, &from.provider) {
                        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                        _ => true,
                    }
            })
        }
    }
}

fn snapshot_text(s: &DriverSnapshot) -> String {
    let mut parts = Vec::new();
    if let Some(p) = &s.provider {
        parts.push(p.clone());
    }
    if let Some(v) = &s.version {
        parts.push(v.to_string());
    }
    if let Some(d) = &s.date {
        parts.push(format!("({d})"));
    }
    if parts.is_empty() {
        s.inf_name
            .clone()
            .unwrap_or_else(|| ts!(tr: "önceki sürücü", en: "previous driver").into())
    } else {
        parts.join(" ")
    }
}

/// An install item after staging, verification and ranking.
struct PreparedInstall<'o> {
    order: &'o InstallOrder,
    staged: Staged,
    inf: InfFacts,
    signature: SignatureKind,
    /// Targets and planned also-affected devices that are present, with their facts now.
    before: Vec<(DeviceId, DeviceFacts)>,
    /// Every present device the helper's own ranking says the package takes, targets
    /// included, with its facts now (12.1 step 4).
    takes: Vec<(DeviceId, DeviceFacts)>,
    /// The risks the helper found itself (D21).
    risks: Vec<RiskFlag>,
}

struct PreparedRollback<'o> {
    order: &'o RollbackOrder,
    entry: HistoryEntry,
    methods: Vec<RollbackMethod>,
    /// Every present device on the entry's package, the target included.
    before: Vec<(DeviceId, DeviceFacts)>,
    /// The risks the helper found itself (D21).
    risks: Vec<RiskFlag>,
}

struct PreparedDelete {
    entry: HistoryEntry,
    dir: PathBuf,
}

struct PreparedRemove {
    /// The published package, as the helper read it from the device.
    inf: String,
    /// The target first, then every other present device on the package. The snapshot is
    /// taken before the removal: afterwards the INF's signature can no longer be read.
    before: Vec<(DeviceId, DeviceFacts, DriverSnapshot)>,
    /// Some device has no other matching driver, and the user agreed to that.
    no_other_driver: bool,
    /// The risks the helper found itself (D21).
    risks: Vec<RiskFlag>,
}

struct PreparedReinstall {
    device: DeviceId,
    before: DeviceFacts,
    inf: String,
    version: DriverVersion,
    date: DriverDate,
    /// The risks the helper found itself (D21).
    risks: Vec<RiskFlag>,
}

enum Prepared<'o> {
    Install(Box<PreparedInstall<'o>>),
    Rollback(PreparedRollback<'o>),
    Delete(PreparedDelete),
    Remove(PreparedRemove),
    Reinstall(PreparedReinstall),
}

/// The job's state while it runs.
struct Run<'a, 'e> {
    deps: &'a Deps<'a>,
    job: &'a HelperJob,
    emit: &'e mut dyn FnMut(JobEvent),
    cancel: &'a AtomicBool,
    outcomes: Vec<Option<ItemOutcome>>,
    helper_uuid: String,
    staging_made: bool,
    restore_sequence: Option<i64>,
    policy_allows_attestation: bool,
    history_cache: Option<Result<Vec<HistoryEntry>, String>>,
}

impl Run<'_, '_> {
    fn stage_event(&mut self, item: usize, stage: JobStage) {
        (self.emit)(JobEvent::Stage(StageEvent {
            item: Some(item as u32),
            stage,
        }));
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        let message = message.into();
        match level {
            LogLevel::Info => tracing::info!("{message}"),
            LogLevel::Warn => tracing::warn!("{message}"),
            LogLevel::Error => tracing::error!("{message}"),
        }
        (self.emit)(JobEvent::Log(LogEvent { level, message }));
    }

    fn finish(&mut self, item: usize, outcome: ItemOutcome) {
        let candidate = match &self.job.items[item] {
            HelperItem::Install(o) => Some(o.candidate_id.clone()),
            HelperItem::VendorInstall(o) => Some(o.candidate_id.clone()),
            _ => None::<CandidateId>,
        };
        tracing::info!(item, outcome = ?outcome, "item finished");
        (self.emit)(JobEvent::ItemDone(ItemDoneEvent {
            item: item as u32,
            candidate,
            outcome: outcome.clone(),
        }));
        self.outcomes[item] = Some(outcome);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    fn history(&mut self) -> Result<Vec<HistoryEntry>, String> {
        if self.history_cache.is_none() {
            self.history_cache = Some(history::read(&self.deps.layout.history()));
        }
        self.history_cache
            .clone()
            .unwrap_or_else(|| Err("history was not read".into()))
    }

    /// Appends `entries`. A failure is logged at error level (a `JobEvent::Log` the app
    /// shows) and returned, so the caller reports it in the item's outcome and keeps every
    /// backup of the item.
    fn append_history(&mut self, item: usize, entries: &[HistoryEntry]) -> Result<(), String> {
        let result = history::append(&self.deps.layout.history(), entries);
        if let Err(e) = &result {
            self.log(
                LogLevel::Error,
                {
                    let count = entries.len();
                    t!(
                        tr: "Öğe {item}: {count} geçmiş kaydı yazılamadı, bu yüzden değişiklik Geçmiş'te yok: {e}",
                        en: "Item {item}: {count} history entries could not be written, so the change is not in History: {e}",
                    )
                },
            );
        }
        self.history_cache = None;
        result
    }

    fn entry(
        &self,
        action: HistoryAction,
        id: HistoryId,
        device: &DeviceId,
        name: String,
        outcome: &ItemOutcome,
    ) -> HistoryEntry {
        HistoryEntry {
            id,
            job_id: self.job.job_id.clone(),
            at: self.deps.system.now(),
            action,
            reverts: None,
            device_id: device.clone(),
            device_name: name,
            source: None,
            from: None,
            to: None,
            package_sha256: None,
            published_inf: None,
            package_added_by_job: false,
            backup_dir: None,
            restore_point_sequence: self.restore_sequence,
            outcome: outcome.clone(),
            rollback: RollbackAvailability::Available,
        }
    }

    // ----- preparation: nothing on the system changes here -----

    fn prepare_install<'o>(
        &mut self,
        index: usize,
        order: &'o InstallOrder,
    ) -> Result<PreparedInstall<'o>, Stop> {
        let system = self.deps.system;
        let full = system.full_source_path(&order.source_dir).map_err(|e| {
            blocked(ErrorCode::InvalidInput, ts!(tr: "Paket klasörüne izin verilmiyor.", en: "The package folder is not allowed."))
                .with_detail_outcome(e)
        })?;
        let work = system.work_root().map_err(|e| {
            failed(
                ErrorCode::HelperFailed,
                ts!(tr: "Uygulamanın çalışma klasörü bulunamadı.", en: "The app's work folder was not found."),
            )
            .with_detail_outcome(e)
        })?;
        validate::source_dir_inside(&full, &work).map_err(|e| {
            blocked(ErrorCode::InvalidInput, ts!(tr: "Paket klasörüne izin verilmiyor.", en: "The package folder is not allowed."))
                .with_detail_outcome(e)
        })?;

        self.stage_event(index, JobStage::Staging);
        let root = self.staging_dir(index)?;
        let mut done = 0u64;
        let emit = &mut *self.emit;
        let staged = stage::stage(
            self.deps.files,
            &full,
            &order.files,
            &order.inf,
            &root,
            &mut |n| {
                done += n;
                emit(JobEvent::Progress(ProgressEvent {
                    item: index as u32,
                    done_bytes: done,
                    total_bytes: None,
                }));
            },
        )
        .map_err(|e| match e {
            StageError::HashMismatch { .. } => ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::HashMismatch,
                    ts!(tr: "Bir paket dosyası denetlendikten sonra değişti, bu yüzden engellendi.", en: "A package file changed after it was checked, so it was blocked."),
                )
                .with_detail(e.to_string()),
            ),
            StageError::Refused { .. } => ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::PackageInvalid,
                    ts!(tr: "Bir paket dosyası güvenli biçimde kopyalanamadı.", en: "A package file could not be copied safely."),
                )
                .with_detail(e.to_string()),
            ),
            StageError::Io(_) => ItemOutcome::Failed(
                AppError::new(ErrorCode::InstallFailed, ts!(tr: "Paket kopyalanamadı.", en: "The package could not be copied."))
                    .with_detail(e.to_string()),
            ),
        })?;

        self.stage_event(index, JobStage::VerifyingCatalog);
        let verification = self
            .deps
            .verifier
            .verify_driver_package(&staged.inf, self.policy_allows_attestation)
            .map_err(|e| ItemOutcome::Blocked(AppError::from(e)))?;
        let inf = system
            .inf_facts(&staged.inf)
            .map_err(|e| ItemOutcome::Blocked(AppError::from(e)))?;
        if inf.version != order.expected_version || inf.date != order.expected_date {
            return stop(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::PlanChanged,
                    ts!(tr: "Paket, planda gösterilen sürücü sürümü değil.", en: "The package is not the driver version the plan showed."),
                )
                .with_detail(format!(
                    "staged DriverVer {} {}, planned {} {}",
                    inf.date, inf.version, order.expected_date, order.expected_version
                )),
            ));
        }
        for target in &order.devices {
            if system.device(target).is_none() {
                return stop(blocked(
                    ErrorCode::NotFound,
                    ts!(tr: "Seçilen cihazlardan biri artık bağlı değil.", en: "One of the chosen devices is no longer connected."),
                ));
            }
        }

        self.stage_event(index, JobStage::Ranking);
        let takes = self.rank_takes(&staged.inf)?;
        let flags: Vec<(DeviceId, bool)> = takes
            .iter()
            .map(|(d, f)| (d.clone(), f.is_boot_critical()))
            .collect();
        check_takes(
            &order.devices,
            &order.also_affected,
            &flags,
            &order.acknowledged_risks,
        )?;
        let signature = verification.catalog_signature.kind;
        let changed: Vec<&DeviceFacts> = takes.iter().map(|(_, f)| f).collect();
        let affects_others = takes.iter().any(|(d, _)| !contains(&order.devices, d));
        let risks = found_risks(&changed, affects_others, Some(signature));
        check_acknowledged(&risks, &order.acknowledged_risks)?;
        let before = order
            .devices
            .iter()
            .chain(&order.also_affected)
            .filter_map(|d| system.device(d).map(|f| (d.clone(), f)))
            .collect();
        Ok(PreparedInstall {
            order,
            staged,
            inf,
            signature,
            before,
            takes,
            risks,
        })
    }

    fn staging_dir(&mut self, index: usize) -> Result<PathBuf, Stop> {
        let parent = self.deps.layout.staging().join(&self.helper_uuid);
        let fail = |e: String| {
            failed(
                ErrorCode::HelperFailed,
                ts!(tr: "Yardımcı programın hazırlık klasörü oluşturulamadı.", en: "The helper program's staging folder could not be created."),
            )
            .with_detail_outcome(e)
        };
        if !self.staging_made {
            datadir::create_private_dir(self.deps.fs, &parent).map_err(fail)?;
            self.staging_made = true;
        }
        let dir = parent.join(index.to_string());
        datadir::create_private_dir(self.deps.fs, &dir).map_err(fail)?;
        Ok(dir)
    }

    /// Every present device the package ranks better for than its current driver, with its
    /// facts now. A device the oracle cannot rank blocks the item: it could be one the
    /// package takes, and it would then escape the checks of 12.1 step 4. Only a device
    /// that is no longer present is passed over, because nothing can change it.
    fn rank_takes(&mut self, inf: &Path) -> Result<Vec<(DeviceId, DeviceFacts)>, Stop> {
        let present = self.deps.system.present_devices().map_err(|e| {
            failed(
                ErrorCode::Platform,
                ts!(tr: "Cihazlar okunamadı.", en: "The devices could not be read."),
            )
            .with_detail_outcome(e)
        })?;
        let mut takes = Vec::new();
        for (id, _) in present {
            if self.cancelled() {
                return stop(ItemOutcome::Cancelled);
            }
            let ranked = self.deps.oracle.rank(&id, inf);
            let m = match ranked {
                Ok(Some(m)) => m,
                Ok(None) => continue,
                Err(_) if self.deps.system.device(&id).is_none() => {
                    tracing::info!(device = %id.redacted(), "a device left while the package was ranked");
                    continue;
                }
                Err(e) => {
                    tracing::error!(device = %id.redacted(), error = %e, "the oracle could not rank a present device");
                    return stop(ItemOutcome::Failed(
                        AppError::new(
                            ErrorCode::Platform,
                            ts!(tr: "Windows sürücüyü her cihaz için sıralayamadı, bu yüzden hiçbir şey değiştirilmedi.", en: "Windows could not rank the driver for every device, so nothing was changed."),
                        )
                        .with_detail(format!("{}: {e}", id.redacted())),
                    ));
                }
            };
            let Some(facts) = self.deps.system.device(&id) else {
                continue;
            };
            let candidate = SelectionKey {
                rank: m.rank,
                date: m.date,
                version: m.version,
            };
            if verdict(installed_key(&facts).as_ref(), &candidate).is_offer() {
                takes.push((id, facts));
            }
        }
        Ok(takes)
    }

    fn prepare_rollback<'o>(
        &mut self,
        order: &'o RollbackOrder,
    ) -> Result<PreparedRollback<'o>, Stop> {
        let entries = self.history().map_err(|e| {
            failed(
                ErrorCode::RollbackFailed,
                ts!(tr: "Geçmiş okunamadı.", en: "The history could not be read."),
            )
            .with_detail_outcome(e)
        })?;
        let Some((entry, later)) = history::find(&entries, &order.history_id) else {
            return stop(blocked(
                ErrorCode::NotFound,
                ts!(tr: "Geri alınacak geçmiş kaydı bulunamadı.", en: "The history entry to roll back was not found."),
            ));
        };
        if !matches!(
            entry.action,
            HistoryAction::Install | HistoryAction::VendorInstall | HistoryAction::Remove
        ) {
            return stop(blocked(
                ErrorCode::InvalidInput,
                ts!(tr: "Yalnızca kurulumlar ve kaldırmalar geri alınabilir.", en: "Only installs and removals can be rolled back."),
            ));
        }
        if !same_id(&entry.device_id, &order.device) {
            return stop(blocked(
                ErrorCode::InvalidInput,
                ts!(tr: "Geri alma, geçmiş kaydındakinden farklı bir cihazı gösteriyor.", en: "The rollback names a different device than the history entry."),
            ));
        }
        if later.iter().any(|l| {
            l.action == HistoryAction::Rollback && matches!(l.outcome, ItemOutcome::RolledBack(_))
        }) {
            return stop(blocked(
                ErrorCode::PlanChanged,
                ts!(tr: "Bu değişiklik zaten geri alındı.", en: "This change was already rolled back."),
            ));
        }
        let backup_deleted = later
            .iter()
            .any(|l| l.action == HistoryAction::BackupDeleted);
        let entry = entry.clone();
        let system = self.deps.system;
        let Some(now) = system.device(&order.device) else {
            return stop(blocked(
                ErrorCode::NotFound,
                ts!(tr: "Cihaz artık bağlı değil.", en: "The device is no longer connected."),
            ));
        };
        let backup_inf = if backup_deleted || !validate::is_uuid_v4(&entry.id.0) {
            None
        } else {
            let dir = self.deps.layout.backup(&entry.id.0);
            match datadir::check(self.deps.fs, &dir, Kind::Dir) {
                Ok(State::Safe) => system.find_inf(&dir),
                Ok(State::Missing) => None,
                Ok(State::Unsafe(why)) | Err(why) => {
                    tracing::warn!(dir = %dir.display(), why, "the backup folder is not used");
                    None
                }
            }
        };
        // Method 2 installs the backup's driver node of the recorded version and date
        // (12.4); a backup whose INF is another version is not the recorded driver.
        let backup_inf = backup_inf.filter(|inf| self.backup_is_recorded_driver(&entry, inf));
        let mut methods = rollback_methods(&entry, now.inf_name.as_deref(), backup_inf);

        // Method 3 moves every device on the package: check the set and its risks again.
        let mut before = vec![(order.device.clone(), now)];
        if let Some(published) = methods.iter().find_map(|m| match m {
            RollbackMethod::RemoveNewPackage { published_inf } => Some(published_inf.clone()),
            _ => None,
        }) {
            let present = system.present_devices().map_err(|e| {
                failed(
                    ErrorCode::Platform,
                    ts!(tr: "Cihazlar okunamadı.", en: "The devices could not be read."),
                )
                .with_detail_outcome(e)
            })?;
            let users = other_users(present, &published, &order.device);
            let same_set = same_devices(&users, &order.also_affected);
            let facts: Vec<(DeviceId, DeviceFacts)> = users
                .iter()
                .filter_map(|u| system.device(u).map(|f| (u.clone(), f)))
                .collect();
            let moved: Vec<&DeviceFacts> = before.iter().chain(&facts).map(|(_, f)| f).collect();
            let risks = found_risks(&moved, !users.is_empty(), None);
            let mut refusal = None;
            if !same_set {
                refusal = Some(blocked(
                    ErrorCode::PlanChanged,
                    ts!(tr: "Bu sürücüyü şu anda planda gösterilenlerden farklı cihazlar kullanıyor.", en: "Devices other than those the plan showed now use this driver."),
                ));
            } else if let Err(Stop(outcome)) = check_acknowledged(&risks, &order.acknowledged_risks)
            {
                refusal = Some(*outcome);
            } else {
                for id in std::iter::once(&order.device).chain(&users) {
                    if !self.has_other_driver(id, &published) {
                        refusal = Some(blocked(
                            ErrorCode::RollbackFailed,
                            ts!(tr: "Windows'ta bu paketi kullanan bir cihaz için başka sürücü yok, bu yüzden paket kaldırılmadı.", en: "Windows has no other driver for a device that uses this package, so the package was not removed."),
                        ));
                        break;
                    }
                }
            }
            match refusal {
                Some(outcome) if methods.len() == 1 => return stop(outcome),
                Some(outcome) => {
                    tracing::warn!(?outcome, "rollback method 3 dropped");
                    methods.retain(|m| !matches!(m, RollbackMethod::RemoveNewPackage { .. }));
                }
                None => before.extend(facts),
            }
        }
        if methods.is_empty() {
            return stop(self.no_rollback(&entry));
        }
        // The risks of what will really move: the device, and with method 3 every other
        // device on the package. Each must have been acknowledged in the app.
        let moved: Vec<&DeviceFacts> = before.iter().map(|(_, f)| f).collect();
        let risks = found_risks(&moved, before.len() > 1, None);
        check_acknowledged(&risks, &order.acknowledged_risks)?;
        Ok(PreparedRollback {
            order,
            entry,
            methods,
            before,
            risks,
        })
    }

    /// Whether the exported package at `inf` is the driver `entry` recorded as `from`: its
    /// `DriverVer` must be the recorded version and date.
    fn backup_is_recorded_driver(&self, entry: &HistoryEntry, inf: &Path) -> bool {
        let Some((Some(version), Some(date))) = entry.from.as_ref().map(|f| (f.version, f.date))
        else {
            tracing::warn!("the history entry records no earlier version; its backup is not used");
            return false;
        };
        match self.deps.system.inf_facts(inf) {
            Ok(facts) if facts.version == version && facts.date == date => true,
            Ok(facts) => {
                tracing::warn!(backup = %facts.version, backup_date = %facts.date, recorded = %version, recorded_date = %date, "the backup is another driver version than history recorded; it is not used");
                false
            }
            Err(e) => {
                tracing::warn!(error = %e, "the backup INF could not be read; it is not used");
                false
            }
        }
    }

    fn has_other_driver(&self, id: &DeviceId, published: &str) -> bool {
        let budget = Budget::new(
            Arc::new(AtomicBool::new(false)),
            Instant::now() + STORE_SEARCH,
        );
        match self.deps.store.compatible_drivers(id, &budget) {
            Ok(list) => next_best(&list, published).is_some(),
            Err(e) => {
                tracing::warn!(device = %id.redacted(), error = %e, "driver store search failed");
                false
            }
        }
    }

    /// The device of a `Remove` or `Reinstall`, checked against the plan: present, not
    /// firmware, and still on the INF the plan showed. Returns its facts and that INF.
    fn planned_driver(
        &self,
        device: &DeviceId,
        planned_inf: &str,
    ) -> Result<(DeviceFacts, String), Stop> {
        let Some(now) = self.deps.system.device(device) else {
            return stop(blocked(
                ErrorCode::NotFound,
                ts!(tr: "Cihaz artık bağlı değil.", en: "The device is no longer connected."),
            ));
        };
        if category(&now) == DeviceCategory::Firmware {
            return stop(blocked(
                ErrorCode::NotSupported,
                ts!(tr: "Driver Manager donanım yazılımını değiştirmez.", en: "Driver Manager does not change firmware."),
            ));
        }
        match now.inf_name.clone() {
            Some(inf) if inf.eq_ignore_ascii_case(planned_inf) => Ok((now, inf)),
            other => stop(
                blocked(
                    ErrorCode::PlanChanged,
                    ts!(tr: "Cihaz artık planda gösterilen sürücüyü kullanmıyor. Yeniden plan oluşturun.", en: "The device no longer uses the driver the plan showed. Create the plan again."),
                )
                .with_detail_outcome(format!("the device uses {other:?} now")),
            ),
        }
    }

    /// 12.7. Checks a removal against the helper's own reads: a third-party package, the
    /// same devices on it as in the plan, and every risk acknowledged. A device Windows
    /// needs to start must have another driver.
    fn prepare_remove(&mut self, order: &RemoveOrder) -> Result<PreparedRemove, Stop> {
        let system = self.deps.system;
        let (now, inf) = self.planned_driver(&order.device, &order.inf_name)?;
        if !dm_core::device::is_third_party_inf(&inf) {
            return stop(blocked(
                ErrorCode::NotSupported,
                ts!(tr: "Bu sürücü Windows'un bir parçası ve kaldırılamaz.", en: "This driver is part of Windows and cannot be removed."),
            ));
        }
        let present = system.present_devices().map_err(|e| {
            failed(
                ErrorCode::Platform,
                ts!(tr: "Cihazlar okunamadı.", en: "The devices could not be read."),
            )
            .with_detail_outcome(e)
        })?;
        let users = other_users(present, &inf, &order.device);
        let mut before = vec![(order.device.clone(), now)];
        for id in &users {
            if let Some(facts) = system.device(id) {
                before.push((id.clone(), facts));
            }
        }
        if !same_devices(&users, &order.also_affected) || before.len() != users.len() + 1 {
            return stop(blocked(
                ErrorCode::PlanChanged,
                ts!(tr: "Bu sürücüyü şu anda planda gösterilenlerden farklı cihazlar kullanıyor.", en: "Devices other than those the plan showed now use this driver."),
            ));
        }
        let mut no_other_driver = false;
        for (id, facts) in &before {
            if self.has_other_driver(id, &inf) {
                continue;
            }
            if facts.is_boot_critical() {
                return stop(blocked(
                    ErrorCode::NotSupported,
                    ts!(tr: "Windows'un başlaması için gereken bir cihazın başka sürücüsü yok, bu yüzden sürücü kaldırılmadı.", en: "A device Windows needs to start has no other driver, so the driver was not removed."),
                ));
            }
            no_other_driver = true;
        }
        let facts: Vec<&DeviceFacts> = before.iter().map(|(_, f)| f).collect();
        let risks = removal_risks(&facts, no_other_driver);
        check_acknowledged(&risks, &order.acknowledged_risks)?;
        let signature = system.installed_signature(&inf);
        Ok(PreparedRemove {
            inf,
            before: before
                .into_iter()
                .map(|(id, f)| {
                    let snapshot = f.snapshot(signature);
                    (id, f, snapshot)
                })
                .collect(),
            no_other_driver,
            risks,
        })
    }

    /// 12.7. Checks a reinstall: the device still uses the planned driver, and Windows
    /// reports the version and date its driver node is found by.
    fn prepare_reinstall(&mut self, order: &ReinstallOrder) -> Result<PreparedReinstall, Stop> {
        let (now, inf) = self.planned_driver(&order.device, &order.inf_name)?;
        let (Some(version), Some(date)) = (now.version, now.date) else {
            return stop(blocked(
                ErrorCode::NotSupported,
                ts!(tr: "Windows bu sürücünün sürümünü ve tarihini bildirmiyor, bu yüzden yeniden yüklenemez.", en: "Windows does not report this driver's version and date, so it cannot be reinstalled."),
            ));
        };
        let risks = found_risks(&[&now], false, None);
        check_acknowledged(&risks, &order.acknowledged_risks)?;
        Ok(PreparedReinstall {
            device: order.device.clone(),
            before: now,
            inf,
            version,
            date,
            risks,
        })
    }

    fn no_rollback(&self, entry: &HistoryEntry) -> ItemOutcome {
        let message = match entry.restore_point_sequence {
            Some(seq) => t!(
                tr: "Otomatik geri alma mümkün değil. Bu değişikliği geri almak için {seq} numaralı Sistem Geri Yükleme noktasını kullanın.",
                en: "Automatic rollback is not possible. To undo this change, use System Restore point {seq}.",
            ),
            None => ts!(tr: "Bu değişiklik otomatik olarak geri alınamaz.", en: "This change cannot be rolled back automatically.").to_owned(),
        };
        failed(ErrorCode::RollbackFailed, message)
    }

    fn prepare_delete(&mut self, order: &DeleteBackupOrder) -> Result<PreparedDelete, Stop> {
        let entries = self.history().map_err(|e| {
            failed(
                ErrorCode::HelperFailed,
                ts!(tr: "Geçmiş okunamadı.", en: "The history could not be read."),
            )
            .with_detail_outcome(e)
        })?;
        let Some((entry, later)) = history::find(&entries, &order.history_id) else {
            return stop(blocked(
                ErrorCode::NotFound,
                ts!(tr: "Geçmiş kaydı bulunamadı.", en: "The history entry was not found."),
            ));
        };
        if later.iter().any(|l| {
            l.action == HistoryAction::BackupDeleted
                && !matches!(l.outcome, ItemOutcome::Failed(_) | ItemOutcome::Blocked(_))
        }) || !validate::is_uuid_v4(&entry.id.0)
        {
            return stop(ItemOutcome::Skipped(
                ts!(tr: "Bu yedek zaten silindi.", en: "This backup was already deleted.").into(),
            ));
        }
        let dir = self.deps.layout.backup(&entry.id.0);
        match datadir::check(self.deps.fs, &dir, Kind::Dir) {
            Ok(State::Safe) => Ok(PreparedDelete {
                entry: entry.clone(),
                dir,
            }),
            Ok(State::Missing) => stop(ItemOutcome::Skipped(ts!(tr: "Bu kayıt için yedek yok.", en: "There is no backup for this entry.").into())),
            Ok(State::Unsafe(why)) | Err(why) => stop(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::HelperFailed,
                    ts!(tr: "Yedek klasörünü silmek güvenli değil.", en: "Deleting the backup folder is not safe."),
                )
                .with_detail(why),
            )),
        }
    }

    // ----- execution -----

    fn run_install(&mut self, index: usize, p: PreparedInstall<'_>) {
        let order = p.order;
        let installer = self.deps.installer;
        let system = self.deps.system;

        self.stage_event(index, JobStage::BackingUp);
        let mut backups: Vec<(DeviceId, HistoryId, Option<PathBuf>)> = Vec::new();
        for (id, facts) in &p.before {
            let hid = HistoryId(system.new_uuid());
            let mut dir = None;
            if let Some(inf) = facts
                .inf_name
                .as_deref()
                .filter(|i| dm_core::device::is_third_party_inf(i))
            {
                let target = self.deps.layout.backup(&hid.0);
                let result = datadir::create_private_dir(self.deps.fs, &target).and_then(|()| {
                    installer
                        .export_package(inf, &target)
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                });
                if let Err(e) = result {
                    // Nothing changed: the backups already made for this item go too.
                    self.remove_quietly(&target);
                    self.remove_backups(&backups);
                    self.remove_staging(p.staged);
                    return self.finish(
                        index,
                        ItemOutcome::Failed(
                            AppError::new(
                                ErrorCode::InstallFailed,
                                ts!(tr: "Mevcut sürücü yedeklenemedi, bu yüzden hiçbir şey değiştirilmedi.", en: "The current driver could not be backed up, so nothing was changed."),
                            )
                            .with_detail(e),
                        ),
                    );
                }
                dir = Some(target);
            }
            backups.push((id.clone(), hid, dir));
        }

        // The helper's own read of every device, to see for itself what the install moves.
        let devices_before = match system.present_devices() {
            Ok(d) => d,
            Err(e) => {
                self.remove_backups(&backups);
                self.remove_staging(p.staged);
                return self.finish(
                    index,
                    failed(
                        ErrorCode::Platform,
                        ts!(tr: "Cihazlar okunamadı, bu yüzden hiçbir şey değiştirilmedi.", en: "The devices could not be read, so nothing was changed."),
                    )
                    .with_detail_outcome(e),
                );
            }
        };
        let package_added_by_job = !system.package_in_store(&p.staged.inf);
        self.stage_event(index, JobStage::Installing);
        let result = installer.install(&p.staged.inf, &order.devices);

        self.stage_event(index, JobStage::Finalizing);
        let devices_after = system.present_devices();
        let facts = install_facts(&result, &devices_before, &devices_after, || {
            system.published_copy(&p.staged.inf)
        });

        if facts.moved.is_empty() && !facts.unknown {
            // No device moved: Windows kept the old driver, or the install failed before it
            // changed one. A package this job added to the store is removed again.
            if package_added_by_job
                && let Some(published) = facts.published.as_deref()
                && let Err(e) = installer.delete_package(published, false)
            {
                self.log(
                    LogLevel::Warn,
                    t!(
                        tr: "Öğe {index}: kullanılmayan {published} paketi kaldırılamadı: {e}",
                        en: "Item {index}: the unused package {published} could not be removed: {e}",
                    ),
                );
            }
            self.remove_backups(&backups);
            self.remove_staging(p.staged);
            let outcome = match result {
                Ok(_) | Err(InstallError::NotBetter) => blocked(
                    ErrorCode::RankNotBetter,
                    ts!(tr: "Windows mevcut sürücüyü tuttu.", en: "Windows kept the current driver."),
                ),
                Err(e) => ItemOutcome::Failed(AppError::from(e)),
            };
            return self.finish(index, outcome);
        }

        // Something changed, or may have: from here on every backup of a changed device is
        // kept and history is written.
        let changed: Vec<DeviceId> = if facts.unknown {
            p.before.iter().map(|(d, _)| d.clone()).collect()
        } else {
            facts.moved.clone()
        };
        let (devices_updated, also_updated): (Vec<DeviceId>, Vec<DeviceId>) = changed
            .iter()
            .cloned()
            .partition(|d| contains(&order.devices, d));
        let report = InstallReport {
            published_inf: facts.published.clone(),
            devices_updated,
            also_updated,
            reboot_required: result.as_ref().is_ok_and(|r| r.reboot_required),
        };

        // Health check (step 9).
        let mut health = None;
        let mut after = Vec::new();
        for id in &changed {
            let now = system.device(id);
            if let Some(code) = now
                .as_ref()
                .and_then(|f| f.problem)
                .filter(|c| FAILING_PROBLEMS.contains(c))
                && health.is_none()
            {
                health = Some(format!("{} reports problem code {code}", id.redacted()));
            }
            after.push((id.clone(), now));
        }
        let outcome = if !facts.problems.is_empty() {
            let message = if facts.unknown {
                ts!(tr: "Sürücü kurulmuş olabilir, ancak yardımcı program sürücüyü hangi cihazların kullandığını denetleyemedi. Önceki sürücülerin yedekleri saklandı.", en: "The driver may be installed, but the helper program could not check which devices use it. The previous drivers' backups were kept.")
            } else {
                ts!(tr: "Sürücü kuruldu, ancak yardımcı program kurulumu denetlemeyi bitiremedi. Önceki sürücülerin yedekleri saklandı.", en: "The driver was installed, but the helper program could not finish checking the install. The previous drivers' backups were kept.")
            };
            let mut detail = facts.problems.join("; ");
            if let Some(h) = &health {
                detail.push_str(&format!("; {h}"));
            }
            self.log(
                LogLevel::Error,
                t!(tr: "Öğe {index}: {message} ({detail})", en: "Item {index}: {message} ({detail})"),
            );
            ItemOutcome::Failed(
                AppError::new(ErrorCode::InstallFailed, message).with_detail(detail),
            )
        } else if let Some(h) = health {
            ItemOutcome::Failed(
                AppError::new(
                    ErrorCode::InstallFailed,
                    ts!(tr: "Yeni sürücü bu cihazda çalışmıyor. Geçmiş bölümünden geri alın.", en: "The new driver does not work on this device. Roll it back from History."),
                )
                .with_detail(h),
            )
        } else {
            ItemOutcome::Installed(report.clone())
        };

        let mut entries = Vec::new();
        for (id, facts_after) in after {
            let before = p
                .before
                .iter()
                .find(|(d, _)| same_id(d, &id))
                .map(|(_, f)| f);
            let (hid, backup) = backups
                .iter()
                .find(|(d, _, _)| same_id(d, &id))
                .map_or_else(
                    || (HistoryId(system.new_uuid()), None),
                    |(_, h, b)| (h.clone(), b.clone()),
                );
            let name = facts_after
                .as_ref()
                .or(before)
                .map_or_else(|| id.0.clone(), |f| f.name.clone());
            let mut e = self.entry(HistoryAction::Install, hid, &id, name, &outcome);
            e.source = Some(order.source);
            e.package_sha256 = Some(order.package_sha256.clone());
            e.published_inf = report.published_inf.clone();
            e.package_added_by_job = package_added_by_job;
            e.backup_dir = backup.as_ref().map(|b| b.display().to_string());
            e.from = before.map(|f| {
                f.snapshot(
                    f.inf_name
                        .as_deref()
                        .map_or(SignatureKind::Unknown, |i| system.installed_signature(i)),
                )
            });
            e.to = Some(DriverSnapshot {
                inf_name: facts_after
                    .as_ref()
                    .and_then(|f| f.inf_name.clone())
                    .or_else(|| report.published_inf.clone()),
                provider: p.inf.provider.clone(),
                version: Some(p.inf.version),
                date: Some(p.inf.date),
                signature: p.signature,
            });
            let can_roll_back = backup.is_some() || package_added_by_job || e.from.is_some();
            if !can_roll_back {
                e.rollback = RollbackAvailability::Unavailable {
                    reason: ts!(tr: "Geri dönülecek önceki bir sürücü yoktu.", en: "There was no previous driver to go back to.").into(),
                };
            }
            entries.push(e);
        }
        let outcome = match self.append_history(index, &entries) {
            Ok(()) => {
                // Backups of planned devices that did not move are not needed.
                let unused: Vec<_> = backups
                    .iter()
                    .filter(|(d, _, _)| !contains(&changed, d))
                    .cloned()
                    .collect();
                self.remove_backups(&unused);
                outcome
            }
            Err(e) => {
                let kept: Vec<String> = backups
                    .iter()
                    .filter_map(|(_, _, b)| b.as_ref().map(|b| b.display().to_string()))
                    .collect();
                not_recorded(
                    outcome,
                    ts!(tr: "Sürücü kuruldu", en: "The driver was installed"),
                    &e,
                    &kept,
                )
            }
        };
        self.remove_staging(p.staged);
        self.finish(index, outcome);
    }

    fn run_rollback(&mut self, index: usize, p: PreparedRollback<'_>) {
        let installer = self.deps.installer;
        let system = self.deps.system;
        self.stage_event(index, JobStage::Installing);
        let mut done: Option<(RollbackMethod, InstallReport)> = None;
        for method in &p.methods {
            match installer.rollback(&p.order.device, method) {
                Ok(report) => {
                    let now = system.device(&p.order.device);
                    if now
                        .as_ref()
                        .is_some_and(|n| rolled_back(method, &p.entry, n))
                    {
                        done = Some((method.clone(), report));
                        break;
                    }
                    self.log(
                        LogLevel::Warn,
                        t!(
                            tr: "Öğe {index}: {method:?} çalıştı, ancak cihaz önceki sürücüsüne dönmedi.",
                            en: "Item {index}: {method:?} ran, but the device did not go back to its previous driver.",
                        ),
                    );
                }
                Err(e) => self.log(
                    LogLevel::Warn,
                    t!(
                        tr: "Öğe {index}: {method:?} başarısız oldu: {e}",
                        en: "Item {index}: {method:?} failed: {e}",
                    ),
                ),
            }
        }
        self.stage_event(index, JobStage::Finalizing);
        let Some((method, report)) = done else {
            let outcome = self.no_rollback(&p.entry);
            let mut e = self.entry(
                HistoryAction::Rollback,
                HistoryId(system.new_uuid()),
                &p.order.device,
                p.before[0].1.name.clone(),
                &outcome,
            );
            e.reverts = Some(p.entry.id.clone());
            e.rollback = RollbackAvailability::Unavailable {
                reason: ts!(tr: "Bir geri alma işlemi geri alınamaz.", en: "A rollback cannot be rolled back.").into(),
            };
            let outcome = match self.append_history(index, &[e]) {
                Ok(()) => outcome,
                Err(e) => not_recorded(
                    outcome,
                    ts!(tr: "Hiçbir şey geri alınmadı", en: "Nothing was rolled back"),
                    &e,
                    &[],
                ),
            };
            return self.finish(index, outcome);
        };
        let outcome = ItemOutcome::RolledBack(report.clone());
        let moved: Vec<DeviceId> = match method {
            RollbackMethod::RemoveNewPackage { .. } => {
                p.before.iter().map(|(d, _)| d.clone()).collect()
            }
            _ => std::iter::once(p.order.device.clone())
                .chain(
                    report
                        .devices_updated
                        .iter()
                        .chain(&report.also_updated)
                        .cloned(),
                )
                .fold(Vec::new(), |mut v, d| {
                    if !contains(&v, &d) {
                        v.push(d);
                    }
                    v
                }),
        };
        let mut entries = Vec::new();
        for id in moved {
            let before = p
                .before
                .iter()
                .find(|(d, _)| same_id(d, &id))
                .map(|(_, f)| f.clone())
                .or_else(|| system.device(&id));
            let after = system.device(&id);
            let name = after
                .as_ref()
                .or(before.as_ref())
                .map_or_else(|| id.0.clone(), |f| f.name.clone());
            let mut e = self.entry(
                HistoryAction::Rollback,
                HistoryId(system.new_uuid()),
                &id,
                name,
                &outcome,
            );
            e.reverts = Some(p.entry.id.clone());
            e.published_inf = p.entry.published_inf.clone();
            e.from = before.map(|f| {
                f.snapshot(
                    f.inf_name
                        .as_deref()
                        .map_or(SignatureKind::Unknown, |i| system.installed_signature(i)),
                )
            });
            e.to = after.map(|f| {
                f.snapshot(
                    f.inf_name
                        .as_deref()
                        .map_or(SignatureKind::Unknown, |i| system.installed_signature(i)),
                )
            });
            e.rollback = RollbackAvailability::Unavailable {
                reason: ts!(tr: "Bir geri alma işlemi geri alınamaz.", en: "A rollback cannot be rolled back.").into(),
            };
            entries.push(e);
        }
        let outcome = match self.append_history(index, &entries) {
            Ok(()) => outcome,
            Err(e) => not_recorded(
                outcome,
                ts!(tr: "Sürücü geri alındı", en: "The driver was rolled back"),
                &e,
                &[],
            ),
        };
        self.finish(index, outcome);
    }

    /// 12.7. Exports the package once per device (each history entry owns its backup), then
    /// removes it. The backups are deleted again only when Windows reported a failure, no
    /// device moved and the package is still in the store.
    fn run_remove(&mut self, index: usize, p: PreparedRemove) {
        let installer = self.deps.installer;
        let system = self.deps.system;
        self.stage_event(index, JobStage::BackingUp);
        let mut backups: Vec<(DeviceId, HistoryId, Option<PathBuf>)> = Vec::new();
        let mut exported = None;
        for (id, _, _) in &p.before {
            let hid = HistoryId(system.new_uuid());
            let target = self.deps.layout.backup(&hid.0);
            let result = datadir::create_private_dir(self.deps.fs, &target).and_then(|()| {
                installer
                    .export_package(&p.inf, &target)
                    .map_err(|e| e.to_string())
            });
            match result {
                Ok(inf) => exported = Some(inf),
                Err(e) => {
                    self.remove_quietly(&target);
                    self.remove_backups(&backups);
                    return self.finish(
                        index,
                        failed(
                            ErrorCode::InstallFailed,
                            ts!(tr: "Sürücü yedeklenemedi, bu yüzden kaldırılmadı.", en: "The driver could not be backed up, so it was not removed."),
                        )
                        .with_detail_outcome(e),
                    );
                }
            }
            backups.push((id.clone(), hid, Some(target)));
        }
        // The last moment to stop: exporting a large package takes a while.
        if self.cancelled() {
            self.remove_backups(&backups);
            return self.finish(index, ItemOutcome::Cancelled);
        }

        self.stage_event(index, JobStage::Installing);
        let result = installer.remove_package(&p.inf);
        self.stage_event(index, JobStage::Finalizing);
        let after: Vec<Option<DeviceFacts>> = p
            .before
            .iter()
            .map(|(id, _, _)| system.device(id))
            .collect();
        let still_on_it = |f: &Option<DeviceFacts>| {
            f.as_ref()
                .is_some_and(|f| same_inf(f.inf_name.as_deref(), &p.inf))
        };
        let staying = after.iter().filter(|f| still_on_it(f)).count();
        if let Err(e) = &result
            && staying == after.len()
            && exported
                .as_deref()
                .is_some_and(|inf| system.package_in_store(inf))
        {
            let e = e.to_string();
            self.remove_backups(&backups);
            return self.finish(
                index,
                failed(
                    ErrorCode::InstallFailed,
                    ts!(tr: "Windows sürücüyü kaldıramadı. Hiçbir şey değişmedi.", en: "Windows could not remove the driver. Nothing changed."),
                )
                .with_detail_outcome(e),
            );
        }

        // Something changed, or may have: backups stay and history is written.
        let reboot_required = matches!(result, Ok(true));
        let broken = p.before.iter().zip(&after).find_map(|((id, _, _), f)| {
            let code = f
                .as_ref()?
                .problem
                .filter(|c| FAILING_PROBLEMS.contains(c))?;
            // Without another driver "no driver" is what the user agreed to.
            (!(p.no_other_driver && NO_DRIVER_PROBLEMS.contains(&code)))
                .then(|| format!("{} reports problem code {code}", id.redacted()))
        });
        let outcome = match &result {
            Err(e) => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Windows sürücüyü kaldırmayı bitiremedi. Yedeği saklandı.", en: "Windows could not finish removing the driver. Its backup was kept."),
            )
            .with_detail_outcome(e.to_string()),
            Ok(false) if staying > 0 => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Windows kaldırmayı tamamladığını bildirdi, ancak sürücü hâlâ kullanılıyor. Yedeği saklandı.", en: "Windows reported the removal as finished, but the driver is still in use. Its backup was kept."),
            )
            .with_detail_outcome(format!("{staying} device(s) still use {}", p.inf)),
            // With a restart pending, a device may stay on the old driver until then.
            Ok(false) if broken.is_some() => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Sürücü kaldırıldı, ancak bir cihaz Windows'un seçtiği sürücüyle çalışmıyor. Geçmiş bölümünden geri alın.", en: "The driver was removed, but a device does not work with the driver Windows chose. Roll it back from History."),
            )
            .with_detail_outcome(broken.unwrap_or_default()),
            Ok(_) => {
                let mut ids = p.before.iter().map(|(id, _, _)| id.clone());
                ItemOutcome::Installed(InstallReport {
                    published_inf: None,
                    devices_updated: ids.next().into_iter().collect(),
                    also_updated: ids.collect(),
                    reboot_required,
                })
            }
        };

        let mut entries = Vec::new();
        for (((id, facts, from), now), (_, hid, dir)) in p.before.iter().zip(&after).zip(&backups) {
            let mut e = self.entry(
                HistoryAction::Remove,
                hid.clone(),
                id,
                facts.name.clone(),
                &outcome,
            );
            e.from = Some(from.clone());
            e.to = now
                .as_ref()
                .filter(|f| !same_inf(f.inf_name.as_deref(), &p.inf))
                .and_then(|f| {
                    let inf = f.inf_name.as_deref()?;
                    Some(f.snapshot(system.installed_signature(inf)))
                });
            e.backup_dir = dir.as_ref().map(|d| d.display().to_string());
            entries.push(e);
        }
        let outcome = match self.append_history(index, &entries) {
            Ok(()) => outcome,
            Err(e) => {
                let kept: Vec<String> = backups
                    .iter()
                    .filter_map(|(_, _, b)| b.as_ref().map(|b| b.display().to_string()))
                    .collect();
                not_recorded(
                    outcome,
                    ts!(tr: "Sürücü kaldırıldı", en: "The driver was removed"),
                    &e,
                    &kept,
                )
            }
        };
        self.finish(index, outcome);
    }

    /// 12.7. Installs the device's own driver again. The package stays where it is, so
    /// there is nothing to back up; history records the attempt either way.
    fn run_reinstall(&mut self, index: usize, p: PreparedReinstall) {
        let system = self.deps.system;
        let signature = system.installed_signature(&p.inf);
        self.stage_event(index, JobStage::Installing);
        let result = self
            .deps
            .installer
            .reinstall(&p.device, &p.inf, p.version, p.date);
        self.stage_event(index, JobStage::Finalizing);
        let after = system.device(&p.device);
        let same_driver = after.as_ref().is_some_and(|f| {
            same_inf(f.inf_name.as_deref(), &p.inf) && f.version == Some(p.version)
        });
        let broken = after
            .as_ref()
            .and_then(|f| f.problem)
            .filter(|c| FAILING_PROBLEMS.contains(c));
        let outcome = match result {
            Err(e) => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Windows sürücüyü yeniden yükleyemedi.", en: "Windows could not reinstall the driver."),
            )
            .with_detail_outcome(e.to_string()),
            Ok(false) if !same_driver => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Yeniden yüklemeden sonra cihaz aynı sürücüyü kullanmıyor.", en: "After the reinstall the device does not use the same driver."),
            ),
            Ok(false) if broken.is_some() => failed(
                ErrorCode::InstallFailed,
                ts!(tr: "Sürücü yeniden yüklendi, ancak cihaz hâlâ çalışmıyor.", en: "The driver was reinstalled, but the device still does not work."),
            )
            .with_detail_outcome(format!("problem code {}", broken.unwrap_or_default())),
            Ok(reboot_required) => ItemOutcome::Installed(InstallReport {
                published_inf: None,
                devices_updated: vec![p.device.clone()],
                also_updated: Vec::new(),
                reboot_required,
            }),
        };
        let mut e = self.entry(
            HistoryAction::Reinstall,
            HistoryId(system.new_uuid()),
            &p.device,
            p.before.name.clone(),
            &outcome,
        );
        e.from = Some(p.before.snapshot(signature));
        e.to = after
            .filter(|f| f.inf_name.is_some())
            .map(|f| f.snapshot(signature));
        e.rollback = RollbackAvailability::Unavailable {
            reason: ts!(tr: "Yeniden yükleme sürücünün sürümünü değiştirmez.", en: "A reinstall does not change the driver's version.").into(),
        };
        let outcome = match self.append_history(index, &[e]) {
            Ok(()) => outcome,
            Err(e) => not_recorded(
                outcome,
                ts!(tr: "Sürücü yeniden yüklendi", en: "The driver was reinstalled"),
                &e,
                &[],
            ),
        };
        self.finish(index, outcome);
    }

    fn run_delete(&mut self, index: usize, p: PreparedDelete) {
        self.stage_event(index, JobStage::Finalizing);
        let result = match self.deps.fs.facts(&p.dir) {
            Ok(Some(facts)) if !facts.reparse_point => self
                .deps
                .fs
                .remove_no_follow(&p.dir, &facts)
                .map_err(|e| e.to_string()),
            Ok(Some(_)) => Err("the backup folder became a reparse point".into()),
            Ok(None) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
        // `ItemOutcome` has no "deleted" variant; the app counts any outcome other than
        // Failed, Blocked, Cancelled or Skipped as a deletion that took effect.
        let outcome = match result {
            Ok(()) => ItemOutcome::Installed(InstallReport {
                published_inf: None,
                devices_updated: Vec::new(),
                also_updated: Vec::new(),
                reboot_required: false,
            }),
            Err(e) => ItemOutcome::Failed(
                AppError::new(
                    ErrorCode::HelperFailed,
                    ts!(tr: "Yedek silinemedi.", en: "The backup could not be deleted."),
                )
                .with_detail(e),
            ),
        };
        let mut e = self.entry(
            HistoryAction::BackupDeleted,
            HistoryId(self.deps.system.new_uuid()),
            &p.entry.device_id,
            p.entry.device_name.clone(),
            &outcome,
        );
        e.reverts = Some(p.entry.id.clone());
        e.restore_point_sequence = None;
        e.backup_dir = Some(p.dir.display().to_string());
        e.rollback = RollbackAvailability::Unavailable {
            reason: ts!(tr: "Bir yedek silme işlemi geri alınamaz.", en: "A backup deletion cannot be undone.").into(),
        };
        let outcome = match self.append_history(index, &[e]) {
            Ok(()) => outcome,
            Err(e) => not_recorded(
                outcome,
                ts!(tr: "Yedek silindi", en: "The backup was deleted"),
                &e,
                &[],
            ),
        };
        self.finish(index, outcome);
    }

    fn remove_quietly(&self, path: &Path) {
        if let Ok(Some(facts)) = self.deps.fs.facts(path)
            && let Err(e) = self.deps.fs.remove_no_follow(path, &facts)
        {
            tracing::warn!(path = %path.display(), error = %e, "cleanup failed");
        }
    }

    fn remove_backups(&self, backups: &[(DeviceId, HistoryId, Option<PathBuf>)]) {
        for (_, _, dir) in backups {
            if let Some(dir) = dir {
                self.remove_quietly(dir);
            }
        }
    }

    /// Releases the staged files and deletes the item's staging folder, which the helper
    /// named itself (never a path built from job fields).
    fn remove_staging(&self, staged: Staged) {
        let root = staged.root.clone();
        drop(staged);
        self.remove_quietly(&root);
    }
}

/// Every device in `present` on `inf` except `target`.
fn other_users(
    present: Vec<(DeviceId, Option<String>)>,
    inf: &str,
    target: &DeviceId,
) -> Vec<DeviceId> {
    present
        .into_iter()
        .filter(|(id, i)| same_inf(i.as_deref(), inf) && !same_id(id, target))
        .map(|(id, _)| id)
        .collect()
}

fn same_devices(a: &[DeviceId], b: &[DeviceId]) -> bool {
    a.len() == b.len() && a.iter().all(|d| contains(b, d))
}

/// Adds a technical detail to a `Blocked` or `Failed` outcome.
trait WithDetail {
    fn with_detail_outcome(self, detail: String) -> Self;
}

impl WithDetail for ItemOutcome {
    fn with_detail_outcome(self, detail: String) -> Self {
        match self {
            ItemOutcome::Blocked(e) => ItemOutcome::Blocked(e.with_detail(detail)),
            ItemOutcome::Failed(e) => ItemOutcome::Failed(e.with_detail(detail)),
            other => other,
        }
    }
}

/// Runs `job`. Emits every event through `emit` and returns the result to send; never
/// panics on bad input. `cancel` is set by the pipe watcher.
/// Texts are written in `job.language`.
pub fn run_job(
    deps: &Deps<'_>,
    job: &HelperJob,
    emit: &mut dyn FnMut(JobEvent),
    cancel: &AtomicBool,
) -> HelperResult {
    dm_core::lang::with(job.language, || {
        run_job_in_language(deps, job, emit, cancel)
    })
}

fn run_job_in_language(
    deps: &Deps<'_>,
    job: &HelperJob,
    emit: &mut dyn FnMut(JobEvent),
    cancel: &AtomicBool,
) -> HelperResult {
    let mut run = Run {
        deps,
        job,
        emit,
        cancel,
        outcomes: vec![None; job.items.len()],
        helper_uuid: deps.system.new_uuid(),
        staging_made: false,
        restore_sequence: None,
        policy_allows_attestation: false,
        history_cache: None,
    };
    tracing::info!(job = %job.job_id, items = job.items.len(), "job received");

    // Step 1: schema checks reject the whole job.
    if let Err(e) = validate::check_job(job) {
        run.log(
            LogLevel::Error,
            t!(tr: "İş reddedildi: {e}", en: "Job refused: {e}"),
        );
        for i in 0..job.items.len() {
            run.finish(
                i,
                ItemOutcome::Blocked(
                    AppError::new(ErrorCode::InvalidInput, ts!(tr: "Yardımcı program işi reddetti.", en: "The helper program refused the job."))
                        .with_detail(e.clone()),
                ),
            );
        }
        return result(run);
    }
    let policy = deps.system.update_policy();
    run.policy_allows_attestation = policy.allow_attestation_signed;
    let managed = policy.is_managed();
    if managed {
        run.log(
            LogLevel::Info,
            ts!(tr: "Bu bilgisayarın sürücü güncellemeleri ilkeyle yönetiliyor: kurulumlar ve kaldırmalar engellendi.", en: "Driver updates on this PC are managed by policy: installs and removals were blocked."),
        );
    }

    // Steps 1 to 4: prepare; nothing changes.
    let mut prepared: Vec<(usize, Prepared<'_>)> = Vec::new();
    for (i, item) in job.items.iter().enumerate() {
        if run.cancelled() {
            break;
        }
        let p = match item {
            HelperItem::Install(_)
            | HelperItem::VendorInstall(_)
            | HelperItem::Remove(_)
            | HelperItem::Reinstall(_)
                if managed =>
            {
                stop(blocked(
                    ErrorCode::ManagedByPolicy,
                    ts!(tr: "Bu bilgisayardaki sürücü güncellemelerini kuruluşunuz yönetiyor.", en: "Your organization manages driver updates on this PC."),
                ))
            }
            HelperItem::Install(o) => run
                .prepare_install(i, o)
                .map(|p| Prepared::Install(Box::new(p))),
            HelperItem::VendorInstall(_) => stop(blocked(
                ErrorCode::NotSupported,
                ts!(tr: "Üreticilerin kurulum programları bu sürümde kapalı.", en: "Vendor installers are turned off in this version."),
            )),
            HelperItem::Rollback(o) => run.prepare_rollback(o).map(Prepared::Rollback),
            HelperItem::DeleteBackup(o) => run.prepare_delete(o).map(Prepared::Delete),
            HelperItem::Remove(o) => run.prepare_remove(o).map(Prepared::Remove),
            HelperItem::Reinstall(o) => run.prepare_reinstall(o).map(Prepared::Reinstall),
        };
        match p {
            Ok(p) => prepared.push((i, p)),
            Err(Stop(outcome)) => run.finish(i, *outcome),
        }
    }
    if prepared.is_empty() || run.cancelled() {
        return cancel_rest(run);
    }

    // Step 5: the helper's own dialog, then the restore point.
    let needs_point = prepared
        .iter()
        .any(|(_, p)| !matches!(p, Prepared::Delete(_)));
    let summaries: Vec<ItemSummary> = prepared.iter().map(|(_, p)| summary(p)).collect();
    let text = dialog::build(
        &summaries,
        if needs_point {
            RestoreLine::WillTry {
                proceed_without: job.proceed_without_restore_point,
            }
        } else {
            RestoreLine::NotNeeded
        },
    );
    match deps.system.confirm(&text) {
        Ok(true) => run.log(
            LogLevel::Info,
            ts!(tr: "Kullanıcı değişiklikleri yardımcı programın penceresinde onayladı.", en: "The user confirmed the changes in the helper program's window."),
        ),
        Ok(false) => {
            run.log(
                LogLevel::Info,
                ts!(tr: "Kullanıcı yardımcı programın penceresinde iptal etti; hiçbir şey değişmedi.", en: "The user cancelled in the helper program's window; nothing changed."),
            );
            drop(prepared);
            return cancel_rest(run);
        }
        Err(e) => {
            run.log(
                LogLevel::Error,
                t!(tr: "Onay penceresi açılamadı: {e}", en: "The confirmation window could not open: {e}"),
            );
            for (i, _) in &prepared {
                run.finish(
                    *i,
                    failed(
                        ErrorCode::HelperFailed,
                        ts!(tr: "Yardımcı program onay isteyemedi, bu yüzden hiçbir şey değişmedi.", en: "The helper program could not ask for confirmation, so nothing changed."),
                    ),
                );
            }
            drop(prepared);
            return result(run);
        }
    }
    if run.cancelled() {
        drop(prepared);
        return cancel_rest(run);
    }
    let mut created: Option<i64> = None;
    let mut reused = false;
    if needs_point {
        (run.emit)(JobEvent::Stage(StageEvent {
            item: None,
            stage: JobStage::CreatingRestorePoint,
        }));
        let description = if job.restore_point_description.trim().is_empty() {
            DEFAULT_DESCRIPTION
        } else {
            job.restore_point_description.as_str()
        };
        let refusal = match deps.restore.begin(description) {
            Ok(start) if start.reused => {
                reused = true;
                run.restore_sequence = Some(start.sequence);
                run.log(LogLevel::Info, {
                    let sequence = start.sequence;
                    t!(
                        tr: "Windows #{sequence} numaralı geri yükleme noktasını yeniden kullandı.",
                        en: "Windows reused restore point #{sequence}.",
                    )
                });
                Some(AppError::new(
                    ErrorCode::RestorePointFailed,
                    ts!(tr: "Windows yeni bir geri yükleme noktası oluşturmadı (kısa süre önce bir tane oluşturmuştu).", en: "Windows did not create a new restore point (it created one a short while ago)."),
                ))
            }
            Ok(start) => {
                created = Some(start.sequence);
                run.restore_sequence = Some(start.sequence);
                run.log(LogLevel::Info, {
                    let sequence = start.sequence;
                    t!(
                        tr: "#{sequence} numaralı geri yükleme noktası oluşturuldu.",
                        en: "Restore point #{sequence} was created.",
                    )
                });
                None
            }
            Err(InstallError::RestorePoint(e)) if e.code == ERROR_TIMEOUT => {
                // BEGIN may still complete: changing drivers now could leave a point that
                // does not cover them, and END is never sent for a BEGIN that did not
                // return. This stops the job even if the user agreed to go on without one.
                run.log(
                    LogLevel::Error,
                    t!(
                        tr: "Geri yükleme noktası zamanında tamamlanmadı ve hâlâ sürüyor olabilir; hiçbir şey değiştirilmedi: {e}",
                        en: "The restore point did not finish in time and may still be running; nothing was changed: {e}",
                    ),
                );
                for (i, _) in &prepared {
                    run.finish(
                        *i,
                        ItemOutcome::Failed(
                            AppError::new(
                                ErrorCode::RestorePointFailed,
                                ts!(tr: "Windows geri yükleme noktasını zamanında oluşturamadı. İşlem hâlâ sürüyor olabilir, bu yüzden hiçbir şey değiştirilmedi.", en: "Windows could not create the restore point in time. It may still be running, so nothing was changed."),
                            )
                            .with_detail(e.to_string()),
                        ),
                    );
                }
                drop(prepared);
                return result(run);
            }
            Err(e) => Some(AppError::from(e)),
        };
        if let Some(why) = refusal {
            if job.proceed_without_restore_point {
                run.log(
                    LogLevel::Warn,
                    {
                        let why = &why.message;
                        t!(
                            tr: "Onaylandığı gibi yeni bir geri yükleme noktası olmadan devam ediliyor: {why}",
                            en: "Continuing without a new restore point, as confirmed: {why}",
                        )
                    },
                );
            } else {
                for (i, _) in &prepared {
                    run.finish(*i, ItemOutcome::Blocked(why.clone()));
                }
                drop(prepared);
                return result_with(run, reused);
            }
        }
    }

    // Steps 6 to 11, item by item.
    let mut changed_anything = false;
    for (i, p) in prepared {
        if run.cancelled() {
            run.finish(i, ItemOutcome::Cancelled);
            continue;
        }
        match p {
            Prepared::Install(p) => run.run_install(i, *p),
            Prepared::Rollback(p) => run.run_rollback(i, p),
            Prepared::Delete(p) => run.run_delete(i, p),
            Prepared::Remove(p) => run.run_remove(i, p),
            Prepared::Reinstall(p) => run.run_reinstall(i, p),
        }
        changed_anything |= matches!(
            run.outcomes[i],
            Some(ItemOutcome::Installed(_) | ItemOutcome::RolledBack(_) | ItemOutcome::Failed(_))
        );
    }
    if let Some(sequence) = created
        && let Err(e) = deps.restore.end(sequence, changed_anything)
    {
        run.log(
            LogLevel::Warn,
            t!(
                tr: "#{sequence} numaralı geri yükleme noktası tamamlanamadı: {e}",
                en: "Restore point #{sequence} could not be finished: {e}",
            ),
        );
    }
    result_with(run, reused)
}

/// The dialog's summary of one prepared item, from the helper's own facts only (D21): never
/// the job's `also_affected` or `acknowledged_risks`.
fn summary(p: &Prepared<'_>) -> ItemSummary {
    match p {
        Prepared::Install(p) => install_summary(
            &p.order.devices,
            &p.takes,
            &p.inf,
            p.signature,
            p.risks.clone(),
        ),
        Prepared::Rollback(p) => ItemSummary::Rollback {
            device: p.before[0].1.name.clone(),
            restores: p.entry.from.as_ref().map_or_else(
                || ts!(tr: "Windows'un bu paket olmadan seçeceği sürücü", en: "the driver Windows would choose without this package").to_owned(),
                snapshot_text,
            ),
            also_affected: p.before[1..].iter().map(|(_, f)| f.name.clone()).collect(),
            risks: p.risks.clone(),
        },
        Prepared::Delete(p) => ItemSummary::DeleteBackup {
            device: p.entry.device_name.clone(),
            entry_at: p.entry.at.clone(),
        },
        Prepared::Remove(p) => ItemSummary::Remove {
            device: p.before[0].1.name.clone(),
            driver: snapshot_text(&p.before[0].2),
            also_affected: p.before[1..]
                .iter()
                .map(|(_, f, _)| f.name.clone())
                .collect(),
            risks: p.risks.clone(),
        },
        Prepared::Reinstall(p) => ItemSummary::Reinstall {
            device: p.before.name.clone(),
            driver: snapshot_text(&p.before.snapshot(SignatureKind::Unknown)),
            risks: p.risks.clone(),
        },
    }
}

fn cancel_rest(run: Run<'_, '_>) -> HelperResult {
    let mut run = run;
    for i in 0..run.outcomes.len() {
        if run.outcomes[i].is_none() {
            run.finish(i, ItemOutcome::Cancelled);
        }
    }
    result(run)
}

fn result(run: Run<'_, '_>) -> HelperResult {
    result_with(run, false)
}

fn result_with(run: Run<'_, '_>, reused: bool) -> HelperResult {
    let mut run = run;
    for i in 0..run.outcomes.len() {
        if run.outcomes[i].is_none() {
            run.finish(i, ItemOutcome::Cancelled);
        }
    }
    let staging = run.deps.layout.staging().join(&run.helper_uuid);
    if run.staging_made {
        run.remove_quietly(&staging);
    }
    HelperResult {
        outcomes: run
            .outcomes
            .into_iter()
            .map(|o| o.unwrap_or(ItemOutcome::Cancelled))
            .collect(),
        restore_point_sequence: run.restore_sequence,
        restore_point_reused: reused,
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
