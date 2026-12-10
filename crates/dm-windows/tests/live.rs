//! Live checks against the PC that runs the tests: unprivileged and read-only.

#![cfg(windows)]

use dm_core::{
    ipc::ScanOptions, platform::HardwareInventory, signature::SignatureKind, system::Arch,
};
use dm_windows::WindowsInventory;

#[test]
fn lists_this_pcs_devices_with_drivers_and_signatures() {
    let inventory = WindowsInventory::new();
    let devices = inventory
        .devices(&ScanOptions::default())
        .expect("device scan");

    assert!(devices.len() > 10, "only {} devices", devices.len());
    assert!(
        devices
            .iter()
            .all(|d| !d.id.0.is_empty() && !d.name.is_empty())
    );
    assert!(
        !devices
            .iter()
            .any(|d| d.id.0.eq_ignore_ascii_case(r"HTREE\ROOT\0")),
        "the device tree root is not a device"
    );

    let drivers: Vec<_> = devices.iter().filter_map(|d| d.driver.as_ref()).collect();
    assert!(
        drivers.len() > devices.len() / 2,
        "{} of {} devices have a driver",
        drivers.len(),
        devices.len()
    );

    let unchecked: Vec<_> = drivers
        .iter()
        .filter(|d| d.signature.is_none())
        .map(|d| d.inf_name.as_str())
        .collect();
    assert!(
        unchecked.is_empty(),
        "no signature verdict for {unchecked:?}"
    );
    assert!(
        drivers.iter().any(|d| d.inbox
            && d.signature
                .as_ref()
                .is_some_and(|s| s.kind == SignatureKind::Inbox)),
        "no in-box driver verified as in-box"
    );

    // A second scan reuses the signature cache and returns the same devices.
    let again = inventory
        .devices(&ScanOptions::default())
        .expect("second scan");
    let ids = |list: &[dm_core::device::Device]| {
        let mut ids: Vec<_> = list.iter().map(|d| d.id.0.to_ascii_uppercase()).collect();
        ids.sort();
        ids
    };
    // Devices can arrive or leave between two scans; most stay.
    let (first, second) = (ids(&devices), ids(&again));
    let common = first
        .iter()
        .filter(|id| second.binary_search(id).is_ok())
        .count();
    assert!(
        common * 10 >= first.len() * 9,
        "{common} of {} devices in both scans",
        first.len()
    );
}

#[test]
fn reads_system_identity() {
    let info = WindowsInventory::new().system_info().expect("system info");
    assert!(info.os.build >= 10_240, "build {}", info.os.build);
    assert!(
        info.os.product_name.starts_with("Windows"),
        "{}",
        info.os.product_name
    );
    assert_eq!(info.os.process_arch, Arch::X64);
    assert_eq!(info.managed, info.policy.is_managed());
    assert_eq!(info.read_only, info.os.native_arch != Arch::X64);
}

/// Cross-check (review DA-9): for present devices, reads the same fields through a second
/// API, SetupAPI (`SetupDiGetClassDevsW` + `SetupDiGetDevicePropertyW`), instead of
/// CfgMgr32, and compares the name rule, both ID lists in order, and the INF name, section,
/// version, date, provider, rank and matching ID. Devices that arrive or leave between the
/// two reads are skipped. Ignored by default: run with `-- --include-ignored`.
#[test]
#[ignore = "live cross-check against SetupAPI; run with --include-ignored"]
fn scan_matches_setupapi() {
    use std::collections::HashMap;

    let devices = WindowsInventory::new()
        .devices(&ScanOptions::default())
        .expect("device scan");
    let other = setupapi_view::present_devices();
    assert!(other.len() > 10, "SetupAPI listed only {}", other.len());

    let mut compared = 0usize;
    let mut mismatches = Vec::new();
    let by_id: HashMap<String, &setupapi_view::View> = other
        .iter()
        .map(|v| (v.id.to_ascii_uppercase(), v))
        .collect();
    for device in &devices {
        let Some(view) = by_id.get(&device.id.0.to_ascii_uppercase()) else {
            continue;
        };
        compared += 1;
        let mut check = |field: &str, ours: String, theirs: String| {
            if ours != theirs {
                mismatches.push(format!(
                    "{} {field}: scan {ours:?}, SetupAPI {theirs:?}",
                    device.id.redacted()
                ));
            }
        };
        check("name", device.name.clone(), view.name.clone());
        check(
            "hardware_ids",
            format!("{:?}", device.hardware_ids),
            format!("{:?}", view.hardware_ids),
        );
        check(
            "compatible_ids",
            format!("{:?}", device.compatible_ids),
            format!("{:?}", view.compatible_ids),
        );
        let driver = device.driver.as_ref();
        check(
            "inf_name",
            format!("{:?}", driver.map(|d| &d.inf_name)),
            format!("{:?}", view.inf_name.as_ref()),
        );
        let Some(driver) = driver else {
            continue;
        };
        check(
            "inf_section",
            format!("{:?}", driver.inf_section),
            format!("{:?}", view.inf_section),
        );
        check(
            "version",
            format!("{:?}", driver.version.map(|v| v.to_string())),
            // Normalized through the same pure parser (leading zeros and such).
            format!(
                "{:?}",
                view.version
                    .as_deref()
                    .and_then(|v| v.parse::<dm_core::version::DriverVersion>().ok())
                    .map(|v| v.to_string())
            ),
        );
        check(
            "date",
            format!("{:?}", driver.date.map(|d| d.to_string())),
            format!("{:?}", view.date),
        );
        check(
            "provider",
            format!("{:?}", driver.provider),
            format!("{:?}", view.provider),
        );
        check(
            "rank",
            format!("{:?}", driver.rank.map(|r| r.0)),
            format!("{:?}", view.rank),
        );
        check(
            "matching_device_id",
            format!("{:?}", driver.matching_device_id),
            format!("{:?}", view.matching_device_id),
        );
    }
    assert!(
        compared * 10 >= devices.len() * 9,
        "only {compared} of {} scanned devices found through SetupAPI",
        devices.len()
    );
    assert!(
        mismatches.is_empty(),
        "{} mismatches over {compared} devices:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// An independent reader over SetupAPI, for the cross-check only.
mod setupapi_view {
    use windows::{
        Win32::{
            Devices::{
                DeviceAndDriverInstallation::{
                    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA,
                    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
                    SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW,
                },
                Properties::{
                    DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_CompatibleIds,
                    DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_DriverDate,
                    DEVPKEY_Device_DriverDesc, DEVPKEY_Device_DriverInfPath,
                    DEVPKEY_Device_DriverInfSection, DEVPKEY_Device_DriverProvider,
                    DEVPKEY_Device_DriverRank, DEVPKEY_Device_DriverVersion,
                    DEVPKEY_Device_FriendlyName, DEVPKEY_Device_HardwareIds,
                    DEVPKEY_Device_MatchingDeviceId, DEVPROP_TYPE_FILETIME, DEVPROP_TYPE_STRING,
                    DEVPROP_TYPE_STRING_LIST, DEVPROP_TYPE_UINT32, DEVPROPTYPE,
                },
            },
            Foundation::DEVPROPKEY,
        },
        core::PCWSTR,
    };

    pub struct View {
        pub id: String,
        pub name: String,
        pub hardware_ids: Vec<String>,
        pub compatible_ids: Vec<String>,
        pub inf_name: Option<String>,
        pub inf_section: Option<String>,
        pub version: Option<String>,
        pub date: Option<String>,
        pub provider: Option<String>,
        pub rank: Option<u32>,
        pub matching_device_id: Option<String>,
    }

    struct List(HDEVINFO);

    impl Drop for List {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a device information set from SetupDiGetClassDevsW that
            // nothing else destroys.
            let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
        }
    }

    pub fn present_devices() -> Vec<View> {
        // SAFETY: no class GUID, no enumerator, no window; flags select every present
        // device.
        let set = unsafe {
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        }
        .expect("SetupDiGetClassDevsW");
        let list = List(set);
        let mut out = Vec::new();
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: `list.0` is open; `data` is writable and its `cbSize` names its size.
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut data) }.is_err() {
                break; // ERROR_NO_MORE_ITEMS
            }
            let mut buf = [0u16; 512];
            // SAFETY: `list.0` is open; `data` names one of its elements; the slice
            // carries the buffer length; the required size is not asked for.
            if unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, Some(&mut buf), None) }.is_err()
            {
                continue;
            }
            let id = text(&buf);
            if id.eq_ignore_ascii_case(r"HTREE\ROOT\0") {
                continue;
            }
            let get = |key: &DEVPROPKEY| property(&list, &data, key);
            let string = |key: &DEVPROPKEY| {
                get(key)
                    .filter(|(ty, _)| *ty == DEVPROP_TYPE_STRING)
                    .map(|(_, b)| text(&wide(&b)).trim().to_owned())
                    .filter(|s| !s.is_empty())
            };
            let strings = |key: &DEVPROPKEY| {
                get(key)
                    .filter(|(ty, _)| *ty == DEVPROP_TYPE_STRING_LIST)
                    .map(|(_, b)| {
                        wide(&b)
                            .split(|&c| c == 0)
                            .filter(|s| !s.is_empty())
                            .map(String::from_utf16_lossy)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let name = string(&DEVPKEY_Device_FriendlyName)
                .or_else(|| string(&DEVPKEY_Device_DeviceDesc))
                .or_else(|| string(&DEVPKEY_Device_BusReportedDeviceDesc))
                .or_else(|| string(&DEVPKEY_Device_DriverDesc))
                .unwrap_or_else(|| id.clone());
            out.push(View {
                name,
                hardware_ids: strings(&DEVPKEY_Device_HardwareIds),
                compatible_ids: strings(&DEVPKEY_Device_CompatibleIds),
                inf_name: string(&DEVPKEY_Device_DriverInfPath),
                inf_section: string(&DEVPKEY_Device_DriverInfSection),
                version: string(&DEVPKEY_Device_DriverVersion),
                date: get(&DEVPKEY_Device_DriverDate)
                    .filter(|(ty, b)| *ty == DEVPROP_TYPE_FILETIME && b.len() == 8)
                    .map(|(_, b)| filetime_date(u64::from_le_bytes(b[..8].try_into().unwrap()))),
                provider: string(&DEVPKEY_Device_DriverProvider),
                rank: get(&DEVPKEY_Device_DriverRank)
                    .filter(|(ty, b)| *ty == DEVPROP_TYPE_UINT32 && b.len() == 4)
                    .map(|(_, b)| u32::from_le_bytes(b[..4].try_into().unwrap())),
                matching_device_id: string(&DEVPKEY_Device_MatchingDeviceId),
                id,
            });
        }
        out
    }

    fn property(
        list: &List,
        data: &SP_DEVINFO_DATA,
        key: &DEVPROPKEY,
    ) -> Option<(DEVPROPTYPE, Vec<u8>)> {
        let mut ty = DEVPROPTYPE(0);
        let mut size = 0u32;
        // SAFETY: size query: no buffer; `ty` and `size` are valid out pointers; `list.0`
        // is open and `data` names one of its elements; `key` is a valid DEVPROPKEY.
        let _ = unsafe {
            SetupDiGetDevicePropertyW(list.0, data, key, &mut ty, None, Some(&mut size), 0)
        };
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        // SAFETY: as above, with `buf` as a writable buffer whose length the slice carries.
        unsafe { SetupDiGetDevicePropertyW(list.0, data, key, &mut ty, Some(&mut buf), None, 0) }
            .ok()?;
        Some((ty, buf))
    }

    fn wide(bytes: &[u8]) -> Vec<u16> {
        let (pairs, _odd) = bytes.as_chunks::<2>();
        pairs.iter().map(|&p| u16::from_le_bytes(p)).collect()
    }

    fn text(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// FILETIME (100 ns since 1601-01-01 UTC) as `yyyy-mm-dd`, by the civil-from-days
    /// algorithm (H. Hinnant), independent of the crate's own decoder.
    fn filetime_date(ft: u64) -> String {
        let days_1601 = (ft / 864_000_000_000) as i64;
        let z = days_1601 - 134_774 + 719_468; // 1601 -> 1970 epoch -> 0000-03-01 epoch
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        format!("{year:04}-{month:02}-{day:02}")
    }
}
