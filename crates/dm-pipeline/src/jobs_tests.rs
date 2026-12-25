//! Job tests: every platform service is a fake (`testkit`); nothing is downloaded,
//! installed or elevated.

use std::sync::atomic::Ordering;

use dm_core::{
    candidate::PackageRef,
    error::InstallError,
    error::PlatformError,
    helper_proto::{HelperItem, HelperResult},
    history::HistoryAction,
    ids::DeviceId,
    job::{InstallReport, ItemDoneEvent},
    plan::RestorePointPlan,
    platform::OracleMatch,
    rank::DriverRank,
    signature::SignatureKind,
    source::CandidateDraft,
};

use super::*;
use crate::{
    history::tests::{entry, write_history},
    matching::tests::{draft, nic, nic_on_realtek},
    persist::tests::temp_dir,
    testkit::{
        self, FakeDisk, FakeDownloader, FakeLauncher, FakeOracle, FakeRestore, FakeSource,
        FakeVerifier, SAMPLE_INF, World, package_cab, sha256,
    },
};

const URL: &str = "https://catalog.s.download.windowsupdate.com/d/rt.cab";

struct Rig {
    jobs: Jobs,
    launcher: Arc<FakeLauncher>,
    downloader: Arc<FakeDownloader>,
    oracle: Arc<FakeOracle>,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Windows would choose this in-box driver next; `None`: nothing else matches.
struct FakeStore(Option<StoreDriver>);

impl DriverStoreSearch for FakeStore {
    fn compatible_drivers(
        &self,
        _device: &DeviceId,
        _budget: &Budget,
    ) -> Result<Vec<StoreDriver>, PlatformError> {
        Ok(self.0.iter().cloned().collect())
    }
}

struct Setup {
    oracle: FakeOracle,
    downloader: FakeDownloader,
    launcher: FakeLauncher,
    verifier: FakeVerifier,
    restore: Option<RestoreStatus>,
    free: u64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            oracle: FakeOracle::default(),
            downloader: serving(URL),
            launcher: FakeLauncher::installing(),
            verifier: FakeVerifier::default(),
            restore: Some(RestoreStatus {
                enabled: Some(true),
                last_created: None,
            }),
            free: u64::MAX,
        }
    }
}

fn serving(url: &str) -> FakeDownloader {
    FakeDownloader {
        files: HashMap::from([(url.to_owned(), package_cab("rt", SAMPLE_INF))]),
        ..FakeDownloader::default()
    }
}

fn rig(name: &str, setup: Setup) -> Rig {
    let dir = temp_dir(name);
    let launcher = Arc::new(setup.launcher);
    let downloader = Arc::new(setup.downloader);
    let oracle = Arc::new(setup.oracle);
    let jobs = Jobs::new(
        JobDeps {
            verifier: Arc::new(setup.verifier),
            oracle: Arc::clone(&oracle) as Arc<dyn RankingOracle>,
            restore_points: Arc::new(FakeRestore(setup.restore)),
            launcher: Arc::clone(&launcher) as Arc<dyn HelperLauncher>,
            disk: Arc::new(FakeDisk(setup.free)),
            downloader: Arc::clone(&downloader) as Arc<dyn PackageDownloader>,
            store: Arc::new(FakeStore(None)),
        },
        JobPaths {
            work_dir: dir.join("work"),
            history_file: dir.join("history.jsonl"),
            log_dirs: vec![
                dir.join("logs").join("app"),
                dir.join("logs").join("helper"),
            ],
        },
    );
    Rig {
        jobs,
        launcher,
        downloader,
        oracle,
        dir,
    }
}

fn recorder() -> (JobSink, Arc<Mutex<Vec<JobEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    (Arc::new(move |e| sink.lock().unwrap().push(e)), events)
}

fn confirm(plan: &InstallPlan) -> Confirmation {
    Confirmation {
        plan_id: plan.id.clone(),
        fingerprint: plan.fingerprint.clone(),
        acknowledged_risks: plan.items.iter().flat_map(|i| i.risks.clone()).collect(),
        proceed_without_restore_point: false,
    }
}

fn package(url: &str) -> PackageRef {
    PackageRef {
        url: url.into(),
        file_name: "rt.cab".into(),
        size_bytes: None,
        hashes: Vec::new(),
        format: PackageFormat::Cab,
    }
}

/// A Catalog result for `device`: confirmed (`windows_rank`) or to be confirmed.
fn catalog_draft(
    device: &Device,
    key: &str,
    confirmed: bool,
    with_package: bool,
) -> CandidateDraft {
    let mut d = draft(key);
    d.matched_id = Some(device.hardware_ids[0].clone());
    d.package = with_package.then(|| package(URL));
    if confirmed {
        d.windows_rank = Some(DriverRank(0x00FF_0000));
    }
    d
}

fn better() -> OracleMatch {
    OracleMatch {
        rank: DriverRank(0x00FF_0000),
        matched_id: "PCI\\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15".into(),
        version: Some("10.75.425.2026".parse().unwrap()),
        date: dm_core::version::DriverDate::new(2026, 5, 4),
        provider: Some("Realtek".into()),
    }
}

fn other(id: &str) -> Device {
    let mut d = nic_on_realtek();
    d.id = DeviceId::from(id);
    d.hardware_ids = vec![format!("{id}-hw")];
    d.compatible_ids = Vec::new();
    d
}

async fn run(
    rig: &Rig,
    world: &World,
    plan: &InstallPlan,
) -> (Result<JobSummary, AppError>, Vec<JobEvent>) {
    let (sink, events) = recorder();
    let summary = rig
        .jobs
        .execute_plan(world.plan_world(), &world.sources, confirm(plan), sink)
        .await;
    let events = events.lock().unwrap().clone();
    (summary, events)
}

fn item_done(events: &[JobEvent]) -> Vec<(u32, ItemOutcome)> {
    events
        .iter()
        .filter_map(|e| match e {
            JobEvent::ItemDone(d) => Some((d.item, d.outcome.clone())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_dry_run_confirms_a_candidate_and_updates_the_stored_one() {
    let device = nic_on_realtek();
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&device, vec![catalog_draft(&device, "upd-1", false, false)])
        .resolving("upd-1", Some(Some(package(URL))));
    let world = testkit::searched(vec![device.clone()], vec![catalog]).await;
    let candidate = world.detail(&device.id).candidates[0].clone();
    assert_eq!(candidate.verdict, Verdict::NeedsPackage);
    assert_eq!(candidate.checked_at, None);
    let rig = rig(
        "jobs-dry",
        Setup {
            oracle: FakeOracle::default().with(&device.id, "rt.inf", better()),
            ..Setup::default()
        },
    );

    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![candidate.id.clone()],
                dry_run: true,
            },
        )
        .await
        .unwrap();
    assert!(plan.dry_run);
    assert!(!plan.needs_elevation);
    assert_eq!(plan.restore_point, RestorePointPlan::NotNeeded);

    let (summary, events) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert!(matches!(&events[0], JobEvent::Started(s) if s.dry_run && s.job_id == summary.job_id));
    let stages: Vec<JobStage> = events
        .iter()
        .filter_map(|e| match e {
            JobEvent::Stage(s) => Some(s.stage),
            _ => None,
        })
        .collect();
    assert_eq!(
        stages,
        [
            JobStage::Downloading,
            JobStage::Verifying,
            JobStage::Extracting,
            JobStage::VerifyingCatalog,
            JobStage::Ranking
        ]
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, JobEvent::Progress(p) if p.item == 0 && p.done_bytes > 0))
    );
    let ItemOutcome::WouldInstall(report) = &summary.outcomes[0] else {
        panic!("{:?}", summary.outcomes);
    };
    assert_eq!(report.devices, vec![device.id.clone()]);
    assert!(report.also_affected.is_empty());
    assert_eq!(report.verdict, Verdict::BetterRank);
    assert_eq!(report.signature.kind, SignatureKind::Whql);
    assert_eq!(item_done(&events), vec![(0, summary.outcomes[0].clone())]);
    // Nothing was elevated, and the work folder is gone.
    assert!(rig.launcher.jobs.lock().unwrap().is_empty());
    assert!(!rig.dir.join("work").join(&summary.job_id.0).exists());

    // The stored candidate is confirmed before execute_plan returns.
    let after = world.detail(&device.id).candidates[0].clone();
    assert_eq!(after.verdict, Verdict::BetterRank);
    assert_eq!(after.signature, SignatureKind::Whql);
    assert!(after.checked_at.is_some());
    assert_eq!(after.package, Some(package(URL)));
    assert!(after.is_installable());
    assert_eq!(
        world.view_after(&device.id).status,
        dm_core::device::DeviceStatus::UpdateAvailable
    );
    assert_eq!(world.view_after(&device.id).best_candidate, Some(after.id));

    // A plan is used once.
    let (again, _) = run(&rig, &world, &plan).await;
    assert_eq!(again.unwrap_err().code, ErrorCode::NotFound);
}

#[tokio::test]
async fn installs_go_to_the_helper_with_plan_indexes() {
    let first = nic_on_realtek();
    let second = other(r"PCI\VEN_10EC&DEV_8168\second");
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&first, vec![catalog_draft(&first, "a", true, true)])
        .with(&second, vec![catalog_draft(&second, "b", true, true)]);
    let world = testkit::searched(vec![first.clone(), second.clone()], vec![catalog]).await;
    let a = world.detail(&first.id).candidates[0].clone();
    let b = world.detail(&second.id).candidates[0].clone();
    assert!(a.is_installable() && b.is_installable());
    // The package has no driver for the first device; it fits the second.
    let rig = rig(
        "jobs-install",
        Setup {
            oracle: FakeOracle::default().with(&second.id, "rt.inf", better()),
            ..Setup::default()
        },
    );
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![a.id.clone(), b.id.clone()],
                dry_run: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(plan.restore_point, RestorePointPlan::WillCreate);
    assert!(plan.needs_elevation);

    let (summary, events) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, JobEvent::Started(_)))
            .count(),
        1
    );
    assert!(matches!(&events[0], JobEvent::Started(s) if !s.dry_run));
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Blocked(e) if e.code == ErrorCode::RankNotBetter)
    );
    assert!(
        matches!(&summary.outcomes[1], ItemOutcome::Installed(r) if r.published_inf.as_deref() == Some("oem77.inf"))
    );
    assert!(summary.reboot_required);
    assert_eq!(summary.restore_point_sequence, Some(42));
    // The helper's item 0 is plan item 1; its ItemDone is forwarded once.
    assert!(events.iter().any(|e| matches!(
        e,
        JobEvent::Stage(StageEvent {
            item: Some(1),
            stage: JobStage::Installing
        })
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        JobEvent::Stage(StageEvent {
            item: None,
            stage: JobStage::AwaitingElevation
        })
    )));
    let done = item_done(&events);
    assert_eq!(done.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);

    let jobs = rig.launcher.jobs.lock().unwrap().clone();
    assert_eq!(jobs.len(), 1);
    let job = &jobs[0];
    assert_eq!(job.protocol, HELPER_PROTOCOL_VERSION);
    assert_eq!(job.job_id, summary.job_id);
    assert_eq!(
        job.restore_point_description,
        "Driver Manager: 2 sürücü kurulumu"
    );
    assert_eq!(job.items.len(), 1);
    let HelperItem::Install(order) = &job.items[0] else {
        panic!("{job:?}");
    };
    assert_eq!(order.candidate_id, b.id);
    assert_eq!(order.inf, "rt.inf");
    let paths: Vec<&str> = order.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["rt.inf", "rt.cat", "x64/rt.sys"]);
    assert_eq!(order.files[2].sha256, sha256(b"MZ rt"));
    assert!(Path::new(&order.source_dir).starts_with(rig.dir.join("work").join(&summary.job_id.0)));
    assert_eq!(order.expected_version, "10.75.425.2026".parse().unwrap());
    assert_eq!(
        order.expected_date,
        dm_core::version::DriverDate::new(2026, 5, 4).unwrap()
    );
    // The cabinet carries a timestamp, so compare with the bytes actually served.
    assert_eq!(order.package_sha256, sha256(&rig.downloader.files[URL]));
    assert_eq!(order.devices, vec![second.id.clone()]);
    assert_eq!(order.source, SourceId::MicrosoftUpdateCatalog);
    assert_eq!(order.acknowledged_risks, confirm(&plan).acknowledged_risks);
    // An install changes no stored verdict.
    assert_eq!(world.detail(&first.id).candidates[0].checked_at, None);
}

#[tokio::test]
async fn devices_the_plan_did_not_show_stop_the_item_and_teach_the_next_plan() {
    let device = nic_on_realtek();
    let neighbour = other(r"PCI\VEN_10EC&DEV_8168\neighbour");
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&device, vec![catalog_draft(&device, "a", true, true)]);
    let world = testkit::searched(vec![device.clone(), neighbour.clone()], vec![catalog]).await;
    let id = world.detail(&device.id).candidates[0].id.clone();
    let rig = rig(
        "jobs-changed",
        Setup {
            oracle: FakeOracle::default()
                .with(&device.id, "rt.inf", better())
                .with(&neighbour.id, "rt.inf", better()),
            ..Setup::default()
        },
    );
    let request = PlanRequest {
        candidates: vec![id.clone()],
        dry_run: false,
    };
    let plan = rig
        .jobs
        .plan_install(world.plan_world(), request.clone())
        .await
        .unwrap();
    assert!(plan.items[0].also_affected.is_empty());
    let (summary, _) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Blocked(e) if e.code == ErrorCode::PlanChanged)
    );
    assert!(rig.launcher.jobs.lock().unwrap().is_empty());

    // The next plan shows the device the oracle found, with its risk.
    let plan = rig
        .jobs
        .plan_install(world.plan_world(), request)
        .await
        .unwrap();
    assert_eq!(plan.items[0].also_affected, vec![neighbour.id.clone()]);
    assert!(plan.items[0].risks.contains(&RiskFlag::AffectsOtherDevices));
    let (summary, _) = run(&rig, &world, &plan).await;
    assert!(matches!(
        &summary.unwrap().outcomes[0],
        ItemOutcome::Installed(_)
    ));
}

#[tokio::test]
async fn confirmations_are_checked_and_one_job_runs_at_a_time() {
    let device = nic_on_realtek();
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&device, vec![catalog_draft(&device, "a", true, true)]);
    let world = testkit::searched(vec![device.clone()], vec![catalog]).await;
    let candidate = world.detail(&device.id).candidates[0].clone();
    let rig = rig(
        "jobs-confirm",
        Setup {
            restore: Some(RestoreStatus {
                enabled: Some(false),
                last_created: None,
            }),
            ..Setup::default()
        },
    );
    let request = PlanRequest {
        candidates: vec![candidate.id.clone()],
        dry_run: false,
    };
    let plan = rig
        .jobs
        .plan_install(world.plan_world(), request.clone())
        .await
        .unwrap();
    assert_eq!(plan.restore_point, RestorePointPlan::Disabled);
    let execute = |c: Confirmation| {
        let (sink, events) = recorder();
        let jobs = &rig.jobs;
        let world = &world;
        async move {
            let r = jobs
                .execute_plan(world.plan_world(), &world.sources, c, sink)
                .await;
            (r, events.lock().unwrap().len())
        }
    };
    // System Protection is off: consent is required, and nothing starts without it.
    let (r, sent) = execute(confirm(&plan)).await;
    assert_eq!(r.unwrap_err().code, ErrorCode::InvalidInput);
    assert_eq!(sent, 0);
    let (r, _) = execute(Confirmation {
        acknowledged_risks: Vec::new(),
        proceed_without_restore_point: true,
        ..confirm(&plan)
    })
    .await;
    assert_eq!(r.unwrap_err().code, ErrorCode::InvalidInput);
    let (r, _) = execute(Confirmation {
        fingerprint: "0".repeat(64),
        proceed_without_restore_point: true,
        ..confirm(&plan)
    })
    .await;
    assert_eq!(r.unwrap_err().code, ErrorCode::PlanChanged);

    // While a job runs, plans and other jobs are refused, and only its ID cancels it.
    {
        let (_slot, job_id, cancel) = rig.jobs.claim().unwrap();
        assert!(rig.jobs.is_running());
        let r = rig
            .jobs
            .plan_install(world.plan_world(), request.clone())
            .await;
        assert_eq!(r.unwrap_err().code, ErrorCode::Busy);
        let (r, _) = execute(Confirmation {
            proceed_without_restore_point: true,
            ..confirm(&plan)
        })
        .await;
        assert_eq!(r.unwrap_err().code, ErrorCode::Busy);
        assert_eq!(
            rig.jobs.cancel_job(&JobId::from("other")).unwrap_err().code,
            ErrorCode::NotFound
        );
        rig.jobs.cancel_job(&job_id).unwrap();
        assert!(cancel.load(Ordering::SeqCst));
    }
    assert!(!rig.jobs.is_running());

    // The state changed after the plan was shown: the candidate is no longer an offer.
    let view = world.view(&device.id);
    recheck::apply_check(
        &world.search,
        world.generation,
        &view,
        &CandidateCheck {
            candidate: Some(candidate.id.clone()),
            verdict: Some(Verdict::LowerRank),
            ..CandidateCheck::default()
        },
    )
    .unwrap();
    let (r, sent) = execute(Confirmation {
        proceed_without_restore_point: true,
        ..confirm(&plan)
    })
    .await;
    assert_eq!(r.unwrap_err().code, ErrorCode::PlanChanged);
    assert_eq!(sent, 0);
}

#[tokio::test]
async fn a_windows_update_result_without_a_public_download_is_skipped() {
    let device = with_missing(nic());
    let mut wu = draft("wu-1");
    wu.matched_id = Some(device.hardware_ids[0].clone());
    // During the search the Catalog lookup fails, so the result keeps `InfPackage`.
    let catalog =
        Arc::new(FakeSource::new(SourceId::MicrosoftUpdateCatalog).resolving("wu-1", None));
    let sources = vec![
        Arc::new(FakeSource::new(SourceId::WindowsUpdate).with(&device, vec![wu])),
        Arc::clone(&catalog),
    ];
    let world = testkit::searched_with(vec![device.clone()], sources).await;
    let candidate = world.detail(&device.id).candidates[0].clone();
    assert_eq!(candidate.install_method, InstallMethod::InfPackage);
    assert!(
        candidate.is_installable() || candidate.is_checkable(),
        "{candidate:?}"
    );
    // At job time the Catalog says there is no public entry.
    catalog.set_resolve("wu-1", Some(None));
    let rig = rig("jobs-wu", Setup::default());
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![candidate.id.clone()],
                dry_run: true,
            },
        )
        .await
        .unwrap();
    let (summary, _) = run(&rig, &world, &plan).await;
    assert_eq!(
        summary.unwrap().outcomes,
        [ItemOutcome::Skipped(windows_update_only().into())]
    );
    assert!(rig.downloader.calls.lock().unwrap().is_empty());
    let after = world.detail(&device.id).candidates[0].clone();
    assert_eq!(after.install_method, InstallMethod::WindowsUpdateOnly);
    assert!(!after.is_installable() && !after.is_checkable());
}

async fn dry_plan(rig: &Rig, world: &World, ids: &[CandidateId]) -> InstallPlan {
    let request = PlanRequest {
        candidates: ids.to_vec(),
        dry_run: true,
    };
    rig.jobs
        .plan_install(world.plan_world(), request)
        .await
        .unwrap()
}

fn with_missing(d: Device) -> Device {
    crate::status::tests::with_problem(d, 28)
}

#[tokio::test]
async fn failed_downloads_block_or_fail_and_a_cancel_ends_the_rest() {
    let first = nic_on_realtek();
    let second = other(r"PCI\VEN_10EC&DEV_8168\second");
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&first, vec![catalog_draft(&first, "a", true, true)])
        .with(&second, vec![catalog_draft(&second, "b", true, true)]);
    let world = testkit::searched(vec![first.clone(), second.clone()], vec![catalog]).await;
    let ids = vec![
        world.detail(&first.id).candidates[0].id.clone(),
        world.detail(&second.id).candidates[0].id.clone(),
    ];

    let mismatch = rig(
        "jobs-hash",
        Setup {
            downloader: FakeDownloader {
                error: Some(AppError::new(ErrorCode::HashMismatch, "hash")),
                ..FakeDownloader::default()
            },
            ..Setup::default()
        },
    );
    let plan = dry_plan(&mismatch, &world, &ids).await;
    let (summary, _) = run(&mismatch, &world, &plan).await;
    let outcomes = summary.unwrap().outcomes;
    assert!(
        outcomes
            .iter()
            .all(|o| matches!(o, ItemOutcome::Blocked(e) if e.code == ErrorCode::HashMismatch))
    );

    let full = rig(
        "jobs-full",
        Setup {
            free: 1 << 20,
            ..Setup::default()
        },
    );
    let plan = dry_plan(&full, &world, &ids).await;
    let (summary, _) = run(&full, &world, &plan).await;
    assert!(
        matches!(&summary.unwrap().outcomes[0], ItemOutcome::Failed(e) if e.code == ErrorCode::Platform)
    );
    assert!(full.downloader.calls.lock().unwrap().is_empty());

    let cancelled = rig(
        "jobs-cancel",
        Setup {
            downloader: FakeDownloader {
                cancel_during: true,
                ..FakeDownloader::default()
            },
            ..Setup::default()
        },
    );
    let plan = dry_plan(&cancelled, &world, &ids).await;
    let (summary, events) = run(&cancelled, &world, &plan).await;
    assert_eq!(
        summary.unwrap().outcomes,
        [ItemOutcome::Cancelled, ItemOutcome::Cancelled]
    );
    assert_eq!(item_done(&events).len(), 2);
    assert_eq!(cancelled.downloader.calls.lock().unwrap().len(), 1);

    // A container whose signature is not trusted is blocked before extraction.
    let untrusted = rig(
        "jobs-untrusted",
        Setup {
            verifier: FakeVerifier {
                file_kind: Some(SignatureKind::Untrusted),
                ..FakeVerifier::default()
            },
            ..Setup::default()
        },
    );
    let plan = dry_plan(&untrusted, &world, &ids).await;
    let (summary, events) = run(&untrusted, &world, &plan).await;
    assert!(
        matches!(&summary.unwrap().outcomes[0], ItemOutcome::Blocked(e) if e.code == ErrorCode::SignatureUntrusted)
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, JobEvent::Stage(s) if s.stage == JobStage::Extracting))
    );
    assert_eq!(untrusted.oracle.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn job_wide_helper_failures_end_every_helper_item() {
    let device = nic_on_realtek();
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&device, vec![catalog_draft(&device, "a", true, true)]);
    let world = testkit::searched(vec![device.clone()], vec![catalog]).await;
    let id = world.detail(&device.id).candidates[0].id.clone();
    let rig = rig(
        "jobs-denied",
        Setup {
            oracle: FakeOracle::default().with(&device.id, "rt.inf", better()),
            launcher: FakeLauncher::new(Box::new(|_, _| Err(InstallError::ElevationDenied))),
            ..Setup::default()
        },
    );
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![id],
                dry_run: false,
            },
        )
        .await
        .unwrap();
    let (summary, events) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Failed(e) if e.code == ErrorCode::ElevationDenied)
    );
    assert_eq!(item_done(&events).len(), 1);
    assert_eq!(summary.restore_point_sequence, None);
}

#[tokio::test]
async fn removals_and_reinstalls_go_to_the_helper() {
    let mut device = nic_on_realtek();
    let driver = device.driver.as_mut().unwrap();
    driver.version = Some("1.2.3.4".parse().unwrap());
    driver.date = dm_core::version::DriverDate::new(2024, 1, 2);
    let inf_name = driver.inf_name.clone();
    let world = testkit::searched(vec![device.clone()], Vec::new()).await;
    let rig = rig("jobs-remove", Setup::default());
    let request = |dry_run| DeviceDriverRequest {
        device: device.id.clone(),
        dry_run,
    };

    let plan = rig
        .jobs
        .plan_remove(world.plan_world(), request(false))
        .await
        .unwrap();
    assert_eq!(plan.items[0].kind, PlanItemKind::Remove);
    // The fake store has nothing else for the device.
    assert!(plan.items[0].risks.contains(&RiskFlag::NoOtherDriver));
    assert_eq!(plan.restore_point, RestorePointPlan::WillCreate);
    assert!(plan.needs_elevation);
    let (summary, _) = run(&rig, &world, &plan).await;
    summary.unwrap();
    let job = rig.launcher.jobs.lock().unwrap()[0].clone();
    assert_eq!(
        job.restore_point_description,
        "Driver Manager: sürücü kaldırma"
    );
    assert_eq!(
        job.items,
        [HelperItem::Remove(RemoveOrder {
            device: device.id.clone(),
            inf_name: inf_name.clone(),
            also_affected: Vec::new(),
            acknowledged_risks: confirm(&plan).acknowledged_risks,
        })]
    );

    let plan = rig
        .jobs
        .plan_reinstall(world.plan_world(), request(false))
        .await
        .unwrap();
    let (summary, _) = run(&rig, &world, &plan).await;
    summary.unwrap();
    let job = rig.launcher.jobs.lock().unwrap()[1].clone();
    assert_eq!(
        job.items,
        [HelperItem::Reinstall(ReinstallOrder {
            device: device.id.clone(),
            inf_name,
            acknowledged_risks: confirm(&plan).acknowledged_risks,
        })]
    );

    // A dry run never reaches the helper.
    for plan in [
        rig.jobs
            .plan_remove(world.plan_world(), request(true))
            .await
            .unwrap(),
        rig.jobs
            .plan_reinstall(world.plan_world(), request(true))
            .await
            .unwrap(),
    ] {
        let (summary, _) = run(&rig, &world, &plan).await;
        assert!(matches!(
            &summary.unwrap().outcomes[0],
            ItemOutcome::Skipped(_)
        ));
    }
    assert_eq!(rig.launcher.jobs.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn rollbacks_and_backup_deletions_go_to_the_helper() {
    let device = nic_on_realtek();
    let world = testkit::searched(vec![device.clone()], Vec::new()).await;
    let rig = rig("jobs-rollback", Setup::default());
    let mut installed = entry(
        "11111111-1111-4111-8111-111111111111",
        HistoryAction::Install,
        &device.id.0,
    );
    installed.backup_dir = Some("backups\\1".into());
    write_history(&rig.dir.join("history.jsonl"), &[installed.clone()]);

    let plan = rig
        .jobs
        .plan_rollback(
            world.plan_world(),
            RollbackRequest {
                history_id: installed.id.clone(),
                dry_run: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(plan.items[0].kind, PlanItemKind::Rollback);
    let (summary, _) = run(&rig, &world, &plan).await;
    assert!(matches!(
        &summary.unwrap().outcomes[0],
        ItemOutcome::RolledBack(_)
    ));
    let job = rig.launcher.jobs.lock().unwrap()[0].clone();
    assert_eq!(
        job.restore_point_description,
        "Driver Manager: 1 sürücüyü geri alma"
    );
    assert_eq!(
        job.items,
        [HelperItem::Rollback(RollbackOrder {
            history_id: installed.id.clone(),
            device: device.id.clone(),
            also_affected: Vec::new(),
            acknowledged_risks: confirm(&plan).acknowledged_risks,
        })]
    );

    // A dry-run rollback changes nothing.
    let plan = rig
        .jobs
        .plan_rollback(
            world.plan_world(),
            RollbackRequest {
                history_id: installed.id.clone(),
                dry_run: true,
            },
        )
        .await
        .unwrap();
    let (summary, _) = run(&rig, &world, &plan).await;
    assert!(matches!(
        &summary.unwrap().outcomes[0],
        ItemOutcome::Skipped(_)
    ));
    assert_eq!(rig.launcher.jobs.lock().unwrap().len(), 1);

    let plan = rig
        .jobs
        .plan_delete_backup(world.plan_world(), installed.id.clone())
        .await
        .unwrap();
    assert_eq!(plan.restore_point, RestorePointPlan::NotNeeded);
    assert!(plan.needs_elevation);
    let (summary, _) = run(&rig, &world, &plan).await;
    summary.unwrap();
    let job = rig.launcher.jobs.lock().unwrap()[1].clone();
    assert_eq!(
        job.items,
        [HelperItem::DeleteBackup(DeleteBackupOrder {
            history_id: installed.id.clone()
        })]
    );

    // History and logs through the same object.
    let all = rig
        .jobs
        .list_history(HistoryQuery::default())
        .await
        .unwrap();
    assert_eq!(all.len(), 1);
    assert!(
        rig.jobs
            .list_log(LogQuery::default())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(rig.jobs.restore_status().await.unwrap().enabled, Some(true));
}

#[test]
fn helper_events_are_mapped_to_plan_indexes() {
    let map = [3, 5];
    let stage = |item| {
        JobEvent::Stage(StageEvent {
            item,
            stage: JobStage::Staging,
        })
    };
    assert_eq!(map_helper_event(stage(Some(1)), &map), Some(stage(Some(5))));
    assert_eq!(map_helper_event(stage(None), &map), Some(stage(None)));
    assert_eq!(map_helper_event(stage(Some(2)), &map), None);
    let started = JobEvent::Started(JobStarted {
        job_id: JobId::from("x"),
        dry_run: false,
    });
    assert_eq!(map_helper_event(started, &map), None);
    let progress = JobEvent::Progress(ProgressEvent {
        item: 0,
        done_bytes: 1,
        total_bytes: None,
    });
    assert!(matches!(map_helper_event(progress, &map), Some(JobEvent::Progress(p)) if p.item == 3));
}

#[test]
fn oversized_jobs_are_refused_before_the_helper_starts() {
    let job = HelperJob {
        protocol: HELPER_PROTOCOL_VERSION,
        job_id: JobId::from("j"),
        restore_point_description: "d".into(),
        language: dm_core::lang::Language::Tr,
        proceed_without_restore_point: false,
        items: vec![HelperItem::DeleteBackup(DeleteBackupOrder {
            history_id: HistoryId::from("h"),
        })],
    };
    assert_eq!(check_job_size(&job, MAX_MESSAGE_BYTES), Ok(()));
    let e = check_job_size(&job, 10).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidInput);
    assert_eq!(e.message, job_too_large());
    let _ = HelperResult {
        outcomes: Vec::new(),
        restore_point_sequence: None,
        restore_point_reused: false,
    };
}

#[test]
fn restore_descriptions_and_old_work_folders() {
    let item = |kind| PlanItem {
        kind,
        candidate_id: None,
        history_id: None,
        title: String::new(),
        devices: Vec::new(),
        also_affected: Vec::new(),
        from: None,
        to: dm_core::plan::DriverSnapshot {
            inf_name: None,
            provider: None,
            version: None,
            date: None,
            signature: SignatureKind::Unknown,
        },
        install_method: InstallMethod::InfPackage,
        risks: Vec::new(),
    };
    let plan = |items| plan::finish(items, false, RestorePointPlan::WillCreate);
    assert_eq!(
        restore_description(&plan(vec![item(PlanItemKind::Install)])),
        "Driver Manager: 1 sürücü kurulumu"
    );
    assert_eq!(
        restore_description(&plan(vec![
            item(PlanItemKind::Install),
            item(PlanItemKind::Rollback)
        ])),
        "Driver Manager: 1 sürücü kurulumu, 1 sürücüyü geri alma"
    );

    let rig = rig("jobs-old", Setup::default());
    assert_eq!(rig.jobs.remove_old_work(), 0);
    fs::create_dir_all(rig.dir.join("work").join("fresh")).unwrap();
    assert_eq!(rig.jobs.remove_old_work(), 0);
    assert!(rig.dir.join("work").join("fresh").exists());
    assert_eq!(
        local_inf_path(r"C:\x\a.inf|Section"),
        PathBuf::from(r"C:\x\a.inf")
    );
    assert_eq!(local_inf_path(r"C:\x\a.inf"), PathBuf::from(r"C:\x\a.inf"));
}

#[tokio::test]
async fn items_the_helper_reported_keep_their_outcome_when_the_session_breaks() {
    let first = nic_on_realtek();
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&first, vec![catalog_draft(&first, "a", true, true)]);
    let world = testkit::searched(vec![first.clone()], vec![catalog]).await;
    let a = world.detail(&first.id).candidates[0].id.clone();
    // The helper installs item 0, reports it, then the pipe breaks before the result.
    let rig = rig(
        "jobs-broken-session",
        Setup {
            oracle: FakeOracle::default().with(&first.id, "rt.inf", better()),
            launcher: FakeLauncher::new(Box::new(|job, on_event| {
                let HelperItem::Install(order) = &job.items[0] else {
                    panic!("an install order");
                };
                on_event(JobEvent::ItemDone(ItemDoneEvent {
                    item: 0,
                    candidate: None,
                    outcome: ItemOutcome::Installed(InstallReport {
                        published_inf: Some("oem77.inf".into()),
                        devices_updated: order.devices.clone(),
                        also_updated: Vec::new(),
                        reboot_required: false,
                    }),
                }));
                Err(InstallError::Helper("the pipe closed".into()))
            })),
            ..Setup::default()
        },
    );
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![a],
                dry_run: false,
            },
        )
        .await
        .unwrap();
    let (summary, events) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    // The summary agrees with the live event and the helper's history, not with the error.
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Installed(_)),
        "{:?}",
        summary.outcomes
    );
    let done = item_done(&events);
    assert_eq!(done.len(), 1, "reported once");
    assert!(matches!(&done[0], (0, ItemOutcome::Installed(_))));
}

#[tokio::test]
async fn a_package_of_another_version_than_the_plan_showed_is_not_installed() {
    let device = nic_on_realtek();
    // The source said 10.75.0.1; the package it serves says 10.75.425.2026 (SAMPLE_INF).
    let mut draft = catalog_draft(&device, "a", true, true);
    draft.version = "10.75.0.1".parse().ok();
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog).with(&device, vec![draft]);
    let world = testkit::searched(vec![device.clone()], vec![catalog]).await;
    let id = world.detail(&device.id).candidates[0].id.clone();
    let rig = rig(
        "jobs-other-version",
        Setup {
            oracle: FakeOracle::default().with(&device.id, "rt.inf", better()),
            ..Setup::default()
        },
    );
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![id],
                dry_run: false,
            },
        )
        .await
        .unwrap();
    let (summary, _) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Blocked(e) if e.code == ErrorCode::PlanChanged),
        "{:?}",
        summary.outcomes
    );
    assert!(
        rig.launcher.jobs.lock().unwrap().is_empty(),
        "the helper never started"
    );
}

#[tokio::test]
async fn a_package_found_attestation_signed_only_now_is_planned_again_before_elevation() {
    let device = nic_on_realtek();
    // The source said WHQL; the package's catalog is attestation-signed.
    let catalog = FakeSource::new(SourceId::MicrosoftUpdateCatalog)
        .with(&device, vec![catalog_draft(&device, "a", true, true)]);
    let mut world = testkit::searched(vec![device.clone()], vec![catalog]).await;
    world.snapshot.system.policy.allow_attestation_signed = true;
    let id = world.detail(&device.id).candidates[0].id.clone();
    let rig = rig(
        "jobs-attestation",
        Setup {
            oracle: FakeOracle::default().with(&device.id, "rt.inf", better()),
            verifier: FakeVerifier {
                catalog_kind: SignatureKind::Attestation,
                ..FakeVerifier::default()
            },
            ..Setup::default()
        },
    );
    let plan = rig
        .jobs
        .plan_install(
            world.plan_world(),
            PlanRequest {
                candidates: vec![id],
                dry_run: false,
            },
        )
        .await
        .unwrap();
    assert!(!plan.items[0].risks.contains(&RiskFlag::AttestationSigned));
    let (summary, _) = run(&rig, &world, &plan).await;
    let summary = summary.unwrap();
    assert!(
        matches!(&summary.outcomes[0], ItemOutcome::Blocked(e) if e.code == ErrorCode::PlanChanged
            && e.detail.as_deref().is_some_and(|d| d.contains("AttestationSigned"))),
        "{:?}",
        summary.outcomes
    );
    assert!(
        rig.launcher.jobs.lock().unwrap().is_empty(),
        "no UAC prompt"
    );
}

#[test]
fn a_file_count_is_worded_for_the_language() {
    use dm_core::lang::{self, Language};
    assert_eq!(lang::with(Language::En, || file_count(1)), "1 file");
    assert_eq!(lang::with(Language::En, || file_count(3)), "3 files");
    assert_eq!(lang::with(Language::Tr, || file_count(1)), "1 dosya");
    assert_eq!(lang::with(Language::Tr, || file_count(3)), "3 dosya");
}
