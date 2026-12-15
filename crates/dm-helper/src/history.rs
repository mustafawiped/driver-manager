//! `%ProgramData%\DriverManager\history.jsonl` (ARCHITECTURE.md 12.3, 18): JSON Lines,
//! UTF-8, one `dm_core::history::HistoryEntry` per line in its camelCase serde form, each
//! line ending in `\n`. Append-only: no line is ever deleted or rewritten. The helper is
//! the only writer (the file's DACL lets Users read only); the app only reads it.

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
};

use dm_core::{
    history::{HistoryAction, HistoryEntry},
    ids::HistoryId,
};

/// The most the helper reads of the history file.
pub const MAX_HISTORY_BYTES: u64 = 64 << 20;

/// The lines for `entries`, each a JSON object followed by `\n`.
pub fn encode(entries: &[HistoryEntry]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for entry in entries {
        serde_json::to_writer(&mut out, entry).map_err(|e| format!("history entry: {e}"))?;
        out.push(b'\n');
    }
    Ok(out)
}

/// Pure. Every entry that parses; lines that do not (a torn last line after a power cut)
/// are skipped.
pub fn parse(text: &str) -> Vec<HistoryEntry> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Pure. The entry `id`, and whether a later `Rollback` or `BackupDeleted` entry names
/// it in `reverts` (12.3).
pub fn find<'a>(
    entries: &'a [HistoryEntry],
    id: &HistoryId,
) -> Option<(&'a HistoryEntry, Vec<&'a HistoryEntry>)> {
    let entry = entries.iter().find(|e| &e.id == id)?;
    let later = entries
        .iter()
        .filter(|e| e.reverts.as_ref() == Some(id))
        .filter(|e| {
            matches!(
                e.action,
                HistoryAction::Rollback | HistoryAction::BackupDeleted
            )
        })
        .collect();
    Some((entry, later))
}

/// Pure. [`parse`] over raw bytes: invalid UTF-8 is replaced, not fatal, so one damaged
/// line costs only that line (the app reads the file the same way).
pub fn parse_bytes(bytes: &[u8]) -> Vec<HistoryEntry> {
    parse(&String::from_utf8_lossy(bytes))
}

/// Reads the whole file. A file larger than [`MAX_HISTORY_BYTES`] is refused rather than
/// cut: entries past a cut could record that a change was already rolled back or its
/// backup deleted, so reading only part of it could allow the same action twice.
pub fn read(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    read_capped(path, MAX_HISTORY_BYTES)
}

fn read_capped(path: &Path, cap: u64) -> Result<Vec<HistoryEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("cannot open history: {e}"))?;
    let too_large = || format!("the history file is larger than {cap} bytes, so it is not used");
    if file
        .metadata()
        .map_err(|e| format!("cannot read history: {e}"))?
        .len()
        > cap
    {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    // One byte more than the cap shows a file that grew after the size check.
    file.take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read history: {e}"))?;
    if bytes.len() as u64 > cap {
        return Err(too_large());
    }
    Ok(parse_bytes(&bytes))
}

/// Appends `entries` in one write and flushes them to disk. The file must exist (the
/// data folder check created it with its DACL); it is never created here.
pub fn append(path: &Path, entries: &[HistoryEntry]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let bytes = encode(entries)?;
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open history: {e}"))?;
    // A torn earlier line must not swallow this one: start on a fresh line.
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::with_capacity(bytes.len() + 1);
    if len > 0 && !ends_with_newline(path, len) {
        buf.push(b'\n');
    }
    buf.extend_from_slice(&bytes);
    file.write_all(&buf)
        .map_err(|e| format!("cannot append history: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("cannot flush history: {e}"))
}

fn ends_with_newline(path: &Path, len: u64) -> bool {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return true;
    };
    let mut last = [0u8; 1];
    f.seek(SeekFrom::Start(len - 1)).is_ok() && f.read_exact(&mut last).is_ok() && last[0] == b'\n'
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::{
        history::RollbackAvailability,
        ids::{DeviceId, JobId},
        job::ItemOutcome,
    };

    use super::*;

    pub(crate) fn entry(id: &str, action: HistoryAction, reverts: Option<&str>) -> HistoryEntry {
        HistoryEntry {
            id: HistoryId(id.into()),
            job_id: JobId("0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10".into()),
            at: "2026-12-15T10:00:00Z".into(),
            action,
            reverts: reverts.map(|r| HistoryId(r.into())),
            device_id: DeviceId(r"PCI\VEN_1&DEV_2\3".into()),
            device_name: "Device".into(),
            source: None,
            from: None,
            to: None,
            package_sha256: None,
            published_inf: Some("oem7.inf".into()),
            package_added_by_job: true,
            backup_dir: None,
            restore_point_sequence: Some(12),
            outcome: ItemOutcome::Skipped("x".into()),
            rollback: RollbackAvailability::Available,
        }
    }

    #[test]
    fn lines_round_trip_and_torn_lines_are_skipped() {
        let a = entry("a", HistoryAction::Install, None);
        let b = entry("b", HistoryAction::Rollback, Some("a"));
        let bytes = encode(&[a.clone(), b.clone()]).expect("encode");
        let text = String::from_utf8(bytes).expect("utf8");
        assert_eq!(text.lines().count(), 2);
        assert!(text.ends_with('\n'));
        assert!(text.contains("\"packageAddedByJob\":true"));
        let torn = format!("{text}{{\"id\":\"c\",\"jobI");
        assert_eq!(parse(&torn), vec![a.clone(), b.clone()]);
        let all = vec![a, b];
        let (found, later) = find(&all, &HistoryId("a".into())).expect("found");
        assert_eq!(found.id.0, "a");
        assert_eq!(later.len(), 1);
        assert!(find(&all, &HistoryId("z".into())).is_none());
    }

    #[test]
    fn append_only_adds_lines() {
        let dir = std::env::temp_dir().join(format!("dm-history-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).expect("dir");
        let path = dir.join("history.jsonl");
        assert!(
            append(&path, &[entry("a", HistoryAction::Install, None)]).is_err(),
            "never creates"
        );
        std::fs::write(&path, b"{\"torn").expect("seed");
        append(&path, &[entry("a", HistoryAction::Install, None)]).expect("append");
        append(
            &path,
            &[entry("b", HistoryAction::BackupDeleted, Some("a"))],
        )
        .expect("append");
        let all = read(&path).expect("read");
        assert_eq!(
            all.iter().map(|e| e.id.0.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(
            std::fs::read_to_string(&path)
                .expect("text")
                .starts_with("{\"torn\n")
        );
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn invalid_utf8_costs_only_its_line_and_oversized_files_are_refused() {
        let dir = std::env::temp_dir().join(format!("dm-history-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).expect("dir");
        let path = dir.join("history.jsonl");
        let mut bytes = encode(&[entry("a", HistoryAction::Install, None)]).expect("a");
        // A damaged line, with a multi-byte character cut in half.
        bytes.extend_from_slice(b"{\"id\":\"\xE2\x82\"}\n");
        bytes.extend(encode(&[entry("b", HistoryAction::Rollback, Some("a"))]).expect("b"));
        std::fs::write(&path, &bytes).expect("write");
        let all = read(&path).expect("read");
        assert_eq!(
            all.iter().map(|e| e.id.0.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );

        // A cap that would cut the file anywhere is refused instead, even inside a
        // multi-byte character or before a later `Rollback` entry.
        let len = bytes.len() as u64;
        assert!(read_capped(&path, len).is_ok());
        for cap in [len - 1, len / 2, 1] {
            let err = read_capped(&path, cap).unwrap_err();
            assert!(err.contains("larger than"), "{err}");
        }
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
