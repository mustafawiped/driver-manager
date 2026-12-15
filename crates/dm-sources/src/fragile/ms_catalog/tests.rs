//! The adapter's flow on saved Catalog responses (`tests/fixtures/catalog/`), behind a fake
//! [`CatalogFetch`]. No test touches the network.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use dm_core::{
    candidate::{HashAlgorithm, NotApplicableReason, PackageFormat},
    error::{BlockReason, SourceError},
    plan::RiskFlag,
    platform::Budget,
    search::{CoverageState, IdLevel, StopReason},
    source::{DeviceResult, DriverSource, SearchOutcome, SourceQuery},
};

use super::{
    CatalogConfig, MsCatalogSource,
    fetch::{CatalogFetch, DownloadAnswer, FetchError},
};
use crate::test_support::{VecSink, budget, device, fixture, system};

const L1: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15";
const DOWNLOAD_ID: &str = "55e4c288-1590-4fed-b4c1-248ebd64da45";
const PACKAGE_HOST: &str = "https://catalog.s.download.windowsupdate.com/";

/// What the fake answers to the details and search requests it does not know.
#[derive(Clone, Copy)]
enum Otherwise {
    NoResults,
    Blocked,
}

struct FakeFetch {
    /// Query text to fixture file, page 0 only.
    searches: Vec<(String, &'static str)>,
    otherwise: Otherwise,
    details_fail: bool,
    download: Mutex<Option<DownloadAnswer>>,
    searches_made: AtomicUsize,
    downloads_made: AtomicUsize,
}

impl FakeFetch {
    fn new(searches: &[(&str, &'static str)]) -> Self {
        Self {
            searches: searches
                .iter()
                .map(|(q, f)| ((*q).to_owned(), *f))
                .collect(),
            otherwise: Otherwise::NoResults,
            details_fail: true,
            download: Mutex::new(None),
            searches_made: AtomicUsize::new(0),
            downloads_made: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl CatalogFetch for FakeFetch {
    async fn search_page(
        &self,
        query_text: &str,
        page: u32,
        _budget: &Budget,
    ) -> Result<String, FetchError> {
        self.searches_made.fetch_add(1, Ordering::Relaxed);
        if page == 0
            && let Some((_, file)) = self
                .searches
                .iter()
                .find(|(q, _)| q.eq_ignore_ascii_case(query_text))
        {
            return Ok(fixture(file));
        }
        match self.otherwise {
            Otherwise::NoResults => Ok(fixture("search_no_results.html")),
            Otherwise::Blocked => Err(FetchError::Source(SourceError::Blocked {
                url: "https://example.invalid/".into(),
                reason: BlockReason::HostNotAllowed,
            })),
        }
    }

    async fn details_page(&self, update_id: &str, _budget: &Budget) -> Result<String, FetchError> {
        if !self.details_fail && update_id.eq_ignore_ascii_case(DOWNLOAD_ID) {
            return Ok(fixture("details_realtek_10.79.50.1003.html"));
        }
        Err(FetchError::Source(SourceError::Network(
            "connection reset".into(),
        )))
    }

    async fn download_dialog(&self, _update_id: &str) -> Result<DownloadAnswer, SourceError> {
        self.downloads_made.fetch_add(1, Ordering::Relaxed);
        Ok(self
            .download
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(DownloadAnswer::Redirect))
    }

    fn normalize_download_url(&self, url: &str) -> Result<String, SourceError> {
        let https = url.replacen("http://", "https://", 1);
        if https.starts_with(PACKAGE_HOST) {
            Ok(https)
        } else {
            Err(SourceError::Blocked {
                url: url.to_owned(),
                reason: BlockReason::HostNotAllowed,
            })
        }
    }
}

fn source(fetch: Arc<FakeFetch>) -> MsCatalogSource {
    MsCatalogSource::with_fetch(
        fetch,
        CatalogConfig {
            concurrency: 1,
            ..CatalogConfig::default()
        },
    )
}

async fn search(
    source: &MsCatalogSource,
    budget: &Budget,
) -> (Result<SearchOutcome, SourceError>, Vec<DeviceResult>) {
    search_class(source, budget, "Net").await
}

/// The same device under another setup class.
async fn search_class(
    source: &MsCatalogSource,
    budget: &Budget,
    class: &str,
) -> (Result<SearchOutcome, SourceError>, Vec<DeviceResult>) {
    let mut nic = device(
        r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15\4&1",
        &[L1],
        &[r"PCI\VEN_10EC&DEV_8168&REV_15"],
    );
    nic.class_name = Some(class.to_owned());
    let system = system(Some("Micro-Star International Co., Ltd."), 26_200);
    let mut sink = VecSink::default();
    let outcome = source
        .search(
            SourceQuery {
                system: &system,
                devices: std::slice::from_ref(&nic),
                deeper: false,
                budget,
            },
            &mut sink,
        )
        .await;
    (outcome, sink.results())
}

#[tokio::test]
async fn an_empty_answer_is_a_complete_search_with_no_drafts() {
    let fetch = Arc::new(FakeFetch::new(&[]));
    let (outcome, results) = search(&source(Arc::clone(&fetch)), &budget()).await;
    let outcome = outcome.unwrap();
    assert_eq!(outcome.stopped, None);
    assert!(outcome.freshness.is_some());
    assert_eq!(results.len(), 1);
    let r = &results[0];
    assert_eq!(r.coverage.state, CoverageState::Complete);
    assert!(r.drafts.is_empty());
    assert_eq!(r.coverage.queries[0].level, IdLevel::MostSpecific);
    assert_eq!(r.coverage.queries[0].id, L1);
    assert!(!r.coverage.queries[0].cached);
}

#[tokio::test]
async fn failed_details_leave_the_device_partly_covered() {
    let fetch = Arc::new(FakeFetch::new(&[(L1, "search_l1_subsys_rev.html")]));
    let (outcome, results) = search(&source(Arc::clone(&fetch)), &budget()).await;
    assert!(outcome.is_ok());
    let r = &results[0];
    assert_eq!(r.coverage.state, CoverageState::Partial);
    assert_eq!(r.coverage.results, 15);
    assert_eq!(r.coverage.queries[0].reported_total, Some(15));
    assert!(!r.coverage.queries[0].capped);
    // Every draft comes from an undocumented source; rows with only never-offered labels
    // are screened out without a details request.
    for d in &r.drafts {
        assert!(d.risks.contains(&RiskFlag::FragileSource));
        assert_eq!(d.screened_out, Some(NotApplicableReason::OsLabel));
        assert!(d.package.is_none());
    }
}

#[tokio::test]
async fn the_second_search_comes_from_the_cache() {
    let fetch = Arc::new(FakeFetch::new(&[(L1, "search_l1_subsys_rev.html")]));
    let catalog = source(Arc::clone(&fetch));
    search_class(&catalog, &budget(), "USB").await.0.unwrap();
    let made = fetch.searches_made.load(Ordering::Relaxed);
    let (_, results) = search_class(&catalog, &budget(), "USB").await;
    assert_eq!(fetch.searches_made.load(Ordering::Relaxed), made);
    assert!(results[0].coverage.queries.iter().all(|q| q.cached));
}

#[tokio::test]
async fn an_often_updated_device_is_asked_again_past_the_cache() {
    let fetch = Arc::new(FakeFetch::new(&[(L1, "search_l1_subsys_rev.html")]));
    let catalog = source(Arc::clone(&fetch));
    search_class(&catalog, &budget(), "USB").await.0.unwrap();
    let made = fetch.searches_made.load(Ordering::Relaxed);
    // A network adapter's drivers change often: the Catalog is asked again.
    let (_, results) = search_class(&catalog, &budget(), "Net").await;
    assert!(fetch.searches_made.load(Ordering::Relaxed) > made);
    assert!(results[0].coverage.queries.iter().all(|q| !q.cached));
}

#[tokio::test]
async fn a_blocked_request_fails_the_source_as_a_whole() {
    let mut fake = FakeFetch::new(&[]);
    fake.otherwise = Otherwise::Blocked;
    let (outcome, results) = search(&source(Arc::new(fake)), &budget()).await;
    assert!(matches!(outcome, Err(SourceError::Blocked { .. })));
    assert_eq!(results[0].coverage.state, CoverageState::Failed);
}

#[tokio::test]
async fn a_cancelled_budget_reaches_no_device() {
    let fetch = Arc::new(FakeFetch::new(&[]));
    let b = budget();
    b.cancel.store(true, Ordering::Relaxed);
    let (outcome, results) = search(&source(Arc::clone(&fetch)), &b).await;
    assert_eq!(outcome.unwrap().stopped, Some(StopReason::Cancelled));
    assert!(results.is_empty());
    assert_eq!(fetch.searches_made.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn resolve_reads_the_file_url_and_hashes() {
    let fetch = Arc::new(FakeFetch::new(&[]));
    *fetch.download.lock().unwrap() = Some(DownloadAnswer::Page(fixture(
        "download_realtek_10.79.50.1003.html",
    )));
    let catalog = source(Arc::clone(&fetch));
    let package = catalog
        .resolve_package(&DOWNLOAD_ID.to_ascii_uppercase())
        .await
        .unwrap()
        .expect("a public package");
    assert!(package.url.starts_with(PACKAGE_HOST), "{}", package.url);
    assert_eq!(package.format, PackageFormat::Cab);
    let sha256 = package
        .hashes
        .iter()
        .find(|h| h.algorithm == HashAlgorithm::Sha256)
        .expect("SHA-256");
    assert_eq!(sha256.hex.len(), 64);
    assert!(
        sha256
            .hex
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    if let Some(sha1) = package
        .hashes
        .iter()
        .find(|h| h.algorithm == HashAlgorithm::Sha1)
    {
        assert_eq!(sha1.hex.len(), 40);
    }
    // Cached: a second lookup sends nothing.
    catalog.resolve_package(DOWNLOAD_ID).await.unwrap().unwrap();
    assert_eq!(fetch.downloads_made.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn resolve_gives_none_for_a_redirect_and_for_keys_that_are_not_update_ids() {
    let fetch = Arc::new(FakeFetch::new(&[]));
    let catalog = source(Arc::clone(&fetch));
    assert_eq!(catalog.resolve_package(DOWNLOAD_ID).await.unwrap(), None);
    // The "no public entry" answer is cached too.
    assert_eq!(catalog.resolve_package(DOWNLOAD_ID).await.unwrap(), None);
    assert_eq!(fetch.downloads_made.load(Ordering::Relaxed), 1);
    assert_eq!(
        catalog
            .resolve_package(r"C:\Windows\INF\oem1.inf")
            .await
            .unwrap(),
        None
    );
    assert_eq!(fetch.downloads_made.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn resolve_reports_other_statuses_as_unavailable() {
    let fetch = Arc::new(FakeFetch::new(&[]));
    *fetch.download.lock().unwrap() = Some(DownloadAnswer::Status(500));
    let catalog = source(fetch);
    assert!(matches!(
        catalog.resolve_package(DOWNLOAD_ID).await,
        Err(SourceError::Unavailable(_))
    ));
}

#[test]
fn a_capped_partition_counts_as_complete_with_too_many_results() {
    let nic = device(L1, &[L1], &[]);
    let run = super::DeviceRun {
        capped: true,
        answered: true,
        ..super::DeviceRun::default()
    };
    let state = run.state();
    assert_eq!(state, CoverageState::Complete);
    assert!(run.into_result(&nic, state).coverage.too_many_results);
    // Another gap keeps the device partial, and the flag stays off.
    let mut run = super::DeviceRun {
        capped: true,
        answered: true,
        ..super::DeviceRun::default()
    };
    run.note_failure(SourceError::Network("connection reset".into()));
    let state = run.state();
    assert_eq!(state, CoverageState::Partial);
    assert!(!run.into_result(&nic, state).coverage.too_many_results);
}
