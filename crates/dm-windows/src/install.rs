//! Driver store changes (ARCHITECTURE.md 12.1 steps 8 to 11, 12.4): `DriverInstaller` for
//! Windows. Runs only in the elevated helper.
//!
//! - Install: `DiInstallDriverW(NULL, inf, 0, &reboot)`, no force flags, so Windows stages
//!   the package and installs it only on devices it ranks better than their current
//!   driver. Then `SetupCopyOEMInfW(inf, NULL, SPOST_NONE, SP_COPY_NOOVERWRITE)` names the
//!   published `oemN.inf` (it fails with `ERROR_FILE_EXISTS` and returns the existing
//!   name). Which devices moved comes from comparing every present device's
//!   `DEVPKEY_Device_DriverInfPath` before and after. Once `DiInstallDriverW` returned TRUE,
//!   `install` never returns an error: a failed naming or device read leaves that part of
//!   the report empty ([`installed_report`]), and the helper checks the devices itself.
//! - Rollback: `DiRollbackDriver` (Windows' backup), or the exported package staged with
//!   `SetupCopyOEMInfW` and installed on the one device with `DiInstallDevice` and the
//!   driver node of that INF whose version and date are the backup's `DriverVer`
//!   ([`matching_node`]), or `DiUninstallDriverW` on the package the job added.
//! - Export: `<System32>\pnputil.exe /export-driver oemN.inf <dir>`, by full path, with no
//!   window.
//! - Delete: `SetupUninstallOEMInfW` without `SUOI_FORCEDELETE` (fails while a device uses
//!   it), or `DiUninstallDriverW`, which first moves devices to their next-best driver.
//! - Remove (12.7): `DiUninstallDriverW` on the package the user chose.
//! - Reinstall (12.7): `DiInstallDevice` on the one device with the driver node of its own
//!   INF, published or in-box, whose version and date are the installed driver's.
//!
//! The `newdev.dll` functions are resolved at run time from System32 (`syslib`).

use std::{
    ffi::OsStr,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use dm_core::{
    device::is_third_party_inf,
    error::{InstallError, PlatformError},
    ids::DeviceId,
    job::InstallReport,
    platform::{DriverInstaller, RollbackMethod},
    version::{DriverDate, DriverVersion},
};
use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                DI_ENUMSINGLEINF, HDEVINFO, SP_COPY_NOOVERWRITE, SP_DEVINFO_DATA,
                SP_DEVINSTALL_PARAMS_W, SP_DRVINFO_DATA_V2_W, SP_DRVINSTALL_PARAMS,
                SPDIT_COMPATDRIVER, SPOST_NONE, SetupCopyOEMInfW, SetupDiBuildDriverInfoList,
                SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList, SetupDiEnumDriverInfoW,
                SetupDiGetDeviceInstallParamsW, SetupDiGetDriverInstallParamsW,
                SetupDiOpenDeviceInfoW, SetupDiSetDeviceInstallParamsW, SetupUninstallOEMInfW,
            },
            Properties::{
                DEVPKEY_Device_DevNodeStatus, DEVPKEY_Device_DriverInfPath,
                DEVPKEY_Device_ProblemCode,
            },
        },
        Foundation::{GetLastError, HWND},
    },
    core::{BOOL, PCWSTR},
};

use crate::{
    cfgmgr,
    drvlist::{date_from_filetime, platform_error, version_from_u64, win32_code},
    syslib::system_functions,
    wide::{from_wide, path_to_wide, to_wide},
};

system_functions! {
    pub(crate) struct NewDev from "newdev.dll" {
        fn DiInstallDriverW(HWND, PCWSTR, u32, *mut BOOL) -> BOOL;
        fn DiInstallDevice(HWND, HDEVINFO, *const SP_DEVINFO_DATA, *const SP_DRVINFO_DATA_V2_W, u32, *mut BOOL) -> BOOL;
        fn DiRollbackDriver(HDEVINFO, *const SP_DEVINFO_DATA, HWND, u32, *mut BOOL) -> BOOL;
        fn DiUninstallDriverW(HWND, PCWSTR, u32, *mut BOOL) -> BOOL;
    }
}

/// `ROLLBACK_FLAG_NO_UI`.
const ROLLBACK_FLAG_NO_UI: u32 = 1;
/// `ERROR_FILE_EXISTS`.
const ERROR_FILE_EXISTS: u32 = 80;
/// `ERROR_NO_MORE_ITEMS`: `DiInstallDriverW` found no device the package is better for.
pub const ERROR_NO_MORE_ITEMS: u32 = 259;
/// `ERROR_INVALID_PARAMETER`.
const ERROR_INVALID_PARAMETER: u32 = 87;
/// `DN_HAS_PROBLEM`.
const DN_HAS_PROBLEM: u32 = 0x0000_0400;
/// `CREATE_NO_WINDOW`.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn invalid(api: &'static str, message: impl Into<String>) -> PlatformError {
    PlatformError {
        api,
        code: ERROR_INVALID_PARAMETER,
        message: message.into(),
    }
}

/// `%windir%\INF\<name>` for a published third-party INF name, after checking the name.
fn published_path(published_inf: &str) -> Result<PathBuf, PlatformError> {
    if !is_third_party_inf(published_inf) {
        return Err(invalid(
            "DriverStore",
            "not a published third-party INF name",
        ));
    }
    Ok(crate::known::windows_directory()?
        .join("INF")
        .join(published_inf))
}

/// `%windir%\INF\<name>` for any INF name Windows reports for a device, in-box ones too:
/// a bare `.inf` file name, nothing that could leave the folder.
fn windows_inf_path(inf_name: &str) -> Result<PathBuf, PlatformError> {
    let bare = inf_name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && !inf_name.starts_with('.')
        && inf_name.len() > 4
        && inf_name.to_ascii_lowercase().ends_with(".inf");
    if !bare {
        return Err(invalid("DriverStore", "not a bare INF file name"));
    }
    Ok(crate::known::windows_directory()?
        .join("INF")
        .join(inf_name))
}

/// `DiUninstallDriverW` on a published package: every device on it moves to its next-best
/// driver, then the package leaves the store. Returns whether a restart is needed.
fn uninstall_driver(published_inf: &str) -> Result<bool, PlatformError> {
    let newdev = NewDev::get()?;
    let wide = path_to_wide(&published_path(published_inf)?);
    let mut reboot = BOOL(0);
    // SAFETY: no window; `wide` is NUL-terminated; flags 0; valid out pointer.
    let ok = unsafe {
        (newdev.DiUninstallDriverW)(HWND::default(), PCWSTR(wide.as_ptr()), 0, &mut reboot)
    };
    if !ok.as_bool() {
        return Err(last_error(
            "DiUninstallDriverW",
            "the package was not removed",
        ));
    }
    Ok(reboot.as_bool())
}

/// Installs the node of `inf` with exactly this version and date on `device` alone
/// (`DiInstallDevice`). Returns whether a restart is needed.
fn install_node(
    device: &DeviceId,
    inf: &Path,
    recorded: (DriverVersion, DriverDate),
) -> Result<bool, PlatformError> {
    let newdev = NewDev::get()?;
    let one = OneDevice::open(device)?;
    let node = one.node_from(inf, recorded)?;
    let mut reboot = BOOL(0);
    // SAFETY: the set is open, `data` names its device and `node` is a node of its driver
    // list; no window; flags 0; `reboot` is a valid out pointer.
    let ok = unsafe {
        (newdev.DiInstallDevice)(HWND::default(), one.set, &one.data, &node, 0, &mut reboot)
    };
    if !ok.as_bool() {
        return Err(last_error(
            "DiInstallDevice",
            "the driver was not installed",
        ));
    }
    Ok(reboot.as_bool())
}

/// Every present device and the INF of its driver, if any.
pub fn present_driver_infs() -> Result<Vec<(DeviceId, Option<String>)>, PlatformError> {
    let ids = cfgmgr::device_ids(false).map_err(PlatformError::from)?;
    Ok(ids
        .into_iter()
        .map(|id| {
            let inf = driver_inf(&id);
            (DeviceId(id), inf)
        })
        .collect())
}

fn driver_inf(id: &str) -> Option<String> {
    let devinst = cfgmgr::locate(id, false).ok()??;
    cfgmgr::property(devinst, &DEVPKEY_Device_DriverInfPath)
        .ok()??
        .string("DriverInfPath")
}

/// Whether `id` names a device that is present now (`CM_Locate_DevNodeW` without
/// phantoms).
pub fn is_present(id: &DeviceId) -> Result<bool, PlatformError> {
    Ok(cfgmgr::locate(&id.0, false)
        .map_err(PlatformError::from)?
        .is_some())
}

/// The device's problem code, `None` when it has none or is not present (health check
/// after an install, 12.1 step 11).
pub fn problem_code(id: &DeviceId) -> Option<u32> {
    let devinst = cfgmgr::locate(&id.0, false).ok()??;
    let status = cfgmgr::property(devinst, &DEVPKEY_Device_DevNodeStatus)
        .ok()??
        .u32("DevNodeStatus")?;
    if status & DN_HAS_PROBLEM == 0 {
        return None;
    }
    cfgmgr::property(devinst, &DEVPKEY_Device_ProblemCode)
        .ok()??
        .u32_or_i32("ProblemCode")
}

/// The INF of `id`'s driver now (`DEVPKEY_Device_DriverInfPath`).
pub fn current_driver_inf(id: &DeviceId) -> Option<String> {
    driver_inf(&id.0)
}

/// Pure. Devices whose driver INF became `published` between the two snapshots, split
/// into the selected ones and the others.
pub fn moved_devices(
    before: &[(DeviceId, Option<String>)],
    after: &[(DeviceId, Option<String>)],
    published: &str,
    selected: &[DeviceId],
) -> (Vec<DeviceId>, Vec<DeviceId>) {
    let mut updated = Vec::new();
    let mut also = Vec::new();
    for (id, inf) in after {
        let now = inf
            .as_deref()
            .is_some_and(|i| i.eq_ignore_ascii_case(published));
        let was = before
            .iter()
            .find(|(b, _)| b.0.eq_ignore_ascii_case(&id.0))
            .and_then(|(_, i)| i.as_deref())
            .is_some_and(|i| i.eq_ignore_ascii_case(published));
        if now && !was {
            if selected.iter().any(|s| s.0.eq_ignore_ascii_case(&id.0)) {
                updated.push(id.clone());
            } else {
                also.push(id.clone());
            }
        }
    }
    (updated, also)
}

/// Pure. The report after `DiInstallDriverW` returned TRUE, from what the post-processing
/// could find out. A step that failed leaves its part empty instead of failing the
/// install: no published name (`published_inf: None`) when `SetupCopyOEMInfW` could not
/// name the package, and no moved devices when the second device read failed. The helper
/// reads the devices again itself and treats a missing name as an install it could not
/// finish checking (ARCHITECTURE.md 12.1 steps 7 and 8).
pub fn installed_report(
    before: &[(DeviceId, Option<String>)],
    published: Result<Option<String>, PlatformError>,
    after: Result<Vec<(DeviceId, Option<String>)>, PlatformError>,
    selected: &[DeviceId],
    reboot_required: bool,
) -> InstallReport {
    let published = match published {
        Ok(Some(name)) => Some(name),
        Ok(None) => {
            tracing::error!(
                "the installed package was not in the driver store; the copy SetupCopyOEMInfW added was removed again"
            );
            None
        }
        Err(e) => {
            tracing::error!(error = %e, "the installed package could not be named");
            None
        }
    };
    let (devices_updated, also_updated) = match (&published, after) {
        (Some(name), Ok(after)) => moved_devices(before, &after, name, selected),
        (_, Err(e)) => {
            tracing::error!(error = %e, "the devices could not be read after the install");
            (Vec::new(), Vec::new())
        }
        (None, Ok(_)) => (Vec::new(), Vec::new()),
    };
    InstallReport {
        published_inf: published,
        devices_updated,
        also_updated,
        reboot_required,
    }
}

/// Pure. Devices whose driver INF changed away from `published`.
pub fn left_package(
    before: &[(DeviceId, Option<String>)],
    after: &[(DeviceId, Option<String>)],
    published: &str,
) -> Vec<DeviceId> {
    before
        .iter()
        .filter(|(_, inf)| {
            inf.as_deref()
                .is_some_and(|i| i.eq_ignore_ascii_case(published))
        })
        .filter(|(id, _)| {
            !after
                .iter()
                .find(|(a, _)| a.0.eq_ignore_ascii_case(&id.0))
                .and_then(|(_, i)| i.as_deref())
                .is_some_and(|i| i.eq_ignore_ascii_case(published))
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Stages `inf` with `SP_COPY_NOOVERWRITE` and returns its published name, and whether
/// this call added it (`false`: it was in the store already).
fn copy_oem_inf(inf: &Path) -> Result<(String, bool), PlatformError> {
    let source = path_to_wide(inf);
    let mut dest = [0u16; 260];
    let mut component = windows::core::PWSTR::null();
    // SAFETY: `source` is NUL-terminated; no media location; `dest` gives the buffer and
    // length; `component` receives a pointer into `dest`.
    let result = unsafe {
        SetupCopyOEMInfW(
            PCWSTR(source.as_ptr()),
            PCWSTR::null(),
            SPOST_NONE,
            SP_COPY_NOOVERWRITE,
            Some(&mut dest),
            None,
            Some(&mut component),
        )
    };
    let added = match result {
        Ok(()) => true,
        Err(e) if win32_code(&e) == ERROR_FILE_EXISTS => false,
        Err(e) => return Err(platform_error("SetupCopyOEMInfW", &e)),
    };
    let full = PathBuf::from(from_wide(&dest));
    let name = full
        .file_name()
        .and_then(OsStr::to_str)
        .filter(|n| is_third_party_inf(n))
        .ok_or_else(|| invalid("SetupCopyOEMInfW", "no published INF name was returned"))?
        .to_owned();
    Ok((name, added))
}

/// The published name of a package already in the driver store, without adding it.
/// `Ok(None)` when it was not in the store; then the copy this probe staged is removed
/// again before returning.
pub fn published_name(inf: &Path) -> Result<Option<String>, PlatformError> {
    let (name, added) = copy_oem_inf(inf)?;
    if added {
        uninstall_oem_inf(&name)?;
        return Ok(None);
    }
    Ok(Some(name))
}

fn uninstall_oem_inf(name: &str) -> Result<(), PlatformError> {
    let wide = to_wide(name);
    // SAFETY: `wide` is a NUL-terminated bare INF name; flags 0 (no force); no reserved.
    let ok = unsafe { SetupUninstallOEMInfW(PCWSTR(wide.as_ptr()), 0, None) };
    if ok.as_bool() {
        Ok(())
    } else {
        // SAFETY: no preconditions; read right after the failed call.
        let code = unsafe { GetLastError() }.0;
        Err(PlatformError {
            api: "SetupUninstallOEMInfW",
            code,
            message: format!("cannot remove {name} from the driver store"),
        })
    }
}

/// A device information set holding one device, destroyed on drop.
struct OneDevice {
    set: HDEVINFO,
    data: SP_DEVINFO_DATA,
}

impl Drop for OneDevice {
    fn drop(&mut self) {
        // SAFETY: created by SetupDiCreateDeviceInfoList and destroyed once, here.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.set) };
    }
}

impl OneDevice {
    fn open(id: &DeviceId) -> Result<Self, PlatformError> {
        // SAFETY: no class and no window: an empty set.
        let set = unsafe { SetupDiCreateDeviceInfoList(None, None) }
            .map_err(|e| platform_error("SetupDiCreateDeviceInfoList", &e))?;
        let mut this = Self {
            set,
            data: SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            },
        };
        let wide = to_wide(&id.0);
        // SAFETY: the set is open; `wide` is NUL-terminated; `data` names its size.
        unsafe {
            SetupDiOpenDeviceInfoW(
                this.set,
                PCWSTR(wide.as_ptr()),
                None,
                0,
                Some(&mut this.data),
            )
        }
        .map_err(|e| platform_error("SetupDiOpenDeviceInfoW", &e))?;
        Ok(this)
    }

    /// The node of `inf` (a full path, the only INF enumerated) whose `DriverVer` is
    /// `recorded` (12.4 method 2), the best-ranked one if several are. No other node is
    /// taken: without a match this fails, and the helper goes on to the next method.
    fn node_from(
        &self,
        inf: &Path,
        recorded: (DriverVersion, DriverDate),
    ) -> Result<SP_DRVINFO_DATA_V2_W, PlatformError> {
        let mut params = SP_DEVINSTALL_PARAMS_W {
            cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
            ..Default::default()
        };
        // SAFETY: the set is open, `data` names its device; `params` names its size.
        unsafe { SetupDiGetDeviceInstallParamsW(self.set, Some(&self.data), &mut params) }
            .map_err(|e| platform_error("SetupDiGetDeviceInstallParamsW", &e))?;
        let path = path_to_wide(inf);
        if path.len() > params.DriverPath.len() {
            return Err(invalid(
                "SetupDiSetDeviceInstallParamsW",
                "INF path longer than MAX_PATH",
            ));
        }
        params.Flags |= DI_ENUMSINGLEINF;
        params.DriverPath = [0; 260];
        params.DriverPath[..path.len()].copy_from_slice(&path);
        // SAFETY: as above.
        unsafe { SetupDiSetDeviceInstallParamsW(self.set, Some(&self.data), &params) }
            .map_err(|e| platform_error("SetupDiSetDeviceInstallParamsW", &e))?;
        let mut data = self.data;
        // SAFETY: the set is open and `data` names its device.
        unsafe { SetupDiBuildDriverInfoList(self.set, Some(&mut data), SPDIT_COMPATDRIVER) }
            .map_err(|e| platform_error("SetupDiBuildDriverInfoList", &e))?;
        let mut nodes = Vec::new();
        for index in 0..4096 {
            let mut info = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            // SAFETY: the list was built; `info` names its size.
            if unsafe {
                SetupDiEnumDriverInfoW(
                    self.set,
                    Some(&self.data),
                    SPDIT_COMPATDRIVER,
                    index,
                    &mut info,
                )
            }
            .is_err()
            {
                break;
            }
            let mut install = SP_DRVINSTALL_PARAMS {
                cbSize: size_of::<SP_DRVINSTALL_PARAMS>() as u32,
                ..Default::default()
            };
            // SAFETY: `info` is a node of this device's list; `install` names its size.
            if unsafe {
                SetupDiGetDriverInstallParamsW(self.set, Some(&self.data), &info, &mut install)
            }
            .is_err()
            {
                continue;
            }
            nodes.push(NodeFacts {
                rank: install.Rank,
                version: version_from_u64(info.DriverVersion),
                date: date_from_filetime(
                    info.DriverDate.dwLowDateTime,
                    info.DriverDate.dwHighDateTime,
                ),
                node: info,
            });
        }
        let found = nodes.len();
        matching_node(nodes, recorded.0, recorded.1).ok_or_else(|| {
            invalid(
                "SetupDiEnumDriverInfoW",
                format!(
                    "none of the {found} driver node(s) of the INF for this device is \
                     version {} ({})",
                    recorded.0, recorded.1
                ),
            )
        })
    }
}

/// One driver node with the facts [`matching_node`] compares.
#[derive(Debug, Clone)]
pub struct NodeFacts<T> {
    pub rank: u32,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    pub node: T,
}

/// Pure (12.4 method 2). Among the nodes of the recorded INF, the best-ranked (lowest
/// rank) one whose version and date equal the recorded ones; `None` when none does. A
/// node with another version or date is never taken, however well it ranks.
pub fn matching_node<T>(
    nodes: Vec<NodeFacts<T>>,
    version: DriverVersion,
    date: DriverDate,
) -> Option<T> {
    nodes
        .into_iter()
        .filter(|n| n.version == Some(version) && n.date == Some(date))
        .min_by_key(|n| n.rank)
        .map(|n| n.node)
}

/// The `DriverVer` of an exported package: the version and date of the driver the backup
/// was made from, which method 2 must install again.
fn recorded_driver(inf: &Path) -> Result<(DriverVersion, DriverDate), PlatformError> {
    let header = crate::infparse::read_inf_header(inf)
        .map_err(|e| invalid("SetupOpenInfFileW", format!("the backup INF: {e}")))?;
    Ok((header.version, header.date))
}

/// `DriverInstaller` for Windows. Elevated only.
#[derive(Debug, Clone, Default)]
pub struct WindowsDriverInstaller;

impl WindowsDriverInstaller {
    pub fn new() -> Self {
        Self
    }
}

fn last_error(api: &'static str, message: &str) -> PlatformError {
    // SAFETY: no preconditions; called right after the failed call.
    let code = unsafe { GetLastError() }.0;
    PlatformError {
        api,
        code,
        message: message.into(),
    }
}

/// Pure. The single INF pnputil exported, among the INF files found under the export
/// directory.
pub fn single_export(infs: Vec<PathBuf>) -> Result<PathBuf, String> {
    match infs.len() {
        1 => Ok(infs.into_iter().next().unwrap_or_default()),
        0 => Err("pnputil exported no INF".into()),
        n => Err(format!("pnputil exported {n} INF files; expected one")),
    }
}

fn find_infs(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() && !kind.is_symlink() && depth > 0 {
            find_infs(&path, depth - 1, out);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("inf"))
        {
            out.push(path);
        }
    }
}

impl DriverInstaller for WindowsDriverInstaller {
    fn export_package(
        &self,
        published_inf: &str,
        dest_dir: &Path,
    ) -> Result<PathBuf, InstallError> {
        if !is_third_party_inf(published_inf) {
            return Err(InstallError::Install(invalid(
                "pnputil",
                "only oemN.inf packages are exported",
            )));
        }
        if !dest_dir.is_absolute() || !dest_dir.is_dir() {
            return Err(InstallError::Install(invalid(
                "pnputil",
                "the export folder does not exist",
            )));
        }
        let pnputil = crate::syslib::system_directory()
            .map_err(InstallError::Install)?
            .join("pnputil.exe");
        let output = Command::new(&pnputil)
            .arg("/export-driver")
            .arg(published_inf)
            .arg(dest_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| InstallError::Install(crate::acl::io_error("CreateProcessW", &e)))?;
        if !output.status.success() {
            return Err(InstallError::Install(PlatformError {
                api: "pnputil /export-driver",
                code: output.status.code().map_or(u32::MAX, |c| c as u32),
                message: String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .chars()
                    .take(400)
                    .collect(),
            }));
        }
        let mut infs = Vec::new();
        find_infs(dest_dir, 3, &mut infs);
        single_export(infs).map_err(|m| InstallError::Install(invalid("pnputil /export-driver", m)))
    }

    fn install(
        &self,
        inf_path: &Path,
        devices: &[DeviceId],
    ) -> Result<InstallReport, InstallError> {
        if !inf_path.is_absolute() || !inf_path.is_file() {
            return Err(InstallError::Install(invalid(
                "DiInstallDriverW",
                "the INF path is not an existing absolute path",
            )));
        }
        let newdev = NewDev::get().map_err(InstallError::Install)?;
        let before = present_driver_infs().map_err(InstallError::Install)?;
        let inf = path_to_wide(inf_path);
        let mut reboot = BOOL(0);
        // SAFETY: no window; `inf` is NUL-terminated and outlives the call; flags 0 (no
        // DIIRFLAG_FORCE_INF); `reboot` is a valid out pointer.
        let ok = unsafe {
            (newdev.DiInstallDriverW)(HWND::default(), PCWSTR(inf.as_ptr()), 0, &mut reboot)
        };
        if !ok.as_bool() {
            let e = last_error("DiInstallDriverW", "the driver package was not installed");
            if e.code == ERROR_NO_MORE_ITEMS {
                return Err(InstallError::NotBetter);
            }
            return Err(InstallError::Install(e));
        }
        // From here on the package is installed: nothing below may turn that into an error,
        // or the helper would treat installed devices as unchanged and drop their backups.
        let report = installed_report(
            &before,
            published_name(inf_path),
            present_driver_infs(),
            devices,
            reboot.as_bool(),
        );
        tracing::info!(published = ?report.published_inf, updated = report.devices_updated.len(), also = report.also_updated.len(), reboot = report.reboot_required, "driver package installed");
        Ok(report)
    }

    fn rollback(
        &self,
        device: &DeviceId,
        method: &RollbackMethod,
    ) -> Result<InstallReport, InstallError> {
        let newdev = NewDev::get().map_err(InstallError::Rollback)?;
        let before = present_driver_infs().map_err(InstallError::Rollback)?;
        let old_inf = before
            .iter()
            .find(|(id, _)| id.0.eq_ignore_ascii_case(&device.0))
            .and_then(|(_, inf)| inf.clone());
        let mut reboot = BOOL(0);
        let mut published = None;
        match method {
            RollbackMethod::WindowsBackup => {
                let one = OneDevice::open(device).map_err(InstallError::Rollback)?;
                // SAFETY: the set is open and `data` names its device; no window; no UI;
                // `reboot` is a valid out pointer.
                let ok = unsafe {
                    (newdev.DiRollbackDriver)(
                        one.set,
                        &one.data,
                        HWND::default(),
                        ROLLBACK_FLAG_NO_UI,
                        &mut reboot,
                    )
                };
                if !ok.as_bool() {
                    return Err(InstallError::Rollback(last_error(
                        "DiRollbackDriver",
                        "Windows could not roll back the driver",
                    )));
                }
            }
            RollbackMethod::ExportedPackage { inf_path } => {
                if !inf_path.is_absolute() || !inf_path.is_file() {
                    return Err(InstallError::Rollback(invalid(
                        "SetupCopyOEMInfW",
                        "the exported package is missing",
                    )));
                }
                // Read before the store changes: a backup without a usable DriverVer is not used.
                let recorded = recorded_driver(inf_path).map_err(InstallError::Rollback)?;
                let (name, _) = copy_oem_inf(inf_path).map_err(InstallError::Rollback)?;
                let store_inf = published_path(&name).map_err(InstallError::Rollback)?;
                reboot = install_node(device, &store_inf, recorded)
                    .map_err(InstallError::Rollback)?
                    .into();
                published = Some(name);
            }
            RollbackMethod::RemoveNewPackage { published_inf } => {
                reboot = uninstall_driver(published_inf)
                    .map_err(InstallError::Rollback)?
                    .into();
            }
        }
        let after = present_driver_infs().map_err(InstallError::Rollback)?;
        let changed: Vec<DeviceId> = match (method, &old_inf) {
            (RollbackMethod::RemoveNewPackage { published_inf }, _) => {
                left_package(&before, &after, published_inf)
            }
            (_, Some(old)) => left_package(&before, &after, old),
            (_, None) => Vec::new(),
        };
        let (devices_updated, also_updated): (Vec<_>, Vec<_>) = changed
            .into_iter()
            .partition(|id| id.0.eq_ignore_ascii_case(&device.0));
        Ok(InstallReport {
            published_inf: published,
            devices_updated,
            also_updated,
            reboot_required: reboot.as_bool(),
        })
    }

    fn delete_package(&self, published_inf: &str, uninstall: bool) -> Result<(), InstallError> {
        published_path(published_inf).map_err(InstallError::Install)?;
        if uninstall {
            uninstall_driver(published_inf)
                .map(|_| ())
                .map_err(InstallError::Install)
        } else {
            uninstall_oem_inf(published_inf).map_err(InstallError::Install)
        }
    }

    fn remove_package(&self, published_inf: &str) -> Result<bool, InstallError> {
        uninstall_driver(published_inf).map_err(InstallError::Install)
    }

    fn reinstall(
        &self,
        device: &DeviceId,
        inf_name: &str,
        version: DriverVersion,
        date: DriverDate,
    ) -> Result<bool, InstallError> {
        let inf = windows_inf_path(inf_name).map_err(InstallError::Install)?;
        if !inf.is_file() {
            return Err(InstallError::Install(invalid(
                "DiInstallDevice",
                "the driver's INF is missing",
            )));
        }
        install_node(device, &inf, (version, date)).map_err(InstallError::Install)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(items: &[(&str, Option<&str>)]) -> Vec<(DeviceId, Option<String>)> {
        items
            .iter()
            .map(|(id, inf)| (DeviceId((*id).into()), inf.map(Into::into)))
            .collect()
    }

    #[test]
    fn moved_devices_are_split_by_selection() {
        let before = snap(&[
            ("A", Some("oem1.inf")),
            ("B", Some("oem2.inf")),
            ("C", Some("oem9.inf")),
            ("D", None),
        ]);
        let after = snap(&[
            ("A", Some("oem9.inf")),
            ("B", Some("OEM9.INF")),
            ("C", Some("oem9.inf")),
            ("D", None),
        ]);
        let (updated, also) = moved_devices(&before, &after, "oem9.inf", &[DeviceId("a".into())]);
        assert_eq!(updated, vec![DeviceId("A".into())]);
        // C was on the package already; it did not move.
        assert_eq!(also, vec![DeviceId("B".into())]);
        assert_eq!(
            left_package(&after, &before, "oem9.inf"),
            vec![DeviceId("A".into()), DeviceId("B".into())]
        );
    }

    #[test]
    fn a_post_processing_failure_never_hides_the_install() {
        let before = snap(&[("A", Some("oem1.inf")), ("B", None)]);
        let after = snap(&[("A", Some("oem9.inf")), ("B", None)]);
        let selected = [DeviceId("A".into())];
        let failed = || PlatformError {
            api: "x",
            code: 5,
            message: "denied".into(),
        };

        let ok = installed_report(
            &before,
            Ok(Some("oem9.inf".into())),
            Ok(after.clone()),
            &selected,
            true,
        );
        assert_eq!(ok.published_inf.as_deref(), Some("oem9.inf"));
        assert_eq!(ok.devices_updated, selected);
        assert!(ok.reboot_required);

        // The name could not be read, or the probe found the package missing: still a
        // report, with no name, for the helper to check.
        for published in [Err(failed()), Ok(None)] {
            let r = installed_report(&before, published, Ok(after.clone()), &selected, false);
            assert_eq!(r.published_inf, None);
            assert!(r.devices_updated.is_empty() && r.also_updated.is_empty());
        }
        // The second device read failed: the name is kept, the moves are left to the helper.
        let r = installed_report(
            &before,
            Ok(Some("oem9.inf".into())),
            Err(failed()),
            &selected,
            false,
        );
        assert_eq!(r.published_inf.as_deref(), Some("oem9.inf"));
        assert!(r.devices_updated.is_empty());
    }

    #[test]
    fn rollback_takes_only_the_node_of_the_recorded_version() {
        let v = |x: u16| DriverVersion([1, 0, 0, x]);
        let d = |day: u8| DriverDate::new(2020, 1, day).expect("date");
        let node = |rank, version, date, name: &'static str| NodeFacts {
            rank,
            version,
            date,
            node: name,
        };
        let nodes = || {
            vec![
                // Best rank, but a newer build than the backup recorded.
                node(0x0000_1000, Some(v(2)), Some(d(2)), "newer"),
                node(0x00FF_2000, Some(v(1)), Some(d(1)), "recorded, worse rank"),
                node(0x00FF_1000, Some(v(1)), Some(d(1)), "recorded"),
                node(0x0000_0001, Some(v(1)), None, "no date"),
            ]
        };
        assert_eq!(matching_node(nodes(), v(1), d(1)), Some("recorded"));
        // Same version on another date is another driver.
        assert_eq!(matching_node(nodes(), v(1), d(3)), None);
        assert_eq!(matching_node(nodes(), v(9), d(1)), None);
        assert_eq!(matching_node::<&str>(vec![], v(1), d(1)), None);
    }

    #[test]
    fn exports_must_yield_one_inf() {
        assert!(single_export(vec![]).is_err());
        assert!(single_export(vec!["a.inf".into(), "b.inf".into()]).is_err());
        assert_eq!(
            single_export(vec!["a.inf".into()]),
            Ok(PathBuf::from("a.inf"))
        );
        assert!(published_path("machine.inf").is_err());
        assert!(published_path(r"..\oem1.inf").is_err());
        // A reinstall takes in-box INFs too, but only by their bare name.
        assert!(
            windows_inf_path("machine.inf")
                .expect("path")
                .ends_with(r"INF\machine.inf")
        );
        for bad in ["", ".inf", r"..\x.inf", "a/b.inf", "C:x.inf", "x.sys"] {
            assert!(windows_inf_path(bad).is_err(), "{bad:?}");
        }
        assert!(
            published_path("oem12.inf")
                .expect("path")
                .ends_with(r"INF\oem12.inf")
        );
    }

    /// Live, read-only: the present-device snapshot and the problem-code read work
    /// unelevated.
    #[test]
    fn device_snapshots_read() {
        let devices = present_driver_infs().expect("devices");
        assert!(!devices.is_empty());
        let (id, _) = &devices[0];
        assert!(is_present(id).expect("present"));
        let _ = problem_code(id);
        assert!(!is_present(&DeviceId(r"ROOT\NO_SUCH_DEVICE\0000".into())).expect("absent"));
    }

    /// Live, read-only: the driver node a reinstall would use exists for the installed
    /// drivers, in-box ones included. Builds driver lists; installs nothing.
    #[test]
    fn installed_drivers_have_the_node_a_reinstall_needs() {
        use crate::WindowsInventory;
        use dm_core::{ipc::ScanOptions, platform::HardwareInventory};
        let devices = WindowsInventory::new()
            .devices(&ScanOptions::default())
            .expect("devices");
        let (mut found, mut tried, mut inbox) = (0, 0, 0);
        for d in devices.iter().filter(|d| d.state.present) {
            let Some((name, version, date)) = d
                .driver
                .as_ref()
                .and_then(|x| Some((x.inf_name.as_str(), x.version?, x.date?)))
            else {
                continue;
            };
            if tried == 40 {
                break;
            }
            tried += 1;
            let inf = windows_inf_path(name).expect("INF path");
            let node = OneDevice::open(&d.id).and_then(|one| one.node_from(&inf, (version, date)));
            match node {
                Ok(_) => {
                    found += 1;
                    inbox += u32::from(!is_third_party_inf(name));
                }
                Err(e) => eprintln!("{} {name}: {e}", d.id.redacted()),
            }
        }
        eprintln!("{found} of {tried} have the node, {inbox} of them in-box");
        assert!(tried == 0 || found * 2 > tried, "{found} of {tried}");
    }

    /// The system-changing paths, for a VM with a test package at `DM_VM_TEST_INF`.
    #[test]
    #[ignore = "VM only: changes the system"]
    fn install_and_remove_a_package() {
        let inf = PathBuf::from(std::env::var("DM_VM_TEST_INF").expect("DM_VM_TEST_INF"));
        let installer = WindowsDriverInstaller::new();
        let report = installer.install(&inf, &[]).expect("install");
        let published = report.published_inf.expect("published");
        let dir = std::env::temp_dir().join("dm-vm-export");
        std::fs::create_dir_all(&dir).expect("mkdir");
        installer.export_package(&published, &dir).expect("export");
        installer.remove_package(&published).expect("remove");
    }
}
