//! Reads the signer certificate of a catalog file (.cat), for display.
//!
//! `SetupVerifyInfFileW` (or, for in-box INFs whose own catalog is not installed, the
//! `syscat` lookup) already verified the INF against this catalog; this module only
//! reads who signed it: subject, issuer, SHA-256 thumbprint and the enhanced key usages
//! that tell WHQL (`1.3.6.1.4.1.311.10.3.5`) from attestation signing
//! (`1.3.6.1.4.1.311.10.3.5.1`). It verifies nothing itself; the Phase 4 verification
//! pipeline (`wintrust`) does that for packages the app installs.

use std::{ffi::c_void, path::Path};

use windows::{
    Win32::Security::Cryptography::{
        CERT_CONTEXT, CERT_INFO, CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_OPEN_STORE_FLAGS,
        CERT_QUERY_ENCODING_TYPE, CERT_STORE_PROV_MSG, CTL_USAGE, CertCloseStore,
        CertFreeCertificateContext, CertGetCertificateContextProperty, CertGetEnhancedKeyUsage,
        CertGetNameStringW, CertGetSubjectCertificateFromStore, CertOpenStore, CryptMsgClose,
        CryptMsgGetParam, CryptMsgOpenToDecode, CryptMsgUpdate, HCERTSTORE, PKCS_7_ASN_ENCODING,
        X509_ASN_ENCODING,
    },
    core::PSTR,
};

use crate::wide::from_wide;

/// Catalogs larger than this are not read (in-box package catalogs can be tens of MiB; the
/// in-box INFs Windows scores as in-box need no signer details and are never read; only the
/// `syscat` fallback reads a system catalog).
const MAX_CATALOG_BYTES: u64 = 64 << 20;

/// `CMSG_SIGNER_CERT_INFO_PARAM`.
const SIGNER_CERT_INFO_PARAM: u32 = 7;
/// `CERT_NAME_ISSUER_FLAG`.
const NAME_ISSUER_FLAG: u32 = 1;
/// `CERT_SHA256_HASH_PROP_ID`.
const SHA256_HASH_PROP_ID: u32 = 107;
/// `CERT_FIND_EXT_ONLY_ENHKEY_USAGE_FLAG`: the EKU extension of the certificate itself.
const EXT_ONLY_ENHKEY_USAGE_FLAG: u32 = 0x2;

/// The certificate that signed a catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CatalogSigner {
    pub subject: Option<String>,
    pub issuer: Option<String>,
    /// Lowercase hex.
    pub sha256: Option<String>,
    pub ekus: Vec<String>,
}

/// Reads the first signer's certificate from `catalog`. `None` when the file cannot be
/// read or decoded; the reason is logged.
pub(crate) fn read_signer(catalog: &Path) -> Option<CatalogSigner> {
    let size = std::fs::metadata(catalog).ok()?.len();
    if size > MAX_CATALOG_BYTES {
        tracing::debug!(catalog = %catalog.display(), size, "catalog too large to read signer details");
        return None;
    }
    let bytes = match std::fs::read(catalog) {
        Ok(b) => b,
        Err(e) => {
            tracing::debug!(catalog = %catalog.display(), error = %e, "cannot read catalog");
            return None;
        }
    };
    match signer_of(&bytes) {
        Ok(signer) => Some(signer),
        Err(e) => {
            tracing::debug!(catalog = %catalog.display(), error = %e, "cannot decode catalog signer");
            None
        }
    }
}

fn encoding() -> CERT_QUERY_ENCODING_TYPE {
    CERT_QUERY_ENCODING_TYPE(X509_ASN_ENCODING.0 | PKCS_7_ASN_ENCODING.0)
}

/// Closes a decoded message on drop.
struct Msg(*mut c_void);

impl Drop for Msg {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a message handle from CryptMsgOpenToDecode that nothing else
        // closes.
        let _ = unsafe { CryptMsgClose(Some(self.0)) };
    }
}

/// Closes a certificate store on drop.
struct Store(HCERTSTORE);

impl Drop for Store {
    fn drop(&mut self) {
        // SAFETY: `self.0` is an open store handle from CertOpenStore that nothing else
        // closes.
        let _ = unsafe { CertCloseStore(Some(self.0), 0) };
    }
}

/// Frees a certificate context on drop.
struct Cert(*mut CERT_CONTEXT);

impl Drop for Cert {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a context the store returned to us; we own one reference.
        let _ = unsafe { CertFreeCertificateContext(Some(self.0)) };
    }
}

fn signer_of(bytes: &[u8]) -> windows::core::Result<CatalogSigner> {
    // SAFETY: plain constructor call; no pointers are passed.
    let handle = unsafe { CryptMsgOpenToDecode(encoding().0, 0, 0, None, None, None) };
    if handle.is_null() {
        return Err(windows::core::Error::from_thread());
    }
    let msg = Msg(handle);
    // SAFETY: `msg.0` is an open decode handle; `bytes` is the whole encoded message and
    // outlives the call.
    unsafe { CryptMsgUpdate(msg.0, Some(bytes), true) }?;

    // Signer 0's issuer and serial number, as a CERT_INFO in a buffer we own. A u64
    // buffer keeps the pointer-bearing struct aligned.
    let (info_buf, info_size) = msg_param(&msg, SIGNER_CERT_INFO_PARAM)?;
    if info_size < size_of::<CERT_INFO>() {
        // The API wrote less than a CERT_INFO: not something this code can read.
        return Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_UNEXPECTED,
        ));
    }

    // SAFETY: `msg.0` is a decoded message; CERT_STORE_PROV_MSG takes the message handle
    // as its parameter and opens a store over the message's certificates.
    let store = Store(unsafe {
        CertOpenStore(
            CERT_STORE_PROV_MSG,
            encoding(),
            None,
            CERT_OPEN_STORE_FLAGS(0),
            Some(msg.0 as *const c_void),
        )
    }?);

    // SAFETY: `info_buf` holds the CERT_INFO the API just wrote: at least
    // size_of::<CERT_INFO>() bytes (checked above), 8-byte aligned, and the blobs it points
    // to lie in the same buffer, which is alive and unmodified for this call; `store.0` is
    // open.
    let cert = unsafe {
        CertGetSubjectCertificateFromStore(
            store.0,
            encoding(),
            info_buf.as_ptr() as *const CERT_INFO,
        )
    };
    if cert.is_null() {
        return Err(windows::core::Error::from_thread());
    }
    let cert = Cert(cert);

    Ok(CatalogSigner {
        subject: name(&cert, 0),
        issuer: name(&cert, NAME_ISSUER_FLAG),
        sha256: sha256(&cert),
        ekus: ekus(&cert),
    })
}

/// A message parameter in a u64-aligned buffer, with the number of bytes the API wrote
/// (never more than the buffer holds).
fn msg_param(msg: &Msg, param: u32) -> windows::core::Result<(Vec<u64>, usize)> {
    let mut size = 0u32;
    // SAFETY: size query: no data pointer, `size` is a valid out pointer.
    unsafe { CryptMsgGetParam(msg.0, param, 0, None, &mut size) }?;
    let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
    let capacity = buf.len() * 8;
    let mut size = u32::try_from(capacity).unwrap_or(u32::MAX);
    // SAFETY: `buf` has `capacity` (>= `size`) writable bytes and is 8-byte aligned;
    // `size` tells the API how many it may write.
    unsafe {
        CryptMsgGetParam(
            msg.0,
            param,
            0,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut size,
        )
    }?;
    Ok((buf, (size as usize).min(capacity)))
}

fn name(cert: &Cert, flags: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: `cert.0` is a live context; the slice gives the API its buffer and length.
    let len = unsafe {
        CertGetNameStringW(
            cert.0,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            flags,
            None,
            Some(&mut buf),
        )
    };
    // The returned length counts the terminating NUL; 1 means an empty name.
    (len > 1)
        .then(|| from_wide(&buf))
        .filter(|s| !s.trim().is_empty())
}

fn sha256(cert: &Cert) -> Option<String> {
    let mut hash = [0u8; 32];
    let mut size = hash.len() as u32;
    // SAFETY: `cert.0` is a live context; `hash` has `size` writable bytes.
    let result = unsafe {
        CertGetCertificateContextProperty(
            cert.0,
            SHA256_HASH_PROP_ID,
            Some(hash.as_mut_ptr() as *mut c_void),
            &mut size,
        )
    };
    if result.is_err() || size != 32 {
        return None;
    }
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}

fn ekus(cert: &Cert) -> Vec<String> {
    let mut size = 0u32;
    // SAFETY: size query: no output buffer, `size` is a valid out pointer.
    if unsafe { CertGetEnhancedKeyUsage(cert.0, EXT_ONLY_ENHKEY_USAGE_FLAG, None, &mut size) }
        .is_err()
    {
        return Vec::new();
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
    let capacity = buf.len() * 8;
    let mut size = u32::try_from(capacity).unwrap_or(u32::MAX);
    let usage = buf.as_mut_ptr() as *mut CTL_USAGE;
    // SAFETY: `buf` has `capacity` (>= `size`) writable bytes, 8-byte aligned, as CTL_USAGE
    // needs; `size` tells the API how many it may write.
    if unsafe {
        CertGetEnhancedKeyUsage(cert.0, EXT_ONLY_ENHKEY_USAGE_FLAG, Some(usage), &mut size)
    }
    .is_err()
    {
        return Vec::new();
    }
    if (size as usize) < size_of::<CTL_USAGE>() || size as usize > capacity {
        // Less than a CTL_USAGE written (or a size the buffer cannot hold): nothing to read.
        return Vec::new();
    }
    // SAFETY: the API wrote at least size_of::<CTL_USAGE>() bytes (checked above) at the
    // start of `buf`, which is 8-byte aligned, alive and not modified while `usage` is
    // used. Invariant from the API: the identifier array and its strings live inside
    // `buf` too.
    let usage = unsafe { &*usage };
    if usage.rgpszUsageIdentifier.is_null() || usage.cUsageIdentifier == 0 {
        return Vec::new();
    }
    // SAFETY: by the API invariant above, `rgpszUsageIdentifier` (non-null, checked)
    // points to `cUsageIdentifier` string pointers inside `buf`.
    let ids: &[PSTR] = unsafe {
        std::slice::from_raw_parts(usage.rgpszUsageIdentifier, usage.cUsageIdentifier as usize)
    };
    ids.iter()
        .filter(|p| !p.is_null())
        // SAFETY: each non-null entry is a NUL-terminated ASCII OID string inside `buf`.
        .filter_map(|p| unsafe { p.to_string() }.ok())
        .collect()
}
