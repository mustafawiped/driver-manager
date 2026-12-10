use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ids::DeviceId,
    rank::DriverRank,
    signature::SignatureInfo,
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
    /// True when the INF ships with Windows (not an `oemNN.inf`).
    pub inbox: bool,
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
    MissingDriver,
    /// Nothing to install: a keyboard or mouse on an in-box Windows driver (D17), or a device
    /// that Windows runs without a driver (ARCHITECTURE.md 8.3). Left out of every search,
    /// so it never gets candidates.
    NoDriverNeeded,
    /// No search ran yet, no enabled source covers this device, its search failed, or it has
    /// only to-be-confirmed candidates (`Verdict::is_pending`).
    Unknown,
}
