//! Live checks against the PC that runs the tests: unprivileged and read-only.

#![cfg(windows)]

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use dm_core::{
    ids::DeviceId,
    ipc::ScanOptions,
    platform::{
        Budget, DriverStoreSearch, HardwareInventory, RankingOracle, WindowsUpdateAgent, WuaQuery,
        WuaServer,
    },
    rank::SelectionKey,
    search::StopReason,
    signature::SignatureKind,
    system::Arch,
};
use dm_windows::{
    WindowsDriverStore, WindowsInventory, WindowsRankingOracle, WindowsUpdateSearcher,
};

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
        drivers.iter().any(|d| d.inbox.is_some()
            && d.signature
                .as_ref()
                .is_some_and(|s| s.kind == SignatureKind::Inbox)),
        "no in-box driver verified as in-box"
    );
    // D31: every in-box driver has a kind, every oem<N>.inf none.
    for d in &drivers {
        assert_eq!(
            d.inbox.is_none(),
            dm_core::device::is_third_party_inf(&d.inf_name),
            "{}",
            d.inf_name
        );
    }
    assert!(
        drivers
            .iter()
            .any(|d| d.inbox == Some(dm_core::device::InboxKind::Generic)),
        "no generic class driver found"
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
    // D28: every supported Windows has at least one documented source.
    assert_ne!(
        info.memory_integrity,
        dm_core::system::MemoryIntegrity::Unknown,
        "memory integrity unreadable"
    );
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

fn budget(seconds: u64) -> Budget {
    Budget::new(
        Arc::new(AtomicBool::new(false)),
        Instant::now() + Duration::from_secs(seconds),
    )
}

fn inf_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// D24 / ARCHITECTURE.md 3: an unelevated process builds each device's compatible-driver
/// list from the Driver Store, finds the installed driver in it with the rank Windows
/// recorded at install time, and gets the list best first. Prints three devices' lists.
#[test]
#[ignore = "reads the live Driver Store; run with --include-ignored"]
fn driver_store_lists_each_devices_compatible_drivers() {
    let devices = WindowsInventory::new()
        .devices(&ScanOptions::default())
        .expect("device scan");
    let store = WindowsDriverStore::new();
    let mut with_driver = 0usize;
    let mut installed_found = 0usize;
    let mut rank_mismatch = Vec::new();
    let mut times = Vec::new();
    let mut printed = 0usize;
    let (mut installed_excluded, mut nodes_total, mut nodes_excluded, mut nodes_unsigned) =
        (0usize, 0usize, 0usize, 0usize);
    for device in devices.iter().filter(|d| d.driver.is_some()) {
        let driver = device.driver.as_ref().expect("filtered");
        let started = Instant::now();
        let list = match store.compatible_drivers(&device.id, &budget(60)) {
            Ok(list) => list,
            Err(e) => panic!("{}: {e}", device.id.redacted()),
        };
        times.push(started.elapsed());
        with_driver += 1;
        // Best first by the Windows rule.
        for pair in list.windows(2) {
            let key = |d: &dm_core::platform::StoreDriver| SelectionKey {
                rank: d.rank,
                date: d.date,
                version: d.version,
            };
            assert_ne!(
                key(&pair[0]).preference(&key(&pair[1])),
                std::cmp::Ordering::Greater,
                "{} not sorted",
                device.id.redacted()
            );
        }
        if let Some(installed) = list.iter().find(|d| d.installed) {
            installed_found += 1;
            // The package of the driver in use is in the driver store, next to all its files.
            let package = installed
                .package_inf
                .as_ref()
                .unwrap_or_else(|| panic!("{}: no driver store location", device.id.redacted()));
            assert!(
                package.is_file()
                    && package
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains(r"\driverstore\filerepository\"),
                "{}: {}",
                device.id.redacted(),
                package.display()
            );
            if driver.rank.is_some_and(|r| r != installed.rank) {
                rank_mismatch.push(format!(
                    "{}: installed {:#x}, list {:#x}",
                    device.id.redacted(),
                    driver.rank.map_or(0, |r| r.0),
                    installed.rank.0
                ));
            }
        }
        installed_excluded += list.iter().filter(|d| d.installed && d.excluded).count();
        nodes_total += list.len();
        nodes_excluded += list.iter().filter(|d| d.excluded).count();
        nodes_unsigned += list.iter().filter(|d| !d.rank.is_signed()).count();
        let interesting = list.len() > 2
            && list
                .iter()
                .any(|d| !d.installed && d.inf_path.to_string_lossy().contains("oem"));
        if interesting && printed < 3 {
            printed += 1;
            eprintln!(
                "{} ({}), installed {} rank {:#010x}:",
                device.name,
                device.id.redacted(),
                driver.inf_name,
                driver.rank.map_or(0, |r| r.0)
            );
            for d in &list {
                eprintln!(
                    "  {:<24} {:#010x} {:<16} {:<10} installed={} excluded={} matched={:?} sig={:?} provider={:?}",
                    inf_name(&d.inf_path),
                    d.rank.0,
                    d.version.map(|v| v.to_string()).unwrap_or_default(),
                    d.date.map(|v| v.to_string()).unwrap_or_default(),
                    d.installed,
                    d.excluded,
                    d.matched_id,
                    d.signature.as_ref().map(|s| s.kind),
                    d.provider,
                );
            }
        }
    }
    eprintln!(
        "{nodes_total} nodes, {nodes_excluded} excluded, {nodes_unsigned} unsigned by rank; installed nodes marked excluded: {installed_excluded}"
    );
    times.sort();
    let median = times.get(times.len() / 2).copied().unwrap_or_default();
    eprintln!(
        "{with_driver} devices with a driver; installed node found for {installed_found}; median {median:?}, max {:?}",
        times.last().copied().unwrap_or_default()
    );
    assert!(with_driver > 10, "only {with_driver} devices");
    assert!(
        installed_found * 10 >= with_driver * 9,
        "installed node found for only {installed_found} of {with_driver}"
    );
    assert!(rank_mismatch.is_empty(), "{}", rank_mismatch.join("\n"));
}

/// D37: a WUA budget that has already stopped never starts a search.
#[test]
fn wua_respects_a_stopped_budget() {
    let query = WuaQuery {
        optional: false,
        server: WuaServer::WindowsUpdate,
    };
    let expired = Budget::new(Arc::new(AtomicBool::new(false)), Instant::now());
    let err = WindowsUpdateSearcher::new()
        .search_drivers(&query, &expired)
        .unwrap_err();
    assert_eq!(err.stop_reason(), Some(StopReason::OutOfTime));
    let cancelled = budget(60);
    cancelled.cancel.store(true, Ordering::Relaxed);
    let err = WindowsUpdateSearcher::new()
        .search_drivers(&query, &cancelled)
        .unwrap_err();
    assert_eq!(err.stop_reason(), Some(StopReason::Cancelled));
}

/// D37: a budget that has already stopped never starts the search; a cancel flag set
/// before the call says Cancelled.
#[test]
fn driver_store_respects_a_stopped_budget() {
    let device = DeviceId(r"ACPI\PNP0C0C\2&daba3ff&0".into());
    let expired = Budget::new(Arc::new(AtomicBool::new(false)), Instant::now());
    let err = WindowsDriverStore::new()
        .compatible_drivers(&device, &expired)
        .unwrap_err();
    assert_eq!(err.stop_reason(), Some(StopReason::OutOfTime));
    let cancelled = budget(60);
    cancelled.cancel.store(true, Ordering::Relaxed);
    let err = WindowsDriverStore::new()
        .compatible_drivers(&device, &cancelled)
        .unwrap_err();
    assert_eq!(err.stop_reason(), Some(StopReason::Cancelled));
}

/// D37: the watchdog cancels a search in progress. A very short budget on every device
/// either finishes in time or stops with OutOfTime, and the call returns promptly.
#[test]
#[ignore = "reads the live Driver Store; run with --include-ignored"]
fn driver_store_watchdog_stops_slow_searches() {
    let devices = WindowsInventory::new()
        .devices(&ScanOptions::default())
        .expect("device scan");
    let store = WindowsDriverStore::new();
    let (mut finished, mut stopped) = (0usize, 0usize);
    for device in devices.iter().take(40) {
        let started = Instant::now();
        let short = Budget::new(
            Arc::new(AtomicBool::new(false)),
            Instant::now() + Duration::from_millis(2),
        );
        match store.compatible_drivers(&device.id, &short) {
            Ok(_) => finished += 1,
            Err(e) => {
                assert_eq!(e.stop_reason(), Some(StopReason::OutOfTime), "{e}");
                stopped += 1;
            }
        }
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "{} took {:?}",
            device.id.redacted(),
            started.elapsed()
        );
    }
    // With a warm cache most searches finish before the watchdog's first look (25 ms);
    // `driverstore::tests::cancel_interrupts_a_running_search` proves the cancel itself.
    eprintln!("2 ms budget: {finished} finished, {stopped} stopped");
    // After the cancellations the thread still serves full searches.
    let any = devices
        .iter()
        .find(|d| d.driver.is_some())
        .expect("a device");
    assert!(store.compatible_drivers(&any.id, &budget(60)).is_ok());
}

/// Phase 3 done-criterion: the oracle ranks an in-box INF for a present device. For every
/// present device whose installed driver is an in-box INF in `%windir%\INF`, ranking that
/// INF gives the rank Windows recorded for the installed driver.
#[test]
#[ignore = "reads the live system; run with --include-ignored"]
fn oracle_ranks_inbox_infs_like_the_installed_driver() {
    let devices = WindowsInventory::new()
        .devices(&ScanOptions::default())
        .expect("device scan");
    let inf_dir = PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join("INF");
    let oracle = WindowsRankingOracle::new();
    let mut checked = 0usize;
    let mut mismatches = Vec::new();
    for device in &devices {
        let Some(driver) = &device.driver else {
            continue;
        };
        let Some(installed) = driver.rank else {
            continue;
        };
        if driver.inbox.is_none() {
            continue;
        }
        let inf = inf_dir.join(&driver.inf_name);
        if !inf.exists() {
            continue;
        }
        let result = oracle.rank(&device.id, &inf).expect("oracle");
        checked += 1;
        let Some(m) = result else {
            mismatches.push(format!(
                "{} {}: no match",
                device.id.redacted(),
                driver.inf_name
            ));
            continue;
        };
        if checked <= 3 {
            eprintln!(
                "{} ({}): {} oracle {:#010x} installed {:#010x} matched {} version {:?} date {:?} provider {:?}",
                device.name,
                device.id.redacted(),
                driver.inf_name,
                m.rank.0,
                installed.0,
                m.matched_id,
                m.version.map(|v| v.to_string()),
                m.date.map(|d| d.to_string()),
                m.provider
            );
        }
        if m.rank != installed {
            mismatches.push(format!(
                "{} {}: oracle {:#010x}, installed {:#010x}",
                device.id.redacted(),
                driver.inf_name,
                m.rank.0,
                installed.0
            ));
        }
    }
    eprintln!(
        "oracle checked {checked} devices with in-box drivers; {} differ",
        mismatches.len()
    );
    assert!(checked > 0, "no present device with an in-box driver");
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

/// The oracle says `None` for an INF that does not match the device, and refuses an INF
/// path longer than `DriverPath` holds before calling SetupAPI.
#[test]
#[ignore = "reads the live system; run with --include-ignored"]
fn oracle_rejects_what_does_not_match() {
    let devices = WindowsInventory::new()
        .devices(&ScanOptions::default())
        .expect("device scan");
    let usb = devices
        .iter()
        .find(|d| d.id.0.starts_with(r"USB\") && d.driver.is_some())
        .expect("a USB device");
    let inf_dir = PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join("INF");
    let oracle = WindowsRankingOracle::new();
    // The display INF has no entry for any USB device.
    assert_eq!(
        oracle
            .rank(&usb.id, &inf_dir.join("display.inf"))
            .expect("oracle"),
        None
    );
    let long = PathBuf::from(format!(r"C:\{}\x.inf", "d".repeat(300)));
    assert_eq!(oracle.rank(&usb.id, &long).unwrap_err().code, 206);
}

/// Windows Update Agent search with `ssWindowsUpdate` (contacts Windows Update; read-only:
/// no service registration, no download, no install). Prints count and time.
#[test]
#[ignore = "contacts Windows Update; run with --include-ignored"]
fn wua_searches_drivers_for_this_pc() {
    let searcher = WindowsUpdateSearcher::new();
    for optional in [false, true] {
        let query = WuaQuery {
            optional,
            server: WuaServer::WindowsUpdate,
        };
        let started = Instant::now();
        let offers = searcher
            .search_drivers(&query, &budget(300))
            .expect("WUA search");
        eprintln!(
            "WUA BrowseOnly={}: {} offers in {:?}",
            u8::from(optional),
            offers.len(),
            started.elapsed()
        );
        for offer in &offers {
            eprintln!(
                "  {} rev {} {:?} hw={} class={:?} provider={:?} date={:?} browse_only={}",
                offer.update_id,
                offer.revision,
                offer.title,
                offer.hardware_id,
                offer.class,
                offer.provider,
                offer.date.map(|d| d.to_string()),
                offer.browse_only
            );
            assert_eq!(offer.update_id, offer.update_id.to_ascii_lowercase());
            assert!(!offer.update_id.contains('{'));
            assert!(!offer.hardware_id.is_empty());
            assert_eq!(offer.browse_only, optional, "{}", offer.title);
        }
    }
}

/// D37: a search whose budget runs out is aborted and returns promptly with OutOfTime.
#[test]
#[ignore = "contacts Windows Update; run with --include-ignored"]
fn wua_search_stops_at_its_budget() {
    let query = WuaQuery {
        optional: false,
        server: WuaServer::WindowsUpdate,
    };
    let started = Instant::now();
    let result = WindowsUpdateSearcher::new().search_drivers(&query, &budget(2));
    let elapsed = started.elapsed();
    eprintln!(
        "2 s budget: {:?} after {elapsed:?}",
        result.as_ref().map(Vec::len)
    );
    match result {
        // A search this fast is possible with a warm cache; nothing to abort then.
        Ok(_) => assert!(elapsed < Duration::from_secs(3)),
        Err(e) => {
            assert_eq!(e.stop_reason(), Some(StopReason::OutOfTime), "{e}");
            assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
        }
    }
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

#[test]
fn windows_display_language_reads() {
    // Either answer is right; the call must not fail or panic.
    let _ = dm_windows::windows_ui_is_turkish();
}
