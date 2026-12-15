//! Fakes for the plan and job tests: a source, a searched world, and every platform
//! service a job uses. Test-only.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use dm_core::{
    candidate::{DriverCandidate, InstallMethod, PackageRef, Verdict},
    device::Device,
    error::{AppError, ErrorCode, InstallError, PlatformError, SourceError, VerifyError},
    helper_proto::{HelperItem, HelperJob, HelperResult},
    ids::{CandidateId, DeviceId, SourceId},
    ipc::{DeviceDetail, DeviceView, InventorySnapshot, RestoreStatus, SearchRequest},
    job::{InstallReport, ItemDoneEvent, ItemOutcome, JobEvent, JobStage, JobStarted, StageEvent},
    platform::{
        DiskSpace, HelperLauncher, OracleMatch, PackageVerification, PackageVerifier,
        RankingOracle, RestorePoints,
    },
    search::{CoverageState, SourceCoverage},
    settings::Settings,
    signature::{SignatureInfo, SignatureKind},
    source::{
        CandidateDraft, DeviceResult, DriverSource, SearchOutcome, SearchSink, SourceDescriptor,
        SourceQuery,
    },
    system::SystemInfo,
};
use dm_net::DownloadProgress;
use sha2::{Digest, Sha256};

use crate::{
    fetch::{DownloadJob, DownloadedPackage, PackageDownloader},
    inf, inventory,
    matching::tests::system,
    plan::PlanWorld,
    search::{SearchConfig, SearchInput, SearchState},
};

/// An INF template; `NAME` becomes the package name.
pub(crate) const SAMPLE_INF: &str = "[Version]\r\n\
Signature = \"$WINDOWS NT$\"\r\n\
Class = Net\r\n\
ClassGuid = {4d36e972-e325-11ce-bfc1-08002be10318}\r\n\
Provider = %Vendor%\r\n\
CatalogFile = NAME.cat\r\n\
DriverVer = 05/04/2026,10.75.425.2026\r\n\
\r\n\
[SourceDisksNames]\r\n\
1 = %Disk%,,,\r\n\
\r\n\
[SourceDisksFiles]\r\n\
NAME.sys = 1,x64\r\n\
\r\n\
[Strings]\r\n\
Vendor = \"Realtek\"\r\n\
Disk = \"Driver disk\"\r\n";

/// Writes `<dir>\<name>.inf`, `<name>.cat` and `x64\<name>.sys`; returns the INF path.
pub(crate) fn write_package(dir: &Path, name: &str, template: &str) -> PathBuf {
    fs::create_dir_all(dir.join("x64")).unwrap();
    let inf = dir.join(format!("{name}.inf"));
    fs::write(&inf, template.replace("NAME", name)).unwrap();
    fs::write(dir.join(format!("{name}.cat")), format!("catalog {name}")).unwrap();
    fs::write(
        dir.join("x64").join(format!("{name}.sys")),
        format!("MZ {name}"),
    )
    .unwrap();
    inf
}

/// The files of a package as a cabinet, with paths relative to `dir`.
pub(crate) fn package_cab(name: &str, template: &str) -> Vec<u8> {
    let inf = template.replace("NAME", name);
    let cat = format!("catalog {name}");
    let sys = format!("MZ {name}");
    crate::extract::tests::cabinet(&[
        (&format!("{name}.inf"), inf.as_bytes()),
        (&format!("{name}.cat"), cat.as_bytes()),
        (&format!("x64\\{name}.sys"), sys.as_bytes()),
    ])
}

pub(crate) fn signature(kind: SignatureKind) -> SignatureInfo {
    SignatureInfo {
        kind,
        signer: Some("Microsoft Windows Hardware Compatibility Publisher".into()),
        issuer: None,
        cert_sha256: None,
        signed_at: None,
        ekus: Vec::new(),
    }
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

// ---- Sources and a searched world ------------------------------------------------------

fn descriptor(id: SourceId) -> SourceDescriptor {
    let (name, tier, priority) = match id {
        SourceId::WindowsUpdate => ("Windows Update", dm_core::source::TrustTier::OfficialApi, 1),
        SourceId::MicrosoftUpdateCatalog => (
            "Microsoft Update Catalog",
            dm_core::source::TrustTier::FragileScrape,
            1,
        ),
        SourceId::DriverStore => ("Driver Store", dm_core::source::TrustTier::LocalCopy, 4),
        _ => ("Vendor", dm_core::source::TrustTier::OfficialCatalog, 3),
    };
    SourceDescriptor {
        id,
        name,
        tier,
        priority,
        sends: dm_core::lang::Text::same(""),
    }
}

/// A source with fixed drafts per device and fixed `resolve_package` answers.
pub(crate) struct FakeSource {
    id: SourceId,
    drafts: HashMap<String, Vec<CandidateDraft>>,
    /// `None` = the lookup fails.
    pub resolve: Mutex<HashMap<String, Option<Option<PackageRef>>>>,
    pub resolved: Mutex<Vec<String>>,
}

impl FakeSource {
    pub(crate) fn new(id: SourceId) -> Self {
        Self {
            id,
            drafts: HashMap::new(),
            resolve: Mutex::new(HashMap::new()),
            resolved: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn with(mut self, device: &Device, drafts: Vec<CandidateDraft>) -> Self {
        let drafts = drafts
            .into_iter()
            .map(|d| CandidateDraft {
                device_id: device.id.clone(),
                ..d
            })
            .collect();
        self.drafts.insert(device.id.0.to_uppercase(), drafts);
        self
    }

    pub(crate) fn resolving(self, key: &str, answer: Option<Option<PackageRef>>) -> Self {
        self.set_resolve(key, answer);
        self
    }

    /// Changes a `resolve_package` answer, also after the search.
    pub(crate) fn set_resolve(&self, key: &str, answer: Option<Option<PackageRef>>) {
        self.resolve.lock().unwrap().insert(key.into(), answer);
    }
}

#[async_trait]
impl DriverSource for FakeSource {
    fn descriptor(&self) -> SourceDescriptor {
        descriptor(self.id)
    }

    fn applies_to(&self, _: &SystemInfo) -> bool {
        true
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        for d in query.devices {
            let drafts = self
                .drafts
                .get(&d.id.0.to_uppercase())
                .cloned()
                .unwrap_or_default();
            sink.device_done(DeviceResult {
                device_id: d.id.clone(),
                coverage: SourceCoverage {
                    too_many_results: false,
                    source: self.id,
                    state: CoverageState::Complete,
                    results: drafts.len() as u32,
                    queries: Vec::new(),
                    checked_at: Some(crate::now_rfc3339()),
                    data_as_of: None,
                },
                drafts,
            });
        }
        Ok(SearchOutcome::default())
    }

    async fn resolve_package(&self, source_key: &str) -> Result<Option<PackageRef>, SourceError> {
        self.resolved.lock().unwrap().push(source_key.to_owned());
        let answer = self.resolve.lock().unwrap().get(source_key).cloned();
        match answer {
            Some(Some(answer)) => Ok(answer),
            Some(None) => Err(SourceError::Unavailable("catalog down".into())),
            None => Ok(None),
        }
    }
}

pub(crate) fn snapshot(devices: Vec<Device>) -> InventorySnapshot {
    inventory::snapshot("2026-12-15T10:00:00Z".into(), system(), devices)
}

/// A scanned and searched backend state.
pub(crate) struct World {
    pub search: SearchState,
    pub snapshot: InventorySnapshot,
    pub generation: u64,
    pub sources: Vec<Arc<dyn DriverSource>>,
}

impl World {
    pub(crate) fn plan_world(&self) -> PlanWorld<'_> {
        PlanWorld {
            snapshot: Some((self.generation, &self.snapshot)),
            search: &self.search,
        }
    }

    /// The device as the snapshot lists it (status before any search).
    pub(crate) fn view(&self, id: &DeviceId) -> DeviceView {
        self.snapshot
            .devices
            .iter()
            .find(|v| &v.device.id == id)
            .cloned()
            .unwrap()
    }

    /// The device as the list shows it after the search and any job.
    pub(crate) fn view_after(&self, id: &DeviceId) -> DeviceView {
        self.search.view(self.generation, self.view(id))
    }

    pub(crate) fn detail(&self, id: &DeviceId) -> DeviceDetail {
        self.search
            .device_detail(Some((self.generation, &self.snapshot)), id)
            .unwrap()
    }
}

/// Scans `devices` and searches them with `sources`.
pub(crate) async fn searched(devices: Vec<Device>, sources: Vec<FakeSource>) -> World {
    searched_with(devices, sources.into_iter().map(Arc::new).collect()).await
}

/// Like `searched`, with sources the test keeps a handle on.
pub(crate) async fn searched_with(devices: Vec<Device>, sources: Vec<Arc<FakeSource>>) -> World {
    let snapshot = snapshot(devices);
    let sources: Vec<Arc<dyn DriverSource>> = sources
        .into_iter()
        .map(|s| s as Arc<dyn DriverSource>)
        .collect();
    let search = SearchState::new();
    search
        .run(
            SearchInput {
                snapshot: snapshot.clone(),
                generation: 1,
                settings: Settings {
                    privacy_notice_accepted: true,
                    ..Settings::default()
                },
                sources: sources.clone(),
                request: SearchRequest::default(),
                config: SearchConfig {
                    grace: Duration::from_millis(50),
                    ..SearchConfig::default()
                },
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    World {
        search,
        snapshot,
        generation: 1,
        sources,
    }
}

/// A plain candidate for ordering tests.
pub(crate) fn candidate(id: &str, source: SourceId) -> DriverCandidate {
    DriverCandidate {
        id: CandidateId::from(id),
        device_id: DeviceId::from(r"PCI\X\1"),
        source,
        trust: dm_core::source::TrustTier::OfficialCatalog,
        title: "Driver".into(),
        provider: None,
        version: None,
        date: None,
        matched: None,
        os_applicability: None,
        arch: None,
        inf_class: None,
        optional: false,
        package: None,
        install_method: InstallMethod::InfPackage,
        signature: SignatureKind::Whql,
        estimated_rank: None,
        verdict: Verdict::BetterRank,
        risks: Vec::new(),
        reasons: Vec::new(),
        not_applicable: None,
        os_label_class: None,
        hidden_by_default: false,
        data_as_of: None,
        checked_at: None,
    }
}

// ---- Platform services ------------------------------------------------------------------

/// Reads the INF's catalog name and `[SourceDisksFiles]` (`name = disk,subdir`); every
/// listed file must exist next to the INF.
pub(crate) struct FakeVerifier {
    pub catalog_kind: SignatureKind,
    /// What `verify_file` returns for a container; `None` = an error.
    pub file_kind: Option<SignatureKind>,
    /// `verify_driver_package` refuses with `Untrusted` when set.
    pub package_error: Option<String>,
}

impl Default for FakeVerifier {
    fn default() -> Self {
        Self {
            catalog_kind: SignatureKind::Whql,
            file_kind: Some(SignatureKind::Unsigned),
            package_error: None,
        }
    }
}

fn source_disks_files(text: &str) -> Vec<PathBuf> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line.to_ascii_lowercase().starts_with("[sourcedisksfiles");
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((name, rest)) = line.split_once('=') {
            let subdir = rest.split(',').nth(1).map(str::trim).unwrap_or_default();
            let name = name.trim();
            out.push(if subdir.is_empty() {
                PathBuf::from(name)
            } else {
                PathBuf::from(format!("{subdir}/{name}"))
            });
        }
    }
    out
}

impl PackageVerifier for FakeVerifier {
    fn verify_file(&self, path: &Path) -> Result<SignatureInfo, VerifyError> {
        match self.file_kind {
            Some(kind) => Ok(signature(kind)),
            None => Err(VerifyError::SignatureInvalid {
                file: path.display().to_string(),
                detail: "broken".into(),
            }),
        }
    }

    fn verify_driver_package(
        &self,
        inf_path: &Path,
        allow_attestation: bool,
    ) -> Result<PackageVerification, VerifyError> {
        if let Some(signer) = &self.package_error {
            return Err(VerifyError::Untrusted {
                file: "catalog".into(),
                signer: signer.clone(),
            });
        }
        if !self.catalog_kind.acceptable_for_inf(allow_attestation) {
            return Err(VerifyError::Untrusted {
                file: "catalog".into(),
                signer: format!("{:?}", self.catalog_kind),
            });
        }
        let text =
            inf::decode(&fs::read(inf_path).map_err(|e| VerifyError::Malformed(e.to_string()))?);
        let version = inf::parse_version(&text);
        let dir = inf_path.parent().unwrap();
        let catalog = dir.join(version.catalog_file.unwrap_or_default());
        let files = source_disks_files(&text);
        for f in std::iter::once(&catalog)
            .chain(files.iter().map(|f| dir.join(f)).collect::<Vec<_>>().iter())
        {
            if !f.exists() {
                return Err(VerifyError::NotInCatalog {
                    file: f.display().to_string(),
                    catalog: "catalog".into(),
                });
            }
        }
        Ok(PackageVerification {
            inf_path: inf_path.to_path_buf(),
            catalog_path: catalog,
            catalog_signature: signature(self.catalog_kind),
            files,
        })
    }
}

/// Answers per device (upper case) and INF file name (lower case; `*` = any INF).
#[derive(Default)]
pub(crate) struct FakeOracle {
    answers: HashMap<(String, String), OracleMatch>,
    failing: HashSet<String>,
    pub calls: AtomicU64,
}

impl FakeOracle {
    pub(crate) fn with(mut self, device: &DeviceId, inf: &str, found: OracleMatch) -> Self {
        self.answers
            .insert((device.0.to_uppercase(), inf.to_lowercase()), found);
        self
    }

    pub(crate) fn failing(mut self, device: &DeviceId) -> Self {
        self.failing.insert(device.0.to_uppercase());
        self
    }
}

impl RankingOracle for FakeOracle {
    fn rank(
        &self,
        device: &DeviceId,
        inf_path: &Path,
    ) -> Result<Option<OracleMatch>, PlatformError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let key = device.0.to_uppercase();
        if self.failing.contains(&key) {
            return Err(PlatformError {
                api: "SetupDiBuildDriverInfoList",
                code: 5,
                message: "access denied".into(),
            });
        }
        let name = inf_path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        Ok(self
            .answers
            .get(&(key.clone(), name))
            .or_else(|| self.answers.get(&(key, "*".into())))
            .cloned())
    }
}

pub(crate) type Script = Box<
    dyn Fn(&HelperJob, &mut dyn FnMut(JobEvent)) -> Result<HelperResult, InstallError>
        + Send
        + Sync,
>;

/// Records the jobs and answers with `script`.
pub(crate) struct FakeLauncher {
    pub jobs: Mutex<Vec<HelperJob>>,
    pub script: Script,
}

impl FakeLauncher {
    pub(crate) fn new(script: Script) -> Self {
        Self {
            jobs: Mutex::new(Vec::new()),
            script,
        }
    }

    /// Sends its own `Started`, a stage and `ItemDone` for its first item only, and installs
    /// every item.
    pub(crate) fn installing() -> Self {
        Self::new(Box::new(|job, on_event| {
            on_event(JobEvent::Started(JobStarted {
                job_id: job.job_id.clone(),
                dry_run: false,
            }));
            on_event(JobEvent::Stage(StageEvent {
                item: None,
                stage: JobStage::CreatingRestorePoint,
            }));
            on_event(JobEvent::Stage(StageEvent {
                item: Some(0),
                stage: JobStage::Installing,
            }));
            let outcome = |item: &HelperItem| match item {
                HelperItem::Install(o) => ItemOutcome::Installed(InstallReport {
                    published_inf: Some("oem77.inf".into()),
                    devices_updated: o.devices.clone(),
                    also_updated: Vec::new(),
                    reboot_required: true,
                }),
                HelperItem::Rollback(o) => ItemOutcome::RolledBack(InstallReport {
                    published_inf: None,
                    devices_updated: vec![o.device.clone()],
                    also_updated: Vec::new(),
                    reboot_required: false,
                }),
                _ => ItemOutcome::Skipped("done".into()),
            };
            on_event(JobEvent::ItemDone(ItemDoneEvent {
                item: 0,
                candidate: None,
                outcome: outcome(&job.items[0]),
            }));
            Ok(HelperResult {
                outcomes: job.items.iter().map(outcome).collect(),
                restore_point_sequence: Some(42),
                restore_point_reused: false,
            })
        }))
    }
}

impl HelperLauncher for FakeLauncher {
    fn run(
        &self,
        job: &HelperJob,
        on_event: &mut dyn FnMut(JobEvent),
        _cancel: &AtomicBool,
    ) -> Result<HelperResult, InstallError> {
        self.jobs.lock().unwrap().push(job.clone());
        (self.script)(job, on_event)
    }
}

/// Serves bytes per URL; records each request.
#[derive(Default)]
pub(crate) struct FakeDownloader {
    pub files: HashMap<String, Vec<u8>>,
    pub error: Option<AppError>,
    /// Sets the job's cancel flag during the download and answers `Cancelled`.
    pub cancel_during: bool,
    pub calls: Mutex<Vec<(SourceId, String)>>,
}

#[async_trait]
impl PackageDownloader for FakeDownloader {
    async fn download(
        &self,
        job: DownloadJob<'_>,
        progress: &mut (dyn FnMut(DownloadProgress) + Send),
    ) -> Result<DownloadedPackage, AppError> {
        self.calls
            .lock()
            .unwrap()
            .push((job.source, job.package.url.clone()));
        if self.cancel_during {
            job.cancel.store(true, Ordering::SeqCst);
            return Err(AppError::new(ErrorCode::Cancelled, "cancelled"));
        }
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let bytes = self
            .files
            .get(&job.package.url)
            .cloned()
            .ok_or_else(|| AppError::new(ErrorCode::SourceUnavailable, "not found"))?;
        let total = Some(bytes.len() as u64);
        progress(DownloadProgress {
            done_bytes: 0,
            total_bytes: total,
        });
        fs::write(job.dest, &bytes)
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
        progress(DownloadProgress {
            done_bytes: bytes.len() as u64,
            total_bytes: total,
        });
        Ok(DownloadedPackage {
            path: job.dest.to_path_buf(),
            size: bytes.len() as u64,
            sha256: sha256(&bytes),
        })
    }
}

pub(crate) struct FakeDisk(pub u64);

impl DiskSpace for FakeDisk {
    fn available_bytes(&self, _: &Path) -> Result<u64, PlatformError> {
        Ok(self.0)
    }
}

pub(crate) struct FakeRestore(pub Option<RestoreStatus>);

impl RestorePoints for FakeRestore {
    fn status(&self) -> Result<RestoreStatus, PlatformError> {
        self.0.clone().ok_or(PlatformError {
            api: "WMI SystemRestore",
            code: 5,
            message: "access denied".into(),
        })
    }

    fn begin(&self, _: &str) -> Result<dm_core::platform::RestorePointStart, InstallError> {
        unreachable!("the app never creates restore points")
    }

    fn end(&self, _: i64, _: bool) -> Result<(), InstallError> {
        unreachable!("the app never creates restore points")
    }
}
