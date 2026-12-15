//! HP (ARCHITECTURE.md 9.4, Phase 5): the per-platform reference files HP Image Assistant
//! reads (oem_sources.md HP-1 to HP-7).
//!
//! The platform ID is the 4-hex SMBIOS baseboard product (`Win32_BaseBoard.Product`),
//! lowercased. The reference file is a signed CAB at
//! `https://hpia.hpcloud.hp.com/ref/<pid>/<pid>_64_<10.0|11.0>.<osver>.cab`, with the same
//! file under `https://ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/` as the fallback
//! host. `osver` is the Windows feature update in lowercase (`25h2`); when HP has no file
//! for it yet (HTTP 404), the two previous feature updates are tried. The CAB's signature
//! must verify with the signer "HP Inc." before it is extracted (HP-6).
//!
//! The XML (`ImagePal`) lists the platform's `Devices` (a PnP `DeviceId` with the INF
//! version and date the SoftPaq installs, and the SoftPaq it refers to) and the current
//! `Solutions` (SoftPaqs, with URL, SHA-256, MD5 and size). Superseded SoftPaqs are ignored.
//! Only `Driver - ...` SoftPaqs that HP marks `DPBCompliant` (their INFs can be extracted
//! for a driver pack) are offered, as `ExtractedInf` with `RunsVendorCode`.

use dm_core::lang::Text;
use std::{
    path::PathBuf,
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
        FetchError, Memo, MetaFetch, NetMetaFetch, SharedVerifier, SignedCab, changed, child,
        child_text, children, deliver, fetch_signed_cab_xml, file_name_of, hex_digest,
        is_windows_11, parse_xml, source_client, stopped,
    },
};

/// The signer subject CN of HP's reference CABs (seen on 2026-12-14).
pub const SIGNER: &str = "HP Inc.";
const PRIMARY: &str = "https://hpia.hpcloud.hp.com/ref";
const FALLBACK: &str = "https://ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref";
/// SoftPaqs are served from this host only (ARCHITECTURE.md 9.10).
const PACKAGE_HOST: &str = "ftp.hp.com";

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Başvuru dosyasının yolunda platform kimliği ve Windows sürümü.",
    "The platform ID and Windows version in the path of the reference file.",
);

pub const DESCRIPTOR: SourceDescriptor = SourceDescriptor {
    id: SourceId::Hp,
    name: "HP",
    tier: TrustTier::OfficialCatalog,
    priority: 2,
    sends: SENDS,
};

const CONTEXT: &str = "HP reference file";
const TTL: Duration = Duration::from_secs(6 * 3600);
/// The feature update asked for and at most this many older ones.
const OLDER_VERSIONS_TRIED: usize = 2;

const WIN11_VERSIONS: &[&str] = &["25h2", "24h2", "23h2", "22h2", "21h2"];
const WIN10_VERSIONS: &[&str] = &["22h2", "21h2", "21h1", "2009", "2004"];

/// One `Device` of the reference file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HpDevice {
    /// Uppercase PnP IDs (`DeviceId`, and `HardwareId` when present).
    pub ids: Vec<String>,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    pub softpaqs: Vec<String>,
}

/// One current SoftPaq.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftPaq {
    pub id: String,
    pub name: String,
    pub category: String,
    pub version: Option<String>,
    pub vendor: Option<String>,
    pub dpb_compliant: bool,
    /// `ftp.hp.com/pub/softpaq/...` as listed (no scheme).
    pub url: String,
    pub sha256: Option<String>,
    pub md5: Option<String>,
    pub size: Option<u64>,
    pub released: Option<DriverDate>,
    pub supported_os: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HpReference {
    pub system_id: Option<String>,
    pub last_modified: Option<String>,
    pub devices: Vec<HpDevice>,
    pub softpaqs: Vec<SoftPaq>,
}

/// The platform ID: the baseboard product as 4 lowercase hex digits.
pub fn platform_id(system: &SystemInfo) -> Option<String> {
    let p = system.baseboard_product.as_deref()?.trim();
    (p.len() == 4 && p.bytes().all(|b| b.is_ascii_hexdigit())).then(|| p.to_ascii_lowercase())
}

/// The reference-file names to try, newest first: this PC's feature update, then up to two
/// older ones. A version string that is not a plain tag counts as unknown.
pub fn reference_files(system: &SystemInfo, pid: &str) -> Vec<String> {
    let (os, list) = if is_windows_11(system) {
        ("11.0", WIN11_VERSIONS)
    } else {
        ("10.0", WIN10_VERSIONS)
    };
    let current = system
        .os
        .display_version
        .as_deref()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| (3..=6).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric()));
    let mut versions: Vec<String> = Vec::new();
    match current {
        Some(v) if list.contains(&v.as_str()) => {
            let at = list.iter().position(|x| *x == v).unwrap_or(0);
            versions.extend(
                list[at..]
                    .iter()
                    .take(OLDER_VERSIONS_TRIED + 1)
                    .map(|s| (*s).to_owned()),
            );
        }
        // A version newer than the list: ask for it, then the newest known ones.
        Some(v) => {
            versions.push(v);
            versions.extend(
                list.iter()
                    .take(OLDER_VERSIONS_TRIED)
                    .map(|s| (*s).to_owned()),
            );
        }
        _ => versions.extend(
            list.iter()
                .take(OLDER_VERSIONS_TRIED + 1)
                .map(|s| (*s).to_owned()),
        ),
    }
    versions
        .into_iter()
        .map(|v| format!("{pid}_64_{os}.{v}.cab"))
        .collect()
}

/// `MM/DD/YYYY`.
fn parse_us_date(s: &str) -> Option<DriverDate> {
    let mut p = s.trim().split('/');
    let m = p.next()?.parse().ok()?;
    let d = p.next()?.parse().ok()?;
    let y = p.next()?.parse().ok()?;
    DriverDate::new(y, m, d)
}

/// `YYYY-MM-DD`.
fn parse_iso_date(s: &str) -> Option<DriverDate> {
    let mut p = s.trim().split('-');
    let y = p.next()?.parse().ok()?;
    let m = p.next()?.parse().ok()?;
    let d = p.next()?.parse().ok()?;
    DriverDate::new(y, m, d)
}

/// Parses the reference XML.
pub fn parse_reference(xml: &str) -> Result<HpReference, SourceError> {
    let doc = parse_xml(xml, CONTEXT)?;
    let root = doc.root_element();
    if root.tag_name().name() != "ImagePal" {
        return Err(changed(CONTEXT, "root is not ImagePal"));
    }
    let solutions = child(root, "Solutions").ok_or_else(|| changed(CONTEXT, "no Solutions"))?;
    let devices = child(root, "Devices")
        .into_iter()
        .flat_map(|d| children(d, "Device"))
        .map(|d| {
            let ids = ["DeviceId", "HardwareId"]
                .iter()
                .filter_map(|n| child_text(d, n))
                .map(|t| t.to_ascii_uppercase())
                .filter(|t| t.contains('\\'))
                .collect();
            HpDevice {
                ids,
                version: child_text(d, "DriverVersion").and_then(|v| v.parse().ok()),
                date: child_text(d, "DriverDate").and_then(|v| parse_us_date(&v)),
                softpaqs: child(d, "Solutions")
                    .into_iter()
                    .flat_map(|s| children(s, "UpdateInfo"))
                    .filter_map(|u| u.attribute("IdRef"))
                    .map(str::to_owned)
                    .collect(),
            }
        })
        .filter(|d: &HpDevice| !d.ids.is_empty() && !d.softpaqs.is_empty())
        .collect();
    let softpaqs = children(solutions, "UpdateInfo")
        .filter_map(|u| {
            Some(SoftPaq {
                id: child_text(u, "Id")?,
                name: child_text(u, "Name").unwrap_or_default(),
                category: child_text(u, "Category").unwrap_or_default(),
                version: child_text(u, "Version"),
                vendor: child_text(u, "Vendor"),
                dpb_compliant: child_text(u, "DPBCompliant")
                    .is_some_and(|v| v.eq_ignore_ascii_case("true")),
                url: child_text(u, "Url")?,
                sha256: child_text(u, "SHA256").and_then(|h| hex_digest(&h, 64)),
                md5: child_text(u, "MD5").and_then(|h| hex_digest(&h, 32)),
                size: child_text(u, "Size").and_then(|s| s.parse().ok()),
                released: child_text(u, "DateReleased").and_then(|d| parse_iso_date(&d)),
                supported_os: child_text(u, "SupportedOS"),
            })
        })
        .collect();
    Ok(HpReference {
        system_id: child(root, "SystemInfo")
            .and_then(|s| child(s, "System"))
            .and_then(|s| child_text(s, "SystemID")),
        last_modified: child_text(root, "DateLastModified"),
        devices,
        softpaqs,
    })
}

/// A SoftPaq the app may offer: a driver (not firmware) whose INFs HP says can be extracted.
fn offerable(sp: &SoftPaq) -> bool {
    let category = sp.category.to_ascii_lowercase();
    category.starts_with("driver") && !category.contains("firmware") && sp.dpb_compliant
}

/// The `https://` package URL for a listed `ftp.hp.com/...` path.
fn package_url(listed: &str) -> Option<String> {
    let rest = listed
        .trim()
        .strip_prefix("https://")
        .or_else(|| listed.trim().strip_prefix("http://"))
        .unwrap_or(listed.trim());
    let (host, path) = rest.split_once('/')?;
    host.eq_ignore_ascii_case(PACKAGE_HOST)
        .then(|| format!("https://{PACKAGE_HOST}/{path}"))
}

/// The drafts for one device: every offerable SoftPaq one of whose `Device` entries has an
/// ID equal to one of the device's IDs (the device's most specific matching ID wins).
pub(crate) fn drafts_for(
    device: &Device,
    reference: &HpReference,
    fetch: &dyn MetaFetch,
    data_as_of: &str,
) -> Vec<CandidateDraft> {
    let mut out: Vec<CandidateDraft> = Vec::new();
    for own in device.hardware_ids.iter().chain(&device.compatible_ids) {
        for entry in reference
            .devices
            .iter()
            .filter(|d| d.ids.iter().any(|id| id.eq_ignore_ascii_case(own)))
        {
            for sp_id in &entry.softpaqs {
                let key = format!("hp:{sp_id}");
                if out.iter().any(|d| d.source_key == key) {
                    continue;
                }
                let Some(sp) = reference.softpaqs.iter().find(|s| &s.id == sp_id) else {
                    continue;
                };
                if !offerable(sp) {
                    tracing::debug!(softpaq = %sp.id, "HP SoftPaq is not an extractable driver");
                    continue;
                }
                let Some(url) =
                    package_url(&sp.url).and_then(|u| fetch.normalize_download_url(&u).ok())
                else {
                    tracing::warn!(softpaq = %sp.id, "HP SoftPaq URL refused");
                    continue;
                };
                let Some(file_name) =
                    file_name_of(&url).filter(|f| f.to_ascii_lowercase().ends_with(".exe"))
                else {
                    continue;
                };
                let mut hashes = Vec::new();
                if let Some(h) = &sp.sha256 {
                    hashes.push(PublishedHash {
                        algorithm: HashAlgorithm::Sha256,
                        hex: h.clone(),
                    });
                }
                if let Some(h) = &sp.md5 {
                    hashes.push(PublishedHash {
                        algorithm: HashAlgorithm::Md5,
                        hex: h.clone(),
                    });
                }
                let title = match &sp.version {
                    Some(v) => format!("{} {v}", sp.name),
                    None => sp.name.clone(),
                };
                out.push(CandidateDraft {
                    device_id: device.id.clone(),
                    source_key: key,
                    title,
                    provider: sp.vendor.clone(),
                    version: entry.version,
                    date: entry.date.or(sp.released),
                    matched_id: Some(own.clone()),
                    os_applicability: sp.supported_os.clone(),
                    arch: None,
                    inf_class: None,
                    optional: false,
                    package: Some(PackageRef {
                        url,
                        file_name,
                        size_bytes: sp.size,
                        hashes,
                        format: PackageFormat::Exe,
                    }),
                    install_method: InstallMethod::ExtractedInf,
                    expected_signature: SignatureKind::Unknown,
                    risks: vec![RiskFlag::RunsVendorCode],
                    os_label_class: None,
                    screened_out: None,
                    windows_rank: None,
                    data_as_of: Some(data_as_of.to_owned()),
                });
            }
        }
    }
    out
}

struct Loaded {
    reference: HpReference,
    at: String,
}

/// The HP source.
pub struct HpSource {
    fetch: Arc<dyn MetaFetch>,
    verifier: SharedVerifier,
    scratch: PathBuf,
    memo: Memo<Loaded>,
}

impl HpSource {
    pub fn new(verifier: SharedVerifier, scratch: PathBuf) -> Result<Self, SourceError> {
        let client = source_client(SourceId::Hp, "hp")?;
        Ok(Self::with_fetch(
            Arc::new(NetMetaFetch::new(client, CONTEXT)),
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
            memo: Memo::new(TTL),
        }
    }

    async fn get_signed(&self, url: &str, budget: &Budget) -> Result<Option<String>, FetchError> {
        let cab = SignedCab {
            url,
            pin: SIGNER,
            sha256: None,
            context: CONTEXT,
        };
        fetch_signed_cab_xml(
            self.fetch.as_ref(),
            &self.verifier,
            &self.scratch,
            cab,
            budget,
        )
        .await
    }

    /// The newest reference file HP has for this PC: on the primary host, or on the
    /// fallback host when the primary fails (not when it answers 404).
    async fn load(
        &self,
        pid: &str,
        files: &[String],
        budget: &Budget,
    ) -> Result<Option<Arc<Loaded>>, FetchError> {
        for file in files {
            if let Some(hit) = self.memo.get(file) {
                return Ok(Some(hit));
            }
            let primary = format!("{PRIMARY}/{pid}/{file}");
            let xml = match self.get_signed(&primary, budget).await {
                Ok(x) => x,
                Err(FetchError::Stopped(r)) => return Err(FetchError::Stopped(r)),
                Err(FetchError::Source(e)) => {
                    tracing::info!(error = %e, "HP primary host failed, trying ftp.hp.com");
                    self.get_signed(&format!("{FALLBACK}/{pid}/{file}"), budget)
                        .await?
                }
            };
            if let Some(xml) = xml {
                let loaded = Arc::new(Loaded {
                    reference: parse_reference(&xml)?,
                    at: now_rfc3339(),
                });
                self.memo.put(file, Arc::clone(&loaded));
                return Ok(Some(loaded));
            }
        }
        Ok(None)
    }
}

#[async_trait]
impl DriverSource for HpSource {
    fn descriptor(&self) -> SourceDescriptor {
        DESCRIPTOR
    }

    fn applies_to(&self, system: &SystemInfo) -> bool {
        system.oem == OemVendor::Hp
    }

    async fn search(
        &self,
        query: SourceQuery<'_>,
        sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        if let Some(reason) = query.budget.stop_reason(Instant::now()) {
            return Ok(stopped(reason));
        }
        let Some(pid) = platform_id(query.system) else {
            return Err(SourceError::Unavailable(
                "this PC reports no HP platform ID (baseboard product)".into(),
            ));
        };
        let files = reference_files(query.system, &pid);
        match self.load(&pid, &files, query.budget).await {
            Ok(Some(loaded)) => Ok(deliver(
                SourceId::Hp,
                &query,
                sink,
                &loaded.at,
                loaded.reference.last_modified.clone(),
                |device| {
                    (
                        drafts_for(device, &loaded.reference, self.fetch.as_ref(), &loaded.at),
                        CoverageState::Complete,
                    )
                },
            )),
            Ok(None) => {
                tracing::info!(pid = %pid, "HP publishes no reference file for this platform");
                let now = now_rfc3339();
                Ok(deliver(SourceId::Hp, &query, sink, &now, None, |_| {
                    (Vec::new(), CoverageState::Complete)
                }))
            }
            Err(FetchError::Stopped(r)) => Ok(stopped(r)),
            Err(FetchError::Source(e)) => Err(e),
        }
    }

    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        crate::links::source_links(SourceId::Hp, query)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::RwLock;

    use super::*;
    use crate::{
        test_support::{
            FakeFetch, FakeReply, FakeVerifier, TempDir, VecSink, budget, build_cab,
            cancelled_budget, device, system, vendor_fixture,
        },
        vendor::decode_text,
    };

    const FIXTURE: &str = "8a05_64_11.0.25h2_trimmed.xml";

    fn reference() -> HpReference {
        parse_reference(&decode_text(&vendor_fixture("hp", FIXTURE), "t").unwrap()).unwrap()
    }

    fn hp_system(board: Option<&str>, build: u32, display: Option<&str>) -> SystemInfo {
        let mut s = SystemInfo {
            baseboard_product: board.map(str::to_owned),
            ..system(Some("HP"), build)
        };
        s.os.display_version = display.map(str::to_owned);
        s
    }

    fn wifi() -> Device {
        device(
            r"PCI\VEN_8086&DEV_02F0&SUBSYS_00348086&REV_00\3&11583659&0&A3",
            &[
                r"PCI\VEN_8086&DEV_02F0&SUBSYS_00348086&REV_00",
                r"PCI\VEN_8086&DEV_02F0&SUBSYS_00348086",
                r"PCI\VEN_8086&DEV_02F0&CC_028000",
                r"PCI\VEN_8086&DEV_02F0",
            ],
            &[r"PCI\VEN_8086&CC_028000"],
        )
    }

    #[test]
    fn platform_ids_and_reference_files() {
        assert_eq!(
            platform_id(&hp_system(Some("8A05"), 26_200, None)).as_deref(),
            Some("8a05")
        );
        assert_eq!(
            platform_id(&hp_system(Some("Base Board"), 26_200, None)),
            None
        );
        assert_eq!(platform_id(&hp_system(None, 26_200, None)), None);
        assert_eq!(
            reference_files(&hp_system(None, 26_200, Some("24H2")), "8a05"),
            vec![
                "8a05_64_11.0.24h2.cab",
                "8a05_64_11.0.23h2.cab",
                "8a05_64_11.0.22h2.cab"
            ]
        );
        assert_eq!(
            reference_files(&hp_system(None, 26_300, Some("26H2")), "8a05"),
            vec![
                "8a05_64_11.0.26h2.cab",
                "8a05_64_11.0.25h2.cab",
                "8a05_64_11.0.24h2.cab"
            ]
        );
        assert_eq!(
            reference_files(&hp_system(None, 19_045, Some("22H2")), "83b2")[0],
            "83b2_64_10.0.22h2.cab"
        );
        // Not a version tag: the newest known ones.
        assert_eq!(
            reference_files(&hp_system(None, 26_200, Some("../x")), "8a05")[0],
            "8a05_64_11.0.25h2.cab"
        );
    }

    #[test]
    fn the_reference_file_parses_current_softpaqs_and_devices() {
        let r = reference();
        assert_eq!(r.system_id.as_deref(), Some("8A05"));
        assert_eq!(r.last_modified.as_deref(), Some("20261205"));
        assert_eq!(r.softpaqs.len(), 4, "superseded SoftPaqs are not read");
        let wlan = r.softpaqs.iter().find(|s| s.id == "sp173903").unwrap();
        assert!(wlan.dpb_compliant && offerable(wlan));
        assert_eq!(
            wlan.sha256.as_deref(),
            Some("9e1e1ece63ef1668a10cf3f01331b54902890d34c5d1acee37b9e64abdd97de8")
        );
        assert_eq!(wlan.released, DriverDate::new(2026, 7, 17));
        assert!(!offerable(
            r.softpaqs.iter().find(|s| s.id == "sp136712").unwrap()
        ));
        assert!(!offerable(
            r.softpaqs.iter().find(|s| s.id == "sp174097").unwrap()
        ));
        assert!(
            r.devices
                .iter()
                .any(|d| d.ids == vec![r"PCI\VEN_8086&DEV_02F0&SUBSYS_00348086".to_owned()])
        );
    }

    #[test]
    fn softpaqs_match_devices_by_equal_ids() {
        let r = reference();
        let fetch = FakeFetch::new(&[PACKAGE_HOST]);
        let drafts = drafts_for(&wifi(), &r, &fetch, "2026-12-14T00:00:00Z");
        assert_eq!(drafts.len(), 1, "one draft per SoftPaq");
        let d = &drafts[0];
        assert_eq!(d.source_key, "hp:sp173903");
        assert_eq!(
            d.matched_id.as_deref(),
            Some(r"PCI\VEN_8086&DEV_02F0&SUBSYS_00348086")
        );
        assert_eq!(d.version, "24.60.0.3".parse().ok());
        assert_eq!(d.date, DriverDate::new(2026, 6, 11));
        assert_eq!(d.install_method, InstallMethod::ExtractedInf);
        assert_eq!(d.risks, vec![RiskFlag::RunsVendorCode]);
        let p = d.package.as_ref().unwrap();
        assert_eq!(
            p.url,
            "https://ftp.hp.com/pub/softpaq/sp173501-174000/sp173903.exe"
        );
        assert_eq!(p.file_name, "sp173903.exe");
        assert_eq!(p.size_bytes, Some(16_665_552));
        assert_eq!(p.hashes.len(), 2);

        let audio = device(
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0215&SUBSYS_103C8586&REV_1000\4&1",
            &[
                r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0215&SUBSYS_103C8586&REV_1000",
                r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0215&SUBSYS_103C8586",
            ],
            &[r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0215"],
        );
        let a = drafts_for(&audio, &r, &fetch, "t");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].version, "6.0.10016.1".parse().ok());
        // A device HP does not list gets nothing, and a package host off the list is refused.
        assert!(
            drafts_for(
                &device(r"PCI\VEN_10EC&DEV_8168\1", &[r"PCI\VEN_10EC&DEV_8168"], &[]),
                &r,
                &fetch,
                "t"
            )
            .is_empty()
        );
        assert!(drafts_for(&wifi(), &r, &FakeFetch::new(&[]), "t").is_empty());
        assert_eq!(
            package_url("ftp.hp.com/pub/softpaq/a/sp1.exe").as_deref(),
            Some("https://ftp.hp.com/pub/softpaq/a/sp1.exe")
        );
        assert_eq!(package_url("evil.example/sp1.exe"), None);
    }

    fn source(
        fetch: FakeFetch,
        verifier: Option<FakeVerifier>,
        dir: &TempDir,
    ) -> (Arc<FakeFetch>, HpSource) {
        let fetch = Arc::new(fetch);
        let verifier: SharedVerifier =
            Arc::new(RwLock::new(verifier.map(|v| {
                Arc::new(v) as Arc<dyn dm_core::platform::PackageVerifier>
            })));
        (
            Arc::clone(&fetch),
            HpSource::with_fetch(fetch, verifier, dir.0.clone()),
        )
    }

    fn cab() -> Vec<u8> {
        build_cab(&[("8a05_64_11.0.25h2.xml", &vendor_fixture("hp", FIXTURE))])
    }

    const URL_25H2: &str = "https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.25h2.cab";
    const URL_24H2: &str = "https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.24h2.cab";
    const FALLBACK_24H2: &str =
        "https://ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/8a05/8a05_64_11.0.24h2.cab";

    #[tokio::test]
    async fn search_falls_back_on_404_and_on_a_failing_host() {
        let dir = TempDir::new("hp");
        let fetch = FakeFetch::new(&[PACKAGE_HOST])
            .reply(
                "https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.26h2.cab",
                FakeReply::NotFound,
            )
            .reply(URL_25H2, FakeReply::Body(cab()));
        let (fetch, s) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
        let sys = hp_system(Some("8A05"), 26_300, Some("26H2"));
        assert!(s.applies_to(&sys));
        let devices = vec![wifi(), device(r"ROOT\X\0", &[r"ROOT\X"], &[])];
        let b = budget();
        let mut sink = VecSink::default();
        let outcome = s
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
        assert_eq!(
            outcome.freshness.unwrap().metadata_version.as_deref(),
            Some("20261205")
        );
        let r = sink.results();
        assert_eq!((r.len(), r[0].drafts.len(), r[1].drafts.len()), (2, 1, 0));
        assert_eq!(fetch.seen().len(), 2);

        let dir = TempDir::new("hp-fallback");
        let fetch = FakeFetch::new(&[PACKAGE_HOST])
            .reply(URL_24H2, FakeReply::Fail)
            .reply(FALLBACK_24H2, FakeReply::Body(cab()));
        let (fetch, s) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
        let sys = hp_system(Some("8a05"), 26_100, Some("24H2"));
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
        assert_eq!(
            fetch.seen(),
            vec![URL_24H2.to_owned(), FALLBACK_24H2.to_owned()]
        );
    }

    #[tokio::test]
    async fn unsigned_references_fail_closed_and_unknown_platforms_are_empty() {
        let b = budget();
        let devices = vec![wifi()];
        let sys = hp_system(Some("8a05"), 26_200, Some("25H2"));
        for verifier in [
            None,
            Some(FakeVerifier::signed_by("Dell Technologies Inc.")),
            Some(FakeVerifier::invalid()),
        ] {
            let dir = TempDir::new("hp-bad");
            let fetch = FakeFetch::new(&[PACKAGE_HOST]).reply(URL_25H2, FakeReply::Body(cab()));
            let (_, s) = source(fetch, verifier, &dir);
            let mut sink = VecSink::default();
            assert!(
                s.search(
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
            assert!(sink.results().is_empty());
        }
        let dir = TempDir::new("hp-none");
        let mut fetch = FakeFetch::new(&[PACKAGE_HOST]);
        for v in ["25h2", "24h2", "23h2"] {
            fetch = fetch.reply(
                &format!("https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.{v}.cab"),
                FakeReply::NotFound,
            );
        }
        let (fetch, s) = source(fetch, Some(FakeVerifier::signed_by(SIGNER)), &dir);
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
        assert_eq!(fetch.seen().len(), 3);
        assert_eq!(sink.results()[0].coverage.state, CoverageState::Complete);
        // No platform ID: the source fails rather than guessing.
        let mut sink = VecSink::default();
        let no_board = hp_system(None, 26_200, Some("25H2"));
        assert!(
            s.search(
                SourceQuery {
                    system: &no_board,
                    devices: &devices,
                    deeper: false,
                    budget: &b
                },
                &mut sink
            )
            .await
            .is_err()
        );
        let c = cancelled_budget();
        let outcome = s
            .search(
                SourceQuery {
                    system: &sys,
                    devices: &devices,
                    deeper: false,
                    budget: &c,
                },
                &mut sink,
            )
            .await
            .unwrap();
        assert!(outcome.stopped.is_some());
    }
}
