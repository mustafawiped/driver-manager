use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::SourceId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceSetting {
    pub id: SourceId,
    pub enabled: bool,
}

/// User preferences, stored in `%LOCALAPPDATA%\DriverManager\settings.json`.
/// Security policy (allow-list, publisher pins, signature rules) is NOT here: it is
/// compiled in, and the UI can only narrow it (turn sources off), never widen it.
/// Whether attestation-signed packages are allowed is an administrator's policy
/// (`UpdatePolicy::allow_attestation_signed`), which Settings shows read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// One entry per `SourceId`.
    pub sources: Vec<SourceSetting>,
    /// The user accepted the first-run notice that lists what each enabled source receives
    /// (D14). Off by default; `search_updates` fails with `InvalidInput` until it is on.
    pub privacy_notice_accepted: bool,
    /// Start every plan as a dry run.
    pub default_dry_run: bool,
}

impl Default for Settings {
    /// Source defaults follow ARCHITECTURE.md, decisions D2 to D4: undocumented chip-vendor
    /// endpoints (NVIDIA) start off; the Microsoft Update Catalog and Lenovo start on,
    /// although both are fragile sources (D4 asks whether Lenovo should start off).
    fn default() -> Self {
        let sources = [
            (SourceId::WindowsUpdate, true),
            (SourceId::MicrosoftUpdateCatalog, true),
            (SourceId::Dell, true),
            (SourceId::Hp, true),
            (SourceId::Lenovo, true),
            (SourceId::Asus, true),
            (SourceId::Acer, true),
            (SourceId::Msi, true),
            (SourceId::Surface, true),
            (SourceId::Nvidia, false),
            (SourceId::Amd, true),
            (SourceId::Intel, true),
            (SourceId::Realtek, true),
        ]
        .into_iter()
        .map(|(id, enabled)| SourceSetting { id, enabled })
        .collect();
        Self {
            sources,
            privacy_notice_accepted: false,
            default_dry_run: false,
        }
    }
}
