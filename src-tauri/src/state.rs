//! Backend state (ARCHITECTURE.md 14.4): the inventory, the settings, the source registry,
//! the search results, the job runner (plans, the job slot, history and logs) and the
//! links the device detail showed, so `open_link` can look a URL up by ID; the assistant
//! (D45) and the credential store that holds its API key.

use dm_core::ts;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

use dm_assistant::Assistant;
use dm_core::{
    candidate::VendorLink,
    error::{AppError, ErrorCode},
    ids::{DeviceId, LinkId},
    ipc::{DeviceDetail, InventorySnapshot},
    lang::{self, Language},
    platform::{HardwareInventory, SecretStore},
    settings::Settings,
};
use dm_pipeline::{
    jobs::Jobs, links, persist, plan::PlanWorld, search::SearchState, settings as settings_file,
};
use dm_sources::SourceRegistry;

/// Where the app keeps its files: `%LOCALAPPDATA%\DriverManager` (ARCHITECTURE.md 18).
/// `None` when the folder is unknown; settings and caches then live in memory only.
pub fn default_data_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|base| base.join("DriverManager"))
}

/// The most links `open_link` remembers; the oldest device's links go first.
const MAX_REMEMBERED_LINKS: usize = 512;

pub struct AppState {
    /// The platform's inventory implementation, chosen by the composition root.
    pub hardware: Arc<dyn HardwareInventory>,
    /// The result of the newest scan that finished. `get_device_detail` reads devices from
    /// it.
    inventory: RwLock<Option<Stored>>,
    /// The generation of the last scan that started.
    scans_started: AtomicU64,
    /// The app's data folder; `None` keeps everything in memory.
    pub data_dir: Option<PathBuf>,
    pub settings: RwLock<Settings>,
    /// Every source of this build. A write lock only to rebuild the Catalog source when its
    /// concurrency changes.
    pub sources: RwLock<SourceRegistry>,
    /// The results of the latest searches and the running search.
    pub search: Arc<SearchState>,
    /// Plans, the one job slot, history and logs (Phase 4).
    pub jobs: Arc<Jobs>,
    /// Links shown in device details, by ID, in the order they were shown.
    links: Mutex<Vec<(LinkId, String)>>,
    /// What runs now: a job excludes scans and searches (ARCHITECTURE.md 17).
    activity: Mutex<Running>,
    /// The assistant's conversation. It runs alongside scans, searches and jobs: it only
    /// reads.
    pub assistant: Assistant,
    /// Where the assistant's API key is kept (Windows Credential Manager).
    pub secrets: Arc<dyn SecretStore>,
    /// When the last search finished (RFC 3339 UTC), for the assistant.
    last_search_at: Mutex<Option<String>>,
    /// Windows' display language is Turkish, read once at start: "Follow Windows" uses it.
    windows_turkish: bool,
}

/// Counts of what runs now; see [`AppState::begin_activity`].
#[derive(Debug, Default)]
struct Running {
    job: bool,
    scans: usize,
    searches: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    Scan,
    Search,
    Job,
}

/// A running scan, search or job; ends when dropped.
pub struct Activity<'a> {
    state: &'a AppState,
    kind: ActivityKind,
}

impl std::fmt::Debug for Activity<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Activity").field(&self.kind).finish()
    }
}

impl Drop for Activity<'_> {
    fn drop(&mut self) {
        let mut now = self
            .state
            .activity
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match self.kind {
            ActivityKind::Job => now.job = false,
            ActivityKind::Scan => now.scans -= 1,
            ActivityKind::Search => now.searches -= 1,
        }
    }
}

fn busy_job() -> AppError {
    AppError::new(
        ErrorCode::Busy,
        ts!(tr: "Çalışan iş bitene kadar bekleyin.", en: "Wait until the running job finishes."),
    )
}

/// A snapshot and the generation of the scan that produced it.
struct Stored {
    generation: u64,
    snapshot: InventorySnapshot,
}

impl AppState {
    /// Reads the settings and the sources' freshness records from `data_dir`.
    pub fn new(
        hardware: Arc<dyn HardwareInventory>,
        sources: SourceRegistry,
        jobs: Jobs,
        data_dir: Option<PathBuf>,
        assistant: Assistant,
        secrets: Arc<dyn SecretStore>,
    ) -> Self {
        let settings = data_dir
            .as_deref()
            .map(|d| settings_file::load_settings(&settings_file::settings_path(d)))
            .unwrap_or_default();
        let freshness = data_dir
            .as_deref()
            .map(|d| persist::load_freshness(&d.join(persist::FRESHNESS_FILE)))
            .unwrap_or_default();
        Self {
            hardware,
            inventory: RwLock::new(None),
            scans_started: AtomicU64::new(0),
            data_dir,
            settings: RwLock::new(settings),
            sources: RwLock::new(sources),
            search: Arc::new(SearchState::with_freshness(freshness)),
            jobs: Arc::new(jobs),
            links: Mutex::new(Vec::new()),
            activity: Mutex::new(Running::default()),
            assistant,
            secrets,
            last_search_at: Mutex::new(None),
            windows_turkish: dm_windows::windows_ui_is_turkish(),
        }
    }

    /// Records that a search finished now.
    pub fn search_finished(&self) {
        use time::{OffsetDateTime, format_description::well_known::Rfc3339};
        let now = OffsetDateTime::now_utc()
            .replace_nanosecond(0)
            .unwrap_or_else(|_| OffsetDateTime::now_utc());
        *self
            .last_search_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = now.format(&Rfc3339).ok();
    }

    /// When the last search finished since the app started.
    pub fn last_search_at(&self) -> Option<String> {
        self.last_search_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The language of user-facing text: the user's choice, else Windows' display language.
    pub fn language(&self) -> Language {
        lang::resolve(self.settings().language, self.windows_turkish)
    }

    /// Makes [`Self::language`] the language of every text the backend writes from now on.
    /// When it changes, the stored search results are dropped: their reasons and notes are
    /// text in the old language, and the next search writes them anew.
    pub fn apply_language(&self) {
        let next = self.language();
        if next != lang::current() {
            lang::set_global(next);
            self.search.forget_results();
        }
    }

    /// `Busy` when `next` would change the language while a search or a job runs: its
    /// texts would come out in two languages. A scan may run (it writes no text).
    pub fn check_language_change(&self, next: &Settings) -> Result<(), AppError> {
        if lang::resolve(next.language, self.windows_turkish) == self.language() {
            return Ok(());
        }
        let now = self.activity.lock().unwrap_or_else(PoisonError::into_inner);
        if now.job || now.searches > 0 {
            return Err(AppError::new(
                ErrorCode::Busy,
                ts!(
                    tr: "Dil, çalışan arama ya da iş bitince değiştirilebilir.",
                    en: "The language can change when the running search or job finishes."
                ),
            ));
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The stored snapshot and its scan generation, for a search. `NotFound` before the
    /// first scan.
    pub fn snapshot(&self) -> Result<(u64, InventorySnapshot), AppError> {
        self.inventory
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|s| (s.generation, s.snapshot.clone()))
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, ts!(tr: "Aramadan önce cihazları tarayın.", en: "Scan the devices before searching.")))
    }

    /// Numbers a scan when its request arrives: 1, 2, 3, ... The UI shows the scan it
    /// started last, so a result is kept only if no later-started scan's result is stored
    /// (ARCHITECTURE.md 17): overlapping scans can finish in either order.
    pub fn begin_scan(&self) -> u64 {
        self.scans_started.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Stores the result of scan `generation` unless the stored one comes from a scan that
    /// started later. Returns whether it was stored. The search results of the replaced
    /// scan move to this one for every device whose installed driver did not change
    /// (`SearchState::carry_over`), so the rescan after an install keeps them.
    pub fn store_snapshot(&self, generation: u64, snapshot: InventorySnapshot) -> bool {
        let mut stored = self
            .inventory
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(old) = stored.as_ref() {
            if old.generation > generation {
                return false;
            }
            self.search
                .carry_over((old.generation, &old.snapshot), (generation, &snapshot));
        }
        *stored = Some(Stored {
            generation,
            snapshot,
        });
        true
    }

    /// The devices of scan `generation` as the list shows them, with the results of the
    /// latest searches that the rescan kept.
    pub fn with_search_results(
        &self,
        generation: u64,
        mut snapshot: InventorySnapshot,
    ) -> InventorySnapshot {
        snapshot.devices = snapshot
            .devices
            .into_iter()
            .map(|v| self.search.view(generation, v))
            .collect();
        snapshot
    }

    /// What `plan_*` and `execute_plan` read: a copy of the stored snapshot.
    pub fn plan_snapshot(&self) -> Option<(u64, InventorySnapshot)> {
        self.inventory
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|s| (s.generation, s.snapshot.clone()))
    }

    /// The `PlanWorld` over a snapshot copy from `plan_snapshot`.
    pub fn world<'a>(&'a self, snapshot: &'a Option<(u64, InventorySnapshot)>) -> PlanWorld<'a> {
        PlanWorld {
            snapshot: snapshot.as_ref().map(|(g, s)| (*g, s)),
            search: &self.search,
        }
    }

    /// `Busy` while an install, rollback or backup deletion runs: new plans wait for it
    /// (ARCHITECTURE.md 17). Scans and searches take an [`Activity`] instead.
    pub fn ensure_no_job(&self) -> Result<(), AppError> {
        if self
            .activity
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .job
        {
            return Err(busy_job());
        }
        Ok(())
    }

    /// Marks a scan or a search as running, or refuses with `Busy` while a job runs. The
    /// check and the mark happen under one lock, so a job cannot start between them.
    pub fn begin_activity(&self, kind: ActivityKind) -> Result<Activity<'_>, AppError> {
        let mut now = self.activity.lock().unwrap_or_else(PoisonError::into_inner);
        match kind {
            ActivityKind::Job if now.job || now.scans > 0 || now.searches > 0 => {
                return Err(AppError::new(
                    ErrorCode::Busy,
                    ts!(tr: "Tarama ya da arama bitene kadar bekleyin.", en: "Wait until the scan or search finishes."),
                ));
            }
            ActivityKind::Scan | ActivityKind::Search if now.job => return Err(busy_job()),
            ActivityKind::Job => now.job = true,
            ActivityKind::Scan => now.scans += 1,
            ActivityKind::Search => now.searches += 1,
        }
        Ok(Activity { state: self, kind })
    }

    /// One device of the stored snapshot, with the candidates of the latest search that
    /// covered it and the vendor and companion-software links for it; `NotFound` before
    /// the first scan or when the device is not in it.
    pub fn device_detail(&self, id: &DeviceId) -> Result<DeviceDetail, AppError> {
        let stored = self
            .inventory
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let mut detail = self
            .search
            .device_detail(stored.as_ref().map(|s| (s.generation, &s.snapshot)), id)?;
        if let Some(s) = stored.as_ref() {
            let registry = self.sources.read().unwrap_or_else(PoisonError::into_inner);
            let companion = dm_sources::companion_links(&detail.view.device);
            let mut shown = links::device_links(
                &detail.view.device,
                &s.snapshot.system,
                &self.settings(),
                &registry.link_sources(),
                &companion,
            );
            shown.retain(|l| !detail.view.links.iter().any(|d| d.id == l.id));
            detail.view.links.extend(shown);
        }
        self.remember_links(&detail.view.links);
        Ok(detail)
    }

    fn remember_links(&self, shown: &[VendorLink]) {
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        for link in shown {
            links.retain(|(id, _)| id != &link.id);
            links.push((link.id.clone(), link.url.clone()));
        }
        let excess = links.len().saturating_sub(MAX_REMEMBERED_LINKS);
        links.drain(..excess);
    }

    /// The URL of a link a device detail showed. `open_link` checks it again against the
    /// allow-list before it opens anything.
    pub fn link_url(&self, id: &LinkId) -> Option<String> {
        self.links
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(shown, _)| shown == id)
            .map(|(_, url)| url.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::{
        device::{DevNodeState, Device, DeviceCategory},
        error::{ErrorCode, PlatformError},
        ipc::ScanOptions,
        platform::{
            Budget, DriverStoreSearch, StoreDriver, WindowsUpdateAgent, WuaDriverOffer, WuaQuery,
        },
        system::{Arch, FormFactor, OemVendor, OsInfo, SystemInfo, UpdatePolicy},
    };
    use dm_pipeline::inventory;
    use dm_sources::{PlatformServices, RegistryConfig};

    use super::*;

    /// Never called: these tests store snapshots directly.
    struct NoHardware;

    impl HardwareInventory for NoHardware {
        fn system_info(&self) -> Result<SystemInfo, PlatformError> {
            unreachable!("not used by these tests")
        }
        fn devices(&self, _: &ScanOptions) -> Result<Vec<Device>, PlatformError> {
            unreachable!("not used by these tests")
        }
    }

    struct NoPlatform;

    impl WindowsUpdateAgent for NoPlatform {
        fn search_drivers(
            &self,
            _: &WuaQuery,
            _: &Budget,
        ) -> Result<Vec<WuaDriverOffer>, PlatformError> {
            unreachable!("not used by these tests")
        }
    }

    impl DriverStoreSearch for NoPlatform {
        fn compatible_drivers(
            &self,
            _: &DeviceId,
            _: &Budget,
        ) -> Result<Vec<StoreDriver>, PlatformError> {
            unreachable!("not used by these tests")
        }
    }

    pub(crate) fn state() -> AppState {
        let sources = SourceRegistry::new(
            PlatformServices {
                windows_update: Arc::new(NoPlatform),
                driver_store: Arc::new(NoPlatform),
            },
            RegistryConfig {
                catalog_concurrency: 1,
                ..RegistryConfig::default()
            },
        )
        .unwrap();
        // Real platform parts that these tests never call: building them has no effect.
        let jobs = crate::jobs(None, Arc::new(dm_windows::WindowsPackageVerifier::new())).unwrap();
        let assistant = Assistant::new(Arc::new(
            dm_assistant::NetTransport::new(dm_sources::allowlist()).unwrap(),
        ));
        AppState::new(
            Arc::new(NoHardware),
            sources,
            jobs,
            None,
            assistant,
            Arc::new(crate::assistant::tests::MemorySecrets::default()),
        )
    }

    #[test]
    fn the_language_follows_the_setting_then_windows() {
        let mut state = state();
        state.windows_turkish = true;
        assert_eq!(state.language(), Language::Tr);
        state.windows_turkish = false;
        assert_eq!(state.language(), Language::En);
        state.settings.write().unwrap().language = Some(Language::Tr);
        assert_eq!(state.language(), Language::Tr);
    }

    #[test]
    fn the_language_cannot_change_while_a_job_or_search_runs() {
        let mut state = state();
        state.windows_turkish = true;
        let english = Settings {
            language: Some(Language::En),
            ..Settings::default()
        };
        let turkish = Settings {
            language: Some(Language::Tr),
            ..Settings::default()
        };
        assert!(state.check_language_change(&english).is_ok());
        {
            let _search = state.begin_activity(ActivityKind::Search).unwrap();
            assert_eq!(
                state.check_language_change(&english).unwrap_err().code,
                ErrorCode::Busy
            );
            // The same language, chosen instead of followed, is no change.
            assert!(state.check_language_change(&turkish).is_ok());
        }
        {
            let _job = state.begin_activity(ActivityKind::Job).unwrap();
            assert_eq!(
                state.check_language_change(&english).unwrap_err().code,
                ErrorCode::Busy
            );
        }
        assert!(state.check_language_change(&english).is_ok());
    }

    #[test]
    fn without_a_data_folder_the_settings_are_the_defaults() {
        let state = state();
        assert_eq!(state.settings(), Settings::default());
        assert!(!state.settings().privacy_notice_accepted);
        assert_eq!(state.snapshot().unwrap_err().code, ErrorCode::NotFound);
    }

    /// A snapshot with one present, started device per ID, built as `scan_devices` builds
    /// it.
    fn snapshot(taken_at: &str, ids: &[&str]) -> InventorySnapshot {
        let devices = ids.iter().map(|id| device(id)).collect();
        inventory::snapshot(taken_at.to_owned(), system(), devices)
    }

    fn device(id: &str) -> Device {
        Device {
            id: DeviceId(id.to_owned()),
            name: id.to_owned(),
            manufacturer: None,
            class_name: Some("System".to_owned()),
            class_description: None,
            class_guid: None,
            category: DeviceCategory::from_class_name("System"),
            hardware_ids: Vec::new(),
            compatible_ids: Vec::new(),
            state: DevNodeState {
                present: true,
                started: true,
                disabled: false,
                problem: None,
                problem_status: None,
                hidden: false,
                raw_device_ok: false,
            },
            driver: None,
            location: None,
            parent: None,
        }
    }

    fn system() -> SystemInfo {
        SystemInfo {
            manufacturer: None,
            product_name: None,
            product_version: None,
            sku: None,
            family: None,
            baseboard_manufacturer: None,
            baseboard_product: None,
            bios_version: None,
            bios_release_date: None,
            chassis_type: None,
            form_factor: FormFactor::Unknown,
            oem: OemVendor::Other,
            os: OsInfo {
                product_name: "Windows 11 Pro".to_owned(),
                version: "10.0.26200".to_owned(),
                build: 26_200,
                ubr: 7000,
                display_version: None,
                native_arch: Arch::X64,
                process_arch: Arch::X64,
            },
            policy: UpdatePolicy::default(),
            memory_integrity: dm_core::system::MemoryIntegrity::Unknown,
            managed: false,
            read_only: false,
        }
    }
    fn id(s: &str) -> DeviceId {
        DeviceId(s.to_owned())
    }

    fn link(id: &str) -> VendorLink {
        VendorLink {
            id: LinkId(id.to_owned()),
            source: None,
            kind: dm_core::candidate::LinkKind::CompanionSoftware,
            label: id.to_owned(),
            url: format!("https://example.com/{id}"),
        }
    }

    #[test]
    fn shown_links_are_remembered_newest_last_up_to_the_cap() {
        let state = state();
        assert_eq!(state.link_url(&LinkId("a".into())), None);
        state.remember_links(&[link("a"), link("b")]);
        assert_eq!(
            state.link_url(&LinkId("a".into())).as_deref(),
            Some("https://example.com/a")
        );
        let many: Vec<VendorLink> = (0..MAX_REMEMBERED_LINKS)
            .map(|i| link(&format!("n{i}")))
            .collect();
        state.remember_links(&many);
        assert_eq!(state.link_url(&LinkId("a".into())), None);
        assert!(state.link_url(&LinkId("n0".into())).is_some());
    }

    #[test]
    fn a_job_excludes_scans_and_searches_and_waits_for_them() {
        let state = state();
        let scan = state.begin_activity(ActivityKind::Scan).unwrap();
        let search = state.begin_activity(ActivityKind::Search).unwrap();
        // Scans and searches may overlap each other, but not a job.
        let second = state.begin_activity(ActivityKind::Scan).unwrap();
        let busy = state.begin_activity(ActivityKind::Job).unwrap_err();
        assert_eq!(busy.code, ErrorCode::Busy);
        drop((scan, search, second));

        let job = state.begin_activity(ActivityKind::Job).unwrap();
        for kind in [ActivityKind::Scan, ActivityKind::Search, ActivityKind::Job] {
            assert_eq!(
                state.begin_activity(kind).unwrap_err().code,
                ErrorCode::Busy
            );
        }
        assert_eq!(state.ensure_no_job().unwrap_err().code, ErrorCode::Busy);
        drop(job);
        assert!(state.ensure_no_job().is_ok());
        assert!(state.begin_activity(ActivityKind::Scan).is_ok());
    }

    #[test]
    fn generations_count_up_from_one() {
        let state = state();
        assert_eq!(state.begin_scan(), 1);
        assert_eq!(state.begin_scan(), 2);
    }

    #[test]
    fn an_older_scan_finishing_last_does_not_replace_the_newer_one() {
        let state = state();
        let older = state.begin_scan();
        let newer = state.begin_scan();
        assert!(state.store_snapshot(newer, snapshot("newer", &["ROOT\\NEW\\0000"])));
        assert!(!state.store_snapshot(older, snapshot("older", &["ROOT\\OLD\\0000"])));
        assert!(state.device_detail(&id("ROOT\\NEW\\0000")).is_ok());
        let err = state.device_detail(&id("ROOT\\OLD\\0000")).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }

    #[test]
    fn a_newer_scan_replaces_an_older_one() {
        let state = state();
        let older = state.begin_scan();
        let newer = state.begin_scan();
        assert!(state.store_snapshot(older, snapshot("older", &["ROOT\\OLD\\0000"])));
        assert!(state.store_snapshot(newer, snapshot("newer", &["ROOT\\NEW\\0000"])));
        assert!(state.device_detail(&id("ROOT\\NEW\\0000")).is_ok());
        assert_eq!(
            state
                .device_detail(&id("ROOT\\OLD\\0000"))
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn detail_before_any_scan_is_not_found() {
        let err = state().device_detail(&id("ROOT\\NEW\\0000")).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }

    #[test]
    fn detail_finds_a_device_case_insensitively_and_misses_others() {
        let state = state();
        let generation = state.begin_scan();
        state.store_snapshot(
            generation,
            snapshot("t", &["PCI\\VEN_8086&DEV_1234\\3&ABC&0&10"]),
        );
        let detail = state
            .device_detail(&id("pci\\ven_8086&dev_1234\\3&abc&0&10"))
            .unwrap();
        assert_eq!(
            detail.view.device.id.0,
            "PCI\\VEN_8086&DEV_1234\\3&ABC&0&10"
        );
        let err = state
            .device_detail(&id("PCI\\VEN_8086&DEV_9999\\0"))
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
}
