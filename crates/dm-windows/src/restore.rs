//! System Restore (ARCHITECTURE.md 12.2): `RestorePoints` for Windows.
//!
//! - `status` is unprivileged and best effort: whether System Protection is on comes from
//!   the registry (the `DisableSR` policy, then `RPSessionInterval`, which Windows sets to
//!   1 while protection is on for the system drive and to 0 when it is off); the newest
//!   point comes from WMI `root\default:SystemRestore`, which only administrators may read,
//!   so the app usually gets `None` there.
//! - `begin` and `end` run only in the elevated helper. `SRSetRestorePointW` is resolved
//!   at run time from System32's `srclient.dll` (`syslib`), on a thread of the
//!   multithreaded apartment, after the process called [`initialize_com_security`] as
//!   Microsoft's sample does. `begin` reads the highest `SequenceNumber` from WMI first:
//!   Windows silently hands back an existing point when one was created recently, and a
//!   returned number not above that maximum means "reused". When the maximum cannot be
//!   read, the point is treated as reused, so `end` is never called on a point this helper
//!   may not own.

use std::{
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use dm_core::{
    error::{InstallError, PlatformError},
    ipc::RestoreStatus,
    platform::{RestorePointStart, RestorePoints},
};
use windows::{
    Win32::{
        Foundation::WIN32_ERROR,
        Security::{ACL, MakeAbsoluteSD, PSECURITY_DESCRIPTOR, PSID},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoInitializeSecurity, CoSetProxyBlanket,
                EOAC_DISABLE_AAA, EOAC_NO_CUSTOM_MARSHAL, EOAC_NONE,
                EOLE_AUTHENTICATION_CAPABILITIES, RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IDENTIFY,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Restore::{
                BEGIN_SYSTEM_CHANGE, CANCELLED_OPERATION, DEVICE_DRIVER_INSTALL, END_SYSTEM_CHANGE,
                RESTOREPOINTINFOW, STATEMGRSTATUS,
            },
            Variant::{VARIANT, VT_BSTR, VT_I4, VT_UI4, VariantClear},
            Wmi::{
                IEnumWbemClassObject, IWbemClassObject, IWbemContext, IWbemLocator,
                WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
            },
        },
    },
    core::{BOOL, BSTR, PCWSTR, w},
};

use crate::{acl::SecurityDescriptor, com::ComApartment, reg, syslib::system_functions};

system_functions! {
    pub(crate) struct SrClient from "srclient.dll" {
        fn SRSetRestorePointW(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> BOOL;
    }
}

const SYSTEM_RESTORE_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
const SYSTEM_RESTORE_POLICY_KEY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore";

/// `ERROR_SERVICE_DISABLED`: System Protection is off.
const ERROR_SERVICE_DISABLED: u32 = 1058;
/// `ERROR_TIMEOUT`: the call did not return in time. From `begin` it means a restore point
/// may still be pending: Windows may yet create it, so the helper changes nothing and
/// never sends `END_SYSTEM_CHANGE` for it.
pub const ERROR_TIMEOUT: u32 = 1460;

/// How long a WMI or restore point call may take before the caller stops waiting.
/// Creating a point can take minutes on a busy disk.
const WMI_TIMEOUT: Duration = Duration::from_secs(30);
const SR_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// `RPC_C_AUTHN_WINNT` and `RPC_C_AUTHZ_NONE`, for `CoSetProxyBlanket`.
const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

/// Process-wide COM security of the helper, from Microsoft's `SRSetRestorePoint` sample:
/// only local system services and administrators may call back into the process
/// (`COM_RIGHTS_EXECUTE`), packet privacy, identify-level impersonation, no activate-as-
/// activator and no custom marshaling.
pub const COM_SECURITY_SDDL: &str =
    "O:BAG:BAD:(A;;0x1;;;LS)(A;;0x1;;;NS)(A;;0x1;;;PS)(A;;0x1;;;SY)(A;;0x1;;;BA)";

/// Keeps the calling thread in the multithreaded apartment for the life of the process
/// after [`initialize_com_security`].
pub struct ComSecurity {
    _apartment: ComApartment,
}

impl std::fmt::Debug for ComSecurity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ComSecurity")
    }
}

/// Joins the calling thread to the MTA and calls `CoInitializeSecurity` with
/// [`COM_SECURITY_SDDL`]. Call once, early in the helper's `main`, and keep the result
/// alive until the process exits.
pub fn initialize_com_security() -> Result<ComSecurity, PlatformError> {
    let apartment = ComApartment::multithreaded()
        .map_err(|e| crate::drvlist::platform_error("CoInitializeEx", &e))?;
    let absolute = absolute_descriptor(COM_SECURITY_SDDL)?;
    // SAFETY: `absolute` is an absolute security descriptor whose buffers are leaked, so
    // they stay valid for the process, as COM may keep the pointer; -1 lets COM pick the
    // authentication services; no reserved pointers.
    unsafe {
        CoInitializeSecurity(
            Some(absolute),
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IDENTIFY,
            None,
            EOLE_AUTHENTICATION_CAPABILITIES(EOAC_DISABLE_AAA.0 | EOAC_NO_CUSTOM_MARSHAL.0),
            None,
        )
    }
    .map_err(|e| crate::drvlist::platform_error("CoInitializeSecurity", &e))?;
    Ok(ComSecurity {
        _apartment: apartment,
    })
}

/// Converts SDDL to an absolute security descriptor whose parts live for the process.
fn absolute_descriptor(sddl: &str) -> Result<PSECURITY_DESCRIPTOR, PlatformError> {
    let relative = SecurityDescriptor::from_sddl(sddl)?;
    let (mut sd, mut dacl, mut sacl, mut owner, mut group) = (0u32, 0u32, 0u32, 0u32, 0u32);
    // SAFETY: size query: no output buffers; every size is a valid out pointer. The call
    // fails with ERROR_INSUFFICIENT_BUFFER and fills the sizes.
    let _ = unsafe {
        MakeAbsoluteSD(
            relative.raw(),
            None,
            &mut sd,
            None,
            &mut dacl,
            None,
            &mut sacl,
            None,
            &mut owner,
            None,
            &mut group,
        )
    };
    let buffer = |size: u32| -> *mut c_void {
        // u64 elements keep every part 8-byte aligned. Leaked on purpose (see caller).
        Box::leak(vec![0u64; (size as usize).div_ceil(8).max(1)].into_boxed_slice()).as_mut_ptr()
            as *mut c_void
    };
    let (sd_buf, dacl_buf, sacl_buf, owner_buf, group_buf) = (
        buffer(sd),
        buffer(dacl),
        buffer(sacl),
        buffer(owner),
        buffer(group),
    );
    // SAFETY: every buffer holds at least the size the first call asked for and is
    // writable and aligned; the relative descriptor is alive.
    unsafe {
        MakeAbsoluteSD(
            relative.raw(),
            Some(PSECURITY_DESCRIPTOR(sd_buf)),
            &mut sd,
            Some(dacl_buf as *mut ACL),
            &mut dacl,
            Some(sacl_buf as *mut ACL),
            &mut sacl,
            Some(PSID(owner_buf)),
            &mut owner,
            Some(PSID(group_buf)),
            &mut group,
        )
    }
    .map_err(|e| crate::drvlist::platform_error("MakeAbsoluteSD", &e))?;
    Ok(PSECURITY_DESCRIPTOR(sd_buf))
}

/// Pure. Whether System Protection is on, from the `DisableSR` policy value and
/// `RPSessionInterval`; `None` when neither says.
pub fn protection_enabled(
    policy_disable_sr: Option<u32>,
    session_interval: Option<u32>,
) -> Option<bool> {
    if policy_disable_sr == Some(1) {
        return Some(false);
    }
    match session_interval {
        Some(0) => Some(false),
        Some(_) => Some(true),
        None => None,
    }
}

/// Pure. A CIM `DATETIME` (`yyyymmddHHMMSS.mmmmmmsUUU`, offset in minutes) as RFC 3339
/// with the offset kept.
pub fn cim_to_rfc3339(cim: &str) -> Option<String> {
    let b = cim.as_bytes();
    if b.len() != 25 || b[14] != b'.' || !matches!(b[21], b'+' | b'-') {
        return None;
    }
    let digits = |r: std::ops::Range<usize>| -> Option<u32> {
        let s = cim.get(r)?;
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    let (y, mo, d, h, mi, s) = (
        digits(0..4)?,
        digits(4..6)?,
        digits(6..8)?,
        digits(8..10)?,
        digits(10..12)?,
        digits(12..14)?,
    );
    let offset = digits(22..25)?;
    if !(1..=12).contains(&mo)
        || !(1..=31).contains(&d)
        || h > 23
        || mi > 59
        || s > 60
        || offset > 14 * 60
    {
        return None;
    }
    let sign = b[21] as char;
    Some(format!(
        "{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}{sign}{:02}:{:02}",
        offset / 60,
        offset % 60
    ))
}

/// One row of `root\default:SystemRestore`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PointRow {
    sequence: i64,
    created: Option<String>,
}

/// Runs `f` on a new thread in the MTA and waits at most `timeout`. On a timeout the thread
/// cannot be stopped: it keeps running, detached, until the call returns or the process
/// exits, and its result is dropped. Callers must treat a timeout as "may still happen".
fn on_com_thread<T: Send + 'static>(
    api: &'static str,
    timeout: Duration,
    f: impl FnOnce() -> Result<T, PlatformError> + Send + 'static,
) -> Result<T, PlatformError> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("dm-restore".into())
        .spawn(move || {
            let result = ComApartment::multithreaded()
                .map_err(|e| crate::drvlist::platform_error("CoInitializeEx", &e))
                .and_then(|_apartment| f());
            let _ = tx.send(result);
        })
        .map_err(|e| crate::acl::io_error("CreateThread", &e))?;
    rx.recv_timeout(timeout).unwrap_or_else(|_| {
        Err(PlatformError {
            api,
            code: ERROR_TIMEOUT,
            message: "the call did not finish in time".into(),
        })
    })
}

/// Every restore point WMI lists. Needs administrator rights.
fn read_points() -> Result<Vec<PointRow>, PlatformError> {
    let wmi = |e: windows::core::Error| crate::drvlist::platform_error("IWbemServices", &e);
    // SAFETY: WbemLocator is the documented in-process CLSID for IWbemLocator; this
    // thread is in the MTA (on_com_thread).
    let locator: IWbemLocator =
        unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }.map_err(wmi)?;
    // SAFETY: valid BSTRs; empty ones mean current user, default locale, no authority.
    let services = unsafe {
        locator.ConnectServer(
            &BSTR::from(r"ROOT\default"),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None::<&IWbemContext>,
        )
    }
    .map_err(wmi)?;
    // SAFETY: `services` is a live proxy; the documented local WMI blanket.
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
    }
    .map_err(wmi)?;
    // SAFETY: valid BSTRs; forward-only, semi-synchronous enumeration; no context.
    let rows: IEnumWbemClassObject = unsafe {
        services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT SequenceNumber, CreationTime FROM SystemRestore"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None::<&IWbemContext>,
        )
    }
    .map_err(wmi)?;
    let mut out = Vec::new();
    loop {
        let mut row: [Option<IWbemClassObject>; 1] = [None];
        let mut returned = 0u32;
        // SAFETY: a one-element output slice and a writable count.
        let hr = unsafe { rows.Next(WMI_TIMEOUT.as_millis() as i32, &mut row, &mut returned) };
        hr.ok().map_err(wmi)?;
        let Some(object) = row[0].take().filter(|_| returned == 1) else {
            break;
        };
        let sequence = property(&object, w!("SequenceNumber"))?;
        let created = property(&object, w!("CreationTime"))?;
        if let Some(Prop::Int(sequence)) = sequence {
            out.push(PointRow {
                sequence,
                created: match created {
                    Some(Prop::Text(t)) => cim_to_rfc3339(&t),
                    _ => None,
                },
            });
        }
        if out.len() > 10_000 {
            break;
        }
    }
    Ok(out)
}

enum Prop {
    Int(i64),
    Text(String),
}

fn property(object: &IWbemClassObject, name: PCWSTR) -> Result<Option<Prop>, PlatformError> {
    let mut value = VARIANT::default();
    // SAFETY: `name` is a static NUL-terminated wide string; `value` is a VT_EMPTY
    // VARIANT the call may overwrite.
    unsafe { object.Get(name, 0, &mut value, None, None) }
        .map_err(|e| crate::drvlist::platform_error("IWbemClassObject::Get", &e))?;
    // SAFETY: Get initialised `value`; the union member read matches `vt`.
    let prop = unsafe {
        let inner = &value.Anonymous.Anonymous;
        match inner.vt {
            VT_I4 => Some(Prop::Int(i64::from(inner.Anonymous.lVal))),
            VT_UI4 => Some(Prop::Int(i64::from(inner.Anonymous.ulVal))),
            VT_BSTR => Some(Prop::Text(inner.Anonymous.bstrVal.to_string())),
            _ => None,
        }
    };
    // SAFETY: cleared once, after the last read.
    let _ = unsafe { VariantClear(&mut value) };
    Ok(prop)
}

/// Calls `SRSetRestorePointW` on an MTA thread.
fn set_restore_point(info: RESTOREPOINTINFOW) -> Result<i64, PlatformError> {
    on_com_thread("SRSetRestorePointW", SR_TIMEOUT, move || {
        let sr = SrClient::get()?;
        let mut status = STATEMGRSTATUS::default();
        // SAFETY: `info` and `status` are valid, correctly sized (packed) structures that
        // outlive the call; the function pointer is the System32 export.
        let ok = unsafe { (sr.SRSetRestorePointW)(&info, &mut status) };
        let code: WIN32_ERROR = status.nStatus;
        let sequence = status.llSequenceNumber;
        if ok.as_bool() {
            Ok(sequence)
        } else {
            Err(PlatformError {
                api: "SRSetRestorePointW",
                code: code.0,
                message: "the restore point call failed".into(),
            })
        }
    })
}

/// Pure. The `begin` error for a failed `BEGIN_SYSTEM_CHANGE`. A timeout keeps
/// [`ERROR_TIMEOUT`] and says that a point may still be pending: the worker thread is still
/// inside `SRSetRestorePointW`, so the caller must stop before any change and must never
/// send `END_SYSTEM_CHANGE` for it.
pub fn begin_error(e: PlatformError) -> InstallError {
    match e.code {
        ERROR_SERVICE_DISABLED => InstallError::RestorePointDisabled,
        ERROR_TIMEOUT => InstallError::RestorePoint(PlatformError {
            api: e.api,
            code: ERROR_TIMEOUT,
            message: "Windows did not finish creating the restore point in time; a restore \
                      point may still be pending"
                .into(),
        }),
        _ => InstallError::RestorePoint(e),
    }
}

/// `RestorePoints` for Windows. `begin` and `end` need the helper's elevation and its
/// [`initialize_com_security`] call.
///
/// After a `begin` that timed out, its call may still be running: this value then refuses
/// any further `begin` and every `end`, so no END is ever sent for a BEGIN that did not
/// return (clones share that state).
#[derive(Debug, Clone, Default)]
pub struct WindowsRestorePoints {
    begin_pending: Arc<AtomicBool>,
}

impl WindowsRestorePoints {
    pub fn new() -> Self {
        Self::default()
    }

    fn refuse_while_pending(&self, api: &'static str) -> Result<(), InstallError> {
        if self.begin_pending.load(Ordering::Acquire) {
            return Err(InstallError::RestorePoint(PlatformError {
                api,
                code: ERROR_TIMEOUT,
                message: "an earlier restore point call did not return; a restore point may \
                          still be pending"
                    .into(),
            }));
        }
        Ok(())
    }
}

impl RestorePoints for WindowsRestorePoints {
    fn status(&self) -> Result<RestoreStatus, PlatformError> {
        let enabled = protection_enabled(
            reg::dword(SYSTEM_RESTORE_POLICY_KEY, "DisableSR"),
            reg::dword(SYSTEM_RESTORE_KEY, "RPSessionInterval"),
        );
        let last_created = match on_com_thread("SystemRestore", WMI_TIMEOUT, read_points) {
            Ok(points) => points
                .into_iter()
                .max_by_key(|p| p.sequence)
                .and_then(|p| p.created),
            Err(e) => {
                tracing::debug!(error = %e, "restore points unreadable (needs administrator rights)");
                None
            }
        };
        Ok(RestoreStatus {
            enabled,
            last_created,
        })
    }

    fn begin(&self, description: &str) -> Result<RestorePointStart, InstallError> {
        self.refuse_while_pending("SRSetRestorePointW")?;
        let before = match on_com_thread("SystemRestore", WMI_TIMEOUT, read_points) {
            Ok(points) => Some(points.iter().map(|p| p.sequence).max().unwrap_or(0)),
            Err(e) => {
                tracing::warn!(error = %e, "cannot read existing restore points; a returned point counts as reused");
                None
            }
        };
        let mut info = RESTOREPOINTINFOW {
            dwEventType: BEGIN_SYSTEM_CHANGE,
            dwRestorePtType: DEVICE_DRIVER_INSTALL,
            llSequenceNumber: 0,
            ..Default::default()
        };
        let mut text = [0u16; 256];
        for (slot, unit) in text.iter_mut().zip(description.encode_utf16().take(255)) {
            *slot = unit;
        }
        info.szDescription = text;
        let sequence = set_restore_point(info).map_err(|e| {
            if e.code == ERROR_TIMEOUT {
                self.begin_pending.store(true, Ordering::Release);
                tracing::error!(error = %e, "BEGIN_SYSTEM_CHANGE did not return in time; a restore point may still be pending");
            }
            begin_error(e)
        })?;
        let reused = before.is_none_or(|max| sequence <= max);
        tracing::info!(sequence, reused, "restore point begun");
        Ok(RestorePointStart { sequence, reused })
    }

    fn end(&self, sequence: i64, committed: bool) -> Result<(), InstallError> {
        self.refuse_while_pending("SRSetRestorePointW")?;
        let info = RESTOREPOINTINFOW {
            dwEventType: END_SYSTEM_CHANGE,
            dwRestorePtType: if committed {
                DEVICE_DRIVER_INSTALL
            } else {
                CANCELLED_OPERATION
            },
            llSequenceNumber: sequence,
            ..Default::default()
        };
        set_restore_point(info).map_err(InstallError::RestorePoint)?;
        tracing::info!(sequence, committed, "restore point ended");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protection_comes_from_policy_then_the_session_interval() {
        assert_eq!(protection_enabled(Some(1), Some(1)), Some(false));
        assert_eq!(protection_enabled(Some(0), Some(1)), Some(true));
        assert_eq!(protection_enabled(None, Some(0)), Some(false));
        assert_eq!(protection_enabled(None, None), None);
    }

    #[test]
    fn cim_datetimes_convert() {
        assert_eq!(
            cim_to_rfc3339("20261215093005.123456+180").as_deref(),
            Some("2026-12-15T09:30:05+03:00")
        );
        assert_eq!(
            cim_to_rfc3339("20260101000000.000000-000").as_deref(),
            Some("2026-01-01T00:00:00-00:00")
        );
        assert_eq!(cim_to_rfc3339("2026121509300"), None);
        assert_eq!(cim_to_rfc3339("20261315093005.123456+180"), None);
    }

    /// Live, read-only: the status read works unelevated and never fails.
    #[test]
    fn status_reads_without_elevation() {
        let status = WindowsRestorePoints::new().status().expect("status");
        // System Protection state is in the registry of every Windows 10/11 install. Windows
        // Server (the CI runners) has no System Restore, so there it may be unknown.
        let server = crate::reg::string(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "InstallationType",
        )
        .is_some_and(|t| t == "Server");
        assert!(server || status.enabled.is_some(), "{status:?}");
        if !crate::token::current_process_is_elevated() {
            assert_eq!(status.last_created, None);
        }
    }

    /// A call that does not return in time is reported as a timeout at once; its worker
    /// keeps running detached (no system call here, only a sleep).
    #[test]
    fn a_slow_call_times_out_and_is_marked_pending() {
        let started = std::time::Instant::now();
        let result = on_com_thread("SRSetRestorePointW", Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_millis(1500));
            Ok(1i64)
        });
        let e = result.unwrap_err();
        assert_eq!(e.code, ERROR_TIMEOUT);
        assert!(started.elapsed() < Duration::from_millis(1400));
        match begin_error(e) {
            InstallError::RestorePoint(p) => {
                assert_eq!(p.code, ERROR_TIMEOUT);
                assert!(p.message.contains("may still be pending"), "{}", p.message);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            begin_error(PlatformError {
                api: "SRSetRestorePointW",
                code: ERROR_SERVICE_DISABLED,
                message: String::new(),
            }),
            InstallError::RestorePointDisabled
        ));
    }

    /// After a BEGIN that did not return, the guard that `begin` and `end` run first
    /// refuses, in every clone. (Only the guard is called here, never the real calls.)
    #[test]
    fn the_guard_refuses_after_a_pending_begin() {
        let points = WindowsRestorePoints::new();
        assert!(points.refuse_while_pending("SRSetRestorePointW").is_ok());
        let clone = points.clone();
        points.begin_pending.store(true, Ordering::Release);
        assert!(matches!(
            clone.refuse_while_pending("SRSetRestorePointW"),
            Err(InstallError::RestorePoint(p)) if p.code == ERROR_TIMEOUT && p.message.contains("pending")
        ));
    }

    /// The helper's COM security descriptor converts to absolute form.
    #[test]
    fn the_com_security_descriptor_builds() {
        assert!(absolute_descriptor(COM_SECURITY_SDDL).is_ok());
    }

    /// Creates and then cancels a real restore point.
    #[test]
    #[ignore = "VM only: changes the system"]
    fn begin_and_cancel_a_restore_point() {
        let points = WindowsRestorePoints::new();
        let start = points.begin("Driver Manager test").expect("begin");
        if !start.reused {
            points.end(start.sequence, false).expect("end");
        }
    }
}
