//! Plans and jobs (ARCHITECTURE.md 7.3, 7.4, 11, 12, 14.4, 15, 17): the backend of
//! `plan_install`, `plan_rollback`, `plan_delete_backup`, `plan_remove`, `plan_reinstall`,
//! `execute_plan`, `cancel_job`, `list_history`, `list_log` and `get_restore_status`.
//!
//! A job runs every item in plan order. For an install item the app resolves the package
//! when the candidate has none yet, downloads it into `work\<job>\<item>\package.<ext>`,
//! checks the container signature, extracts the CAB into `work\<job>\<item>\x` and runs
//! 11.2 steps 6 to 10 there: INF sanity, the catalog and its members through
//! `PackageVerifier`, and the ranking oracle on every present device. A dry run stops
//! there and reports `WouldInstall` or `Blocked`; its findings go back into the stored
//! candidate (verdict, rank, signature, `checked_at`) before `execute_plan` returns. Any
//! other job sends the items that passed to the elevated helper in one `HelperJob`, after
//! checking its size against `MAX_MESSAGE_BYTES`, and streams the helper's events with its
//! item indexes mapped back to plan indexes. `JobEvent::Started` is always the first event,
//! and `JobSummary::outcomes` is in plan order. The work folder is deleted afterwards.
//!
//! At most one job runs at a time; another `execute_plan`, and every new plan, gets
//! `Busy`. Items fail one by one (15.6), except job-wide failures from the helper
//! (elevation denied, Cancel in its dialog, no restore point without consent, helper
//! lost), which end every item the helper was given.

use dm_core::{t, ts};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use dm_core::{
    candidate::{InstallMethod, NotApplicableReason, PackageFormat, PackageRef, Verdict},
    device::Device,
    error::{AppError, ErrorCode},
    helper_proto::{
        DeleteBackupOrder, HELPER_PROTOCOL_VERSION, HelperItem, HelperJob, InstallOrder,
        MAX_MESSAGE_BYTES, ReinstallOrder, RemoveOrder, RollbackOrder, ToHelper,
    },
    history::HistoryEntry,
    ids::{CandidateId, DeviceId, HistoryId, JobId, PlanId, SourceId},
    ipc::{
        DeviceDriverRequest, DeviceView, HistoryQuery, LogQuery, LogRecord, PlanRequest,
        RestoreStatus, RollbackRequest,
    },
    job::{
        DryRunReport, ItemDoneEvent, ItemOutcome, JobEvent, JobStage, JobStarted, JobSummary,
        LogEvent, LogLevel, ProgressEvent, StageEvent,
    },
    plan::{Confirmation, InstallPlan, PlanItem, PlanItemKind, RiskFlag},
    platform::{
        Budget, DiskSpace, DriverStoreSearch, HelperLauncher, PackageVerifier, RankingOracle,
        RestorePoints, StoreDriver, next_best,
    },
    source::DriverSource,
};
use time::OffsetDateTime;
use tracing::Instrument;

use crate::{
    explain::windows_update_only,
    extract::{ExtractLimits, extract_cab},
    fetch::{DownloadJob, PackageDownloader, download_source},
    history, logs,
    matching::CandidateRecord,
    package::{self, TargetRank, VerifiedInf},
    plan::{self, DriverTarget, PlanSpec, PlanWorld, Work, same_device},
    recheck::{self, CandidateCheck},
};

/// Where `src-tauri` sends `JobEvent`s; it wraps its `Channel<JobEvent>` in one.
pub type JobSink = Arc<dyn Fn(JobEvent) + Send + Sync>;

/// Leftover job folders older than this are removed at start (ARCHITECTURE.md 18).
pub const WORK_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Plans kept for `execute_plan`; older ones expire.
pub const MAX_STORED_PLANS: usize = 32;
/// Free space a download needs beyond three times the package (the file, its extraction
/// and headroom), or in all when the size is not published.
pub const FREE_SPACE_HEADROOM: u64 = 256 << 20;
pub const FREE_SPACE_UNKNOWN_SIZE: u64 = 1 << 30;
/// How long the driver store search for a removal plan may take per device.
const STORE_SEARCH: Duration = Duration::from_secs(30);
/// Longest restore-point description Windows accepts (12.2).
const RESTORE_DESCRIPTION_MAX: usize = 255;

pub fn job_too_large() -> &'static str {
    ts!(
        tr: "Dosya sayısı çok fazla. Bir seferde daha az öğe kurun.",
        en: "Too many files. Install fewer items at a time.",
    )
}

/// The platform services jobs use, all behind `dm-core` traits.
pub struct JobDeps {
    pub verifier: Arc<dyn PackageVerifier>,
    pub oracle: Arc<dyn RankingOracle>,
    pub restore_points: Arc<dyn RestorePoints>,
    pub launcher: Arc<dyn HelperLauncher>,
    pub disk: Arc<dyn DiskSpace>,
    pub downloader: Arc<dyn PackageDownloader>,
    /// Tells a removal plan what Windows would use next.
    pub store: Arc<dyn DriverStoreSearch>,
}

/// The folders jobs use (ARCHITECTURE.md 18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobPaths {
    /// `%LOCALAPPDATA%\DriverManager\work`.
    pub work_dir: PathBuf,
    /// `%ProgramData%\DriverManager\history.jsonl`.
    pub history_file: PathBuf,
    /// `%LOCALAPPDATA%\DriverManager\logs\app` and `%ProgramData%\DriverManager\logs\helper`.
    pub log_dirs: Vec<PathBuf>,
}

struct StoredPlan {
    plan: InstallPlan,
    spec: PlanSpec,
}

struct Running {
    job_id: JobId,
    cancel: Arc<AtomicBool>,
}

/// The job half of the backend state (14.4): stored plans, the running job and what jobs
/// learned about candidates.
pub struct Jobs {
    deps: JobDeps,
    paths: JobPaths,
    plans: Mutex<Vec<StoredPlan>>,
    running: Mutex<Option<Running>>,
    /// The exact also-affected set the oracle found per candidate, so a re-plan after
    /// `PlanChanged` shows it (7.3).
    learned: Mutex<HashMap<CandidateId, Vec<DeviceId>>>,
}

/// Clears the job slot however `execute_plan` ends.
struct SlotGuard<'a>(&'a Jobs);

impl Drop for SlotGuard<'_> {
    fn drop(&mut self) {
        *lock(&self.0.running) = None;
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::new(
        ErrorCode::Internal,
        ts!(tr: "İşin iç adımlarından biri başarısız oldu.", en: "One of the job's internal steps failed."),
    )
    .with_detail(e.to_string())
}

fn busy() -> AppError {
    AppError::new(
        ErrorCode::Busy,
        ts!(tr: "Bir sürücü işi çalışıyor. Bitmesini bekleyin.", en: "A driver job is running. Wait for it to finish."),
    )
}

/// Runs blocking work off the async runtime.
async fn blocking<T, F>(f: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(f).await.map_err(internal)?
}

/// The outcome an error gives an item: refusals are `Blocked`, a cancel is `Cancelled`,
/// anything else `Failed`.
fn outcome_for(e: AppError) -> ItemOutcome {
    if e.code == ErrorCode::Cancelled {
        ItemOutcome::Cancelled
    } else if e.code.is_security_block() || e.code == ErrorCode::PlanChanged {
        ItemOutcome::Blocked(e)
    } else {
        ItemOutcome::Failed(e)
    }
}

/// The INF path of a Driver Store draft: its `source_key` is `<inf_path>|<section>`.
fn local_inf_path(source_key: &str) -> PathBuf {
    PathBuf::from(source_key.rsplit_once('|').map_or(source_key, |(p, _)| p))
}

fn checked_reason(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::FillsMissing => {
            ts!(tr: "Bu bilgisayarda denetlendi: cihazın çalışan bir sürücüsü yok ve Windows bu sürücüyü kullanır.", en: "Checked on this PC: the device has no working driver, and Windows uses this driver.")
        }
        Verdict::BetterRank => {
            ts!(tr: "Bu bilgisayarda denetlendi: Windows bu sürücüyü kurulu sürücüden daha iyi bir eşleşme olarak sıralıyor.", en: "Checked on this PC: Windows ranks this driver as a better match than the installed driver.")
        }
        Verdict::Newer => {
            ts!(tr: "Bu bilgisayarda denetlendi: Windows bunu kurulu sürücüyle aynı sıraya koyuyor ve bu sürücü daha yeni.", en: "Checked on this PC: Windows ranks this the same as the installed driver, and this driver is newer.")
        }
        Verdict::Same => {
            ts!(tr: "Bu bilgisayarda denetlendi: kurulu sürücüyle aynı.", en: "Checked on this PC: the same as the installed driver.")
        }
        Verdict::Older => {
            ts!(tr: "Bu bilgisayarda denetlendi: Windows bunu kurulu sürücüyle aynı sıraya koyuyor, ancak bu sürücü daha eski.", en: "Checked on this PC: Windows ranks this the same as the installed driver, but this driver is older.")
        }
        Verdict::LowerRank => {
            ts!(tr: "Bu bilgisayarda denetlendi: Windows kurulu sürücüyü tercih ediyor.", en: "Checked on this PC: Windows prefers the installed driver.")
        }
        Verdict::NotApplicable => {
            ts!(tr: "Bu bilgisayarda denetlendi: pakette bu cihaz için sürücü yok.", en: "Checked on this PC: the package has no driver for this device.")
        }
        Verdict::NeedsPackage => ts!(tr: "Henüz denetlenmedi.", en: "Not checked yet."),
    }
}

/// What one job knows while it runs.
struct JobCtx<'a> {
    job_id: JobId,
    dry_run: bool,
    job_dir: PathBuf,
    cancel: Arc<AtomicBool>,
    emit: JobSink,
    world: PlanWorld<'a>,
    sources: &'a [Arc<dyn DriverSource>],
    acknowledged: Vec<RiskFlag>,
    proceed_without_restore_point: bool,
    allow_attestation: bool,
    devices: Arc<Vec<Device>>,
}

impl JobCtx<'_> {
    fn stage(&self, item: Option<u32>, stage: JobStage) {
        (self.emit)(JobEvent::Stage(StageEvent { item, stage }));
    }

    fn log(&self, level: LogLevel, message: String) {
        (self.emit)(JobEvent::Log(LogEvent { level, message }));
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// An install item after the app's checks.
enum Prepared {
    Order(Box<InstallOrder>),
    DryRun(DryRunReport),
}

impl Jobs {
    pub fn new(deps: JobDeps, paths: JobPaths) -> Self {
        Self {
            deps,
            paths,
            plans: Mutex::new(Vec::new()),
            running: Mutex::new(None),
            learned: Mutex::new(HashMap::new()),
        }
    }

    /// A job is running: scans, searches and new plans answer `Busy` meanwhile.
    pub fn is_running(&self) -> bool {
        lock(&self.running).is_some()
    }

    /// `get_restore_status`: what the unprivileged app can read (12.2).
    pub async fn restore_status(&self) -> Result<RestoreStatus, AppError> {
        let points = Arc::clone(&self.deps.restore_points);
        blocking(move || points.status().map_err(AppError::from)).await
    }

    /// `list_history`: see [`history`] for the format. Newest first.
    pub async fn list_history(&self, query: HistoryQuery) -> Result<Vec<HistoryEntry>, AppError> {
        let entries = self.history().await?;
        Ok(history::select(entries, &query))
    }

    /// `list_log`: see [`logs`] for the format. The newest `limit` matching records,
    /// oldest first.
    pub async fn list_log(&self, query: LogQuery) -> Result<Vec<LogRecord>, AppError> {
        let dirs = self.paths.log_dirs.clone();
        blocking(move || {
            let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
            logs::list_log(&dirs, &query)
        })
        .await
    }

    /// Removes job folders older than [`WORK_MAX_AGE`] that an earlier run left behind
    /// (ARCHITECTURE.md 18). Called once at start, before any job. Blocking; returns how
    /// many folders it removed.
    pub fn remove_old_work(&self) -> usize {
        let Ok(read) = fs::read_dir(&self.paths.work_dir) else {
            return 0;
        };
        let now = SystemTime::now();
        let mut removed = 0;
        for entry in read.flatten() {
            let old = entry
                .metadata()
                .ok()
                .filter(|m| m.is_dir())
                .and_then(|m| m.modified().ok())
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age > WORK_MAX_AGE);
            if old && fs::remove_dir_all(entry.path()).is_ok() {
                removed += 1;
            }
        }
        if removed > 0 {
            tracing::info!(removed, "old job folders removed");
        }
        removed
    }

    async fn history(&self) -> Result<Vec<HistoryEntry>, AppError> {
        let path = self.paths.history_file.clone();
        blocking(move || history::read_history(&path)).await
    }

    /// The plan for `spec` against the current state, with the work behind each item.
    async fn build(
        &self,
        world: PlanWorld<'_>,
        spec: &PlanSpec,
    ) -> Result<(InstallPlan, Vec<Work>), AppError> {
        let draft = match spec {
            PlanSpec::Install {
                candidates,
                dry_run,
            } => {
                let learned = lock(&self.learned).clone();
                plan::install_draft(world, candidates, *dry_run, &learned)?
            }
            PlanSpec::Rollback { history_id, .. } => {
                let entries = self.history().await?;
                plan::rollback_draft(world.snapshot.map(|(_, s)| s), &entries, history_id)?
            }
            PlanSpec::DeleteBackup { history_id } => {
                let entries = self.history().await?;
                plan::delete_backup_draft(&entries, history_id)?
            }
            PlanSpec::Remove { device, .. } => {
                let target = plan::driver_target(world.snapshot.map(|(_, s)| s), device)?;
                // Before the store search: an in-box driver needs none.
                plan::check_removable(&target)?;
                let next = self.next_drivers(&target).await?;
                plan::remove_draft(&target, &next)?
            }
            PlanSpec::Reinstall { device, .. } => {
                let target = plan::driver_target(world.snapshot.map(|(_, s)| s), device)?;
                plan::reinstall_draft(&target)?
            }
        };
        let dry_run = spec.dry_run();
        let only_deletes = plan::only_deletes(&draft.items);
        let status = if dry_run || only_deletes {
            None
        } else {
            match self.restore_status().await {
                Ok(status) => Some(status),
                Err(e) => {
                    tracing::warn!(error = %e, "restore point status could not be read");
                    None
                }
            }
        };
        let restore = plan::restore_point_plan(
            dry_run,
            only_deletes,
            status.as_ref(),
            OffsetDateTime::now_utc(),
        );
        Ok((plan::finish(draft.items, dry_run, restore), draft.work))
    }

    /// What Windows would choose for each device on the package once it is removed: the
    /// target first, then the others. A search that fails counts as "no other driver", the
    /// cautious side; the helper searches again itself.
    async fn next_drivers(
        &self,
        target: &DriverTarget<'_>,
    ) -> Result<Vec<Option<StoreDriver>>, AppError> {
        let ids: Vec<DeviceId> = std::iter::once(target.device)
            .chain(target.others.iter().copied())
            .map(|d| d.id.clone())
            .collect();
        let inf = target.driver.inf_name.clone();
        let store = Arc::clone(&self.deps.store);
        blocking(move || {
            Ok(ids
                .iter()
                .map(|id| {
                    let budget = Budget::new(
                        Arc::new(AtomicBool::new(false)),
                        Instant::now() + STORE_SEARCH,
                    );
                    match store.compatible_drivers(id, &budget) {
                        Ok(list) => next_best(&list, &inf).cloned(),
                        Err(e) => {
                            tracing::warn!(device_id = %id.redacted(), error = %e, "driver store search failed");
                            None
                        }
                    }
                })
                .collect())
        })
        .await
    }

    async fn plan(&self, world: PlanWorld<'_>, spec: PlanSpec) -> Result<InstallPlan, AppError> {
        if self.is_running() {
            return Err(busy());
        }
        let (plan, _) = self.build(world, &spec).await?;
        tracing::info!(
            plan_id = %plan.id,
            fingerprint = %plan.fingerprint,
            items = plan.items.len(),
            dry_run = plan.dry_run,
            "plan created"
        );
        let mut plans = lock(&self.plans);
        plans.push(StoredPlan {
            plan: plan.clone(),
            spec,
        });
        let excess = plans.len().saturating_sub(MAX_STORED_PLANS);
        plans.drain(..excess);
        Ok(plan)
    }

    /// `plan_install` (7.3).
    pub async fn plan_install(
        &self,
        world: PlanWorld<'_>,
        request: PlanRequest,
    ) -> Result<InstallPlan, AppError> {
        self.plan(
            world,
            PlanSpec::Install {
                candidates: request.candidates,
                dry_run: request.dry_run,
            },
        )
        .await
    }

    /// `plan_rollback` (7.4, 12.4).
    pub async fn plan_rollback(
        &self,
        world: PlanWorld<'_>,
        request: RollbackRequest,
    ) -> Result<InstallPlan, AppError> {
        self.plan(
            world,
            PlanSpec::Rollback {
                history_id: request.history_id,
                dry_run: request.dry_run,
            },
        )
        .await
    }

    /// `plan_delete_backup` (12.4).
    pub async fn plan_delete_backup(
        &self,
        world: PlanWorld<'_>,
        history_id: HistoryId,
    ) -> Result<InstallPlan, AppError> {
        self.plan(world, PlanSpec::DeleteBackup { history_id })
            .await
    }

    /// `plan_remove` (12.7).
    pub async fn plan_remove(
        &self,
        world: PlanWorld<'_>,
        request: DeviceDriverRequest,
    ) -> Result<InstallPlan, AppError> {
        self.plan(
            world,
            PlanSpec::Remove {
                device: request.device,
                dry_run: request.dry_run,
            },
        )
        .await
    }

    /// `plan_reinstall` (12.7).
    pub async fn plan_reinstall(
        &self,
        world: PlanWorld<'_>,
        request: DeviceDriverRequest,
    ) -> Result<InstallPlan, AppError> {
        self.plan(
            world,
            PlanSpec::Reinstall {
                device: request.device,
                dry_run: request.dry_run,
            },
        )
        .await
    }

    /// `cancel_job`: stops the job before its next step; a running helper gets
    /// `ToHelper::Cancel` and stops before its next irreversible step.
    pub fn cancel_job(&self, job_id: &JobId) -> Result<(), AppError> {
        match &*lock(&self.running) {
            Some(r) if &r.job_id == job_id => {
                r.cancel.store(true, Ordering::SeqCst);
                tracing::info!(job_id = %job_id, "job cancellation requested");
                Ok(())
            }
            _ => Err(AppError::new(
                ErrorCode::NotFound,
                ts!(tr: "Bu kimlikle çalışan bir iş yok.", en: "No job with this ID is running."),
            )),
        }
    }

    fn claim(&self) -> Result<(SlotGuard<'_>, JobId, Arc<AtomicBool>), AppError> {
        let mut running = lock(&self.running);
        if running.is_some() {
            return Err(busy());
        }
        let job_id = JobId(uuid::Uuid::new_v4().to_string());
        let cancel = Arc::new(AtomicBool::new(false));
        *running = Some(Running {
            job_id: job_id.clone(),
            cancel: Arc::clone(&cancel),
        });
        Ok((SlotGuard(self), job_id, cancel))
    }

    fn take_plan(&self, id: &PlanId) -> Option<StoredPlan> {
        let mut plans = lock(&self.plans);
        let index = plans.iter().position(|p| &p.plan.id == id)?;
        Some(plans.remove(index))
    }

    /// `execute_plan` (7.3): checks the confirmation, builds the plan again and refuses
    /// with `PlanChanged` when its fingerprint differs, then runs the job. Errors before
    /// `Started` are returned; after it, every item ends with an outcome in the summary.
    pub async fn execute_plan(
        &self,
        world: PlanWorld<'_>,
        sources: &[Arc<dyn DriverSource>],
        confirmation: Confirmation,
        on_event: JobSink,
    ) -> Result<JobSummary, AppError> {
        let (_slot, job_id, cancel) = self.claim()?;
        let stored = {
            let plans = lock(&self.plans);
            plans
                .iter()
                .find(|p| p.plan.id == confirmation.plan_id)
                .map(|p| (p.plan.clone(), p.spec.clone()))
        };
        let Some((shown, spec)) = stored else {
            return Err(AppError::new(
                ErrorCode::NotFound,
                ts!(tr: "Bu plan artık yok. Yeniden plan oluşturun.", en: "This plan no longer exists. Create the plan again."),
            ));
        };
        plan::check_confirmation(&shown, &confirmation)?;
        self.take_plan(&shown.id);
        let changed = |detail: String| {
            AppError::new(
                ErrorCode::PlanChanged,
                ts!(tr: "Plan gösterildikten sonra değişti. Planı yeniden inceleyin.", en: "The plan changed after it was shown. Review the plan again."),
            )
            .with_detail(detail)
        };
        let (current, work) = self
            .build(world, &spec)
            .await
            .map_err(|e| changed(e.to_string()))?;
        if current.fingerprint != shown.fingerprint {
            return Err(changed(
                "the plan built now differs from the one confirmed".into(),
            ));
        }
        tracing::info!(
            plan_id = %shown.id,
            fingerprint = %shown.fingerprint,
            acknowledged = ?confirmation.acknowledged_risks,
            proceed_without_restore_point = confirmation.proceed_without_restore_point,
            "plan confirmed"
        );

        let job_dir = self.paths.work_dir.join(&job_id.0);
        let devices = world
            .snapshot
            .map(|(_, s)| s.devices.iter().map(|v| v.device.clone()).collect())
            .unwrap_or_default();
        let ctx = JobCtx {
            job_id: job_id.clone(),
            dry_run: shown.dry_run,
            job_dir: job_dir.clone(),
            cancel,
            emit: on_event,
            world,
            sources,
            acknowledged: confirmation.acknowledged_risks.clone(),
            proceed_without_restore_point: confirmation.proceed_without_restore_point,
            allow_attestation: world
                .snapshot
                .is_some_and(|(_, s)| s.system.policy.allow_attestation_signed),
            devices: Arc::new(devices),
        };
        (ctx.emit)(JobEvent::Started(JobStarted {
            job_id: job_id.clone(),
            dry_run: shown.dry_run,
        }));
        let span = tracing::info_span!("job.execute", job_id = %job_id, dry_run = shown.dry_run);
        let summary = self.run(&ctx, &shown, &work).instrument(span).await;
        let dir = job_dir.clone();
        let _ = blocking(move || {
            if dir.exists() {
                fs::remove_dir_all(&dir).map_err(internal)?;
            }
            Ok(())
        })
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "the job folder could not be removed"));
        tracing::info!(
            outcomes = ?summary.outcomes.iter().map(outcome_name).collect::<Vec<_>>(),
            reboot_required = summary.reboot_required,
            "job finished"
        );
        Ok(summary)
    }

    async fn run(&self, ctx: &JobCtx<'_>, shown: &InstallPlan, work: &[Work]) -> JobSummary {
        let mut outcomes: Vec<Option<ItemOutcome>> = vec![None; shown.items.len()];
        let done = |outcomes: &mut Vec<Option<ItemOutcome>>, index: usize, outcome: ItemOutcome| {
            (ctx.emit)(JobEvent::ItemDone(ItemDoneEvent {
                item: index as u32,
                candidate: shown.items[index].candidate_id.clone(),
                outcome: outcome.clone(),
            }));
            outcomes[index] = Some(outcome);
        };
        let mut orders: Vec<(u32, HelperItem)> = Vec::new();
        for (index, (item, w)) in shown.items.iter().zip(work).enumerate() {
            if ctx.cancelled() {
                done(&mut outcomes, index, ItemOutcome::Cancelled);
                continue;
            }
            let i = index as u32;
            match w {
                Work::Install { record, view } => {
                    let span = tracing::info_span!(
                        "job.item",
                        item = i,
                        candidate_id = %record.candidate.id,
                        device_id = %view.device.id.redacted(),
                    );
                    let mut check = CandidateCheck {
                        candidate: Some(record.candidate.id.clone()),
                        ..CandidateCheck::default()
                    };
                    let prepared = self
                        .prepare_install(ctx, i, item, record, view, &mut check)
                        .instrument(span)
                        .await;
                    self.apply(ctx, view, check);
                    match prepared {
                        Ok(Prepared::Order(order)) => orders.push((i, HelperItem::Install(*order))),
                        Ok(Prepared::DryRun(report)) => {
                            done(&mut outcomes, index, ItemOutcome::WouldInstall(report));
                        }
                        Err(outcome) => done(&mut outcomes, index, outcome),
                    }
                }
                Work::Rollback { entry } if !ctx.dry_run => orders.push((
                    i,
                    HelperItem::Rollback(RollbackOrder {
                        history_id: entry.id.clone(),
                        device: entry.device_id.clone(),
                        also_affected: item.also_affected.clone(),
                        acknowledged_risks: ctx.acknowledged.clone(),
                    }),
                )),
                Work::DeleteBackup { entry } if !ctx.dry_run => orders.push((
                    i,
                    HelperItem::DeleteBackup(DeleteBackupOrder {
                        history_id: entry.id.clone(),
                    }),
                )),
                Work::Remove(order) if !ctx.dry_run => orders.push((
                    i,
                    HelperItem::Remove(RemoveOrder {
                        acknowledged_risks: ctx.acknowledged.clone(),
                        ..order.clone()
                    }),
                )),
                Work::Reinstall(order) if !ctx.dry_run => orders.push((
                    i,
                    HelperItem::Reinstall(ReinstallOrder {
                        acknowledged_risks: ctx.acknowledged.clone(),
                        ..order.clone()
                    }),
                )),
                Work::Rollback { .. }
                | Work::DeleteBackup { .. }
                | Work::Remove(_)
                | Work::Reinstall(_) => done(
                    &mut outcomes,
                    index,
                    ItemOutcome::Skipped(ts!(tr: "Deneme hiçbir sürücüyü değiştirmez.", en: "A dry run changes no driver.").into()),
                ),
            }
        }

        let mut restore = (None, false);
        if !orders.is_empty() {
            if ctx.cancelled() {
                for (i, _) in &orders {
                    done(&mut outcomes, *i as usize, ItemOutcome::Cancelled);
                }
            } else {
                restore = self.run_helper(ctx, shown, orders, &mut outcomes).await;
            }
        }
        let outcomes: Vec<ItemOutcome> = outcomes
            .into_iter()
            .map(|o| o.unwrap_or(ItemOutcome::Cancelled))
            .collect();
        JobSummary {
            job_id: ctx.job_id.clone(),
            dry_run: ctx.dry_run,
            reboot_required: outcomes.iter().any(|o| {
                matches!(o, ItemOutcome::Installed(r) | ItemOutcome::RolledBack(r) if r.reboot_required)
            }),
            outcomes,
            restore_point_sequence: restore.0,
            restore_point_reused: restore.1,
        }
    }

    /// Puts what the item found into the stored candidate. Outside a dry run only the
    /// resolved package and a `WindowsUpdateOnly` finding are kept (7.3).
    fn apply(&self, ctx: &JobCtx<'_>, view: &DeviceView, mut check: CandidateCheck) {
        if !ctx.dry_run {
            check = CandidateCheck {
                candidate: check.candidate,
                package: check.package,
                install_method: check.install_method,
                ..CandidateCheck::default()
            };
        }
        let empty = CandidateCheck {
            candidate: check.candidate.clone(),
            ..CandidateCheck::default()
        };
        if check == empty {
            return;
        }
        if let Some((generation, _)) = ctx.world.snapshot
            && recheck::apply_check(ctx.world.search, generation, view, &check).is_some()
        {
            tracing::info!(verdict = ?check.verdict, "stored candidate updated");
        }
    }

    /// The package of a candidate that has none yet (9.2): a Windows Update result through
    /// the Catalog lookup, any other through its own source.
    // An item's outcome is its error: built once and moved straight into the summary.
    #[allow(clippy::result_large_err)]
    async fn resolve(
        &self,
        ctx: &JobCtx<'_>,
        record: &CandidateRecord,
        check: &mut CandidateCheck,
    ) -> Result<PackageRef, ItemOutcome> {
        let c = &record.candidate;
        if let Some(package) = &c.package {
            return Ok(package.clone());
        }
        let wanted = download_source(c.source);
        let source = ctx
            .sources
            .iter()
            .find(|s| s.descriptor().id == wanted)
            .ok_or_else(|| {
                ItemOutcome::Failed(
                    AppError::new(
                        ErrorCode::SourceUnavailable,
                        ts!(tr: "Bu sürücünün kaynağı kullanılamıyor.", en: "This driver's source is not available."),
                    )
                    .with_detail(format!("source {wanted:?}")),
                )
            })?;
        match source.resolve_package(&record.source_key).await {
            Ok(Some(package)) => {
                check.package = Some(package.clone());
                Ok(package)
            }
            Ok(None) if c.source == SourceId::WindowsUpdate => {
                check.install_method = Some(InstallMethod::WindowsUpdateOnly);
                Err(ItemOutcome::Skipped(windows_update_only().into()))
            }
            Ok(None) => Err(ItemOutcome::Failed(AppError::new(
                ErrorCode::SourceUnavailable,
                ts!(tr: "Kaynak bu sürücü için artık indirme sunmuyor.", en: "The source no longer offers a download for this driver."),
            ))),
            Err(e) => Err(outcome_for(AppError::from(e))),
        }
    }

    /// 11.1 to 11.2 step 5 for a download: free space, download with size and hash
    /// checks, container signature, extraction. Returns the INFs and the package SHA-256.
    // An item's outcome is its error: built once and moved straight into the summary.
    #[allow(clippy::result_large_err)]
    async fn fetch(
        &self,
        ctx: &JobCtx<'_>,
        index: u32,
        item_dir: &Path,
        record: &CandidateRecord,
        check: &mut CandidateCheck,
    ) -> Result<(Vec<PathBuf>, String), ItemOutcome> {
        let package = self.resolve(ctx, record, check).await?;
        if package.format != PackageFormat::Cab {
            return Err(ItemOutcome::Failed(
                AppError::new(
                    ErrorCode::NotSupported,
                    ts!(tr: "Bu sürüm yalnızca .cab dosyası olarak gelen sürücü paketlerini kurar.", en: "This version installs only driver packages that come as .cab files."),
                )
                .with_detail(format!("{:?}", package.format)),
            ));
        }
        let need = package
            .size_bytes
            .map_or(FREE_SPACE_UNKNOWN_SIZE, |s| s.saturating_mul(3))
            .saturating_add(FREE_SPACE_HEADROOM);
        let disk = Arc::clone(&self.deps.disk);
        let dir = item_dir.to_path_buf();
        match blocking(move || disk.available_bytes(&dir).map_err(AppError::from)).await {
            Ok(available) if available < need => {
                return Err(ItemOutcome::Failed(
                    AppError::new(
                        ErrorCode::Platform,
                        ts!(tr: "Bu sürücüyü indirmek için yeterli boş disk alanı yok.", en: "There is not enough free disk space to download this driver."),
                    )
                    .with_detail(format!("{available} bytes free, {need} needed")),
                ));
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "free space could not be read"),
        }

        let dest = item_dir.join(format!("package.{}", package.format.extension()));
        let emit = Arc::clone(&ctx.emit);
        let mut progress = move |p: dm_net::DownloadProgress| {
            emit(JobEvent::Progress(ProgressEvent {
                item: index,
                done_bytes: p.done_bytes,
                total_bytes: p.total_bytes,
            }));
        };
        let downloaded = self
            .deps
            .downloader
            .download(
                DownloadJob {
                    source: record.candidate.source,
                    package: &package,
                    dest: &dest,
                    cancel: Arc::clone(&ctx.cancel),
                },
                &mut progress,
            )
            .await
            .map_err(outcome_for)?;
        tracing::info!(bytes = downloaded.size, sha256 = %downloaded.sha256, "package downloaded");
        ctx.log(LogLevel::Info, {
            let (name, size, sha) = (&package.file_name, downloaded.size, &downloaded.sha256);
            t!(
                tr: "{name} indirildi ({size} bayt), SHA-256 {sha}.",
                en: "{name} downloaded ({size} bytes), SHA-256 {sha}.",
            )
        });

        ctx.stage(Some(index), JobStage::Verifying);
        let verifier = Arc::clone(&self.deps.verifier);
        let path = downloaded.path.clone();
        let signature = blocking(move || verifier.verify_file(&path).map_err(AppError::from))
            .await
            .map_err(outcome_for)?;
        if signature.kind == dm_core::signature::SignatureKind::Untrusted {
            return Err(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::SignatureUntrusted,
                    ts!(tr: "Paketin imzası güvenilir değil, bu yüzden engellendi.", en: "The package's signature is not trusted, so it was blocked."),
                )
                .with_detail(format!("signer {:?}", signature.signer)),
            ));
        }
        tracing::info!(kind = ?signature.kind, signer = ?signature.signer, "container signature checked");

        if ctx.cancelled() {
            return Err(ItemOutcome::Cancelled);
        }
        ctx.stage(Some(index), JobStage::Extracting);
        let root = item_dir.join("x");
        let cab = downloaded.path;
        let out = root.clone();
        let files = blocking(move || extract_cab(&cab, &out, &ExtractLimits::default()))
            .await
            .map_err(outcome_for)?;
        Ok((package::find_infs(&root, &files), downloaded.sha256))
    }

    /// 11.2 for one install item, up to the `InstallOrder` (or the dry-run report).
    // An item's outcome is its error: built once and moved straight into the summary.
    #[allow(clippy::result_large_err)]
    async fn prepare_install(
        &self,
        ctx: &JobCtx<'_>,
        index: u32,
        item: &PlanItem,
        record: &CandidateRecord,
        view: &DeviceView,
        check: &mut CandidateCheck,
    ) -> Result<Prepared, ItemOutcome> {
        let device = &view.device;
        let c = &record.candidate;
        let item_dir = ctx.job_dir.join(index.to_string());
        fs::create_dir_all(&item_dir).map_err(|e| ItemOutcome::Failed(internal(e)))?;
        ctx.stage(Some(index), JobStage::Downloading);

        let (infs, package_sha256) = if c.install_method == InstallMethod::LocalPackage {
            ctx.stage(Some(index), JobStage::Verifying);
            let verifier = Arc::clone(&self.deps.verifier);
            let source = local_inf_path(&record.source_key);
            let dest = item_dir.join("x");
            let allow = ctx.allow_attestation;
            let copied = blocking(move || {
                let inf = package::copy_local_package(verifier.as_ref(), &source, &dest, allow)?;
                let sha =
                    package::sha256_file(&inf).map_err(|e| package::invalid(e.to_string()))?;
                Ok((inf, sha))
            })
            .await
            .map_err(outcome_for)?;
            (vec![copied.0], copied.1)
        } else {
            self.fetch(ctx, index, &item_dir, record, check).await?
        };

        if ctx.cancelled() {
            return Err(ItemOutcome::Cancelled);
        }
        ctx.stage(Some(index), JobStage::VerifyingCatalog);
        let verifier = Arc::clone(&self.deps.verifier);
        let allow = ctx.allow_attestation;
        let verified: Vec<VerifiedInf> =
            blocking(move || package::verify_infs(verifier.as_ref(), &infs, allow))
                .await
                .map_err(outcome_for)?;

        ctx.stage(Some(index), JobStage::Ranking);
        let oracle = Arc::clone(&self.deps.oracle);
        let target = device.id.clone();
        let candidates = verified.clone();
        let ranked = blocking(move || package::rank_target(oracle.as_ref(), &target, &candidates))
            .await
            .map_err(outcome_for)?;
        let now = crate::now_rfc3339();
        let (chosen, found) = match ranked {
            TargetRank::NoMatch => {
                check.verdict = Some(Verdict::NotApplicable);
                check.not_applicable = Some(NotApplicableReason::NoMatch);
                check.reason = Some(checked_reason(Verdict::NotApplicable).into());
                check.checked_at = Some(now);
                return Err(ItemOutcome::Blocked(AppError::new(
                    ErrorCode::RankNotBetter,
                    ts!(tr: "Pakette bu cihaz için sürücü yok.", en: "The package has no driver for this device."),
                )));
            }
            TargetRank::Unsigned(found) => {
                check.verdict = Some(Verdict::LowerRank);
                check.rank = Some(found.rank);
                check.reason = Some(checked_reason(Verdict::LowerRank).into());
                check.checked_at = Some(now);
                return Err(ItemOutcome::Blocked(
                    AppError::new(
                        ErrorCode::SignatureUntrusted,
                        ts!(tr: "Windows bu paketi imzasız sayıyor, bu yüzden engellendi.", en: "Windows counts this package as unsigned, so it was blocked."),
                    )
                    .with_detail(format!("rank {:#010x}", found.rank.0)),
                ));
            }
            TargetRank::Match {
                index: chosen,
                found,
            } => (verified[chosen].clone(), found),
        };
        let signature = chosen.verification.catalog_signature.clone();
        let Some(verdict) = package::oracle_verdict(device, &found) else {
            return Err(ItemOutcome::Blocked(AppError::new(
                ErrorCode::RankNotBetter,
                ts!(tr: "Windows kurulu sürücünün sırasını bildirmedi, bu yüzden paket onunla karşılaştırılamıyor.", en: "Windows did not report the installed driver's rank, so the package cannot be compared with it."),
            )));
        };
        tracing::info!(rank = found.rank.0, verdict = ?verdict, "oracle ranked the package");
        check.verdict = Some(verdict);
        check.rank = Some(found.rank);
        check.signature = Some(signature.kind);
        check.reason = Some(checked_reason(verdict).into());
        check.checked_at = Some(now);
        if !verdict.is_offer() {
            return Err(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::RankNotBetter,
                    ts!(tr: "Windows kurulu sürücüyü tutar, bu yüzden bu bir güncelleme değil.", en: "Windows keeps the installed driver, so this is not an update."),
                )
                .with_detail(format!("{verdict:?}")),
            ));
        }

        let oracle = Arc::clone(&self.deps.oracle);
        let inf = chosen.verification.inf_path.clone();
        let target = device.id.clone();
        let devices = Arc::clone(&ctx.devices);
        let others =
            blocking(move || package::affected_devices(oracle.as_ref(), &inf, &target, &devices))
                .await
                .map_err(outcome_for)?;
        lock(&self.learned).insert(c.id.clone(), others.clone());
        if ctx.dry_run {
            return Ok(Prepared::DryRun(DryRunReport {
                devices: item.devices.clone(),
                also_affected: others,
                verdict,
                signature,
            }));
        }

        let unexpected: Vec<&DeviceId> = others
            .iter()
            .filter(|o| !item.also_affected.iter().any(|a| same_device(a, o)))
            .collect();
        if !unexpected.is_empty() {
            return Err(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::PlanChanged,
                    ts!(tr: "Paket, planda gösterilmeyen cihazları da değiştirir. Yeniden plan oluşturun.", en: "The package also changes devices the plan did not show. Create the plan again."),
                )
                .with_detail(format!("{} more device(s)", unexpected.len())),
            ));
        }
        // The risks of what the package really is and changes, by the helper's own rule
        // (`found_risks`, D21): each must have been acknowledged, or the helper would refuse
        // the item after the UAC prompt. A package found attestation-signed only now is one.
        let other_devices: Vec<&Device> = ctx
            .devices
            .iter()
            .filter(|d| others.iter().any(|o| same_device(o, &d.id)))
            .collect();
        let mut found = plan::device_risks(device, &other_devices);
        if signature.kind == dm_core::signature::SignatureKind::Attestation {
            found.push(RiskFlag::AttestationSigned);
        }
        let missing: Vec<RiskFlag> = found
            .into_iter()
            .filter(|r| !ctx.acknowledged.contains(r))
            .collect();
        if !missing.is_empty() {
            let message = if missing.contains(&RiskFlag::BootCritical) {
                ts!(tr: "Paket, Windows'un başlamak için gerektirdiği bir cihazı değiştirir. Yeniden plan oluşturun.", en: "The package changes a device Windows needs to start. Create the plan again.")
            } else {
                ts!(tr: "Paketin, planda gösterilmeyen riskleri var. Yeniden plan oluşturun.", en: "The package has risks the plan did not show. Create the plan again.")
            };
            return Err(ItemOutcome::Blocked(
                AppError::new(ErrorCode::PlanChanged, message).with_detail(format!("{missing:?}")),
            ));
        }

        let verification = chosen.verification.clone();
        let (source_dir, inf_rel, files) = blocking(move || package::file_digests(&verification))
            .await
            .map_err(outcome_for)?;
        let (Some(expected_version), Some(expected_date)) =
            (chosen.version.version, chosen.version.date)
        else {
            return Err(ItemOutcome::Blocked(package::invalid(
                "the INF's DriverVer is incomplete",
            )));
        };
        // The user confirmed the version the plan showed; a package whose DriverVer says
        // otherwise (the source now serves another build under the same ID) is not it. Dates
        // are not compared: a source's date (the Catalog's "last updated") can differ from
        // DriverVer for the same package.
        if item
            .to
            .version
            .as_ref()
            .is_some_and(|shown| *shown != expected_version)
        {
            return Err(ItemOutcome::Blocked(
                AppError::new(
                    ErrorCode::PlanChanged,
                    ts!(tr: "İndirilen paket, planda gösterilen sürüm değil. Yeniden plan oluşturun.", en: "The downloaded package is not the version the plan showed. Create the plan again."),
                )
                .with_detail(format!(
                    "plan {:?}, package {expected_version}",
                    item.to.version
                )),
            ));
        }
        ctx.log(LogLevel::Info, {
            let files = file_count(files.len());
            t!(
                tr: "{inf_rel} doğrulandı ({files}); Windows sıralaması: {verdict:?}.",
                en: "{inf_rel} verified ({files}); Windows ranking: {verdict:?}.",
            )
        });
        Ok(Prepared::Order(Box::new(InstallOrder {
            candidate_id: c.id.clone(),
            source_dir: source_dir.to_string_lossy().into_owned(),
            inf: inf_rel,
            files,
            devices: item.devices.clone(),
            also_affected: item.also_affected.clone(),
            acknowledged_risks: ctx.acknowledged.clone(),
            expected_version,
            expected_date,
            source: c.source,
            package_sha256,
        })))
    }

    /// Sends the orders to the helper and fills their outcomes. Returns the restore point.
    async fn run_helper(
        &self,
        ctx: &JobCtx<'_>,
        shown: &InstallPlan,
        orders: Vec<(u32, HelperItem)>,
        outcomes: &mut [Option<ItemOutcome>],
    ) -> (Option<i64>, bool) {
        let map: Vec<u32> = orders.iter().map(|(i, _)| *i).collect();
        let job = HelperJob {
            protocol: HELPER_PROTOCOL_VERSION,
            job_id: ctx.job_id.clone(),
            restore_point_description: restore_description(shown),
            language: dm_core::lang::current(),
            proceed_without_restore_point: ctx.proceed_without_restore_point,
            items: orders.into_iter().map(|(_, o)| o).collect(),
        };
        // `reported` holds the outcome of every item the helper already reported live
        // (`ItemDone`). The helper's final result is authoritative; when the session ends
        // without one (a broken pipe, a cancel, a crash), a reported item keeps the outcome
        // it was reported with, so the summary agrees with the events and the history.
        let finish = |outcomes: &mut [Option<ItemOutcome>],
                      reported: &HashMap<u32, ItemOutcome>,
                      results: Vec<ItemOutcome>,
                      final_result: bool| {
            for (h, &index) in map.iter().enumerate() {
                let fallback = || {
                    results.get(h).cloned().unwrap_or_else(|| {
                        ItemOutcome::Failed(AppError::new(
                            ErrorCode::HelperFailed,
                            ts!(tr: "Yardımcı program bu öğe için sonuç bildirmedi.", en: "The helper program reported no result for this item."),
                        ))
                    })
                };
                let outcome = match reported.get(&index) {
                    Some(live) if !final_result => live.clone(),
                    _ => fallback(),
                };
                if !reported.contains_key(&index) {
                    (ctx.emit)(JobEvent::ItemDone(ItemDoneEvent {
                        item: index,
                        candidate: shown.items[index as usize].candidate_id.clone(),
                        outcome: outcome.clone(),
                    }));
                }
                outcomes[index as usize] = Some(outcome);
            }
        };
        if let Err(e) = check_job_size(&job, MAX_MESSAGE_BYTES) {
            tracing::warn!(error = %e, "helper job too large");
            finish(
                outcomes,
                &HashMap::new(),
                vec![ItemOutcome::Failed(e); map.len()],
                false,
            );
            return (None, false);
        }

        ctx.stage(None, JobStage::AwaitingElevation);
        tracing::info!(items = map.len(), "elevation requested");
        let reported = Arc::new(Mutex::new(HashMap::new()));
        let launcher = Arc::clone(&self.deps.launcher);
        let emit = Arc::clone(&ctx.emit);
        let cancel = Arc::clone(&ctx.cancel);
        let seen = Arc::clone(&reported);
        let forward_map = map.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut forward = |event: JobEvent| {
                if let Some(event) = map_helper_event(event, &forward_map) {
                    if let JobEvent::ItemDone(d) = &event {
                        lock(&seen).insert(d.item, d.outcome.clone());
                    }
                    emit(event);
                }
            };
            launcher.run(&job, &mut forward, &cancel)
        })
        .await;
        let reported = lock(&reported).clone();
        match result {
            Ok(Ok(result)) => {
                tracing::info!(
                    restore_point = ?result.restore_point_sequence,
                    reused = result.restore_point_reused,
                    "helper finished"
                );
                finish(outcomes, &reported, result.outcomes, true);
                (result.restore_point_sequence, result.restore_point_reused)
            }
            Ok(Err(e)) => {
                let e = AppError::from(e);
                tracing::warn!(error = %e, "helper job failed");
                let outcome = if e.code == ErrorCode::Cancelled {
                    ItemOutcome::Cancelled
                } else {
                    outcome_for(e)
                };
                finish(outcomes, &reported, vec![outcome; map.len()], false);
                (None, false)
            }
            Err(join) => {
                let e = AppError::new(
                    ErrorCode::HelperFailed,
                    ts!(tr: "Yardımcı program beklenmedik şekilde durdu.", en: "The helper program stopped unexpectedly."),
                )
                .with_detail(join.to_string());
                finish(
                    outcomes,
                    &reported,
                    vec![ItemOutcome::Failed(e); map.len()],
                    false,
                );
                (None, false)
            }
        }
    }
}

/// The serialized `ToHelper::Job` message must fit `max` bytes (`MAX_MESSAGE_BYTES`),
/// checked before the helper is launched (CONTRACTS.md 17).
pub fn check_job_size(job: &HelperJob, max: usize) -> Result<(), AppError> {
    let size = serde_json::to_vec(&ToHelper::Job { job: job.clone() })
        .map(|v| v.len())
        .map_err(internal)?;
    if size > max {
        return Err(AppError::new(ErrorCode::InvalidInput, job_too_large())
            .with_detail(format!("{size} bytes, at most {max}")));
    }
    Ok(())
}

/// The helper's event with its item index turned into the plan's. The helper's own
/// `Started` is never forwarded, nor an event for an item it was not given.
fn map_helper_event(event: JobEvent, map: &[u32]) -> Option<JobEvent> {
    let plan_index = |h: u32| {
        let mapped = map.get(h as usize).copied();
        if mapped.is_none() {
            tracing::warn!(item = h, "the helper reported an item it was not given");
        }
        mapped
    };
    match event {
        JobEvent::Started(_) => None,
        JobEvent::Stage(StageEvent { item, stage }) => Some(JobEvent::Stage(StageEvent {
            item: match item {
                Some(h) => Some(plan_index(h)?),
                None => None,
            },
            stage,
        })),
        JobEvent::Progress(p) => Some(JobEvent::Progress(ProgressEvent {
            item: plan_index(p.item)?,
            ..p
        })),
        JobEvent::ItemDone(d) => Some(JobEvent::ItemDone(ItemDoneEvent {
            item: plan_index(d.item)?,
            ..d
        })),
        JobEvent::Log(l) => Some(JobEvent::Log(l)),
    }
}

/// The restore point's description, at most 255 characters (12.2).
fn restore_description(plan: &InstallPlan) -> String {
    let count = |kind| plan.items.iter().filter(|i| i.kind == kind).count();
    // These two are always a plan of their own, with one item.
    if count(PlanItemKind::Remove) > 0 {
        return ts!(tr: "Driver Manager: sürücü kaldırma", en: "Driver Manager: remove driver")
            .to_owned();
    }
    if count(PlanItemKind::Reinstall) > 0 {
        return ts!(tr: "Driver Manager: sürücüyü yeniden yükleme", en: "Driver Manager: reinstall driver")
            .to_owned();
    }
    let installs = count(PlanItemKind::Install);
    let rollbacks = count(PlanItemKind::Rollback);
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let (s, sa, sb) = (
        plural(installs.max(rollbacks)),
        plural(installs),
        plural(rollbacks),
    );
    let mut text = match (installs, rollbacks) {
        (0, 0) => ts!(tr: "Driver Manager: sürücü yedeği silme", en: "Driver Manager: delete driver backup").to_owned(),
        (n, 0) => t!(
            tr: "Driver Manager: {n} sürücü kurulumu",
            en: "Driver Manager: install {n} driver{s}",
        ),
        (0, n) => t!(
            tr: "Driver Manager: {n} sürücüyü geri alma",
            en: "Driver Manager: roll back {n} driver{s}",
        ),
        (a, b) => t!(
            tr: "Driver Manager: {a} sürücü kurulumu, {b} sürücüyü geri alma",
            en: "Driver Manager: install {a} driver{sa}, roll back {b} driver{sb}",
        ),
    };
    // Characters, not bytes: the text is not ASCII.
    if text.chars().count() > RESTORE_DESCRIPTION_MAX {
        text = text.chars().take(RESTORE_DESCRIPTION_MAX).collect();
    }
    text
}

fn outcome_name(o: &ItemOutcome) -> &'static str {
    match o {
        ItemOutcome::Installed(_) => "installed",
        ItemOutcome::RolledBack(_) => "rolledBack",
        ItemOutcome::WouldInstall(_) => "wouldInstall",
        ItemOutcome::Blocked(_) => "blocked",
        ItemOutcome::Failed(_) => "failed",
        ItemOutcome::Skipped(_) => "skipped",
        ItemOutcome::Cancelled => "cancelled",
    }
}

/// "3 files" / "3 dosya": a package's file count, worded for the current language.
fn file_count(count: usize) -> String {
    let s = if count == 1 { "" } else { "s" };
    t!(tr: "{count} dosya", en: "{count} file{s}")
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
