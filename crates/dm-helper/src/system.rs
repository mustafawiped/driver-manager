//! What the job flow asks of Windows beyond the `dm-core` platform traits
//! (ARCHITECTURE.md 12.1). [`crate::windows::WindowsSystem`] implements it over
//! `dm-windows`; the flow's tests use a fake.

use std::path::{Path, PathBuf};

use dm_core::{
    error::VerifyError,
    ids::DeviceId,
    plan::DriverSnapshot,
    rank::DriverRank,
    signature::SignatureKind,
    system::UpdatePolicy,
    version::{DriverDate, DriverVersion},
};

use crate::dialog::DialogText;

/// A present device and the driver it uses now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFacts {
    pub name: String,
    /// Setup class name, such as `Display` or `SCSIAdapter`.
    pub class: Option<String>,
    pub inf_name: Option<String>,
    pub provider: Option<String>,
    pub version: Option<DriverVersion>,
    pub date: Option<DriverDate>,
    pub rank: Option<DriverRank>,
    /// Device Manager problem code, if the device has one.
    pub problem: Option<u32>,
}

impl DeviceFacts {
    /// The driver as history records it.
    pub fn snapshot(&self, signature: SignatureKind) -> DriverSnapshot {
        DriverSnapshot {
            inf_name: self.inf_name.clone(),
            provider: self.provider.clone(),
            version: self.version,
            date: self.date,
            signature,
        }
    }

    /// A wrong driver here can stop Windows from booting (`RiskFlag::BootCritical`).
    pub fn is_boot_critical(&self) -> bool {
        self.class
            .as_deref()
            .is_some_and(|c| dm_core::device::DeviceCategory::from_class_name(c).is_boot_critical())
    }
}

/// The `[Version]` facts of a staged INF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfFacts {
    pub provider: Option<String>,
    pub version: DriverVersion,
    pub date: DriverDate,
}

/// Windows services the flow needs that no `dm-core` trait covers.
pub trait HelperSystem {
    /// The update policy, read from HKLM by the helper itself (12.1 step 1).
    fn update_policy(&self) -> UpdatePolicy;
    /// `<LocalAppData of the parent's token>\DriverManager\work`.
    fn work_root(&self) -> Result<PathBuf, String>;
    /// `GetFullPathNameW` of a `source_dir`, refused unless its drive is `DRIVE_FIXED`.
    fn full_source_path(&self, raw: &str) -> Result<PathBuf, String>;
    /// A present device; `None` when it is not present.
    fn device(&self, id: &DeviceId) -> Option<DeviceFacts>;
    /// Every present device with its current INF name.
    fn present_devices(&self) -> Result<Vec<(DeviceId, Option<String>)>, String>;
    /// The signature tier of an installed INF (`%windir%\INF\<name>`), for history.
    fn installed_signature(&self, inf_name: &str) -> SignatureKind;
    /// `DriverVer` and provider of a staged INF.
    fn inf_facts(&self, inf: &Path) -> Result<InfFacts, VerifyError>;
    /// The published name (`oemN.inf`) of a byte-identical copy of `inf` in `%windir%\INF`
    /// (the comparison `SetupCopyOEMInfW` documents); `None` when there is none. Read-only.
    /// Names the package an install left in the store when Windows did not report it.
    fn published_copy(&self, inf: &Path) -> Option<String>;
    /// Whether the package is already published, so the install adds no package.
    fn package_in_store(&self, inf: &Path) -> bool {
        self.published_copy(inf).is_some()
    }
    /// The one `.inf` file in a backup folder the helper made (searched at most three levels
    /// deep, never through a reparse point); `None` when there is none or more than one.
    fn find_inf(&self, dir: &Path) -> Option<PathBuf>;
    /// The helper's own confirmation dialog (D21). `Ok(true)` only on the confirm button.
    fn confirm(&self, text: &DialogText) -> Result<bool, String>;
    /// UTC now, RFC 3339.
    fn now(&self) -> String;
    /// A fresh lowercase UUID v4.
    fn new_uuid(&self) -> String;
}
