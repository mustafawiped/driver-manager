//! `HardwareInventory` for Windows: CfgMgr32 enumeration, device properties and INF
//! signature status (ARCHITECTURE.md 8.1 to 8.4). Unprivileged.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Instant, SystemTime},
};

use dm_core::{
    device::{
        DevNodeState, Device, DeviceCategory, InboxKind, InstalledDriver, ProblemCode,
        is_third_party_inf,
    },
    error::PlatformError,
    ids::{DeviceId, redact_device_id},
    ipc::ScanOptions,
    platform::HardwareInventory,
    rank::{DriverRank, SignerScore},
    signature::{SignatureInfo, SignatureKind},
    system::SystemInfo,
    version::DriverVersion,
};
use windows::Win32::{
    Devices::Properties::{
        DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_Capabilities, DEVPKEY_Device_Class,
        DEVPKEY_Device_ClassGuid, DEVPKEY_Device_CompatibleIds, DEVPKEY_Device_DevNodeStatus,
        DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverDesc,
        DEVPKEY_Device_DriverInfPath, DEVPKEY_Device_DriverInfSection,
        DEVPKEY_Device_DriverProvider, DEVPKEY_Device_DriverRank, DEVPKEY_Device_DriverVersion,
        DEVPKEY_Device_FriendlyName, DEVPKEY_Device_GenericDriverInstalled,
        DEVPKEY_Device_HardwareIds, DEVPKEY_Device_IsPresent, DEVPKEY_Device_LocationInfo,
        DEVPKEY_Device_Manufacturer, DEVPKEY_Device_MatchingDeviceId, DEVPKEY_Device_Parent,
        DEVPKEY_Device_ProblemCode, DEVPKEY_Device_ProblemStatus,
    },
    System::SystemInformation::GetSystemWindowsDirectoryW,
};

use crate::{
    catalog,
    cfgmgr::{self, DEVPROPKEY},
    devprop::{GuidBytes, RawProperty},
    setupapi::{self, Failure, InfSignature},
    syscat::{self, SystemCatalog},
    sysinfo,
    wide::from_wide,
};

/// The root of the device tree. Not a device anyone manages; Device Manager hides it.
const ROOT_DEVICE: &str = r"HTREE\ROOT\0";

/// `DN_STARTED` in `DEVPKEY_Device_DevNodeStatus`.
const DN_STARTED: u32 = 0x0000_0008;
/// `DN_HAS_PROBLEM`: the problem code and status are valid only when this is set.
const DN_HAS_PROBLEM: u32 = 0x0000_0400;
/// `DN_NO_SHOW_IN_DM` (cfg.h): Device Manager hides the device unless "Show hidden devices" is on.
const DN_NO_SHOW_IN_DM: u32 = 0x4000_0000;
/// `CM_DEVCAP_RAWDEVICEOK` (cfgmgr32.h) in `DEVPKEY_Device_Capabilities`: the device can run
/// in raw mode, without a function driver.
const CM_DEVCAP_RAWDEVICEOK: u32 = 0x0000_0040;

/// "Windows Hardware Driver Verification": WHQL (ARCHITECTURE.md section 3).
const WHQL_EKU: &str = "1.3.6.1.4.1.311.10.3.5";
/// "Windows Hardware Driver Attested Verification": attestation signing.
const ATTESTATION_EKU: &str = "1.3.6.1.4.1.311.10.3.5.1";
/// "Windows System Component Verification": the certificate Windows signs its own
/// components with.
const WINDOWS_COMPONENT_EKU: &str = "1.3.6.1.4.1.311.10.3.6";

/// At most this many INF signature checks run at once (each takes 35 to 50 ms).
const MAX_SIGNATURE_WORKERS: usize = 8;

/// The Windows inventory. Keeps two caches across scans: setup class descriptions, and
/// INF signatures keyed by INF name and file time (verdicts that could not be determined,
/// `Unknown`, are not cached). Signature checks are single-flight: a scan that arrives while
/// another one checks INFs waits for it and then reuses its results.
#[derive(Debug, Default)]
pub struct WindowsInventory {
    class_descriptions: Mutex<HashMap<GuidBytes, Option<String>>>,
    signatures: Mutex<HashMap<String, CachedSignature>>,
    /// Held for the whole of `fill_signatures`.
    signature_fill: Mutex<()>,
}

#[derive(Debug, Clone)]
struct CachedSignature {
    modified: Option<SystemTime>,
    info: SignatureInfo,
}

impl WindowsInventory {
    pub fn new() -> Self {
        Self::default()
    }
}

impl HardwareInventory for WindowsInventory {
    fn system_info(&self) -> Result<SystemInfo, PlatformError> {
        Ok(sysinfo::read())
    }

    fn devices(&self, options: &ScanOptions) -> Result<Vec<Device>, PlatformError> {
        let started = Instant::now();
        let phantoms = options.include_not_present;
        let ids = cfgmgr::device_ids(phantoms)?;
        let mut devices = Vec::with_capacity(ids.len());
        let mut skipped = 0usize;
        for id in &ids {
            if id.eq_ignore_ascii_case(ROOT_DEVICE) {
                continue;
            }
            match self.read_device(id, phantoms) {
                Some(device) => devices.push(device),
                None => skipped += 1,
            }
        }
        let checked = self.fill_signatures(&mut devices);
        tracing::info!(
            devices = devices.len(),
            skipped,
            include_not_present = phantoms,
            inf_signatures_checked = checked,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "device scan finished"
        );
        Ok(devices)
    }
}

/// Reads properties of one device node; remembers whether the node vanished.
struct Node<'a> {
    id: &'a str,
    devinst: u32,
    gone: bool,
}

impl Node<'_> {
    fn get(&mut self, key: &DEVPROPKEY, name: &'static str) -> Option<RawProperty> {
        if self.gone {
            return None;
        }
        match cfgmgr::property(self.devinst, key) {
            Ok(value) => value,
            Err(e) if e.device_gone() => {
                self.gone = true;
                None
            }
            Err(e) => {
                tracing::warn!(
                    device_id = %redact_device_id(self.id),
                    property = name,
                    cr = e.cr,
                    "device property unreadable"
                );
                None
            }
        }
    }

    fn string(&mut self, key: &DEVPROPKEY, name: &'static str) -> Option<String> {
        self.get(key, name)?.string(name)
    }

    fn strings(&mut self, key: &DEVPROPKEY, name: &'static str) -> Vec<String> {
        self.get(key, name)
            .and_then(|p| p.string_list(name))
            .unwrap_or_default()
    }
}

impl WindowsInventory {
    fn read_device(&self, id: &str, phantoms: bool) -> Option<Device> {
        let devinst = match cfgmgr::locate(id, phantoms) {
            Ok(Some(devinst)) => devinst,
            Ok(None) => {
                tracing::info!(
                    device_id = %redact_device_id(id),
                    "device left during the scan; skipped"
                );
                return None;
            }
            Err(e) => {
                tracing::warn!(
                    device_id = %redact_device_id(id),
                    cr = e.cr,
                    "cannot locate device node; skipped"
                );
                return None;
            }
        };
        let mut node = Node {
            id,
            devinst,
            gone: false,
        };

        let name = node
            .string(&DEVPKEY_Device_FriendlyName, "FriendlyName")
            .or_else(|| node.string(&DEVPKEY_Device_DeviceDesc, "DeviceDesc"))
            .or_else(|| {
                node.string(
                    &DEVPKEY_Device_BusReportedDeviceDesc,
                    "BusReportedDeviceDesc",
                )
            })
            .or_else(|| node.string(&DEVPKEY_Device_DriverDesc, "DriverDesc"))
            .unwrap_or_else(|| id.to_owned());
        let manufacturer = node.string(&DEVPKEY_Device_Manufacturer, "Manufacturer");
        let class_name = node.string(&DEVPKEY_Device_Class, "Class");
        let class_guid = node
            .get(&DEVPKEY_Device_ClassGuid, "ClassGuid")
            .and_then(|p| p.guid("ClassGuid"));
        let hardware_ids = node.strings(&DEVPKEY_Device_HardwareIds, "HardwareIds");
        let compatible_ids = node.strings(&DEVPKEY_Device_CompatibleIds, "CompatibleIds");
        let location = node.string(&DEVPKEY_Device_LocationInfo, "LocationInfo");
        let parent = node.string(&DEVPKEY_Device_Parent, "Parent").map(DeviceId);
        let state = read_state(&mut node, phantoms);
        let driver = read_driver(&mut node, &hardware_ids, &compatible_ids);

        if node.gone || (!phantoms && !state.present) {
            // In a present-only scan a node that vanished, or that Windows now reports as
            // not present, "left during the scan" (8.1).
            tracing::info!(
                device_id = %redact_device_id(id),
                "device left during the scan; skipped"
            );
            return None;
        }

        Some(Device {
            id: DeviceId(id.to_owned()),
            name,
            manufacturer,
            category: class_name
                .as_deref()
                .map_or(DeviceCategory::Other, DeviceCategory::from_class_name),
            class_description: class_guid.and_then(|g| self.class_description(g)),
            class_guid: class_guid.map(|g| g.to_string()),
            class_name,
            hardware_ids,
            compatible_ids,
            state,
            driver,
            location,
            parent,
        })
    }

    fn class_description(&self, class: GuidBytes) -> Option<String> {
        let mut cache = self
            .class_descriptions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache
            .entry(class)
            .or_insert_with(|| setupapi::class_description(class))
            .clone()
    }

    /// Fills `driver.signature` for every device, checking each INF at most once and
    /// reusing results while the INF file is unchanged. Returns how many INFs it checked.
    ///
    /// Single-flight: `signature_fill` is held throughout, so concurrent scans do not
    /// check the same INFs in parallel; the later scan finds the earlier one's results in
    /// the cache. `Unknown` verdicts (the check could not run) are used for this scan only
    /// and checked again next time.
    fn fill_signatures(&self, devices: &mut [Device]) -> usize {
        let _single_flight = self
            .signature_fill
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let inf_dir = windows_directory().join("INF");
        let mut todo: HashMap<String, (PathBuf, Option<SystemTime>)> = HashMap::new();
        {
            let cache = self
                .signatures
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for driver in devices.iter().filter_map(|d| d.driver.as_ref()) {
                let key = driver.inf_name.to_ascii_lowercase();
                if todo.contains_key(&key) || !is_plain_inf_name(&key) {
                    continue;
                }
                let path = inf_dir.join(&driver.inf_name);
                let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                let fresh = cache.get(&key).is_some_and(|c| c.modified == modified);
                if !fresh {
                    todo.insert(key, (path, modified));
                }
            }
        }

        let checked = todo.len();
        let mut fresh: HashMap<String, SignatureInfo> = HashMap::new();
        let cache = {
            let results = verify_all(todo.into_iter().collect());
            let mut cache = self
                .signatures
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for (key, entry) in results {
                if entry.info.kind == SignatureKind::Unknown {
                    cache.remove(&key);
                } else {
                    cache.insert(key.clone(), entry.clone());
                }
                fresh.insert(key, entry.info);
            }
            cache
        };
        for driver in devices.iter_mut().filter_map(|d| d.driver.as_mut()) {
            let key = driver.inf_name.to_ascii_lowercase();
            driver.signature = fresh
                .get(&key)
                .or_else(|| cache.get(&key).map(|c| &c.info))
                .cloned();
        }
        checked
    }
}

fn read_state(node: &mut Node<'_>, phantoms: bool) -> DevNodeState {
    let present = node
        .get(&DEVPKEY_Device_IsPresent, "IsPresent")
        .and_then(|p| p.boolean("IsPresent"))
        // Without the property, a present-only scan lists only present devices.
        .unwrap_or(!phantoms);
    let status = node
        .get(&DEVPKEY_Device_DevNodeStatus, "DevNodeStatus")
        .and_then(|p| p.u32("DevNodeStatus"))
        .unwrap_or(0);
    let has_problem = status & DN_HAS_PROBLEM != 0;
    let problem = if has_problem {
        node.get(&DEVPKEY_Device_ProblemCode, "ProblemCode")
            .and_then(|p| p.u32_or_i32("ProblemCode"))
            .map(ProblemCode)
    } else {
        None
    };
    let problem_status = if has_problem {
        node.get(&DEVPKEY_Device_ProblemStatus, "ProblemStatus")
            .and_then(|p| p.status_bits("ProblemStatus"))
    } else {
        None
    };
    let capabilities = node
        .get(&DEVPKEY_Device_Capabilities, "Capabilities")
        .and_then(|p| p.u32("Capabilities"))
        .unwrap_or(0);
    DevNodeState {
        present,
        started: status & DN_STARTED != 0,
        disabled: problem.is_some_and(ProblemCode::is_disabled),
        problem,
        problem_status,
        hidden: status & DN_NO_SHOW_IN_DM != 0,
        raw_device_ok: capabilities & CM_DEVCAP_RAWDEVICEOK != 0,
    }
}

fn read_driver(
    node: &mut Node<'_>,
    hardware_ids: &[String],
    compatible_ids: &[String],
) -> Option<InstalledDriver> {
    let inf_name = node.string(&DEVPKEY_Device_DriverInfPath, "DriverInfPath")?;
    let version = node
        .string(&DEVPKEY_Device_DriverVersion, "DriverVersion")
        .and_then(|raw| match raw.parse::<DriverVersion>() {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!(
                    device_id = %redact_device_id(node.id),
                    error = %e,
                    "driver version does not parse"
                );
                None
            }
        });
    let mut driver = InstalledDriver {
        inbox: None,
        inf_section: node.string(&DEVPKEY_Device_DriverInfSection, "DriverInfSection"),
        provider: node.string(&DEVPKEY_Device_DriverProvider, "DriverProvider"),
        version,
        date: node
            .get(&DEVPKEY_Device_DriverDate, "DriverDate")
            .and_then(|p| p.filetime_date("DriverDate")),
        description: node.string(&DEVPKEY_Device_DriverDesc, "DriverDesc"),
        matching_device_id: node.string(&DEVPKEY_Device_MatchingDeviceId, "MatchingDeviceId"),
        rank: node
            .get(&DEVPKEY_Device_DriverRank, "DriverRank")
            .and_then(|p| p.u32("DriverRank"))
            .map(DriverRank),
        signature: None,
        inf_name,
    };
    // D31: Windows' own "generic driver" flag. Absent on older builds and on devices it
    // does not apply to; absent counts as not generic, and the matched ID decides.
    let generic = node
        .get(
            &DEVPKEY_Device_GenericDriverInstalled,
            "GenericDriverInstalled",
        )
        .and_then(|p| p.boolean("GenericDriverInstalled"))
        .unwrap_or(false);
    driver.inbox = InboxKind::classify(&driver, hardware_ids, compatible_ids, generic);
    Some(driver)
}

/// A bare file name such as `oem42.inf` or `hdaudio.inf`: no separators, no drive, no
/// `..`. Anything else is not looked up.
fn is_plain_inf_name(name: &str) -> bool {
    name.len() <= 255
        && name.ends_with(".inf")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        && !name.contains("..")
}

/// `%windir%` from the system, not from the environment.
pub(crate) fn windows_directory() -> PathBuf {
    let mut buf = [0u16; 260];
    // SAFETY: the slice gives the API its buffer and length.
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        tracing::warn!("GetSystemWindowsDirectoryW failed; using C:\\Windows");
        return PathBuf::from(r"C:\Windows");
    }
    PathBuf::from(from_wide(&buf[..len]))
}

/// Checks INFs on a few threads; returns cache entries keyed by lowercase INF name.
fn verify_all(
    todo: Vec<(String, (PathBuf, Option<SystemTime>))>,
) -> Vec<(String, CachedSignature)> {
    if todo.is_empty() {
        return Vec::new();
    }
    let workers = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .min(MAX_SIGNATURE_WORKERS)
        .min(todo.len());
    let queue = Mutex::new(todo.into_iter());
    let results = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some((key, (path, modified))) = next else {
                        break;
                    };
                    let info = signature_of(&path);
                    results
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((key, CachedSignature { modified, info }));
                }
            });
        }
    });
    results.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// The signature status of one installed INF, for display (ARCHITECTURE.md 8.2).
pub(crate) fn signature_of(inf: &Path) -> SignatureInfo {
    let oem = inf
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(is_third_party_inf);
    let catalog_signer = |catalog: &Option<String>| {
        catalog
            .as_deref()
            .map(Path::new)
            .filter(|p| p.is_absolute())
            .and_then(catalog::read_signer)
    };
    match setupapi::verify_inf(inf) {
        InfSignature::Verified {
            score,
            signer,
            catalog,
        } => {
            let score = SignerScore(score);
            if score == SignerScore::INBOX && !oem {
                // In-box package catalogs are large and need no detail: Windows ships them.
                return signature(SignatureKind::Inbox, signer, None);
            }
            let cert = catalog_signer(&catalog);
            let ekus = cert
                .as_ref()
                .map(|c| c.ekus.as_slice())
                .filter(|e| !e.is_empty());
            let kind = verified_kind(score, oem, ekus);
            if kind == SignatureKind::Unknown {
                tracing::warn!(inf = %inf.display(), score = format_args!("{:#x}", score.0), "unexpected signer score");
                return signature(SignatureKind::Unknown, signer, None);
            }
            if score.is_microsoft() && ekus.is_none() {
                tracing::warn!(inf = %inf.display(), "catalog EKUs unreadable; reporting the weaker Microsoft tier");
            }
            signature(kind, signer, cert)
        }
        InfSignature::Authenticode { signer, catalog } => {
            signature(SignatureKind::Untrusted, signer, catalog_signer(&catalog))
        }
        InfSignature::Failed { code } => {
            let failure = setupapi::classify_failure(code);
            match failure_verdict(failure, oem) {
                FailureVerdict::Kind(kind) => {
                    log_failure(inf, code, kind);
                    signature(kind, None, None)
                }
                FailureVerdict::LookUpSystemCatalog => system_catalog_signature(inf, code),
            }
        }
    }
}

/// Pure mapping from a successful `SetupVerifyInfFileW` call to a kind. `ekus` are the
/// catalog signer's EKUs, `None` when unreadable or absent.
///
/// The rule for origin and kind (DMW-10): `Inbox` ("ships with Windows") only for an INF
/// that is not a third-party package. A third-party package (`oemN.inf`) that Windows scores
/// as in-box gets its tier from the catalog certificate, like any other Microsoft-signed
/// package, so `inbox == false` never comes with kind `Inbox`.
fn verified_kind(score: SignerScore, oem: bool, ekus: Option<&[String]>) -> SignatureKind {
    if score == SignerScore::INBOX && !oem {
        SignatureKind::Inbox
    } else if score.is_microsoft() {
        microsoft_kind(ekus)
    } else if score == SignerScore::AUTHENTICODE {
        SignatureKind::Untrusted
    } else {
        SignatureKind::Unknown
    }
}

/// What a failed `SetupVerifyInfFileW` call means for the display (DMW-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailureVerdict {
    Kind(SignatureKind),
    /// An in-box INF whose own catalog is not installed: look its hash up in the system
    /// catalog database (DMW-02).
    LookUpSystemCatalog,
}

/// Pure mapping from a failure to a verdict. A check that ran and failed is `Unsigned` or
/// `Untrusted`; only a check that could not run is `Unknown`.
fn failure_verdict(failure: Failure, oem: bool) -> FailureVerdict {
    match failure {
        Failure::NoSignature => FailureVerdict::Kind(SignatureKind::Unsigned),
        Failure::Untrusted => FailureVerdict::Kind(SignatureKind::Untrusted),
        // A third-party package's catalog is in its driver-store folder: missing, empty or
        // corrupt, the package has no usable signature.
        Failure::CatalogUnusable if oem => FailureVerdict::Kind(SignatureKind::Unsigned),
        Failure::CatalogUnusable => FailureVerdict::LookUpSystemCatalog,
        Failure::CheckFailed => FailureVerdict::Kind(SignatureKind::Unknown),
    }
}

/// The signature of an in-box INF through the system catalog database.
fn system_catalog_signature(inf: &Path, setup_code: u32) -> SignatureInfo {
    let result = syscat::verify(inf);
    let cert = match &result {
        SystemCatalog::Verified { catalog } => catalog::read_signer(catalog),
        _ => None,
    };
    let ekus = cert
        .as_ref()
        .map(|c| c.ekus.as_slice())
        .filter(|e| !e.is_empty());
    let kind = system_catalog_kind(&result, ekus);
    match &result {
        SystemCatalog::Verified { catalog } => {
            if ekus.is_none() {
                tracing::warn!(inf = %inf.display(), catalog = %catalog.display(), "system catalog EKUs unreadable; reporting the weaker Microsoft tier");
            }
            tracing::debug!(inf = %inf.display(), catalog = %catalog.display(), kind = ?kind, "INF verified through the system catalog database");
            signature(kind, None, cert)
        }
        SystemCatalog::NotFound => {
            log_failure(inf, setup_code, kind);
            signature(kind, None, None)
        }
        SystemCatalog::Rejected { code } | SystemCatalog::Error { code } => {
            log_failure(inf, *code, kind);
            signature(kind, None, None)
        }
    }
}

/// Pure mapping from a catalog database lookup (and the found catalog's signer EKUs, when
/// readable) to a kind. The lookup verified under the driver signing policy, which accepts
/// Microsoft roots only.
fn system_catalog_kind(result: &SystemCatalog, ekus: Option<&[String]>) -> SignatureKind {
    match result {
        SystemCatalog::Verified { .. } => {
            if ekus.is_some_and(|e| e.iter().any(|x| x == WINDOWS_COMPONENT_EKU)) {
                SignatureKind::Inbox
            } else {
                microsoft_kind(ekus)
            }
        }
        // The lookup ran and no installed catalog lists the INF: Windows has no signature
        // for it.
        SystemCatalog::NotFound => SignatureKind::Unsigned,
        SystemCatalog::Rejected { code } => match setupapi::classify_failure(*code) {
            Failure::NoSignature | Failure::CatalogUnusable => SignatureKind::Unsigned,
            Failure::Untrusted => SignatureKind::Untrusted,
            Failure::CheckFailed => SignatureKind::Unknown,
        },
        SystemCatalog::Error { .. } => SignatureKind::Unknown,
    }
}

fn log_failure(inf: &Path, code: u32, kind: SignatureKind) {
    let code = format_args!("{code:#x}");
    match kind {
        SignatureKind::Unsigned => {
            tracing::info!(inf = %inf.display(), code, "INF has no usable signature")
        }
        SignatureKind::Untrusted => {
            tracing::warn!(inf = %inf.display(), code, "INF signature is broken or not trusted")
        }
        _ => tracing::warn!(inf = %inf.display(), code, "INF signature could not be checked"),
    }
}

/// Microsoft-signed tiers: the catalog certificate's EKUs tell attestation from WHQL. An
/// attestation-only certificate is `Attestation`; other readable EKUs keep Windows' own
/// classification, WHQL. Unreadable or absent EKUs (`None`; callers pass an empty list as `None`) fail to the weaker tier, `Attestation`
/// (DMW-06): the stronger claim is not made without evidence.
fn microsoft_kind(ekus: Option<&[String]>) -> SignatureKind {
    let Some(ekus) = ekus else {
        return SignatureKind::Attestation;
    };
    let has = |oid: &str| ekus.iter().any(|e| e == oid);
    if has(ATTESTATION_EKU) && !has(WHQL_EKU) {
        SignatureKind::Attestation
    } else {
        SignatureKind::Whql
    }
}

fn signature(
    kind: SignatureKind,
    signer: Option<String>,
    cert: Option<catalog::CatalogSigner>,
) -> SignatureInfo {
    let cert = cert.unwrap_or_default();
    SignatureInfo {
        kind,
        signer: cert.subject.or(signer),
        issuer: cert.issuer,
        cert_sha256: cert.sha256,
        // The timestamp is read by the Phase 4 verification pipeline (`wintrust`).
        signed_at: None,
        ekus: cert.ekus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oem_inf_names() {
        assert!(is_third_party_inf("oem42.inf"));
        assert!(is_third_party_inf("OEM7.INF"));
        assert!(!is_third_party_inf("hdaudio.inf"));
        assert!(!is_third_party_inf("oem.inf"));
        assert!(!is_third_party_inf("oemx1.inf"));
        assert!(!is_third_party_inf("oem12.pnf"));
    }

    #[test]
    fn only_plain_inf_names_are_looked_up() {
        assert!(is_plain_inf_name("oem42.inf"));
        assert!(is_plain_inf_name("c_display.inf"));
        assert!(!is_plain_inf_name(r"..\x.inf"));
        assert!(!is_plain_inf_name(r"c:\x.inf"));
        assert!(!is_plain_inf_name("a/b.inf"));
        assert!(!is_plain_inf_name("oem42.cat"));
    }

    /// Live: `machine.inf` ships with every Windows installation.
    #[test]
    fn machine_inf_verifies_as_inbox() {
        let path = windows_directory().join("INF").join("machine.inf");
        let info = signature_of(&path);
        assert_eq!(info.kind, SignatureKind::Inbox, "{info:?}");
    }

    #[test]
    fn ekus_decide_attestation() {
        let whql = vec![WHQL_EKU.to_string(), "1.3.6.1.5.5.7.3.3".to_string()];
        let attested = vec![ATTESTATION_EKU.to_string()];
        let both = vec![WHQL_EKU.to_string(), ATTESTATION_EKU.to_string()];
        assert_eq!(microsoft_kind(Some(&whql)), SignatureKind::Whql);
        assert_eq!(microsoft_kind(Some(&both)), SignatureKind::Whql);
        assert_eq!(microsoft_kind(Some(&attested)), SignatureKind::Attestation);
        // Unreadable EKUs fail to the weaker tier (DMW-06).
        assert_eq!(microsoft_kind(None), SignatureKind::Attestation);
    }

    #[test]
    fn oem_packages_scored_inbox_get_their_tier_from_the_catalog() {
        let whql = vec![WHQL_EKU.to_string()];
        let windows = vec![WINDOWS_COMPONENT_EKU.to_string()];
        let attested = vec![ATTESTATION_EKU.to_string()];
        let inbox = SignerScore::INBOX;
        assert_eq!(verified_kind(inbox, false, None), SignatureKind::Inbox);
        assert_eq!(verified_kind(inbox, true, Some(&whql)), SignatureKind::Whql);
        assert_eq!(
            verified_kind(inbox, true, Some(&windows)),
            SignatureKind::Whql
        );
        assert_eq!(
            verified_kind(inbox, true, Some(&attested)),
            SignatureKind::Attestation
        );
        assert_eq!(verified_kind(inbox, true, None), SignatureKind::Attestation);
        assert_eq!(
            verified_kind(SignerScore::WHQL, true, Some(&whql)),
            SignatureKind::Whql
        );
        assert_eq!(
            verified_kind(SignerScore::AUTHENTICODE, true, None),
            SignatureKind::Untrusted
        );
        assert_eq!(
            verified_kind(SignerScore::UNSIGNED, true, None),
            SignatureKind::Unknown
        );
    }

    #[test]
    fn failed_checks_are_unknown_only_when_the_check_could_not_run() {
        use FailureVerdict::{Kind, LookUpSystemCatalog};
        let verdict = |code, oem| failure_verdict(setupapi::classify_failure(code), oem);
        // Missing, empty or truncated catalog (CRYPT_E_FILE_ERROR).
        assert_eq!(verdict(0x8009_2003, true), Kind(SignatureKind::Unsigned));
        assert_eq!(verdict(0x8009_2003, false), LookUpSystemCatalog);
        // Broken certificate signature, both as HRESULT and as NTSTATUS.
        for oem in [true, false] {
            assert_eq!(verdict(0x8009_6004, oem), Kind(SignatureKind::Untrusted));
            assert_eq!(verdict(0xC000_A000, oem), Kind(SignatureKind::Untrusted));
            assert_eq!(verdict(0x800B_0109, oem), Kind(SignatureKind::Untrusted));
            assert_eq!(verdict(0x800B_0100, oem), Kind(SignatureKind::Unsigned));
            assert_eq!(verdict(0xE000_022F, oem), Kind(SignatureKind::Unsigned));
            // Real I/O or INF errors stay unknown.
            assert_eq!(verdict(5, oem), Kind(SignatureKind::Unknown));
            assert_eq!(verdict(0xE000_0100, oem), Kind(SignatureKind::Unknown));
        }
    }

    #[test]
    fn system_catalog_results() {
        let verified = SystemCatalog::Verified {
            catalog: PathBuf::from(r"C:\Windows\System32\CatRoot\x\y.cat"),
        };
        let windows = vec![
            WINDOWS_COMPONENT_EKU.to_string(),
            "1.3.6.1.5.5.7.3.3".to_string(),
        ];
        let whql = vec![WHQL_EKU.to_string()];
        assert_eq!(
            system_catalog_kind(&verified, Some(&windows)),
            SignatureKind::Inbox
        );
        assert_eq!(
            system_catalog_kind(&verified, Some(&whql)),
            SignatureKind::Whql
        );
        assert_eq!(
            system_catalog_kind(&verified, None),
            SignatureKind::Attestation
        );
        assert_eq!(
            system_catalog_kind(&SystemCatalog::NotFound, None),
            SignatureKind::Unsigned
        );
        assert_eq!(
            system_catalog_kind(&SystemCatalog::Rejected { code: 0x8009_6004 }, None),
            SignatureKind::Untrusted
        );
        assert_eq!(
            system_catalog_kind(&SystemCatalog::Rejected { code: 0x800B_0100 }, None),
            SignatureKind::Unsigned
        );
        assert_eq!(
            system_catalog_kind(&SystemCatalog::Error { code: 5 }, None),
            SignatureKind::Unknown
        );
    }

    /// Live: in-box INFs that name a catalog Windows does not install (seen on this PC in
    /// review DMW-02) verify through the system catalog database. INFs this PC lacks are
    /// skipped.
    #[test]
    fn inbox_infs_without_their_own_catalog_are_checked() {
        let dir = windows_directory().join("INF");
        for name in [
            "hidlamparray.inf",
            "hidcfu.inf",
            "storfwupdate.inf",
            "usbnet.inf",
            "xboxgipsynthetic.inf",
        ] {
            let path = dir.join(name);
            if !path.exists() {
                continue;
            }
            let info = signature_of(&path);
            assert_eq!(info.kind, SignatureKind::Inbox, "{name}: {info:?}");
        }
    }
}
