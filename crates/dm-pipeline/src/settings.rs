//! User settings (`%LOCALAPPDATA%\DriverManager\settings.json`, ARCHITECTURE.md 18) and the
//! first-run privacy notice gate (D14). Blocking file access; async callers use
//! `tokio::task::spawn_blocking`.

use dm_core::ts;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use dm_core::{
    error::{AppError, ErrorCode},
    ids::SourceId,
    settings::{Settings, SourceSetting},
    source::{SourceDescriptor, SourceInfo},
};

use crate::persist;

/// The settings file name inside the app's `%LOCALAPPDATA%\DriverManager` folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// `<app folder>\settings.json`.
pub fn settings_path(app_dir: &Path) -> PathBuf {
    app_dir.join(SETTINGS_FILE)
}

/// Reads the settings. A missing file gives the defaults (first run, privacy notice not
/// accepted). A damaged file also gives the defaults, so the notice shows again: the
/// safe answer. A readable file is repaired with `normalize`.
pub fn load_settings(path: &Path) -> Settings {
    match persist::read_json::<Settings>(path) {
        Ok(Some(settings)) => normalize(settings),
        Ok(None) => Settings::default(),
        Err(e) => {
            tracing::warn!(error = %e, "settings file ignored; using the defaults");
            Settings::default()
        }
    }
}

/// Validates and writes the settings (`set_settings`): `InvalidInput` when
/// `Settings::validate` refuses them, and the file is left as it was.
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), AppError> {
    settings.validate()?;
    persist::write_json(path, settings)?;
    let enabled: Vec<SourceId> = settings
        .sources
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.id)
        .collect();
    tracing::info!(
        privacy_notice_accepted = settings.privacy_notice_accepted,
        default_dry_run = settings.default_dry_run,
        catalog_concurrency = settings.catalog_concurrency,
        enabled = ?enabled,
        "settings saved"
    );
    Ok(())
}

/// Makes stored settings valid without losing the user's choices: the first entry per
/// source wins, sources missing from the file (added by a newer version) get their
/// default, and a Catalog concurrency out of range falls back to 1.
pub fn normalize(stored: Settings) -> Settings {
    let defaults = Settings::default();
    let mut seen = HashSet::new();
    let mut chosen: Vec<SourceSetting> = stored
        .sources
        .into_iter()
        .filter(|s| seen.insert(s.id))
        .collect();
    for id in SourceId::ALL {
        if !seen.contains(&id) {
            chosen.push(SourceSetting {
                id,
                enabled: defaults.is_enabled(id),
            });
        }
    }
    chosen.sort_by_key(|s| SourceId::ALL.iter().position(|x| *x == s.id));
    let catalog_concurrency =
        if (1..=Settings::MAX_CATALOG_CONCURRENCY).contains(&stored.catalog_concurrency) {
            stored.catalog_concurrency
        } else {
            1
        };
    Settings {
        sources: chosen,
        privacy_notice_accepted: stored.privacy_notice_accepted,
        default_dry_run: stored.default_dry_run,
        catalog_concurrency,
        assistant: stored.assistant,
        language: stored.language,
        auto_update: stored.auto_update,
    }
}

/// `search_updates` fails with `InvalidInput` until the user accepted the first-run
/// privacy notice (D14).
pub fn ensure_search_allowed(settings: &Settings) -> Result<(), AppError> {
    if settings.privacy_notice_accepted {
        Ok(())
    } else {
        Err(AppError::new(
            ErrorCode::InvalidInput,
            ts!(tr: "Sürücü aramadan önce gizlilik bildirimini kabul edin.", en: "Accept the privacy notice before searching for drivers."),
        )
        .with_detail("Settings.privacy_notice_accepted is false (D14)".to_owned()))
    }
}

/// `list_sources`: one entry per registered source, with whether it is on.
pub fn source_infos(descriptors: &[SourceDescriptor], settings: &Settings) -> Vec<SourceInfo> {
    descriptors
        .iter()
        .map(|d| SourceInfo {
            id: d.id,
            name: d.name.to_owned(),
            tier: d.tier,
            priority: d.priority,
            enabled: settings.is_enabled(d.id),
            sends: d.sends.get().to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use dm_core::source::TrustTier;

    use super::*;
    use crate::persist::tests::temp_dir;

    #[test]
    fn missing_or_damaged_files_give_the_defaults() {
        let dir = temp_dir("settings");
        let path = settings_path(&dir);
        assert_eq!(load_settings(&path), Settings::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"[1, 2").unwrap();
        let loaded = load_settings(&path);
        assert_eq!(loaded, Settings::default());
        assert!(!loaded.privacy_notice_accepted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_settings_load_back_and_invalid_ones_are_refused() {
        let dir = temp_dir("settings-save");
        let path = settings_path(&dir);
        let mut settings = Settings {
            privacy_notice_accepted: true,
            catalog_concurrency: 2,
            ..Settings::default()
        };
        settings
            .sources
            .iter_mut()
            .find(|s| s.id == SourceId::MicrosoftUpdateCatalog)
            .unwrap()
            .enabled = false;
        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path), settings);

        let bad = Settings {
            catalog_concurrency: 3,
            ..settings.clone()
        };
        let err = save_settings(&path, &bad).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
        // The file kept the last valid settings.
        assert_eq!(load_settings(&path), settings);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_repairs_without_losing_choices() {
        let mut stored = Settings::default();
        stored.sources.retain(|s| s.id != SourceId::DriverStore);
        stored.sources.insert(
            0,
            SourceSetting {
                id: SourceId::Hp,
                enabled: false,
            },
        );
        stored.catalog_concurrency = 9;
        let fixed = normalize(stored);
        assert!(fixed.validate().is_ok());
        assert!(!fixed.is_enabled(SourceId::Hp));
        assert!(fixed.is_enabled(SourceId::DriverStore));
        assert_eq!(fixed.catalog_concurrency, 1);
        assert_eq!(fixed.sources.len(), SourceId::ALL.len());
    }

    #[test]
    fn searches_wait_for_the_privacy_notice() {
        let err = ensure_search_allowed(&Settings::default()).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
        let accepted = Settings {
            privacy_notice_accepted: true,
            ..Settings::default()
        };
        assert!(ensure_search_allowed(&accepted).is_ok());
    }

    #[test]
    fn source_infos_show_the_switch() {
        let descriptors = [SourceDescriptor {
            id: SourceId::WindowsOld,
            name: "Windows.old",
            tier: TrustTier::LocalCopy,
            priority: 4,
            sends: dm_core::lang::Text::same("Nothing"),
        }];
        let infos = source_infos(&descriptors, &Settings::default());
        assert_eq!(infos.len(), 1);
        assert!(!infos[0].enabled);
        assert_eq!(infos[0].sends, "Nothing");
    }
}
