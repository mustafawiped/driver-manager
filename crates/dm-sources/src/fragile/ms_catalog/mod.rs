//! FRAGILE: the Microsoft Update Catalog adapter (ARCHITECTURE.md 9.2, D22). The Catalog
//! is an undocumented HTML site with no API and no service-level agreement; every
//! element ID, URL parameter and script line this module reads is [de facto], verified
//! only on the saved responses in `tests/fixtures/catalog/`.
//!
//! Per device: the query planner ([`planner`]) gives the ID ladder L1 to L3; each search
//! is read page by page unless the list is capped at 1000 rows, in which case it is split
//! by quoted OS labels ([`labels`]) and a still-capped partition is never paged (the
//! device's coverage is then `Partial`). Rows whose labels are all never offered become
//! screened-out drafts without a details request; the others are read on their details
//! page and judged by the details gate ([`gate`]). The planner stops after the first
//! level that yields a passing candidate with a current label, unless the device needs a
//! driver or "search deeper" is set. Parsed answers are cached ([`cache`]), never HTML.
//!
//! Metadata only. `resolve_package` reads `DownloadDialog.aspx` for the file URL and
//! hashes; nothing is downloaded in Phase 3.

pub mod base64;
pub mod cache;
mod fetch;
pub mod gate;
pub(crate) mod html;
pub mod labels;
mod pace;
pub mod parse;
pub mod planner;

use dm_core::lang::Text;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use async_trait::async_trait;
use dm_core::{
    candidate::{
        HashAlgorithm, InstallMethod, NotApplicableReason, OsLabelClass, PackageFormat, PackageRef,
        PublishedHash,
    },
    device::Device,
    error::SourceError,
    ids::SourceId,
    ipc::AllowedHost,
    plan::RiskFlag,
    platform::Budget,
    search::{CoverageState, IdLevel, QueryRecord, SourceCoverage, StopReason},
    signature::SignatureKind,
    source::{
        CandidateDraft, DeviceResult, DriverSource, FreshnessRecord, SearchOutcome, SearchSink,
        SourceDescriptor, SourceQuery, TrustTier,
    },
    system::SystemInfo,
    version::DriverDate,
};
use dm_net::{AllowList, HostLimits, NetClient, NetConfig};
use serde::{Deserialize, Serialize};

use self::{
    cache::{
        DETAILS_TTL, NO_PACKAGE_TTL, PACKAGE_TTL, ParsedCache, SEARCH_TTL, details_key,
        package_key, search_key,
    },
    fetch::{CatalogFetch, DownloadAnswer, FetchError, NetFetch},
    gate::{GateReport, GateVerdict},
    labels::LabelMap,
    parse::{CatalogDetails, ParseError, SearchPage, SearchRow, normalize_guid},
    planner::{needs_deeper_search, plan_queries, query_text, quoted},
};
use crate::{
    clock::{now_rfc3339, now_utc, oldest, rfc3339},
    offer_history::{OfferHistory, OfferStatus, normalize_title},
};

/// The Catalog's page host, the one host the adapter sends requests to.
pub const CATALOG_HOST: &str = "www.catalog.update.microsoft.com";

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Aranan cihazların hardware ID ve compatible ID değerleri (ID merdiveninin L1-L3 düzeyleri; yalnızca sınıf ya da yalnızca üretici kimlikleri ve cihaz adları hiçbir zaman gönderilmez), sınırlı listeler için tırnak içinde işletim sistemi etiketleri, ayrıntıları okunan satırların güncelleme kimlikleri ve her aramada her Windows Update sonucunun güncelleme kimliği.",
    "The hardware IDs and compatible IDs of the devices searched for (levels L1-L3 of the ID ladder; class-only or vendor-only IDs and device names are never sent), operating system labels in quotes for limited lists, the update IDs of rows whose details are read, and the update ID of every Windows Update result in each search.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::MicrosoftUpdateCatalog,
    name: "Microsoft Update Catalog",
    tier: TrustTier::FragileScrape,
    priority: 1,
    sends: SENDS,
};

/// Pages read for one list at most (1000 rows / 25 per page).
const MAX_PAGES: u32 = 40;
/// Rows with the same title and size whose details are tried in turn when the first
/// does not list the device's ID.
const MAX_TWINS_TRIED: usize = 3;
/// Devices in a row that fail before the source gives up as a whole.
const MAX_FAILED_DEVICES_IN_A_ROW: usize = 3;

/// Settings of the adapter.
#[derive(Clone, Default)]
pub struct CatalogConfig {
    /// Catalog requests at once: 1 (default) or 2 (`Settings::catalog_concurrency`).
    pub concurrency: u8,
    /// Directory of the on-disk part of the parsed-result cache; `None` keeps it in memory.
    pub cache_dir: Option<PathBuf>,
    /// Size cap of the on-disk cache; 0 means [`cache::DEFAULT_MAX_DISK_BYTES`].
    pub max_cache_bytes: u64,
    /// Catalog language names of this Windows (for example `English`) for the details
    /// gate's language check; `None` turns the check off.
    pub languages: Option<Vec<String>>,
    /// The Windows Update offer history, for `PossiblyWithdrawn` and
    /// `NotOfferedByWindowsUpdate` (D34).
    pub offer_history: Option<Arc<OfferHistory>>,
}

/// The Microsoft Update Catalog as a [`DriverSource`].
pub struct MsCatalogSource {
    fetch: Arc<dyn CatalogFetch>,
    cache: ParsedCache,
    labels: &'static LabelMap,
    concurrency: usize,
    languages: Option<Vec<String>>,
    offer_history: Option<Arc<OfferHistory>>,
    /// Update ID to `_originalSize`, from the search rows seen, for `resolve_package`.
    sizes: Mutex<HashMap<String, u64>>,
}

impl MsCatalogSource {
    /// The adapter on `client`, which should come from [`MsCatalogSource::client`].
    pub fn new(client: NetClient, config: CatalogConfig) -> Self {
        Self::with_fetch(Arc::new(NetFetch::new(client)), config)
    }

    /// The Catalog's HTTP client: the Catalog rows of `allowlist`, the D36 rewrite table,
    /// and the Catalog's politeness limits (`concurrency` clamped to 1 or 2, starts 2 to
    /// 3 s apart).
    pub fn client(allowlist: &[AllowedHost], concurrency: u8) -> Result<NetClient, SourceError> {
        let allow = AllowList::for_source(allowlist, SourceId::MicrosoftUpdateCatalog)?;
        let config = NetConfig {
            label: "catalog",
            ..NetConfig::default()
        }
        .with_host_limits(CATALOG_HOST, HostLimits::catalog(concurrency));
        Ok(NetClient::new(allow, config)?)
    }

    pub(crate) fn with_fetch(fetch: Arc<dyn CatalogFetch>, config: CatalogConfig) -> Self {
        let cache = match &config.cache_dir {
            Some(dir) => ParsedCache::with_dir(
                dir,
                if config.max_cache_bytes == 0 {
                    cache::DEFAULT_MAX_DISK_BYTES
                } else {
                    config.max_cache_bytes
                },
            ),
            None => ParsedCache::in_memory(),
        };
        Self {
            fetch,
            cache,
            labels: LabelMap::builtin(),
            concurrency: usize::from(config.concurrency.clamp(1, 2)),
            languages: config.languages,
            offer_history: config.offer_history,
            sizes: Mutex::new(HashMap::new()),
        }
    }

    /// The label map's version, for "data as of" in About (D39).
    pub fn label_map_version(&self) -> &str {
        self.labels.version()
    }
}

/// How a request ended when it gave no page.
enum Halt {
    /// The budget stopped the search.
    Stopped(StopReason),
    /// The source failed as a whole: blocked by the allow-list, or a changed format.
    Fatal(SourceError),
}

/// A request failed for this device only (network, HTTP status, the Catalog's error page).
enum PageError {
    Halt(Halt),
    Failed(SourceError),
}

impl From<FetchError> for PageError {
    fn from(e: FetchError) -> Self {
        match e {
            FetchError::Stopped(reason) => PageError::Halt(Halt::Stopped(reason)),
            FetchError::Source(e) => classify(e),
        }
    }
}

impl From<ParseError> for PageError {
    fn from(e: ParseError) -> Self {
        classify(e.into())
    }
}

fn classify(e: SourceError) -> PageError {
    match e {
        e @ (SourceError::Blocked { .. } | SourceError::FormatChanged { .. }) => {
            PageError::Halt(Halt::Fatal(e))
        }
        e => PageError::Failed(e),
    }
}

/// One package found for a device: a search row, and the rows with the same title and
/// size (the same package published again under other product labels).
#[derive(Debug, Clone)]
struct Package {
    row: SearchRow,
    twins: Vec<String>,
    products: Vec<String>,
}

/// What the adapter has for one device so far.
#[derive(Default)]
struct DeviceRun {
    queries: Vec<QueryRecord>,
    packages: Vec<Package>,
    seen: HashSet<String>,
    processed: usize,
    drafts: Vec<CandidateDraft>,
    rows: u32,
    partial: bool,
    answered: bool,
    /// A device whose drivers change often (`often_updated`): its searches skip the cache.
    fresh: bool,
    /// A search narrowed by Windows version still hit the Catalog's result cap: only the
    /// newest rows were read (the Catalog lists the most recently updated first).
    capped: bool,
    failure: Option<SourceError>,
    data_as_of: Option<String>,
}

impl DeviceRun {
    fn note_failure(&mut self, e: SourceError) {
        tracing::info!(error = %e, "Catalog request failed for a device");
        self.partial = true;
        self.failure = Some(e);
    }

    fn add_rows(&mut self, rows: Vec<SearchRow>) {
        for row in rows {
            if !self.seen.insert(row.update_id.clone()) {
                continue;
            }
            self.rows += 1;
            let title = normalize_title(&row.title);
            if let Some(p) = self.packages.iter_mut().find(|p| {
                p.row.size_bytes == row.size_bytes && normalize_title(&p.row.title) == title
            }) {
                p.twins.push(row.update_id.clone());
                for product in &row.products {
                    if !p.products.contains(product) {
                        p.products.push(product.clone());
                    }
                }
                continue;
            }
            self.packages.push(Package {
                products: row.products.clone(),
                row,
                twins: Vec::new(),
            });
        }
    }

    fn current_passed(&self) -> bool {
        self.drafts
            .iter()
            .any(|d| d.screened_out.is_none() && d.os_label_class == Some(OsLabelClass::Current))
    }

    fn state(&self) -> CoverageState {
        if !self.answered && self.failure.is_some() {
            CoverageState::Failed
        } else if self.partial || self.failure.is_some() {
            CoverageState::Partial
        } else {
            CoverageState::Complete
        }
    }

    fn into_result(self, device: &Device, state: CoverageState) -> DeviceResult {
        DeviceResult {
            device_id: device.id.clone(),
            drafts: self.drafts,
            coverage: SourceCoverage {
                too_many_results: self.capped && state == CoverageState::Complete,
                source: SourceId::MicrosoftUpdateCatalog,
                state,
                results: self.rows,
                queries: self.queries,
                checked_at: Some(now_rfc3339()),
                data_as_of: self.data_as_of,
            },
        }
    }
}

/// The result of reading one package's details.
struct Detailed {
    details: CatalogDetails,
    report: GateReport,
    at: String,
}

impl MsCatalogSource {
    async fn search_page(
        &self,
        text: &str,
        page: u32,
        fresh: bool,
        budget: &Budget,
    ) -> Result<(SearchPage, bool, String), PageError> {
        let key = search_key(text, page);
        if !fresh && let Some(hit) = self.cache.get::<SearchPage>(&key, now_utc()) {
            return Ok((hit.value, true, hit.stored_at));
        }
        let html = self.fetch.search_page(text, page, budget).await?;
        let parsed = parse::parse_search(&html);
        tracing::info!(
            page,
            bytes = html.len(),
            answer = match &parsed {
                Ok(p) if p.count.is_some() => "results",
                Ok(_) => "no results",
                Err(parse::ParseError::Incident) => "incident",
                Err(_) => "changed format",
            },
            "Catalog search page read"
        );
        let parsed = parsed?;
        let now = now_utc();
        // A short page is an incident page: used, never cached.
        if !parsed.is_short() {
            let ttl = if parsed.count.is_none() && page == 0 {
                self.cache.note_empty(text, now)
            } else {
                if page == 0 {
                    self.cache.note_not_empty(text);
                }
                SEARCH_TTL
            };
            self.cache.put(&key, &parsed, ttl, now);
        }
        Ok((parsed, false, rfc3339(now)))
    }

    /// One search: all pages of a list below the cap, only page 0 of a capped list.
    /// `Ok(None)` when it failed for this device (noted in `run`).
    async fn run_query(
        &self,
        run: &mut DeviceRun,
        level: IdLevel,
        id: &str,
        partition: Option<&str>,
        budget: &Budget,
    ) -> Result<Option<bool>, Halt> {
        let text = query_text(id, partition);
        let mut record = QueryRecord {
            level,
            id: id.to_owned(),
            partition: partition.map(quoted),
            reported_total: None,
            rows: 0,
            capped: false,
            cached: true,
            at: String::new(),
        };
        let mut page = 0u32;
        let mut capped = false;
        loop {
            let (answer, cached, at) = match self.search_page(&text, page, run.fresh, budget).await
            {
                Ok(answer) => answer,
                Err(e) => {
                    if page > 0 {
                        run.queries.push(record);
                    }
                    return match e {
                        PageError::Halt(h) => Err(h),
                        PageError::Failed(e) => {
                            run.note_failure(e);
                            Ok(None)
                        }
                    };
                }
            };
            run.answered = true;
            if page == 0 {
                record.reported_total = answer.count.map(|c| c.total);
                record.capped = answer.is_capped();
                record.at = at.clone();
                capped = answer.is_capped();
            }
            record.rows += u32::try_from(answer.rows.len()).unwrap_or(u32::MAX);
            record.cached &= cached;
            run.data_as_of = oldest(run.data_as_of.take(), Some(&at));
            let short = answer.is_short();
            if short {
                run.partial = true;
            }
            let pages = answer.pages();
            run.add_rows(answer.rows);
            if capped {
                // A capped partition stays capped: only the newest rows were read (D22).
                if partition.is_some() {
                    run.capped = true;
                }
                break;
            }
            page += 1;
            if short || page >= pages || page >= MAX_PAGES {
                break;
            }
        }
        if let Ok(mut sizes) = self.sizes.lock() {
            for p in &run.packages {
                sizes.insert(p.row.update_id.clone(), p.row.size_bytes);
            }
        }
        run.queries.push(record);
        Ok(Some(capped))
    }

    async fn details(
        &self,
        update_id: &str,
        budget: &Budget,
    ) -> Result<(CatalogDetails, String), PageError> {
        let key = details_key(update_id);
        if let Some(hit) = self.cache.get::<CatalogDetails>(&key, now_utc()) {
            return Ok((hit.value, hit.stored_at));
        }
        let html = self.fetch.details_page(update_id, budget).await?;
        let details = parse::parse_details(&html, Some(update_id))?;
        let now = now_utc();
        self.cache.put(&key, &details, DETAILS_TTL, now);
        Ok((details, rfc3339(now)))
    }

    /// Reads a package's details and runs the gate, trying the package's twins when the
    /// first page does not list the device's ID.
    async fn detail_package(
        &self,
        package: &Package,
        device: &Device,
        system: &SystemInfo,
        budget: &Budget,
    ) -> Result<Detailed, PageError> {
        let ids = std::iter::once(&package.row.update_id)
            .chain(package.twins.iter().take(MAX_TWINS_TRIED - 1));
        let mut last: Option<Detailed> = None;
        for update_id in ids {
            let (details, at) = self.details(update_id, budget).await?;
            let report = gate::check(device, &details, system, self.languages.as_deref());
            let no_id = matches!(
                report.verdict,
                GateVerdict::Failed {
                    reason: NotApplicableReason::DetailsGate,
                    ..
                }
            ) && gate::match_id(device, &details.hardware_ids).is_none();
            let done = Detailed {
                details,
                report,
                at,
            };
            if !no_id {
                return Ok(done);
            }
            last = Some(done);
        }
        last.ok_or_else(|| PageError::Failed(SourceError::Unavailable("no update ID".into())))
    }

    /// Turns the packages found since the last call into drafts. `Ok(false)` when a
    /// details request failed for this device (the rest stay undetailed).
    async fn process(
        &self,
        run: &mut DeviceRun,
        device: &Device,
        system: &SystemInfo,
        budget: &Budget,
    ) -> Result<bool, Halt> {
        let mut pending = Vec::new();
        for i in run.processed..run.packages.len() {
            let class = self.labels.classify_products(&run.packages[i].products);
            if class.is_some_and(OsLabelClass::is_never_offered) {
                let at = run.data_as_of.clone();
                let draft = self.draft(device, &run.packages[i], class, None, at);
                run.drafts.push(draft);
            } else {
                pending.push((i, class));
            }
        }
        run.processed = run.packages.len();
        let mut ok = true;
        for (n, chunk) in pending.chunks(self.concurrency).enumerate() {
            if !ok {
                // Rows left without details: the device is only partly covered.
                run.partial = true;
                let _ = n;
                break;
            }
            let results = match chunk {
                [(a, _), (b, _)] => {
                    let (ra, rb) = tokio::join!(
                        self.detail_package(&run.packages[*a], device, system, budget),
                        self.detail_package(&run.packages[*b], device, system, budget),
                    );
                    vec![ra, rb]
                }
                _ => {
                    let mut out = Vec::new();
                    for (i, _) in chunk {
                        out.push(
                            self.detail_package(&run.packages[*i], device, system, budget)
                                .await,
                        );
                    }
                    out
                }
            };
            for ((i, class), result) in chunk.iter().zip(results) {
                match result {
                    Ok(detailed) => {
                        let at = oldest(Some(detailed.at.clone()), run.data_as_of.as_deref());
                        let draft =
                            self.draft(device, &run.packages[*i], *class, Some(&detailed), at);
                        run.drafts.push(draft);
                    }
                    Err(PageError::Halt(h)) => return Err(h),
                    Err(PageError::Failed(e)) => {
                        run.note_failure(e);
                        ok = false;
                    }
                }
            }
        }
        Ok(ok)
    }

    fn draft(
        &self,
        device: &Device,
        package: &Package,
        class: Option<OsLabelClass>,
        detailed: Option<&Detailed>,
        data_as_of: Option<String>,
    ) -> CandidateDraft {
        let row = &package.row;
        let details = detailed.map(|d| &d.details);
        let report = detailed.map(|d| &d.report);
        let source_key = details.map_or_else(|| row.update_id.clone(), |d| d.update_id.clone());
        let title = details.map_or_else(|| row.title.clone(), |d| d.title.clone());
        let mut risks = vec![RiskFlag::FragileSource];
        if class.is_some_and(OsLabelClass::is_legacy) {
            risks.push(RiskFlag::BuiltForOlderWindows);
        }
        let status = self
            .offer_history
            .as_ref()
            .map_or(OfferStatus::Unknown, |h| {
                h.status(&device.id, &source_key, &title, now_utc())
            });
        match status {
            OfferStatus::Withdrawn => {
                risks.push(RiskFlag::PossiblyWithdrawn);
                risks.push(RiskFlag::NotOfferedByWindowsUpdate);
            }
            OfferStatus::NotOffered => risks.push(RiskFlag::NotOfferedByWindowsUpdate),
            OfferStatus::Offered | OfferStatus::Unknown => {}
        }
        if report.is_some_and(|r| r.made_for_other_maker) {
            risks.push(RiskFlag::MadeForOtherMaker);
            if status != OfferStatus::Offered
                && !risks.contains(&RiskFlag::NotOfferedByWindowsUpdate)
            {
                risks.push(RiskFlag::NotOfferedByWindowsUpdate);
            }
        }
        let screened_out = if class.is_some_and(OsLabelClass::is_never_offered) {
            Some(NotApplicableReason::OsLabel)
        } else {
            match report.map(|r| &r.verdict) {
                Some(GateVerdict::Failed { reason, .. }) => Some(*reason),
                _ => None,
            }
        };
        let products = details
            .map(|d| d.products.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| package.products.clone());
        CandidateDraft {
            device_id: device.id.clone(),
            source_key,
            title,
            provider: details.and_then(|d| d.provider.clone().or_else(|| d.company.clone())),
            version: details.and_then(|d| d.version).or(row.version),
            date: details.and_then(|d| d.version_date),
            matched_id: report.and_then(|r| r.passed()).map(|m| m.id.clone()),
            os_applicability: (!products.is_empty()).then(|| products.join("; ")),
            arch: report.and_then(|r| r.arch),
            inf_class: details.and_then(|d| d.driver_class.clone()),
            optional: false,
            package: None,
            install_method: InstallMethod::InfPackage,
            expected_signature: SignatureKind::Unknown,
            risks,
            os_label_class: class,
            screened_out,
            windows_rank: None,
            data_as_of,
        }
    }

    async fn search_device(
        &self,
        run: &mut DeviceRun,
        device: &Device,
        system: &SystemInfo,
        deeper: bool,
        budget: &Budget,
    ) -> Result<(), Halt> {
        let plan = plan_queries(device);
        let deep = deeper || needs_deeper_search(device);
        // Checked today or yesterday: the cache answers (SEARCH_TTL), unless the device's
        // drivers change often.
        run.fresh = dm_core::device::often_updated(device);
        let partitions = self.labels.partitions(system.os.build);
        for q in plan {
            let Some(capped) = self.run_query(run, q.level, &q.id, None, budget).await? else {
                return Ok(());
            };
            if capped {
                for label in &partitions.current {
                    if self
                        .run_query(run, q.level, &q.id, Some(label), budget)
                        .await?
                        .is_none()
                    {
                        return Ok(());
                    }
                }
                if !self.process(run, device, system, budget).await? {
                    return Ok(());
                }
                if deep || !run.current_passed() {
                    for label in &partitions.legacy {
                        if self
                            .run_query(run, q.level, &q.id, Some(label), budget)
                            .await?
                            .is_none()
                        {
                            return Ok(());
                        }
                    }
                }
            }
            if !self.process(run, device, system, budget).await? {
                return Ok(());
            }
            if !deep && run.current_passed() {
                break;
            }
        }
        Ok(())
    }
}

/// The stored form of a `DownloadDialog.aspx` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredPackage {
    url: String,
    file_name: String,
    sha256: Option<String>,
    sha1: Option<String>,
}

fn package_format(file_name: &str) -> Option<PackageFormat> {
    let ext = file_name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "cab" => Some(PackageFormat::Cab),
        "exe" => Some(PackageFormat::Exe),
        "msi" => Some(PackageFormat::Msi),
        _ => None,
    }
}

/// A base64 digest as lowercase hex, checked for the algorithm's length.
fn digest_hex(base64_text: &str, len: usize, what: &str) -> Result<String, SourceError> {
    match base64::decode(base64_text.trim()) {
        Some(bytes) if bytes.len() == len => Ok(base64::to_hex(&bytes)),
        _ => Err(SourceError::FormatChanged {
            context: "Catalog DownloadDialog.aspx answer",
            detail: format!("unexpected {what} digest"),
        }),
    }
}

impl MsCatalogSource {
    async fn lookup_package(&self, update_id: &str) -> Result<Option<StoredPackage>, SourceError> {
        let key = package_key(update_id);
        if let Some(hit) = self.cache.get::<Option<StoredPackage>>(&key, now_utc()) {
            return Ok(hit.value);
        }
        let answer = self.fetch.download_dialog(update_id).await?;
        let html = match answer {
            DownloadAnswer::Redirect => {
                self.cache
                    .put(&key, &None::<StoredPackage>, NO_PACKAGE_TTL, now_utc());
                return Ok(None);
            }
            DownloadAnswer::Status(status) => {
                return Err(SourceError::Unavailable(format!(
                    "the Microsoft Update Catalog answered HTTP {status} to DownloadDialog.aspx"
                )));
            }
            DownloadAnswer::Page(html) => html,
        };
        let files = parse::parse_download(&html, update_id)?;
        let [file] = files.as_slice() else {
            return Err(SourceError::FormatChanged {
                context: "Catalog DownloadDialog.aspx answer",
                detail: format!("{} files for one driver update", files.len()),
            });
        };
        let url = self.fetch.normalize_download_url(&file.url)?;
        let file_name = match &file.file_name {
            Some(name) => name.clone(),
            None => url.rsplit('/').next().unwrap_or_default().to_owned(),
        };
        if !PackageRef::is_valid_file_name(&file_name) {
            return Err(SourceError::FormatChanged {
                context: "Catalog DownloadDialog.aspx answer",
                detail: "unexpected file name".into(),
            });
        }
        let sha256 = file
            .sha256_base64
            .as_deref()
            .map(|d| digest_hex(d, 32, "SHA-256"))
            .transpose()?;
        let sha1 = file
            .sha1_base64
            .as_deref()
            .map(|d| digest_hex(d, 20, "SHA-1"))
            .transpose()?;
        let stored = StoredPackage {
            url,
            file_name,
            sha256,
            sha1,
        };
        self.cache
            .put(&key, &Some(stored.clone()), PACKAGE_TTL, now_utc());
        Ok(Some(stored))
    }
}

#[async_trait]
impl DriverSource for MsCatalogSource {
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
        let mut outcome = SearchOutcome::default();
        let mut newest: Option<DriverDate> = None;
        let mut failed_in_a_row = 0usize;
        for device in query.devices {
            if let Some(reason) = query.budget.stop_reason(Instant::now()) {
                outcome.stopped = Some(reason);
                break;
            }
            let mut run = DeviceRun::default();
            let result = self
                .search_device(&mut run, device, query.system, query.deeper, query.budget)
                .await;
            for d in run.drafts.iter().filter(|d| d.screened_out.is_none()) {
                newest = newest.max(d.date);
            }
            outcome.data_as_of = oldest(outcome.data_as_of.take(), run.data_as_of.as_deref());
            match result {
                Ok(()) => {
                    let state = run.state();
                    let failure = run.failure.take();
                    sink.device_done(run.into_result(device, state));
                    if state == CoverageState::Failed {
                        failed_in_a_row += 1;
                        if failed_in_a_row >= MAX_FAILED_DEVICES_IN_A_ROW
                            && let Some(e) = failure
                        {
                            return Err(e);
                        }
                    } else {
                        failed_in_a_row = 0;
                    }
                }
                Err(Halt::Stopped(reason)) => {
                    if run.answered {
                        sink.device_done(run.into_result(device, CoverageState::Partial));
                    }
                    outcome.stopped = Some(reason);
                    break;
                }
                Err(Halt::Fatal(e)) => {
                    tracing::warn!(error = %e, "the Catalog adapter stopped");
                    sink.device_done(run.into_result(device, CoverageState::Failed));
                    return Err(e);
                }
            }
        }
        outcome.freshness = Some(FreshnessRecord {
            source: SourceId::MicrosoftUpdateCatalog,
            checked_at: now_rfc3339(),
            metadata_version: None,
            newest_driver: newest,
        });
        Ok(outcome)
    }

    /// `DownloadDialog.aspx` for one update ID (a Catalog row or a Windows Update result):
    /// `Ok(None)` when it answers HTTP 302 (no public download), and for a key that is not
    /// an update ID.
    async fn resolve_package(&self, source_key: &str) -> Result<Option<PackageRef>, SourceError> {
        let Some(update_id) = normalize_guid(source_key) else {
            return Ok(None);
        };
        let Some(stored) = self.lookup_package(&update_id).await? else {
            return Ok(None);
        };
        let format =
            package_format(&stored.file_name).ok_or_else(|| SourceError::FormatChanged {
                context: "Catalog DownloadDialog.aspx answer",
                detail: "unexpected file type".into(),
            })?;
        let mut hashes = Vec::new();
        if let Some(hex) = stored.sha256 {
            hashes.push(PublishedHash {
                algorithm: HashAlgorithm::Sha256,
                hex,
            });
        }
        if let Some(hex) = stored.sha1 {
            hashes.push(PublishedHash {
                algorithm: HashAlgorithm::Sha1,
                hex,
            });
        }
        let size_bytes = self
            .sizes
            .lock()
            .ok()
            .and_then(|s| s.get(&update_id).copied());
        Ok(Some(PackageRef {
            url: stored.url,
            file_name: stored.file_name,
            size_bytes,
            hashes,
            format,
        }))
    }
}

#[cfg(test)]
mod tests;
