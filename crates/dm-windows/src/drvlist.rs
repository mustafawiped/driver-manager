//! A device's compatible-driver list through SetupAPI, unprivileged and read-only: the
//! common part of the Driver Store source (D24, ARCHITECTURE.md 9.12) and the ranking
//! oracle (10.3). Runs only on the SetupAPI thread (`setupapi_thread`). Never calls a
//! class installer: no `SetupDiCallClassInstaller`, no `DIF_SELECTBESTCOMPATDRV`.

use std::{path::PathBuf, sync::Arc};

use dm_core::{
    error::PlatformError,
    ids::redact_device_id,
    rank::{DriverRank, SelectionKey},
    version::{DriverDate, DriverVersion},
};
use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                HDEVINFO, SETUP_DI_DEVICE_INSTALL_FLAGS, SETUP_DI_DEVICE_INSTALL_FLAGS_EX,
                SP_DEVINFO_DATA, SP_DEVINSTALL_PARAMS_W, SP_DRVINFO_DATA_V2_W,
                SP_DRVINFO_DETAIL_DATA_W, SP_DRVINSTALL_PARAMS, SPDIT_COMPATDRIVER,
                SetupDiBuildDriverInfoList, SetupDiCreateDeviceInfoList,
                SetupDiDestroyDeviceInfoList, SetupDiEnumDriverInfoW,
                SetupDiGetDeviceInstallParamsW, SetupDiGetDriverInfoDetailW,
                SetupDiGetDriverInstallParamsW, SetupDiOpenDeviceInfoW,
                SetupDiSetDeviceInstallParamsW,
            },
            Properties::{
                DEVPKEY_Device_CompatibleIds, DEVPKEY_Device_DriverInfPath,
                DEVPKEY_Device_DriverInfSection, DEVPKEY_Device_HardwareIds,
            },
        },
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS},
    },
    core::PCWSTR,
};

use crate::{
    cfgmgr::{self, DEVPROPKEY},
    devprop::filetime_to_date,
    setupapi_thread::CancelSlot,
    wide::{from_wide, to_wide},
};

/// `DNF_EXCLUDEFROMLIST`: the INF marks the entry `ExcludeFromSelect`. That only hides it from
/// manual selection; Windows still installs it automatically (127 of 195 installed nodes on
/// the test PC carry it), so it does not make a node excluded.
#[cfg(test)]
const DNF_EXCLUDEFROMLIST: u32 = 0x0000_0004;
/// `DNF_BAD_DRIVER`: Windows will not use the node.
pub(crate) const DNF_BAD_DRIVER: u32 = 0x0000_0800;
/// `DNF_INSTALLEDDRIVER`: the node is the device's current driver.
pub(crate) const DNF_INSTALLEDDRIVER: u32 = 0x0004_0000;

/// `ERROR_CANCELLED`, as SetupAPI reports a search stopped by
/// `SetupDiCancelDriverInfoSearch`.
const ERROR_CANCELLED: u32 = 1223;

/// The Win32 code of a failed call: `HRESULT_FROM_WIN32` values (0x8007xxxx) are unwrapped,
/// SetupAPI's own 0xE... codes and other HRESULTs stay as they are.
pub(crate) fn win32_code(e: &windows::core::Error) -> u32 {
    let hr = e.code().0 as u32;
    if hr & 0xFFFF_0000 == 0x8007_0000 {
        hr & 0xFFFF
    } else {
        hr
    }
}

pub(crate) fn platform_error(api: &'static str, e: &windows::core::Error) -> PlatformError {
    PlatformError {
        api,
        code: win32_code(e),
        message: e.message(),
    }
}

/// What a device's own properties say, for matched IDs and the installed node.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeviceIds {
    pub hardware_ids: Vec<String>,
    pub compatible_ids: Vec<String>,
    /// `DEVPKEY_Device_DriverInfPath`: the installed INF's name, such as `oem42.inf`.
    pub inf_name: Option<String>,
    pub inf_section: Option<String>,
}

impl DeviceIds {
    /// Reads the device's IDs and installed-driver keys through CfgMgr32. `None` when the
    /// device node does not exist.
    pub(crate) fn read(instance_id: &str) -> Result<Option<Self>, PlatformError> {
        let Some(devinst) = cfgmgr::locate(instance_id, true)? else {
            return Ok(None);
        };
        let get = |key: &DEVPROPKEY, name: &str| match cfgmgr::property(devinst, key) {
            Ok(value) => value,
            Err(e) => {
                tracing::debug!(
                    device_id = %redact_device_id(instance_id),
                    property = name,
                    cr = e.cr,
                    "device property unreadable"
                );
                None
            }
        };
        let strings = |key: &DEVPROPKEY, name: &str| {
            get(key, name)
                .and_then(|p| p.string_list(name))
                .unwrap_or_default()
        };
        let string = |key: &DEVPROPKEY, name: &str| get(key, name).and_then(|p| p.string(name));
        Ok(Some(Self {
            hardware_ids: strings(&DEVPKEY_Device_HardwareIds, "HardwareIds"),
            compatible_ids: strings(&DEVPKEY_Device_CompatibleIds, "CompatibleIds"),
            inf_name: string(&DEVPKEY_Device_DriverInfPath, "DriverInfPath"),
            inf_section: string(&DEVPKEY_Device_DriverInfSection, "DriverInfSection"),
        }))
    }

    /// The device's own ID that `rank` says matched.
    pub(crate) fn matched_id(&self, rank: DriverRank) -> Option<String> {
        rank.matched_id(&self.hardware_ids, &self.compatible_ids)
            .map(str::to_owned)
    }
}

/// One driver node as SetupAPI reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawNode {
    pub description: Option<String>,
    pub manufacturer: Option<String>,
    pub provider: Option<String>,
    pub date: Option<DriverDate>,
    pub version: Option<DriverVersion>,
    pub rank: DriverRank,
    /// `SP_DRVINSTALL_PARAMS.Flags` (`DNF_*`).
    pub flags: u32,
    pub inf_path: PathBuf,
    pub inf_section: Option<String>,
    /// The INF entry's own hardware ID (`SP_DRVINFO_DETAIL_DATA_W.HardwareID`).
    pub inf_hardware_id: Option<String>,
}

impl RawNode {
    pub(crate) fn key(&self) -> SelectionKey {
        SelectionKey {
            rank: self.rank,
            date: self.date,
            version: self.version,
        }
    }

    /// Windows will not use the node (`DNF_BAD_DRIVER`). `ExcludeFromSelect` does not count.
    pub(crate) fn excluded(&self) -> bool {
        self.flags & DNF_BAD_DRIVER != 0
    }

    /// The node is the device's current driver: SetupAPI flags it, or its INF name and
    /// section are the device's own `DriverInfPath` and `DriverInfSection`.
    pub(crate) fn is_installed(&self, device: &DeviceIds) -> bool {
        if self.flags & DNF_INSTALLEDDRIVER != 0 {
            return true;
        }
        let name = self.inf_path.file_name().and_then(|n| n.to_str());
        match (
            name,
            &device.inf_name,
            &self.inf_section,
            &device.inf_section,
        ) {
            (Some(name), Some(inf), Some(section), Some(installed)) => {
                name.eq_ignore_ascii_case(inf) && section.eq_ignore_ascii_case(installed)
            }
            _ => false,
        }
    }
}

/// Splits `SP_DRVINFO_DATA_V2_W.DriverVersion` (`DWORDLONG`, major in the high word).
/// 0 means the INF gave none.
pub(crate) fn version_from_u64(v: u64) -> Option<DriverVersion> {
    (v != 0).then_some(DriverVersion([
        (v >> 48) as u16,
        (v >> 32) as u16,
        (v >> 16) as u16,
        v as u16,
    ]))
}

/// `SP_DRVINFO_DATA_V2_W.DriverDate`; 0 means the INF gave none.
pub(crate) fn date_from_filetime(low: u32, high: u32) -> Option<DriverDate> {
    let ticks = (u64::from(high) << 32) | u64::from(low);
    if ticks == 0 {
        None
    } else {
        filetime_to_date(ticks)
    }
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// A device information set holding one device. Destroying it also frees its driver lists.
pub(crate) struct DeviceSet {
    set: HDEVINFO,
    data: SP_DEVINFO_DATA,
    slot: Option<Arc<CancelSlot>>,
}

impl Drop for DeviceSet {
    fn drop(&mut self) {
        if let Some(slot) = &self.slot {
            slot.disarm();
        }
        // SAFETY: `self.set` was created by SetupDiCreateDeviceInfoList, is used by this
        // thread only, and is destroyed exactly once, here, after the cancel slot no longer
        // names it.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.set) };
    }
}

impl DeviceSet {
    /// Opens `instance_id` in a new, empty device information set. With `slot`, a watchdog
    /// can cancel the driver search on it.
    pub(crate) fn open(
        instance_id: &str,
        slot: Option<Arc<CancelSlot>>,
    ) -> Result<Self, PlatformError> {
        // SAFETY: no class GUID and no window: an empty set for any class.
        let set = unsafe { SetupDiCreateDeviceInfoList(None, None) }
            .map_err(|e| platform_error("SetupDiCreateDeviceInfoList", &e))?;
        let mut this = Self {
            set,
            data: SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            },
            slot,
        };
        if let Some(slot) = &this.slot {
            slot.arm(set);
        }
        let id = to_wide(instance_id);
        // SAFETY: `this.set` is open; `id` is NUL-terminated and outlives the call; no
        // window; no open flags; `this.data` is writable and its `cbSize` names its size.
        unsafe {
            SetupDiOpenDeviceInfoW(this.set, PCWSTR(id.as_ptr()), None, 0, Some(&mut this.data))
        }
        .map_err(|e| platform_error("SetupDiOpenDeviceInfoW", &e))?;
        Ok(this)
    }

    /// Changes the device's install parameters before the driver list is built.
    pub(crate) fn set_install_params(
        &self,
        flags: SETUP_DI_DEVICE_INSTALL_FLAGS,
        flags_ex: SETUP_DI_DEVICE_INSTALL_FLAGS_EX,
        driver_path: Option<&[u16]>,
    ) -> Result<(), PlatformError> {
        let mut params = SP_DEVINSTALL_PARAMS_W {
            cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
            ..Default::default()
        };
        // SAFETY: `self.set` is open and `self.data` names its device; `params` is
        // writable and its `cbSize` names its size.
        unsafe { SetupDiGetDeviceInstallParamsW(self.set, Some(&self.data), &mut params) }
            .map_err(|e| platform_error("SetupDiGetDeviceInstallParamsW", &e))?;
        params.Flags |= flags;
        params.FlagsEx |= flags_ex;
        if let Some(path) = driver_path {
            // The caller checked the length; a path that does not fit (with its NUL) is
            // refused here too rather than cut.
            if path.len() >= params.DriverPath.len() {
                return Err(PlatformError {
                    api: "SetupDiSetDeviceInstallParamsW",
                    code: ERROR_FILENAME_EXCED_RANGE,
                    message: "INF path longer than MAX_PATH".into(),
                });
            }
            params.DriverPath = [0; 260];
            params.DriverPath[..path.len()].copy_from_slice(path);
        }
        // SAFETY: as above; `params` came from the Get call and keeps its `cbSize`.
        unsafe { SetupDiSetDeviceInstallParamsW(self.set, Some(&self.data), &params) }
            .map_err(|e| platform_error("SetupDiSetDeviceInstallParamsW", &e))
    }

    /// Builds the compatible-driver list. A cancelled search fails with
    /// `ERROR_CANCELLED`.
    pub(crate) fn build_compatible_list(&self) -> Result<(), PlatformError> {
        if self.slot.as_ref().is_some_and(|s| s.is_cancelled()) {
            return Err(PlatformError {
                api: "SetupDiBuildDriverInfoList",
                code: ERROR_CANCELLED,
                message: "cancelled before the search started".into(),
            });
        }
        let mut data = self.data;
        // SAFETY: `self.set` is open and `data` names its device; the driver type is
        // documented. The call may be cancelled from the watchdog thread.
        let built =
            unsafe { SetupDiBuildDriverInfoList(self.set, Some(&mut data), SPDIT_COMPATDRIVER) };
        built.map_err(|e| platform_error("SetupDiBuildDriverInfoList", &e))
    }

    /// Every node of the compatible-driver list, in SetupAPI's order. Stops early, with
    /// `ERROR_CANCELLED`, when the slot was cancelled.
    pub(crate) fn nodes(&self) -> Result<Vec<RawNode>, PlatformError> {
        let mut nodes = Vec::new();
        for index in 0.. {
            if self.slot.as_ref().is_some_and(|s| s.is_cancelled()) {
                return Err(PlatformError {
                    api: "SetupDiEnumDriverInfoW",
                    code: ERROR_CANCELLED,
                    message: "cancelled".into(),
                });
            }
            let mut info = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            // SAFETY: `self.set` is open and `self.data` names its device, whose
            // compatible-driver list was built; `info` is writable and its `cbSize` names
            // its size.
            let found = unsafe {
                SetupDiEnumDriverInfoW(
                    self.set,
                    Some(&self.data),
                    SPDIT_COMPATDRIVER,
                    index,
                    &mut info,
                )
            };
            if let Err(e) = found {
                if win32_code(&e) == ERROR_NO_MORE_ITEMS.0 {
                    break;
                }
                return Err(platform_error("SetupDiEnumDriverInfoW", &e));
            }
            nodes.push(self.node(&info)?);
        }
        Ok(nodes)
    }

    fn node(&self, info: &SP_DRVINFO_DATA_V2_W) -> Result<RawNode, PlatformError> {
        let mut params = SP_DRVINSTALL_PARAMS {
            cbSize: size_of::<SP_DRVINSTALL_PARAMS>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a node of this device's list; `params` is writable and its
        // `cbSize` names its size.
        unsafe { SetupDiGetDriverInstallParamsW(self.set, Some(&self.data), info, &mut params) }
            .map_err(|e| platform_error("SetupDiGetDriverInstallParamsW", &e))?;
        let detail = self.detail(info)?;
        Ok(RawNode {
            description: non_empty(from_wide(&info.Description)),
            manufacturer: non_empty(from_wide(&info.MfgName)),
            provider: non_empty(from_wide(&info.ProviderName)),
            date: date_from_filetime(
                info.DriverDate.dwLowDateTime,
                info.DriverDate.dwHighDateTime,
            ),
            version: version_from_u64(info.DriverVersion),
            rank: DriverRank(params.Rank),
            flags: params.Flags.0,
            inf_path: PathBuf::from(detail.inf_file),
            inf_section: non_empty(detail.section),
            inf_hardware_id: non_empty(detail.hardware_id),
        })
    }

    fn detail(&self, info: &SP_DRVINFO_DATA_V2_W) -> Result<Detail, PlatformError> {
        let fixed = size_of::<SP_DRVINFO_DETAIL_DATA_W>();
        let mut required = 0u32;
        // SAFETY: size query: no buffer and size 0; `required` is a valid out pointer;
        // `info` is a node of this device's list.
        let sized = unsafe {
            SetupDiGetDriverInfoDetailW(
                self.set,
                Some(&self.data),
                info,
                None,
                0,
                Some(&mut required),
            )
        };
        if let Err(e) = sized
            && win32_code(&e) != ERROR_INSUFFICIENT_BUFFER.0
        {
            return Err(platform_error("SetupDiGetDriverInfoDetailW", &e));
        }
        let bytes = (required as usize).max(fixed);
        // u64 storage keeps the structure's 8-byte alignment.
        let mut buf = vec![0u64; bytes.div_ceil(8)];
        let detail = buf.as_mut_ptr().cast::<SP_DRVINFO_DETAIL_DATA_W>();
        // SAFETY: `buf` holds at least `fixed` bytes, aligned for the structure; writing
        // `cbSize` (the fixed size, as the API requires) initialises the header.
        unsafe { (*detail).cbSize = fixed as u32 };
        // SAFETY: `detail` points to `bytes` writable bytes whose `cbSize` is set; `info`
        // is a node of this device's list; the required size is not asked again.
        unsafe {
            SetupDiGetDriverInfoDetailW(
                self.set,
                Some(&self.data),
                info,
                Some(detail),
                bytes as u32,
                None,
            )
        }
        .map_err(|e| platform_error("SetupDiGetDriverInfoDetailW", &e))?;
        // SAFETY: the call filled the structure; the fixed fields are in bounds.
        let (section, inf_file) = unsafe {
            (
                from_wide(&(*detail).SectionName),
                from_wide(&(*detail).InfFileName),
            )
        };
        // The INF entry's hardware ID starts at `HardwareID` and runs to its NUL, inside
        // the `bytes` the call filled.
        let offset = std::mem::offset_of!(SP_DRVINFO_DETAIL_DATA_W, HardwareID);
        let units = bytes.saturating_sub(offset) / 2;
        // SAFETY: `offset + 2 * units <= bytes`, all inside `buf`, which outlives the slice;
        // u16 alignment holds because the offset is even.
        let ids = unsafe {
            std::slice::from_raw_parts(buf.as_ptr().cast::<u8>().add(offset).cast::<u16>(), units)
        };
        Ok(Detail {
            section,
            inf_file,
            hardware_id: from_wide(ids),
        })
    }
}

#[cfg(test)]
impl DeviceSet {
    pub(crate) fn handle_for_test(&self) -> HDEVINFO {
        self.set
    }

    pub(crate) fn data_for_test(&self) -> SP_DEVINFO_DATA {
        self.data
    }
}

/// `ERROR_FILENAME_EXCED_RANGE`.
pub(crate) const ERROR_FILENAME_EXCED_RANGE: u32 = 206;

struct Detail {
    section: String,
    inf_file: String,
    hardware_id: String,
}

/// Sorts nodes best first by the Windows rule (lower rank, then newer date, then higher
/// version). Stable, so equal keys keep SetupAPI's order.
pub(crate) fn sort_best_first(nodes: &mut [RawNode]) {
    nodes.sort_by(|a, b| a.key().preference(&b.key()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_split_into_four_words() {
        assert_eq!(version_from_u64(0), None);
        let v = 0x000A_0000_65F4_0001_u64;
        assert_eq!(version_from_u64(v), Some(DriverVersion([10, 0, 26100, 1])));
        assert_eq!(
            version_from_u64(u64::MAX),
            Some(DriverVersion([u16::MAX; 4]))
        );
    }

    #[test]
    fn filetimes_of_zero_are_absent() {
        assert_eq!(date_from_filetime(0, 0), None);
        // 2006-06-21, the date of most in-box INFs.
        let ticks: u64 = 127_953_216_000_000_000;
        assert_eq!(
            date_from_filetime(ticks as u32, (ticks >> 32) as u32),
            DriverDate::new(2006, 6, 21)
        );
    }

    #[test]
    fn hresults_from_win32_unwrap() {
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_0103_u32 as i32));
        assert_eq!(win32_code(&e), 0x103);
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0xE000_0203_u32 as i32));
        assert_eq!(win32_code(&e), 0xE000_0203);
    }

    fn node(rank: u32, date: Option<DriverDate>, version: Option<[u16; 4]>) -> RawNode {
        RawNode {
            description: None,
            manufacturer: None,
            provider: None,
            date,
            version: version.map(DriverVersion),
            rank: DriverRank(rank),
            flags: 0,
            inf_path: PathBuf::from(r"C:\Windows\INF\x.inf"),
            inf_section: Some("S".into()),
            inf_hardware_id: None,
        }
    }

    #[test]
    fn nodes_sort_by_rank_then_date_then_version() {
        let old = DriverDate::new(2020, 1, 1);
        let new = DriverDate::new(2024, 1, 1);
        let mut nodes = vec![
            node(0xFF_2001, new, Some([9, 0, 0, 0])),
            node(0xFF_0001, old, Some([1, 0, 0, 0])),
            node(0xFF_0001, new, Some([1, 0, 0, 0])),
            node(0xFF_0001, new, Some([2, 0, 0, 0])),
            node(0xFF_0001, None, None),
        ];
        sort_best_first(&mut nodes);
        let order: Vec<_> = nodes
            .iter()
            .map(|n| (n.rank.0, n.date, n.version.map(|v| v.0[0])))
            .collect();
        assert_eq!(
            order,
            vec![
                (0xFF_0001, new, Some(2)),
                (0xFF_0001, new, Some(1)),
                (0xFF_0001, old, Some(1)),
                (0xFF_0001, None, None),
                (0xFF_2001, new, Some(9)),
            ]
        );
    }

    #[test]
    fn installed_nodes_are_found_by_flag_or_by_inf_and_section() {
        let device = DeviceIds {
            inf_name: Some("OEM7.inf".into()),
            inf_section: Some("Install_NT".into()),
            ..Default::default()
        };
        let mut n = node(0, None, None);
        n.inf_path = PathBuf::from(r"C:\Windows\INF\oem7.inf");
        n.inf_section = Some("install_nt".into());
        assert!(n.is_installed(&device));
        n.inf_section = Some("Other".into());
        assert!(!n.is_installed(&device));
        n.flags = DNF_INSTALLEDDRIVER;
        assert!(n.is_installed(&device));
        assert!(!n.excluded());
        n.flags = DNF_EXCLUDEFROMLIST;
        assert!(!n.excluded());
        n.flags = DNF_BAD_DRIVER;
        assert!(n.excluded());
    }

    #[test]
    fn matched_ids_come_from_the_rank() {
        let device = DeviceIds {
            hardware_ids: vec!["PCI\\A".into(), "PCI\\B".into()],
            compatible_ids: vec!["PCI\\CC_02".into()],
            ..Default::default()
        };
        assert_eq!(
            device.matched_id(DriverRank(0x00FF_0001)).as_deref(),
            Some("PCI\\B")
        );
        assert_eq!(
            device.matched_id(DriverRank(0x00FF_2000)).as_deref(),
            Some("PCI\\CC_02")
        );
        assert_eq!(device.matched_id(DriverRank(0x00FF_5000)), None);
    }
}
