//! Device status before any search (ARCHITECTURE.md 8.3): the "no driver needed" rule
//! for keyboards and mice (D17) and for devices that run without a driver.

use std::collections::HashSet;

use dm_core::{
    device::{Device, DeviceStatus, InboxKind, ProblemCode},
    ids::DeviceId,
};

/// Compatible ID of a HID precision touchpad collection: usage page 0x0D (digitizer),
/// usage 0x05 (touch pad). [unverified] (D17): checked against this PC's devices in
/// Phase 2 only when the PC has a touchpad.
pub const TOUCHPAD_ID: &str = "HID_DEVICE_UP:000D_U:0005";

/// The touchpads of one inventory. A precision touchpad's HID device has several
/// collections: the touch pad itself (class HIDClass, with `TOUCHPAD_ID`) and a mouse
/// collection (class Mouse) that carries only generic mouse IDs. The mouse collection is
/// recognised through its sibling: both have the same parent.
#[derive(Debug, Clone, Default)]
pub struct Touchpads {
    parents: HashSet<String>,
}

impl Touchpads {
    pub fn new(devices: &[Device]) -> Self {
        let parents = devices
            .iter()
            .filter(|d| carries_touchpad_id(d))
            .filter_map(|d| d.parent.as_ref())
            .map(key)
            .collect();
        Self { parents }
    }

    /// The device is a touchpad collection, or a sibling of one.
    pub fn contains(&self, device: &Device) -> bool {
        carries_touchpad_id(device)
            || device
                .parent
                .as_ref()
                .is_some_and(|p| self.parents.contains(&key(p)))
    }
}

/// Device instance IDs compare case-insensitively.
fn key(id: &DeviceId) -> String {
    id.0.to_ascii_uppercase()
}

fn carries_touchpad_id(device: &Device) -> bool {
    device
        .hardware_ids
        .iter()
        .chain(&device.compatible_ids)
        .any(|id| id.eq_ignore_ascii_case(TOUCHPAD_ID))
}

/// The device has no driver of its own, its bus driver lets Windows run it in raw mode
/// (`CM_DEVCAP_RAWDEVICEOK`), and Windows reports no problem: for example a Bluetooth
/// service that Windows has no profile driver for. The capability is read, not inferred,
/// so it also holds for such a device while it is disconnected. ARCHITECTURE.md 8.3.
pub fn runs_without_driver(device: &Device) -> bool {
    device.driver.is_none() && device.state.raw_device_ok && device.state.problem.is_none()
}

/// Nothing to install: the device runs without a driver, or (D17) it is a keyboard or
/// mouse that runs on a driver shipped with Windows and reports no problem. Touchpads are
/// excluded from D17, because their OEM drivers matter.
pub fn needs_no_driver(device: &Device, touchpads: &Touchpads) -> bool {
    if runs_without_driver(device) {
        return true;
    }
    let class = device.class_name.as_deref().unwrap_or_default();
    let keyboard_or_mouse =
        class.eq_ignore_ascii_case("Keyboard") || class.eq_ignore_ascii_case("Mouse");
    keyboard_or_mouse
        && device.state.problem.is_none()
        && device.driver.as_ref().is_some_and(|d| d.inbox.is_some())
        && !touchpads.contains(device)
}

/// Device Manager reports code 1, 18 or 28, no driver is installed and the device does
/// not run without one, or the device runs on Microsoft Basic Display (D31: limited
/// resolution and no acceleration).
pub fn has_missing_driver(device: &Device) -> bool {
    device
        .state
        .problem
        .is_some_and(ProblemCode::means_missing_driver)
        || (device.driver.is_none() && !runs_without_driver(device))
        || device
            .driver
            .as_ref()
            .is_some_and(|d| d.inbox == Some(InboxKind::BasicDisplay))
}

/// The badge before any search: `NoDriverNeeded`, then `MissingDriver`, else `Unknown`
/// (the precedence of ARCHITECTURE.md 10.6; `UpdateAvailable` and `UpToDate` need a
/// search). Warnings for failing, disabled and refused drivers come from the device's
/// problem code and are shown whatever the badge.
pub fn status_before_search(device: &Device, touchpads: &Touchpads) -> DeviceStatus {
    if needs_no_driver(device, touchpads) {
        DeviceStatus::NoDriverNeeded
    } else if has_missing_driver(device) {
        DeviceStatus::MissingDriver
    } else {
        DeviceStatus::Unknown
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::device::{DevNodeState, DeviceCategory, InstalledDriver};

    use super::*;

    pub(crate) fn device(id: &str, class: &str) -> Device {
        Device {
            id: DeviceId(id.to_owned()),
            name: id.to_owned(),
            manufacturer: None,
            class_name: Some(class.to_owned()),
            class_description: None,
            class_guid: None,
            category: DeviceCategory::from_class_name(class),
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

    pub(crate) fn with_driver(mut d: Device, inf: &str) -> Device {
        d.driver = Some(InstalledDriver {
            inf_name: inf.to_owned(),
            inf_section: None,
            provider: None,
            version: None,
            date: None,
            description: None,
            matching_device_id: None,
            rank: None,
            signature: None,
            inbox: None,
        });
        set_inbox(d, false)
    }

    /// Classifies the driver as the inventory does (D31), with Windows' generic flag.
    pub(crate) fn set_inbox(mut d: Device, generic: bool) -> Device {
        if let Some(driver) = d.driver.as_mut() {
            driver.inbox = InboxKind::classify(driver, &d.hardware_ids, &d.compatible_ids, generic);
        }
        d
    }

    pub(crate) fn with_problem(mut d: Device, code: u32) -> Device {
        d.state.problem = Some(ProblemCode(code));
        d.state.started = false;
        d.state.disabled = code == 22;
        d
    }

    fn stopped(mut d: Device) -> Device {
        d.state.started = false;
        d
    }

    fn status(d: &Device) -> DeviceStatus {
        status_before_search(d, &Touchpads::default())
    }

    #[test]
    fn inbox_keyboards_and_mice_need_no_driver() {
        assert_eq!(
            status(&with_driver(device("kbd", "Keyboard"), "keyboard.inf")),
            DeviceStatus::NoDriverNeeded
        );
        assert_eq!(
            status(&with_driver(device("mouse", "mouse"), "msmouse.inf")),
            DeviceStatus::NoDriverNeeded
        );
    }

    #[test]
    fn oem_drivers_problems_and_other_classes_are_unknown() {
        assert_eq!(
            status(&with_driver(device("kbd", "Keyboard"), "oem12.inf")),
            DeviceStatus::Unknown
        );
        assert_eq!(
            status(&with_problem(
                with_driver(device("kbd", "Keyboard"), "keyboard.inf"),
                22
            )),
            DeviceStatus::Unknown
        );
        assert_eq!(
            status(&with_driver(device("hid", "HIDClass"), "input.inf")),
            DeviceStatus::Unknown
        );
        assert_eq!(
            status(&with_driver(device("gpu", "Display"), "oem3.inf")),
            DeviceStatus::Unknown
        );
    }

    #[test]
    fn missing_driver_means_codes_1_18_28_or_no_driver_and_not_running() {
        assert_eq!(
            status(&stopped(device("pci", "System"))),
            DeviceStatus::MissingDriver
        );
        // A keyboard without a driver is missing one too.
        assert_eq!(
            status(&stopped(device("kbd", "Keyboard"))),
            DeviceStatus::MissingDriver
        );
        assert_eq!(
            status(&with_problem(device("pci", "System"), 28)),
            DeviceStatus::MissingDriver
        );
        for code in [1, 18, 28] {
            let d = with_problem(with_driver(device("x", "Net"), "oem1.inf"), code);
            assert_eq!(status(&d), DeviceStatus::MissingDriver, "code {code}");
        }
        for code in [10, 22, 31, 43, 52] {
            let d = with_problem(with_driver(device("x", "Net"), "oem1.inf"), code);
            assert_eq!(status(&d), DeviceStatus::Unknown, "code {code}");
        }
    }

    #[test]
    fn basic_display_counts_as_a_missing_driver() {
        let mut gpu = with_driver(device("gpu", "Display"), "display.inf");
        assert_eq!(
            gpu.driver.as_ref().and_then(|d| d.inbox),
            Some(InboxKind::BasicDisplay)
        );
        assert_eq!(status(&gpu), DeviceStatus::MissingDriver);
        // A device-specific in-box display driver is not.
        gpu.driver.as_mut().unwrap().inf_name = "c_display_intel.inf".into();
        let gpu = set_inbox(gpu, false);
        assert_eq!(status(&gpu), DeviceStatus::Unknown);
    }

    #[test]
    fn generic_inbox_keyboards_need_no_driver_too() {
        let kbd = set_inbox(with_driver(device("kbd", "Keyboard"), "keyboard.inf"), true);
        assert_eq!(
            kbd.driver.as_ref().and_then(|d| d.inbox),
            Some(InboxKind::Generic)
        );
        assert_eq!(status(&kbd), DeviceStatus::NoDriverNeeded);
    }

    #[test]
    fn devices_running_without_a_driver_need_none() {
        // As on the Phase 2 test PC: a Bluetooth service device that Windows started in
        // raw mode, with no setup class, no driver and no problem code.
        let mut raw = device(
            r"BTHENUM\{0CF12D31-FAC3-4553-BD80-D6832E7B3953}_LOCALMFG&0002\7&1&0",
            "System",
        );
        raw.class_name = None;
        raw.state.raw_device_ok = true;
        assert!(runs_without_driver(&raw));
        assert_eq!(status(&raw), DeviceStatus::NoDriverNeeded);

        // Disconnected, it still needs no driver: the capability is read, not inferred.
        let mut gone = stopped(raw.clone());
        gone.state.present = false;
        assert_eq!(status(&gone), DeviceStatus::NoDriverNeeded);

        // Started without the raw capability (for example when the driver properties could
        // not be read): report a missing driver rather than hide the device.
        let mut no_cap = raw.clone();
        no_cap.state.raw_device_ok = false;
        assert!(!runs_without_driver(&no_cap));
        assert_eq!(status(&no_cap), DeviceStatus::MissingDriver);

        // With a problem: Windows is missing a driver for it.
        let mut failing = raw.clone();
        failing.state.problem = Some(ProblemCode(28));
        assert!(!runs_without_driver(&failing));
        assert_eq!(status(&failing), DeviceStatus::MissingDriver);

        // A device with a driver never counts as running without one.
        assert!(!runs_without_driver(&with_driver(
            device("gpu", "Display"),
            "oem3.inf"
        )));
    }

    #[test]
    fn touchpads_and_their_mouse_collections_are_excluded() {
        let mut pad = with_driver(device(r"HID\VEN_ELAN&COL02\1", "HIDClass"), "input.inf");
        pad.compatible_ids = vec![TOUCHPAD_ID.to_owned(), "HID_DEVICE".to_owned()];
        pad.parent = Some(DeviceId(r"ACPI\ELAN0001\1".to_owned()));
        let mut mouse = with_driver(device(r"HID\VEN_ELAN&COL01\1", "Mouse"), "msmouse.inf");
        mouse.compatible_ids = vec![
            "HID_DEVICE_SYSTEM_MOUSE".to_owned(),
            "HID_DEVICE".to_owned(),
        ];
        // Parent IDs compare case-insensitively.
        mouse.parent = Some(DeviceId(r"acpi\elan0001\1".to_owned()));
        let mut usb_mouse = with_driver(device(r"HID\VID_046D&PID_C077\1", "Mouse"), "msmouse.inf");
        usb_mouse.parent = Some(DeviceId(r"USB\VID_046D&PID_C077\1".to_owned()));

        let devices = vec![pad.clone(), mouse.clone(), usb_mouse.clone()];
        let touchpads = Touchpads::new(&devices);
        assert!(touchpads.contains(&pad));
        assert!(touchpads.contains(&mouse));
        assert!(!touchpads.contains(&usb_mouse));
        assert_eq!(
            status_before_search(&mouse, &touchpads),
            DeviceStatus::Unknown
        );
        assert_eq!(
            status_before_search(&usb_mouse, &touchpads),
            DeviceStatus::NoDriverNeeded
        );
    }
}
