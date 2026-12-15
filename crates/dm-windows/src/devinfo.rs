//! What the helper reads about one device and about the machine's policy, without the full
//! inventory (ARCHITECTURE.md 12.1 steps 1, 4, 9 and 11): name, setup class, the
//! installed driver (INF, provider, version, date, rank, signature) and the problem code.
//! Unprivileged and read-only; also used unelevated by tests.

use std::path::Path;

use dm_core::{
    device::is_third_party_inf,
    ids::DeviceId,
    rank::{DriverRank, SignerScore},
    signature::SignatureKind,
    system::UpdatePolicy,
    version::DriverVersion,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_Class, DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_DriverDate,
    DEVPKEY_Device_DriverInfPath, DEVPKEY_Device_DriverProvider, DEVPKEY_Device_DriverRank,
    DEVPKEY_Device_DriverVersion, DEVPKEY_Device_FriendlyName,
};

use crate::{
    cfgmgr,
    setupapi::{self, Failure, InfSignature},
};

/// One device as the helper sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceState {
    /// Friendly name, else device description, else the instance ID.
    pub name: String,
    /// Setup class name (`DEVPKEY_Device_Class`), such as `Display` or `SCSIAdapter`.
    pub class: Option<String>,
    pub inf_name: Option<String>,
    pub provider: Option<String>,
    pub version: Option<DriverVersion>,
    pub date: Option<dm_core::version::DriverDate>,
    pub rank: Option<DriverRank>,
    pub problem: Option<u32>,
}

/// The state of a present device; `None` when it is not present.
pub fn device_state(id: &DeviceId) -> Option<DeviceState> {
    let devinst = cfgmgr::locate(&id.0, false).ok()??;
    let get = |key| cfgmgr::property(devinst, key).ok().flatten();
    let string =
        |key, name: &str| get(key).and_then(|p: crate::devprop::RawProperty| p.string(name));
    let name = string(&DEVPKEY_Device_FriendlyName, "FriendlyName")
        .or_else(|| string(&DEVPKEY_Device_DeviceDesc, "DeviceDesc"))
        .unwrap_or_else(|| id.0.clone());
    Some(DeviceState {
        name,
        class: string(&DEVPKEY_Device_Class, "Class"),
        inf_name: string(&DEVPKEY_Device_DriverInfPath, "DriverInfPath"),
        provider: string(&DEVPKEY_Device_DriverProvider, "DriverProvider"),
        version: string(&DEVPKEY_Device_DriverVersion, "DriverVersion")
            .and_then(|v| v.parse().ok()),
        date: get(&DEVPKEY_Device_DriverDate).and_then(|p| p.filetime_date("DriverDate")),
        rank: get(&DEVPKEY_Device_DriverRank)
            .and_then(|p| p.u32("DriverRank"))
            .map(DriverRank),
        problem: crate::install::problem_code(id),
    })
}

/// The signature tier of an installed INF (`%windir%\INF\<inf_name>`) for history, from
/// `SetupVerifyInfFileW` alone: an INF that is not `oemN.inf` and that Windows scores as
/// in-box is `Inbox`; another Microsoft-signed package is reported as `Attestation`, the
/// weaker Microsoft tier, because this check does not read the catalog's EKUs (the same
/// conservative rule as the inventory's DMW-06); Authenticode-only is `Untrusted`.
pub fn installed_signature(windir: &Path, inf_name: &str) -> SignatureKind {
    let oem = is_third_party_inf(inf_name);
    match setupapi::verify_inf(&windir.join("INF").join(inf_name)) {
        InfSignature::Verified { score, .. } => {
            let score = SignerScore(score);
            if score == SignerScore::INBOX && !oem {
                SignatureKind::Inbox
            } else if score.is_microsoft() {
                SignatureKind::Attestation
            } else {
                SignatureKind::Untrusted
            }
        }
        InfSignature::Authenticode { .. } => SignatureKind::Untrusted,
        // An in-box INF whose own catalog is not installed is still Windows' own.
        InfSignature::Failed { .. } if !oem => SignatureKind::Inbox,
        InfSignature::Failed { code } => match setupapi::classify_failure(code) {
            Failure::NoSignature | Failure::CatalogUnusable => SignatureKind::Unsigned,
            Failure::Untrusted => SignatureKind::Untrusted,
            Failure::CheckFailed => SignatureKind::Unknown,
        },
    }
}

/// The update policy from HKLM (ARCHITECTURE.md 8.4), read by the helper itself (D8).
pub fn update_policy() -> UpdatePolicy {
    crate::policy::read()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live, read-only.
    #[test]
    fn present_devices_have_a_state() {
        let devices = crate::install::present_driver_infs().expect("devices");
        let with_driver = devices
            .iter()
            .find(|(_, inf)| inf.is_some())
            .map(|(id, _)| id.clone())
            .expect("a device with a driver");
        let state = device_state(&with_driver).expect("state");
        assert!(!state.name.is_empty());
        assert!(state.inf_name.is_some());
        assert_eq!(device_state(&DeviceId(r"ROOT\NO_SUCH\0000".into())), None);
        let windir = crate::known::windows_directory().expect("windir");
        assert_eq!(
            installed_signature(&windir, "machine.inf"),
            SignatureKind::Inbox
        );
        let _ = update_policy();
    }
}
