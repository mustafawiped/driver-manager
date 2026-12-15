//! The Driver Store as a source (ARCHITECTURE.md 9.12, D24): what Windows itself would
//! choose from the packages already on this PC, through the `dm-core` trait
//! [`DriverStoreSearch`]. Sends nothing anywhere.
//!
//! Per device, in the order the pipeline gives: the compatible-driver list Windows builds
//! from the published and in-box INFs, ranked by Windows. Each node becomes a
//! `LocalPackage` draft with Windows' own rank (`CandidateDraft::windows_rank`), so the
//! pipeline's verdict is definitive. The node the device uses now is listed too, as a
//! rollback target (the pipeline judges it "the same as the installed driver"); nodes
//! Windows will not use (`DNF_BAD_DRIVER`) are left out. The INF path stays in the backend
//! as the draft's `source_key`; the UI never sees it.

use dm_core::lang::Text;
use dm_core::ts;
use std::{sync::Arc, time::Instant};

use async_trait::async_trait;
use dm_core::{
    candidate::InstallMethod,
    device::Device,
    error::{PlatformError, SourceError},
    ids::SourceId,
    platform::{Budget, DriverStoreSearch, StoreDriver},
    search::{CoverageState, SourceCoverage},
    signature::SignatureKind,
    source::{
        CandidateDraft, DeviceResult, DriverSource, SearchOutcome, SearchSink, SourceDescriptor,
        SourceQuery, TrustTier,
    },
    system::SystemInfo,
};

use crate::clock::now_rfc3339;

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Hiçbir şey: yalnızca bu bilgisayarda zaten bulunan sürücü paketlerini okur.",
    "Nothing: it only reads driver packages already on this PC.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::DriverStore,
    name: "Driver Store",
    tier: TrustTier::LocalCopy,
    priority: 4,
    sends: SENDS,
};

/// Devices in a row whose list could not be built before the source gives up as a whole.
const MAX_FAILED_DEVICES_IN_A_ROW: usize = 5;

/// The Driver Store as a [`DriverSource`].
pub struct DriverStoreSource {
    store: Arc<dyn DriverStoreSearch>,
}

impl DriverStoreSource {
    pub fn new(store: Arc<dyn DriverStoreSearch>) -> Self {
        Self { store }
    }

    async fn list(
        &self,
        device: &Device,
        budget: &Budget,
    ) -> Result<Vec<StoreDriver>, PlatformError> {
        let store = Arc::clone(&self.store);
        let id = device.id.clone();
        let budget = budget.clone();
        tokio::task::spawn_blocking(move || store.compatible_drivers(&id, &budget))
            .await
            .map_err(|e| PlatformError {
                api: "SetupDiBuildDriverInfoList",
                code: 0x8000_FFFF,
                message: format!("the Driver Store thread failed: {e}"),
            })?
    }
}

#[async_trait]
impl DriverSource for DriverStoreSource {
    fn descriptor(&self) -> SourceDescriptor {
        DESCRIPTOR
    }

    fn applies_to(&self, _system: &SystemInfo) -> bool {
        true
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        let mut failed_in_a_row = 0usize;
        let mut answered = false;
        let mut last_error = None;
        let mut oldest: Option<String> = None;
        for device in query.devices {
            if let Some(reason) = query.budget.stop_reason(Instant::now()) {
                return Ok(SearchOutcome {
                    stopped: Some(reason),
                    data_as_of: oldest,
                    freshness: None,
                });
            }
            let as_of = now_rfc3339();
            match self.list(device, query.budget).await {
                Ok(nodes) => {
                    answered = true;
                    failed_in_a_row = 0;
                    let results = u32::try_from(nodes.len()).unwrap_or(u32::MAX);
                    let drafts = nodes
                        .iter()
                        .filter(|n| !n.excluded)
                        .map(|n| draft(device, n, &as_of))
                        .collect();
                    oldest.get_or_insert_with(|| as_of.clone());
                    sink.device_done(DeviceResult {
                        device_id: device.id.clone(),
                        drafts,
                        coverage: coverage(CoverageState::Complete, results, &as_of),
                    });
                }
                Err(e) => {
                    if let Some(reason) = e.stop_reason() {
                        return Ok(SearchOutcome {
                            stopped: Some(reason),
                            data_as_of: oldest,
                            freshness: None,
                        });
                    }
                    tracing::info!(
                        device_id = %device.id.redacted(),
                        error = %e,
                        "Driver Store list failed for a device"
                    );
                    sink.device_done(DeviceResult {
                        device_id: device.id.clone(),
                        drafts: Vec::new(),
                        coverage: coverage(CoverageState::Failed, 0, &as_of),
                    });
                    failed_in_a_row += 1;
                    last_error = Some(e);
                    if failed_in_a_row >= MAX_FAILED_DEVICES_IN_A_ROW && !answered {
                        break;
                    }
                }
            }
        }
        if !answered && let Some(e) = last_error {
            return Err(SourceError::Platform(e));
        }
        Ok(SearchOutcome {
            stopped: None,
            data_as_of: oldest,
            freshness: None,
        })
    }
}

fn coverage(state: CoverageState, results: u32, as_of: &str) -> SourceCoverage {
    SourceCoverage {
        too_many_results: false,
        source: SourceId::DriverStore,
        state,
        results,
        queries: Vec::new(),
        checked_at: Some(now_rfc3339()),
        data_as_of: Some(as_of.to_owned()),
    }
}

/// The key the source finds the node again by: the INF path and its install section. The
/// path is the package's INF in the driver store when Windows gave it (`package_inf`), so
/// the job finds every file of the package next to it; else the INF Windows read.
pub fn source_key(node: &StoreDriver) -> String {
    let inf = node.package_inf.as_deref().unwrap_or(&node.inf_path);
    match &node.inf_section {
        Some(section) => format!("{}|{section}", inf.display()),
        None => inf.display().to_string(),
    }
}

fn draft(device: &Device, node: &StoreDriver, as_of: &str) -> CandidateDraft {
    let file_name = node
        .inf_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let title = node
        .description
        .clone()
        .filter(|d| !d.trim().is_empty())
        .or(file_name)
        .unwrap_or_else(|| {
            ts!(tr: "Driver Store'daki sürücü", en: "Driver in the Driver Store").to_owned()
        });
    CandidateDraft {
        device_id: device.id.clone(),
        source_key: source_key(node),
        title,
        provider: node.provider.clone().or_else(|| node.manufacturer.clone()),
        version: node.version,
        date: node.date,
        matched_id: node.matched_id.clone(),
        os_applicability: None,
        arch: None,
        inf_class: None,
        optional: false,
        package: None,
        install_method: InstallMethod::LocalPackage,
        expected_signature: node
            .signature
            .as_ref()
            .map_or(SignatureKind::Unknown, |s| s.kind),
        risks: Vec::new(),
        os_label_class: None,
        screened_out: None,
        windows_rank: Some(node.rank),
        data_as_of: Some(as_of.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{Mutex, atomic::Ordering},
    };

    use dm_core::{
        ids::DeviceId, rank::DriverRank, search::StopReason, signature::SignatureInfo,
        version::DriverDate,
    };

    use super::*;
    use crate::test_support::{VecSink, budget, device, system};

    /// Answers per device instance ID; devices it does not know fail.
    struct FakeStore {
        answers: Vec<(String, Result<Vec<StoreDriver>, PlatformError>)>,
        asked: Mutex<Vec<DeviceId>>,
    }

    impl DriverStoreSearch for FakeStore {
        fn compatible_drivers(
            &self,
            device: &DeviceId,
            _budget: &Budget,
        ) -> Result<Vec<StoreDriver>, PlatformError> {
            self.asked.lock().unwrap().push(device.clone());
            self.answers
                .iter()
                .find(|(id, _)| id == &device.0)
                .map(|(_, a)| a.clone())
                .unwrap_or_else(|| {
                    Err(PlatformError {
                        api: "SetupDiBuildDriverInfoList",
                        code: 0xE000_0203,
                        message: "no such device".into(),
                    })
                })
        }
    }

    fn node(inf: &str, rank: u32, installed: bool, excluded: bool) -> StoreDriver {
        StoreDriver {
            inf_path: PathBuf::from(format!(r"C:\Windows\INF\{inf}")),
            package_inf: None,
            inf_section: Some("RTL8168.ndi".into()),
            description: Some("Realtek PCIe GbE Family Controller".into()),
            provider: Some("Realtek".into()),
            manufacturer: Some("Realtek".into()),
            version: "1168.26.50.2025".parse().ok(),
            date: DriverDate::new(2025, 7, 9),
            rank: DriverRank(rank),
            matched_id: Some(r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15".into()),
            installed,
            excluded,
            signature: Some(SignatureInfo {
                kind: SignatureKind::Whql,
                signer: None,
                issuer: None,
                cert_sha256: None,
                signed_at: None,
                ekus: Vec::new(),
            }),
        }
    }

    async fn run(
        store: FakeStore,
        devices: &[Device],
        budget: &Budget,
    ) -> (Result<SearchOutcome, SourceError>, Vec<DeviceResult>) {
        let source = DriverStoreSource::new(Arc::new(store));
        let system = system(None, 26_200);
        let mut sink = VecSink::default();
        let outcome = source
            .search(
                SourceQuery {
                    system: &system,
                    devices,
                    deeper: false,
                    budget,
                },
                &mut sink,
            )
            .await;
        (outcome, sink.results())
    }

    const NIC: &str = r"PCI\VEN_10EC&DEV_8168\4&1";

    #[tokio::test]
    async fn nodes_become_local_drafts_with_windows_ranks() {
        let store = FakeStore {
            answers: vec![(
                NIC.into(),
                Ok(vec![
                    node("oem12.inf", 0x00FF_0001, false, false),
                    node("oem3.inf", 0x00FF_2000, true, false),
                    node("oem7.inf", 0x00FF_0002, false, true),
                ]),
            )],
            asked: Mutex::new(Vec::new()),
        };
        let nic = device(NIC, &[], &[]);
        let (outcome, results) = run(store, &[nic], &budget()).await;
        assert_eq!(outcome.unwrap().stopped, None);
        let r = &results[0];
        assert_eq!(r.coverage.state, CoverageState::Complete);
        assert_eq!(r.coverage.results, 3);
        assert_eq!(
            r.drafts.len(),
            2,
            "the in-use node stays, the bad one is left out"
        );
        assert_eq!(
            r.drafts[1].source_key,
            r"C:\Windows\INF\oem3.inf|RTL8168.ndi"
        );
        let d = &r.drafts[0];
        assert_eq!(d.install_method, InstallMethod::LocalPackage);
        assert_eq!(d.windows_rank, Some(DriverRank(0x00FF_0001)));
        assert_eq!(d.expected_signature, SignatureKind::Whql);
        assert_eq!(d.source_key, r"C:\Windows\INF\oem12.inf|RTL8168.ndi");
        assert_eq!(d.title, "Realtek PCIe GbE Family Controller");
        assert!(d.package.is_none());
    }

    #[test]
    fn the_key_names_the_package_in_the_driver_store_when_known() {
        let mut n = node("oem12.inf", 0x00FF_0001, false, false);
        n.package_inf = Some(PathBuf::from(
            r"C:\Windows\System32\DriverStore\FileRepository\rt68cx21.inf_amd64_0123\rt68cx21.inf",
        ));
        assert_eq!(
            source_key(&n),
            r"C:\Windows\System32\DriverStore\FileRepository\rt68cx21.inf_amd64_0123\rt68cx21.inf|RTL8168.ndi"
        );
    }

    #[tokio::test]
    async fn a_failed_device_does_not_stop_the_others() {
        let store = FakeStore {
            answers: vec![(NIC.into(), Ok(vec![node("oem12.inf", 1, false, false)]))],
            asked: Mutex::new(Vec::new()),
        };
        let devices = [device(r"PCI\X\1", &[], &[]), device(NIC, &[], &[])];
        let (outcome, results) = run(store, &devices, &budget()).await;
        assert!(outcome.is_ok());
        assert_eq!(results[0].coverage.state, CoverageState::Failed);
        assert_eq!(results[1].coverage.state, CoverageState::Complete);
    }

    #[tokio::test]
    async fn a_source_that_never_answers_fails_as_a_whole() {
        let store = FakeStore {
            answers: Vec::new(),
            asked: Mutex::new(Vec::new()),
        };
        let devices = [device(r"PCI\X\1", &[], &[])];
        let (outcome, _) = run(store, &devices, &budget()).await;
        assert!(matches!(outcome, Err(SourceError::Platform(_))));
    }

    #[tokio::test]
    async fn a_cancelled_budget_stops_before_the_next_device() {
        let store = FakeStore {
            answers: vec![(NIC.into(), Ok(Vec::new()))],
            asked: Mutex::new(Vec::new()),
        };
        let b = budget();
        b.cancel.store(true, Ordering::Relaxed);
        let (outcome, results) = run(store, &[device(NIC, &[], &[])], &b).await;
        assert_eq!(outcome.unwrap().stopped, Some(StopReason::Cancelled));
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn a_stopped_platform_call_stops_the_source() {
        let store = FakeStore {
            answers: vec![(
                NIC.into(),
                Err(PlatformError::stopped(
                    "SetupDiBuildDriverInfoList",
                    StopReason::OutOfTime,
                )),
            )],
            asked: Mutex::new(Vec::new()),
        };
        let (outcome, results) = run(store, &[device(NIC, &[], &[])], &budget()).await;
        assert_eq!(outcome.unwrap().stopped, Some(StopReason::OutOfTime));
        assert!(results.is_empty());
    }
}
