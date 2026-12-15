//! Whether memory integrity (HVCI) runs now (D28, ARCHITECTURE.md 8.4). Unprivileged and
//! read-only. Three documented sources, in order; the first that answers wins:
//!
//! 1. WMI `root\Microsoft\Windows\DeviceGuard`, `Win32_DeviceGuard.SecurityServicesRunning`
//!    contains 2 (hypervisor-enforced code integrity).
//! 2. `HKLM\SYSTEM\CurrentControlSet\Control\CI\State\HVCIEnabled`.
//! 3. `NtQuerySystemInformation(SystemCodeIntegrityInformation)`, flag
//!    `CODEINTEGRITY_OPTION_HVCI_KMCI_ENABLED`, linked at run time.
//!
//! None answers: `MemoryIntegrity::Unknown`, never a guess. The `DeviceGuard\Scenarios`
//! registry values are configuration, not running state, and are not read.

use std::{ffi::c_void, sync::mpsc, time::Duration};

use dm_core::system::MemoryIntegrity;
use windows::{
    Win32::System::{
        Com::{
            CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
            RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, SAFEARRAY,
        },
        LibraryLoader::{GetModuleHandleW, GetProcAddress},
        Ole::{SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayGetVartype},
        Variant::{VARIANT, VT_ARRAY, VT_I4, VT_UI4, VariantClear},
        Wmi::{
            IEnumWbemClassObject, IWbemClassObject, IWbemContext, IWbemLocator,
            WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
        },
    },
    core::{BSTR, PCWSTR, s, w},
};

use crate::{com::ComApartment, reg};

const CI_STATE_KEY: &str = r"SYSTEM\CurrentControlSet\Control\CI\State";

/// `SecurityServicesRunning` value for hypervisor-enforced code integrity.
const SERVICE_HVCI: i32 = 2;

/// The WMI query gets this long before the next source is asked. It runs on its own
/// thread, so a slow WMI service never blocks the scan longer than this.
const WMI_TIMEOUT: Duration = Duration::from_secs(5);

/// `RPC_C_AUTHN_WINNT` and `RPC_C_AUTHZ_NONE` (rpcdce.h), for `CoSetProxyBlanket`.
const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

/// `SystemCodeIntegrityInformation`, a `SYSTEM_INFORMATION_CLASS` value.
const SYSTEM_CODE_INTEGRITY_INFORMATION: u32 = 103;
/// `CODEINTEGRITY_OPTION_HVCI_KMCI_ENABLED`.
const HVCI_KMCI_ENABLED: u32 = 0x400;

/// Reads the running state. Never fails; logs which source answered.
pub(crate) fn read() -> MemoryIntegrity {
    if let Some(state) = from_wmi() {
        tracing::info!(state = ?state, source = "wmi", "memory integrity read");
        return state;
    }
    if let Some(state) = from_registry() {
        tracing::info!(state = ?state, source = "registry", "memory integrity read");
        return state;
    }
    if let Some(state) = from_code_integrity() {
        tracing::info!(state = ?state, source = "NtQuerySystemInformation", "memory integrity read");
        return state;
    }
    tracing::warn!("memory integrity state unknown; treated as possibly on");
    MemoryIntegrity::Unknown
}

fn from_registry() -> Option<MemoryIntegrity> {
    match reg::dword(CI_STATE_KEY, "HVCIEnabled")? {
        0 => Some(MemoryIntegrity::NotRunning),
        1 => Some(MemoryIntegrity::Running),
        other => {
            tracing::warn!(value = other, "unexpected HVCIEnabled value; ignored");
            None
        }
    }
}

/// Runs the WMI query on its own thread with its own COM apartment, so that the caller's
/// apartment (if any) does not matter, and gives up after `WMI_TIMEOUT`.
fn from_wmi() -> Option<MemoryIntegrity> {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("dm-hvci-wmi".into())
        .spawn(move || {
            // The receiver may have given up; a failed send is fine.
            let _ = tx.send(query_wmi());
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "cannot start the WMI thread");
        return None;
    }
    match rx.recv_timeout(WMI_TIMEOUT) {
        Ok(Ok(state)) => state,
        Ok(Err(e)) => {
            tracing::info!(error = %e, "Win32_DeviceGuard unreadable");
            None
        }
        Err(_) => {
            tracing::warn!("Win32_DeviceGuard query timed out");
            None
        }
    }
}

fn query_wmi() -> windows::core::Result<Option<MemoryIntegrity>> {
    // A fresh thread with no apartment yet.
    let _apartment = ComApartment::multithreaded()?;
    // Declared after `_apartment`, so every interface is released before CoUninitialize.
    // SAFETY: WbemLocator is the documented in-process CLSID for IWbemLocator.
    let locator: IWbemLocator =
        unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }?;
    // SAFETY: every BSTR argument is valid for the call; empty ones mean "current user",
    // "default locale" and "no authority"; no context object.
    let services = unsafe {
        locator.ConnectServer(
            &BSTR::from(r"ROOT\Microsoft\Windows\DeviceGuard"),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None::<&IWbemContext>,
        )
    }?;
    // SAFETY: `services` is a live proxy; the documented local WMI blanket; no principal
    // name and no explicit identity (the process token is used).
    unsafe {
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
    }?;
    // SAFETY: valid BSTRs; forward-only, semi-synchronous enumeration; no context.
    let rows: IEnumWbemClassObject = unsafe {
        services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT SecurityServicesRunning FROM Win32_DeviceGuard"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None::<&IWbemContext>,
        )
    }?;
    let mut row: [Option<IWbemClassObject>; 1] = [None];
    let mut returned = 0u32;
    // SAFETY: `row` is a one-element output slice and `returned` a writable u32.
    let hr = unsafe { rows.Next(WMI_TIMEOUT.as_millis() as i32, &mut row, &mut returned) };
    hr.ok()?;
    let Some(object) = row[0].take().filter(|_| returned == 1) else {
        return Ok(None);
    };
    let services = running_services(&object)?;
    Ok(services.map(|list| {
        if list.contains(&SERVICE_HVCI) {
            MemoryIntegrity::Running
        } else {
            MemoryIntegrity::NotRunning
        }
    }))
}

/// `SecurityServicesRunning` as a list; `None` when WMI reports no array.
fn running_services(object: &IWbemClassObject) -> windows::core::Result<Option<Vec<i32>>> {
    let mut value = VARIANT::default();
    // SAFETY: the name is a static NUL-terminated wide string; `value` is a zeroed
    // (VT_EMPTY) VARIANT the call may overwrite; type and flavor are not requested.
    unsafe { object.Get(w!("SecurityServicesRunning"), 0, &mut value, None, None) }?;
    // SAFETY: Get initialised `value`; `vt` is valid in every VARIANT.
    let vt = unsafe { value.Anonymous.Anonymous.vt };
    let list = if vt.0 & VT_ARRAY.0 != 0 {
        // SAFETY: with VT_ARRAY set, `parray` is the active union member.
        let array = unsafe { value.Anonymous.Anonymous.Anonymous.parray };
        read_i32_array(array)
    } else {
        Ok(None)
    };
    // SAFETY: `value` was initialised by Get and is cleared exactly once, after the last
    // use of `array`.
    let cleared = unsafe { VariantClear(&mut value) };
    if let Err(e) = cleared {
        tracing::debug!(error = %e, "VariantClear failed");
    }
    list
}

fn read_i32_array(array: *const SAFEARRAY) -> windows::core::Result<Option<Vec<i32>>> {
    if array.is_null() {
        return Ok(None);
    }
    // SAFETY: `array` is a non-null SAFEARRAY owned by the VARIANT the caller holds.
    let element = unsafe { SafeArrayGetVartype(array) }?;
    if element != VT_I4 && element != VT_UI4 {
        tracing::debug!(
            vartype = element.0,
            "SecurityServicesRunning has an unexpected type"
        );
        return Ok(None);
    }
    // SAFETY: as above; dimension 1 exists for every SAFEARRAY WMI returns.
    let (low, high) = unsafe { (SafeArrayGetLBound(array, 1)?, SafeArrayGetUBound(array, 1)?) };
    let mut list = Vec::new();
    for index in low..=high {
        let mut item = 0i32;
        // SAFETY: `index` is within the bounds just read; elements are 4-byte integers
        // (checked above), and `item` is a writable 4-byte local.
        unsafe { SafeArrayGetElement(array, &index, (&mut item as *mut i32).cast::<c_void>()) }?;
        list.push(item);
    }
    Ok(Some(list))
}

/// `NTSTATUS NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS, PVOID, ULONG, PULONG)`.
type NtQuerySystemInformationFn = unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;

/// `SYSTEM_CODEINTEGRITY_INFORMATION`.
#[repr(C)]
struct CodeIntegrityInformation {
    length: u32,
    options: u32,
}

/// The kernel's own code-integrity flags. ntdll is linked at run time because the crate
/// does not enable the WDK bindings.
fn from_code_integrity() -> Option<MemoryIntegrity> {
    // SAFETY: ntdll is loaded in every Win32 process and never unloaded, so the handle
    // (which needs no release) stays valid; the name is a static NUL-terminated string.
    let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }.ok()?;
    // SAFETY: `ntdll` is a valid module handle; the name is a static NUL-terminated
    // ANSI string.
    let proc = unsafe { GetProcAddress(ntdll, s!("NtQuerySystemInformation")) }?;
    // SAFETY: the export has the `NtQuerySystemInformationFn` signature (documented on
    // learn.microsoft.com); both are `extern "system"` function pointers of the same size,
    // and ntdll is never unloaded.
    let query = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, NtQuerySystemInformationFn>(
            proc,
        )
    };
    let mut info = CodeIntegrityInformation {
        length: size_of::<CodeIntegrityInformation>() as u32,
        options: 0,
    };
    let mut returned = 0u32;
    // SAFETY: `info` is a writable buffer of the size passed, with `length` set as the
    // class requires; `returned` is a writable u32.
    let status = unsafe {
        query(
            SYSTEM_CODE_INTEGRITY_INFORMATION,
            (&mut info as *mut CodeIntegrityInformation).cast::<c_void>(),
            size_of::<CodeIntegrityInformation>() as u32,
            &mut returned,
        )
    };
    if status < 0 {
        tracing::info!(
            status = format_args!("{status:#010x}"),
            "code integrity information unreadable"
        );
        return None;
    }
    Some(if info.options & HVCI_KMCI_ENABLED != 0 {
        MemoryIntegrity::Running
    } else {
        MemoryIntegrity::NotRunning
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read-only. Every source that answers on this PC must agree with the others.
    #[test]
    #[ignore = "reads the live system"]
    fn sources_agree_on_this_pc() {
        let answers: Vec<MemoryIntegrity> = [from_wmi(), from_registry(), from_code_integrity()]
            .into_iter()
            .flatten()
            .collect();
        assert!(!answers.is_empty(), "no source answered");
        assert!(answers.windows(2).all(|w| w[0] == w[1]), "{answers:?}");
        assert_eq!(read(), answers[0]);
    }
}
