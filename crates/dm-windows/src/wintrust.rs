//! Signature checks for packages the app installs (ARCHITECTURE.md 11.2 steps 4 and 6 to
//! 9): `PackageVerifier` for Windows.
//!
//! - [`PackageVerifier::verify_file`]: Authenticode of a vendor container (EXE, MSI, CAB,
//!   CAT) with `WINTRUST_ACTION_GENERIC_VERIFY_V2`. The caller compares the signer with the
//!   source's pin; this module reports who signed and that the chain is valid.
//! - [`PackageVerifier::verify_driver_package`]: INF sanity (step 6), then every file the
//!   INF references, and the INF itself, is hashed with the catalog administrator and
//!   checked as a member of the package's own catalog with `DRIVER_ACTION_VERIFY` and
//!   `WTD_CHOICE_CATALOG` (step 8), which also verifies the catalog's signature under the
//!   driver signing policy. The catalog signer's chain must end at a pinned Microsoft
//!   root and carry the WHQL or attestation EKU (step 7). `SetupVerifyInfFileW` must agree
//!   (step 9).
//!
//! Every `WinVerifyTrust` call asks for whole-chain revocation without the root
//! (`WTD_REVOKE_WHOLECHAIN`, `WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`), never shows UI and
//! is always closed with `WTD_STATEACTION_CLOSE` (a guard does it). After a call returns 0,
//! the signer's chain is built again with `CertGetCertificateChain` and
//! `CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`, because registry policy can make
//! wintrust accept an offline revocation source; revoked, unknown and offline revocation
//! status all fail (fail closed). Revocation needs the network; offline, packages fail
//! with `Untrusted`.

use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
};

use dm_core::{
    error::{PlatformError, VerifyError},
    platform::{PackageVerification, PackageVerifier},
    signature::{SignatureInfo, SignatureKind},
};
use windows::{
    Win32::{
        Foundation::{FILETIME, HANDLE, HWND},
        Security::{
            Cryptography::{
                CERT_CHAIN_CONTEXT, CERT_CHAIN_PARA, CERT_CONTEXT, CERT_NAME_ATTR_TYPE,
                CERT_NAME_SIMPLE_DISPLAY_TYPE, CTL_USAGE, HCERTSTORE, szOID_COMMON_NAME,
                szOID_ORGANIZATION_NAME,
            },
            WinTrust::{
                DRIVER_ACTION_VERIFY, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_CATALOG_INFO,
                WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_CATALOG,
                WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, WTD_REVOKE_WHOLECHAIN,
                WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
            },
        },
    },
    core::{GUID, PCWSTR, PSTR, w},
};

#[cfg(test)]
use windows::Win32::Security::WinTrust::{
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE,
};

use crate::trustapi::{
    CertFreeCertificateChain, CertGetCertificateChain, CertGetCertificateContextProperty,
    CertGetEnhancedKeyUsage, CertGetNameStringW, CryptCATAdminAcquireContext2,
    CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminReleaseContext,
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
};
use crate::{
    infparse::{self, InfHeader},
    setupapi::{self, Failure, InfSignature},
    wide::{from_wide, path_to_wide, to_wide},
};

/// EKU of WHQL-tested drivers ("Windows Hardware Driver Verification").
pub const WHQL_EKU: &str = "1.3.6.1.4.1.311.10.3.5";
/// EKU of attestation-signed drivers ("Windows Hardware Driver Attested Verification").
pub const ATTESTATION_EKU: &str = "1.3.6.1.4.1.311.10.3.5.1";

/// SHA-256 thumbprints (lowercase hex) of the Microsoft roots that WHQL and attestation
/// catalogs chain to (ARCHITECTURE.md 11.2 step 7). Collected on 2026-12-15 from the
/// catalogs of every third-party package in this PC's driver store
/// (`tests::probe_catalog_roots`): 118 catalogs chained to the 2010 root, one older WHQL
/// catalog to the 2001 root. The 2011 root, which signs ordinary Microsoft code, was never
/// seen on a driver catalog and is not pinned.
pub const MICROSOFT_ROOTS: [&str; 2] = [
    // Microsoft Root Certificate Authority 2010.
    "df545bf919a2439c36983b54cdfc903dfa4f37d3996d8d84b4c31eec6f3c163e",
    // Microsoft Root Certificate Authority (2001).
    "885de64c340e3ea70658f01e1145f957fcda27aabeea1ab9faa9fdb0102d4077",
];

/// `CERT_SHA256_HASH_PROP_ID`.
const SHA256_HASH_PROP_ID: u32 = 107;
/// `CERT_NAME_ISSUER_FLAG`.
const NAME_ISSUER_FLAG: u32 = 1;
/// `CERT_FIND_EXT_ONLY_ENHKEY_USAGE_FLAG`.
const EXT_ONLY_ENHKEY_USAGE_FLAG: u32 = 0x2;
/// `CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`.
const CHAIN_REVOCATION_EXCLUDE_ROOT: u32 = 0x4000_0000;
/// `CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL`.
#[cfg(test)]
const CHAIN_CACHE_ONLY_URL_RETRIEVAL: u32 = 0x4;
/// `CERT_TRUST_IS_REVOKED | CERT_TRUST_REVOCATION_STATUS_UNKNOWN |
/// CERT_TRUST_IS_OFFLINE_REVOCATION`.
pub const REVOCATION_ERROR_BITS: u32 = 0x4 | 0x40 | 0x0100_0000;
/// `CERT_E_REVOCATION_FAILURE`.
const CERT_E_REVOCATION_FAILURE: u32 = 0x800B_010E;
/// `TRUST_E_NOSIGNATURE`, `CRYPT_E_NOT_FOUND`, `TRUST_E_BAD_DIGEST`: the file's hash is not
/// in the catalog (or not with this hash algorithm).
const NOT_A_MEMBER: [u32; 3] = [0x800B_0100, 0x8009_2004, 0x8009_6010];
/// `ERROR_FILE_NOT_FOUND`.
const ERROR_FILE_NOT_FOUND: u32 = 2;
/// `TRUST_E_SUBJECT_FORM_UNKNOWN`: no SIP knows the file's format.
const TRUST_E_SUBJECT_FORM_UNKNOWN: u32 = 0x800B_0003;
/// `TRUST_E_NOSIGNATURE`: the file carries no signature.
const TRUST_E_NOSIGNATURE: u32 = 0x800B_0100;
/// `ERROR_INVALID_DATA` and `ERROR_BAD_EXE_FORMAT`: the catalog code cannot hash the file.
const UNHASHABLE: [u32; 2] = [13, 193];

/// Whether `WinVerifyTrust` and the chain rebuild check revocation. Production always
/// does; tests on a machine without network turn it off so they stay offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Revocation {
    WholeChain,
    #[cfg(test)]
    Off,
}

/// `PackageVerifier` for Windows. Unprivileged; blocking; safe to share between threads.
#[derive(Debug, Clone)]
pub struct WindowsPackageVerifier {
    revocation: Revocation,
}

impl Default for WindowsPackageVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsPackageVerifier {
    pub fn new() -> Self {
        Self {
            revocation: Revocation::WholeChain,
        }
    }

    #[cfg(test)]
    fn offline() -> Self {
        Self {
            revocation: Revocation::Off,
        }
    }
}

/// What the signer's certificate and chain say, read while the trust state is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignerFacts {
    pub subject: Option<String>,
    pub organization: Option<String>,
    pub issuer: Option<String>,
    pub cert_sha256: Option<String>,
    pub ekus: Vec<String>,
    /// From the countersignature (timestamp), RFC 3339 UTC.
    pub signed_at: Option<String>,
    /// SHA-256 of the root of the rebuilt chain, lowercase hex.
    pub root_sha256: Option<String>,
    /// `TrustStatus.dwErrorStatus` of the rebuilt chain.
    pub chain_errors: u32,
}

/// Pure. Step 7: the signature tier of a catalog signer, or why it is refused.
pub fn catalog_kind(
    facts: &SignerFacts,
    revocation_checked: bool,
) -> Result<SignatureKind, String> {
    if revocation_checked && facts.chain_errors & REVOCATION_ERROR_BITS != 0 {
        return Err(format!(
            "revocation status is revoked, unknown or offline ({:#x})",
            facts.chain_errors
        ));
    }
    if facts.chain_errors != 0 && facts.chain_errors & !REVOCATION_ERROR_BITS != 0 {
        return Err(format!(
            "the certificate chain is not valid ({:#x})",
            facts.chain_errors
        ));
    }
    let pinned = facts
        .root_sha256
        .as_deref()
        .is_some_and(|root| MICROSOFT_ROOTS.contains(&root));
    if !pinned {
        return Err("the catalog does not chain to a pinned Microsoft root".into());
    }
    let has = |oid: &str| facts.ekus.iter().any(|e| e == oid);
    if has(ATTESTATION_EKU) && !has(WHQL_EKU) {
        Ok(SignatureKind::Attestation)
    } else if has(WHQL_EKU) {
        Ok(SignatureKind::Whql)
    } else {
        Err("the catalog signer has neither the WHQL nor the attestation EKU".into())
    }
}

/// Pure. FILETIME (100 ns since 1601) to RFC 3339 UTC, whole seconds.
pub fn filetime_to_rfc3339(ft: u64) -> Option<String> {
    const EPOCH_DIFF_SECS: u64 = 11_644_473_600;
    let secs = (ft / 10_000_000).checked_sub(EPOCH_DIFF_SECS)?;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    ))
}

fn platform(api: &'static str, code: u32, message: impl Into<String>) -> VerifyError {
    VerifyError::Platform(PlatformError {
        api,
        code,
        message: message.into(),
    })
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Opens a file for hashing and verification, denying writers and deleters while it is
/// open, so the bytes checked are the bytes that stay.
fn open_locked(path: &Path) -> Result<File, VerifyError> {
    OpenOptions::new()
        .read(true)
        // FILE_SHARE_READ only.
        .share_mode(0x1)
        .open(path)
        .map_err(|e| VerifyError::Platform(crate::acl::io_error("CreateFileW", &e)))
}

/// One `WinVerifyTrust` verification whose state is closed on drop.
struct TrustCall {
    action: GUID,
    data: WINTRUST_DATA,
}

impl TrustCall {
    fn new(action: GUID, choice: WINTRUST_DATA_0, union: u32, revocation: Revocation) -> Self {
        let (checks, flags) = match revocation {
            Revocation::WholeChain => (
                WTD_REVOKE_WHOLECHAIN,
                WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
            ),
            #[cfg(test)]
            Revocation::Off => (
                WTD_REVOKE_NONE,
                WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL,
            ),
        };
        let data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: checks,
            dwUnionChoice: windows::Win32::Security::WinTrust::WINTRUST_DATA_UNION_CHOICE(union),
            Anonymous: choice,
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: flags,
            ..Default::default()
        };
        Self { action, data }
    }

    /// Runs the VERIFY call. The pointers in the union must stay valid until drop.
    fn verify(&mut self) -> u32 {
        // SAFETY: `data` names its own size; its union member points to a structure the
        // caller keeps alive (with every string, handle and hash it refers to) until this
        // `TrustCall` is dropped, which runs the CLOSE call; no UI, so no window.
        (unsafe {
            WinVerifyTrust(
                HWND::default(),
                &mut self.action,
                &mut self.data as *mut WINTRUST_DATA as *mut c_void,
            )
        }) as u32
    }

    /// The signer's facts from the open state (after a VERIFY that returned 0).
    fn signer_facts(&self, revocation: Revocation) -> Option<SignerFacts> {
        // SAFETY: `hWVTStateData` is the state the VERIFY call stored; it stays valid
        // until the CLOSE call in drop.
        let prov = unsafe { WTHelperProvDataFromStateData(self.data.hWVTStateData) };
        if prov.is_null() {
            return None;
        }
        // SAFETY: `prov` is the provider data of the open state; signer 0, no
        // countersigner.
        let sgnr = unsafe { WTHelperGetProvSignerFromChain(prov, 0, false, 0) };
        if sgnr.is_null() {
            return None;
        }
        // SAFETY: both pointers point into the open state, which outlives this function.
        let (sgnr, prov) = unsafe { (&*sgnr, &*prov) };
        let leaf = first_cert(sgnr.pChainContext)?;
        let signed_at = (sgnr.csCounterSigners > 0)
            .then(|| {
                let ft = sgnr.sftVerifyAsOf;
                filetime_to_rfc3339(
                    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime),
                )
            })
            .flatten();
        let store = (prov.chStores > 0 && !prov.pahStores.is_null())
            // SAFETY: `pahStores` points to `chStores` (> 0) store handles.
            .then(|| unsafe { *prov.pahStores });
        let (root_sha256, chain_errors) =
            rebuild_chain(leaf, &sgnr.sftVerifyAsOf, store, revocation);
        Some(SignerFacts {
            subject: cert_attr(leaf, szOID_COMMON_NAME, 0),
            organization: cert_attr(leaf, szOID_ORGANIZATION_NAME, 0),
            issuer: cert_name(leaf, NAME_ISSUER_FLAG),
            cert_sha256: cert_sha256(leaf),
            ekus: cert_ekus(leaf),
            signed_at,
            root_sha256,
            chain_errors,
        })
    }
}

impl Drop for TrustCall {
    fn drop(&mut self) {
        self.data.dwStateAction = WTD_STATEACTION_CLOSE;
        // SAFETY: the same structure with WTD_STATEACTION_CLOSE releases the state of the
        // VERIFY call; required after every VERIFY, whatever it returned, and harmless if
        // the state is empty.
        let _ = unsafe {
            WinVerifyTrust(
                HWND::default(),
                &mut self.action,
                &mut self.data as *mut WINTRUST_DATA as *mut c_void,
            )
        };
    }
}

/// The leaf certificate of chain 0 of `chain`.
fn first_cert(chain: *const CERT_CHAIN_CONTEXT) -> Option<*const CERT_CONTEXT> {
    chain_cert(chain, false)
}

/// The leaf (`root == false`) or root certificate of the first simple chain.
fn chain_cert(chain: *const CERT_CHAIN_CONTEXT, root: bool) -> Option<*const CERT_CONTEXT> {
    if chain.is_null() {
        return None;
    }
    // SAFETY: `chain` is a live chain context; its arrays hold the stated counts of
    // non-null pointers, as CryptoAPI documents.
    unsafe {
        let chain = &*chain;
        if chain.cChain == 0 || chain.rgpChain.is_null() {
            return None;
        }
        let simple = &**chain.rgpChain;
        if simple.cElement == 0 || simple.rgpElement.is_null() {
            return None;
        }
        let index = if root {
            simple.cElement as usize - 1
        } else {
            0
        };
        let element = &**simple.rgpElement.add(index);
        (!element.pCertContext.is_null()).then_some(element.pCertContext)
    }
}

/// Frees a chain context on drop.
struct Chain(*mut CERT_CHAIN_CONTEXT);

impl Drop for Chain {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a chain context from CertGetCertificateChain, freed once.
            unsafe { CertFreeCertificateChain(self.0) };
        }
    }
}

/// Builds `leaf`'s chain again (at `when`, with `store` for intermediates) and returns
/// the root's SHA-256 and the chain's error status.
fn rebuild_chain(
    leaf: *const CERT_CONTEXT,
    when: &FILETIME,
    store: Option<HCERTSTORE>,
    revocation: Revocation,
) -> (Option<String>, u32) {
    let para = CERT_CHAIN_PARA {
        cbSize: size_of::<CERT_CHAIN_PARA>() as u32,
        ..Default::default()
    };
    let flags = match revocation {
        Revocation::WholeChain => CHAIN_REVOCATION_EXCLUDE_ROOT,
        #[cfg(test)]
        Revocation::Off => CHAIN_CACHE_ONLY_URL_RETRIEVAL,
    };
    let mut chain: *mut CERT_CHAIN_CONTEXT = std::ptr::null_mut();
    // SAFETY: `leaf` is a live certificate from the open trust state; `when` and `para`
    // outlive the call; `store` is a store of that state or none; `chain` is a valid out
    // pointer, freed by the guard.
    let built = unsafe {
        CertGetCertificateChain(
            None,
            leaf,
            Some(when),
            store,
            &para,
            flags,
            None,
            &mut chain,
        )
    };
    let chain = Chain(chain);
    if built.is_err() || chain.0.is_null() {
        return (None, u32::MAX);
    }
    // SAFETY: `chain.0` is a live chain context.
    let errors = unsafe { (*chain.0).TrustStatus.dwErrorStatus };
    let root = chain_cert(chain.0, true).and_then(cert_sha256);
    (root, errors)
}

fn cert_name(cert: *const CERT_CONTEXT, flags: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: `cert` is a live context; the slice gives the API its buffer and length.
    let len = unsafe {
        CertGetNameStringW(
            cert,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            flags,
            None,
            Some(&mut buf),
        )
    };
    (len > 1)
        .then(|| from_wide(&buf))
        .filter(|s| !s.trim().is_empty())
}

fn cert_attr(cert: *const CERT_CONTEXT, oid: windows::core::PCSTR, flags: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: `cert` is a live context; `oid` is a static NUL-terminated OID string that
    // CERT_NAME_ATTR_TYPE takes as its parameter; the slice gives the buffer and length.
    let len = unsafe {
        CertGetNameStringW(
            cert,
            CERT_NAME_ATTR_TYPE,
            flags,
            Some(oid.0 as *const c_void),
            Some(&mut buf),
        )
    };
    (len > 1)
        .then(|| from_wide(&buf))
        .filter(|s| !s.trim().is_empty())
}

fn cert_sha256(cert: *const CERT_CONTEXT) -> Option<String> {
    let mut hash = [0u8; 32];
    let mut size = hash.len() as u32;
    // SAFETY: `cert` is a live context; `hash` has `size` writable bytes.
    let ok = unsafe {
        CertGetCertificateContextProperty(
            cert,
            SHA256_HASH_PROP_ID,
            Some(hash.as_mut_ptr().cast()),
            &mut size,
        )
    };
    (ok.is_ok() && size == 32).then(|| hash.iter().map(|b| format!("{b:02x}")).collect())
}

fn cert_ekus(cert: *const CERT_CONTEXT) -> Vec<String> {
    let mut size = 0u32;
    // SAFETY: size query: no buffer; `size` is a valid out pointer.
    if unsafe { CertGetEnhancedKeyUsage(cert, EXT_ONLY_ENHKEY_USAGE_FLAG, None, &mut size) }
        .is_err()
    {
        return Vec::new();
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
    let capacity = buf.len() * 8;
    let mut size = u32::try_from(capacity).unwrap_or(u32::MAX);
    let usage = buf.as_mut_ptr() as *mut CTL_USAGE;
    // SAFETY: `buf` has `capacity` writable, 8-byte aligned bytes; `size` says so.
    if unsafe { CertGetEnhancedKeyUsage(cert, EXT_ONLY_ENHKEY_USAGE_FLAG, Some(usage), &mut size) }
        .is_err()
        || (size as usize) < size_of::<CTL_USAGE>()
        || size as usize > capacity
    {
        return Vec::new();
    }
    // SAFETY: the API wrote a CTL_USAGE at the start of `buf`; its identifier array and
    // strings lie inside `buf`, which is alive and unchanged while they are read.
    let usage = unsafe { &*usage };
    if usage.rgpszUsageIdentifier.is_null() || usage.cUsageIdentifier == 0 {
        return Vec::new();
    }
    // SAFETY: as above: `cUsageIdentifier` string pointers inside `buf`.
    let ids: &[PSTR] = unsafe {
        std::slice::from_raw_parts(usage.rgpszUsageIdentifier, usage.cUsageIdentifier as usize)
    };
    ids.iter()
        .filter(|p| !p.is_null())
        // SAFETY: each entry is a NUL-terminated ASCII OID inside `buf`.
        .filter_map(|p| unsafe { p.to_string() }.ok())
        .collect()
}

/// Releases a catalog administrator context on drop.
struct CatAdmin(isize);

impl CatAdmin {
    fn acquire(algorithm: PCWSTR) -> Result<Self, VerifyError> {
        let mut admin = 0isize;
        let subsystem: GUID = DRIVER_ACTION_VERIFY;
        // SAFETY: `admin` is a valid out pointer; `subsystem` outlives the call;
        // `algorithm` is a static NUL-terminated name; no strong-sign policy.
        unsafe {
            CryptCATAdminAcquireContext2(&mut admin, Some(&subsystem), algorithm, None, None)
        }
        .map_err(|e| {
            VerifyError::Platform(crate::drvlist::platform_error(
                "CryptCATAdminAcquireContext2",
                &e,
            ))
        })?;
        Ok(Self(admin))
    }

    fn hash(&self, file: &File) -> Result<Vec<u8>, VerifyError> {
        let mut hash = [0u8; 64];
        let mut len = hash.len() as u32;
        // SAFETY: the context is open; the file handle is open and outlives the call;
        // `hash` has `len` writable bytes.
        unsafe {
            CryptCATAdminCalcHashFromFileHandle2(
                self.0,
                HANDLE(file.as_raw_handle()),
                &mut len,
                Some(hash.as_mut_ptr()),
                None,
            )
        }
        .map_err(|e| {
            VerifyError::Platform(crate::drvlist::platform_error(
                "CryptCATAdminCalcHashFromFileHandle2",
                &e,
            ))
        })?;
        Ok(hash[..(len as usize).min(hash.len())].to_vec())
    }
}

impl Drop for CatAdmin {
    fn drop(&mut self) {
        // SAFETY: a context from CryptCATAdminAcquireContext2, released once, after every
        // trust call that used it was closed.
        let _ = unsafe { CryptCATAdminReleaseContext(self.0, 0) };
    }
}

/// How one membership check ended.
enum Membership {
    Member(Option<SignerFacts>),
    NotMember,
    Failed(u32),
}

impl WindowsPackageVerifier {
    /// Step 8 for one file: hash it with `algorithm` and check it against `catalog`.
    fn member(
        &self,
        algorithm: PCWSTR,
        file: &Path,
        catalog: &Path,
        want_facts: bool,
    ) -> Result<Membership, VerifyError> {
        let admin = CatAdmin::acquire(algorithm)?;
        let handle = open_locked(file)?;
        let hash = match admin.hash(&handle) {
            // A file the catalog code cannot hash (a PE image with a broken layout, for
            // example) is not the file the catalog lists.
            Err(VerifyError::Platform(e)) if UNHASHABLE.contains(&e.code) => {
                return Ok(Membership::NotMember);
            }
            other => other?,
        };
        let tag = to_wide(&hash.iter().map(|b| format!("{b:02X}")).collect::<String>());
        let catalog_w = path_to_wide(catalog);
        let member_w = path_to_wide(file);
        let mut info = WINTRUST_CATALOG_INFO {
            cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
            pcwszCatalogFilePath: PCWSTR(catalog_w.as_ptr()),
            pcwszMemberTag: PCWSTR(tag.as_ptr()),
            pcwszMemberFilePath: PCWSTR(member_w.as_ptr()),
            hMemberFile: HANDLE(handle.as_raw_handle()),
            pbCalculatedFileHash: hash.as_ptr() as *mut u8,
            cbCalculatedFileHash: hash.len() as u32,
            hCatAdmin: admin.0,
            ..Default::default()
        };
        let mut call = TrustCall::new(
            DRIVER_ACTION_VERIFY,
            WINTRUST_DATA_0 {
                pCatalog: &mut info,
            },
            WTD_CHOICE_CATALOG.0,
            self.revocation,
        );
        let status = call.verify();
        let result = if status == 0 {
            Membership::Member(if want_facts {
                call.signer_facts(self.revocation)
            } else {
                None
            })
        } else if NOT_A_MEMBER.contains(&status) {
            Membership::NotMember
        } else {
            Membership::Failed(status)
        };
        // Close the trust state before the strings, hash, handle and context it uses.
        drop(call);
        drop(handle);
        drop(admin);
        Ok(result)
    }

    /// Step 8 for one file, SHA-256 first, then SHA-1 for older catalogs.
    fn check_member(
        &self,
        file: &Path,
        catalog: &Path,
        want_facts: bool,
    ) -> Result<Option<SignerFacts>, VerifyError> {
        if !file.is_file() {
            return Err(VerifyError::NotInCatalog {
                file: display_name(file),
                catalog: format!("{} (the file is missing)", display_name(catalog)),
            });
        }
        let mut last = Membership::NotMember;
        for algorithm in [w!("SHA256"), w!("SHA1")] {
            match self.member(algorithm, file, catalog, want_facts)? {
                Membership::Member(facts) => return Ok(facts),
                other => last = other,
            }
        }
        Err(match last {
            Membership::NotMember | Membership::Member(_) => VerifyError::NotInCatalog {
                file: display_name(file),
                catalog: display_name(catalog),
            },
            Membership::Failed(code) => trust_failure(file, code, None),
        })
    }
}

/// Maps a failed trust check to the error the pipeline shows. Revocation that could not be
/// checked is `Untrusted` (fail closed).
/// What `verify_file` returns for a file without any signature.
fn unsigned() -> SignatureInfo {
    SignatureInfo {
        kind: SignatureKind::Unsigned,
        signer: None,
        issuer: None,
        cert_sha256: None,
        signed_at: None,
        ekus: Vec::new(),
    }
}

fn trust_failure(file: &Path, code: u32, signer: Option<String>) -> VerifyError {
    let file = display_name(file);
    let signer = signer.unwrap_or_else(|| format!("rejected with {code:#010x}"));
    match setupapi::classify_failure(code) {
        _ if code == TRUST_E_SUBJECT_FORM_UNKNOWN => VerifyError::SignatureInvalid {
            file,
            detail: "the file is not a format that can carry a signature".into(),
        },
        _ if code == CERT_E_REVOCATION_FAILURE => VerifyError::Untrusted {
            file,
            signer: format!("revocation could not be checked ({code:#010x}); is the PC offline?"),
        },
        Failure::Untrusted => VerifyError::Untrusted { file, signer },
        Failure::NoSignature => VerifyError::SignatureInvalid {
            file,
            detail: "the file is not signed".into(),
        },
        Failure::CatalogUnusable => VerifyError::SignatureInvalid {
            file,
            detail: format!("the signature or catalog does not decode ({code:#010x})"),
        },
        Failure::CheckFailed => platform("WinVerifyTrust", code, format!("cannot check {file}")),
    }
}

impl PackageVerifier for WindowsPackageVerifier {
    fn verify_file(&self, path: &Path) -> Result<SignatureInfo, VerifyError> {
        crate::trustapi::load()?;
        let handle = open_locked(path)?;
        let path_w = path_to_wide(path);
        let mut info = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(path_w.as_ptr()),
            hFile: HANDLE(handle.as_raw_handle()),
            pgKnownSubject: std::ptr::null_mut(),
        };
        let mut call = TrustCall::new(
            WINTRUST_ACTION_GENERIC_VERIFY_V2,
            WINTRUST_DATA_0 { pFile: &mut info },
            WTD_CHOICE_FILE.0,
            self.revocation,
        );
        let status = call.verify();
        let facts = (status == 0)
            .then(|| call.signer_facts(self.revocation))
            .flatten();
        drop(call);
        drop(handle);
        if status == TRUST_E_NOSIGNATURE || status == TRUST_E_SUBJECT_FORM_UNKNOWN {
            // No signature at all (an unsigned CAB, or a format that cannot carry one):
            // a fact about the file, not a failure. The caller decides what an unsigned
            // container means; a present but bad or untrusted signature stays an error.
            return Ok(unsigned());
        }
        if status != 0 {
            return Err(trust_failure(path, status, None));
        }
        let Some(facts) = facts else {
            return Err(platform(
                "WTHelperProvDataFromStateData",
                0,
                "the signer could not be read",
            ));
        };
        if self.revocation == Revocation::WholeChain
            && facts.chain_errors & REVOCATION_ERROR_BITS != 0
        {
            return Err(VerifyError::Untrusted {
                file: display_name(path),
                signer: format!(
                    "revocation status is revoked, unknown or offline ({:#x})",
                    facts.chain_errors
                ),
            });
        }
        Ok(SignatureInfo {
            kind: SignatureKind::TrustedPublisher,
            signer: facts.subject,
            issuer: facts.issuer,
            cert_sha256: facts.cert_sha256,
            signed_at: facts.signed_at,
            ekus: facts.ekus,
        })
    }

    fn verify_driver_package(
        &self,
        inf_path: &Path,
        allow_attestation: bool,
    ) -> Result<PackageVerification, VerifyError> {
        let checked = self.check_package(inf_path, allow_attestation)?;
        Ok(checked.verification)
    }
}

/// A verified package with the INF header the helper also needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedPackage {
    pub verification: PackageVerification,
    pub header: InfHeader,
    pub signer: SignerFacts,
}

impl WindowsPackageVerifier {
    /// Steps 6 to 9 for the package of `inf_path`, returning the INF header as well (the
    /// helper compares `DriverVer` with the order).
    pub fn check_package(
        &self,
        inf_path: &Path,
        allow_attestation: bool,
    ) -> Result<CheckedPackage, VerifyError> {
        crate::trustapi::load()?;
        if !inf_path.is_absolute() {
            return Err(VerifyError::Malformed(
                "the INF path is not absolute".into(),
            ));
        }
        let dir = inf_path
            .parent()
            .ok_or_else(|| VerifyError::Malformed("the INF has no directory".into()))?;
        let header = infparse::read_inf_header(inf_path)?;
        let catalog = dir.join(&header.catalog);
        if !catalog.is_file() {
            return Err(VerifyError::NotInCatalog {
                file: display_name(inf_path),
                catalog: format!("{} (missing)", header.catalog),
            });
        }
        let files = infparse::referenced_files(inf_path)?;

        // Step 8 for the INF, which also verifies the catalog's own signature; step 7
        // on the signer read from that call.
        let signer = self
            .check_member(inf_path, &catalog, true)?
            .ok_or_else(|| {
                platform(
                    "WTHelperGetProvSignerFromChain",
                    0,
                    "the catalog signer could not be read",
                )
            })?;
        let kind =
            catalog_kind(&signer, self.revocation == Revocation::WholeChain).map_err(|reason| {
                VerifyError::Untrusted {
                    file: header.catalog.clone(),
                    signer: format!(
                        "{}: {reason}",
                        signer.subject.as_deref().unwrap_or("unknown signer")
                    ),
                }
            })?;
        if !kind.acceptable_for_inf(allow_attestation) {
            return Err(VerifyError::Untrusted {
                file: header.catalog.clone(),
                signer: "attestation-signed packages are not allowed by policy".into(),
            });
        }

        // Step 8 for every referenced file: the catalog signer must be the same one.
        for rel in &files {
            let path = dir.join(rel);
            let facts = self.check_member(&path, &catalog, true)?;
            if facts.as_ref().and_then(|f| f.cert_sha256.as_ref()) != signer.cert_sha256.as_ref() {
                return Err(VerifyError::Untrusted {
                    file: rel.display().to_string(),
                    signer: "signed by a different certificate than the INF".into(),
                });
            }
        }

        // Step 9: Windows' own INF signature check must agree.
        match setupapi::verify_inf(inf_path) {
            InfSignature::Verified { .. } => {}
            InfSignature::Authenticode { signer, .. } => {
                return Err(VerifyError::Untrusted {
                    file: display_name(inf_path),
                    signer: signer.unwrap_or_else(|| "Authenticode only".into()),
                });
            }
            InfSignature::Failed { code } if code == ERROR_FILE_NOT_FOUND => {
                return Err(platform("SetupVerifyInfFileW", code, "the INF disappeared"));
            }
            InfSignature::Failed { code } => return Err(trust_failure(inf_path, code, None)),
        }

        Ok(CheckedPackage {
            verification: PackageVerification {
                inf_path: inf_path.to_path_buf(),
                catalog_path: catalog,
                catalog_signature: SignatureInfo {
                    kind,
                    signer: signer.subject.clone(),
                    issuer: signer.issuer.clone(),
                    cert_sha256: signer.cert_sha256.clone(),
                    signed_at: signer.signed_at.clone(),
                    ekus: signer.ekus.clone(),
                },
                files,
            },
            header,
            signer,
        })
    }
}

/// The catalog path a package INF names, or `None` (for logs and tests).
pub fn package_catalog(inf_path: &Path) -> Option<PathBuf> {
    let header = infparse::read_inf_header(inf_path).ok()?;
    Some(inf_path.parent()?.join(header.catalog))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(ekus: &[&str], root: &str, errors: u32) -> SignerFacts {
        SignerFacts {
            ekus: ekus.iter().map(|s| (*s).to_owned()).collect(),
            root_sha256: Some(root.into()),
            chain_errors: errors,
            ..Default::default()
        }
    }

    #[test]
    fn catalog_tiers_need_a_pinned_root_and_an_eku() {
        let root = MICROSOFT_ROOTS[0];
        assert_eq!(
            catalog_kind(&facts(&[WHQL_EKU], root, 0), true),
            Ok(SignatureKind::Whql)
        );
        assert_eq!(
            catalog_kind(&facts(&[WHQL_EKU, ATTESTATION_EKU], root, 0), true),
            Ok(SignatureKind::Whql)
        );
        assert_eq!(
            catalog_kind(&facts(&[ATTESTATION_EKU], root, 0), true),
            Ok(SignatureKind::Attestation)
        );
        assert!(catalog_kind(&facts(&["1.3.6.1.5.5.7.3.3"], root, 0), true).is_err());
        assert!(catalog_kind(&facts(&[WHQL_EKU], &"0".repeat(64), 0), true).is_err());
        // Revoked, unknown and offline revocation status fail when revocation was asked
        // for; any other chain error always fails.
        for bit in [0x4, 0x40, 0x0100_0000] {
            assert!(catalog_kind(&facts(&[WHQL_EKU], root, bit), true).is_err());
        }
        assert!(catalog_kind(&facts(&[WHQL_EKU], root, 0x1), true).is_err());
        assert!(catalog_kind(&facts(&[WHQL_EKU], root, 0x40), false).is_ok());
        assert!(SignatureKind::Attestation.acceptable_for_inf(true));
        assert!(!SignatureKind::Attestation.acceptable_for_inf(false));
    }

    #[test]
    fn filetimes_format_as_rfc3339() {
        // 2024-03-01T12:34:56Z.
        let unix = 1_709_296_496u64;
        let ft = (unix + 11_644_473_600) * 10_000_000;
        assert_eq!(
            filetime_to_rfc3339(ft).as_deref(),
            Some("2024-03-01T12:34:56Z")
        );
        assert_eq!(
            filetime_to_rfc3339(116_444_736_000_000_000).as_deref(),
            Some("1970-01-01T00:00:00Z")
        );
        assert_eq!(filetime_to_rfc3339(0), None);
    }

    /// Third-party packages in this PC's driver store, newest first.
    fn store_packages() -> Vec<PathBuf> {
        let windir = crate::known::windows_directory().expect("windir");
        let repo = windir.join(r"System32\DriverStore\FileRepository");
        let mut out = Vec::new();
        for entry in std::fs::read_dir(repo).into_iter().flatten().flatten() {
            let dir = entry.path();
            for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = f.path();
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("inf")) {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Live, read-only, offline (revocation off): an Authenticode-signed system binary.
    #[test]
    fn a_signed_system_binary_verifies() {
        let windir = crate::known::windows_directory().expect("windir");
        // explorer.exe is embedded-signed by Microsoft.
        let info = WindowsPackageVerifier::offline()
            .verify_file(&windir.join("explorer.exe"))
            .expect("explorer.exe");
        assert_eq!(info.kind, SignatureKind::TrustedPublisher);
        assert!(info.signer.is_some_and(|s| s.contains("Microsoft")));
        // A file without a signature is a fact, not an error (an unsigned Catalog CAB).
        let temp = std::env::temp_dir().join(format!("dm-unsigned-{}.exe", std::process::id()));
        std::fs::write(&temp, b"MZ not really").expect("write");
        let info = WindowsPackageVerifier::offline().verify_file(&temp);
        let _ = std::fs::remove_file(&temp);
        assert_eq!(
            info.expect("an unsigned file is Ok").kind,
            SignatureKind::Unsigned
        );
    }

    /// Live, harmless (temp files only): an unsigned CAB built with System32\makecab.exe
    /// comes back `Unsigned`; a signed binary with one changed byte is an error.
    #[test]
    fn unsigned_cabs_are_unsigned_and_broken_signatures_fail() {
        let dir = std::env::temp_dir().join(format!("dm-cab-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).expect("dir");
        let payload = dir.join("payload.txt");
        std::fs::write(&payload, b"driver manager test payload").expect("payload");
        let cab = dir.join("test.cab");
        let makecab = crate::known::system_directory()
            .expect("system32")
            .join("makecab.exe");
        let status = std::process::Command::new(makecab)
            .arg(&payload)
            .arg(&cab)
            .output()
            .expect("makecab");
        assert!(status.status.success() && cab.is_file(), "makecab failed");
        let info = WindowsPackageVerifier::offline()
            .verify_file(&cab)
            .expect("unsigned CAB is Ok");
        assert_eq!(info.kind, SignatureKind::Unsigned);
        assert_eq!(info.signer, None);

        let windir = crate::known::windows_directory().expect("windir");
        let mut bytes = std::fs::read(windir.join("explorer.exe")).expect("explorer");
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        let broken = dir.join("broken.exe");
        std::fs::write(&broken, &bytes).expect("broken");
        let err = WindowsPackageVerifier::offline()
            .verify_file(&broken)
            .unwrap_err();
        assert!(
            matches!(
                err,
                VerifyError::Untrusted { .. } | VerifyError::SignatureInvalid { .. }
            ),
            "{err:?}"
        );
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// Live, read-only, offline: driver store packages that are WHQL or attestation
    /// signed verify as whole packages; at least one must exist on a real PC.
    #[test]
    fn driver_store_packages_verify() {
        let verifier = WindowsPackageVerifier::offline();
        let mut verified = 0;
        for inf in store_packages() {
            if let Ok(checked) = verifier.check_package(&inf, true) {
                assert!(checked.verification.catalog_path.is_file());
                for rel in &checked.verification.files {
                    assert!(inf.parent().expect("dir").join(rel).is_file());
                }
                verified += 1;
                if verified >= 5 {
                    break;
                }
            }
        }
        assert!(verified > 0, "no driver store package verified");
    }

    /// Live, read-only: a copy of a verified package with one byte changed in a
    /// referenced file fails membership.
    #[test]
    fn a_tampered_file_is_not_a_member() {
        let verifier = WindowsPackageVerifier::offline();
        let Some(checked) = store_packages()
            .into_iter()
            .filter_map(|inf| verifier.check_package(&inf, true).ok())
            .find(|c| !c.verification.files.is_empty())
        else {
            return;
        };
        let src = checked
            .verification
            .inf_path
            .parent()
            .expect("dir")
            .to_path_buf();
        let dst = std::env::temp_dir().join(format!("dm-tamper-{}", uuid::Uuid::new_v4()));
        let copy = |rel: &Path| {
            let to = dst.join(rel);
            std::fs::create_dir_all(to.parent().expect("parent")).expect("mkdir");
            std::fs::copy(src.join(rel), &to).expect("copy");
        };
        let inf_name = PathBuf::from(checked.verification.inf_path.file_name().expect("name"));
        copy(&inf_name);
        copy(Path::new(
            checked.verification.catalog_path.file_name().expect("cat"),
        ));
        for rel in &checked.verification.files {
            copy(rel);
        }
        // The untouched copy verifies (the check does not depend on the driver store).
        assert!(verifier.check_package(&dst.join(&inf_name), true).is_ok());
        let victim = dst.join(&checked.verification.files[0]);
        let mut bytes = std::fs::read(&victim).expect("read");
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xFF;
        std::fs::write(&victim, bytes).expect("write");
        let err = verifier
            .check_package(&dst.join(&inf_name), true)
            .unwrap_err();
        let _ = std::fs::remove_dir_all(&dst);
        assert!(matches!(err, VerifyError::NotInCatalog { .. }), "{err:?}");
    }

    /// Probe, run by hand: prints the root thumbprint of every third-party catalog in
    /// the driver store, which is how [`MICROSOFT_ROOTS`] was collected.
    #[test]
    #[ignore = "probe: prints the roots of driver store catalogs"]
    fn probe_catalog_roots() {
        let verifier = WindowsPackageVerifier::offline();
        let mut seen = std::collections::BTreeMap::new();
        for inf in store_packages() {
            let Some(catalog) = package_catalog(&inf) else {
                continue;
            };
            if let Ok(Some(facts)) = verifier.check_member(&inf, &catalog, true) {
                *seen
                    .entry((facts.root_sha256.clone(), facts.ekus.join(" ")))
                    .or_insert(0) += 1;
            }
        }
        for ((root, ekus), n) in seen {
            println!("{n:4} {root:?} {ekus}");
        }
    }
}
