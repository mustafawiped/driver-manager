//! Small JSON files the app keeps under `%LOCALAPPDATA%\DriverManager` (ARCHITECTURE.md
//! 18): written to a temporary file next to the target and renamed over it, so a crash
//! never leaves half a file. Blocking; async callers use `tokio::task::spawn_blocking`.

use dm_core::ts;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use dm_core::{
    error::{AppError, ErrorCode},
    source::FreshnessRecord,
};
use serde::{Serialize, de::DeserializeOwned};

/// The freshness records of the sources (D39), in the cache folder.
pub const FRESHNESS_FILE: &str = "freshness.json";

/// Reads a JSON file. `Ok(None)` when it does not exist.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, AppError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::Internal,
                ts!(tr: "Bir ayar dosyası okunamadı.", en: "A settings file could not be read."),
            )
            .with_detail(format!("{}: {e}", file_name(path))));
        }
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|e| {
        AppError::new(
            ErrorCode::Internal,
            ts!(tr: "Bir ayar dosyası bozuk.", en: "A settings file is damaged."),
        )
        .with_detail(format!("{}: {e}", file_name(path)))
    })
}

/// Writes `value` as pretty JSON: to `<name>.tmp`, flushed, then renamed over the target
/// (on Windows `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`). Creates the folder.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let failed = |e: std::io::Error| {
        AppError::new(
            ErrorCode::Internal,
            ts!(tr: "Bir ayar dosyası kaydedilemedi.", en: "A settings file could not be saved."),
        )
        .with_detail(format!("{}: {e}", file_name(path)))
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| {
        AppError::new(
            ErrorCode::Internal,
            ts!(tr: "Bir ayar dosyası kaydedilemedi.", en: "A settings file could not be saved."),
        )
        .with_detail(e.to_string())
    })?;
    let temp = temp_path(path);
    let mut file = fs::File::create(&temp).map_err(failed)?;
    file.write_all(&bytes).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    drop(file);
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        failed(e)
    })
}

/// Loads the freshness records (D39); an absent or damaged file gives none, which only
/// means the next search cannot tell whether a source went back.
pub fn load_freshness(path: &Path) -> Vec<FreshnessRecord> {
    match read_json(path) {
        Ok(records) => records.unwrap_or_default(),
        Err(e) => {
            tracing::warn!(error = %e, "freshness records ignored");
            Vec::new()
        }
    }
}

pub fn save_freshness(path: &Path, records: &[FreshnessRecord]) -> Result<(), AppError> {
    write_json(path, &records)
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Only the file name goes into errors and logs: the folder contains the account name
/// (ARCHITECTURE.md 16).
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::ids::SourceId;

    use super::*;

    /// A fresh, empty folder under the system temp folder.
    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dm-pipeline-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn freshness_round_trips_and_missing_files_are_empty() {
        let dir = temp_dir("freshness");
        let path = dir.join("cache").join(FRESHNESS_FILE);
        assert!(load_freshness(&path).is_empty());
        let records = vec![FreshnessRecord {
            source: SourceId::MicrosoftUpdateCatalog,
            checked_at: "2026-12-13T10:00:00Z".into(),
            metadata_version: None,
            newest_driver: None,
        }];
        save_freshness(&path, &records).unwrap();
        assert_eq!(load_freshness(&path), records);
        assert!(!temp_path(&path).exists());
        fs::write(&path, b"{ not json").unwrap();
        assert!(load_freshness(&path).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
