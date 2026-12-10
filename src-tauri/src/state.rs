//! Backend state (ARCHITECTURE.md 14.4). Phase 2 holds the inventory only; later phases
//! add settings, candidates, links, plans and the job slot.

use std::sync::{
    Arc, PoisonError, RwLock,
    atomic::{AtomicU64, Ordering},
};

use dm_core::{
    error::AppError,
    ids::DeviceId,
    ipc::{DeviceDetail, InventorySnapshot},
    platform::HardwareInventory,
};
use dm_pipeline::inventory;

pub struct AppState {
    /// The platform's inventory implementation, chosen by the composition root.
    pub hardware: Arc<dyn HardwareInventory>,
    /// The result of the newest scan that finished. `get_device_detail` reads devices from
    /// it.
    inventory: RwLock<Option<Stored>>,
    /// The generation of the last scan that started.
    scans_started: AtomicU64,
}

/// A snapshot and the generation of the scan that produced it.
struct Stored {
    generation: u64,
    snapshot: InventorySnapshot,
}

impl AppState {
    pub fn new(hardware: Arc<dyn HardwareInventory>) -> Self {
        Self {
            hardware,
            inventory: RwLock::new(None),
            scans_started: AtomicU64::new(0),
        }
    }

    /// Numbers a scan when its request arrives: 1, 2, 3, ... The UI shows the scan it
    /// started last, so a result is kept only if no later-started scan's result is stored
    /// (ARCHITECTURE.md 17): overlapping scans can finish in either order.
    pub fn begin_scan(&self) -> u64 {
        self.scans_started.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Stores the result of scan `generation` unless the stored one comes from a scan that
    /// started later. Returns whether it was stored.
    pub fn store_snapshot(&self, generation: u64, snapshot: InventorySnapshot) -> bool {
        let mut stored = self
            .inventory
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if stored.as_ref().is_some_and(|s| s.generation > generation) {
            return false;
        }
        *stored = Some(Stored {
            generation,
            snapshot,
        });
        true
    }

    /// One device of the stored snapshot; `NotFound` before the first scan or when the
    /// device is not in it.
    pub fn device_detail(&self, id: &DeviceId) -> Result<DeviceDetail, AppError> {
        let stored = self
            .inventory
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        inventory::device_detail(stored.as_ref().map(|s| &s.snapshot), id)
    }
}

#[cfg(test)]
mod tests {
    use dm_core::{
        device::{DevNodeState, Device, DeviceCategory},
        error::{ErrorCode, PlatformError},
        ipc::ScanOptions,
        system::{Arch, FormFactor, OemVendor, OsInfo, SystemInfo, UpdatePolicy},
    };

    use super::*;

    /// Never called: these tests store snapshots directly.
    struct NoHardware;

    impl HardwareInventory for NoHardware {
        fn system_info(&self) -> Result<SystemInfo, PlatformError> {
            unreachable!("not used by these tests")
        }
        fn devices(&self, _: &ScanOptions) -> Result<Vec<Device>, PlatformError> {
            unreachable!("not used by these tests")
        }
    }

    fn state() -> AppState {
        AppState::new(Arc::new(NoHardware))
    }

    /// A snapshot with one present, started device per ID, built as `scan_devices` builds
    /// it.
    fn snapshot(taken_at: &str, ids: &[&str]) -> InventorySnapshot {
        let devices = ids.iter().map(|id| device(id)).collect();
        inventory::snapshot(taken_at.to_owned(), system(), devices)
    }

    fn device(id: &str) -> Device {
        Device {
            id: DeviceId(id.to_owned()),
            name: id.to_owned(),
            manufacturer: None,
            class_name: Some("System".to_owned()),
            class_description: None,
            class_guid: None,
            category: DeviceCategory::from_class_name("System"),
            hardware_ids: Vec::new(),
            compatible_ids: Vec::new(),
            state: DevNodeState {
                present: true,
                started: true,
                disabled: false,
                problem: None,
                problem_status: None,
                hidden: false,
                raw_device_ok: false,
            },
            driver: None,
            location: None,
            parent: None,
        }
    }

    fn system() -> SystemInfo {
        SystemInfo {
            manufacturer: None,
            product_name: None,
            product_version: None,
            sku: None,
            family: None,
            baseboard_manufacturer: None,
            baseboard_product: None,
            bios_version: None,
            bios_release_date: None,
            chassis_type: None,
            form_factor: FormFactor::Unknown,
            oem: OemVendor::Other,
            os: OsInfo {
                product_name: "Windows 11 Pro".to_owned(),
                version: "10.0.26200".to_owned(),
                build: 26_200,
                ubr: 7000,
                display_version: None,
                native_arch: Arch::X64,
                process_arch: Arch::X64,
            },
            policy: UpdatePolicy::default(),
            managed: false,
            read_only: false,
        }
    }
    fn id(s: &str) -> DeviceId {
        DeviceId(s.to_owned())
    }

    #[test]
    fn generations_count_up_from_one() {
        let state = state();
        assert_eq!(state.begin_scan(), 1);
        assert_eq!(state.begin_scan(), 2);
    }

    #[test]
    fn an_older_scan_finishing_last_does_not_replace_the_newer_one() {
        let state = state();
        let older = state.begin_scan();
        let newer = state.begin_scan();
        assert!(state.store_snapshot(newer, snapshot("newer", &["ROOT\\NEW\\0000"])));
        assert!(!state.store_snapshot(older, snapshot("older", &["ROOT\\OLD\\0000"])));
        assert!(state.device_detail(&id("ROOT\\NEW\\0000")).is_ok());
        let err = state.device_detail(&id("ROOT\\OLD\\0000")).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }

    #[test]
    fn a_newer_scan_replaces_an_older_one() {
        let state = state();
        let older = state.begin_scan();
        let newer = state.begin_scan();
        assert!(state.store_snapshot(older, snapshot("older", &["ROOT\\OLD\\0000"])));
        assert!(state.store_snapshot(newer, snapshot("newer", &["ROOT\\NEW\\0000"])));
        assert!(state.device_detail(&id("ROOT\\NEW\\0000")).is_ok());
        assert_eq!(
            state
                .device_detail(&id("ROOT\\OLD\\0000"))
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn detail_before_any_scan_is_not_found() {
        let err = state().device_detail(&id("ROOT\\NEW\\0000")).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }

    #[test]
    fn detail_finds_a_device_case_insensitively_and_misses_others() {
        let state = state();
        let generation = state.begin_scan();
        state.store_snapshot(
            generation,
            snapshot("t", &["PCI\\VEN_8086&DEV_1234\\3&ABC&0&10"]),
        );
        let detail = state
            .device_detail(&id("pci\\ven_8086&dev_1234\\3&abc&0&10"))
            .unwrap();
        assert_eq!(
            detail.view.device.id.0,
            "PCI\\VEN_8086&DEV_1234\\3&ABC&0&10"
        );
        let err = state
            .device_detail(&id("PCI\\VEN_8086&DEV_9999\\0"))
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
}
