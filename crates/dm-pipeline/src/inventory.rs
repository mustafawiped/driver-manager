//! The device inventory: scan, snapshot and device detail (ARCHITECTURE.md 8).
//!
//! `HardwareInventory` calls block, so they run on tokio's blocking pool. Read-only: a
//! scan changes nothing on the PC.

use dm_core::ts;
use std::{sync::Arc, time::Instant};

use crate::{
    now_rfc3339,
    status::{Touchpads, status_before_search},
};
use dm_core::{
    device::{Device, installed_driver_warnings},
    error::{AppError, ErrorCode, PlatformError},
    ids::DeviceId,
    ipc::{DeviceDetail, DeviceView, InventorySnapshot, ScanOptions},
    platform::HardwareInventory,
    search::CheckState,
    system::{OsInfo, SystemInfo},
};

/// System identity, OS and policy.
pub async fn system_info(hardware: Arc<dyn HardwareInventory>) -> Result<SystemInfo, AppError> {
    blocking("system_info", move || hardware.system_info()).await
}

/// Enumerates the devices and reads the system identity, both on the blocking pool and
/// at the same time, and returns the snapshot with each device's status before search.
pub async fn scan(
    hardware: Arc<dyn HardwareInventory>,
    options: ScanOptions,
) -> Result<InventorySnapshot, AppError> {
    let started = Instant::now();
    let for_system = Arc::clone(&hardware);
    let (system, devices) = tokio::try_join!(
        blocking("system_info", move || for_system.system_info()),
        blocking("devices", move || hardware.devices(&options)),
    )?;
    let snapshot = snapshot(now_rfc3339(), system, devices);
    tracing::info!(
        devices = snapshot.devices.len(),
        elapsed_ms = started.elapsed().as_millis() as u64,
        "inventory snapshot ready"
    );
    Ok(snapshot)
}

/// Builds a snapshot from enumerated devices. Devices keep the enumeration order; the UI
/// groups and sorts them.
pub fn snapshot(taken_at: String, system: SystemInfo, devices: Vec<Device>) -> InventorySnapshot {
    let touchpads = Touchpads::new(&devices);
    let devices = devices
        .into_iter()
        .map(|device| view_before_search(device, &touchpads, &system.os))
        .collect();
    InventorySnapshot {
        taken_at,
        system,
        devices,
    }
}

/// A device as the list shows it before any search: no candidates, no links, and the
/// warnings about its installed driver (D29).
pub fn view_before_search(device: Device, touchpads: &Touchpads, os: &OsInfo) -> DeviceView {
    DeviceView {
        status: status_before_search(&device, touchpads),
        check: CheckState::NotSearched,
        no_driver_reason: None,
        driver_warnings: installed_driver_warnings(&device, os),
        device,
        best_candidate: None,
        best_candidate_installable: false,
        changed_since_install: None,
        // Companion-software and link-out pages come with the link tables (Phase 3).
        links: Vec::new(),
    }
}

/// One device of the current snapshot. Candidates arrive with search (Phase 3) and
/// history with install (Phase 4).
pub fn device_detail(
    snapshot: Option<&InventorySnapshot>,
    id: &DeviceId,
) -> Result<DeviceDetail, AppError> {
    let Some(snapshot) = snapshot else {
        return Err(AppError::new(
            ErrorCode::NotFound,
            ts!(tr: "Önce cihazları tarayın.", en: "Scan the devices first."),
        ));
    };
    let view = snapshot
        .devices
        .iter()
        .find(|v| v.device.id.0.eq_ignore_ascii_case(&id.0))
        .cloned()
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                ts!(tr: "Bu cihaz şu anki taramada yok. Yeniden tarayın.", en: "This device is not in the current scan. Scan again."),
            )
            .with_detail(format!("device {id}"))
        })?;
    Ok(DeviceDetail {
        view,
        candidates: Vec::new(),
        history: Vec::new(),
        coverage: Vec::new(),
        no_driver: None,
    })
}

/// Runs a blocking inventory call on tokio's blocking pool.
async fn blocking<T, F>(what: &'static str, call: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, PlatformError> + Send + 'static,
{
    match tokio::task::spawn_blocking(call).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => {
            tracing::error!(call = what, error = %e, "inventory call failed");
            Err(AppError::from(e))
        }
        Err(e) => {
            tracing::error!(call = what, error = %e, "inventory task stopped");
            Err(AppError::new(
                ErrorCode::Internal,
                ts!(tr: "Cihaz taraması beklenmedik şekilde durdu.", en: "The device scan stopped unexpectedly."),
            )
            .with_detail(e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use time::{OffsetDateTime, format_description::well_known::Rfc3339};

    use dm_core::{
        device::DeviceStatus,
        system::{Arch, FormFactor, MemoryIntegrity, OemVendor, OsInfo, UpdatePolicy},
    };

    use super::*;
    use crate::status::tests::{device, with_driver, with_problem};

    struct FakeInventory {
        devices: Result<Vec<Device>, PlatformError>,
        seen: Mutex<Vec<ScanOptions>>,
    }

    impl HardwareInventory for FakeInventory {
        fn system_info(&self) -> Result<SystemInfo, PlatformError> {
            Ok(system())
        }

        fn devices(&self, options: &ScanOptions) -> Result<Vec<Device>, PlatformError> {
            self.seen.lock().unwrap().push(options.clone());
            self.devices.clone()
        }
    }

    fn fake(devices: Result<Vec<Device>, PlatformError>) -> Arc<FakeInventory> {
        Arc::new(FakeInventory {
            devices,
            seen: Mutex::new(Vec::new()),
        })
    }

    fn system() -> SystemInfo {
        SystemInfo {
            manufacturer: Some("Dell Inc.".into()),
            product_name: Some("XPS 13 9310".into()),
            product_version: None,
            sku: Some("0991".into()),
            family: None,
            baseboard_manufacturer: None,
            baseboard_product: None,
            bios_version: None,
            bios_release_date: None,
            chassis_type: Some(0x0A),
            form_factor: FormFactor::Portable,
            oem: OemVendor::Dell,
            os: OsInfo {
                product_name: "Windows 11 Pro".into(),
                version: "10.0.26200".into(),
                build: 26_200,
                ubr: 7000,
                display_version: Some("25H2".into()),
                native_arch: Arch::X64,
                process_arch: Arch::X64,
            },
            policy: UpdatePolicy::default(),
            memory_integrity: MemoryIntegrity::Running,
            managed: false,
            read_only: false,
        }
    }

    #[tokio::test]
    async fn scan_sets_statuses_and_passes_options() {
        let hardware = fake(Ok(vec![
            with_driver(device("kbd", "Keyboard"), "keyboard.inf"),
            with_problem(device("unknown-pci", "System"), 28),
            with_driver(device("wifi", "Net"), "oem7.inf"),
        ]));
        let options = ScanOptions {
            include_not_present: true,
        };
        let snapshot = scan(hardware.clone(), options.clone()).await.unwrap();

        let statuses: Vec<_> = snapshot.devices.iter().map(|v| v.status).collect();
        assert_eq!(
            statuses,
            [
                DeviceStatus::NoDriverNeeded,
                DeviceStatus::MissingDriver,
                DeviceStatus::Unknown
            ]
        );
        assert!(
            snapshot
                .devices
                .iter()
                .all(|v| v.best_candidate.is_none() && !v.best_candidate_installable)
        );
        assert_eq!(snapshot.system.os.build, 26_200);
        assert_eq!(hardware.seen.lock().unwrap().as_slice(), [options]);
        // RFC 3339, UTC, whole seconds.
        assert!(OffsetDateTime::parse(&snapshot.taken_at, &Rfc3339).is_ok());
        assert!(snapshot.taken_at.ends_with('Z'), "{}", snapshot.taken_at);
    }

    #[test]
    fn snapshots_start_unsearched_and_warn_about_non_microsoft_drivers() {
        use dm_core::{
            device::DriverWarning,
            signature::{SignatureInfo, SignatureKind},
        };
        let mut cross_signed = with_driver(device("old-nic", "Net"), "oem4.inf");
        cross_signed.driver.as_mut().unwrap().signature = Some(SignatureInfo {
            kind: SignatureKind::Untrusted,
            signer: None,
            issuer: None,
            cert_sha256: None,
            signed_at: None,
            ekus: vec![],
        });
        let devices = vec![
            cross_signed,
            with_driver(device("kbd", "Keyboard"), "keyboard.inf"),
        ];

        let on_24h2 = snapshot("2026-12-08T12:00:00Z".into(), system(), devices.clone());
        assert!(
            on_24h2
                .devices
                .iter()
                .all(|v| v.check == CheckState::NotSearched && v.no_driver_reason.is_none())
        );
        assert_eq!(
            on_24h2.devices[0].driver_warnings,
            [DriverWarning::DriverPolicy2026]
        );
        assert!(on_24h2.devices[1].driver_warnings.is_empty());

        let mut windows_10 = system();
        windows_10.os.build = 19_045;
        let on_10 = snapshot("2026-12-08T12:00:00Z".into(), windows_10, devices);
        assert!(on_10.devices.iter().all(|v| v.driver_warnings.is_empty()));
    }

    #[tokio::test]
    async fn platform_failures_become_platform_errors() {
        let hardware = fake(Err(PlatformError {
            api: "CM_Get_Device_ID_ListW",
            code: 0x1F,
            message: "CONFIGRET 31".into(),
        }));
        let error = scan(hardware, ScanOptions::default()).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Platform);
        assert!(error.detail.unwrap().contains("CM_Get_Device_ID_ListW"));
        assert!(!error.retriable);
    }

    #[tokio::test]
    async fn system_info_runs_alone() {
        let info = system_info(fake(Ok(Vec::new()))).await.unwrap();
        assert_eq!(info.oem, OemVendor::Dell);
    }

    #[test]
    fn device_detail_finds_devices_case_insensitively() {
        let snapshot = snapshot(
            "2026-12-08T12:00:00Z".into(),
            system(),
            vec![with_driver(
                device(r"PCI\VEN_8086&DEV_51F0\3&1", "Net"),
                "oem7.inf",
            )],
        );
        let detail = device_detail(
            Some(&snapshot),
            &DeviceId(r"pci\ven_8086&dev_51f0\3&1".into()),
        )
        .unwrap();
        assert_eq!(detail.view.device.name, r"PCI\VEN_8086&DEV_51F0\3&1");
        assert!(detail.candidates.is_empty() && detail.history.is_empty());

        let missing = device_detail(Some(&snapshot), &DeviceId("USB\\NOPE".into())).unwrap_err();
        assert_eq!(missing.code, ErrorCode::NotFound);
        let no_scan = device_detail(None, &DeviceId("x".into())).unwrap_err();
        assert_eq!(no_scan.code, ErrorCode::NotFound);
    }
}
