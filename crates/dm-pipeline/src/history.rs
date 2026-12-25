//! Reading the helper's action history (ARCHITECTURE.md 12.3, 18): `list_history`, and the
//! entries that rollback and backup-deletion plans start from.
//!
//! Format: `%ProgramData%\DriverManager\history.jsonl`, written by the helper only, read
//! by the app. UTF-8, one `dm_core::history::HistoryEntry` per line as camelCase JSON
//! (`serde_json`), oldest first, append-only: no line is ever deleted or rewritten. Blank
//! lines are ignored. A line that does not parse (for example the last line while the
//! helper is still writing it) is skipped and logged, never fatal.
//!
//! The rollback availability written with an entry is only its state at that time. The
//! current one is derived from later entries whose `reverts` names it (12.3): a later
//! `Rollback` that succeeded (`RolledBack`) makes the entry unavailable, and so does a
//! later `BackupDeleted` that did not fail. A later entry that failed, was blocked or was
//! cancelled changed nothing, so it leaves the entry as it was.

use dm_core::ts;
use std::{collections::HashMap, fs, io, path::Path};

use dm_core::{
    device::Device,
    error::{AppError, ErrorCode},
    history::{HistoryAction, HistoryEntry, RollbackAvailability},
    ids::HistoryId,
    ipc::HistoryQuery,
    job::ItemOutcome,
};

/// The file name under `%ProgramData%\DriverManager`.
pub const HISTORY_FILE: &str = "history.jsonl";

/// The history is small (one line per device change), but a damaged or hostile file must
/// not exhaust memory: reading stops at this size.
pub const MAX_HISTORY_BYTES: u64 = 64 << 20;

pub(crate) fn already_rolled_back_text() -> &'static str {
    ts!(tr: "Bu değişiklik zaten geri alındı.", en: "This change was already rolled back.")
}
pub(crate) fn backup_deleted_text() -> &'static str {
    ts!(tr: "Önceki sürücünün yedeği silindi.", en: "The previous driver's backup was deleted.")
}

/// Whether a later entry that names this one changed something.
fn took_effect(entry: &HistoryEntry) -> bool {
    match entry.action {
        HistoryAction::Rollback => matches!(entry.outcome, ItemOutcome::RolledBack(_)),
        HistoryAction::BackupDeleted => !matches!(
            entry.outcome,
            ItemOutcome::Failed(_)
                | ItemOutcome::Blocked(_)
                | ItemOutcome::Cancelled
                | ItemOutcome::Skipped(_)
        ),
        HistoryAction::Install
        | HistoryAction::VendorInstall
        | HistoryAction::Remove
        | HistoryAction::Reinstall => false,
    }
}

/// Sets each entry's `rollback` to its current availability (see the module docs).
pub fn derive_availability(entries: &mut [HistoryEntry]) {
    let mut reason: HashMap<HistoryId, &'static str> = HashMap::new();
    for later in entries.iter().filter(|e| took_effect(e)) {
        if let Some(target) = &later.reverts {
            let text = match later.action {
                HistoryAction::Rollback => already_rolled_back_text(),
                _ => backup_deleted_text(),
            };
            // A rollback outranks a backup deletion as the reason.
            let slot = reason.entry(target.clone()).or_insert(text);
            if text == already_rolled_back_text() {
                *slot = text;
            }
        }
    }
    for entry in entries {
        if let Some(text) = reason.get(&entry.id) {
            entry.rollback = RollbackAvailability::Unavailable {
                reason: (*text).to_owned(),
            };
        }
    }
}

/// Whether some later entry deleted this entry's backup.
pub(crate) fn backup_deleted(entries: &[HistoryEntry], id: &HistoryId) -> bool {
    entries.iter().any(|e| {
        e.action == HistoryAction::BackupDeleted && e.reverts.as_ref() == Some(id) && took_effect(e)
    })
}

/// Parses history text; returns the entries in file order and the number of lines skipped.
pub fn parse_history(text: &str) -> (Vec<HistoryEntry>, usize) {
    let mut entries = Vec::new();
    let mut skipped = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<HistoryEntry>(line) {
            Ok(entry) => entries.push(entry),
            Err(_) => skipped += 1,
        }
    }
    (entries, skipped)
}

/// Every entry of the history file, oldest first, with derived availability. A missing
/// file is an empty history. Blocking.
pub fn read_history(path: &Path) -> Result<Vec<HistoryEntry>, AppError> {
    let failed = |e: io::Error| {
        AppError::new(
            ErrorCode::Internal,
            ts!(tr: "Geçmiş okunamadı.", en: "The history could not be read."),
        )
        .with_detail(format!("{HISTORY_FILE}: {e}"))
    };
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(failed(e)),
    };
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut io::Read::take(file, MAX_HISTORY_BYTES), &mut bytes)
        .map_err(failed)?;
    let text = String::from_utf8_lossy(&bytes);
    let (mut entries, skipped) = parse_history(&text);
    if skipped > 0 {
        tracing::warn!(skipped, "history lines that do not parse were skipped");
    }
    derive_availability(&mut entries);
    Ok(entries)
}

/// `list_history`: newest first, optionally one device's entries only (compared without
/// regard to case); the newest `limit` entries, or every entry when `limit` is `None`.
pub fn select(mut entries: Vec<HistoryEntry>, query: &HistoryQuery) -> Vec<HistoryEntry> {
    if let Some(device) = &query.device {
        entries.retain(|e| e.device_id.0.eq_ignore_ascii_case(&device.0));
    }
    entries.reverse();
    if let Some(limit) = query.limit {
        entries.truncate(limit as usize);
    }
    entries
}

/// D12: the history entry of the newest change this app made to `device`, when the device
/// no longer uses the driver that change installed (Windows Update or the user replaced
/// it since). `None` when the newest effective change was a rollback or a removal, when no
/// change of ours took effect, or when the device still uses our driver. A reinstall keeps
/// the driver, so it does not count. `entries` may be in any order; entries of other devices
/// are ignored.
pub fn changed_since_install(device: &Device, entries: &[HistoryEntry]) -> Option<HistoryId> {
    let newest = entries
        .iter()
        .filter(|e| e.device_id.0.eq_ignore_ascii_case(&device.id.0))
        .filter(|e| match e.action {
            HistoryAction::Install | HistoryAction::VendorInstall => {
                matches!(e.outcome, ItemOutcome::Installed(_))
            }
            HistoryAction::Rollback => matches!(e.outcome, ItemOutcome::RolledBack(_)),
            // Recorded only when the driver went, so a failed one counts too.
            HistoryAction::Remove => {
                matches!(
                    e.outcome,
                    ItemOutcome::Installed(_) | ItemOutcome::Failed(_)
                )
            }
            HistoryAction::BackupDeleted | HistoryAction::Reinstall => false,
        })
        .max_by(|a, b| a.at.cmp(&b.at))?;
    if matches!(
        newest.action,
        HistoryAction::Rollback | HistoryAction::Remove
    ) {
        return None;
    }
    let ours = newest
        .published_inf
        .as_deref()
        .or_else(|| newest.to.as_ref().and_then(|t| t.inf_name.as_deref()));
    let now = device.driver.as_ref();
    let same = match (ours, now) {
        (_, None) => false,
        (Some(inf), Some(d)) => d.inf_name.eq_ignore_ascii_case(inf),
        // No INF name recorded: compare the version the change installed.
        (None, Some(d)) => newest
            .to
            .as_ref()
            .and_then(|t| t.version.as_ref())
            .is_some_and(|v| d.version.as_ref() == Some(v)),
    };
    (!same).then(|| newest.id.clone())
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::{
        ids::{DeviceId, JobId, SourceId},
        job::InstallReport,
        plan::DriverSnapshot,
        signature::SignatureKind,
    };

    use super::*;
    use crate::persist::tests::temp_dir;

    pub(crate) fn snapshot(inf: &str, version: &str) -> DriverSnapshot {
        DriverSnapshot {
            inf_name: Some(inf.into()),
            provider: Some("Realtek".into()),
            version: Some(version.parse().unwrap()),
            date: None,
            signature: SignatureKind::Whql,
        }
    }

    pub(crate) fn installed() -> ItemOutcome {
        ItemOutcome::Installed(InstallReport {
            published_inf: Some("oem42.inf".into()),
            devices_updated: Vec::new(),
            also_updated: Vec::new(),
            reboot_required: false,
        })
    }

    pub(crate) fn entry(id: &str, action: HistoryAction, device: &str) -> HistoryEntry {
        HistoryEntry {
            id: HistoryId::from(id),
            job_id: JobId::from("00000000-0000-4000-8000-000000000001"),
            at: "2026-12-14T10:00:00Z".into(),
            action,
            reverts: None,
            device_id: DeviceId::from(device),
            device_name: "Realtek PCIe GbE Family Controller".into(),
            source: Some(SourceId::MicrosoftUpdateCatalog),
            from: Some(snapshot("oem12.inf", "1.0.0.0")),
            to: Some(snapshot("oem42.inf", "2.0.0.0")),
            package_sha256: Some("ab".repeat(32)),
            published_inf: Some("oem42.inf".into()),
            package_added_by_job: true,
            backup_dir: Some("backups\\h1".into()),
            restore_point_sequence: Some(7),
            outcome: installed(),
            rollback: RollbackAvailability::Available,
        }
    }

    pub(crate) fn reverting(
        id: &str,
        action: HistoryAction,
        target: &str,
        outcome: ItemOutcome,
    ) -> HistoryEntry {
        HistoryEntry {
            reverts: Some(HistoryId::from(target)),
            outcome,
            rollback: RollbackAvailability::Unavailable {
                reason: "n/a".into(),
            },
            ..entry(id, action, r"PCI\VEN_10EC&DEV_8168\1")
        }
    }

    pub(crate) fn write_history(path: &Path, entries: &[HistoryEntry]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = entries
            .iter()
            .map(|e| serde_json::to_string(e).unwrap() + "\n")
            .collect();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn availability_follows_later_entries_that_took_effect() {
        let mut entries = vec![
            entry("a", HistoryAction::Install, r"PCI\X\1"),
            entry("b", HistoryAction::Install, r"PCI\X\1"),
            entry("c", HistoryAction::Install, r"PCI\X\1"),
            reverting(
                "r1",
                HistoryAction::Rollback,
                "a",
                ItemOutcome::RolledBack(InstallReport {
                    published_inf: None,
                    devices_updated: Vec::new(),
                    also_updated: Vec::new(),
                    reboot_required: false,
                }),
            ),
            reverting(
                "r2",
                HistoryAction::Rollback,
                "b",
                ItemOutcome::Failed(AppError::new(ErrorCode::RollbackFailed, "x")),
            ),
            reverting("d1", HistoryAction::BackupDeleted, "c", installed()),
        ];
        derive_availability(&mut entries);
        assert_eq!(
            entries[0].rollback,
            RollbackAvailability::Unavailable {
                reason: already_rolled_back_text().into()
            }
        );
        let mut english = entries.clone();
        dm_core::lang::with(dm_core::lang::Language::En, || {
            derive_availability(&mut english)
        });
        assert_eq!(
            english[0].rollback,
            RollbackAvailability::Unavailable {
                reason: "This change was already rolled back.".into()
            }
        );
        // A failed rollback changed nothing.
        assert_eq!(entries[1].rollback, RollbackAvailability::Available);
        assert_eq!(
            entries[2].rollback,
            RollbackAvailability::Unavailable {
                reason: backup_deleted_text().into()
            }
        );
        assert!(backup_deleted(&entries, &HistoryId::from("c")));
        assert!(!backup_deleted(&entries, &HistoryId::from("a")));
    }

    #[test]
    fn reads_lines_skips_damage_and_selects_newest_first() {
        let dir = temp_dir("history");
        let path = dir.join(HISTORY_FILE);
        assert_eq!(read_history(&path).unwrap(), Vec::new());
        write_history(
            &path,
            &[
                entry("a", HistoryAction::Install, r"PCI\X\1"),
                entry("b", HistoryAction::Install, r"PCI\Y\1"),
                entry("c", HistoryAction::Install, r"pci\x\1"),
            ],
        );
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("\n{\"id\": \"half a line");
        fs::write(&path, text).unwrap();
        let all = read_history(&path).unwrap();
        assert_eq!(all.len(), 3);

        let ids = |v: Vec<HistoryEntry>| v.into_iter().map(|e| e.id.0).collect::<Vec<_>>();
        assert_eq!(
            ids(select(all.clone(), &HistoryQuery::default())),
            ["c", "b", "a"]
        );
        let one_device = HistoryQuery {
            device: Some(DeviceId::from(r"PCI\X\1")),
            limit: None,
        };
        assert_eq!(ids(select(all.clone(), &one_device)), ["c", "a"]);
        let limited = HistoryQuery {
            device: None,
            limit: Some(1),
        };
        assert_eq!(ids(select(all, &limited)), ["c"]);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_device_whose_driver_was_replaced_since_our_install_is_flagged() {
        use crate::status::tests::{device as dev, with_driver};
        let mut device = with_driver(dev(r"PCI\VEN_10EC&DEV_8168\1", "Net"), "oem42.inf");
        let mut ours = entry("h1", HistoryAction::Install, r"pci\ven_10ec&dev_8168\1");
        ours.at = "2026-12-14T10:00:00Z".into();

        // Still ours.
        device.driver.as_mut().unwrap().inf_name = "OEM42.INF".into();
        assert_eq!(
            changed_since_install(&device, std::slice::from_ref(&ours)),
            None
        );

        // Replaced by another package.
        device.driver.as_mut().unwrap().inf_name = "oem77.inf".into();
        assert_eq!(
            changed_since_install(&device, std::slice::from_ref(&ours)),
            Some(HistoryId::from("h1"))
        );

        // A later rollback by us explains the change.
        let mut back = reverting(
            "h2",
            HistoryAction::Rollback,
            "h1",
            ItemOutcome::RolledBack(InstallReport {
                published_inf: None,
                devices_updated: Vec::new(),
                also_updated: Vec::new(),
                reboot_required: false,
            }),
        );
        back.device_id = ours.device_id.clone();
        back.at = "2026-12-14T11:00:00Z".into();
        assert_eq!(
            changed_since_install(&device, &[back.clone(), ours.clone()]),
            None
        );

        // A failed install changed nothing; other devices' entries do not count.
        let mut failed = entry("h3", HistoryAction::Install, r"PCI\VEN_10EC&DEV_8168\1");
        failed.at = "2026-12-14T12:00:00Z".into();
        failed.outcome = ItemOutcome::Cancelled;
        let other = entry("h4", HistoryAction::Install, r"PCI\OTHER\1");
        assert_eq!(changed_since_install(&device, &[failed, other, back]), None);

        // So does a removal by us; a reinstall leaves the install as the newest change.
        let mut removed = entry("h5", HistoryAction::Remove, r"PCI\VEN_10EC&DEV_8168\1");
        removed.at = "2026-12-14T11:00:00Z".into();
        assert_eq!(
            changed_since_install(&device, &[ours.clone(), removed]),
            None
        );
        let mut again = entry("h6", HistoryAction::Reinstall, r"PCI\VEN_10EC&DEV_8168\1");
        again.at = "2026-12-14T11:00:00Z".into();
        assert_eq!(
            changed_since_install(&device, &[ours, again]),
            Some(HistoryId::from("h1"))
        );
    }
}
