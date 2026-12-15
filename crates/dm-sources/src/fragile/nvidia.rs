//! NVIDIA (ARCHITECTURE.md 9.7, Phase 5): the lookup behind nvidia.com's manual driver
//! search (oem_sources.md NV-1 to NV-5). Fragile, and off by default (`Settings`).
//!
//! 1. Two tables from `https://www.nvidia.com/Download/API/lookupValueSearch.aspx`:
//!    `TypeID=3` maps product names to `pfid`, `TypeID=4` maps OS names to `osID`. The GPU's
//!    device name (without the leading "NVIDIA ") is looked up in the first; "Windows 11" or
//!    "Windows 10 64-bit" in the second.
//! 2. `https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/
//!    AjaxDriverService.php?func=DriverManualLookup&pfid=<pfid>&osID=<osID>&dch=1&...`
//!    answers JSON with the newest driver for that product and OS (`Version`, a release
//!    date, `DownloadURL`). When it lists the products the driver supports, the GPU must be
//!    among them. Any other shape fails closed. `IsWHQL` is ignored: the signature is
//!    checked on the file.
//!
//! The package is NVIDIA's full installer, which runs vendor code and is not extractable to
//! an INF by a documented switch, so the draft is `VendorInstaller`: the pipeline keeps it
//! link-out only until D5 allows vendor installers. Its version is the marketing version
//! (`621.47`), not the INF version, so `version` stays `None` and the comparison rests on
//! the date. On portables and all-in-ones the pipeline adds `ReplacesOemDriver`.

use dm_core::lang::Text;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use dm_core::{
    candidate::{InstallMethod, PackageFormat, PackageRef},
    device::{Device, DeviceCategory},
    error::SourceError,
    ids::SourceId,
    plan::RiskFlag,
    platform::Budget,
    search::CoverageState,
    signature::SignatureKind,
    source::{
        CandidateDraft, DriverSource, LinkDraft, SearchOutcome, SearchSink, SourceDescriptor,
        SourceQuery, TrustTier,
    },
    system::SystemInfo,
    version::DriverDate,
};

use crate::{
    clock::now_rfc3339,
    vendor::{
        FetchError, Fetched, MAX_DOC_BYTES, Memo, MetaFetch, NetMetaFetch, changed, child_text,
        children, decode_text, deliver, file_name_of, is_windows_11, parse_xml, source_client,
        stopped,
    },
};

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Sorguda ekran kartının pfid değeri ve işletim sisteminin osID değeri.",
    "The graphics card's pfid value and the operating system's osID value in the query.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::Nvidia,
    name: "NVIDIA",
    tier: TrustTier::FragileScrape,
    priority: 3,
    sends: SENDS,
};

const PRODUCTS_URL: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3";
const OS_URL: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=4";
const LOOKUP_BASE: &str =
    "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php";
const CONTEXT_TABLE: &str = "NVIDIA lookup table";
const CONTEXT_LOOKUP: &str = "NVIDIA driver lookup";
const TABLE_TTL: Duration = Duration::from_secs(24 * 3600);
const LOOKUP_TTL: Duration = Duration::from_secs(6 * 3600);

/// One `LookupValue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupValue {
    pub name: String,
    pub value: u32,
}

/// The newest driver the lookup names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvidiaDriver {
    pub id: String,
    pub name: String,
    pub version: String,
    pub date: Option<DriverDate>,
    pub download_url: String,
    pub details_url: Option<String>,
    /// Normalized product names, when the answer lists them.
    pub products: Option<Vec<String>>,
}

/// Parses a `lookupValueSearch.aspx` table.
pub fn parse_table(xml: &str) -> Result<Vec<LookupValue>, SourceError> {
    let doc = parse_xml(xml, CONTEXT_TABLE)?;
    let root = doc.root_element();
    let values = crate::vendor::child(root, "LookupValues")
        .filter(|_| root.tag_name().name() == "LookupValueSearch")
        .ok_or_else(|| changed(CONTEXT_TABLE, "no LookupValueSearch/LookupValues"))?;
    let out: Vec<LookupValue> = children(values, "LookupValue")
        .filter_map(|v| {
            Some(LookupValue {
                name: child_text(v, "Name")?,
                value: child_text(v, "Value")?.parse().ok()?,
            })
        })
        .collect();
    if out.is_empty() {
        return Err(changed(CONTEXT_TABLE, "no values"));
    }
    Ok(out)
}

/// A product name as compared: without a leading "NVIDIA ", lowercase, single spaces.
pub fn normalize_name(name: &str) -> String {
    let lower = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    lower
        .strip_prefix("nvidia ")
        .map(str::to_owned)
        .unwrap_or(lower)
}

/// The `pfid` for a device name: the first table entry with the same normalized name.
pub fn find_pfid(products: &[LookupValue], device_name: &str) -> Option<u32> {
    let wanted = normalize_name(device_name);
    products
        .iter()
        .find(|p| normalize_name(&p.name) == wanted)
        .map(|p| p.value)
}

/// The `osID` for this PC (x64 only).
pub fn find_os_id(oses: &[LookupValue], system: &SystemInfo) -> Option<u32> {
    let wanted = if is_windows_11(system) {
        "windows 11"
    } else {
        "windows 10 64-bit"
    };
    oses.iter()
        .find(|o| o.name.trim().eq_ignore_ascii_case(wanted))
        .map(|o| o.value)
}

/// `%XX` decoding; invalid escapes stay as they are.
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(u8::try_from(hi * 16 + lo).unwrap_or(b'?'));
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `Tue Dec 01, 2026`.
fn parse_release_date(s: &str) -> Option<DriverDate> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let parts: Vec<&str> = s.split([' ', ',']).filter(|p| !p.is_empty()).collect();
    let [_, month, day, year] = parts.as_slice() else {
        return None;
    };
    let month = MONTHS
        .iter()
        .position(|m| month.to_ascii_lowercase().starts_with(m))?
        + 1;
    DriverDate::new(
        year.parse().ok()?,
        u8::try_from(month).ok()?,
        day.parse().ok()?,
    )
}

/// Parses a `DriverManualLookup` answer. `Ok(None)` when NVIDIA reports no driver.
pub fn parse_lookup(json: &str) -> Result<Option<NvidiaDriver>, SourceError> {
    let v: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| changed(CONTEXT_LOOKUP, format!("not JSON: {e}")))?;
    let str_of = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    match str_of(&v, "Success").as_deref() {
        Some("1") => {}
        Some("0") => return Ok(None),
        other => return Err(changed(CONTEXT_LOOKUP, format!("Success {other:?}"))),
    }
    let ids = v
        .get("IDS")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| changed(CONTEXT_LOOKUP, "no IDS array"))?;
    let Some(first) = ids.first() else {
        return Ok(None);
    };
    let info = first
        .get("downloadInfo")
        .ok_or_else(|| changed(CONTEXT_LOOKUP, "no downloadInfo"))?;
    if str_of(info, "Success").as_deref() != Some("1") {
        return Ok(None);
    }
    let need = |k: &str| {
        str_of(info, k)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| changed(CONTEXT_LOOKUP, format!("no {k}")))
    };
    let products = info
        .get("series")
        .and_then(serde_json::Value::as_array)
        .map(|series| {
            series
                .iter()
                .filter_map(|s| s.get("products").and_then(serde_json::Value::as_array))
                .flatten()
                .filter_map(|p| str_of(p, "productName"))
                .map(|p| normalize_name(&percent_decode(&p)))
                .collect()
        });
    let version = need("Version")?;
    if !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(changed(CONTEXT_LOOKUP, "unexpected Version"));
    }
    Ok(Some(NvidiaDriver {
        id: need("ID")?,
        name: percent_decode(&need("Name")?),
        version,
        date: str_of(info, "ReleaseDateTime").and_then(|d| parse_release_date(&d)),
        download_url: need("DownloadURL")?,
        details_url: str_of(info, "DetailsURL"),
        products,
    }))
}

/// The GPU's `PCI\VEN_10DE&DEV_xxxx` ID, when the device is an NVIDIA display adapter.
fn nvidia_gpu_id(device: &Device) -> Option<String> {
    if device.category != DeviceCategory::Display {
        return None;
    }
    device
        .hardware_ids
        .iter()
        .find(|id| {
            let u = id.to_ascii_uppercase();
            u.starts_with(r"PCI\VEN_10DE&DEV_") && u.len() == r"PCI\VEN_10DE&DEV_".len() + 4
        })
        .cloned()
}

/// The draft for a GPU and the driver the lookup named.
pub(crate) fn draft_for(
    device: &Device,
    driver: &NvidiaDriver,
    fetch: &dyn MetaFetch,
    data_as_of: &str,
) -> Option<CandidateDraft> {
    let matched = nvidia_gpu_id(device)?;
    if let Some(products) = &driver.products
        && !products.contains(&normalize_name(&device.name))
    {
        tracing::info!(gpu = %device.name, "NVIDIA's answer does not list this GPU");
        return None;
    }
    let url = fetch.normalize_download_url(&driver.download_url).ok()?;
    let file_name = file_name_of(&url).filter(|f| f.to_ascii_lowercase().ends_with(".exe"))?;
    Some(CandidateDraft {
        device_id: device.id.clone(),
        source_key: format!("nvidia:{}", driver.id),
        title: format!("{} {}", driver.name, driver.version),
        provider: Some("NVIDIA".to_owned()),
        version: None,
        date: driver.date,
        matched_id: Some(matched),
        os_applicability: None,
        arch: None,
        inf_class: Some("Display".to_owned()),
        optional: false,
        package: Some(PackageRef {
            url,
            file_name,
            size_bytes: None,
            hashes: Vec::new(),
            format: PackageFormat::Exe,
        }),
        install_method: InstallMethod::VendorInstaller,
        expected_signature: SignatureKind::Unknown,
        risks: vec![RiskFlag::FragileSource, RiskFlag::RunsVendorCode],
        os_label_class: None,
        screened_out: None,
        windows_rank: None,
        data_as_of: Some(data_as_of.to_owned()),
    })
}

/// The NVIDIA source.
pub struct NvidiaSource {
    fetch: Arc<dyn MetaFetch>,
    tables: Memo<Vec<LookupValue>>,
    lookups: Memo<Option<NvidiaDriver>>,
}

impl NvidiaSource {
    pub fn new() -> Result<Self, SourceError> {
        let client = source_client(SourceId::Nvidia, "nvidia")?;
        Ok(Self::with_fetch(Arc::new(NetMetaFetch::new(
            client,
            CONTEXT_LOOKUP,
        ))))
    }

    pub(crate) fn with_fetch(fetch: Arc<dyn MetaFetch>) -> Self {
        Self {
            fetch,
            tables: Memo::new(TABLE_TTL),
            lookups: Memo::new(LOOKUP_TTL),
        }
    }

    async fn text(
        &self,
        url: &str,
        context: &'static str,
        budget: &Budget,
    ) -> Result<String, FetchError> {
        match self.fetch.get(url, MAX_DOC_BYTES, budget).await? {
            Fetched::Body(b) => Ok(decode_text(&b, context)?),
            Fetched::NotFound => Err(FetchError::Source(SourceError::Unavailable(format!(
                "{context} was not found"
            )))),
        }
    }

    async fn table(&self, url: &str, budget: &Budget) -> Result<Arc<Vec<LookupValue>>, FetchError> {
        if let Some(hit) = self.tables.get(url) {
            return Ok(hit);
        }
        let parsed = Arc::new(parse_table(&self.text(url, CONTEXT_TABLE, budget).await?)?);
        self.tables.put(url, Arc::clone(&parsed));
        Ok(parsed)
    }

    async fn lookup(
        &self,
        pfid: u32,
        os_id: u32,
        budget: &Budget,
    ) -> Result<Arc<Option<NvidiaDriver>>, FetchError> {
        let url = format!(
            "{LOOKUP_BASE}?func=DriverManualLookup&pfid={pfid}&osID={os_id}&dch=1&numberOfResults=1&languageCode=1033"
        );
        if let Some(hit) = self.lookups.get(&url) {
            return Ok(hit);
        }
        let parsed = Arc::new(parse_lookup(
            &self.text(&url, CONTEXT_LOOKUP, budget).await?,
        )?);
        self.lookups.put(&url, Arc::clone(&parsed));
        Ok(parsed)
    }
}

#[async_trait]
impl DriverSource for NvidiaSource {
    fn descriptor(&self) -> SourceDescriptor {
        DESCRIPTOR
    }

    /// Any PC can have an NVIDIA GPU; the search skips every other device.
    fn applies_to(&self, _system: &SystemInfo) -> bool {
        true
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        if let Some(reason) = query.budget.stop_reason(Instant::now()) {
            return Ok(stopped(reason));
        }
        let at = now_rfc3339();
        if !query.devices.iter().any(|d| nvidia_gpu_id(d).is_some()) {
            return Ok(deliver(SourceId::Nvidia, &query, sink, &at, None, |_| {
                (Vec::new(), CoverageState::Complete)
            }));
        }
        let tables = async {
            let products = self.table(PRODUCTS_URL, query.budget).await?;
            let oses = self.table(OS_URL, query.budget).await?;
            Ok::<_, FetchError>((products, oses))
        };
        let (products, oses) = match tables.await {
            Ok(t) => t,
            Err(FetchError::Stopped(r)) => return Ok(stopped(r)),
            Err(FetchError::Source(e)) => return Err(e),
        };
        let os_id = find_os_id(&oses, query.system)
            .ok_or_else(|| changed(CONTEXT_TABLE, "no osID for this Windows version"))?;
        // One lookup per distinct GPU, before delivering.
        let mut found: Vec<(String, (Vec<CandidateDraft>, CoverageState))> = Vec::new();
        for device in query.devices.iter().filter(|d| nvidia_gpu_id(d).is_some()) {
            let Some(pfid) = find_pfid(&products, &device.name) else {
                tracing::info!(gpu = %device.name, "NVIDIA's product table has no such name");
                found.push((device.id.0.clone(), (Vec::new(), CoverageState::Complete)));
                continue;
            };
            let entry = match self.lookup(pfid, os_id, query.budget).await {
                Ok(driver) => {
                    let drafts = driver
                        .as_ref()
                        .as_ref()
                        .and_then(|d| draft_for(device, d, self.fetch.as_ref(), &at))
                        .into_iter()
                        .collect();
                    (drafts, CoverageState::Complete)
                }
                Err(FetchError::Stopped(r)) => return Ok(stopped(r)),
                Err(FetchError::Source(e)) => {
                    tracing::warn!(gpu = %device.name, error = %e, "NVIDIA lookup failed");
                    (Vec::new(), CoverageState::Failed)
                }
            };
            found.push((device.id.0.clone(), entry));
        }
        Ok(deliver(
            SourceId::Nvidia,
            &query,
            sink,
            &at,
            None,
            |device| {
                found
                    .iter()
                    .position(|(id, _)| *id == device.id.0)
                    .map(|i| found[i].1.clone())
                    .unwrap_or((Vec::new(), CoverageState::Complete))
            },
        ))
    }

    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        crate::links::source_links(SourceId::Nvidia, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{
        FakeFetch, FakeReply, VecSink, budget, cancelled_budget, device, system, vendor_fixture,
    };

    const LOOKUP_942_135: &str = "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=942&osID=135&dch=1&numberOfResults=1&languageCode=1033";

    fn text(name: &str) -> String {
        decode_text(&vendor_fixture("nvidia", name), "t").unwrap()
    }

    fn gpu(name: &str) -> Device {
        let mut d = device(
            r"PCI\VEN_10DE&DEV_2504&SUBSYS_88171043&REV_A1\4&1",
            &[
                r"PCI\VEN_10DE&DEV_2504&SUBSYS_88171043&REV_A1",
                r"PCI\VEN_10DE&DEV_2504&SUBSYS_88171043",
                r"PCI\VEN_10DE&DEV_2504",
            ],
            &[r"PCI\VEN_10DE&CC_030000"],
        );
        d.name = name.to_owned();
        d.category = DeviceCategory::Display;
        d
    }

    #[test]
    fn tables_map_names_to_ids() {
        let products = parse_table(&text("lookupValueSearch_TypeID3_trimmed.xml")).unwrap();
        assert_eq!(find_pfid(&products, "NVIDIA GeForce RTX 3060"), Some(942));
        assert_eq!(
            find_pfid(&products, "NVIDIA  GeForce RTX 3060 Ti"),
            Some(934)
        );
        assert_eq!(
            find_pfid(&products, "NVIDIA GeForce RTX 4070 Laptop GPU"),
            Some(1006)
        );
        assert_eq!(find_pfid(&products, "GeForce RTX 9999"), None);
        let oses = parse_table(&text("lookupValueSearch_TypeID4_trimmed.xml")).unwrap();
        assert_eq!(find_os_id(&oses, &system(None, 26_200)), Some(135));
        assert_eq!(find_os_id(&oses, &system(None, 19_045)), Some(57));
        assert!(parse_table("<LookupValueSearch/>").is_err());
    }

    #[test]
    fn the_lookup_answer_parses_and_fails_closed_on_other_shapes() {
        let d = parse_lookup(&text("DriverManualLookup_pfid942_os135.json"))
            .unwrap()
            .unwrap();
        assert_eq!(d.id, "288953");
        assert_eq!(d.name, "NVIDIA Studio Driver");
        assert_eq!(d.version, "621.47");
        assert_eq!(d.date, DriverDate::new(2026, 12, 1));
        assert!(
            d.products
                .as_ref()
                .unwrap()
                .contains(&"geforce rtx 3060".to_owned())
        );
        assert_eq!(parse_lookup(r#"{"Success":"0","IDS":[]}"#).unwrap(), None);
        assert!(parse_lookup(r#"{"IDS":[]}"#).is_err());
        assert!(parse_lookup("<html></html>").is_err());
        assert!(parse_lookup(r#"{"Success":"1","IDS":[{"downloadInfo":{"Success":"1","ID":"1","Name":"x","Version":"1;rm","DownloadURL":"https://us.download.nvidia.com/a.exe"}}]}"#).is_err());
        assert_eq!(percent_decode("a%20b%2"), "a b%2");
    }

    #[test]
    fn drafts_are_vendor_installers_for_listed_gpus_only() {
        let d = parse_lookup(&text("DriverManualLookup_pfid942_os135.json"))
            .unwrap()
            .unwrap();
        let fetch = FakeFetch::new(&["us.download.nvidia.com"]);
        let draft = draft_for(&gpu("NVIDIA GeForce RTX 3060"), &d, &fetch, "t").unwrap();
        assert_eq!(draft.install_method, InstallMethod::VendorInstaller);
        assert_eq!(draft.matched_id.as_deref(), Some(r"PCI\VEN_10DE&DEV_2504"));
        assert_eq!(draft.version, None);
        assert_eq!(draft.title, "NVIDIA Studio Driver 621.47");
        assert!(
            draft
                .package
                .as_ref()
                .unwrap()
                .url
                .starts_with("https://us.download.nvidia.com/Windows/621.47/")
        );
        assert!(draft_for(&gpu("NVIDIA GeForce GT 710"), &d, &fetch, "t").is_none());
        assert!(
            draft_for(
                &gpu("NVIDIA GeForce RTX 3060"),
                &d,
                &FakeFetch::new(&[]),
                "t"
            )
            .is_none()
        );
        let mut not_display = gpu("NVIDIA GeForce RTX 3060");
        not_display.category = DeviceCategory::Audio;
        assert!(draft_for(&not_display, &d, &fetch, "t").is_none());
    }

    #[tokio::test]
    async fn search_looks_up_each_gpu_and_skips_other_devices() {
        let fetch = Arc::new(
            FakeFetch::new(&["us.download.nvidia.com"])
                .reply(
                    PRODUCTS_URL,
                    FakeReply::Body(vendor_fixture(
                        "nvidia",
                        "lookupValueSearch_TypeID3_trimmed.xml",
                    )),
                )
                .reply(
                    OS_URL,
                    FakeReply::Body(vendor_fixture(
                        "nvidia",
                        "lookupValueSearch_TypeID4_trimmed.xml",
                    )),
                )
                .reply(
                    LOOKUP_942_135,
                    FakeReply::Body(vendor_fixture(
                        "nvidia",
                        "DriverManualLookup_pfid942_os135.json",
                    )),
                ),
        );
        let s = NvidiaSource::with_fetch(Arc::clone(&fetch) as Arc<dyn MetaFetch>);
        let sys = system(Some("ASUS"), 26_200);
        let devices = vec![
            gpu("NVIDIA GeForce RTX 3060"),
            device(r"PCI\VEN_8086&DEV_1\1", &[r"PCI\VEN_8086&DEV_1"], &[]),
        ];
        let b = budget();
        let mut sink = VecSink::default();
        s.search(
            SourceQuery {
                system: &sys,
                devices: &devices,
                deeper: false,
                budget: &b,
            },
            &mut sink,
        )
        .await
        .unwrap();
        let r = sink.results();
        assert_eq!((r.len(), r[0].drafts.len(), r[1].drafts.len()), (2, 1, 0));
        assert_eq!(fetch.seen().len(), 3);

        // No NVIDIA GPU: nothing is sent at all.
        let fetch = Arc::new(FakeFetch::new(&[]));
        let s = NvidiaSource::with_fetch(Arc::clone(&fetch) as Arc<dyn MetaFetch>);
        let mut sink = VecSink::default();
        s.search(
            SourceQuery {
                system: &sys,
                devices: &devices[1..],
                deeper: false,
                budget: &b,
            },
            &mut sink,
        )
        .await
        .unwrap();
        assert!(fetch.seen().is_empty());
        assert_eq!(sink.results().len(), 1);
        let c = cancelled_budget();
        assert!(
            s.search(
                SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &c
                },
                &mut VecSink::default()
            )
            .await
            .unwrap()
            .stopped
            .is_some()
        );
    }

    /// Reaches www.nvidia.com and gfwsl.geforce.com: `cargo test -p dm-sources -- --ignored nvidia_live`.
    #[tokio::test]
    #[ignore = "reaches the network"]
    async fn nvidia_live_lookup_for_an_rtx_3060() {
        let s = NvidiaSource::new().unwrap();
        let sys = system(Some("ASUS"), 26_200);
        let devices = vec![gpu("NVIDIA GeForce RTX 3060")];
        let b = budget();
        let mut sink = VecSink::default();
        s.search(
            SourceQuery {
                system: &sys,
                devices: &devices,
                deeper: false,
                budget: &b,
            },
            &mut sink,
        )
        .await
        .unwrap();
        assert_eq!(sink.results()[0].drafts.len(), 1);
    }
}
