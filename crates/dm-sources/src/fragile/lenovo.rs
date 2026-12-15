//! Lenovo (ARCHITECTURE.md 9.5, Phase 5): the catalogs Lenovo System Update and Thin
//! Installer read (oem_sources.md LEN-1 to LEN-6). Fragile: the catalog path is de facto,
//! not documented, so every draft carries `RiskFlag::FragileSource`.
//!
//! 1. The machine type is the first four characters of the SMBIOS product name
//!    (`20XWCTO1WW` -> `20XW`). The catalog is
//!    `https://download.lenovo.com/catalog/<MT>_Win11.xml` on Windows 11, falling back to
//!    `_Win10.xml` when there is none (HTTP 404); `_Win10.xml` only on Windows 10.
//! 2. Each catalog `package` names a descriptor XML on `download.lenovo.com` and its
//!    SHA-256. The descriptor's bytes must hash to that value, or it is not used (and the
//!    devices are reported `Partial`). BIOS and firmware packages are never fetched.
//! 3. A descriptor of `PackageType` 2 (a driver) lists the PnP IDs it serves (`_PnPID`,
//!    `_Driver/HardwareID`, sometimes partial, such as `VEN_10EC&DEV_0257` for an HD Audio
//!    codec), the installed version it detects, the installer's name, SHA-256 (`CRC`) and
//!    size, and the command that extracts it.
//!
//! The package is a signed Inno Setup EXE. It becomes an `ExtractedInf` draft only when its
//! `ExtractCommand` is exactly the standard extract-only form (see
//! [`extract_command_ok`]); the app then runs its own fixed command (`crate::extract`), never
//! the descriptor's. Anything else is left to the Lenovo link-out.

use dm_core::lang::Text;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use dm_core::{
    candidate::{HashAlgorithm, InstallMethod, PackageFormat, PackageRef, PublishedHash},
    device::Device,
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
    system::{OemVendor, SystemInfo},
    version::{DriverDate, DriverVersion},
};

use crate::{
    clock::now_rfc3339,
    vendor::{
        FetchError, Fetched, MAX_DOC_BYTES, Memo, MetaFetch, NetMetaFetch, changed, child,
        child_text, children, decode_text, deliver, file_name_of, hex_digest, is_windows_11,
        parse_xml, sha256_hex, source_client, stopped,
    },
};

const HOST: &str = "download.lenovo.com";
const CATALOG_BASE: &str = "https://download.lenovo.com/catalog";

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Katalog yolunda makine türü ve Windows sürümü.",
    "The machine type and Windows version in the catalog path.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::Lenovo,
    name: "Lenovo",
    tier: TrustTier::FragileScrape,
    priority: 2,
    sends: SENDS,
};

const CONTEXT_CATALOG: &str = "Lenovo catalog";
const CONTEXT_DESCRIPTOR: &str = "Lenovo package descriptor";
const CATALOG_TTL: Duration = Duration::from_secs(6 * 3600);
/// Descriptors are keyed by their SHA-256, so a cached one never goes stale.
const DESCRIPTOR_TTL: Duration = Duration::from_secs(24 * 3600);
/// The most descriptors one catalog may make the source fetch (a 2026 catalog had 44).
const MAX_PACKAGES: usize = 200;

/// One catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPackage {
    pub location: String,
    pub category: String,
    pub sha256: String,
}

/// A driver package from a descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LenovoPackage {
    pub id: String,
    pub title: String,
    pub package_type: Option<String>,
    pub release_date: Option<DriverDate>,
    pub extract_command: Option<String>,
    /// Uppercase IDs, possibly partial (`VEN_10EC&DEV_0257`).
    pub ids: Vec<String>,
    /// `(IDs, version)` from the `DetectInstall` driver checks.
    pub detect: Vec<(Vec<String>, DriverVersion)>,
    pub installer: Option<Installer>,
    pub vendor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installer {
    pub name: String,
    pub sha256: String,
    pub size: Option<u64>,
}

/// The machine type: the first four characters of the product name, letters and digits.
pub fn machine_type(system: &SystemInfo) -> Option<String> {
    let name = system.product_name.as_deref()?.trim();
    let mt: String = name.chars().take(4).collect();
    (mt.len() == 4 && mt.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| mt.to_ascii_uppercase())
}

/// The catalog URLs to try, in order.
pub fn catalog_urls(system: &SystemInfo, mt: &str) -> Vec<String> {
    let win10 = format!("{CATALOG_BASE}/{mt}_Win10.xml");
    if is_windows_11(system) {
        vec![format!("{CATALOG_BASE}/{mt}_Win11.xml"), win10]
    } else {
        vec![win10]
    }
}

/// A `https://download.lenovo.com/...xml` descriptor location.
fn valid_location(location: &str) -> bool {
    location
        .strip_prefix("https://")
        .and_then(|r| r.split_once('/'))
        .is_some_and(|(host, path)| {
            host.eq_ignore_ascii_case(HOST)
                && path.to_ascii_lowercase().ends_with(".xml")
                && !path.contains("..")
                && path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.'))
        })
}

/// Parses a catalog.
pub fn parse_catalog(xml: &str) -> Result<Vec<CatalogPackage>, SourceError> {
    let doc = parse_xml(xml, CONTEXT_CATALOG)?;
    let root = doc.root_element();
    if root.tag_name().name() != "packages" {
        return Err(changed(CONTEXT_CATALOG, "root is not packages"));
    }
    let mut out = Vec::new();
    for p in children(root, "package") {
        let (Some(location), Some(checksum)) = (child_text(p, "location"), child(p, "checksum"))
        else {
            return Err(changed(
                CONTEXT_CATALOG,
                "a package without location or checksum",
            ));
        };
        if !checksum
            .attribute("type")
            .is_some_and(|t| t.eq_ignore_ascii_case("sha256"))
        {
            return Err(changed(CONTEXT_CATALOG, "a checksum that is not SHA-256"));
        }
        let Some(sha256) = checksum.text().and_then(|t| hex_digest(t, 64)) else {
            return Err(changed(CONTEXT_CATALOG, "a malformed SHA-256"));
        };
        if !valid_location(&location) {
            tracing::warn!(%location, "Lenovo catalog names a descriptor off download.lenovo.com");
            continue;
        }
        out.push(CatalogPackage {
            location,
            category: child_text(p, "category").unwrap_or_default(),
            sha256,
        });
    }
    Ok(out)
}

/// BIOS and firmware packages are never fetched or offered (ARCHITECTURE.md 9.5).
fn excluded_category(category: &str) -> bool {
    let c = category.to_ascii_lowercase();
    c.contains("bios") || c.contains("firmware")
}

fn parse_date(s: &str) -> Option<DriverDate> {
    let mut p = s.trim().split('-');
    let y = p.next()?.parse().ok()?;
    let m = p.next()?.parse().ok()?;
    let d = p.next()?.parse().ok()?;
    DriverDate::new(y, m, d)
}

fn id_text(node: roxmltree::Node<'_, '_>) -> Option<String> {
    node.text()
        .map(|t| t.trim().to_ascii_uppercase())
        .filter(|t| t.contains("VEN_") || t.contains('\\'))
}

/// Parses a descriptor.
pub fn parse_descriptor(xml: &str) -> Result<LenovoPackage, SourceError> {
    let doc = parse_xml(xml, CONTEXT_DESCRIPTOR)?;
    let root = doc.root_element();
    if root.tag_name().name() != "Package" {
        return Err(changed(CONTEXT_DESCRIPTOR, "root is not Package"));
    }
    let id = root
        .attribute("id")
        .ok_or_else(|| changed(CONTEXT_DESCRIPTOR, "no package id"))?
        .to_owned();
    let mut ids: Vec<String> = Vec::new();
    for scope in ["Dependencies", "DetectInstall"] {
        if let Some(s) = child(root, scope) {
            for n in s.descendants().filter(|n| {
                n.is_element() && matches!(n.tag_name().name(), "_PnPID" | "HardwareID")
            }) {
                if let Some(t) = id_text(n)
                    && !ids.contains(&t)
                {
                    ids.push(t);
                }
            }
        }
    }
    let detect = child(root, "DetectInstall")
        .into_iter()
        .flat_map(|d| {
            d.descendants()
                .filter(|n| n.is_element() && n.tag_name().name() == "_Driver")
        })
        .filter_map(|drv| {
            let version = child_text(drv, "Version")?;
            let version: DriverVersion = version.split('^').next()?.trim().parse().ok()?;
            let ids = children(drv, "HardwareID").filter_map(id_text).collect();
            Some((ids, version))
        })
        .collect();
    let installer = child(root, "Files")
        .and_then(|f| child(f, "Installer"))
        .and_then(|i| child(i, "File"))
        .and_then(|f| {
            Some(Installer {
                name: child_text(f, "Name")?,
                sha256: child_text(f, "CRC").and_then(|h| hex_digest(&h, 64))?,
                size: child_text(f, "Size").and_then(|s| s.parse().ok()),
            })
        });
    Ok(LenovoPackage {
        id,
        title: child(root, "Title")
            .and_then(|t| {
                children(t, "Desc")
                    .find(|d| {
                        d.attribute("id")
                            .is_some_and(|i| i.eq_ignore_ascii_case("EN"))
                    })
                    .or_else(|| child(t, "Desc"))
            })
            .and_then(|d| d.text())
            .map(|t| t.trim().to_owned())
            .unwrap_or_default(),
        package_type: child(root, "PackageType")
            .and_then(|p| p.attribute("type"))
            .map(str::to_owned),
        release_date: child_text(root, "ReleaseDate").and_then(|d| parse_date(&d)),
        extract_command: child_text(root, "ExtractCommand"),
        ids,
        detect,
        installer,
        vendor: child_text(root, "Vendor"),
    })
}

/// The descriptor's extract command is the standard extract-only form: the installer's
/// own file name, then exactly `/VERYSILENT`, `/DIR=%PACKAGEPATH%` and `/EXTRACT="YES"`,
/// once each, in any order, ignoring case (ARCHITECTURE.md 9.5). Anything else (another
/// program, an install switch, a script) is not accepted.
pub fn extract_command_ok(command: &str, file_name: &str) -> bool {
    let mut tokens = command.split_whitespace();
    let Some(first) = tokens.next() else {
        return false;
    };
    if !first.trim_matches('"').eq_ignore_ascii_case(file_name) {
        return false;
    }
    let rest: Vec<String> = tokens.map(str::to_ascii_uppercase).collect();
    let required = ["/VERYSILENT", "/DIR=%PACKAGEPATH%", "/EXTRACT=\"YES\""];
    rest.len() == required.len()
        && required
            .iter()
            .all(|r| rest.iter().filter(|t| t == r).count() == 1)
}

/// `pattern` (a Lenovo ID, possibly partial) appears in `id` at ID-part boundaries: after
/// the start, `\` or `&`, and before the end or `&`.
fn id_contains(id: &str, pattern: &str) -> bool {
    let id = id.to_ascii_uppercase();
    let pattern = pattern.to_ascii_uppercase();
    id.match_indices(&pattern).any(|(at, _)| {
        let before_ok = at == 0 || matches!(id.as_bytes()[at - 1], b'\\' | b'&');
        let end = at + pattern.len();
        let after_ok = end == id.len() || id.as_bytes()[end] == b'&';
        before_ok && after_ok
    })
}

/// The device's least specific ID that contains one of the package's IDs: for a partial
/// Lenovo ID that is the shortest of the device's IDs carrying it, so the match is not
/// reported more specific than it is.
fn device_match(device: &Device, ids: &[String]) -> Option<String> {
    device
        .hardware_ids
        .iter()
        .chain(&device.compatible_ids)
        .filter(|own| ids.iter().any(|p| id_contains(own, p)))
        .min_by_key(|own| own.len())
        .cloned()
}

/// The draft for one device and package, if the package serves it and may be offered.
pub(crate) fn draft_for(
    device: &Device,
    package: &LenovoPackage,
    location: &str,
    fetch: &dyn MetaFetch,
    data_as_of: &str,
) -> Option<CandidateDraft> {
    if package.package_type.as_deref() != Some("2") {
        return None;
    }
    let matched = device_match(device, &package.ids)?;
    let installer = package.installer.as_ref()?;
    if !PackageRef::is_valid_file_name(&installer.name)
        || !installer.name.to_ascii_lowercase().ends_with(".exe")
    {
        return None;
    }
    if !package
        .extract_command
        .as_deref()
        .is_some_and(|c| extract_command_ok(c, &installer.name))
    {
        tracing::info!(package = %package.id, "Lenovo package has no standard extract command; link-out only");
        return None;
    }
    let dir = location.rsplit_once('/')?.0;
    let url = fetch
        .normalize_download_url(&format!("{dir}/{}", installer.name))
        .ok()?;
    let file_name = file_name_of(&url)?;
    let version = package
        .detect
        .iter()
        .find(|(ids, _)| ids.iter().any(|p| id_contains(&matched, p)) || ids.is_empty())
        .map(|(_, v)| *v);
    Some(CandidateDraft {
        device_id: device.id.clone(),
        source_key: format!("lenovo:{}", package.id),
        title: package.title.clone(),
        provider: package.vendor.clone(),
        version,
        date: package.release_date,
        matched_id: Some(matched),
        os_applicability: None,
        arch: None,
        inf_class: None,
        optional: false,
        package: Some(PackageRef {
            url,
            file_name,
            size_bytes: installer.size,
            hashes: vec![PublishedHash {
                algorithm: HashAlgorithm::Sha256,
                hex: installer.sha256.clone(),
            }],
            format: PackageFormat::Exe,
        }),
        install_method: InstallMethod::ExtractedInf,
        expected_signature: SignatureKind::Unknown,
        risks: vec![RiskFlag::FragileSource, RiskFlag::RunsVendorCode],
        os_label_class: None,
        screened_out: None,
        windows_rank: None,
        data_as_of: Some(data_as_of.to_owned()),
    })
}

struct Catalog {
    packages: Vec<CatalogPackage>,
    at: String,
}

/// The Lenovo source.
pub struct LenovoSource {
    fetch: Arc<dyn MetaFetch>,
    catalogs: Memo<Catalog>,
    descriptors: Memo<LenovoPackage>,
}

impl LenovoSource {
    pub fn new() -> Result<Self, SourceError> {
        let client = source_client(SourceId::Lenovo, "lenovo")?;
        Ok(Self::with_fetch(Arc::new(NetMetaFetch::new(
            client,
            CONTEXT_CATALOG,
        ))))
    }

    pub(crate) fn with_fetch(fetch: Arc<dyn MetaFetch>) -> Self {
        Self {
            fetch,
            catalogs: Memo::new(CATALOG_TTL),
            descriptors: Memo::new(DESCRIPTOR_TTL),
        }
    }

    async fn load_catalog(
        &self,
        urls: &[String],
        budget: &Budget,
    ) -> Result<Option<Arc<Catalog>>, FetchError> {
        for url in urls {
            if let Some(hit) = self.catalogs.get(url) {
                return Ok(Some(hit));
            }
            match self.fetch.get(url, MAX_DOC_BYTES, budget).await? {
                Fetched::NotFound => continue,
                Fetched::Body(bytes) => {
                    let text = decode_text(&bytes, CONTEXT_CATALOG)?;
                    let catalog = Arc::new(Catalog {
                        packages: parse_catalog(&text)?,
                        at: now_rfc3339(),
                    });
                    self.catalogs.put(url, Arc::clone(&catalog));
                    return Ok(Some(catalog));
                }
            }
        }
        Ok(None)
    }

    /// One descriptor, checked against the catalog's SHA-256. `Ok(None)` when it cannot be
    /// used (missing, wrong hash, unreadable).
    async fn load_descriptor(
        &self,
        entry: &CatalogPackage,
        budget: &Budget,
    ) -> Result<Option<Arc<LenovoPackage>>, StopOr> {
        if let Some(hit) = self.descriptors.get(&entry.sha256) {
            return Ok(Some(hit));
        }
        let bytes = match self.fetch.get(&entry.location, MAX_DOC_BYTES, budget).await {
            Ok(Fetched::Body(b)) => b,
            Ok(Fetched::NotFound) => return Ok(None),
            Err(FetchError::Stopped(r)) => return Err(StopOr(r)),
            Err(FetchError::Source(e)) => {
                tracing::warn!(location = %entry.location, error = %e, "Lenovo descriptor failed");
                return Ok(None);
            }
        };
        if sha256_hex(&bytes) != entry.sha256 {
            tracing::warn!(location = %entry.location, "Lenovo descriptor does not match the catalog's SHA-256");
            return Ok(None);
        }
        let parsed = decode_text(&bytes, CONTEXT_DESCRIPTOR).and_then(|t| parse_descriptor(&t));
        match parsed {
            Ok(p) => {
                let p = Arc::new(p);
                self.descriptors.put(&entry.sha256, Arc::clone(&p));
                Ok(Some(p))
            }
            Err(e) => {
                tracing::warn!(location = %entry.location, error = %e, "Lenovo descriptor unreadable");
                Ok(None)
            }
        }
    }
}

/// The budget stopped a descriptor fetch.
struct StopOr(dm_core::search::StopReason);

#[async_trait]
impl DriverSource for LenovoSource {
    fn descriptor(&self) -> SourceDescriptor {
        DESCRIPTOR
    }

    fn applies_to(&self, system: &SystemInfo) -> bool {
        system.oem == OemVendor::Lenovo
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        if let Some(reason) = query.budget.stop_reason(Instant::now()) {
            return Ok(stopped(reason));
        }
        let Some(mt) = machine_type(query.system) else {
            return Err(SourceError::Unavailable(
                "this PC reports no Lenovo machine type".into(),
            ));
        };
        let catalog = match self
            .load_catalog(&catalog_urls(query.system, &mt), query.budget)
            .await
        {
            Ok(Some(c)) => c,
            Ok(None) => {
                tracing::info!(%mt, "Lenovo publishes no catalog for this machine type");
                let now = now_rfc3339();
                return Ok(deliver(SourceId::Lenovo, &query, sink, &now, None, |_| {
                    (Vec::new(), CoverageState::Complete)
                }));
            }
            Err(FetchError::Stopped(r)) => return Ok(stopped(r)),
            Err(FetchError::Source(e)) => return Err(e),
        };
        let wanted: Vec<&CatalogPackage> = catalog
            .packages
            .iter()
            .filter(|p| !excluded_category(&p.category))
            .collect();
        let mut complete = wanted.len() <= MAX_PACKAGES;
        let mut packages: Vec<(Arc<LenovoPackage>, &str)> = Vec::new();
        for entry in wanted.into_iter().take(MAX_PACKAGES) {
            match self.load_descriptor(entry, query.budget).await {
                Ok(Some(p)) => packages.push((p, &entry.location)),
                Ok(None) => complete = false,
                Err(StopOr(r)) => return Ok(stopped(r)),
            }
        }
        let state = if complete {
            CoverageState::Complete
        } else {
            CoverageState::Partial
        };
        Ok(deliver(
            SourceId::Lenovo,
            &query,
            sink,
            &catalog.at,
            None,
            |device| {
                let drafts = packages
                    .iter()
                    .filter_map(|(p, location)| {
                        draft_for(device, p, location, self.fetch.as_ref(), &catalog.at)
                    })
                    .collect();
                (drafts, state)
            },
        ))
    }

    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        crate::links::source_links(SourceId::Lenovo, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{
        FakeFetch, FakeReply, VecSink, budget, cancelled_budget, device, system, vendor_fixture,
    };

    const CATALOG: &str = "https://download.lenovo.com/catalog/21HM_Win11.xml";
    const BASE: &str = "https://download.lenovo.com/pccbbs/mobiles";

    fn text(name: &str) -> String {
        decode_text(&vendor_fixture("lenovo", name), "t").unwrap()
    }

    fn lenovo_system(product: Option<&str>, build: u32) -> SystemInfo {
        SystemInfo {
            product_name: product.map(str::to_owned),
            ..system(Some("LENOVO"), build)
        }
    }

    fn wlan() -> Device {
        device(
            r"PCI\VEN_8086&DEV_51F0&SUBSYS_00908086&REV_01\3&1",
            &[
                r"PCI\VEN_8086&DEV_51F0&SUBSYS_00908086&REV_01",
                r"PCI\VEN_8086&DEV_51F0&SUBSYS_00908086",
                r"PCI\VEN_8086&DEV_51F0&CC_028000",
                r"PCI\VEN_8086&DEV_51F0",
            ],
            &[],
        )
    }

    fn codec() -> Device {
        device(
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_17AA22F0&REV_1000\4&1",
            &[
                r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_17AA22F0&REV_1000",
                r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_17AA22F0",
                r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257",
            ],
            &[r"HDAUDIO\FUNC_01&VEN_10EC&DEV_02570"],
        )
    }

    #[test]
    fn machine_types_and_catalog_urls() {
        assert_eq!(
            machine_type(&lenovo_system(Some("21HMCTO1WW"), 26_200)).as_deref(),
            Some("21HM")
        );
        assert_eq!(machine_type(&lenovo_system(Some("../a"), 26_200)), None);
        assert_eq!(machine_type(&lenovo_system(None, 26_200)), None);
        let s11 = lenovo_system(None, 26_200);
        assert_eq!(
            catalog_urls(&s11, "21HM"),
            vec![
                CATALOG.to_owned(),
                "https://download.lenovo.com/catalog/21HM_Win10.xml".to_owned()
            ]
        );
        assert_eq!(catalog_urls(&lenovo_system(None, 19_045), "21HM").len(), 1);
    }

    #[test]
    fn the_catalog_and_descriptors_parse() {
        let catalog = parse_catalog(&text("21HM_Win11_trimmed.xml")).unwrap();
        assert_eq!(catalog.len(), 5);
        assert_eq!(
            catalog
                .iter()
                .filter(|p| excluded_category(&p.category))
                .count(),
            1
        );
        let audio = parse_descriptor(&text("nzaa110w_2_.xml")).unwrap();
        assert_eq!(audio.id, "nzaa110w");
        assert_eq!(audio.package_type.as_deref(), Some("2"));
        assert_eq!(audio.release_date, DriverDate::new(2026, 11, 23));
        assert!(audio.ids.contains(&"VEN_10EC&DEV_0257".to_owned()));
        assert_eq!(audio.installer.as_ref().unwrap().name, "nzaa110w.exe");
        assert_eq!(audio.installer.as_ref().unwrap().size, Some(100_583_416));
        let dp = parse_descriptor(&text("n3xtc02w_2_.xml")).unwrap();
        assert_eq!(dp.package_type.as_deref(), Some("0"));
        assert!(parse_catalog("<a/>").is_err());
    }

    #[test]
    fn extract_commands_must_be_the_standard_form() {
        let ok = r#"n3xtc02w.exe /VERYSILENT /DIR=%PACKAGEPATH% /EXTRACT="YES""#;
        assert!(extract_command_ok(ok, "n3xtc02w.exe"));
        assert!(extract_command_ok(
            r#"N3XTC02W.EXE /extract="yes" /verysilent /dir=%packagepath%"#,
            "n3xtc02w.exe"
        ));
        assert!(!extract_command_ok(ok, "other.exe"));
        assert!(!extract_command_ok(
            r#"n3xtc02w.exe /VERYSILENT /DIR=%PACKAGEPATH%"#,
            "n3xtc02w.exe"
        ));
        assert!(!extract_command_ok(
            &format!("{ok} /NORESTART"),
            "n3xtc02w.exe"
        ));
        assert!(!extract_command_ok(
            r#"n3xtc02w.exe /VERYSILENT /VERYSILENT /DIR=%PACKAGEPATH%"#,
            "n3xtc02w.exe"
        ));
        assert!(!extract_command_ok(
            r#"cmd.exe /c n3xtc02w.exe /VERYSILENT /DIR=%PACKAGEPATH% /EXTRACT="YES""#,
            "n3xtc02w.exe"
        ));
        assert!(!extract_command_ok("", "n3xtc02w.exe"));
    }

    #[test]
    fn ids_match_at_boundaries_and_report_the_least_specific_id() {
        assert!(id_contains(
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_1",
            "VEN_10EC&DEV_0257"
        ));
        assert!(!id_contains(
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_02570",
            "VEN_10EC&DEV_0257"
        ));
        assert!(id_contains(
            r"PCI\VEN_8086&DEV_51F0",
            r"PCI\VEN_8086&DEV_51F0"
        ));
        assert!(!id_contains(
            r"PCI\VEN_8086&DEV_51F0",
            r"PCI\VEN_8086&DEV_51F0&SUBSYS_00908086"
        ));
        let audio = parse_descriptor(&text("nzaa110w_2_.xml")).unwrap();
        let fetch = FakeFetch::new(&[HOST]);
        let location = format!("{BASE}/nzaa110w_2_.xml");
        let d = draft_for(&codec(), &audio, &location, &fetch, "t").unwrap();
        assert_eq!(
            d.matched_id.as_deref(),
            Some(r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257")
        );
        assert_eq!(d.version, "6.0.10007.1".parse().ok());
        assert_eq!(d.install_method, InstallMethod::ExtractedInf);
        assert_eq!(
            d.risks,
            vec![RiskFlag::FragileSource, RiskFlag::RunsVendorCode]
        );
        let p = d.package.unwrap();
        assert_eq!(p.url, format!("{BASE}/nzaa110w.exe"));
        assert!(
            p.hashes[0].hex.starts_with("7a6cd9eb")
                && p.hashes[0].algorithm == HashAlgorithm::Sha256
        );
        // A changed extract command leaves the package to the link-out.
        let mut odd = audio.clone();
        odd.extract_command = Some("nzaa110w.exe /S".into());
        assert!(draft_for(&codec(), &odd, &location, &fetch, "t").is_none());
        // Not a driver package.
        let dp = parse_descriptor(&text("n3xtc02w_2_.xml")).unwrap();
        let gpu = device(r"PCI\VEN_8086&DEV_A76D\1", &[r"PCI\VEN_8086&DEV_A76D"], &[]);
        assert!(draft_for(&gpu, &dp, &format!("{BASE}/n3xtc02w_2_.xml"), &fetch, "t").is_none());
    }

    fn fetch_with(descriptors: &[&str]) -> FakeFetch {
        let mut f = FakeFetch::new(&[HOST]).reply(
            CATALOG,
            FakeReply::Body(vendor_fixture("lenovo", "21HM_Win11_trimmed.xml")),
        );
        for name in descriptors {
            f = f.reply(
                &format!("{BASE}/{name}"),
                FakeReply::Body(vendor_fixture("lenovo", name)),
            );
        }
        f.reply(&format!("{BASE}/nzaoi04w_2_.xml"), FakeReply::NotFound)
    }

    #[tokio::test]
    async fn search_checks_descriptor_hashes_and_skips_bios() {
        let fetch = Arc::new(fetch_with(&[
            "n3xtc02w_2_.xml",
            "nzaa110w_2_.xml",
            "nzawl15w_2_.xml",
        ]));
        let s = LenovoSource::with_fetch(Arc::clone(&fetch) as Arc<dyn MetaFetch>);
        let sys = lenovo_system(Some("21HMCTO1WW"), 26_200);
        assert!(s.applies_to(&sys));
        let devices = vec![wlan(), codec(), device(r"ROOT\X\0", &[r"ROOT\X"], &[])];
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
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].drafts[0].source_key, "lenovo:nzawl15w");
        assert_eq!(r[0].drafts[0].version, "24.70.0.3".parse().ok());
        assert_eq!(
            r[0].drafts[0].matched_id.as_deref(),
            Some(r"PCI\VEN_8086&DEV_51F0&SUBSYS_00908086")
        );
        assert_eq!(r[1].drafts[0].source_key, "lenovo:nzaa110w");
        assert!(r[2].drafts.is_empty());
        // One descriptor was missing, so coverage is partial.
        assert!(r.iter().all(|x| x.coverage.state == CoverageState::Partial));
        assert!(
            !fetch.seen().iter().any(|u| u.contains("n3xuj35w")),
            "BIOS is never fetched"
        );
    }

    #[tokio::test]
    async fn a_descriptor_with_another_hash_is_not_used() {
        let mut tampered = vendor_fixture("lenovo", "nzawl15w_2_.xml");
        tampered.push(b'\n');
        let fetch = fetch_with(&["n3xtc02w_2_.xml", "nzaa110w_2_.xml"]).reply(
            &format!("{BASE}/nzawl15w_2_.xml"),
            FakeReply::Body(tampered),
        );
        let s = LenovoSource::with_fetch(Arc::new(fetch));
        let sys = lenovo_system(Some("21HMCTO1WW"), 26_200);
        let devices = vec![wlan()];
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
        assert!(sink.results()[0].drafts.is_empty());
    }

    #[tokio::test]
    async fn win11_falls_back_to_the_win10_catalog_and_budgets_stop() {
        let fetch = Arc::new(
            FakeFetch::new(&[HOST])
                .reply(CATALOG, FakeReply::NotFound)
                .reply(
                    "https://download.lenovo.com/catalog/21HM_Win10.xml",
                    FakeReply::NotFound,
                ),
        );
        let s = LenovoSource::with_fetch(Arc::clone(&fetch) as Arc<dyn MetaFetch>);
        let sys = lenovo_system(Some("21HMCTO1WW"), 26_200);
        let devices = vec![wlan()];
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
        assert_eq!(fetch.seen().len(), 2);
        assert_eq!(sink.results()[0].coverage.state, CoverageState::Complete);
        let c = cancelled_budget();
        let outcome = s
            .search(
                SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &c,
                },
                &mut VecSink::default(),
            )
            .await
            .unwrap();
        assert!(outcome.stopped.is_some());
    }

    /// Reaches download.lenovo.com: `cargo test -p dm-sources -- --ignored lenovo_live`.
    #[tokio::test]
    #[ignore = "reaches the network"]
    async fn lenovo_live_catalog_and_descriptors_parse() {
        let s = LenovoSource::new().unwrap();
        let sys = lenovo_system(Some("21HMCTO1WW"), 26_200);
        let devices = vec![wlan(), codec()];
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
        assert_eq!(sink.results().len(), 2);
    }
}
