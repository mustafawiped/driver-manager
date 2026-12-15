//! Matching regression on the benchmark corpus (D43, ARCHITECTURE.md 20): every case of
//! `bench/corpus/v0.jsonl` runs through the whole search pipeline with fake sources that
//! replay the case's drafts, and must give the expected verdicts, badge, best candidate and
//! no-driver reason. No test touches the network.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use async_trait::async_trait;
use dm_core::{
    candidate::{InstallMethod, NotApplicableReason, OsLabelClass, PackageRef, Verdict},
    device::{
        DevNodeState, Device, DeviceCategory, DeviceStatus, InboxKind, InstalledDriver, ProblemCode,
    },
    error::SourceError,
    ids::{DeviceId, SourceId},
    ipc::{SearchEvent, SearchRequest},
    plan::RiskFlag,
    rank::DriverRank,
    search::{CheckState, CoverageState, NoDriverReason, SourceCoverage},
    settings::Settings,
    signature::SignatureKind,
    source::{
        CandidateDraft, DeviceResult, DriverSource, SearchOutcome, SearchSink, SourceDescriptor,
        SourceQuery, TrustTier,
    },
    system::{Arch, FormFactor, MemoryIntegrity, OemVendor, OsInfo, SystemInfo, UpdatePolicy},
    version::{DriverDate, DriverVersion},
};
use dm_pipeline::{
    inventory,
    matching::candidate_id,
    search::{SearchConfig, SearchInput, SearchState},
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Case {
    schema: String,
    case_id: String,
    tier: String,
    platform: Platform,
    device: CaseDevice,
    replay: Replay,
    expected: Expected,
    facts: Vec<Fact>,
    provenance: Provenance,
}

#[derive(Debug, Deserialize)]
struct Platform {
    build: u32,
    form_factor: FormFactor,
}

#[derive(Debug, Deserialize)]
struct CaseDevice {
    instance_id: String,
    class: String,
    hardware_ids: Vec<String>,
    compatible_ids: Vec<String>,
    problem: Option<u32>,
    started: bool,
    installed: Option<Installed>,
}

#[derive(Debug, Deserialize)]
struct Installed {
    inf_name: String,
    #[serde(default)]
    section: Option<String>,
    provider: Option<String>,
    version: Option<DriverVersion>,
    date: Option<DriverDate>,
    matching_device_id: Option<String>,
    rank: Option<String>,
    generic: bool,
}

#[derive(Debug, Deserialize)]
struct Replay {
    catalog_enabled: bool,
    sources: Vec<ReplayedSource>,
    resolve: HashMap<String, Option<PackageRef>>,
}

#[derive(Debug, Deserialize)]
struct ReplayedSource {
    source: SourceId,
    coverage: CoverageState,
    drafts: Vec<DraftSpec>,
}

#[derive(Debug, Clone, Deserialize)]
struct DraftSpec {
    key: String,
    title: String,
    provider: Option<String>,
    version: Option<DriverVersion>,
    date: Option<DriverDate>,
    matched_id: Option<String>,
    arch: Option<Arch>,
    inf_class: Option<String>,
    label: Option<OsLabelClass>,
    #[serde(default)]
    risks: Vec<RiskFlag>,
    #[serde(default)]
    screened_out: Option<NotApplicableReason>,
    #[serde(default)]
    windows_rank: Option<String>,
    #[serde(default)]
    signature: Option<SignatureKind>,
    #[serde(default)]
    install_method: Option<InstallMethod>,
    #[serde(default)]
    optional: bool,
}

#[derive(Debug, Deserialize)]
struct Expected {
    outcome: String,
    status: DeviceStatus,
    check: CheckState,
    best: Option<Pick>,
    best_installable: bool,
    no_driver_reason: Option<NoDriverReason>,
    candidates: Vec<ExpectedCandidate>,
}

#[derive(Debug, Deserialize)]
struct Pick {
    source: SourceId,
    key: String,
}

#[derive(Debug, Deserialize)]
struct ExpectedCandidate {
    source: SourceId,
    key: String,
    verdict: Verdict,
    not_applicable: Option<NotApplicableReason>,
    hidden: bool,
    install_method: InstallMethod,
}

#[derive(Debug, Deserialize)]
struct Fact {
    fact: String,
    source: String,
}

#[derive(Debug, Deserialize)]
struct Provenance {
    corpus_version: String,
}

fn hex_rank(text: &str) -> DriverRank {
    let digits = text.trim_start_matches("0x");
    DriverRank(u32::from_str_radix(digits, 16).expect("rank in hex"))
}

fn descriptor(id: SourceId) -> SourceDescriptor {
    let (name, tier, priority) = match id {
        SourceId::WindowsUpdate => ("Windows Update", TrustTier::OfficialApi, 1),
        SourceId::MicrosoftUpdateCatalog => {
            ("Microsoft Update Catalog", TrustTier::FragileScrape, 1)
        }
        SourceId::DriverStore => ("Driver Store", TrustTier::LocalCopy, 4),
        other => panic!("no replay descriptor for {other:?}"),
    };
    SourceDescriptor {
        id,
        name,
        tier,
        priority,
        sends: dm_core::lang::Text::same(""),
    }
}

/// Replays one source's answer for the case's device.
struct ReplaySource {
    id: SourceId,
    coverage: CoverageState,
    drafts: Vec<CandidateDraft>,
    resolve: HashMap<String, Option<PackageRef>>,
    resolved: Mutex<Vec<String>>,
}

#[async_trait]
impl DriverSource for ReplaySource {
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
        for device in query.devices {
            if let Some(reason) = query.budget.stop_reason(Instant::now()) {
                return Ok(SearchOutcome {
                    stopped: Some(reason),
                    ..SearchOutcome::default()
                });
            }
            sink.device_done(DeviceResult {
                device_id: device.id.clone(),
                drafts: self.drafts.clone(),
                coverage: SourceCoverage {
                    too_many_results: false,
                    source: self.id,
                    state: self.coverage,
                    results: self.drafts.len() as u32,
                    queries: Vec::new(),
                    checked_at: Some("2026-12-13T10:00:00Z".to_owned()),
                    data_as_of: Some("2026-12-10T12:00:00Z".to_owned()),
                },
            });
        }
        Ok(SearchOutcome::default())
    }

    async fn resolve_package(&self, source_key: &str) -> Result<Option<PackageRef>, SourceError> {
        self.resolved.lock().unwrap().push(source_key.to_owned());
        Ok(self.resolve.get(source_key).cloned().flatten())
    }
}

fn device(case: &CaseDevice) -> Device {
    let driver = case.installed.as_ref().map(|i| {
        let mut driver = InstalledDriver {
            inf_name: i.inf_name.clone(),
            inf_section: i.section.clone(),
            provider: i.provider.clone(),
            version: i.version,
            date: i.date,
            description: None,
            matching_device_id: i.matching_device_id.clone(),
            rank: i.rank.as_deref().map(hex_rank),
            signature: None,
            inbox: None,
        };
        driver.inbox =
            InboxKind::classify(&driver, &case.hardware_ids, &case.compatible_ids, i.generic);
        driver
    });
    Device {
        id: DeviceId(case.instance_id.clone()),
        name: case.instance_id.clone(),
        manufacturer: None,
        class_name: Some(case.class.clone()),
        class_description: None,
        class_guid: None,
        category: DeviceCategory::from_class_name(&case.class),
        hardware_ids: case.hardware_ids.clone(),
        compatible_ids: case.compatible_ids.clone(),
        state: DevNodeState {
            present: true,
            started: case.started,
            disabled: false,
            problem: case.problem.map(ProblemCode),
            problem_status: None,
            hidden: false,
            raw_device_ok: false,
        },
        driver,
        location: None,
        parent: None,
    }
}

fn system(platform: &Platform) -> SystemInfo {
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
        form_factor: platform.form_factor,
        oem: OemVendor::Other,
        os: OsInfo {
            product_name: "Windows".to_owned(),
            version: format!("10.0.{}", platform.build),
            build: platform.build,
            ubr: 0,
            display_version: None,
            native_arch: Arch::X64,
            process_arch: Arch::X64,
        },
        policy: UpdatePolicy::default(),
        memory_integrity: MemoryIntegrity::Unknown,
        managed: false,
        read_only: false,
    }
}

fn draft(device: &DeviceId, spec: &DraftSpec) -> CandidateDraft {
    CandidateDraft {
        device_id: device.clone(),
        source_key: spec.key.clone(),
        title: spec.title.clone(),
        provider: spec.provider.clone(),
        version: spec.version,
        date: spec.date,
        matched_id: spec.matched_id.clone(),
        os_applicability: None,
        arch: spec.arch,
        inf_class: spec.inf_class.clone(),
        optional: spec.optional,
        package: None,
        install_method: spec.install_method.unwrap_or(InstallMethod::InfPackage),
        expected_signature: spec.signature.unwrap_or(SignatureKind::Whql),
        risks: spec.risks.clone(),
        os_label_class: spec.label,
        screened_out: spec.screened_out,
        windows_rank: spec.windows_rank.as_deref().map(hex_rank),
        data_as_of: Some("2026-12-10T12:00:00Z".to_owned()),
    }
}

fn corpus_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("bench")
        .join("corpus")
        .join("v0.jsonl")
}

fn load_cases() -> Vec<Case> {
    let text = std::fs::read_to_string(corpus_path()).expect("bench/corpus/v0.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, line)| {
            serde_json::from_str(line).unwrap_or_else(|e| panic!("corpus line {}: {e}", i + 1))
        })
        .collect()
}

async fn run_case(case: &Case) {
    let id = &case.case_id;
    let device = device(&case.device);
    let mut sources: Vec<Arc<ReplaySource>> = case
        .replay
        .sources
        .iter()
        .map(|s| {
            Arc::new(ReplaySource {
                id: s.source,
                coverage: s.coverage,
                drafts: s.drafts.iter().map(|d| draft(&device.id, d)).collect(),
                resolve: HashMap::new(),
                resolved: Mutex::new(Vec::new()),
            })
        })
        .collect();
    // The Catalog source answers the lookups of Windows Update drafts (9.2).
    if case.replay.catalog_enabled {
        match sources
            .iter()
            .position(|s| s.id == SourceId::MicrosoftUpdateCatalog)
        {
            Some(i) => {
                let s = &sources[i];
                sources[i] = Arc::new(ReplaySource {
                    id: s.id,
                    coverage: s.coverage,
                    drafts: s.drafts.clone(),
                    resolve: case.replay.resolve.clone(),
                    resolved: Mutex::new(Vec::new()),
                });
            }
            None => sources.push(Arc::new(ReplaySource {
                id: SourceId::MicrosoftUpdateCatalog,
                coverage: CoverageState::Complete,
                drafts: Vec::new(),
                resolve: case.replay.resolve.clone(),
                resolved: Mutex::new(Vec::new()),
            })),
        }
    }

    let mut settings = Settings {
        privacy_notice_accepted: true,
        ..Settings::default()
    };
    for s in &mut settings.sources {
        if s.id == SourceId::MicrosoftUpdateCatalog {
            s.enabled = case.replay.catalog_enabled;
        }
    }
    let snapshot = inventory::snapshot(
        "2026-12-13T10:00:00Z".to_owned(),
        system(&case.platform),
        vec![device.clone()],
    );
    let state = SearchState::new();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let summary = state
        .run(
            SearchInput {
                snapshot: snapshot.clone(),
                generation: 1,
                settings,
                sources: sources
                    .iter()
                    .map(|s| Arc::clone(s) as Arc<dyn DriverSource>)
                    .collect(),
                request: SearchRequest::default(),
                config: SearchConfig::default(),
            },
            Arc::new(move |e: SearchEvent| sink.lock().unwrap().push(e)),
        )
        .await
        .unwrap_or_else(|e| panic!("{id}: {e}"));

    let update = &summary.devices[0];
    let expected = &case.expected;
    assert_eq!(update.status, expected.status, "{id}: status");
    assert_eq!(update.check, expected.check, "{id}: check");
    assert_eq!(
        update.no_driver_reason, expected.no_driver_reason,
        "{id}: no-driver reason"
    );
    let best = expected
        .best
        .as_ref()
        .map(|p| candidate_id(&device.id, p.source, &p.key));
    assert_eq!(update.best_candidate, best, "{id}: best candidate");
    assert_eq!(
        update.best_candidate_installable, expected.best_installable,
        "{id}: best installable"
    );

    let detail = state
        .device_detail(Some((1, &snapshot)), &device.id)
        .unwrap_or_else(|e| panic!("{id}: {e}"));
    let got: Vec<_> = detail
        .candidates
        .iter()
        .map(|c| {
            (
                c.id.clone(),
                c.verdict,
                c.not_applicable,
                c.hidden_by_default,
                c.install_method,
            )
        })
        .collect();
    let want: Vec<_> = expected
        .candidates
        .iter()
        .map(|c| {
            (
                candidate_id(&device.id, c.source, &c.key),
                c.verdict,
                c.not_applicable,
                c.hidden,
                c.install_method,
            )
        })
        .collect();
    assert_eq!(got, want, "{id}: candidates");
    // Every candidate explains itself, and "no driver" comes with its evidence.
    assert!(
        detail.candidates.iter().all(|c| !c.reasons.is_empty()),
        "{id}: reasons"
    );
    if let Some(no_driver) = &detail.no_driver {
        assert_eq!(
            no_driver.evidence.len(),
            detail
                .candidates
                .iter()
                .filter(|c| c.hidden_by_default || !c.verdict.is_offer())
                .count(),
            "{id}: evidence"
        );
    }
    // E0, E2, E4, E5 and E6 are never offered (benchmark plan 3.3).
    if ["E0", "E2", "E4", "E5", "E6"].contains(&expected.outcome.as_str()) {
        assert!(
            detail.candidates.iter().all(|c| !c.counts_as_update()),
            "{id}: {} must not offer",
            expected.outcome
        );
    }
    // The stream ended with the source reports, and the device was updated.
    let events = events.lock().unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SearchEvent::DeviceUpdated(u) if u == update)),
        "{id}: final update streamed"
    );
}

#[tokio::test]
async fn corpus_cases_match_their_expected_outcomes() {
    let cases = load_cases();
    assert!(cases.len() >= 8, "the corpus has {} cases", cases.len());
    let mut ids = std::collections::HashSet::new();
    for case in &cases {
        assert_eq!(case.schema, "dm-bench-corpus/1");
        assert!(
            ids.insert(case.case_id.clone()),
            "duplicate {}",
            case.case_id
        );
        assert!(case.case_id.starts_with(&case.tier), "{}", case.case_id);
        assert!(
            !case.facts.is_empty(),
            "{}: every fact needs a source",
            case.case_id
        );
        assert!(
            case.facts
                .iter()
                .all(|f| !f.fact.is_empty() && !f.source.is_empty()),
            "{}",
            case.case_id
        );
        assert_eq!(case.provenance.corpus_version, "v0");
        run_case(case).await;
    }
}

/// The two cases this phase must hold, named so a failure says which.
#[tokio::test]
async fn realtek_catalog_copy_of_the_installed_version_is_same_and_wua_firmware_is_not_applicable()
{
    let cases = load_cases();
    let realtek = cases
        .iter()
        .find(|c| c.case_id == "T4-pci-10ec-8168-catalog-same-as-installed")
        .expect("Realtek case");
    assert_eq!(
        realtek.device.hardware_ids[0],
        r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15"
    );
    assert_eq!(realtek.expected.candidates[0].verdict, Verdict::Same);
    run_case(realtek).await;

    let firmware = cases
        .iter()
        .find(|c| c.case_id == "T4-wua-firmware-offer-not-applicable")
        .expect("firmware case");
    assert_eq!(
        firmware.expected.candidates[0].not_applicable,
        Some(NotApplicableReason::InfClass)
    );
    run_case(firmware).await;
}
