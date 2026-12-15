//! Windows Update as a source (ARCHITECTURE.md 9.2, D34): the Windows Update Agent's driver
//! offers for this PC, through the `dm-core` trait [`WindowsUpdateAgent`], so this crate
//! does not depend on how `dm-windows` talks to WUA.
//!
//! Two WUA searches per run: the drivers Windows Update would install by itself
//! (`BrowseOnly=0`) and the optional ones (`BrowseOnly=1`). WUA searches the whole PC at
//! once, so a device gets its results only when both searches are done. Each WUA driver
//! entry is joined to the devices whose hardware or compatible IDs contain its
//! `DriverHardwareID`. WUA reports no version and no download URL: the pipeline looks each
//! update ID up in the Microsoft Update Catalog (9.2), and the version stays "to be
//! confirmed" until the package's INF is read (Phase 4).
//!
//! After a complete run the offers are written to the [`OfferHistory`] (D34), which the
//! Catalog source reads for `PossiblyWithdrawn` and `NotOfferedByWindowsUpdate`.

use dm_core::lang::Text;
use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use dm_core::{
    candidate::InstallMethod,
    device::Device,
    error::{PlatformError, SourceError},
    ids::SourceId,
    platform::{Budget, WindowsUpdateAgent, WuaDriverOffer, WuaQuery, WuaServer},
    search::{CoverageState, SourceCoverage, StopReason},
    signature::SignatureKind,
    source::{
        CandidateDraft, DeviceResult, DriverSource, FreshnessRecord, SearchOutcome, SearchSink,
        SourceDescriptor, SourceQuery, TrustTier,
    },
    system::{SystemInfo, UpdatePolicy},
};
use tracing::Instrument;

use crate::{
    clock::{now_rfc3339, now_utc},
    offer_history::{OfferHistory, OfferRecord},
};

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Cihaz ve işletim sistemi verileri; bunları Windows Update Agent kendisi gönderir. Gönderilen verinin tam içeriği belgelenmemiştir.",
    "Device and operating system data, which the Windows Update Agent sends itself. What exactly it sends is not documented.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::WindowsUpdate,
    name: "Windows Update",
    tier: TrustTier::OfficialApi,
    priority: 1,
    sends: SENDS,
};

/// The server a PC with these policies searches: Windows Update itself, or the server the
/// PC is set up for when an organization points driver updates at WSUS (D9).
pub fn server_for(policy: &UpdatePolicy) -> WuaServer {
    if policy.drivers_from_wsus == Some(true)
        || (policy.wsus_server.is_some() && policy.drivers_from_wsus != Some(false))
    {
        WuaServer::Default
    } else {
        WuaServer::WindowsUpdate
    }
}

/// Windows Update as a [`DriverSource`].
pub struct WindowsUpdateSource {
    agent: Arc<dyn WindowsUpdateAgent>,
    history: Option<Arc<OfferHistory>>,
}

impl WindowsUpdateSource {
    /// `history` receives the offers of each complete run; `None` keeps no history.
    pub fn new(agent: Arc<dyn WindowsUpdateAgent>, history: Option<Arc<OfferHistory>>) -> Self {
        Self { agent, history }
    }

    /// One WUA search on a blocking thread. `Err(Ok(reason))` when the budget stopped it.
    async fn run_query(
        &self,
        query: WuaQuery,
        budget: &Budget,
    ) -> Result<Vec<WuaDriverOffer>, Result<StopReason, PlatformError>> {
        let agent = Arc::clone(&self.agent);
        let budget = budget.clone();
        let joined = tokio::task::spawn_blocking(move || agent.search_drivers(&query, &budget))
            .await
            .map_err(|e| {
                Err(PlatformError {
                    api: "IUpdateSearcher::BeginSearch",
                    code: 0x8000_FFFF,
                    message: format!("the search thread failed: {e}"),
                })
            })?;
        joined.map_err(|e| match e.stop_reason() {
            Some(reason) => Ok(reason),
            None => Err(e),
        })
    }
}

#[async_trait]
impl DriverSource for WindowsUpdateSource {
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
        if query.devices.is_empty() {
            return Ok(SearchOutcome::default());
        }
        let server = server_for(&query.system.policy);
        let started_at = now_rfc3339();
        let mut offers = Vec::new();
        let mut optional_failed = None;
        for optional in [false, true] {
            let wua = WuaQuery { optional, server };
            let answer = self
                .run_query(wua, query.budget)
                .instrument(tracing::info_span!("wua.search", optional))
                .await;
            match answer {
                Ok(found) => {
                    tracing::info!(
                        optional,
                        entries = found.len(),
                        "Windows Update search done"
                    );
                    offers.extend(found);
                }
                // WUA answers for the whole PC at once: a stopped search leaves every device
                // not reached.
                Err(Ok(reason)) => {
                    tracing::info!(optional, ?reason, "Windows Update search stopped");
                    return Ok(SearchOutcome {
                        stopped: Some(reason),
                        ..SearchOutcome::default()
                    });
                }
                Err(Err(e)) if !optional => return Err(SourceError::Platform(e)),
                // The automatic offers still count when only the optional search failed.
                Err(Err(e)) => {
                    tracing::warn!(error = %e, "Windows Update optional search failed");
                    optional_failed = Some(e);
                }
            }
        }

        let complete = optional_failed.is_none();
        let state = if complete {
            CoverageState::Complete
        } else {
            CoverageState::Partial
        };
        let now = now_utc();
        let mut newest = None;
        for device in query.devices {
            let entries = entries_for(device, &offers);
            let drafts: Vec<CandidateDraft> = entries
                .iter()
                .map(|(offer, matched)| draft(device, offer, matched, &started_at))
                .collect();
            for d in &drafts {
                newest = newest.max(d.date);
            }
            if complete && let Some(history) = &self.history {
                let records: Vec<OfferRecord> = entries
                    .iter()
                    .map(|(o, _)| OfferRecord {
                        update_id: o.update_id.to_ascii_lowercase(),
                        title: o.title.clone(),
                        provider: o.provider.clone(),
                        date: o.date,
                        hardware_id: o.hardware_id.clone(),
                    })
                    .collect();
                let withdrawn = history.record(&device.id, &records, device.driver.as_ref(), now);
                if !withdrawn.is_empty() {
                    tracing::info!(
                        device_id = %device.id.redacted(),
                        withdrawn = withdrawn.len(),
                        "Windows Update no longer offers drivers it offered before"
                    );
                }
            }
            sink.device_done(DeviceResult {
                device_id: device.id.clone(),
                coverage: SourceCoverage {
                    too_many_results: false,
                    source: SourceId::WindowsUpdate,
                    state,
                    results: u32::try_from(drafts.len()).unwrap_or(u32::MAX),
                    queries: Vec::new(),
                    checked_at: Some(now_rfc3339()),
                    data_as_of: Some(started_at.clone()),
                },
                drafts,
            });
        }
        Ok(SearchOutcome {
            stopped: None,
            data_as_of: Some(started_at.clone()),
            freshness: Some(FreshnessRecord {
                source: SourceId::WindowsUpdate,
                checked_at: started_at,
                metadata_version: None,
                newest_driver: newest,
            }),
        })
    }
}

/// The offers for `device`, one per update ID, each with the device's own ID it matched.
/// When several entries of one update match, the one on the device's best ID wins (hardware
/// IDs before compatible IDs, in the device's order). An update offered both as automatic
/// and as optional counts as automatic.
fn entries_for<'a>(
    device: &Device,
    offers: &'a [WuaDriverOffer],
) -> Vec<(&'a WuaDriverOffer, String)> {
    let ids: Vec<&String> = device
        .hardware_ids
        .iter()
        .chain(device.compatible_ids.iter())
        .collect();
    let mut best: HashMap<String, (usize, &'a WuaDriverOffer)> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for offer in offers {
        let wanted = offer.hardware_id.trim();
        if wanted.is_empty() {
            continue;
        }
        let Some(position) = ids.iter().position(|id| id.eq_ignore_ascii_case(wanted)) else {
            continue;
        };
        let key = offer.update_id.to_ascii_lowercase();
        match best.get(&key) {
            Some((p, current))
                if *p < position
                    || (*p == position && (!current.browse_only || offer.browse_only)) => {}
            Some(_) => {
                best.insert(key, (position, offer));
            }
            None => {
                order.push(key.clone());
                best.insert(key, (position, offer));
            }
        }
    }
    order
        .into_iter()
        .filter_map(|k| best.remove(&k))
        .map(|(position, offer)| (offer, ids[position].clone()))
        .collect()
}

fn draft(device: &Device, offer: &WuaDriverOffer, matched: &str, as_of: &str) -> CandidateDraft {
    CandidateDraft {
        device_id: device.id.clone(),
        source_key: offer.update_id.to_ascii_lowercase(),
        title: offer.title.clone(),
        provider: offer
            .provider
            .clone()
            .or_else(|| offer.manufacturer.clone()),
        // WUA reports no driver version (9.2).
        version: None,
        date: offer.date,
        matched_id: Some(matched.to_owned()),
        os_applicability: None,
        // Windows Update offers only what fits this PC.
        arch: None,
        inf_class: offer.class.clone(),
        optional: offer.browse_only,
        package: None,
        install_method: InstallMethod::InfPackage,
        expected_signature: SignatureKind::Whql,
        risks: Vec::new(),
        os_label_class: None,
        screened_out: None,
        windows_rank: None,
        data_as_of: Some(as_of.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use dm_core::{ids::DeviceId, version::DriverDate};

    use super::*;
    use crate::{
        offer_history::OfferStatus,
        test_support::{VecSink, budget, device, system},
    };

    const HW: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15";
    const CC: &str = r"PCI\VEN_10EC&DEV_8168&REV_15";

    /// Answers each query from a table, and records the queries it was asked.
    struct FakeAgent {
        automatic: Result<Vec<WuaDriverOffer>, PlatformError>,
        optional: Result<Vec<WuaDriverOffer>, PlatformError>,
        asked: Mutex<Vec<WuaQuery>>,
    }

    impl WindowsUpdateAgent for FakeAgent {
        fn search_drivers(
            &self,
            query: &WuaQuery,
            _budget: &Budget,
        ) -> Result<Vec<WuaDriverOffer>, PlatformError> {
            self.asked.lock().unwrap().push(*query);
            if query.optional {
                self.optional.clone()
            } else {
                self.automatic.clone()
            }
        }
    }

    fn agent(
        automatic: Result<Vec<WuaDriverOffer>, PlatformError>,
        optional: Result<Vec<WuaDriverOffer>, PlatformError>,
    ) -> Arc<FakeAgent> {
        Arc::new(FakeAgent {
            automatic,
            optional,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn offer(update_id: &str, hardware_id: &str, browse_only: bool) -> WuaDriverOffer {
        WuaDriverOffer {
            update_id: update_id.to_owned(),
            revision: 1,
            title: format!("Realtek - Net - {update_id}"),
            hardware_id: hardware_id.to_owned(),
            provider: Some("Realtek".to_owned()),
            manufacturer: Some("Realtek".to_owned()),
            model: None,
            class: Some("Net".to_owned()),
            date: DriverDate::new(2025, 7, 9),
            browse_only,
        }
    }

    async fn run(
        source: &WindowsUpdateSource,
        devices: &[Device],
    ) -> (Result<SearchOutcome, SourceError>, Vec<DeviceResult>) {
        let system = system(Some("Micro-Star International Co., Ltd."), 26_200);
        let budget = budget();
        let mut sink = VecSink::default();
        let outcome = source
            .search(
                SourceQuery {
                    system: &system,
                    devices,
                    deeper: false,
                    budget: &budget,
                },
                &mut sink,
            )
            .await;
        (outcome, sink.results())
    }

    #[tokio::test]
    async fn joins_offers_to_devices_by_their_ids() {
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let other = device(
            r"PCI\VEN_8086&DEV_0001\3&2",
            &[r"PCI\VEN_8086&DEV_0001"],
            &[],
        );
        let fake = agent(
            Ok(vec![
                offer("AAA", &HW.to_ascii_lowercase(), false),
                offer("bbb", r"USB\VID_0000&PID_0000", false),
            ]),
            Ok(vec![offer("ccc", CC, true)]),
        );
        let source = WindowsUpdateSource::new(fake.clone(), None);
        let (outcome, results) = run(&source, &[nic, other]).await;
        let outcome = outcome.unwrap();
        assert_eq!(outcome.stopped, None);
        assert!(outcome.freshness.is_some());
        assert_eq!(fake.asked.lock().unwrap().len(), 2);

        assert_eq!(results.len(), 2);
        let nic = &results[0];
        assert_eq!(nic.coverage.state, CoverageState::Complete);
        assert_eq!(nic.drafts.len(), 2);
        let auto = &nic.drafts[0];
        assert_eq!(auto.source_key, "aaa");
        assert_eq!(auto.matched_id.as_deref(), Some(HW));
        assert!(!auto.optional);
        assert_eq!(auto.install_method, InstallMethod::InfPackage);
        assert_eq!(auto.expected_signature, SignatureKind::Whql);
        assert_eq!(auto.version, None);
        let opt = &nic.drafts[1];
        assert!(opt.optional);
        assert_eq!(opt.matched_id.as_deref(), Some(CC));
        assert!(results[1].drafts.is_empty());
        assert_eq!(results[1].coverage.state, CoverageState::Complete);
    }

    #[tokio::test]
    async fn one_update_per_device_on_its_best_id() {
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let fake = agent(
            Ok(vec![offer("aaa", CC, false), offer("aaa", HW, false)]),
            Ok(vec![offer("aaa", HW, true)]),
        );
        let source = WindowsUpdateSource::new(fake, None);
        let (_, results) = run(&source, &[nic]).await;
        let drafts = &results[0].drafts;
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].matched_id.as_deref(), Some(HW));
        assert!(!drafts[0].optional, "automatic wins over optional");
    }

    #[tokio::test]
    async fn a_failed_automatic_search_fails_the_source() {
        let fake = agent(
            Err(PlatformError {
                api: "IUpdateSearcher::BeginSearch",
                code: 0x8024_402C,
                message: "no connection".into(),
            }),
            Ok(Vec::new()),
        );
        let source = WindowsUpdateSource::new(fake, None);
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let (outcome, results) = run(&source, &[nic]).await;
        assert!(matches!(outcome, Err(SourceError::Platform(_))));
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn a_failed_optional_search_leaves_partial_results_and_no_history() {
        let history = Arc::new(OfferHistory::in_memory());
        let fake = agent(
            Ok(vec![offer("aaa", HW, false)]),
            Err(PlatformError {
                api: "IUpdateSearcher::BeginSearch",
                code: 0x8024_402C,
                message: "no connection".into(),
            }),
        );
        let source = WindowsUpdateSource::new(fake, Some(Arc::clone(&history)));
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let (outcome, results) = run(&source, std::slice::from_ref(&nic)).await;
        assert!(outcome.is_ok());
        assert_eq!(results[0].coverage.state, CoverageState::Partial);
        assert_eq!(results[0].drafts.len(), 1);
        assert_eq!(
            history.status(&nic.id, "aaa", "", now_utc()),
            OfferStatus::Unknown
        );
    }

    #[tokio::test]
    async fn a_stopped_search_reaches_no_device() {
        let fake = agent(
            Err(PlatformError::stopped(
                "IUpdateSearcher::BeginSearch",
                StopReason::Cancelled,
            )),
            Ok(Vec::new()),
        );
        let source = WindowsUpdateSource::new(fake, None);
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let (outcome, results) = run(&source, &[nic]).await;
        assert_eq!(outcome.unwrap().stopped, Some(StopReason::Cancelled));
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn complete_runs_feed_the_offer_history() {
        let history = Arc::new(OfferHistory::in_memory());
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let first = WindowsUpdateSource::new(
            agent(Ok(vec![offer("aaa", HW, false)]), Ok(Vec::new())),
            Some(Arc::clone(&history)),
        );
        run(&first, std::slice::from_ref(&nic)).await.0.unwrap();
        assert_eq!(
            history.status(&nic.id, "AAA", "", now_utc()),
            OfferStatus::Offered
        );
        let second = WindowsUpdateSource::new(
            agent(Ok(Vec::new()), Ok(Vec::new())),
            Some(Arc::clone(&history)),
        );
        run(&second, std::slice::from_ref(&nic)).await.0.unwrap();
        assert_eq!(
            history.status(&nic.id, "aaa", "", now_utc()),
            OfferStatus::Withdrawn
        );
    }

    #[test]
    fn wsus_policies_pick_the_default_server() {
        let mut policy = UpdatePolicy::default();
        assert_eq!(server_for(&policy), WuaServer::WindowsUpdate);
        policy.wsus_server = Some("https://wsus.example".into());
        assert_eq!(server_for(&policy), WuaServer::Default);
        policy.drivers_from_wsus = Some(false);
        assert_eq!(server_for(&policy), WuaServer::WindowsUpdate);
        let policy = UpdatePolicy {
            drivers_from_wsus: Some(true),
            ..UpdatePolicy::default()
        };
        assert_eq!(server_for(&policy), WuaServer::Default);
    }

    #[test]
    fn device_ids_are_kept_out_of_draft_keys() {
        let nic = device(r"PCI\VEN_10EC&DEV_8168\4&1", &[HW], &[CC]);
        let d = draft(&nic, &offer("ABC", HW, false), HW, "2026-12-10T10:00:00Z");
        assert_eq!(d.source_key, "abc");
        assert_eq!(d.device_id, DeviceId(r"PCI\VEN_10EC&DEV_8168\4&1".into()));
    }
}
