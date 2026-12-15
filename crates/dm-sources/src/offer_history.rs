//! The Windows Update offer history (D34): which drivers Windows Update offered for each
//! device at the last complete search. A driver it offered before and no longer offers
//! may have been withdrawn by Microsoft; its Catalog copy then carries
//! `RiskFlag::PossiblyWithdrawn` and is listed only in the all-candidates view.
//!
//! One small JSON file, `<dir>/wua_offer_history.json`, written atomically. Devices are
//! keyed by their redacted instance ID (`DeviceId::redacted`), so the file holds no serial
//! numbers. A damaged or unreadable file starts an empty history; nothing depends on it
//! for safety.

use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use dm_core::{device::InstalledDriver, ids::DeviceId, version::DriverDate};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::clock::{parse_rfc3339, rfc3339};

const FILE_NAME: &str = "wua_offer_history.json";
const FORMAT: u32 = 1;
/// A history older than this says nothing about what Windows Update offers now.
pub const TRUSTED_FOR: Duration = Duration::days(7);
/// Withdrawn offers remembered per device at most; the oldest go first.
const MAX_WITHDRAWN: usize = 50;

/// One offer as the history keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferRecord {
    /// Lowercase GUID.
    pub update_id: String,
    pub title: String,
    pub provider: Option<String>,
    pub date: Option<DriverDate>,
    pub hardware_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Withdrawn {
    offer: OfferRecord,
    /// RFC 3339 UTC.
    withdrawn_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceHistory {
    /// RFC 3339 UTC time of the last complete search.
    checked_at: String,
    offered: Vec<OfferRecord>,
    withdrawn: Vec<Withdrawn>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryFile {
    format: u32,
    devices: BTreeMap<String, DeviceHistory>,
}

/// What the history says about one update for one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferStatus {
    /// Windows Update offered it at the last search.
    Offered,
    /// Windows Update offered it before and no longer does (D34).
    Withdrawn,
    /// A recent search did not offer it.
    NotOffered,
    /// No search in the last 7 days covered the device.
    Unknown,
}

pub struct OfferHistory {
    path: Option<PathBuf>,
    state: Mutex<HistoryFile>,
}

impl OfferHistory {
    /// A history kept only for this run.
    pub fn in_memory() -> Self {
        Self {
            path: None,
            state: Mutex::new(HistoryFile {
                format: FORMAT,
                devices: BTreeMap::new(),
            }),
        }
    }

    /// The history in `<dir>/wua_offer_history.json`; empty when the file is missing or
    /// unreadable.
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        let state = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<HistoryFile>(&bytes).ok())
            .filter(|f| f.format == FORMAT)
            .unwrap_or(HistoryFile {
                format: FORMAT,
                devices: BTreeMap::new(),
            });
        Self {
            path: Some(path),
            state: Mutex::new(state),
        }
    }

    /// Records the offers of a complete search (automatic and optional) for one device.
    /// Offers that were there before and are gone now become withdrawn, unless the device
    /// now runs that driver (`installed`: same date, and same provider when both are
    /// known), because Windows Update stops offering what is installed. Returns the
    /// offers that became withdrawn.
    pub fn record(
        &self,
        device: &DeviceId,
        offers: &[OfferRecord],
        installed: Option<&InstalledDriver>,
        now: OffsetDateTime,
    ) -> Vec<OfferRecord> {
        let at = rfc3339(now);
        let mut state = self.lock();
        let entry = state.devices.entry(device.redacted()).or_default();
        let mut newly = Vec::new();
        for before in &entry.offered {
            let still = offers
                .iter()
                .any(|o| o.update_id.eq_ignore_ascii_case(&before.update_id));
            if still || is_installed(before, installed) {
                continue;
            }
            newly.push(before.clone());
        }
        entry.withdrawn.retain(|w| {
            !offers
                .iter()
                .any(|o| o.update_id.eq_ignore_ascii_case(&w.offer.update_id))
        });
        for offer in &newly {
            entry
                .withdrawn
                .retain(|w| !w.offer.update_id.eq_ignore_ascii_case(&offer.update_id));
            entry.withdrawn.push(Withdrawn {
                offer: offer.clone(),
                withdrawn_at: at.clone(),
            });
        }
        if entry.withdrawn.len() > MAX_WITHDRAWN {
            let drop = entry.withdrawn.len() - MAX_WITHDRAWN;
            entry.withdrawn.drain(..drop);
        }
        entry.offered = offers.to_vec();
        entry.checked_at = at;
        let snapshot = state.clone();
        drop(state);
        self.save(&snapshot);
        newly
    }

    /// What the history says about `update_id` (or, when the IDs differ, an offer with the
    /// same title) for `device` at `now`.
    pub fn status(
        &self,
        device: &DeviceId,
        update_id: &str,
        title: &str,
        now: OffsetDateTime,
    ) -> OfferStatus {
        let state = self.lock();
        let Some(entry) = state.devices.get(&device.redacted()) else {
            return OfferStatus::Unknown;
        };
        let fresh =
            parse_rfc3339(&entry.checked_at).is_some_and(|t| t <= now && now - t < TRUSTED_FOR);
        let title = normalize_title(title);
        let same = |o: &OfferRecord| {
            o.update_id.eq_ignore_ascii_case(update_id)
                || (!title.is_empty() && normalize_title(&o.title) == title)
        };
        // A withdrawal stays known until Windows Update offers the driver again.
        if entry.withdrawn.iter().any(|w| same(&w.offer)) {
            return OfferStatus::Withdrawn;
        }
        if !fresh {
            return OfferStatus::Unknown;
        }
        if entry.offered.iter().any(same) {
            OfferStatus::Offered
        } else {
            OfferStatus::NotOffered
        }
    }

    /// The offers withdrawn for `device`, oldest first.
    pub fn withdrawn(&self, device: &DeviceId) -> Vec<OfferRecord> {
        self.lock()
            .devices
            .get(&device.redacted())
            .map(|e| e.withdrawn.iter().map(|w| w.offer.clone()).collect())
            .unwrap_or_default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HistoryFile> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self, state: &HistoryFile) {
        let Some(path) = &self.path else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let bytes = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
            let tmp = path.with_extension("json.tmp");
            {
                let mut f = fs::File::create(&tmp)?;
                f.write_all(&bytes)?;
                f.sync_all()?;
            }
            fs::rename(&tmp, path)
        })();
        if let Err(e) = result {
            tracing::warn!(error = %e, "could not save the Windows Update offer history");
        }
    }
}

fn is_installed(offer: &OfferRecord, installed: Option<&InstalledDriver>) -> bool {
    let Some(driver) = installed else {
        return false;
    };
    let same_date = offer.date.is_some() && offer.date == driver.date;
    let same_provider = match (&offer.provider, &driver.provider) {
        (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
        _ => true,
    };
    same_date && same_provider
}

/// Lowercase with whitespace collapsed.
pub(crate) fn normalize_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, installed};

    fn t0() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_765_360_800).unwrap()
    }

    fn offer(id: &str, title: &str, date: Option<DriverDate>) -> OfferRecord {
        OfferRecord {
            update_id: id.to_owned(),
            title: title.to_owned(),
            provider: Some("Realtek".to_owned()),
            date,
            hardware_id: r"PCI\VEN_10EC&DEV_8168".to_owned(),
        }
    }

    #[test]
    fn an_offer_that_disappears_is_withdrawn_until_it_returns() {
        let dir = TempDir::new("history");
        let dev = DeviceId(r"PCI\VEN_10EC&DEV_8168\4&1".to_owned());
        let a = offer("aaaa", "Realtek - Net - 1.0", DriverDate::new(2024, 3, 12));
        let b = offer("bbbb", "Realtek - Net - 2.0", DriverDate::new(2025, 1, 1));
        {
            let h = OfferHistory::open(dir.path());
            assert_eq!(h.status(&dev, "aaaa", "", t0()), OfferStatus::Unknown);
            assert!(
                h.record(&dev, &[a.clone(), b.clone()], None, t0())
                    .is_empty()
            );
            assert_eq!(h.status(&dev, "AAAA", "", t0()), OfferStatus::Offered);
            assert_eq!(h.status(&dev, "cccc", "", t0()), OfferStatus::NotOffered);
            // Matched by title when the IDs differ.
            assert_eq!(
                h.status(&dev, "dddd", "realtek -  net - 2.0", t0()),
                OfferStatus::Offered
            );
        }
        // Survives a restart.
        let h = OfferHistory::open(dir.path());
        let later = t0() + Duration::days(1);
        assert_eq!(
            h.record(&dev, std::slice::from_ref(&b), None, later),
            std::slice::from_ref(&a)
        );
        assert_eq!(h.status(&dev, "aaaa", "", later), OfferStatus::Withdrawn);
        assert_eq!(h.withdrawn(&dev), std::slice::from_ref(&a));
        // Still known as withdrawn after the 7 days in which "offered" is trusted.
        assert_eq!(
            h.status(&dev, "aaaa", "", later + Duration::days(30)),
            OfferStatus::Withdrawn
        );
        assert_eq!(
            h.status(&dev, "bbbb", "", later + Duration::days(30)),
            OfferStatus::Unknown
        );
        // Offered again: no longer withdrawn.
        h.record(&dev, &[a.clone(), b], None, later + Duration::days(2));
        assert_eq!(
            h.status(&dev, "aaaa", "", later + Duration::days(2)),
            OfferStatus::Offered
        );
        assert!(h.withdrawn(&dev).is_empty());
    }

    #[test]
    fn an_installed_offer_is_not_withdrawn() {
        let h = OfferHistory::in_memory();
        let dev = DeviceId("X\\Y\\1".to_owned());
        let a = offer("aaaa", "A", DriverDate::new(2020, 1, 1));
        h.record(&dev, &[a], None, t0());
        // test_support::installed has provider Realtek and date 2020-01-01.
        let driver = installed("oem5.inf", None);
        assert!(h.record(&dev, &[], Some(&driver), t0()).is_empty());
        assert_eq!(h.status(&dev, "aaaa", "", t0()), OfferStatus::NotOffered);
    }

    #[test]
    fn a_damaged_file_starts_empty() {
        let dir = TempDir::new("history-bad");
        fs::write(dir.path().join(FILE_NAME), b"{oops").unwrap();
        let h = OfferHistory::open(dir.path());
        let dev = DeviceId("X\\Y\\1".to_owned());
        assert_eq!(h.status(&dev, "a", "", t0()), OfferStatus::Unknown);
        h.record(&dev, &[], None, t0());
        assert!(dir.path().join(FILE_NAME).exists());
    }
}
