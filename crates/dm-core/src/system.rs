use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Arch {
    X86,
    X64,
    Arm64,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OemVendor {
    Dell,
    Hp,
    Lenovo,
    Asus,
    Acer,
    Msi,
    Microsoft,
    Other,
}

impl OemVendor {
    /// Classifies the SMBIOS `SystemManufacturer` string.
    pub fn from_manufacturer(raw: &str) -> Self {
        let m = raw.trim().to_ascii_lowercase();
        if m.starts_with("dell") {
            Self::Dell
        } else if m == "hp" || m.starts_with("hp ") || m.starts_with("hewlett") {
            Self::Hp
        } else if m.starts_with("lenovo") {
            Self::Lenovo
        } else if m.starts_with("asus") {
            Self::Asus
        } else if m.starts_with("acer") {
            Self::Acer
        } else if m.starts_with("micro-star") || m == "msi" {
            Self::Msi
        } else if m.starts_with("microsoft") {
            Self::Microsoft
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OsInfo {
    /// Derived from the build number: registry `ProductName` still says "Windows 10" on Windows 11.
    pub product_name: String,
    /// `major.minor.build`, e.g. `10.0.26200`.
    pub version: String,
    pub build: u32,
    /// Update build revision (the part after the build number).
    pub ubr: u32,
    /// `DisplayVersion`, e.g. `25H2`.
    pub display_version: Option<String>,
    /// Native machine architecture, from `IsWow64Process2` (`pNativeMachine`). An x64
    /// process can run on ARM64 Windows.
    pub native_arch: Arch,
    /// The build target (`cfg!(target_arch = "x86_64")` gives `X64`). Not read from
    /// `IsWow64Process2`: x64 emulation on ARM64 is not WOW64, so `pProcessMachine` is
    /// `IMAGE_FILE_MACHINE_UNKNOWN` there, as for a native process.
    pub process_arch: Arch,
}

impl OsInfo {
    /// First build of Windows 11 24H2 and Windows Server 2025.
    pub const BUILD_24H2: u32 = 26_100;

    /// Microsoft's 2026 kernel driver policy, which removes trust from cross-signed drivers,
    /// applies to this Windows: Windows 11 24H2 and later and Windows Server 2025, never
    /// Windows 10 (D29, D44).
    pub fn has_2026_driver_policy(&self) -> bool {
        self.build >= Self::BUILD_24H2
    }
}

/// Physical form, from the SMBIOS chassis type (structure type 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FormFactor {
    Desktop,
    /// Laptop, notebook, tablet, convertible. NVIDIA, AMD and Intel advise OEM drivers here.
    Portable,
    /// AMD advises OEM drivers here too.
    AllInOne,
    Server,
    Unknown,
}

impl FormFactor {
    /// Maps an SMBIOS chassis type (DMTF DSP0134 "System Enclosure or Chassis Types").
    /// Bit 7 is the chassis-lock flag and is ignored. Values to be re-checked against
    /// DSP0134 in Phase 2.
    pub fn from_smbios_chassis(chassis: u8) -> Self {
        match chassis & 0x7F {
            0x03..=0x07 | 0x0F | 0x10 | 0x23 | 0x24 => Self::Desktop,
            0x08..=0x0B | 0x0E | 0x1E..=0x20 => Self::Portable,
            0x0D => Self::AllInOne,
            0x11 | 0x17 | 0x1C | 0x1D => Self::Server,
            _ => Self::Unknown,
        }
    }
}

/// Group Policy and MDM settings that govern driver updates (research/mscatalog_wua.md Q6),
/// plus the app's own attestation policy. `...\` stands for
/// `HKLM\Software\Policies\Microsoft\Windows\`. Read-only: the app never changes them, and
/// the helper reads them again itself at job start.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdatePolicy {
    /// `HKLM\Software\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate = 1`
    /// (Group Policy) or `HKLM\Software\Microsoft\PolicyManager\current\device\Update\ExcludeWUDriversInQualityUpdate = 1`
    /// (MDM; that `current\device` holds the values in force on an enrolled PC is
    /// [unverified], ARCHITECTURE.md 8.4).
    pub exclude_wu_drivers: bool,
    /// `...\WindowsUpdate\WUServer`, when `...\WindowsUpdate\AU\UseWUServer = 1` (WSUS).
    pub wsus_server: Option<String>,
    /// `...\WindowsUpdate\DoNotConnectToWindowsUpdateInternetLocations = 1`.
    pub no_internet_wu: bool,
    /// `...\WindowsUpdate\SetPolicyDrivenUpdateSourceForDriverUpdates`: `Some(true)` = WSUS, `Some(false)` = Windows Update.
    pub drivers_from_wsus: Option<bool>,
    /// `HKLM\Software\Policies\Microsoft\Windows\DriverSearching\SearchOrderConfig` (policy
    /// "Specify search order for device driver source locations", DeviceSetup.admx): 0 never
    /// search Windows Update, 1 always, 2 only if needed. The non-policy setting is not read.
    pub search_order_config: Option<u32>,
    /// A "Prevent installation" policy is enabled under `...\DeviceInstall\Restrictions`:
    /// `DenyDeviceIDs`, `DenyDeviceClasses`, `DenyInstanceIDs`, `DenyRemovableDevices` or
    /// `DenyUnspecified` is REG_DWORD 1 (DeviceInstallation.admx).
    pub device_install_restricted: bool,
    /// `HKLM\SOFTWARE\Policies\DriverManager\AllowAttestationSigned`: REG_DWORD 1 allows
    /// attestation-signed packages; absent or any other value does not. Only an administrator
    /// can set it. The app shows it read-only in Settings; the helper reads it itself.
    pub allow_attestation_signed: bool,
}

impl UpdatePolicy {
    /// The organization manages driver updates on this PC (ARCHITECTURE.md, decision D9).
    /// `allow_attestation_signed` plays no part.
    pub fn is_managed(&self) -> bool {
        self.exclude_wu_drivers
            || self.wsus_server.is_some()
            || self.no_internet_wu
            || self.device_install_restricted
    }
}

/// Whether memory integrity (hypervisor-protected code integrity, HVCI) runs now (D28).
/// Read unelevated at every scan, because it can change between scans, from documented
/// sources in a fixed order (ARCHITECTURE.md 8.4). The `DeviceGuard\Scenarios` registry values
/// are configuration, not running state, and are never read as "running". The app never
/// changes memory integrity and never suggests turning it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryIntegrity {
    Running,
    NotRunning,
    /// No source could be read. Never a guess; treated as "possibly on".
    Unknown,
}

impl MemoryIntegrity {
    /// Running, or unknown and therefore possibly on: the Phase 4 screen (D28) runs its
    /// checks and warns in both cases.
    pub fn may_be_on(self) -> bool {
        !matches!(self, Self::NotRunning)
    }
}

/// SMBIOS-derived identity used to pick OEM catalogs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemInfo {
    pub manufacturer: Option<String>,
    /// SMBIOS SystemProductName (Lenovo: machine type model such as `20XWCTO1WW`).
    pub product_name: Option<String>,
    /// SMBIOS SystemVersion (Lenovo: friendly name such as `ThinkPad X1 Carbon Gen 9`).
    pub product_version: Option<String>,
    /// SMBIOS SystemSKU. Dell catalogs key on a hex `systemID` ("BIOS ID"); that it equals
    /// this SKU is [unverified], community evidence only (research/oem_sources.md DELL-7).
    pub sku: Option<String>,
    pub family: Option<String>,
    pub baseboard_manufacturer: Option<String>,
    /// SMBIOS BaseBoardProduct (HP: platform ID).
    pub baseboard_product: Option<String>,
    pub bios_version: Option<String>,
    pub bios_release_date: Option<String>,
    /// Raw SMBIOS chassis type, kept so `form_factor` can be recomputed.
    pub chassis_type: Option<u8>,
    pub form_factor: FormFactor,
    pub oem: OemVendor,
    pub os: OsInfo,
    pub policy: UpdatePolicy,
    /// Memory integrity as it runs now (D28).
    pub memory_integrity: MemoryIntegrity,
    /// `policy.is_managed()`, computed by the backend: the app is report-only (D9).
    pub managed: bool,
    /// `os.native_arch` is not `X64`, computed by the backend: the app only reports (D15).
    pub read_only: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_integrity_unknown_counts_as_possibly_on() {
        assert!(MemoryIntegrity::Running.may_be_on());
        assert!(MemoryIntegrity::Unknown.may_be_on());
        assert!(!MemoryIntegrity::NotRunning.may_be_on());
    }

    #[test]
    fn the_2026_driver_policy_starts_with_24h2() {
        let os = |build| OsInfo {
            product_name: "Windows".into(),
            version: format!("10.0.{build}"),
            build,
            ubr: 0,
            display_version: None,
            native_arch: Arch::X64,
            process_arch: Arch::X64,
        };
        assert!(!os(19_045).has_2026_driver_policy()); // Windows 10 22H2
        assert!(!os(22_631).has_2026_driver_policy()); // Windows 11 23H2
        assert!(os(26_100).has_2026_driver_policy()); // 24H2, Server 2025
        assert!(os(26_300).has_2026_driver_policy());
    }
}
