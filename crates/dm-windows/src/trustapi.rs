//! `wintrust.dll` and `crypt32.dll`, resolved at run time from System32 (ARCHITECTURE.md
//! 4.3: neither is a KnownDLL, so the helper must not bind them through import tables).
//! Each wrapper has the signature of the `windows` crate binding it replaces, so the
//! calling code reads the same; [`load`] must succeed before any wrapper is called, and a
//! wrapper called without the tables fails like the API would.

#![allow(non_snake_case)]

use std::ffi::c_void;

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::{FILETIME, HANDLE, HWND},
        Security::{
            Cryptography::{
                CERT_CHAIN_CONTEXT, CERT_CHAIN_PARA, CERT_CONTEXT, CERT_STRONG_SIGN_PARA,
                CTL_USAGE, HCERTCHAINENGINE, HCERTSTORE,
            },
            WinTrust::{CRYPT_PROVIDER_DATA, CRYPT_PROVIDER_SGNR},
        },
    },
    core::{BOOL, GUID, PCWSTR, PWSTR},
};

use crate::syslib::system_functions;

/// `TRUST_E_SYSTEM_ERROR`, returned by [`WinVerifyTrust`] when the DLL is unavailable.
const TRUST_E_SYSTEM_ERROR: i32 = 0x8009_6001_u32 as i32;
/// `ERROR_PROC_NOT_FOUND`, for the `Result` wrappers when the DLL is unavailable.
const ERROR_PROC_NOT_FOUND: i32 = 127;

system_functions! {
    pub(crate) struct WinTrustDll from "wintrust.dll" {
        fn WinVerifyTrust(HWND, *mut GUID, *mut c_void) -> i32;
        fn WTHelperProvDataFromStateData(HANDLE) -> *mut CRYPT_PROVIDER_DATA;
        fn WTHelperGetProvSignerFromChain(*mut CRYPT_PROVIDER_DATA, u32, BOOL, u32) -> *mut CRYPT_PROVIDER_SGNR;
        fn CryptCATAdminAcquireContext2(*mut isize, *const GUID, PCWSTR, *const CERT_STRONG_SIGN_PARA, u32) -> BOOL;
        fn CryptCATAdminCalcHashFromFileHandle2(isize, HANDLE, *mut u32, *mut u8, u32) -> BOOL;
        fn CryptCATAdminReleaseContext(isize, u32) -> BOOL;
    }
}

system_functions! {
    pub(crate) struct Crypt32Dll from "crypt32.dll" {
        fn CertGetCertificateChain(HCERTCHAINENGINE, *const CERT_CONTEXT, *const FILETIME, HCERTSTORE, *const CERT_CHAIN_PARA, u32, *const c_void, *mut *mut CERT_CHAIN_CONTEXT) -> BOOL;
        fn CertFreeCertificateChain(*const CERT_CHAIN_CONTEXT) -> ();
        fn CertGetNameStringW(*const CERT_CONTEXT, u32, u32, *const c_void, PWSTR, u32) -> u32;
        fn CertGetCertificateContextProperty(*const CERT_CONTEXT, u32, *mut c_void, *mut u32) -> BOOL;
        fn CertGetEnhancedKeyUsage(*const CERT_CONTEXT, u32, *mut CTL_USAGE, *mut u32) -> BOOL;
    }
}

/// Loads both DLLs from System32 and resolves every function, once per process.
pub(crate) fn load() -> Result<(), PlatformError> {
    WinTrustDll::get()?;
    Crypt32Dll::get()?;
    Ok(())
}

fn unavailable() -> windows::core::Error {
    windows::core::Error::from_hresult(windows::core::HRESULT::from_win32(
        ERROR_PROC_NOT_FOUND as u32,
    ))
}

fn wintrust() -> Option<&'static WinTrustDll> {
    WinTrustDll::get().ok()
}

fn crypt32() -> Option<&'static Crypt32Dll> {
    Crypt32Dll::get().ok()
}

/// # Safety
/// As `WinVerifyTrust`.
pub(crate) unsafe fn WinVerifyTrust(hwnd: HWND, action: *mut GUID, data: *mut c_void) -> i32 {
    match wintrust() {
        // SAFETY: the caller upholds the API's contract; the pointer is the export.
        Some(t) => unsafe { (t.WinVerifyTrust)(hwnd, action, data) },
        None => TRUST_E_SYSTEM_ERROR,
    }
}

/// # Safety
/// As `WTHelperProvDataFromStateData`.
pub(crate) unsafe fn WTHelperProvDataFromStateData(state: HANDLE) -> *mut CRYPT_PROVIDER_DATA {
    match wintrust() {
        // SAFETY: as above.
        Some(t) => unsafe { (t.WTHelperProvDataFromStateData)(state) },
        None => std::ptr::null_mut(),
    }
}

/// # Safety
/// As `WTHelperGetProvSignerFromChain`.
pub(crate) unsafe fn WTHelperGetProvSignerFromChain(
    data: *mut CRYPT_PROVIDER_DATA,
    signer: u32,
    counter: bool,
    counter_index: u32,
) -> *mut CRYPT_PROVIDER_SGNR {
    match wintrust() {
        // SAFETY: as above.
        Some(t) => unsafe {
            (t.WTHelperGetProvSignerFromChain)(data, signer, counter.into(), counter_index)
        },
        None => std::ptr::null_mut(),
    }
}

/// # Safety
/// As `CryptCATAdminAcquireContext2`.
pub(crate) unsafe fn CryptCATAdminAcquireContext2(
    admin: *mut isize,
    subsystem: Option<*const GUID>,
    algorithm: PCWSTR,
    policy: Option<*const CERT_STRONG_SIGN_PARA>,
    flags: Option<u32>,
) -> windows::core::Result<()> {
    let t = wintrust().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe {
        (t.CryptCATAdminAcquireContext2)(
            admin,
            subsystem.unwrap_or(std::ptr::null()),
            algorithm,
            policy.unwrap_or(std::ptr::null()),
            flags.unwrap_or(0),
        )
    }
    .ok()
}

/// # Safety
/// As `CryptCATAdminCalcHashFromFileHandle2`.
pub(crate) unsafe fn CryptCATAdminCalcHashFromFileHandle2(
    admin: isize,
    file: HANDLE,
    len: *mut u32,
    hash: Option<*mut u8>,
    flags: Option<u32>,
) -> windows::core::Result<()> {
    let t = wintrust().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe {
        (t.CryptCATAdminCalcHashFromFileHandle2)(
            admin,
            file,
            len,
            hash.unwrap_or(std::ptr::null_mut()),
            flags.unwrap_or(0),
        )
    }
    .ok()
}

/// # Safety
/// As `CryptCATAdminReleaseContext`.
pub(crate) unsafe fn CryptCATAdminReleaseContext(
    admin: isize,
    flags: u32,
) -> windows::core::Result<()> {
    let t = wintrust().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe { (t.CryptCATAdminReleaseContext)(admin, flags) }.ok()
}

/// # Safety
/// As `CertGetCertificateChain`.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn CertGetCertificateChain(
    engine: Option<HCERTCHAINENGINE>,
    cert: *const CERT_CONTEXT,
    time: Option<*const FILETIME>,
    store: Option<HCERTSTORE>,
    para: *const CERT_CHAIN_PARA,
    flags: u32,
    reserved: Option<*const c_void>,
    chain: *mut *mut CERT_CHAIN_CONTEXT,
) -> windows::core::Result<()> {
    let t = crypt32().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe {
        (t.CertGetCertificateChain)(
            engine.unwrap_or_default(),
            cert,
            time.unwrap_or(std::ptr::null()),
            store.unwrap_or_default(),
            para,
            flags,
            reserved.unwrap_or(std::ptr::null()),
            chain,
        )
    }
    .ok()
}

/// # Safety
/// As `CertFreeCertificateChain`.
pub(crate) unsafe fn CertFreeCertificateChain(chain: *const CERT_CHAIN_CONTEXT) {
    if let Some(t) = crypt32() {
        // SAFETY: as above.
        unsafe { (t.CertFreeCertificateChain)(chain) }
    }
}

/// # Safety
/// As `CertGetNameStringW`.
pub(crate) unsafe fn CertGetNameStringW(
    cert: *const CERT_CONTEXT,
    kind: u32,
    flags: u32,
    para: Option<*const c_void>,
    name: Option<&mut [u16]>,
) -> u32 {
    let Some(t) = crypt32() else { return 0 };
    let (ptr, len) = name.map_or((std::ptr::null_mut(), 0), |n| {
        (n.as_mut_ptr(), n.len() as u32)
    });
    // SAFETY: as above; the buffer pointer and length come from one slice.
    unsafe {
        (t.CertGetNameStringW)(
            cert,
            kind,
            flags,
            para.unwrap_or(std::ptr::null()),
            PWSTR(ptr),
            len,
        )
    }
}

/// # Safety
/// As `CertGetCertificateContextProperty`.
pub(crate) unsafe fn CertGetCertificateContextProperty(
    cert: *const CERT_CONTEXT,
    property: u32,
    data: Option<*mut c_void>,
    size: *mut u32,
) -> windows::core::Result<()> {
    let t = crypt32().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe {
        (t.CertGetCertificateContextProperty)(
            cert,
            property,
            data.unwrap_or(std::ptr::null_mut()),
            size,
        )
    }
    .ok()
}

/// # Safety
/// As `CertGetEnhancedKeyUsage`.
pub(crate) unsafe fn CertGetEnhancedKeyUsage(
    cert: *const CERT_CONTEXT,
    flags: u32,
    usage: Option<*mut CTL_USAGE>,
    size: *mut u32,
) -> windows::core::Result<()> {
    let t = crypt32().ok_or_else(unavailable)?;
    // SAFETY: as above.
    unsafe { (t.CertGetEnhancedKeyUsage)(cert, flags, usage.unwrap_or(std::ptr::null_mut()), size) }
        .ok()
}
