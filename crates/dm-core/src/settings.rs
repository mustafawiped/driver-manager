use crate::ts;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    assistant::AssistantSettings,
    error::{AppError, ErrorCode},
    ids::SourceId,
    lang::Language,
};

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
    /// Catalog requests in flight at once (D22, D37): 1 by default, 2 only as an opt-in.
    /// The Catalog publishes no rate or concurrency terms (V-21).
    pub catalog_concurrency: u8,
    /// The assistant (D45). Missing in settings written before it existed: defaults apply.
    #[serde(default)]
    pub assistant: AssistantSettings,
    /// The language of the app: `None` follows Windows (Turkish when its display language is
    /// Turkish, English otherwise). Missing in settings written before it existed.
    #[serde(default)]
    pub language: Option<Language>,
    /// The app looks for a newer release on GitHub when it starts and installs it once
    /// nothing runs. On by default; missing in settings written before it existed.
    #[serde(default = "on")]
    pub auto_update: bool,
}

fn on() -> bool {
    true
}

impl Settings {
    /// The highest `catalog_concurrency` the user may choose.
    pub const MAX_CATALOG_CONCURRENCY: u8 = 2;

    /// `set_settings` refuses anything else with `InvalidInput`: exactly one entry per
    /// `SourceId`, and a Catalog concurrency of 1 or 2.
    pub fn validate(&self) -> Result<(), AppError> {
        let invalid = |what: &str| {
            AppError::new(
                ErrorCode::InvalidInput,
                ts!(tr: "Bu ayarlar geçerli değil.", en: "These settings are not valid."),
            )
            .with_detail(what.to_owned())
        };
        for id in SourceId::ALL {
            let count = self.sources.iter().filter(|s| s.id == id).count();
            if count != 1 {
                return Err(invalid(&format!("source {id:?} listed {count} times")));
            }
        }
        if self.sources.len() != SourceId::ALL.len() {
            return Err(invalid("unknown source entries"));
        }
        if !(1..=Self::MAX_CATALOG_CONCURRENCY).contains(&self.catalog_concurrency) {
            return Err(invalid("catalog concurrency must be 1 or 2"));
        }
        Ok(())
    }

    pub fn is_enabled(&self, id: SourceId) -> bool {
        self.sources.iter().any(|s| s.id == id && s.enabled)
    }
}

impl Default for Settings {
    /// Source defaults follow ARCHITECTURE.md, decisions D2 to D4 and D24: undocumented
    /// chip-vendor endpoints (NVIDIA) start off; the Microsoft Update Catalog and Lenovo start
    /// on, although both are fragile sources; the Driver Store starts on; `Windows.old` and
    /// chosen folders start off.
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
            (SourceId::DriverStore, true),
            (SourceId::WindowsOld, false),
            (SourceId::LocalFolder, false),
        ]
        .into_iter()
        .map(|(id, enabled)| SourceSetting { id, enabled })
        .collect();
        Self {
            sources,
            privacy_notice_accepted: false,
            default_dry_run: false,
            catalog_concurrency: 1,
            assistant: AssistantSettings::default(),
            language: None,
            auto_update: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_validate_and_bad_values_do_not() {
        let settings = Settings::default();
        assert!(settings.validate().is_ok());
        assert!(settings.is_enabled(SourceId::DriverStore));
        assert!(!settings.is_enabled(SourceId::WindowsOld));
        assert!(!settings.is_enabled(SourceId::LocalFolder));

        for concurrency in [0, 3] {
            let bad = Settings {
                catalog_concurrency: concurrency,
                ..Settings::default()
            };
            assert_eq!(bad.validate().unwrap_err().code, ErrorCode::InvalidInput);
        }
        let mut twice = Settings::default();
        twice.sources.push(SourceSetting {
            id: SourceId::Dell,
            enabled: false,
        });
        assert!(twice.validate().is_err());
        let mut missing = Settings::default();
        missing.sources.retain(|s| s.id != SourceId::LocalFolder);
        assert!(missing.validate().is_err());
    }

    #[test]
    fn language_is_optional_and_defaults_to_following_windows() {
        assert_eq!(Settings::default().language, None);
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("language");
        let old: Settings = serde_json::from_value(value).unwrap();
        assert_eq!(old.language, None);
        let english = Settings {
            language: Some(Language::En),
            ..Settings::default()
        };
        let json = serde_json::to_string(&english).unwrap();
        assert!(json.contains("\"language\":\"en\""));
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), english);
    }
}
