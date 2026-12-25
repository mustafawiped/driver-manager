use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ids::DeviceId,
    rank::{DriverRank, MatchType},
    signature::{SignatureInfo, SignatureKind},
    system::OsInfo,
    version::{DriverDate, DriverVersion},
};

/// Derived from the setup class. It only orders the device list's groups and picks their
/// icons: the groups are setup classes, headed by `Device::class_description`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceCategory {
    Display,
    Network,
    Audio,
    Storage,
    Chipset,
    Processor,
    Input,
    Bluetooth,
    Usb,
    Camera,
    Biometric,
    Printer,
    Monitor,
    /// Firmware class: shown, never updated (firmware is a v1 non-goal).
    Firmware,
    /// Software components and software devices: listed, never updated in v1 (D16).
    /// Extension INFs are neither listed nor updated.
    Software,
    Other,
}

impl DeviceCategory {
    /// Maps the non-localized setup class name (`DEVPKEY_Device_Class`).
    pub fn from_class_name(class: &str) -> Self {
        match class.to_ascii_lowercase().as_str() {
            "display" => Self::Display,
            "net" => Self::Network,
            "media" | "audioendpoint" | "audioprocessingobject" => Self::Audio,
            "hdc" | "scsiadapter" | "diskdrive" | "cdrom" | "volume" => Self::Storage,
            "system" => Self::Chipset,
            "processor" => Self::Processor,
            "keyboard" | "mouse" | "hidclass" => Self::Input,
            "bluetooth" => Self::Bluetooth,
            "usb" | "usbdevice" => Self::Usb,
            "camera" | "image" => Self::Camera,
            "biometric" => Self::Biometric,
            "printer" | "printqueue" => Self::Printer,
            "monitor" => Self::Monitor,
            "firmware" => Self::Firmware,
            "softwarecomponent" | "softwaredevice" => Self::Software,
            _ => Self::Other,
        }
    }

    /// A wrong driver here can stop Windows from booting.
    pub fn is_boot_critical(self) -> bool {
        matches!(self, Self::Storage | Self::Chipset)
    }

    /// Without its driver the user may lose the keyboard, mouse or touchpad: input devices,
    /// and the controllers they are connected through.
    pub fn carries_input(self) -> bool {
        matches!(self, Self::Input | Self::Usb | Self::Bluetooth)
    }
}

/// Device Manager problem code (`CM_PROB_*`). On the wire a plain number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProblemCode(pub u32);

/// Values from Cfg.h (research/enumeration.md Q3). Read only when `DN_HAS_PROBLEM` is set.
impl ProblemCode {
    pub const NOT_CONFIGURED: Self = Self(1);
    pub const FAILED_START: Self = Self(10);
    pub const REINSTALL: Self = Self(18);
    pub const DISABLED: Self = Self(22);
    pub const DEVICE_NOT_THERE: Self = Self(24);
    pub const FAILED_INSTALL: Self = Self(28);
    pub const FAILED_ADD: Self = Self(31);
    pub const FAILED_DRIVER_ENTRY: Self = Self(37);
    pub const DRIVER_FAILED_LOAD: Self = Self(39);
    pub const FAILED_POST_START: Self = Self(43);
    pub const UNSIGNED_DRIVER: Self = Self(52);

    /// No usable driver is installed (codes 1, 18, 28): the "Missing driver" badge.
    pub fn means_missing_driver(self) -> bool {
        matches!(self.0, 1 | 18 | 28)
    }

    /// A driver is installed but fails to load or start (codes 10, 31, 37, 39, 43).
    pub fn means_failing_driver(self) -> bool {
        matches!(self.0, 10 | 31 | 37 | 39 | 43)
    }

    /// Code Integrity refused the driver's signature (code 52).
    pub fn is_signature_problem(self) -> bool {
        self.0 == 52
    }

    /// Disabled by the user or by policy (code 22). Never updated automatically.
    pub fn is_disabled(self) -> bool {
        self.0 == 22
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DevNodeState {
    pub present: bool,
    pub started: bool,
    pub disabled: bool,
    /// None for a disconnected device, where Device Manager and WMI show code 45
    /// (CM_PROB_PHANTOM); the scan does not synthesize 45.
    pub problem: Option<ProblemCode>,
    /// NTSTATUS from `DEVPKEY_Device_ProblemStatus`, e.g. 0xC0000490 (no compatible driver),
    /// stored bit-for-bit. The decoder accepts the property as NTSTATUS, INT32 or UINT32.
    pub problem_status: Option<u32>,
    /// Device Manager hides the device by default (`DN_NO_SHOW_IN_DM` in `DEVPKEY_Device_DevNodeStatus`).
    pub hidden: bool,
    /// The bus driver lets Windows start the device without a function driver
    /// (`CM_DEVCAP_RAWDEVICEOK` in `DEVPKEY_Device_Capabilities`). Such a device needs no driver.
    pub raw_device_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstalledDriver {
    /// Published INF name in `%windir%\INF`: `oem42.inf` (third-party) or e.g. `hdaudio.inf` (in-box).
    pub inf_name: String,
    pub inf_section: Option<String>,
    pub provider: Option<String>,
    #[ts(type = "string | null")]
    pub version: Option<DriverVersion>,
    #[ts(type = "string | null")]
    pub date: Option<DriverDate>,
    pub description: Option<String>,
    /// The device ID string this driver matched (`DEVPKEY_Device_MatchingDeviceId`).
    pub matching_device_id: Option<String>,
    /// Rank Windows assigned at install time (`DEVPKEY_Device_DriverRank`).
    pub rank: Option<DriverRank>,
    pub signature: Option<SignatureInfo>,
    /// `Some` when the INF ships with Windows (not an `oem<N>.inf`): which of the three D31
    /// kinds it is (`InboxKind::classify`). `None` for a third-party package. The three kinds
    /// are one field so that they cannot contradict each other.
    pub inbox: Option<InboxKind>,
}

/// How a driver that ships with Windows serves its device (D31). Read at every scan:
/// cumulative updates can remove in-box drivers, so "in-box" is never a fixed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InboxKind {
    /// Windows' generic class driver: Windows reports a generic driver
    /// (`DEVPKEY_Device_GenericDriverInstalled`), or the INF matched one of the device's
    /// compatible IDs. Shown as "Uses Windows' built-in class driver".
    Generic,
    /// A Microsoft INF written for this device and matched on one of its hardware IDs, such
    /// as `netrtl64.inf`. Shown as "Up to date (driver included with Windows)" once a
    /// search finds nothing better. Never called generic.
    DeviceSpecific,
    /// Microsoft Basic Display Adapter (`display.inf`, section `MSBDA`): "Basic display
    /// driver: limited resolution and no acceleration". The device counts as missing its
    /// driver (ARCHITECTURE.md 8.3).
    BasicDisplay,
}

impl InboxKind {
    /// The kind of an installed driver, or `None` for a third-party package (`oem<N>.inf`).
    ///
    /// Basic Display first, then Windows' own generic flag, then the ID the driver matched:
    /// `matching_device_id` when Windows reports it, else the match type in the installed
    /// `rank`. A hardware-ID match is device-specific and a compatible-ID match generic. When
    /// neither tells, the driver is called device-specific: the app never calls a driver
    /// generic without evidence (D31), and a device-specific driver is searched by every
    /// source.
    /// `driver.inbox` itself is ignored; the result is what it should hold.
    pub fn classify(
        driver: &InstalledDriver,
        hardware_ids: &[String],
        compatible_ids: &[String],
        generic_driver_installed: bool,
    ) -> Option<Self> {
        if is_third_party_inf(&driver.inf_name) {
            return None;
        }
        let basic_display = driver.inf_name.eq_ignore_ascii_case("display.inf")
            || driver
                .inf_section
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("MSBDA"));
        if basic_display {
            return Some(Self::BasicDisplay);
        }
        if generic_driver_installed {
            return Some(Self::Generic);
        }
        let listed = |ids: &[String], id: &str| ids.iter().any(|x| x.eq_ignore_ascii_case(id));
        if let Some(id) = driver.matching_device_id.as_deref() {
            if listed(hardware_ids, id) {
                return Some(Self::DeviceSpecific);
            }
            if listed(compatible_ids, id) {
                return Some(Self::Generic);
            }
        }
        match driver.rank.map(DriverRank::match_type) {
            Some(MatchType::CompatibleToHardware | MatchType::CompatibleToCompatible) => {
                Some(Self::Generic)
            }
            _ => Some(Self::DeviceSpecific),
        }
    }
}

/// `oem<N>.inf`: the published name of a third-party package in `%windir%\INF`
/// (ARCHITECTURE.md 8.2). Every other INF name there ships with Windows.
pub fn is_third_party_inf(inf_name: &str) -> bool {
    let lower = inf_name.to_ascii_lowercase();
    lower
        .strip_prefix("oem")
        .and_then(|rest| rest.strip_suffix(".inf"))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// A risk of the driver already installed, shown on the device without alarm styling and
/// without counts (D29, D40). Read-only: the app never removes or disables anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DriverWarning {
    /// "May stop loading under Windows' 2026 driver policy, if it includes a kernel driver."
    /// A third-party driver whose catalog is not signed by Microsoft (`SignatureKind::Untrusted`,
    /// which covers vendor-only and cross-signed catalogs, or `Unsigned`), on Windows 11 24H2
    /// or later or Windows Server 2025 (`OsInfo::has_2026_driver_policy`); never on Windows 10.
    /// Attestation-signed catalogs are Microsoft-signed and get no warning until a lab test
    /// shows otherwise (V-10). Whether the package holds a kernel-mode driver is not read.
    DriverPolicy2026,
}

/// The D29 warnings for one device's installed driver. Pure: built from the inventory only.
pub fn installed_driver_warnings(device: &Device, os: &OsInfo) -> Vec<DriverWarning> {
    let Some(driver) = &device.driver else {
        return Vec::new();
    };
    let not_microsoft = driver.inbox.is_none()
        && driver
            .signature
            .as_ref()
            .is_some_and(|s| matches!(s.kind, SignatureKind::Untrusted | SignatureKind::Unsigned));
    if not_microsoft && os.has_2026_driver_policy() {
        vec![DriverWarning::DriverPolicy2026]
    } else {
        Vec::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Device {
    pub id: DeviceId,
    /// Friendly name, else device description.
    pub name: String,
    pub manufacturer: Option<String>,
    pub class_name: Option<String>,
    /// Setup class description (`SetupDiGetClassDescriptionW`): the heading of the device
    /// list's group for this class.
    pub class_description: Option<String>,
    pub class_guid: Option<String>,
    pub category: DeviceCategory,
    /// Most specific first, as reported by the bus driver.
    pub hardware_ids: Vec<String>,
    /// Most specific first.
    pub compatible_ids: Vec<String>,
    pub state: DevNodeState,
    pub driver: Option<InstalledDriver>,
    pub location: Option<String>,
    pub parent: Option<DeviceId>,
}

/// The badge shown per device. When several apply, the first in this order wins
/// (ARCHITECTURE.md 10.6): `NoDriverNeeded`, `UpdateAvailable`, `MissingDriver`,
/// `UpToDate`, `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceStatus {
    UpToDate,
    /// At least one offered candidate (`Verdict::is_offer`). A `WindowsUpdateOnly` offer
    /// counts too: an update exists, but only Windows Update can install it.
    UpdateAvailable,
    /// No usable driver: problem code 1, 18 or 28, no driver on a device that does not run
    /// without one, or Microsoft Basic Display (`InboxKind::BasicDisplay`, D31).
    MissingDriver,
    /// Nothing to install: a keyboard or mouse on an in-box Windows driver (D17), or a device
    /// that Windows runs without a driver (ARCHITECTURE.md 8.3). Left out of every search,
    /// so it never gets candidates.
    NoDriverNeeded,
    /// No search ran yet, the search has not reached this device ("not checked yet",
    /// `CheckState::NotCheckedYet`), no enabled source covers it, a source did not finish
    /// for it (`CheckState::Partial`) and nothing was offered, or it has only
    /// to-be-confirmed candidates (`Verdict::is_pending`).
    Unknown,
}

/// The order a device class is searched in within a priority group: the classes whose
/// drivers are updated most often first. `None` for a class a Quick check leaves to the
/// Detailed check (System counts only with a vendor's driver, `often_updated`).
pub fn class_rank(device: &Device) -> Option<u8> {
    const CLASSES: [&str; 7] = [
        "Display",
        "Media",
        "Net",
        "Bluetooth",
        "Camera",
        "Image",
        "System",
    ];
    let class = device.class_name.as_deref()?;
    CLASSES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(class))
        .map(|i| i as u8)
}

/// Whether a Quick check asks the network sources for `device`: graphics, audio,
/// network, Bluetooth, camera and imaging devices, and system devices on a vendor's
/// (`oem<N>.inf`) driver such as chipset, management engine or Thunderbolt drivers.
/// Firmware and every other class wait for the Detailed check. Their drivers also change
/// often enough that the Catalog asks for them again on every search, past its cache.
pub fn often_updated(device: &Device) -> bool {
    let is_system = device
        .class_name
        .as_deref()
        .is_some_and(|c| c.eq_ignore_ascii_case("System"));
    let vendor_driver = device.driver.as_ref().is_some_and(|d| d.inbox.is_none());
    class_rank(device).is_some() && (!is_system || vendor_driver || device.driver.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Arch;

    fn driver(inf: &str, matched: Option<&str>, rank: u32) -> InstalledDriver {
        InstalledDriver {
            inf_name: inf.into(),
            inf_section: None,
            provider: None,
            version: None,
            date: None,
            description: None,
            matching_device_id: matched.map(str::to_owned),
            rank: Some(DriverRank(rank)),
            signature: None,
            inbox: None,
        }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn inbox_kinds_follow_d31() {
        let hw = ids(&[
            r"PCI\VEN_10EC&DEV_8168&SUBSYS_11111111&REV_15",
            r"PCI\VEN_10EC&DEV_8168",
        ]);
        let compat = ids(&[r"PCI\VEN_10EC&CC_020000", r"PCI\CC_0200"]);
        let classify = |d: &InstalledDriver, generic| InboxKind::classify(d, &hw, &compat, generic);

        // A third-party package is never in-box, whatever Windows reports.
        assert_eq!(classify(&driver("oem12.inf", None, 0), true), None);
        // A device-specific Microsoft INF, matched on a hardware ID (case-insensitive).
        let netrtl = driver("netrtl64.inf", Some(r"pci\ven_10ec&dev_8168"), 0x00FF_0001);
        assert_eq!(classify(&netrtl, false), Some(InboxKind::DeviceSpecific));
        // Windows' own generic flag wins over the matched ID.
        assert_eq!(classify(&netrtl, true), Some(InboxKind::Generic));
        // A compatible-ID match is a class driver.
        let class = driver("net1ic64.inf", Some(r"PCI\CC_0200"), 0x00FF_2001);
        assert_eq!(classify(&class, false), Some(InboxKind::Generic));
        // Without a matching ID, the rank's match type decides.
        assert_eq!(
            classify(&driver("x.inf", None, 0x00FF_3001), false),
            Some(InboxKind::Generic)
        );
        assert_eq!(
            classify(&driver("x.inf", None, 0x00FF_1000), false),
            Some(InboxKind::DeviceSpecific)
        );
        // No evidence either way: never called generic.
        let mut unknown = driver("x.inf", Some("SOMETHING_ELSE"), 0);
        unknown.rank = None;
        assert_eq!(classify(&unknown, false), Some(InboxKind::DeviceSpecific));
        // Basic Display, by INF name or by section, even with the generic flag set.
        assert_eq!(
            classify(
                &driver("DISPLAY.INF", Some(r"PCI\CC_0300"), 0x00FF_2001),
                true
            ),
            Some(InboxKind::BasicDisplay)
        );
        let mut msbda = driver("c_display_x.inf", None, 0x00FF_2001);
        msbda.inf_section = Some("MSBDA".into());
        assert_eq!(classify(&msbda, false), Some(InboxKind::BasicDisplay));
    }

    #[test]
    fn third_party_inf_names() {
        assert!(is_third_party_inf("oem42.inf"));
        assert!(is_third_party_inf("OEM7.INF"));
        assert!(!is_third_party_inf("hdaudio.inf"));
        assert!(!is_third_party_inf("oem.inf"));
        assert!(!is_third_party_inf("oemx1.inf"));
        assert!(!is_third_party_inf("oem12.pnf"));
    }

    #[test]
    fn the_2026_policy_warning_needs_a_non_microsoft_catalog_on_24h2() {
        let os = |build| OsInfo {
            product_name: "Windows".into(),
            version: format!("10.0.{build}"),
            build,
            ubr: 0,
            display_version: None,
            native_arch: Arch::X64,
            process_arch: Arch::X64,
        };
        let with_kind = |inf: &str, kind: SignatureKind| {
            let mut d = driver(inf, None, 0);
            d.inbox = InboxKind::classify(&d, &[], &[], false);
            d.signature = Some(SignatureInfo {
                kind,
                signer: None,
                issuer: None,
                cert_sha256: None,
                signed_at: None,
                ekus: vec![],
            });
            Device {
                id: DeviceId::from("d"),
                name: "d".into(),
                manufacturer: None,
                class_name: None,
                class_description: None,
                class_guid: None,
                category: DeviceCategory::Other,
                hardware_ids: vec![],
                compatible_ids: vec![],
                state: DevNodeState {
                    present: true,
                    started: true,
                    disabled: false,
                    problem: None,
                    problem_status: None,
                    hidden: false,
                    raw_device_ok: false,
                },
                driver: Some(d),
                location: None,
                parent: None,
            }
        };
        let w11 = os(26_200);
        let cross_signed = with_kind("oem3.inf", SignatureKind::Untrusted);
        assert_eq!(
            installed_driver_warnings(&cross_signed, &w11),
            [DriverWarning::DriverPolicy2026]
        );
        assert_eq!(
            installed_driver_warnings(&with_kind("oem3.inf", SignatureKind::Unsigned), &w11),
            [DriverWarning::DriverPolicy2026]
        );
        // Never on Windows 10.
        assert!(installed_driver_warnings(&cross_signed, &os(19_045)).is_empty());
        // Microsoft-signed, not checked, or shipped with Windows: no warning.
        for kind in [
            SignatureKind::Whql,
            SignatureKind::Attestation,
            SignatureKind::Unknown,
        ] {
            assert!(installed_driver_warnings(&with_kind("oem3.inf", kind), &w11).is_empty());
        }
        assert!(
            installed_driver_warnings(&with_kind("machine.inf", SignatureKind::Untrusted), &w11)
                .is_empty()
        );
    }
}
