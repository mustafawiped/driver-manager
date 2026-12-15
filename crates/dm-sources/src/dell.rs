//! Dell (ARCHITECTURE.md 9.3, Phase 5): the official catalogs Dell publishes for Dell
//! Command | Update (oem_sources.md DELL-1 to DELL-7).
//!
//! 1. `https://downloads.dell.com/catalog/CatalogIndexPC.cab`, an Authenticode-signed CAB
//!    holding one UTF-16 XML file (`ManifestIndex`). The signature must verify and the
//!    signer must be "Dell Technologies Inc." before anything is extracted.
//! 2. The index lists one `GroupManifest` per platform: `Model@systemID` (the 4-hex
//!    "BIOS ID") and the model name, with the platform catalog's `path` (relative to
//!    `baseLocation`) and its SHA-256. The platform is chosen by the SMBIOS SKU as
//!    `systemID` [unverified: community evidence only, DELL-7], falling back to the model
//!    name, which Dell recommends [verified].
//! 3. The platform catalog, also a signed CAB, must match the index's SHA-256 and carry the
//!    same signer. Its `SoftwareComponent`s of type `DRVR` list the devices they serve as
//!    `PCIInfo` (vendor, device, subsystem) or `Generic` hardware IDs, with the INF version.
//!    Observed on 2026-12-14: every component carries SHA-256, MD5 and SHA-1 hashes.
//!
//! A component matches a device when one of its IDs equals one of the device's hardware or
//! compatible IDs. Packages are signed DUP EXEs (`ExtractedInf`: `/s /drivers=<dir>`, D5,
//! see `crate::extract`), so every draft carries `RiskFlag::RunsVendorCode`. BIOS, firmware
//! and application components are never offered. `dl.dell.com` is not used: it answers 403
//! to non-browser clients.

use dm_core::lang::Text;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use dm_core::{
    candidate::{HashAlgorithm, InstallMethod, NotApplicableReason, PackageRef, PublishedHash},
    device::Device,
    error::SourceError,
    ids::SourceId,
    plan::RiskFlag,
    search::CoverageState,
    signature::SignatureKind,
    source::{
        CandidateDraft, DriverSource, LinkDraft, SearchOutcome, SearchSink, SourceDescriptor,
        SourceQuery, TrustTier,
    },
    system::{OemVendor, SystemInfo},
    version::{DriverDate, DriverVersion},
};

use crate::{
    clock::now_rfc3339,
    vendor::{
        FetchError, Memo, MetaFetch, NetMetaFetch, SharedVerifier, SignedCab, changed, child,
        child_text, children, deliver, exact_id, fetch_signed_cab_xml, file_name_of, hex_digest,
        parse_xml, source_client, stopped,
    },
};

/// The catalog index (oem_sources.md DELL-1).
pub const INDEX_URL: &str = "https://downloads.dell.com/catalog/CatalogIndexPC.cab";
/// The only host catalogs and packages come from.
pub const HOST: &str = "downloads.dell.com";
/// The signer subject CN of Dell's catalog CABs (DELL-4, seen again on 2026-12-14).
pub const SIGNER: &str = "Dell Technologies Inc.";

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Katalog dizini, bu bilgisayarın modeline ait katalog ve seçilen paketler için istekler.",
    "The catalog index, the catalog for this PC's model, and requests for the chosen packages.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::Dell,
    name: "Dell",
    tier: TrustTier::OfficialCatalog,
    priority: 2,
    sends: SENDS,
};

const CONTEXT_INDEX: &str = "Dell catalog index";
const CONTEXT_PLATFORM: &str = "Dell platform catalog";
/// Dell updates the index on Tuesdays and Fridays (DELL-1).
const INDEX_TTL: Duration = Duration::from_secs(6 * 3600);
/// Platform catalogs are keyed by their SHA-256, so a cached one never goes stale.
const PLATFORM_TTL: Duration = Duration::from_secs(24 * 3600);

/// One platform in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    /// Uppercase 4-hex BIOS ID.
    pub system_id: String,
    pub model: String,
    /// Relative to `baseLocation`, for example `FOLDER15320934M/1/XPS_Notebook_0C87.cab`.
    pub path: String,
    pub sha256: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DellIndex {
    pub version: Option<String>,
    pub entries: Vec<IndexEntry>,
}

/// One OS entry of a component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DellOs {
    pub code: String,
    pub arch: String,
    pub display: String,
}

/// The IDs one `Device` element of a component serves, with the INF version it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DellDevice {
    /// Uppercase hardware IDs.
    pub ids: Vec<String>,
    pub version: Option<DriverVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DellComponent {
    pub release_id: String,
    pub name: String,
    /// `DRVR`, `BIOS`, `FRMW`, `APAC`, ...
    pub component_type: String,
    pub category: Option<String>,
    pub path: String,
    pub size: Option<u64>,
    pub date: Option<DriverDate>,
    pub vendor_version: Option<String>,
    pub hashes: Vec<PublishedHash>,
    pub devices: Vec<DellDevice>,
    pub os: Vec<DellOs>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DellPlatform {
    pub version: Option<String>,
    pub components: Vec<DellComponent>,
}

/// A path relative to `baseLocation`: plain segments only.
fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && path.len() <= 300
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn is_hex4(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn base_location_ok(
    root: roxmltree::Node<'_, '_>,
    context: &'static str,
) -> Result<(), SourceError> {
    match root.attribute("baseLocation") {
        Some(b) if b.trim().eq_ignore_ascii_case(HOST) => Ok(()),
        other => Err(changed(context, format!("baseLocation {other:?}"))),
    }
}

fn sha256_of(node: roxmltree::Node<'_, '_>) -> Option<String> {
    child(node, "Cryptography").and_then(|c| {
        children(c, "Hash")
            .find(|h| {
                h.attribute("algorithm")
                    .is_some_and(|a| a.eq_ignore_ascii_case("SHA256"))
            })
            .and_then(|h| h.text())
            .and_then(|t| hex_digest(t, 64))
    })
}

/// Parses the index XML.
pub fn parse_index(xml: &str) -> Result<DellIndex, SourceError> {
    let doc = parse_xml(xml, CONTEXT_INDEX)?;
    let root = doc.root_element();
    if root.tag_name().name() != "ManifestIndex" {
        return Err(changed(CONTEXT_INDEX, "root is not ManifestIndex"));
    }
    base_location_ok(root, CONTEXT_INDEX)?;
    let mut entries = Vec::new();
    for group in children(root, "GroupManifest") {
        let Some(info) = child(group, "ManifestInformation") else {
            continue;
        };
        let Some(path) = info.attribute("path").filter(|p| valid_path(p)) else {
            continue;
        };
        let models = child(group, "SupportedSystems")
            .into_iter()
            .flat_map(|s| children(s, "Brand"))
            .flat_map(|b| children(b, "Model"));
        for model in models {
            let Some(id) = model.attribute("systemID").filter(|i| is_hex4(i)) else {
                continue;
            };
            entries.push(IndexEntry {
                system_id: id.to_ascii_uppercase(),
                model: child_text(model, "Display").unwrap_or_default(),
                path: path.to_owned(),
                sha256: sha256_of(info),
                version: info.attribute("version").map(str::to_owned),
            });
        }
    }
    if entries.is_empty() {
        return Err(changed(CONTEXT_INDEX, "no platform catalogs listed"));
    }
    Ok(DellIndex {
        version: root.attribute("version").map(str::to_owned),
        entries,
    })
}

/// The platform catalog for this PC: by SKU as `systemID` first, then by model name (the
/// lowest `systemID` when one name has several).
pub fn find_platform<'a>(index: &'a DellIndex, system: &SystemInfo) -> Option<&'a IndexEntry> {
    if let Some(sku) = system.sku.as_deref().map(str::trim).filter(|s| is_hex4(s))
        && let Some(e) = index
            .entries
            .iter()
            .find(|e| e.system_id.eq_ignore_ascii_case(sku))
    {
        return Some(e);
    }
    let model = system.product_name.as_deref()?.trim();
    if model.is_empty() {
        return None;
    }
    index
        .entries
        .iter()
        .filter(|e| e.model.trim().eq_ignore_ascii_case(model))
        .min_by(|a, b| a.system_id.cmp(&b.system_id))
}

/// `2023-11-09T04:06:34-06:00` as a date.
fn parse_date_time(s: &str) -> Option<DriverDate> {
    let date = s.get(..10)?;
    let mut parts = date.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    DriverDate::new(y, m, d)
}

fn pci_id(info: roxmltree::Node<'_, '_>) -> Option<String> {
    let ven = info.attribute("vendorID").filter(|v| is_hex4(v))?;
    let dev = info.attribute("deviceID").filter(|v| is_hex4(v))?;
    let sub = match (info.attribute("subDeviceID"), info.attribute("subVendorID")) {
        (Some(sd), Some(sv)) if is_hex4(sd) && is_hex4(sv) => format!("&SUBSYS_{sd}{sv}"),
        _ => String::new(),
    };
    Some(format!("PCI\\VEN_{ven}&DEV_{dev}{sub}").to_ascii_uppercase())
}

/// Parses a platform catalog XML.
pub fn parse_platform(xml: &str) -> Result<DellPlatform, SourceError> {
    let doc = parse_xml(xml, CONTEXT_PLATFORM)?;
    let root = doc.root_element();
    if root.tag_name().name() != "Manifest" {
        return Err(changed(CONTEXT_PLATFORM, "root is not Manifest"));
    }
    base_location_ok(root, CONTEXT_PLATFORM)?;
    let mut components = Vec::new();
    for c in children(root, "SoftwareComponent") {
        let (Some(release_id), Some(path)) = (c.attribute("releaseID"), c.attribute("path")) else {
            continue;
        };
        if !valid_path(path) {
            continue;
        }
        let display = |name: &str| child(c, name).and_then(|n| child_text(n, "Display"));
        let mut hashes = Vec::new();
        if let Some(sha) = sha256_of(c) {
            hashes.push(PublishedHash {
                algorithm: HashAlgorithm::Sha256,
                hex: sha,
            });
        }
        let md5 = child(c, "Cryptography")
            .and_then(|cr| {
                children(cr, "Hash")
                    .find(|h| {
                        h.attribute("algorithm")
                            .is_some_and(|a| a.eq_ignore_ascii_case("MD5"))
                    })
                    .and_then(|h| h.text())
                    .and_then(|t| hex_digest(t, 32))
            })
            .or_else(|| c.attribute("hashMD5").and_then(|t| hex_digest(t, 32)));
        if let Some(md5) = md5 {
            hashes.push(PublishedHash {
                algorithm: HashAlgorithm::Md5,
                hex: md5,
            });
        }
        let devices = ["SupportedDevices", "SupportedDCHDevices"]
            .iter()
            .filter_map(|n| child(c, n))
            .flat_map(|s| children(s, "Device"))
            .map(|d| {
                let mut ids: Vec<String> = children(d, "PCIInfo").filter_map(pci_id).collect();
                ids.extend(
                    children(d, "Generic")
                        .filter_map(|g| g.text())
                        .map(|t| t.trim().to_ascii_uppercase())
                        .filter(|t| !t.is_empty() && t.contains('\\')),
                );
                DellDevice {
                    ids,
                    version: d.attribute("version").and_then(|v| v.parse().ok()),
                }
            })
            .filter(|d| !d.ids.is_empty())
            .collect();
        let os = child(c, "SupportedOperatingSystems")
            .into_iter()
            .flat_map(|s| children(s, "OperatingSystem"))
            .map(|o| DellOs {
                code: o.attribute("osCode").unwrap_or_default().to_owned(),
                arch: o.attribute("osArch").unwrap_or_default().to_owned(),
                display: child_text(o, "Display").unwrap_or_default(),
            })
            .collect();
        components.push(DellComponent {
            release_id: release_id.to_owned(),
            name: display("Name").unwrap_or_else(|| release_id.to_owned()),
            component_type: child(c, "ComponentType")
                .and_then(|t| t.attribute("value"))
                .unwrap_or_default()
                .to_ascii_uppercase(),
            category: display("Category"),
            path: path.to_owned(),
            size: c.attribute("size").and_then(|s| s.parse().ok()),
            date: c.attribute("dateTime").and_then(parse_date_time),
            vendor_version: c.attribute("vendorVersion").map(str::to_owned),
            hashes,
            devices,
            os,
        });
    }
    Ok(DellPlatform {
        version: root.attribute("version").map(str::to_owned),
        components,
    })
}

/// The device's most specific ID that one of the component's IDs equals, with the INF
/// version of that `Device` element.
pub fn match_component(
    device: &Device,
    component: &DellComponent,
) -> Option<(String, Option<DriverVersion>)> {
    for own in device.hardware_ids.iter().chain(&device.compatible_ids) {
        for d in &component.devices {
            if d.ids.iter().any(|id| id.eq_ignore_ascii_case(own)) {
                return exact_id(device, own).map(|m| (m, d.version));
            }
        }
    }
    None
}

/// Windows 7 or 8 labels only (D23: a Win7 or Win8 OEM catalog key).
fn is_legacy_os(os: &DellOs) -> bool {
    let d = os.display.to_ascii_lowercase();
    d.starts_with("windows 7") || d.starts_with("windows 8")
}

/// How the component's OS list fits an x64 PC: `Err` when no entry is x64, otherwise
/// whether every x64 entry is Windows 7 or 8, and the x64 labels.
fn os_fit(component: &DellComponent) -> Result<(bool, Vec<String>), NotApplicableReason> {
    if component.os.is_empty() {
        return Ok((false, Vec::new()));
    }
    let x64: Vec<&DellOs> = component
        .os
        .iter()
        .filter(|o| o.arch.eq_ignore_ascii_case("x64"))
        .collect();
    if x64.is_empty() {
        return Err(NotApplicableReason::Architecture);
    }
    let legacy = x64.iter().all(|o| is_legacy_os(o));
    let mut labels: Vec<String> = Vec::new();
    for o in x64 {
        if !o.display.is_empty() && !labels.contains(&o.display) {
            labels.push(o.display.clone());
        }
    }
    Ok((legacy, labels))
}

/// The drafts for one device.
pub(crate) fn drafts_for(
    device: &Device,
    platform: &DellPlatform,
    fetch: &dyn MetaFetch,
    data_as_of: &str,
) -> Vec<CandidateDraft> {
    let mut out = Vec::new();
    for component in platform
        .components
        .iter()
        .filter(|c| c.component_type == "DRVR")
    {
        let Some((matched, version)) = match_component(device, component) else {
            continue;
        };
        let url = match fetch.normalize_download_url(&format!("https://{HOST}/{}", component.path))
        {
            Ok(u) => u,
            Err(e) => {
                tracing::warn!(release = %component.release_id, error = %e, "Dell package URL refused");
                continue;
            }
        };
        let file_name = file_name_of(&url)
            .unwrap_or_else(|| format!("{}.exe", component.release_id.to_ascii_lowercase()));
        if !PackageRef::is_valid_file_name(&file_name)
            || !file_name.to_ascii_lowercase().ends_with(".exe")
        {
            tracing::warn!(release = %component.release_id, "Dell package is not an EXE");
            continue;
        }
        let mut risks = vec![RiskFlag::RunsVendorCode];
        let (screened_out, labels) = match os_fit(component) {
            Ok((legacy, labels)) => {
                if legacy {
                    risks.push(RiskFlag::BuiltForOlderWindows);
                }
                (None, labels)
            }
            Err(reason) => (Some(reason), Vec::new()),
        };
        let title = match &component.vendor_version {
            Some(v) => format!("{} {v}", component.name),
            None => component.name.clone(),
        };
        out.push(CandidateDraft {
            device_id: device.id.clone(),
            source_key: format!("dell:{}", component.release_id),
            title,
            provider: None,
            version,
            date: component.date,
            matched_id: Some(matched),
            os_applicability: (!labels.is_empty()).then(|| labels.join("; ")),
            arch: None,
            inf_class: None,
            optional: false,
            package: Some(PackageRef {
                url,
                file_name,
                size_bytes: component.size,
                hashes: component.hashes.clone(),
                format: dm_core::candidate::PackageFormat::Exe,
            }),
            install_method: InstallMethod::ExtractedInf,
            expected_signature: SignatureKind::Unknown,
            risks,
            os_label_class: None,
            screened_out,
            windows_rank: None,
            data_as_of: Some(data_as_of.to_owned()),
        });
    }
    out
}

/// A parsed document and the time it was fetched.
struct Loaded<T> {
    value: T,
    at: String,
}

/// The Dell source.
pub struct DellSource {
    fetch: Arc<dyn MetaFetch>,
    verifier: SharedVerifier,
    scratch: PathBuf,
    index: Memo<Loaded<DellIndex>>,
    platforms: Memo<Loaded<DellPlatform>>,
}

impl DellSource {
    /// The source with its own allow-listed client (Dell rows only).
    pub fn new(verifier: SharedVerifier, scratch: PathBuf) -> Result<Self, SourceError> {
        let client = source_client(SourceId::Dell, "dell")?;
        Ok(Self::with_fetch(
            Arc::new(NetMetaFetch::new(client, "Dell catalog")),
            verifier,
            scratch,
        ))
    }

    pub(crate) fn with_fetch(
        fetch: Arc<dyn MetaFetch>,
        verifier: SharedVerifier,
        scratch: PathBuf,
    ) -> Self {
        Self {
            fetch,
            verifier,
            scratch,
            index: Memo::new(INDEX_TTL),
            platforms: Memo::new(PLATFORM_TTL),
        }
    }

    async fn load_index(
        &self,
        budget: &dm_core::platform::Budget,
    ) -> Result<Arc<Loaded<DellIndex>>, FetchError> {
        if let Some(hit) = self.index.get("index") {
            return Ok(hit);
        }
        let cab = SignedCab {
            url: INDEX_URL,
            pin: SIGNER,
            sha256: None,
            context: CONTEXT_INDEX,
        };
        let xml = fetch_signed_cab_xml(
            self.fetch.as_ref(),
            &self.verifier,
            &self.scratch,
            cab,
            budget,
        )
        .await?
        .ok_or_else(|| SourceError::Unavailable("Dell's catalog index was not found".into()))?;
        let loaded = Arc::new(Loaded {
            value: parse_index(&xml)?,
            at: now_rfc3339(),
        });
        self.index.put("index", Arc::clone(&loaded));
        Ok(loaded)
    }

    async fn load_platform(
        &self,
        entry: &IndexEntry,
        budget: &dm_core::platform::Budget,
    ) -> Result<Arc<Loaded<DellPlatform>>, FetchError> {
        let key = entry.sha256.clone().unwrap_or_else(|| entry.path.clone());
        if let Some(hit) = self.platforms.get(&key) {
            return Ok(hit);
        }
        let url = format!("https://{HOST}/{}", entry.path);
        let cab = SignedCab {
            url: &url,
            pin: SIGNER,
            sha256: entry.sha256.as_deref(),
            context: CONTEXT_PLATFORM,
        };
        let xml = fetch_signed_cab_xml(
            self.fetch.as_ref(),
            &self.verifier,
            &self.scratch,
            cab,
            budget,
        )
        .await?
        .ok_or_else(|| SourceError::Unavailable("Dell's platform catalog was not found".into()))?;
        let loaded = Arc::new(Loaded {
            value: parse_platform(&xml)?,
            at: now_rfc3339(),
        });
        self.platforms.put(&key, Arc::clone(&loaded));
        Ok(loaded)
    }
}

#[async_trait]
impl DriverSource for DellSource {
    fn descriptor(&self) -> SourceDescriptor {
        DESCRIPTOR
    }

    fn applies_to(&self, system: &SystemInfo) -> bool {
        system.oem == OemVendor::Dell
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        if let Some(reason) = query.budget.stop_reason(Instant::now()) {
            return Ok(stopped(reason));
        }
        let index = match self.load_index(query.budget).await {
            Ok(i) => i,
            Err(FetchError::Stopped(r)) => return Ok(stopped(r)),
            Err(FetchError::Source(e)) => return Err(e),
        };
        let Some(entry) = find_platform(&index.value, query.system) else {
            tracing::info!("Dell publishes no catalog for this model");
            return Ok(deliver(
                SourceId::Dell,
                &query,
                sink,
                &index.at,
                index.value.version.clone(),
                |_| (Vec::new(), CoverageState::Complete),
            ));
        };
        let platform = match self.load_platform(entry, query.budget).await {
            Ok(p) => p,
            Err(FetchError::Stopped(r)) => return Ok(stopped(r)),
            Err(FetchError::Source(e)) => return Err(e),
        };
        let version = platform
            .value
            .version
            .clone()
            .or_else(|| index.value.version.clone());
        Ok(deliver(
            SourceId::Dell,
            &query,
            sink,
            &platform.at,
            version,
            |device| {
                (
                    drafts_for(device, &platform.value, self.fetch.as_ref(), &platform.at),
                    CoverageState::Complete,
                )
            },
        ))
    }

    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        crate::links::source_links(SourceId::Dell, query)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::RwLock;

    use dm_core::search::StopReason;

    use super::*;
    use crate::{
        test_support::{
            FakeFetch, FakeReply, FakeVerifier, TempDir, VecSink, budget, build_cab,
            cancelled_budget, device, system, vendor_fixture,
        },
        vendor::{decode_text, sha256_hex},
    };

    const PLATFORM_URL: &str = "https://downloads.dell.com/FOLDER15320934M/1/XPS_Notebook_0C87.cab";
    const WIFI: &str = r"PCI\VEN_8086&DEV_7F70&SUBSYS_15511A56&REV_10";

    fn index_text() -> String {
        decode_text(&vendor_fixture("dell", "CatalogIndexPC_trimmed.xml"), "t").unwrap()
    }

    fn platform_text() -> String {
        decode_text(
            &vendor_fixture("dell", "XPS_Notebook_0C87_trimmed.xml"),
            "t",
        )
        .unwrap()
    }

    fn dell_system(sku: Option<&str>, model: Option<&str>) -> SystemInfo {
        SystemInfo {
            sku: sku.map(str::to_owned),
            product_name: model.map(str::to_owned),
            ..system(Some("Dell Inc."), 26_200)
        }
    }

    fn wifi_device() -> Device {
        device(
            r"PCI\VEN_8086&DEV_7F70&SUBSYS_15511A56&REV_10\3&11583659&0&A3",
            &[
                WIFI,
                r"PCI\VEN_8086&DEV_7F70&SUBSYS_15511A56",
                r"PCI\VEN_8086&DEV_7F70&CC_028000",
                r"PCI\VEN_8086&DEV_7F70",
            ],
            &[r"PCI\VEN_8086&CC_028000", r"PCI\CC_0280"],
        )
    }

    #[test]
    fn the_index_parses_and_finds_the_platform_by_sku_then_name() {
        let index = parse_index(&index_text()).unwrap();
        assert_eq!(index.version.as_deref(), Some("2026.12.11"));
        assert_eq!(index.entries.len(), 4);
        let by_sku = find_platform(&index, &dell_system(Some("0c87"), None)).unwrap();
        assert_eq!(by_sku.path, "FOLDER15320934M/1/XPS_Notebook_0C87.cab");
        assert_eq!(
            by_sku.sha256.as_deref(),
            Some("29444b64803cfbc70dcf55e420afec048405eb1068a3d4cd59bb4978272e14dd")
        );
        // An SKU that is not a known systemID falls back to the model name; one name with
        // two systemIDs picks the lowest.
        let by_name =
            find_platform(&index, &dell_system(Some("ABCD"), Some("Latitude 7440"))).unwrap();
        assert_eq!(by_name.system_id, "0C0B");
        assert!(find_platform(&index, &dell_system(None, Some("Latitude 9999"))).is_none());
        assert!(find_platform(&index, &dell_system(Some("x"), None)).is_none());
    }

    #[test]
    fn the_platform_catalog_parses_components_hashes_and_ids() {
        let platform = parse_platform(&platform_text()).unwrap();
        assert_eq!(platform.version.as_deref(), Some("2026.12.06"));
        assert_eq!(platform.components.len(), 5);
        let wifi = platform
            .components
            .iter()
            .find(|c| c.release_id == "CHYHY")
            .unwrap();
        assert_eq!(wifi.component_type, "DRVR");
        assert_eq!(wifi.date, DriverDate::new(2023, 11, 9));
        assert!(
            wifi.hashes
                .iter()
                .any(|h| h.algorithm == HashAlgorithm::Sha256 && h.hex.len() == 64)
        );
        assert!(
            wifi.hashes
                .iter()
                .any(|h| h.algorithm == HashAlgorithm::Md5)
        );
        assert!(
            wifi.devices[0]
                .ids
                .contains(&r"PCI\VEN_8086&DEV_7F70&SUBSYS_15511A56".to_owned())
        );
        assert_eq!(wifi.devices[0].version, "23.10.0.8".parse().ok());
        let audio = platform
            .components
            .iter()
            .find(|c| c.release_id == "7366F")
            .unwrap();
        assert!(
            audio.devices[0]
                .ids
                .contains(&r"USB\VID_0BDA&PID_4001&REV_0001&MI_00".to_owned())
        );
        assert!(
            platform
                .components
                .iter()
                .any(|c| c.component_type == "BIOS")
        );
    }

    #[test]
    fn components_match_devices_by_their_ids_only() {
        let platform = parse_platform(&platform_text()).unwrap();
        let fetch = FakeFetch::new(&[HOST]);
        let drafts = drafts_for(&wifi_device(), &platform, &fetch, "2026-12-14T00:00:00Z");
        assert_eq!(drafts.len(), 1);
        let d = &drafts[0];
        assert_eq!(d.source_key, "dell:CHYHY");
        assert_eq!(
            d.matched_id.as_deref(),
            Some(r"PCI\VEN_8086&DEV_7F70&SUBSYS_15511A56")
        );
        assert_eq!(d.version, "23.10.0.8".parse().ok());
        assert_eq!(d.install_method, InstallMethod::ExtractedInf);
        assert_eq!(d.risks, vec![RiskFlag::RunsVendorCode]);
        assert_eq!(d.screened_out, None);
        let package = d.package.as_ref().unwrap();
        assert!(
            package
                .url
                .starts_with("https://downloads.dell.com/FOLDER10840034M/4/")
        );
        assert!(package.file_name.ends_with(".EXE"));
        assert_eq!(package.size_bytes, Some(257_770_592));
        assert!(
            d.os_applicability
                .as_deref()
                .unwrap()
                .contains("Windows 11")
        );

        // The same chip with another subsystem is not in the catalog for this model.
        let other = device(
            r"PCI\VEN_8086&DEV_7F70&SUBSYS_00748086\1",
            &[r"PCI\VEN_8086&DEV_7F70&SUBSYS_00748086"],
            &[],
        );
        assert!(drafts_for(&other, &platform, &fetch, "t").is_empty());
        // A package host off the allow-list is never offered.
        let blocked = FakeFetch::new(&["elsewhere.example"]);
        assert!(drafts_for(&wifi_device(), &platform, &blocked, "t").is_empty());
    }

    #[test]
    fn os_lists_screen_architecture_and_label_older_windows() {
        let xml = |os: &str| {
            format!(
                r#"<Manifest baseLocation="downloads.dell.com" version="1" xmlns="openmanage/cm/dm">
<SoftwareComponent releaseID="AAAAA" path="F/1/A.EXE" dateTime="2015-01-02T00:00:00-06:00">
<Name><Display lang="en">Old driver</Display></Name><ComponentType value="DRVR"/>
<SupportedDevices><Device version="1.0.0.0"><PCIInfo vendorID="10EC" deviceID="8168"/></Device></SupportedDevices>
<SupportedOperatingSystems>{os}</SupportedOperatingSystems></SoftwareComponent></Manifest>"#
            )
        };
        let net = device(
            r"PCI\VEN_10EC&DEV_8168&SUBSYS_1\1",
            &[r"PCI\VEN_10EC&DEV_8168&SUBSYS_1", r"PCI\VEN_10EC&DEV_8168"],
            &[],
        );
        let fetch = FakeFetch::new(&[HOST]);
        let legacy = parse_platform(&xml(r#"<OperatingSystem osCode="W7HP6" osArch="x64"><Display>Windows 7 64-bit</Display></OperatingSystem>"#)).unwrap();
        let d = drafts_for(&net, &legacy, &fetch, "t");
        assert_eq!(d[0].matched_id.as_deref(), Some(r"PCI\VEN_10EC&DEV_8168"));
        assert!(d[0].risks.contains(&RiskFlag::BuiltForOlderWindows));
        assert_eq!(d[0].screened_out, None);
        let arm = parse_platform(&xml(r#"<OperatingSystem osCode="W11AP" osArch="ARM64"><Display>Windows 11 ARM64</Display></OperatingSystem>"#)).unwrap();
        assert_eq!(
            drafts_for(&net, &arm, &fetch, "t")[0].screened_out,
            Some(NotApplicableReason::Architecture)
        );
        // Another base location is a changed format.
        assert!(parse_platform(&xml("").replace("downloads.dell.com", "dl.dell.com")).is_err());
    }

    fn source(
        fetch: FakeFetch,
        verifier: Option<FakeVerifier>,
        dir: &TempDir,
    ) -> (Arc<FakeFetch>, DellSource) {
        let fetch = Arc::new(fetch);
        let verifier: SharedVerifier =
            Arc::new(RwLock::new(verifier.map(|v| {
                Arc::new(v) as Arc<dyn dm_core::platform::PackageVerifier>
            })));
        let s = DellSource::with_fetch(
            Arc::clone(&fetch) as Arc<dyn MetaFetch>,
            verifier,
            dir.0.clone(),
        );
        (fetch, s)
    }

    /// The fixtures packed into CABs; the index's SHA-256 for the platform CAB is replaced
    /// with that of the test CAB.
    fn cabs() -> (Vec<u8>, Vec<u8>) {
        let platform_xml = vendor_fixture("dell", "XPS_Notebook_0C87_trimmed.xml");
        let platform_cab = build_cab(&[("XPS_Notebook_0C87.xml", &platform_xml)]);
        let index = index_text().replace(
            "29444b64803cfbc70dcf55e420afec048405eb1068a3d4cd59bb4978272e14dd",
            &sha256_hex(&platform_cab),
        );
        let index_bytes: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(index.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        (
            build_cab(&[("CatalogIndexPC.xml", &index_bytes)]),
            platform_cab,
        )
    }

    #[tokio::test]
    async fn search_delivers_every_device_with_drafts_for_matches() {
        let dir = TempDir::new("dell");
        let (index_cab, platform_cab) = cabs();
        let fetch = FakeFetch::new(&[HOST])
            .reply(INDEX_URL, FakeReply::Body(index_cab))
            .reply(PLATFORM_URL, FakeReply::Body(platform_cab));
        let (fetch, source) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
        let sys = dell_system(Some("0C87"), Some("XPS 13 9340"));
        assert!(source.applies_to(&sys));
        assert!(!source.applies_to(&system(Some("HP"), 26_200)));
        let devices = vec![
            wifi_device(),
            device(r"ACPI\PNP0C0A\1", &[r"ACPI\PNP0C0A"], &[]),
        ];
        let b = budget();
        let mut sink = VecSink::default();
        let outcome = source
            .search(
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
        assert_eq!(outcome.stopped, None);
        let freshness = outcome.freshness.unwrap();
        assert_eq!(freshness.metadata_version.as_deref(), Some("2026.12.06"));
        assert_eq!(freshness.newest_driver, DriverDate::new(2023, 11, 9));
        let results = sink.results();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].drafts.len(), 1);
        assert!(results[1].drafts.is_empty());
        assert!(
            results
                .iter()
                .all(|r| r.coverage.state == CoverageState::Complete)
        );
        // The second search is served from memory.
        let mut again = VecSink::default();
        source
            .search(
                SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &b,
                },
                &mut again,
            )
            .await
            .unwrap();
        assert_eq!(
            fetch.seen(),
            vec![INDEX_URL.to_owned(), PLATFORM_URL.to_owned()]
        );
        assert!(
            source
                .links(SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &b
                })
                .iter()
                .all(|l| l.url.starts_with("https://www.dell.com/"))
        );
    }

    #[tokio::test]
    async fn unsigned_or_foreign_catalogs_and_hash_mismatches_fail_closed() {
        let sys = dell_system(Some("0C87"), None);
        let devices = vec![wifi_device()];
        let b = budget();
        let (index_cab, platform_cab) = cabs();
        for verifier in [
            None,
            Some(FakeVerifier::signed_by("HP Inc.")),
            Some(FakeVerifier::invalid()),
        ] {
            let dir = TempDir::new("dell-bad");
            let fetch =
                FakeFetch::new(&[HOST]).reply(INDEX_URL, FakeReply::Body(index_cab.clone()));
            let (_, source) = source(fetch, verifier, &dir);
            let mut sink = VecSink::default();
            let result = source
                .search(
                    SourceQuery {
                        system: &sys,
                        devices: &devices,
                        deeper: false,
                        budget: &b,
                    },
                    &mut sink,
                )
                .await;
            assert!(result.is_err());
            assert!(sink.results().is_empty());
        }
        // A platform CAB that is not the one the index names.
        let dir = TempDir::new("dell-hash");
        let mut tampered = platform_cab;
        tampered.push(0);
        let fetch = FakeFetch::new(&[HOST])
            .reply(INDEX_URL, FakeReply::Body(index_cab))
            .reply(PLATFORM_URL, FakeReply::Body(tampered));
        let (_, source) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
        let mut sink = VecSink::default();
        assert!(
            source
                .search(
                    SourceQuery {
                        system: &sys,
                        devices: &devices,
                        deeper: false,
                        budget: &b
                    },
                    &mut sink
                )
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn unknown_models_are_complete_with_no_results_and_budgets_stop() {
        let dir = TempDir::new("dell-none");
        let (index_cab, _) = cabs();
        let fetch = FakeFetch::new(&[HOST]).reply(INDEX_URL, FakeReply::Body(index_cab));
        let (fetch, source) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
        let sys = dell_system(None, Some("Precision 9999"));
        let devices = vec![wifi_device()];
        let b = budget();
        let mut sink = VecSink::default();
        source
            .search(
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
        assert_eq!(
            (r.len(), r[0].coverage.state, r[0].coverage.results),
            (1, CoverageState::Complete, 0)
        );
        assert_eq!(fetch.seen(), vec![INDEX_URL.to_owned()]);

        let stopped_budget = cancelled_budget();
        let mut sink = VecSink::default();
        let outcome = source
            .search(
                SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &stopped_budget,
                },
                &mut sink,
            )
            .await
            .unwrap();
        assert_eq!(outcome.stopped, Some(StopReason::Cancelled));
        assert!(sink.results().is_empty());
    }

    /// Parses real CABs saved by hand: `DM_DELL_INDEX_CAB` and `DM_DELL_PLATFORM_CAB`.
    #[test]
    #[ignore = "needs CAB files downloaded by hand"]
    fn real_cabs_extract_and_parse() {
        for (var, platform) in [("DM_DELL_INDEX_CAB", false), ("DM_DELL_PLATFORM_CAB", true)] {
            let path = std::env::var(var).unwrap();
            let bytes = std::fs::read(path).unwrap();
            let xml = crate::vendor::extract_cab_xml(&bytes, "t").unwrap();
            let text = decode_text(&xml, "t").unwrap();
            if platform {
                assert!(!parse_platform(&text).unwrap().components.is_empty());
            } else {
                assert!(parse_index(&text).unwrap().entries.len() > 100);
            }
        }
    }
}
