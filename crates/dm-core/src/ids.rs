use serde::{Deserialize, Serialize};
use ts_rs::TS;

// serde already writes a newtype struct as its inner value, and ts-rs renders it as the
// inner type. Section 19 pins the wire shape.
macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        #[ts(export)]
        pub struct $name(pub String);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_owned())
            }
        }
    };
}

string_id! {
    /// PnP device instance ID, e.g. `PCI\VEN_8086&DEV_A0F0&SUBSYS_...\3&11583659&0&A3`.
    DeviceId
}
impl DeviceId {
    /// The ID for log lines: see [`redact_device_id`].
    pub fn redacted(&self) -> String {
        redact_device_id(&self.0)
    }
}

/// A device instance ID with its last segment (the instance part, which for USB and some
/// other buses is the device's serial number) replaced by an 8-digit hash, so that log lines
/// can be correlated without recording serials (ARCHITECTURE.md 16). The enumerator and the
/// device part are kept: `USB\VID_1A86&PID_55D3\5&2A3B&0&1` becomes
/// `USB\VID_1A86&PID_55D3\#1f0c3a9b`. The hash is FNV-1a over the upper-cased segment, so the
/// same device gives the same value in every run. An ID without a backslash is returned whole.
pub fn redact_device_id(id: &str) -> String {
    match id.rsplit_once('\\') {
        Some((head, instance)) => {
            let mut hash: u32 = 0x811c_9dc5;
            for byte in instance.bytes().map(|b| b.to_ascii_uppercase()) {
                hash ^= u32::from(byte);
                hash = hash.wrapping_mul(0x0100_0193);
            }
            format!("{head}\\#{hash:08x}")
        }
        None => id.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redaction_hides_the_instance_part_only() {
        let a = redact_device_id(r"USB\VID_1A86&PID_55D3\5&2A3B&0&1");
        assert!(a.starts_with(r"USB\VID_1A86&PID_55D3\#"), "{a}");
        assert_eq!(a.len(), r"USB\VID_1A86&PID_55D3\#".len() + 8);
        assert!(!a.contains("2A3B"));
        // Stable and case-insensitive, so log lines can be correlated.
        assert_eq!(a, redact_device_id(r"USB\VID_1A86&PID_55D3\5&2a3b&0&1"));
        assert_ne!(a, redact_device_id(r"USB\VID_1A86&PID_55D3\5&2A3B&0&2"));
        assert_eq!(redact_device_id("ROOT"), "ROOT");
        assert_eq!(
            DeviceId::from(r"PCI\VEN_8086&DEV_51E8\3&11583659&0&A3").redacted(),
            redact_device_id(r"PCI\VEN_8086&DEV_51E8\3&11583659&0&A3")
        );
    }
}

string_id! {
    /// Backend-minted handle of a driver candidate.
    CandidateId
}
string_id! {
    /// Handle of a computed install or rollback plan.
    PlanId
}
string_id! {
    /// Handle of a running or finished job. Lowercase UUID v4; the helper rejects any
    /// other form (ARCHITECTURE.md 4.3) and uses it as a log field only.
    JobId
}
string_id! {
    /// Key of one entry in the action history. Lowercase UUID v4, minted by the helper;
    /// it rejects any other form (ARCHITECTURE.md 4.3).
    HistoryId
}
string_id! {
    /// Handle of an official vendor page the UI may ask the backend to open.
    LinkId
}

/// Driver sources known to v1, in the spec's priority order. `Acer`, `Msi` and `Surface`
/// are link-out sources (ARCHITECTURE.md 9.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum SourceId {
    WindowsUpdate,
    MicrosoftUpdateCatalog,
    Dell,
    Hp,
    Lenovo,
    Asus,
    Acer,
    Msi,
    Surface,
    Nvidia,
    Amd,
    Intel,
    Realtek,
}
