//! The search fan-out (ARCHITECTURE.md 7.2, 17; D31, D37).
//!
//! `SearchState::run` takes the devices of the current snapshot, applies the search
//! policy (no-driver-needed devices, the D37 skip list, the D31 policy for drivers that
//! ship with Windows), orders them by priority, and runs every enabled, applicable source
//! with its own `Budget` (one cancel flag for the whole search), at most
//! `SearchConfig::max_concurrent_sources` at once. Each source hands devices to a sink as
//! it finishes them; the pipeline looks up Windows Update drafts in the Microsoft Update
//! Catalog (9.2), judges the device again (`matching`) and streams a
//! `SearchEvent::DeviceUpdated` whenever the device's update changes.
//!
//! Events, in order: one `DeviceUpdated` per device in the search's scope at the start
//! ("not checked yet", or "left out"); then per source `SourceStarted`, its
//! `DeviceUpdated`s, and `SourceFinished` with the full report. A source that is turned
//! off but was asked for, or that does not apply or has no device to search, gets only a
//! `SourceFinished` with `SourceOutcome::Skipped`. `run` returns the `SearchSummary`.
//!
//! A source should stop itself when its budget says so. If it does not, the pipeline
//! stops waiting `SearchConfig::grace` after the deadline (or after cancel) and keeps what
//! it delivered.

use dm_core::ts;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use dm_core::{
    candidate::{InstallMethod, PackageRef},
    device::{Device, DeviceStatus, InboxKind},
    error::{AppError, ErrorCode, SourceError},
    ids::{CandidateId, DeviceId, SourceId},
    ipc::{
        DeviceDetail, DeviceUpdate, DeviceView, InventorySnapshot, SearchDepth, SearchEvent,
        SearchProgress, SearchRequest, SearchSummary, SourceOutcome, SourceReport,
    },
    platform::Budget,
    search::{CoverageState, SourceCoverage, StopReason},
    settings::Settings,
    source::{
        CandidateDraft, DeviceResult, DriverSource, FreshnessRecord, SearchOutcome, SearchSink,
        SourceDescriptor, SourceQuery,
    },
    system::SystemInfo,
};
use tokio::sync::{Semaphore, mpsc, watch};
use tracing::Instrument;

use crate::{
    inventory,
    matching::{self, CandidateRecord, DeviceOutcome, SourcedDraft, WuLookup},
    now_rfc3339,
    settings::ensure_search_allowed,
    status::has_missing_driver,
};

/// Budgets and limits of one search (ARCHITECTURE.md 17, D37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchConfig {
    /// Sources searching at once.
    pub max_concurrent_sources: usize,
    /// Network sources in a Quick check: 5 minutes by default.
    pub network_budget: Duration,
    /// Windows Update: a WUA search took 25-63 s on the development PC, and about 116 s
    /// right after an aborted one; the source retries transient errors itself inside this.
    pub windows_update_budget: Duration,
    /// Sources that read this PC only (`SourceId::is_local`): the Driver Store took 26 ms
    /// per device cold (median), 7-8 ms warm, at most about 0.8 s.
    pub local_budget: Duration,
    /// How long the pipeline waits for a source that ignores its budget or the cancel flag.
    pub grace: Duration,
    /// One Catalog lookup of a Windows Update draft (`resolve_package`, 9.2).
    pub resolve_timeout: Duration,
    /// The Microsoft Update Catalog in a Quick check: a short, general look. The Catalog
    /// answers slowly and is lenient (`CheckState::from_coverage`), so it never holds a
    /// search up.
    pub catalog_quick_budget: Duration,
    /// The Catalog in a Detailed check: longer, still limited.
    pub catalog_detailed_budget: Duration,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            max_concurrent_sources: 4,
            network_budget: Duration::from_secs(300),
            windows_update_budget: Duration::from_secs(300),
            local_budget: Duration::from_secs(60),
            grace: Duration::from_secs(5),
            resolve_timeout: Duration::from_secs(10),
            catalog_quick_budget: Duration::from_secs(30),
            catalog_detailed_budget: Duration::from_secs(120),
        }
    }
}

/// The deadline of a source without a time limit: far enough never to come, near enough
/// for `Instant` arithmetic.
const NO_LIMIT: Duration = Duration::from_secs(365 * 24 * 60 * 60);

impl SearchConfig {
    /// A source's time limit; `None` in a Detailed check, which waits until every source
    /// finishes or the user stops it. The Microsoft Update Catalog always has a short limit
    /// (`catalog_quick_budget`, `catalog_detailed_budget`). Single requests keep their own
    /// timeouts (dm-net).
    pub fn budget_for(&self, source: SourceId, depth: SearchDepth) -> Option<Duration> {
        if source == SourceId::MicrosoftUpdateCatalog {
            Some(if depth == SearchDepth::Detailed {
                self.catalog_detailed_budget
            } else {
                self.catalog_quick_budget
            })
        } else if depth == SearchDepth::Detailed {
            None
        } else if source == SourceId::WindowsUpdate {
            Some(self.windows_update_budget)
        } else if source.is_local() {
            Some(self.local_budget)
        } else {
            Some(self.network_budget)
        }
    }
}

/// The cancel flag of one search: the `AtomicBool` every source `Budget` shares, and a
/// `watch` channel so the pipeline's own waits wake at once (ARCHITECTURE.md 17).
#[derive(Debug, Clone)]
pub struct SearchCancel {
    flag: Arc<AtomicBool>,
    tx: Arc<watch::Sender<bool>>,
}

impl Default for SearchCancel {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchCancel {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
            tx: Arc::new(watch::channel(false).0),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Relaxed);
        self.tx.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// The flag the sources' budgets share.
    pub fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }

    /// Resolves once the search is cancelled.
    pub async fn cancelled(&self) {
        let mut rx = self.tx.subscribe();
        loop {
            if *rx.borrow_and_update() || self.is_cancelled() {
                return;
            }
            if rx.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }
}

/// Where `SearchEvent`s go; `src-tauri` wraps its `Channel<SearchEvent>` in one.
pub type EventSink = Arc<dyn Fn(SearchEvent) + Send + Sync>;

/// One `search_updates` call. Owned, so no lock is held while it runs.
pub struct SearchInput {
    /// The stored snapshot and its scan generation (results belong to one scan).
    pub snapshot: InventorySnapshot,
    pub generation: u64,
    pub settings: Settings,
    /// Every source the app has (the registry); disabled ones are left out here.
    pub sources: Vec<Arc<dyn DriverSource>>,
    pub request: SearchRequest,
    pub config: SearchConfig,
}

/// The ROOT and SWD software devices and HID devices that every search skips (D37, E0).
pub fn is_skipped(device: &Device) -> bool {
    let enumerator = device.id.0.split('\\').next().unwrap_or_default();
    ["ROOT", "SWD", "HID"]
        .iter()
        .any(|e| enumerator.eq_ignore_ascii_case(e))
}

pub use dm_core::device::{class_rank, often_updated};

/// Whether `source` searches `device` (D31 policy, 9.12): Windows Update covers every
/// device; the other network sources skip devices on Windows' generic class driver unless
/// they have a problem code or the user asked to search deeper or for a Detailed check,
/// and in a Quick check they ask only for devices in the often updated classes
/// (`often_updated`); the Driver Store (and
/// the other local copies) covers devices with no driver, a problem code, Basic Display or
/// a generic driver.
pub fn source_covers(source: SourceId, device: &Device, deeper: bool, depth: SearchDepth) -> bool {
    let inbox = device.driver.as_ref().and_then(|d| d.inbox);
    let problem = device.state.problem.is_some();
    if source == SourceId::WindowsUpdate {
        true
    } else if source.is_local() {
        device.driver.is_none()
            || problem
            || has_missing_driver(device)
            || matches!(inbox, Some(InboxKind::BasicDisplay | InboxKind::Generic))
    } else {
        // Detailed or deeper: every device. Quick: only the often updated classes, on a
        // driver of their own or with no working driver; other devices with a problem still
        // get Windows Update and the local sources, and the Detailed check.
        let needs_driver = problem || device.driver.is_none() || has_missing_driver(device);
        deeper
            || depth == SearchDepth::Detailed
            || (often_updated(device) && (needs_driver || inbox != Some(InboxKind::Generic)))
    }
}

/// Device priority (ARCHITECTURE.md 17, D37): network adapters without a driver, then
/// problem codes, then missing drivers and Basic Display, then generic drivers, then the
/// rest; within a group the often updated classes first (`class_rank`: graphics, audio,
/// network, Bluetooth, ...), then the oldest driver dates. Stable within a group.
pub fn priority_order(devices: &mut [Device]) {
    let group = |d: &Device| {
        let missing = has_missing_driver(d);
        let net = d
            .class_name
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("Net"));
        let problem = d.state.problem.is_some_and(|p| !p.is_disabled());
        if net && missing {
            0
        } else if problem {
            1
        } else if missing {
            2
        } else if d.driver.as_ref().and_then(|x| x.inbox) == Some(InboxKind::Generic) {
            3
        } else {
            4
        }
    };
    devices.sort_by(|a, b| {
        let rank = |d: &Device| class_rank(d).unwrap_or(u8::MAX);
        group(a)
            .cmp(&group(b))
            .then_with(|| rank(a).cmp(&rank(b)))
            .then_with(|| {
                let date = |d: &Device| d.driver.as_ref().and_then(|x| x.date);
                date(a).cmp(&date(b))
            })
    });
}

/// Device instance IDs compare case-insensitively.
fn key(id: &DeviceId) -> String {
    id.0.to_ascii_uppercase()
}

/// What one device's outcome was judged from: each source's coverage and drafts. A
/// search that asks only some sources keeps the others' from here.
#[derive(Debug, Clone, Default)]
struct Inputs {
    coverage: BTreeMap<SourceId, SourceCoverage>,
    drafts: BTreeMap<SourceId, Vec<SourcedDraft>>,
}

/// The stored results of the latest searches for one scan.
#[derive(Debug, Default)]
struct Stored {
    generation: u64,
    devices: HashMap<String, DeviceOutcome>,
    inputs: HashMap<String, Inputs>,
    /// Candidate ID to device key.
    candidates: HashMap<CandidateId, String>,
}

impl Stored {
    fn put(&mut self, outcome: DeviceOutcome, inputs: Inputs) {
        let device = key(&outcome.update.device_id);
        self.inputs.insert(device.clone(), inputs);
        if let Some(old) = self.devices.get(&device) {
            for c in &old.candidates {
                self.candidates.remove(&c.candidate.id);
            }
        }
        for c in &outcome.candidates {
            self.candidates
                .insert(c.candidate.id.clone(), device.clone());
        }
        self.devices.insert(device, outcome);
    }
}

/// The search half of the backend state: the results of the latest searches (for
/// `get_device_detail` and, in Phase 4, `plan_install`), the running search's cancel
/// handle, and the sources' freshness records (D39).
#[derive(Default)]
pub struct SearchState {
    results: RwLock<Stored>,
    running: Mutex<Option<SearchCancel>>,
    freshness: Mutex<HashMap<SourceId, FreshnessRecord>>,
}

/// Clears the running slot however `run` ends, also when its future is dropped.
struct RunningGuard<'a>(&'a SearchState);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        *self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl SearchState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts from freshness records saved by an earlier run (`persist::load_freshness`).
    pub fn with_freshness(records: Vec<FreshnessRecord>) -> Self {
        let state = Self::default();
        *state
            .freshness
            .lock()
            .unwrap_or_else(PoisonError::into_inner) =
            records.into_iter().map(|r| (r.source, r)).collect();
        state
    }

    /// The newest freshness record per source, for `persist::save_freshness`.
    pub fn freshness_records(&self) -> Vec<FreshnessRecord> {
        let map = self
            .freshness
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut records: Vec<FreshnessRecord> = map.values().cloned().collect();
        records.sort_by_key(|r| r.source);
        records
    }

    /// Cancels the running search, if any. Sources stop at their next budget check and
    /// keep what they delivered; `run` still returns its summary.
    pub fn cancel(&self) -> bool {
        match &*self.running.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(cancel) => {
                cancel.cancel();
                tracing::info!("search cancelled");
                true
            }
            None => false,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// The device as the list shows it, with the results of the latest search for this
    /// scan: status, check state, no-driver reason and best candidate.
    pub fn view(&self, generation: u64, mut view: DeviceView) -> DeviceView {
        let stored = self.results.read().unwrap_or_else(PoisonError::into_inner);
        if stored.generation == generation
            && let Some(outcome) = stored.devices.get(&key(&view.device.id))
        {
            let u = &outcome.update;
            view.status = u.status;
            view.check = u.check;
            view.no_driver_reason = u.no_driver_reason;
            view.best_candidate = u.best_candidate.clone();
            view.best_candidate_installable = u.best_candidate_installable;
        }
        view
    }

    /// `get_device_detail`: the device from the snapshot of scan `generation`, with the
    /// candidates, coverage and no-driver explanation of the latest search that covered it
    /// (empty before any). `NotFound` without a snapshot or for a device not in it.
    pub fn device_detail(
        &self,
        snapshot: Option<(u64, &InventorySnapshot)>,
        id: &DeviceId,
    ) -> Result<DeviceDetail, AppError> {
        let mut detail = inventory::device_detail(snapshot.map(|(_, s)| s), id)?;
        let Some((generation, _)) = snapshot else {
            return Ok(detail);
        };
        detail.view = self.view(generation, detail.view);
        let stored = self.results.read().unwrap_or_else(PoisonError::into_inner);
        if stored.generation == generation
            && let Some(outcome) = stored.devices.get(&key(id))
        {
            detail.candidates = outcome
                .candidates
                .iter()
                .map(|c| c.candidate.clone())
                .collect();
            detail.coverage = outcome.coverage.clone();
            detail.no_driver = outcome.no_driver.clone();
        }
        Ok(detail)
    }

    /// The backend record of a candidate of the latest search for scan `generation`
    /// (Phase 4 `plan_install` resolves `CandidateId`s here).
    pub fn candidate(&self, generation: u64, id: &CandidateId) -> Option<CandidateRecord> {
        let stored = self.results.read().unwrap_or_else(PoisonError::into_inner);
        if stored.generation != generation {
            return None;
        }
        let device = stored.candidates.get(id)?;
        stored
            .devices
            .get(device)?
            .candidates
            .iter()
            .find(|c| &c.candidate.id == id)
            .cloned()
    }

    /// Phase 4 (`recheck`): changes the stored outcome of one device of the latest search
    /// for scan `generation`, for example after a dry run checked one of its candidates,
    /// and returns the device's update as `change` left it. `change` must keep the
    /// candidate IDs. `None` when the stored results belong to another scan or do not
    /// cover the device.
    pub fn update_outcome(
        &self,
        generation: u64,
        device: &DeviceId,
        change: impl FnOnce(&mut DeviceOutcome),
    ) -> Option<DeviceUpdate> {
        let mut stored = self.results.write().unwrap_or_else(PoisonError::into_inner);
        if stored.generation != generation {
            return None;
        }
        let outcome = stored.devices.get_mut(&key(device))?;
        change(outcome);
        Some(outcome.update.clone())
    }

    /// Moves the stored results from scan `from` to the newer scan `to`, so a rescan (the
    /// UI rescans after every install or rollback) keeps the search results of devices it
    /// did not change. A device keeps its results only if it is in both snapshots with the
    /// same installed driver; the verdicts of its candidates compare against that driver,
    /// so a device whose driver changed drops them and shows "not checked yet" until the
    /// next search. Nothing happens when the stored results belong to another scan.
    pub fn carry_over(
        &self,
        from: (u64, &InventorySnapshot),
        to: (u64, &InventorySnapshot),
    ) -> usize {
        let (from_generation, old) = from;
        let (to_generation, new) = to;
        let mut stored = self.results.write().unwrap_or_else(PoisonError::into_inner);
        if stored.generation != from_generation || to_generation <= from_generation {
            return 0;
        }
        let drivers =
            |s: &InventorySnapshot| -> HashMap<String, Option<dm_core::device::InstalledDriver>> {
                s.devices
                    .iter()
                    .map(|v| (key(&v.device.id), v.device.driver.clone()))
                    .collect()
            };
        let (before, after) = (drivers(old), drivers(new));
        let previous = std::mem::take(&mut *stored);
        *stored = Stored {
            generation: to_generation,
            ..Stored::default()
        };
        let mut kept = 0;
        let mut inputs = previous.inputs;
        for (device, outcome) in previous.devices {
            if before
                .get(&device)
                .is_some_and(|d| after.get(&device) == Some(d))
            {
                stored.put(outcome, inputs.remove(&device).unwrap_or_default());
                kept += 1;
            }
        }
        tracing::debug!(
            from = from_generation,
            to = to_generation,
            kept,
            "search results carried over to the new scan"
        );
        kept
    }

    /// Drops every stored result but keeps the scan generation, so devices read as not
    /// searched. Used when the language changes: the stored reasons and notes are text in
    /// the old language.
    pub fn forget_results(&self) {
        let mut stored = self.results.write().unwrap_or_else(PoisonError::into_inner);
        *stored = Stored {
            generation: stored.generation,
            ..Stored::default()
        };
    }

    fn store(&self, generation: u64, outcome: DeviceOutcome, inputs: Inputs) {
        let mut stored = self.results.write().unwrap_or_else(PoisonError::into_inner);
        if generation < stored.generation {
            // A search of an older scan finished after a rescan: its verdicts compare
            // against drivers that may have changed since, so they are dropped.
            return;
        }
        if generation > stored.generation {
            *stored = Stored {
                generation,
                ..Stored::default()
            };
        }
        stored.put(outcome, inputs);
    }

    /// A search that asks only some sources (`SearchRequest::sources`) keeps what the
    /// other sources found for each device in scope, so the device is judged on all of it.
    fn keep_other_sources(&self, scope: &mut [DeviceRun], asked: &[SourceId], generation: u64) {
        let stored = self.results.read().unwrap_or_else(PoisonError::into_inner);
        if stored.generation != generation {
            return;
        }
        for run in scope {
            let Some(inputs) = stored.inputs.get(&key(&run.device.id)) else {
                continue;
            };
            for (source, coverage) in &inputs.coverage {
                if asked.contains(source) || run.coverage.contains_key(source) {
                    continue;
                }
                run.coverage.insert(*source, coverage.clone());
                if let Some(drafts) = inputs.drafts.get(source) {
                    run.drafts.insert(*source, drafts.clone());
                }
            }
        }
    }

    /// `search_updates`. Fails with `InvalidInput` until the privacy notice is accepted
    /// (D14), `Busy` while another search runs, and `NotFound` for a requested device that
    /// is not in the snapshot. Streams `SearchEvent`s to `on_event` and returns the
    /// summary. The results replace those of earlier searches for the devices in scope.
    pub async fn run(
        &self,
        input: SearchInput,
        on_event: EventSink,
    ) -> Result<SearchSummary, AppError> {
        ensure_search_allowed(&input.settings)?;
        let cancel = SearchCancel::new();
        {
            let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            if running.is_some() {
                return Err(AppError::new(
                    ErrorCode::Busy,
                    ts!(tr: "Zaten bir arama çalışıyor.", en: "A search is already running."),
                ));
            }
            *running = Some(cancel.clone());
        }
        let _guard = RunningGuard(self);
        let mut plan = Plan::new(&input)?;
        if let Some(asked) = &input.request.sources {
            self.keep_other_sources(&mut plan.scope, asked, input.generation);
        }
        let started = Instant::now();
        tracing::info!(
            devices = plan.scope.len(),
            sources = plan.runs.len(),
            deeper = input.request.search_deeper,
            depth = ?input.request.depth,
            "search started"
        );
        let summary = self.execute(input, plan, cancel, on_event).await;
        tracing::info!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            "search finished"
        );
        Ok(summary)
    }

    async fn execute(
        &self,
        input: SearchInput,
        plan: Plan,
        cancel: SearchCancel,
        on_event: EventSink,
    ) -> SearchSummary {
        let SearchInput {
            snapshot,
            generation,
            config,
            request,
            ..
        } = input;
        let system = snapshot.system;
        let mut aggregator = Aggregator {
            state: self,
            generation,
            system: system.clone(),
            devices: plan.scope,
            on_event: Arc::clone(&on_event),
            reports: plan.skipped,
            sources: HashMap::new(),
            freshness: self
                .freshness
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        };
        aggregator.start();

        let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
        let semaphore = Arc::new(Semaphore::new(config.max_concurrent_sources.max(1)));
        let mut tasks = tokio::task::JoinSet::new();
        for run in plan.runs {
            let descriptor = run.source.descriptor();
            aggregator.sources.insert(
                descriptor.id,
                SourceRun {
                    planned: run.devices.iter().map(|d| key(&d.id)).collect(),
                    delivered: HashSet::new(),
                    started: false,
                    finished: false,
                },
            );
            let task = SourceTask {
                source: run.source,
                catalog: plan.catalog.clone(),
                system: system.clone(),
                devices: run.devices,
                deeper: request.search_deeper,
                budget: config.budget_for(descriptor.id, request.depth),
                grace: config.grace,
                resolve_timeout: config.resolve_timeout,
                cancel: cancel.clone(),
                semaphore: Arc::clone(&semaphore),
                tx: tx.clone(),
            };
            let span = tracing::info_span!("source.search", source = ?descriptor.id);
            tasks.spawn(task.run().instrument(span));
        }
        drop(tx);
        // Every source is planned now: 0 of the total.
        aggregator.progress();

        while let Some(msg) = rx.recv().await {
            aggregator.handle(msg);
        }
        while let Some(joined) = tasks.join_next().await {
            if let Err(e) = joined {
                tracing::error!(error = %e, "source task stopped unexpectedly");
            }
        }
        aggregator.finish_unreported();

        // Keep the newest freshness record per source.
        {
            let mut freshness = self
                .freshness
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for (source, record) in aggregator.new_freshness() {
                freshness.insert(source, record);
            }
        }
        aggregator.summary()
    }
}

/// One source's share of the search.
struct PlannedRun {
    source: Arc<dyn DriverSource>,
    devices: Vec<Device>,
}

/// What `run` decided before any source starts.
struct Plan {
    /// Devices in the search's scope, in priority order, with their planned sources.
    scope: Vec<DeviceRun>,
    runs: Vec<PlannedRun>,
    /// Reports of sources that were asked for or are on but do not run.
    skipped: Vec<SourceReport>,
    /// The Microsoft Update Catalog source when it is on (9.2 lookup of WUA drafts).
    catalog: Option<Arc<dyn DriverSource>>,
}

impl Plan {
    fn new(input: &SearchInput) -> Result<Self, AppError> {
        let snapshot = &input.snapshot;
        let request = &input.request;
        // The devices asked for.
        let views: Vec<&DeviceView> = match &request.devices {
            None => snapshot.devices.iter().collect(),
            Some(ids) if ids.is_empty() => {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    ts!(tr: "Aramak için en az bir cihaz seçin.", en: "Choose at least one device to search for."),
                ));
            }
            Some(ids) => {
                let mut chosen = Vec::new();
                let mut seen = HashSet::new();
                for id in ids {
                    let view = snapshot
                        .devices
                        .iter()
                        .find(|v| v.device.id.0.eq_ignore_ascii_case(&id.0))
                        .ok_or_else(|| {
                            AppError::new(
                                ErrorCode::NotFound,
                                ts!(tr: "Bu cihaz şu anki taramada yok. Yeniden tarayın.", en: "This device is not in the current scan. Scan again."),
                            )
                            .with_detail(format!("device {}", id.redacted()))
                        })?;
                    if seen.insert(key(&view.device.id)) {
                        chosen.push(view);
                    }
                }
                chosen
            }
        };

        // The sources that run, and reports for those that do not.
        let registered: HashMap<SourceId, &Arc<dyn DriverSource>> = input
            .sources
            .iter()
            .map(|s| (s.descriptor().id, s))
            .collect();
        let settings = &input.settings;
        let system = &snapshot.system;
        let mut skipped = Vec::new();
        let mut candidates: Vec<Arc<dyn DriverSource>> = Vec::new();
        let wanted: Vec<SourceId> = match &request.sources {
            Some(list) => SourceId::ALL
                .into_iter()
                .filter(|id| list.contains(id))
                .collect(),
            None => SourceId::ALL
                .into_iter()
                .filter(|id| registered.contains_key(id) && settings.is_enabled(*id))
                .collect(),
        };
        for id in wanted {
            let why = match registered.get(&id) {
                None => Some(
                    ts!(tr: "Bu kaynak uygulamanın bu sürümünde yok.", en: "This version of the app does not have this source."),
                ),
                Some(_) if !settings.is_enabled(id) => {
                    Some(ts!(tr: "Ayarlar'da kapalı.", en: "Turned off in Settings."))
                }
                Some(source) if !source.applies_to(system) => Some(
                    ts!(tr: "Bu kaynak bu bilgisayar için geçerli değil.", en: "This source does not apply to this PC."),
                ),
                Some(source) => {
                    candidates.push(Arc::clone(source));
                    None
                }
            };
            if let Some(why) = why {
                skipped.push(skipped_report(id, why));
            }
        }
        let catalog = registered
            .get(&SourceId::MicrosoftUpdateCatalog)
            .filter(|c| {
                settings.is_enabled(SourceId::MicrosoftUpdateCatalog) && c.applies_to(system)
            })
            .map(|c| Arc::clone(c));

        // The search policy per device, in priority order.
        let mut ordered: Vec<Device> = views.iter().map(|v| v.device.clone()).collect();
        priority_order(&mut ordered);
        let status_of: HashMap<String, DeviceStatus> = views
            .iter()
            .map(|v| (key(&v.device.id), v.status))
            .collect();
        let deeper = request.search_deeper;
        let depth = request.depth;
        let mut scope = Vec::new();
        for device in ordered {
            let status_before = status_of[&key(&device.id)];
            let left_out = status_before == DeviceStatus::NoDriverNeeded || is_skipped(&device);
            let planned: Vec<SourceId> = if left_out {
                Vec::new()
            } else {
                candidates
                    .iter()
                    .map(|s| s.descriptor().id)
                    .filter(|id| source_covers(*id, &device, deeper, depth))
                    .collect()
            };
            scope.push(DeviceRun {
                device,
                status_before,
                coverage: planned
                    .iter()
                    .map(|id| (*id, matching::not_reached(*id)))
                    .collect(),
                drafts: BTreeMap::new(),
                last: None,
            });
        }

        let mut runs = Vec::new();
        for source in candidates {
            let id = source.descriptor().id;
            let devices: Vec<Device> = scope
                .iter()
                .filter(|d| d.coverage.contains_key(&id))
                .map(|d| d.device.clone())
                .collect();
            if devices.is_empty() {
                skipped.push(skipped_report(
                    id,
                    ts!(tr: "Bu aramadaki hiçbir cihaz bu kaynağa gerek duymuyor.", en: "No device in this search needs this source."),
                ));
            } else {
                runs.push(PlannedRun { source, devices });
            }
        }
        Ok(Self {
            scope,
            runs,
            skipped,
            catalog,
        })
    }
}

fn skipped_report(source: SourceId, why: &str) -> SourceReport {
    let now = now_rfc3339();
    SourceReport {
        source,
        outcome: SourceOutcome::Skipped(why.to_owned()),
        candidates: 0,
        elapsed_ms: 0,
        started_at: now.clone(),
        finished_at: now,
        stopped: None,
        devices_planned: 0,
        devices_complete: 0,
        devices_partial: 0,
        devices_failed: 0,
        devices_not_reached: 0,
        devices_too_many_results: 0,
        results: 0,
        queries: Vec::new(),
        data_as_of: None,
        metadata_went_back: false,
    }
}

/// How a source's search ended.
enum SourceEnd {
    Done(SearchOutcome),
    Failed(SourceError),
    /// The pipeline stopped waiting: the source ignored its budget or the cancel flag.
    HardStop(StopReason),
}

/// From the source tasks to the aggregator, in order per source.
enum Msg {
    Started(SourceId),
    Device {
        source: SourceId,
        device_id: DeviceId,
        drafts: Vec<SourcedDraft>,
        coverage: SourceCoverage,
    },
    Finished {
        source: SourceId,
        end: SourceEnd,
        started_at: String,
        elapsed_ms: u64,
    },
}

/// The sink a source writes to: it only forwards, so the source never waits on the
/// pipeline.
struct ForwardSink(mpsc::UnboundedSender<DeviceResult>);

impl SearchSink for ForwardSink {
    fn device_done(&mut self, result: DeviceResult) {
        let _ = self.0.send(result);
    }
}

struct SourceTask {
    source: Arc<dyn DriverSource>,
    catalog: Option<Arc<dyn DriverSource>>,
    system: SystemInfo,
    devices: Vec<Device>,
    deeper: bool,
    /// `None`: no time limit (a Detailed check).
    budget: Option<Duration>,
    grace: Duration,
    resolve_timeout: Duration,
    cancel: SearchCancel,
    semaphore: Arc<Semaphore>,
    tx: mpsc::UnboundedSender<Msg>,
}

impl SourceTask {
    async fn run(self) {
        let descriptor = self.source.descriptor();
        let Ok(_permit) = Arc::clone(&self.semaphore).acquire_owned().await else {
            return;
        };
        let _ = self.tx.send(Msg::Started(descriptor.id));
        let started = Instant::now();
        let started_at = now_rfc3339();
        let budget = Budget::new(
            self.cancel.flag(),
            started + self.budget.unwrap_or(NO_LIMIT),
        );

        let (results_tx, mut results_rx) = mpsc::unbounded_channel::<DeviceResult>();
        let search = async {
            let mut sink = ForwardSink(results_tx);
            let query = SourceQuery {
                system: &self.system,
                devices: &self.devices,
                deeper: self.deeper,
                budget: &budget,
            };
            self.source.search(query, &mut sink).await
        };
        let guarded = async {
            tokio::select! {
                result = search => match result {
                    Ok(outcome) => SourceEnd::Done(outcome),
                    Err(e) => SourceEnd::Failed(e),
                },
                reason = hard_stop(&self.cancel, self.budget, self.grace) => SourceEnd::HardStop(reason),
            }
        };
        let forward = async {
            let mut lookups: HashMap<String, Option<WuLookupResult>> = HashMap::new();
            while let Some(result) = results_rx.recv().await {
                let drafts = self
                    .resolve_drafts(descriptor, result.drafts, &mut lookups)
                    .await;
                let _ = self.tx.send(Msg::Device {
                    source: descriptor.id,
                    device_id: result.device_id,
                    drafts,
                    coverage: SourceCoverage {
                        too_many_results: false,
                        source: descriptor.id,
                        ..result.coverage
                    },
                });
            }
        };
        let (end, ()) = tokio::join!(guarded, forward);
        let _ = self.tx.send(Msg::Finished {
            source: descriptor.id,
            end,
            started_at,
            elapsed_ms: started.elapsed().as_millis() as u64,
        });
    }

    /// 9.2: each Windows Update draft without a package is looked up in the Microsoft
    /// Update Catalog by its update ID while that source is on. Drafts that screening will
    /// turn down anyway are not looked up.
    async fn resolve_drafts(
        &self,
        descriptor: SourceDescriptor,
        drafts: Vec<CandidateDraft>,
        lookups: &mut HashMap<String, Option<WuLookupResult>>,
    ) -> Vec<SourcedDraft> {
        let mut out = Vec::with_capacity(drafts.len());
        for mut draft in drafts {
            let eligible = descriptor.id == SourceId::WindowsUpdate
                && draft.package.is_none()
                && draft.install_method == InstallMethod::InfPackage
                && draft.screened_out.is_none()
                && !draft
                    .inf_class
                    .as_deref()
                    .is_some_and(matching::is_excluded_class);
            let lookup = if !eligible {
                None
            } else if let Some(catalog) = &self.catalog {
                let entry = match lookups.get(&draft.source_key) {
                    Some(known) => known.clone(),
                    None => {
                        let found = self.resolve_one(catalog.as_ref(), &draft.source_key).await;
                        lookups.insert(draft.source_key.clone(), found.clone());
                        found
                    }
                };
                Some(match entry {
                    Some(WuLookupResult::Package(package)) => {
                        draft.package = Some(package);
                        WuLookup::Resolved
                    }
                    Some(WuLookupResult::NoPublicEntry) => {
                        draft.install_method = InstallMethod::WindowsUpdateOnly;
                        WuLookup::NoPublicEntry
                    }
                    None => WuLookup::Failed,
                })
            } else {
                draft.install_method = InstallMethod::WindowsUpdateOnly;
                Some(WuLookup::CatalogOff)
            };
            out.push(SourcedDraft {
                source: descriptor,
                draft,
                lookup,
            });
        }
        out
    }

    /// `None` when the lookup failed, timed out or the search was cancelled: the draft
    /// keeps `InfPackage` and a job resolves it again (Phase 4).
    async fn resolve_one(
        &self,
        catalog: &dyn DriverSource,
        update_id: &str,
    ) -> Option<WuLookupResult> {
        if self.cancel.is_cancelled() {
            return None;
        }
        let lookup = tokio::time::timeout(self.resolve_timeout, catalog.resolve_package(update_id));
        tokio::select! {
            result = lookup => match result {
                Ok(Ok(Some(package))) => Some(WuLookupResult::Package(package)),
                Ok(Ok(None)) => Some(WuLookupResult::NoPublicEntry),
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "Catalog lookup of a Windows Update result failed");
                    None
                }
                Err(_) => {
                    tracing::warn!("Catalog lookup of a Windows Update result timed out");
                    None
                }
            },
            () = self.cancel.cancelled() => None,
        }
    }
}

#[derive(Debug, Clone)]
enum WuLookupResult {
    Package(PackageRef),
    NoPublicEntry,
}

async fn hard_stop(cancel: &SearchCancel, budget: Option<Duration>, grace: Duration) -> StopReason {
    let out_of_time = async {
        match budget {
            Some(budget) => tokio::time::sleep(budget + grace).await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        () = out_of_time => StopReason::OutOfTime,
        () = async {
            cancel.cancelled().await;
            tokio::time::sleep(grace).await;
        } => StopReason::Cancelled,
    }
}

/// One device during the search.
struct DeviceRun {
    device: Device,
    status_before: DeviceStatus,
    /// Planned sources and how far each got.
    coverage: BTreeMap<SourceId, SourceCoverage>,
    /// The latest drafts per source.
    drafts: BTreeMap<SourceId, Vec<SourcedDraft>>,
    /// The update last sent.
    last: Option<DeviceUpdate>,
}

struct SourceRun {
    planned: Vec<String>,
    delivered: HashSet<String>,
    started: bool,
    finished: bool,
}

/// Collects source results, judges devices and sends events. Runs on the task that
/// called `run`, so events leave in the order they are handled.
struct Aggregator<'a> {
    state: &'a SearchState,
    generation: u64,
    system: SystemInfo,
    devices: Vec<DeviceRun>,
    on_event: EventSink,
    reports: Vec<SourceReport>,
    sources: HashMap<SourceId, SourceRun>,
    freshness: HashMap<SourceId, FreshnessRecord>,
}

impl Aggregator<'_> {
    fn emit(&self, event: SearchEvent) {
        (self.on_event)(event);
    }

    /// Sends how many device lookups of the search are done, out of all planned: a
    /// finished source counts every device it was planned for.
    fn progress(&self) {
        let (mut done, mut total) = (0usize, 0usize);
        for run in self.sources.values() {
            total += run.planned.len();
            done += if run.finished {
                run.planned.len()
            } else {
                run.delivered.len().min(run.planned.len())
            };
        }
        self.emit(SearchEvent::Progress(SearchProgress {
            done: u32::try_from(done).unwrap_or(u32::MAX),
            total: u32::try_from(total).unwrap_or(u32::MAX),
        }));
    }

    fn device_index(&self, id: &DeviceId) -> Option<usize> {
        let k = key(id);
        self.devices.iter().position(|d| key(&d.device.id) == k)
    }

    /// Judges device `index` again, stores the outcome, and sends `DeviceUpdated` when the
    /// update changed.
    fn refresh(&mut self, index: usize) {
        let run = &self.devices[index];
        let drafts: Vec<SourcedDraft> = run.drafts.values().flatten().cloned().collect();
        let outcome = matching::evaluate_device(
            &run.device,
            run.status_before,
            &self.system,
            &drafts,
            run.coverage.values().cloned().collect(),
        );
        let update = outcome.update.clone();
        let inputs = Inputs {
            coverage: run.coverage.clone(),
            drafts: run.drafts.clone(),
        };
        self.state.store(self.generation, outcome, inputs);
        if self.devices[index].last.as_ref() != Some(&update) {
            self.devices[index].last = Some(update.clone());
            self.emit(SearchEvent::DeviceUpdated(update));
        }
    }

    /// The first update for every device in scope: "not checked yet" or "left out".
    fn start(&mut self) {
        for index in 0..self.devices.len() {
            self.refresh(index);
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Started(source) => {
                if let Some(run) = self.sources.get_mut(&source) {
                    run.started = true;
                }
                self.emit(SearchEvent::SourceStarted(source));
            }
            Msg::Device {
                source,
                device_id,
                drafts,
                coverage,
            } => self.device_done(source, &device_id, drafts, coverage),
            Msg::Finished {
                source,
                end,
                started_at,
                elapsed_ms,
            } => self.source_finished(source, end, started_at, elapsed_ms),
        }
    }

    fn device_done(
        &mut self,
        source: SourceId,
        device_id: &DeviceId,
        drafts: Vec<SourcedDraft>,
        coverage: SourceCoverage,
    ) {
        // When each device was checked, by which source, and whether the answer came from
        // the Catalog cache (the Log tab and the log files).
        tracing::info!(
            source = ?source,
            device = %device_id.redacted(),
            state = ?coverage.state,
            results = coverage.results,
            cached = !coverage.queries.is_empty() && coverage.queries.iter().all(|q| q.cached),
            data_as_of = coverage.data_as_of.as_deref().unwrap_or(""),
            "device checked"
        );
        let Some(index) = self.device_index(device_id) else {
            tracing::warn!(?source, device = %device_id.redacted(), "result for a device outside the search ignored");
            return;
        };
        if !self.devices[index].coverage.contains_key(&source) {
            tracing::warn!(?source, device = %device_id.redacted(), "result for a device the source was not asked about ignored");
            return;
        }
        let drafts: Vec<SourcedDraft> = drafts
            .into_iter()
            .filter(|d| d.draft.device_id.0.eq_ignore_ascii_case(&device_id.0))
            .collect();
        let newly = self
            .sources
            .get_mut(&source)
            .is_some_and(|run| run.delivered.insert(key(device_id)));
        let run = &mut self.devices[index];
        run.coverage.insert(source, coverage);
        run.drafts.insert(source, drafts);
        self.refresh(index);
        if newly {
            self.progress();
        }
    }

    fn source_finished(
        &mut self,
        source: SourceId,
        end: SourceEnd,
        started_at: String,
        elapsed_ms: u64,
    ) {
        let Some(run) = self.sources.get_mut(&source) else {
            return;
        };
        run.finished = true;
        let failed = matches!(end, SourceEnd::Failed(_));
        let undelivered: Vec<String> = run
            .planned
            .iter()
            .filter(|k| !run.delivered.contains(*k))
            .cloned()
            .collect();
        // A source that failed as a whole failed for every device it did not deliver; a
        // stopped one did not reach them (15 rule 8, D37).
        if failed {
            for k in &undelivered {
                if let Some(index) = self.devices.iter().position(|d| key(&d.device.id) == *k) {
                    if let Some(c) = self.devices[index].coverage.get_mut(&source) {
                        c.state = CoverageState::Failed;
                        c.checked_at = Some(now_rfc3339());
                    }
                    self.refresh(index);
                }
            }
        }

        let report = self.report(source, end, started_at, elapsed_ms);
        tracing::info!(
            ?source,
            outcome = ?report.outcome,
            candidates = report.candidates,
            elapsed_ms = report.elapsed_ms,
            stopped = ?report.stopped,
            "source search finished"
        );
        self.emit(SearchEvent::SourceFinished(report.clone()));
        self.reports.push(report);
        self.progress();
    }

    fn report(
        &mut self,
        source: SourceId,
        end: SourceEnd,
        started_at: String,
        elapsed_ms: u64,
    ) -> SourceReport {
        let run = &self.sources[&source];
        let mut report = SourceReport {
            source,
            outcome: SourceOutcome::Ok,
            candidates: 0,
            elapsed_ms,
            started_at,
            finished_at: now_rfc3339(),
            stopped: None,
            devices_planned: run.planned.len() as u32,
            devices_complete: 0,
            devices_partial: 0,
            devices_failed: 0,
            devices_not_reached: 0,
            devices_too_many_results: 0,
            results: 0,
            queries: Vec::new(),
            data_as_of: None,
            metadata_went_back: false,
        };
        for k in &run.planned {
            let Some(device) = self.devices.iter().find(|d| key(&d.device.id) == *k) else {
                continue;
            };
            let Some(coverage) = device.coverage.get(&source) else {
                continue;
            };
            match coverage.state {
                CoverageState::Complete => {
                    report.devices_complete += 1;
                    if coverage.too_many_results {
                        report.devices_too_many_results += 1;
                    }
                }
                CoverageState::Partial => report.devices_partial += 1,
                CoverageState::Failed => report.devices_failed += 1,
                CoverageState::NotReached => report.devices_not_reached += 1,
            }
            report.results += coverage.results;
            report.queries.extend(coverage.queries.iter().cloned());
            report.candidates += device.drafts.get(&source).map_or(0, |d| d.len() as u32);
        }
        match end {
            SourceEnd::Done(outcome) => {
                report.stopped = outcome.stopped;
                report.data_as_of = outcome.data_as_of;
                if let Some(record) = outcome.freshness {
                    let went_back = self
                        .freshness
                        .get(&source)
                        .is_some_and(|previous| record.went_back_from(previous));
                    report.metadata_went_back = went_back;
                    if went_back {
                        tracing::warn!(?source, "source data is older than before");
                    } else {
                        self.freshness.insert(source, record);
                    }
                }
            }
            SourceEnd::Failed(e) => {
                tracing::warn!(?source, error = %e, "source failed");
                report.outcome = SourceOutcome::Failed(AppError::from(e));
            }
            SourceEnd::HardStop(reason) => {
                tracing::warn!(
                    ?source,
                    ?reason,
                    "source did not stop in time; results kept"
                );
                report.stopped = Some(reason);
            }
        }
        report
    }

    /// A source task that ended without its `Finished` message (it panicked): failed.
    fn finish_unreported(&mut self) {
        let missing: Vec<SourceId> = self
            .sources
            .iter()
            .filter(|(_, r)| !r.finished)
            .map(|(id, _)| *id)
            .collect();
        for source in missing {
            if let Some(run) = self.sources.get(&source)
                && !run.started
            {
                self.emit(SearchEvent::SourceStarted(source));
            }
            let error = SourceError::Unavailable("the source stopped unexpectedly".to_owned());
            self.source_finished(source, SourceEnd::Failed(error), now_rfc3339(), 0);
        }
    }

    fn new_freshness(&self) -> Vec<(SourceId, FreshnessRecord)> {
        self.freshness
            .iter()
            .map(|(id, r)| (*id, r.clone()))
            .collect()
    }

    fn summary(mut self) -> SearchSummary {
        self.reports.sort_by_key(|r| r.source);
        SearchSummary {
            sources: self.reports,
            devices: self.devices.iter().filter_map(|d| d.last.clone()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use async_trait::async_trait;
    use dm_core::{
        candidate::{PackageFormat, Verdict},
        device::InstalledDriver,
        search::{CheckState, NoDriverReason},
        source::TrustTier,
    };

    use super::*;
    use crate::{
        explain::{catalog_off_hint, windows_update_only},
        matching::tests::{date, draft, nic, nic_on_realtek, system},
        status::tests::{device, set_inbox, with_driver, with_problem},
    };

    fn descriptor(id: SourceId) -> SourceDescriptor {
        let (name, tier, priority) = match id {
            SourceId::WindowsUpdate => ("Windows Update", TrustTier::OfficialApi, 1),
            SourceId::MicrosoftUpdateCatalog => {
                ("Microsoft Update Catalog", TrustTier::FragileScrape, 1)
            }
            SourceId::DriverStore => ("Driver Store", TrustTier::LocalCopy, 4),
            SourceId::Dell | SourceId::Hp | SourceId::Lenovo => {
                ("OEM", TrustTier::OfficialCatalog, 2)
            }
            _ => ("Chip vendor", TrustTier::OfficialCatalog, 3),
        };
        SourceDescriptor {
            id,
            name,
            tier,
            priority,
            sends: dm_core::lang::Text::same(""),
        }
    }

    #[derive(Default)]
    struct Fake {
        id: Option<SourceId>,
        not_applicable: bool,
        /// Drafts per device key (upper case).
        drafts: HashMap<String, Vec<CandidateDraft>>,
        /// Per device, before delivering it.
        delay: Duration,
        /// Checks the budget before each device.
        respects_budget: bool,
        /// Fails as a whole after delivering this many devices.
        fail_after: Option<usize>,
        /// `resolve_package` answers per update ID: `None` = error.
        resolve: HashMap<String, Option<Option<PackageRef>>>,
        freshness: Option<FreshnessRecord>,
        asked: Mutex<Vec<Vec<DeviceId>>>,
        resolved: Mutex<Vec<String>>,
        active: Option<(Arc<AtomicUsize>, Arc<AtomicUsize>)>,
    }

    impl Fake {
        fn new(id: SourceId) -> Self {
            Self {
                id: Some(id),
                respects_budget: true,
                ..Self::default()
            }
        }

        fn with(mut self, device: &Device, drafts: Vec<CandidateDraft>) -> Self {
            let drafts = drafts
                .into_iter()
                .map(|d| CandidateDraft {
                    device_id: device.id.clone(),
                    ..d
                })
                .collect();
            self.drafts.insert(key(&device.id), drafts);
            self
        }

        fn asked(&self) -> Vec<Vec<DeviceId>> {
            self.asked.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl DriverSource for Fake {
        fn descriptor(&self) -> SourceDescriptor {
            descriptor(self.id.unwrap())
        }

        fn applies_to(&self, _: &SystemInfo) -> bool {
            !self.not_applicable
        }

        async fn search(
            &self,
            query: SourceQuery<'_>,
            sink: &mut dyn SearchSink,
        ) -> Result<SearchOutcome, SourceError> {
            self.asked
                .lock()
                .unwrap()
                .push(query.devices.iter().map(|d| d.id.clone()).collect());
            if let Some((active, max)) = &self.active {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                max.fetch_max(now, Ordering::SeqCst);
            }
            let mut outcome = SearchOutcome {
                freshness: self.freshness.clone(),
                ..SearchOutcome::default()
            };
            for (i, d) in query.devices.iter().enumerate() {
                if self.fail_after == Some(i) {
                    if let Some((active, _)) = &self.active {
                        active.fetch_sub(1, Ordering::SeqCst);
                    }
                    return Err(SourceError::Network("connection reset".into()));
                }
                if self.respects_budget
                    && let Some(reason) = query.budget.stop_reason(Instant::now())
                {
                    outcome.stopped = Some(reason);
                    break;
                }
                if !self.delay.is_zero() {
                    tokio::time::sleep(self.delay).await;
                }
                let drafts = self.drafts.get(&key(&d.id)).cloned().unwrap_or_default();
                sink.device_done(DeviceResult {
                    device_id: d.id.clone(),
                    coverage: SourceCoverage {
                        too_many_results: false,
                        source: self.id.unwrap(),
                        state: CoverageState::Complete,
                        results: drafts.len() as u32,
                        queries: Vec::new(),
                        checked_at: Some(now_rfc3339()),
                        data_as_of: None,
                    },
                    drafts,
                });
            }
            if let Some((active, _)) = &self.active {
                active.fetch_sub(1, Ordering::SeqCst);
            }
            Ok(outcome)
        }

        async fn resolve_package(
            &self,
            source_key: &str,
        ) -> Result<Option<PackageRef>, SourceError> {
            self.resolved.lock().unwrap().push(source_key.to_owned());
            match self.resolve.get(source_key) {
                Some(Some(answer)) => Ok(answer.clone()),
                Some(None) => Err(SourceError::Unavailable("catalog down".into())),
                None => Ok(None),
            }
        }
    }

    fn accepted() -> Settings {
        Settings {
            privacy_notice_accepted: true,
            ..Settings::default()
        }
    }

    fn input(devices: Vec<Device>, sources: Vec<Arc<dyn DriverSource>>) -> SearchInput {
        SearchInput {
            snapshot: inventory::snapshot("2026-12-13T10:00:00Z".into(), system(), devices),
            generation: 1,
            settings: accepted(),
            sources,
            request: SearchRequest::default(),
            config: SearchConfig {
                grace: Duration::from_millis(50),
                ..SearchConfig::default()
            },
        }
    }

    fn recorder() -> (EventSink, Arc<Mutex<Vec<SearchEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        (Arc::new(move |e| sink.lock().unwrap().push(e)), events)
    }

    fn missing(id: &str) -> Device {
        let mut d = with_problem(nic(), 28);
        d.id = DeviceId::from(id);
        d
    }

    fn report(summary: &SearchSummary, source: SourceId) -> &SourceReport {
        summary.sources.iter().find(|r| r.source == source).unwrap()
    }

    fn update<'a>(summary: &'a SearchSummary, id: &Device) -> &'a DeviceUpdate {
        summary
            .devices
            .iter()
            .find(|u| u.device_id == id.id)
            .unwrap()
    }

    #[tokio::test]
    async fn results_stream_per_device_in_order() {
        let a = missing(r"PCI\A\1");
        let b = missing(r"PCI\B\1");
        let wu = Arc::new(
            Fake::new(SourceId::WindowsUpdate)
                .with(&a, vec![draft("upd-a")])
                .with(&b, vec![]),
        );
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog));
        let state = SearchState::new();
        let (sink, events) = recorder();
        let summary = state
            .run(input(vec![a.clone(), b.clone()], vec![wu, catalog]), sink)
            .await
            .unwrap();

        let events = events.lock().unwrap().clone();
        // The scope first: both devices "not checked yet".
        for e in &events[..2] {
            let SearchEvent::DeviceUpdated(u) = e else {
                panic!("{e:?}")
            };
            assert_eq!(u.check, CheckState::NotCheckedYet);
        }
        // Per source: started, then its devices, then finished.
        for source in [SourceId::WindowsUpdate, SourceId::MicrosoftUpdateCatalog] {
            let started = events
                .iter()
                .position(|e| *e == SearchEvent::SourceStarted(source))
                .unwrap();
            let finished = events
                .iter()
                .position(|e| matches!(e, SearchEvent::SourceFinished(r) if r.source == source))
                .unwrap();
            assert!(started < finished);
        }
        let first_a = events
            .iter()
            .position(|e| matches!(e, SearchEvent::DeviceUpdated(u) if u.device_id == a.id && u.status == DeviceStatus::UpdateAvailable))
            .unwrap();
        let wu_finished = events
            .iter()
            .position(|e| matches!(e, SearchEvent::SourceFinished(r) if r.source == SourceId::WindowsUpdate))
            .unwrap();
        assert!(first_a < wu_finished);

        let ua = update(&summary, &a);
        assert_eq!(ua.check, CheckState::Complete);
        assert_eq!(ua.status, DeviceStatus::UpdateAvailable);
        assert!(ua.best_candidate.is_some());
        // The Catalog was on, its lookup said "no public entry".
        assert!(!ua.best_candidate_installable);
        let ub = update(&summary, &b);
        assert_eq!(ub.status, DeviceStatus::MissingDriver);
        assert_eq!(ub.no_driver_reason, Some(NoDriverReason::NoOfficialSource));
        let wu = report(&summary, SourceId::WindowsUpdate);
        assert_eq!(wu.outcome, SourceOutcome::Ok);
        assert_eq!((wu.devices_planned, wu.devices_complete), (2, 2));
        assert_eq!(wu.candidates, 1);
        assert!(!state.is_running());
    }

    #[tokio::test]
    async fn a_source_out_of_budget_keeps_what_it_delivered() {
        let devices: Vec<Device> = (0..4).map(|i| missing(&format!(r"PCI\D{i}\1"))).collect();
        let mut slow = Fake::new(SourceId::WindowsUpdate);
        slow.delay = Duration::from_millis(80);
        let mut input = input(devices.clone(), vec![Arc::new(slow)]);
        input.config.windows_update_budget = Duration::from_millis(130);
        let summary = SearchState::new().run(input, recorder().0).await.unwrap();
        let r = report(&summary, SourceId::WindowsUpdate);
        assert_eq!(r.stopped, Some(StopReason::OutOfTime));
        assert_eq!(r.outcome, SourceOutcome::Ok);
        assert!(
            r.devices_complete >= 1 && r.devices_not_reached >= 1,
            "{r:?}"
        );
        assert_eq!(r.devices_complete + r.devices_not_reached, 4);
        let reached = update(&summary, &devices[0]);
        assert_eq!(reached.check, CheckState::Complete);
        let last = update(&summary, &devices[3]);
        assert_eq!(last.check, CheckState::NotCheckedYet);
        // Never "no driver" for a device that was not searched.
        assert_eq!(last.no_driver_reason, None);
        assert_eq!(last.status, DeviceStatus::MissingDriver);
    }

    #[tokio::test]
    async fn a_source_that_ignores_its_budget_is_cut_off() {
        let devices: Vec<Device> = (0..3).map(|i| missing(&format!(r"PCI\D{i}\1"))).collect();
        // The Catalog has no time limit (`budget_for`); Windows Update keeps one.
        let mut stuck = Fake::new(SourceId::WindowsUpdate);
        stuck.respects_budget = false;
        stuck.delay = Duration::from_millis(300);
        let mut input = input(devices.clone(), vec![Arc::new(stuck)]);
        input.config.windows_update_budget = Duration::from_millis(450);
        let started = Instant::now();
        let summary = SearchState::new().run(input, recorder().0).await.unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(850),
            "{:?}",
            started.elapsed()
        );
        let r = report(&summary, SourceId::WindowsUpdate);
        assert_eq!(r.stopped, Some(StopReason::OutOfTime));
        assert_eq!(r.devices_complete, 1);
        assert_eq!(r.devices_not_reached, 2);
        assert_eq!(update(&summary, &devices[0]).check, CheckState::Complete);
        assert_eq!(
            update(&summary, &devices[2]).check,
            CheckState::NotCheckedYet
        );
    }

    #[tokio::test]
    async fn a_failing_source_fails_for_the_devices_it_did_not_deliver() {
        let a = missing(r"PCI\A\1");
        let b = missing(r"PCI\B\1");
        let mut failing = Fake::new(SourceId::MicrosoftUpdateCatalog);
        failing.fail_after = Some(1);
        let wu = Fake::new(SourceId::WindowsUpdate);
        let summary = SearchState::new()
            .run(
                input(
                    vec![a.clone(), b.clone()],
                    vec![Arc::new(failing), Arc::new(wu)],
                ),
                recorder().0,
            )
            .await
            .unwrap();
        let r = report(&summary, SourceId::MicrosoftUpdateCatalog);
        let SourceOutcome::Failed(error) = &r.outcome else {
            panic!("{r:?}")
        };
        assert_eq!(error.code, ErrorCode::Network);
        assert!(error.retriable);
        assert_eq!((r.devices_complete, r.devices_failed), (1, 1));
        // The other source still reports.
        assert_eq!(
            report(&summary, SourceId::WindowsUpdate).outcome,
            SourceOutcome::Ok
        );
        let first = &summary.devices[0];
        let second = &summary.devices[1];
        assert_eq!(first.check, CheckState::Complete);
        // The Catalog is lenient: its failure does not hold the device back.
        assert_eq!(second.check, CheckState::Complete);
        assert_eq!(
            second.no_driver_reason,
            Some(NoDriverReason::NoOfficialSource)
        );
    }

    #[tokio::test]
    async fn cancel_stops_every_source_and_still_returns_a_summary() {
        let devices: Vec<Device> = (0..5).map(|i| missing(&format!(r"PCI\D{i}\1"))).collect();
        let mut slow = Fake::new(SourceId::WindowsUpdate);
        slow.delay = Duration::from_millis(60);
        let mut stuck = Fake::new(SourceId::MicrosoftUpdateCatalog);
        stuck.respects_budget = false;
        stuck.delay = Duration::from_secs(30);
        let state = Arc::new(SearchState::new());
        let run = {
            let state = Arc::clone(&state);
            let input = input(devices.clone(), vec![Arc::new(slow), Arc::new(stuck)]);
            tokio::spawn(async move { state.run(input, recorder().0).await })
        };
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(state.cancel());
        let started = Instant::now();
        let summary = run.await.unwrap().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        for source in [SourceId::WindowsUpdate, SourceId::MicrosoftUpdateCatalog] {
            assert_eq!(
                report(&summary, source).stopped,
                Some(StopReason::Cancelled)
            );
        }
        assert!(!state.is_running());
        assert!(!state.cancel());
        assert!(
            summary
                .devices
                .iter()
                .any(|u| u.check == CheckState::NotCheckedYet)
        );
    }

    fn package() -> PackageRef {
        PackageRef {
            url: "https://catalog.s.download.windowsupdate.com/d/x.cab".into(),
            file_name: "x.cab".into(),
            size_bytes: Some(1),
            hashes: Vec::new(),
            format: PackageFormat::Cab,
        }
    }

    #[tokio::test]
    async fn windows_update_drafts_are_looked_up_in_the_catalog() {
        let d = missing(r"PCI\A\1");
        let wu = || {
            Fake::new(SourceId::WindowsUpdate).with(
                &d,
                vec![
                    draft("public"),
                    draft("hidden"),
                    draft("broken"),
                    CandidateDraft {
                        inf_class: Some("Firmware".into()),
                        ..draft("firmware")
                    },
                ],
            )
        };
        let mut catalog = Fake::new(SourceId::MicrosoftUpdateCatalog);
        catalog.resolve = HashMap::from([
            ("public".to_owned(), Some(Some(package()))),
            ("hidden".to_owned(), Some(None)),
            ("broken".to_owned(), None),
        ]);
        let catalog = Arc::new(catalog);
        let state = SearchState::new();
        state
            .run(
                input(vec![d.clone()], vec![Arc::new(wu()), catalog.clone()]),
                recorder().0,
            )
            .await
            .unwrap();
        // Screened-out drafts are not looked up.
        let mut asked = catalog.resolved.lock().unwrap().clone();
        asked.sort();
        assert_eq!(asked, ["broken", "hidden", "public"]);
        let detail = state
            .device_detail(Some((1, &input(vec![d.clone()], vec![]).snapshot)), &d.id)
            .unwrap();
        let by_key = |k: &str| {
            detail
                .candidates
                .iter()
                .find(|c| c.id == matching::candidate_id(&d.id, SourceId::WindowsUpdate, k))
                .unwrap()
                .clone()
        };
        let public = by_key("public");
        assert_eq!(public.install_method, InstallMethod::InfPackage);
        assert_eq!(public.package, Some(package()));
        assert!(public.is_installable());
        let hidden = by_key("hidden");
        assert_eq!(hidden.install_method, InstallMethod::WindowsUpdateOnly);
        assert!(
            hidden
                .reasons
                .iter()
                .any(|r| r.text == windows_update_only())
        );
        assert!(hidden.counts_as_update() && !hidden.is_installable());
        let broken = by_key("broken");
        assert_eq!(broken.install_method, InstallMethod::InfPackage);
        assert_eq!(broken.package, None);
        assert_eq!(by_key("firmware").verdict, Verdict::NotApplicable);

        // With the Catalog source off, every eligible draft is Windows Update only.
        let mut off = input(vec![d.clone()], vec![Arc::new(wu()), catalog.clone()]);
        off.settings
            .sources
            .iter_mut()
            .find(|s| s.id == SourceId::MicrosoftUpdateCatalog)
            .unwrap()
            .enabled = false;
        let state = SearchState::new();
        let summary = state.run(off, recorder().0).await.unwrap();
        assert_eq!(summary.sources.len(), 1);
        let detail = state
            .device_detail(Some((1, &input(vec![d.clone()], vec![]).snapshot)), &d.id)
            .unwrap();
        let public = detail
            .candidates
            .iter()
            .find(|c| c.id == matching::candidate_id(&d.id, SourceId::WindowsUpdate, "public"))
            .unwrap();
        assert_eq!(public.install_method, InstallMethod::WindowsUpdateOnly);
        assert!(
            public
                .reasons
                .iter()
                .any(|r| r.text == format!("{} {}", windows_update_only(), catalog_off_hint()))
        );
    }

    #[tokio::test]
    async fn the_search_policy_picks_devices_per_source_in_priority_order() {
        let keyboard = with_driver(
            device(r"HID\VID_046D&PID_C31C\1", "Keyboard"),
            "keyboard.inf",
        );
        let root = device(r"ROOT\LEGACY_X\0000", "System");
        let swd = with_driver(
            device(r"SWD\MMDEVAPI\X", "AudioEndpoint"),
            "audioendpoint.inf",
        );
        let third_party = nic_on_realtek();
        let mut generic = nic();
        generic.id = DeviceId::from(r"PCI\GENERIC\1");
        generic.driver = Some(InstalledDriver {
            inf_name: "net1ic64.inf".into(),
            inf_section: None,
            provider: Some("Microsoft".into()),
            version: None,
            date: Some(date(2006, 6, 21)),
            description: None,
            matching_device_id: None,
            rank: None,
            signature: None,
            inbox: None,
        });
        let generic = set_inbox(generic, true);
        let mut generic_problem = with_problem(generic.clone(), 10);
        generic_problem.id = DeviceId::from(r"PCI\GENERIC\2");
        let mut net_missing = missing(r"PCI\NIC\1");
        net_missing.class_name = Some("Net".into());
        let mut other_missing = nic();
        other_missing.id = DeviceId::from(r"PCI\OTHER\1");
        other_missing.state.started = false;
        other_missing.class_name = Some("System".into());

        let all = vec![
            keyboard.clone(),
            root.clone(),
            swd.clone(),
            third_party.clone(),
            generic.clone(),
            generic_problem.clone(),
            other_missing.clone(),
            net_missing.clone(),
        ];
        let wu = Arc::new(Fake::new(SourceId::WindowsUpdate));
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog));
        let store = Arc::new(Fake::new(SourceId::DriverStore));
        let summary = SearchState::new()
            .run(
                input(
                    all.clone(),
                    vec![wu.clone(), catalog.clone(), store.clone()],
                ),
                recorder().0,
            )
            .await
            .unwrap();
        let ids = |list: &[DeviceId]| list.iter().map(|d| d.0.clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(&wu.asked()[0]),
            [
                r"PCI\NIC\1",
                r"PCI\GENERIC\2",
                r"PCI\OTHER\1",
                r"PCI\GENERIC\1",
                &third_party.id.0,
            ]
        );
        assert_eq!(
            ids(&catalog.asked()[0]),
            [
                r"PCI\NIC\1",
                r"PCI\GENERIC\2",
                r"PCI\OTHER\1",
                &third_party.id.0
            ]
        );
        assert_eq!(
            ids(&store.asked()[0]),
            [
                r"PCI\NIC\1",
                r"PCI\GENERIC\2",
                r"PCI\OTHER\1",
                r"PCI\GENERIC\1"
            ]
        );
        for left_out in [&keyboard, &root, &swd] {
            let u = update(&summary, left_out);
            assert_eq!(u.check, CheckState::LeftOut);
        }
        assert_eq!(
            update(&summary, &keyboard).status,
            DeviceStatus::NoDriverNeeded
        );
        // A generic driver with nothing better: R1.
        assert_eq!(
            update(&summary, &generic).no_driver_reason,
            Some(NoDriverReason::InboxIsBest)
        );

        // "Search deeper" brings the generic device to the Catalog.
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog));
        let mut deeper = input(all, vec![catalog.clone()]);
        deeper.request = SearchRequest {
            devices: Some(vec![DeviceId::from(r"pci\generic\1")]),
            sources: None,
            search_deeper: true,
            depth: SearchDepth::Quick,
        };
        SearchState::new().run(deeper, recorder().0).await.unwrap();
        assert_eq!(ids(&catalog.asked()[0]), [r"PCI\GENERIC\1"]);
    }

    #[tokio::test]
    async fn a_quick_check_asks_the_catalog_for_often_updated_devices_and_a_detailed_one_for_all() {
        let in_box = |mut d: Device| {
            d.driver.as_mut().unwrap().inbox = Some(InboxKind::DeviceSpecific);
            d
        };
        let usb = in_box(with_driver(device(r"PCI\USB\1", "USB"), "usbxhci.inf"));
        let firmware = with_driver(device(r"UEFI\RES_1\0", "Firmware"), "oem40.inf");
        let windows_system = in_box(with_driver(
            device(r"ACPI\PNP0C02\1", "System"),
            "machine.inf",
        ));
        let chipset = with_driver(device(r"PCI\VEN_8086&DEV_A0A3\1", "System"), "oem12.inf");
        let audio = with_driver(device(r"HDAUDIO\FUNC_01\1", "MEDIA"), "oem7.inf");
        let windows_audio = in_box(with_driver(
            device(r"HDAUDIO\FUNC_01\2", "Media"),
            "hdaudio.inf",
        ));
        let gpu = with_driver(device(r"PCI\VEN_10DE&DEV_28E0\1", "Display"), "oem30.inf");
        let broken_usb = with_problem(usb.clone(), 10);
        let mut broken_usb = broken_usb;
        broken_usb.id = DeviceId::from(r"PCI\USB\2");
        let all = vec![
            usb.clone(),
            firmware.clone(),
            windows_system.clone(),
            chipset.clone(),
            audio.clone(),
            windows_audio.clone(),
            gpu.clone(),
            broken_usb.clone(),
        ];
        let ids = |list: &[DeviceId]| list.iter().map(|d| d.0.clone()).collect::<Vec<_>>();

        // Quick (the default): graphics before audio before the vendor's system driver;
        // USB (even with a problem), firmware and Windows' own system driver wait.
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog));
        SearchState::new()
            .run(input(all.clone(), vec![catalog.clone()]), recorder().0)
            .await
            .unwrap();
        assert_eq!(
            ids(&catalog.asked()[0]),
            [
                gpu.id.0.as_str(),
                audio.id.0.as_str(),
                windows_audio.id.0.as_str(),
                chipset.id.0.as_str(),
            ]
        );

        // Detailed: every device, still graphics first.
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog));
        let mut detailed = input(all, vec![catalog.clone()]);
        detailed.request.depth = SearchDepth::Detailed;
        SearchState::new()
            .run(detailed, recorder().0)
            .await
            .unwrap();
        let asked = ids(&catalog.asked()[0]);
        assert_eq!(asked.len(), 8, "{asked:?}");
        assert_eq!(asked[0], broken_usb.id.0);
        assert_eq!(asked[1], gpu.id.0);
        for d in [&usb, &firmware, &windows_system] {
            assert!(asked.contains(&d.id.0), "{}", d.id.0);
        }
    }

    #[tokio::test]
    async fn progress_counts_device_lookups_from_zero_to_all() {
        let devices = vec![missing(r"PCI\A\1"), missing(r"PCI\B\1")];
        let wu = Arc::new(Fake::new(SourceId::WindowsUpdate));
        let store = Arc::new(Fake::new(SourceId::DriverStore));
        let (sink, events) = recorder();
        SearchState::new()
            .run(input(devices, vec![wu, store]), sink)
            .await
            .unwrap();
        let progress: Vec<SearchProgress> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                SearchEvent::Progress(p) => Some(*p),
                _ => None,
            })
            .collect();
        // Two sources, two devices each.
        assert_eq!(
            progress.first(),
            Some(&SearchProgress { done: 0, total: 4 })
        );
        assert_eq!(progress.last(), Some(&SearchProgress { done: 4, total: 4 }));
        assert!(
            progress.windows(2).all(|w| w[0].done <= w[1].done),
            "{progress:?}"
        );
    }

    #[test]
    fn a_detailed_check_has_no_time_limit() {
        let config = SearchConfig::default();
        let catalog = SourceId::MicrosoftUpdateCatalog;
        assert_eq!(
            config.budget_for(catalog, SearchDepth::Quick),
            Some(config.catalog_quick_budget)
        );
        assert_eq!(
            config.budget_for(catalog, SearchDepth::Detailed),
            Some(config.catalog_detailed_budget)
        );
        assert_eq!(
            config.budget_for(SourceId::WindowsUpdate, SearchDepth::Quick),
            Some(config.windows_update_budget)
        );
        assert_eq!(
            config.budget_for(SourceId::DriverStore, SearchDepth::Quick),
            Some(config.local_budget)
        );
        for source in [SourceId::WindowsUpdate, SourceId::DriverStore] {
            assert_eq!(config.budget_for(source, SearchDepth::Detailed), None);
        }
    }

    #[tokio::test]
    async fn gates_busy_and_skipped_sources() {
        let d = missing(r"PCI\A\1");
        let state = SearchState::new();
        let mut not_accepted = input(vec![d.clone()], vec![]);
        not_accepted.settings.privacy_notice_accepted = false;
        let err = state.run(not_accepted, recorder().0).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);

        let mut unknown = input(vec![d.clone()], vec![]);
        unknown.request.devices = Some(vec![DeviceId::from(r"PCI\NOPE\1")]);
        let err = state.run(unknown, recorder().0).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
        assert!(!state.is_running());

        let mut dell = Fake::new(SourceId::Dell);
        dell.not_applicable = true;
        let mut asked = input(
            vec![d.clone()],
            vec![Arc::new(dell), Arc::new(Fake::new(SourceId::WindowsOld))],
        );
        asked.request.sources = Some(vec![SourceId::Dell, SourceId::WindowsOld, SourceId::Hp]);
        let summary = state.run(asked, recorder().0).await.unwrap();
        let skipped = |s| match &report(&summary, s).outcome {
            SourceOutcome::Skipped(why) => why.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            skipped(SourceId::Dell),
            "Bu kaynak bu bilgisayar için geçerli değil."
        );
        assert_eq!(skipped(SourceId::WindowsOld), "Ayarlar'da kapalı.");
        assert!(skipped(SourceId::Hp).contains("bu sürümünde yok"));
        // No source covered the device.
        assert_eq!(summary.devices[0].check, CheckState::LeftOut);

        // Busy while another search runs.
        let mut slow = Fake::new(SourceId::WindowsUpdate);
        slow.delay = Duration::from_millis(200);
        let state = Arc::new(SearchState::new());
        let first = {
            let state = Arc::clone(&state);
            let input = input(vec![d.clone()], vec![Arc::new(slow)]);
            tokio::spawn(async move { state.run(input, recorder().0).await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        let err = state
            .run(input(vec![d.clone()], vec![]), recorder().0)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Busy);
        first.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn at_most_four_sources_search_at_once() {
        let d = missing(r"PCI\A\1");
        let active = Arc::new(AtomicUsize::new(0));
        let max = Arc::new(AtomicUsize::new(0));
        let sources: Vec<Arc<dyn DriverSource>> = [
            SourceId::WindowsUpdate,
            SourceId::MicrosoftUpdateCatalog,
            SourceId::Dell,
            SourceId::Hp,
            SourceId::Lenovo,
            SourceId::Intel,
        ]
        .into_iter()
        .map(|id| {
            let mut f = Fake::new(id);
            f.delay = Duration::from_millis(40);
            f.active = Some((Arc::clone(&active), Arc::clone(&max)));
            Arc::new(f) as Arc<dyn DriverSource>
        })
        .collect();
        let summary = SearchState::new()
            .run(input(vec![d], sources), recorder().0)
            .await
            .unwrap();
        assert_eq!(summary.sources.len(), 6);
        assert!(
            summary
                .sources
                .iter()
                .all(|r| r.outcome == SourceOutcome::Ok)
        );
        assert_eq!(max.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn a_catalog_only_search_keeps_the_other_sources_results() {
        let a = missing(r"PCI\A\1");
        let state = SearchState::new();
        let snapshot = input(vec![a.clone()], vec![]).snapshot;
        let wu = Arc::new(Fake::new(SourceId::WindowsUpdate).with(&a, vec![draft("upd")]));
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog).with(&a, vec![]));
        state
            .run(input(vec![a.clone()], vec![wu, catalog]), recorder().0)
            .await
            .unwrap();
        let before = state.device_detail(Some((1, &snapshot)), &a.id).unwrap();
        assert_eq!(before.candidates.len(), 1);
        assert_eq!(before.coverage.len(), 2);

        // Opening the device asks the Catalog alone; Windows Update's driver stays.
        let catalog = Arc::new(Fake::new(SourceId::MicrosoftUpdateCatalog).with(&a, vec![]));
        let mut only = input(vec![a.clone()], vec![catalog.clone()]);
        only.request.devices = Some(vec![a.id.clone()]);
        only.request.sources = Some(vec![SourceId::MicrosoftUpdateCatalog]);
        let summary = state.run(only, recorder().0).await.unwrap();
        assert_eq!(catalog.asked(), vec![vec![a.id.clone()]]);
        assert_eq!(summary.sources.len(), 1);
        let after = state.device_detail(Some((1, &snapshot)), &a.id).unwrap();
        assert_eq!(after.candidates.len(), 1);
        assert_eq!(after.coverage.len(), 2);
        assert_eq!(after.view.status, DeviceStatus::UpdateAvailable);
        assert_eq!(after.view.check, CheckState::Complete);
    }

    #[tokio::test]
    async fn results_are_kept_per_scan_and_replaced_per_device() {
        let a = missing(r"PCI\A\1");
        let b = nic_on_realtek();
        let wu = Arc::new(
            Fake::new(SourceId::WindowsUpdate)
                .with(&a, vec![draft("upd")])
                .with(&b, vec![]),
        );
        let state = SearchState::new();
        let snapshot = input(vec![a.clone(), b.clone()], vec![]).snapshot;
        let before = state.device_detail(Some((1, &snapshot)), &a.id).unwrap();
        assert!(before.candidates.is_empty() && before.coverage.is_empty());
        assert_eq!(before.view.check, CheckState::NotSearched);

        let mut catalog_off = input(vec![a.clone(), b.clone()], vec![wu]);
        catalog_off.settings.sources.iter_mut().for_each(|s| {
            if s.id == SourceId::MicrosoftUpdateCatalog {
                s.enabled = false;
            }
        });
        state.run(catalog_off, recorder().0).await.unwrap();
        let detail = state.device_detail(Some((1, &snapshot)), &a.id).unwrap();
        assert_eq!(detail.candidates.len(), 1);
        assert_eq!(detail.coverage.len(), 1);
        assert_eq!(detail.view.status, DeviceStatus::UpdateAvailable);
        assert_eq!(
            detail.view.best_candidate,
            Some(detail.candidates[0].id.clone())
        );
        let record = state.candidate(1, &detail.candidates[0].id).unwrap();
        assert_eq!(record.source_key, "upd");
        let b_detail = state.device_detail(Some((1, &snapshot)), &b.id).unwrap();
        assert_eq!(b_detail.view.status, DeviceStatus::UpToDate);

        // A search of one device replaces only that device's results.
        let empty = Arc::new(Fake::new(SourceId::WindowsUpdate));
        let mut one = input(vec![a.clone(), b.clone()], vec![empty]);
        one.request.devices = Some(vec![a.id.clone()]);
        one.settings = accepted();
        let summary = state.run(one, recorder().0).await.unwrap();
        assert_eq!(summary.devices.len(), 1);
        assert!(
            state
                .device_detail(Some((1, &snapshot)), &a.id)
                .unwrap()
                .candidates
                .is_empty()
        );
        assert_eq!(
            state
                .device_detail(Some((1, &snapshot)), &b.id)
                .unwrap()
                .view
                .status,
            DeviceStatus::UpToDate
        );

        // A newer scan starts without results.
        let fresh = state.device_detail(Some((2, &snapshot)), &b.id).unwrap();
        assert_eq!(fresh.view.check, CheckState::NotSearched);
        assert!(fresh.coverage.is_empty());
        assert!(state.candidate(2, &record.candidate.id).is_none());
    }

    #[tokio::test]
    async fn forgetting_the_results_drops_every_candidate_of_the_scan() {
        let b = nic_on_realtek();
        let wu = Arc::new(Fake::new(SourceId::WindowsUpdate).with(&b, vec![draft("upd-b")]));
        let state = SearchState::new();
        let first = input(vec![b.clone()], vec![wu]);
        let snapshot = first.snapshot.clone();
        state.run(first, recorder().0).await.unwrap();
        let detail = state.device_detail(Some((1, &snapshot)), &b.id).unwrap();
        let id = detail.candidates[0].id.clone();

        state.forget_results();

        assert!(state.candidate(1, &id).is_none());
        let after = state.device_detail(Some((1, &snapshot)), &b.id).unwrap();
        assert!(after.candidates.is_empty());
        assert_eq!(after.view.check, CheckState::NotSearched);
    }

    #[tokio::test]
    async fn a_rescan_keeps_the_results_of_devices_whose_driver_did_not_change() {
        let a = missing(r"PCI\A\1");
        let b = nic_on_realtek();
        let wu = Arc::new(
            Fake::new(SourceId::WindowsUpdate)
                .with(&a, vec![draft("upd-a")])
                .with(&b, vec![draft("upd-b")]),
        );
        let state = SearchState::new();
        let first = input(vec![a.clone(), b.clone()], vec![wu]);
        let old = first.snapshot.clone();
        state.run(first, recorder().0).await.unwrap();
        let b_candidate = state
            .device_detail(Some((1, &old)), &b.id)
            .unwrap()
            .candidates[0]
            .id
            .clone();

        // Scan 2: `a` now has a driver (an install happened), `b` is unchanged.
        let mut a_installed = a.clone();
        a_installed.driver = b.driver.clone();
        a_installed.state = b.state.clone();
        let new = inventory::snapshot(
            "2026-12-13T11:00:00Z".into(),
            system(),
            vec![a_installed, b.clone()],
        );
        assert_eq!(state.carry_over((1, &old), (2, &new)), 1);

        let b_after = state.device_detail(Some((2, &new)), &b.id).unwrap();
        assert_eq!(b_after.candidates.len(), 1);
        assert!(state.candidate(2, &b_candidate).is_some());
        let a_after = state.device_detail(Some((2, &new)), &a.id).unwrap();
        assert!(a_after.candidates.is_empty());
        assert_eq!(a_after.view.check, CheckState::NotSearched);

        // Carrying over from a scan the results do not belong to changes nothing.
        assert_eq!(state.carry_over((1, &old), (3, &new)), 0);
        assert!(state.candidate(2, &b_candidate).is_some());

        // A search of the older scan that finishes now is dropped, not stored.
        let late = Arc::new(Fake::new(SourceId::WindowsUpdate).with(&b, vec![]));
        state
            .run(input(vec![a.clone(), b.clone()], vec![late]), recorder().0)
            .await
            .unwrap();
        assert!(state.candidate(2, &b_candidate).is_some());
    }

    #[tokio::test]
    async fn freshness_that_goes_back_warns_and_is_not_stored() {
        let d = missing(r"PCI\A\1");
        let record = |newest| FreshnessRecord {
            source: SourceId::MicrosoftUpdateCatalog,
            checked_at: "2026-12-13T10:00:00Z".into(),
            metadata_version: None,
            newest_driver: Some(newest),
        };
        let state = SearchState::with_freshness(vec![record(date(2026, 1, 1))]);
        let mut older = Fake::new(SourceId::MicrosoftUpdateCatalog);
        older.freshness = Some(record(date(2025, 1, 1)));
        let summary = state
            .run(input(vec![d.clone()], vec![Arc::new(older)]), recorder().0)
            .await
            .unwrap();
        assert!(report(&summary, SourceId::MicrosoftUpdateCatalog).metadata_went_back);
        assert_eq!(state.freshness_records(), [record(date(2026, 1, 1))]);

        let mut newer = Fake::new(SourceId::MicrosoftUpdateCatalog);
        newer.freshness = Some(record(date(2026, 6, 1)));
        let summary = state
            .run(input(vec![d], vec![Arc::new(newer)]), recorder().0)
            .await
            .unwrap();
        assert!(!report(&summary, SourceId::MicrosoftUpdateCatalog).metadata_went_back);
        assert_eq!(state.freshness_records(), [record(date(2026, 6, 1))]);
    }
}
