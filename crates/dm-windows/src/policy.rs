//! Group Policy and MDM settings that govern driver updates (ARCHITECTURE.md 8.4).
//! Read-only: the app never changes them.

use dm_core::system::UpdatePolicy;

use crate::reg;

const WINDOWS_UPDATE: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const WINDOWS_UPDATE_AU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
const DRIVER_SEARCHING: &str = r"SOFTWARE\Policies\Microsoft\Windows\DriverSearching";
const DEVICE_INSTALL_RESTRICTIONS: &str =
    r"SOFTWARE\Policies\Microsoft\Windows\DeviceInstall\Restrictions";
const APP_POLICY: &str = r"SOFTWARE\Policies\DriverManager";

/// Effective MDM (Policy CSP) values of the Update area. Checked on this development PC
/// (Phase 2): `PolicyManager\default\Update\ExcludeWUDriversInQualityUpdate` is a key that
/// holds the policy's metadata and its default (`value`), not the setting in force, so it
/// is not read. The `current\device` store holds the values in force; that it does on an
/// MDM-enrolled PC is [unverified] (this PC is not enrolled).
const MDM_UPDATE: &str = r"SOFTWARE\Microsoft\PolicyManager\current\device\Update";

/// "Prevent installation" policies of DeviceInstallation.admx (`DeviceInstall_*_Deny`
/// and `DeviceInstall_Unspecified_Deny`). Each writes its value name as REG_DWORD 1 when
/// enabled; the ID and class lists live in subkeys. The "Allow" policies alone restrict
/// nothing, and `AllowAdminInstall` only lets administrators override, so they are not
/// read. Value names checked against the ADMX shipped with Windows 11 build 26200.
const DENY_POLICIES: [&str; 5] = [
    "DenyDeviceIDs",
    "DenyDeviceClasses",
    "DenyInstanceIDs",
    "DenyRemovableDevices",
    "DenyUnspecified",
];

/// Reads every setting from HKLM. Absent values mean "not configured".
pub(crate) fn read() -> UpdatePolicy {
    let use_wsus = reg::is_enabled(WINDOWS_UPDATE_AU, "UseWUServer");
    let policy = UpdatePolicy {
        exclude_wu_drivers: reg::is_enabled(WINDOWS_UPDATE, "ExcludeWUDriversInQualityUpdate")
            || reg::is_enabled(MDM_UPDATE, "ExcludeWUDriversInQualityUpdate"),
        wsus_server: use_wsus
            .then(|| reg::string(WINDOWS_UPDATE, "WUServer"))
            .flatten(),
        no_internet_wu: reg::is_enabled(
            WINDOWS_UPDATE,
            "DoNotConnectToWindowsUpdateInternetLocations",
        ),
        drivers_from_wsus: reg::dword(
            WINDOWS_UPDATE,
            "SetPolicyDrivenUpdateSourceForDriverUpdates",
        )
        .map(|v| v == 1),
        search_order_config: reg::dword(DRIVER_SEARCHING, "SearchOrderConfig"),
        device_install_restricted: DENY_POLICIES
            .iter()
            .any(|name| reg::is_enabled(DEVICE_INSTALL_RESTRICTIONS, name)),
        allow_attestation_signed: reg::is_enabled(APP_POLICY, "AllowAttestationSigned"),
    };
    tracing::info!(
        managed = policy.is_managed(),
        exclude_wu_drivers = policy.exclude_wu_drivers,
        wsus = policy.wsus_server.is_some(),
        no_internet_wu = policy.no_internet_wu,
        device_install_restricted = policy.device_install_restricted,
        allow_attestation_signed = policy.allow_attestation_signed,
        "update policy read"
    );
    policy
}
