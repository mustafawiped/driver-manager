//! Plumbing shared by the Phase 5 vendor sources (Dell, HP, Lenovo, NVIDIA; ARCHITECTURE.md
//! 9.3 to 9.7): one metadata fetch trait with a network and a test implementation, the
//! signed-CAB check (Authenticode through `PackageVerifier`, pinned to the vendor's signer)
//! and in-memory CAB extraction with size caps, XML decoding and parsing with DTDs off,
//! device-ID helpers, and a small time-limited memo.
//!
//! Every network answer is untrusted: sizes are capped before parsing, XML is parsed with
//! `roxmltree` (no DTD, no external entities, a node limit), and a document these parsers
//! do not understand fails with `SourceError::FormatChanged`, never with a guess.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, RwLock},
    time::{Duration, Instant},
};

use async_trait::async_trait;
use dm_core::{
    device::Device,
    error::SourceError,
    ids::SourceId,
    platform::{Budget, PackageVerifier},
    search::{CoverageState, SourceCoverage, StopReason},
    signature::SignatureKind,
    source::{
        CandidateDraft, DeviceResult, FreshnessRecord, SearchOutcome, SearchSink, SourceQuery,
    },
    system::SystemInfo,
    version::DriverDate,
};
use dm_net::{AllowList, HostPurpose, NetClient, NetConfig, NetError, Request, Url};
use sha2::{Digest, Sha256};

use crate::{
    allowlist::allowlist,
    clock::{now_rfc3339, until_stopped},
};

/// Largest catalog CAB the vendor sources download. Dell's index was 0.46 MB and HP's
/// reference files 70 to 85 kB on 2026-12-14.
pub(crate) const MAX_CAB_BYTES: u64 = 32 * 1024 * 1024;
/// Largest XML file taken out of a catalog CAB. Dell's index expands to 4.5 MB (UTF-16).
pub(crate) const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;
/// Largest plain XML or JSON document (Lenovo catalogs and descriptors, NVIDIA answers).
pub(crate) const MAX_DOC_BYTES: u64 = 8 * 1024 * 1024;
/// Node limit for one XML document.
const MAX_XML_NODES: u32 = 4_000_000;

/// The Authenticode verifier the signed-CAB check uses. It is shared by the Dell and HP
/// sources and set by the composition root (`SourceRegistry::set_package_verifier`) once
/// `dm-windows` provides one. While it is empty, those sources fail closed: no catalog is
/// extracted unverified.
pub type SharedVerifier = Arc<RwLock<Option<Arc<dyn PackageVerifier>>>>;

/// A metadata answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fetched {
    Body(Vec<u8>),
    /// HTTP 404 or 410: the document does not exist (for example no HP reference file for
    /// that Windows version, or a Lenovo machine type without a catalog).
    NotFound,
}

/// Why a fetch gave no answer.
#[derive(Debug)]
pub(crate) enum FetchError {
    Stopped(StopReason),
    Source(SourceError),
}

impl From<SourceError> for FetchError {
    fn from(e: SourceError) -> Self {
        Self::Source(e)
    }
}

/// The requests a vendor source makes, behind a trait so its flow is tested on saved
/// responses without a network.
#[async_trait]
pub(crate) trait MetaFetch: Send + Sync {
    /// GET `url` for metadata, at most `max_bytes`, ending when `budget` says stop.
    async fn get(&self, url: &str, max_bytes: u64, budget: &Budget) -> Result<Fetched, FetchError>;

    /// Checks a package URL for `HostPurpose::Download` without fetching it, and returns
    /// it normalized.
    fn normalize_download_url(&self, url: &str) -> Result<String, SourceError>;
}

/// The network implementation, over an allow-list-enforcing client.
pub(crate) struct NetMetaFetch {
    client: NetClient,
    what: &'static str,
}

impl NetMetaFetch {
    pub(crate) fn new(client: NetClient, what: &'static str) -> Self {
        Self { client, what }
    }
}

/// The HTTP client of one vendor source: that source's allow-list rows only.
pub(crate) fn source_client(
    source: SourceId,
    label: &'static str,
) -> Result<NetClient, SourceError> {
    let allow = AllowList::for_source(allowlist(), source)?;
    let config = NetConfig {
        label,
        ..NetConfig::default()
    };
    Ok(NetClient::new(allow, config)?)
}

fn net_error(e: NetError, what: &'static str) -> SourceError {
    match e {
        NetError::TooLarge { url, limit } => SourceError::FormatChanged {
            context: what,
            detail: format!("the document at `{url}` exceeds {limit} bytes"),
        },
        e => e.into(),
    }
}

#[async_trait]
impl MetaFetch for NetMetaFetch {
    async fn get(&self, url: &str, max_bytes: u64, budget: &Budget) -> Result<Fetched, FetchError> {
        if let Some(reason) = budget.stop_reason(Instant::now()) {
            return Err(FetchError::Stopped(reason));
        }
        let parsed = Url::parse(url)
            .map_err(|e| SourceError::Unavailable(format!("cannot build a URL: {e}")))?;
        let request = Request::get(parsed).max_bytes(max_bytes);
        let result = self
            .client
            .send_cancellable(request, async {
                until_stopped(budget).await;
            })
            .await;
        let response = match result {
            Ok(r) => r,
            Err(NetError::Cancelled) => {
                let reason = budget
                    .stop_reason(Instant::now())
                    .unwrap_or(StopReason::Cancelled);
                return Err(FetchError::Stopped(reason));
            }
            Err(e) => return Err(FetchError::Source(net_error(e, self.what))),
        };
        match response.status() {
            200 => Ok(Fetched::Body(response.into_body())),
            404 | 410 => Ok(Fetched::NotFound),
            status => Err(FetchError::Source(SourceError::Unavailable(format!(
                "{} answered HTTP {status}",
                self.what
            )))),
        }
    }

    fn normalize_download_url(&self, url: &str) -> Result<String, SourceError> {
        let parsed = Url::parse(url).map_err(|e| SourceError::FormatChanged {
            context: self.what,
            detail: format!("package URL is not a URL: {e}"),
        })?;
        self.client
            .normalize_url(parsed, HostPurpose::Download)
            .map(|u| u.to_string())
            .map_err(SourceError::from)
    }
}

/// `SourceError::FormatChanged` with a detail.
pub(crate) fn changed(context: &'static str, detail: impl Into<String>) -> SourceError {
    SourceError::FormatChanged {
        context,
        detail: detail.into(),
    }
}

/// Checks the Authenticode signature of a downloaded catalog CAB before anything is taken
/// out of it (ARCHITECTURE.md 9.3, oem_sources.md DELL-4, HP-6): the bytes are written to a
/// new file under `scratch`, verified with `PackageVerifier::verify_file`, read back and
/// compared, so the bytes that are extracted are the bytes that were verified. The signer's
/// subject CN must equal `pin` (case-insensitive), and the signature must be valid.
///
/// Fails closed, and nothing from the CAB is used: an invalid or untrusted signature, or
/// another signer, returns `SourceError::SignatureInvalid`; no verifier returns
/// `SourceError::Unavailable`.
pub(crate) async fn verify_signed_cab(
    verifier: &SharedVerifier,
    bytes: Arc<Vec<u8>>,
    pin: &'static str,
    scratch: PathBuf,
) -> Result<(), SourceError> {
    let verifier = verifier
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or_else(|| {
            SourceError::Unavailable(format!(
                "no signature verifier is available, so the {pin} catalog cannot be checked and is not used"
            ))
        })?;
    tokio::task::spawn_blocking(move || verify_blocking(verifier.as_ref(), &bytes, pin, &scratch))
        .await
        .map_err(|e| SourceError::Unavailable(format!("the signature check failed: {e}")))?
}

fn verify_blocking(
    verifier: &dyn PackageVerifier,
    bytes: &[u8],
    pin: &str,
    scratch: &Path,
) -> Result<(), SourceError> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let io = |e: std::io::Error| SourceError::Unavailable(format!("cannot stage the catalog: {e}"));
    std::fs::create_dir_all(scratch).map_err(io)?;
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = scratch.join(format!("catalog-{}-{n}.cab", std::process::id()));
    let result = (|| {
        {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(io)?;
            file.write_all(bytes).map_err(io)?;
            file.sync_all().map_err(io)?;
        }
        let info = verifier
            .verify_file(&path)
            .map_err(|e| SourceError::SignatureInvalid {
                detail: format!("the catalog signature is not valid: {e}"),
            })?;
        let valid = !matches!(
            info.kind,
            SignatureKind::Untrusted | SignatureKind::Unsigned | SignatureKind::Unknown
        );
        let signer_ok = info
            .signer
            .as_deref()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case(pin));
        if !valid || !signer_ok {
            return Err(SourceError::SignatureInvalid {
                detail: format!(
                    "the catalog is not signed by {pin} (signer {:?}, {:?})",
                    info.signer, info.kind
                ),
            });
        }
        let again = std::fs::read(&path).map_err(io)?;
        if again != bytes {
            return Err(SourceError::Unavailable(
                "the catalog changed on disk while it was checked".into(),
            ));
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&path);
    result
}

/// Where a signed catalog comes from and what it must match.
pub(crate) struct SignedCab<'a> {
    pub url: &'a str,
    /// The signer subject CN the CAB must carry.
    pub pin: &'static str,
    /// A SHA-256 the CAB must also have (Dell's index publishes one per platform catalog).
    pub sha256: Option<&'a str>,
    pub context: &'static str,
}

/// Downloads a catalog CAB, checks its size, published hash and pinned Authenticode
/// signature, then returns the XML inside as text. `Ok(None)` when the server has no such
/// file (HTTP 404).
pub(crate) async fn fetch_signed_cab_xml(
    fetch: &dyn MetaFetch,
    verifier: &SharedVerifier,
    scratch: &Path,
    cab: SignedCab<'_>,
    budget: &Budget,
) -> Result<Option<String>, FetchError> {
    let bytes = match fetch.get(cab.url, MAX_CAB_BYTES, budget).await? {
        Fetched::Body(b) => b,
        Fetched::NotFound => return Ok(None),
    };
    if let Some(expected) = cab.sha256 {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(FetchError::Source(SourceError::Unavailable(format!(
                "{}: the catalog's SHA-256 does not match the published value",
                cab.context
            ))));
        }
    }
    let bytes = Arc::new(bytes);
    verify_signed_cab(verifier, Arc::clone(&bytes), cab.pin, scratch.to_path_buf()).await?;
    let xml = extract_cab_xml(&bytes, cab.context)?;
    Ok(Some(decode_text(&xml, cab.context)?))
}

/// The one XML file inside a catalog CAB, decompressed in memory. A CAB with exactly one
/// file gives that file; otherwise exactly one `.xml` member must exist. Its declared and
/// actual size must stay within [`MAX_XML_BYTES`].
pub(crate) fn extract_cab_xml(
    cab_bytes: &[u8],
    context: &'static str,
) -> Result<Vec<u8>, SourceError> {
    let mut cabinet = cab::Cabinet::new(Cursor::new(cab_bytes))
        .map_err(|e| changed(context, format!("not a cabinet: {e}")))?;
    let files: Vec<(String, u32)> = cabinet
        .folder_entries()
        .flat_map(|folder| folder.file_entries())
        .map(|f| (f.name().to_owned(), f.uncompressed_size()))
        .collect();
    let chosen = if let [only] = files.as_slice() {
        only.clone()
    } else {
        let xml: Vec<_> = files
            .iter()
            .filter(|(name, _)| name.to_ascii_lowercase().ends_with(".xml"))
            .collect();
        match xml.as_slice() {
            [one] => (*one).clone(),
            _ => {
                return Err(changed(
                    context,
                    format!("{} files, {} of them XML", files.len(), xml.len()),
                ));
            }
        }
    };
    if u64::from(chosen.1) > MAX_XML_BYTES {
        return Err(changed(
            context,
            format!("{} bytes inside the CAB", chosen.1),
        ));
    }
    let reader = cabinet
        .read_file(&chosen.0)
        .map_err(|e| changed(context, format!("cannot read the CAB: {e}")))?;
    let mut out = Vec::with_capacity(chosen.1 as usize);
    reader
        .take(MAX_XML_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|e| changed(context, format!("cannot decompress the CAB: {e}")))?;
    if out.len() as u64 > MAX_XML_BYTES {
        return Err(changed(context, "the XML inside the CAB is too large"));
    }
    Ok(out)
}

/// XML bytes as text: UTF-16 (LE or BE, with a byte-order mark or a leading `<\0`) or UTF-8
/// (with or without a byte-order mark). Dell's catalogs are UTF-16LE, HP's and Lenovo's
/// UTF-8 with a BOM.
pub(crate) fn decode_text(bytes: &[u8], context: &'static str) -> Result<String, SourceError> {
    let utf16 = |data: &[u8], le: bool| -> Result<String, SourceError> {
        if !data.len().is_multiple_of(2) {
            return Err(changed(context, "odd UTF-16 length"));
        }
        let units: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|_| changed(context, "invalid UTF-16"))
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => {
            String::from_utf8(rest.to_vec()).map_err(|_| changed(context, "invalid UTF-8"))
        }
        [b'<', 0, ..] => utf16(bytes, true),
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| changed(context, "invalid UTF-8")),
    }
}

/// Parses XML with DTDs refused and a node limit.
pub(crate) fn parse_xml<'a>(
    text: &'a str,
    context: &'static str,
) -> Result<roxmltree::Document<'a>, SourceError> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        ..roxmltree::ParsingOptions::default()
    };
    roxmltree::Document::parse_with_options(text, options)
        .map_err(|e| changed(context, format!("not well-formed XML: {e}")))
}

/// The first child element named `name` (local name; namespaces are ignored).
pub(crate) fn child<'a, 'i>(
    node: roxmltree::Node<'a, 'i>,
    name: &str,
) -> Option<roxmltree::Node<'a, 'i>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

/// Every child element named `name`.
pub(crate) fn children<'a, 'i: 'a>(
    node: roxmltree::Node<'a, 'i>,
    name: &'a str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    node.children()
        .filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// The trimmed text of the first child element named `name`, if not empty.
pub(crate) fn child_text(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    child(node, name)
        .and_then(|c| c.text())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// Lowercase hex.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    to_hex(Sha256::digest(bytes).as_slice())
}

/// `text` is `len` hex digits; returned lowercase.
pub(crate) fn hex_digest(text: &str, len: usize) -> Option<String> {
    let t = text.trim();
    (t.len() == len && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_ascii_lowercase())
}

/// The device's own ID string (hardware IDs first, then compatible IDs) that equals `id`,
/// ignoring case.
pub(crate) fn exact_id(device: &Device, id: &str) -> Option<String> {
    device
        .hardware_ids
        .iter()
        .chain(&device.compatible_ids)
        .find(|d| d.eq_ignore_ascii_case(id))
        .cloned()
}

/// The package file name from the last URL segment, if it is a valid display name.
pub(crate) fn file_name_of(url: &str) -> Option<String> {
    let name = url.rsplit('/').next()?.split(['?', '#']).next()?;
    dm_core::candidate::PackageRef::is_valid_file_name(name).then(|| name.to_owned())
}

/// Windows 11 (build 22000 and later).
pub(crate) fn is_windows_11(system: &SystemInfo) -> bool {
    system.os.build >= 22_000
}

/// One device's coverage record for `source`.
pub(crate) fn coverage(
    source: SourceId,
    state: CoverageState,
    results: u32,
    as_of: Option<&str>,
) -> SourceCoverage {
    SourceCoverage {
        too_many_results: false,
        source,
        state,
        results,
        queries: Vec::new(),
        checked_at: Some(now_rfc3339()),
        data_as_of: as_of.map(str::to_owned),
    }
}

/// Delivers every device of `query` in order with the drafts `drafts_for` gives it, and
/// stops (keeping what was delivered) when the budget says so. The outcome's freshness
/// carries `metadata_version` and the newest date among the drafts not screened out.
pub(crate) fn deliver(
    source: SourceId,
    query: &SourceQuery<'_>,
    sink: &mut dyn SearchSink,
    as_of: &str,
    metadata_version: Option<String>,
    mut drafts_for: impl FnMut(&Device) -> (Vec<CandidateDraft>, CoverageState),
) -> SearchOutcome {
    let mut newest: Option<DriverDate> = None;
    for device in query.devices {
        if let Some(reason) = query.budget.stop_reason(Instant::now()) {
            return SearchOutcome {
                stopped: Some(reason),
                data_as_of: Some(as_of.to_owned()),
                freshness: None,
            };
        }
        let (drafts, state) = drafts_for(device);
        for d in drafts.iter().filter(|d| d.screened_out.is_none()) {
            newest = newest.max(d.date);
        }
        let results = u32::try_from(drafts.len()).unwrap_or(u32::MAX);
        sink.device_done(DeviceResult {
            device_id: device.id.clone(),
            drafts,
            coverage: coverage(source, state, results, Some(as_of)),
        });
    }
    SearchOutcome {
        stopped: None,
        data_as_of: Some(as_of.to_owned()),
        freshness: Some(FreshnessRecord {
            source,
            checked_at: now_rfc3339(),
            metadata_version,
            newest_driver: newest,
        }),
    }
}

/// The outcome of a search the budget stopped before any device was delivered.
pub(crate) fn stopped(reason: StopReason) -> SearchOutcome {
    SearchOutcome {
        stopped: Some(reason),
        ..SearchOutcome::default()
    }
}

/// The directory where catalogs are staged for the signature check: `<data>\cache\oem`, or
/// a per-process folder under the temp directory when the app keeps no data folder.
pub(crate) fn scratch_dir(data_dir: Option<&Path>) -> PathBuf {
    match data_dir {
        Some(d) => d.join("cache").join("oem"),
        None => std::env::temp_dir().join(format!("DriverManager-oem-{}", std::process::id())),
    }
}

/// A small in-memory cache with a time to live, for parsed catalogs.
pub(crate) struct Memo<T> {
    ttl: Duration,
    entries: Mutex<HashMap<String, (Instant, Arc<T>)>>,
}

impl<T> Memo<T> {
    pub(crate) fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<Arc<T>> {
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .get(key)
            .filter(|(at, _)| at.elapsed() < self.ttl)
            .map(|(_, v)| Arc::clone(v))
    }

    pub(crate) fn put(&self, key: &str, value: Arc<T>) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, (at, _)| at.elapsed() < self.ttl);
        entries.insert(key.to_owned(), (Instant::now(), value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_decoding_handles_the_vendor_encodings() {
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("<a>é</a>".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(decode_text(&utf16, "t").unwrap(), "<a>é</a>");
        let bare16: Vec<u8> = "<a/>".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode_text(&bare16, "t").unwrap(), "<a/>");
        assert_eq!(decode_text(b"\xEF\xBB\xBF<a/>", "t").unwrap(), "<a/>");
        assert_eq!(decode_text(b"<a/>", "t").unwrap(), "<a/>");
        assert!(decode_text(&[0xFF, 0xFE, 0x3C], "t").is_err());
    }

    #[test]
    fn xml_with_a_dtd_is_refused() {
        let text = r#"<?xml version="1.0"?><!DOCTYPE a [<!ENTITY x "y">]><a>&x;</a>"#;
        assert!(parse_xml(text, "t").is_err());
        assert!(parse_xml("<a><b>1</b></a>", "t").is_ok());
    }

    #[test]
    fn hex_and_names() {
        assert_eq!(to_hex(&[0x00, 0xAB, 0x10]), "00ab10");
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hex_digest(" ABcd ", 4).as_deref(), Some("abcd"));
        assert_eq!(hex_digest("abcg", 4), None);
        assert_eq!(
            file_name_of("https://h/x/sp1.exe").as_deref(),
            Some("sp1.exe")
        );
        assert_eq!(file_name_of("https://h/x/CON.exe"), None);
    }

    #[test]
    fn cab_extraction_takes_the_one_xml_member() {
        let cab = crate::test_support::build_cab(&[("Catalog.xml", b"<a/>")]);
        assert_eq!(extract_cab_xml(&cab, "t").unwrap(), b"<a/>");
        let two = crate::test_support::build_cab(&[("a.xml", b"<a/>"), ("b.xml", b"<b/>")]);
        assert!(extract_cab_xml(&two, "t").is_err());
        let mixed = crate::test_support::build_cab(&[("a.txt", b"x"), ("b.xml", b"<b/>")]);
        assert_eq!(extract_cab_xml(&mixed, "t").unwrap(), b"<b/>");
        assert!(extract_cab_xml(b"not a cab", "t").is_err());
    }

    #[tokio::test]
    async fn signed_cab_check_pins_the_signer_and_fails_closed() {
        use crate::test_support::{FakeVerifier, TempDir};
        let dir = TempDir::new("verify");
        let bytes = Arc::new(b"MSCF fake".to_vec());
        let none: SharedVerifier = Arc::new(RwLock::new(None));
        assert!(
            verify_signed_cab(
                &none,
                Arc::clone(&bytes),
                "Dell Technologies Inc.",
                dir.0.clone()
            )
            .await
            .is_err()
        );
        let ok: SharedVerifier = Arc::new(RwLock::new(Some(Arc::new(FakeVerifier::signed_by(
            "Dell Technologies Inc.",
        )))));
        verify_signed_cab(
            &ok,
            Arc::clone(&bytes),
            "Dell Technologies Inc.",
            dir.0.clone(),
        )
        .await
        .unwrap();
        let other: SharedVerifier = Arc::new(RwLock::new(Some(Arc::new(FakeVerifier::signed_by(
            "HP Inc.",
        )))));
        assert!(
            verify_signed_cab(
                &other,
                Arc::clone(&bytes),
                "Dell Technologies Inc.",
                dir.0.clone()
            )
            .await
            .is_err()
        );
        let bad: SharedVerifier = Arc::new(RwLock::new(Some(Arc::new(FakeVerifier::invalid()))));
        assert!(
            verify_signed_cab(&bad, bytes, "Dell Technologies Inc.", dir.0.clone())
                .await
                .is_err()
        );
        // The staged copies are removed.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
