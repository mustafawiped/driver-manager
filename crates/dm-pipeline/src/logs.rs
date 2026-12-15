//! `list_log`: the History view's Log tab reads the app and helper logs (ARCHITECTURE.md
//! 16, 19), filtered by job or device.
//!
//! Format, as `src-tauri/src/logging.rs` writes it (and the helper, which uses the same
//! `tracing-subscriber` JSON layer): one JSON object per line,
//! `{"timestamp":"<RFC 3339 UTC>","level":"INFO|WARN|ERROR|DEBUG|TRACE",
//! "fields":{"message":"…",<event fields>},"target":"…","span":{<fields>,"name":"…"}}`,
//! where `span` is the current span (`with_current_span(true)`, `with_span_list(false)`)
//! and is missing outside one. App files: `%LOCALAPPDATA%\DriverManager\logs\app\
//! app.<YYYY-MM-DD>.jsonl`; helper files: `%ProgramData%\DriverManager\logs\helper\
//! *.jsonl`. Every `*.jsonl` file directly in either folder is read.
//!
//! `job_id` and `device_id` are taken from the event's fields, else from its span. Device
//! IDs are written redacted (`DeviceId::redacted`), so a device filter matches the
//! redacted form (and the plain form, should a line carry it). `DEBUG` and `TRACE` lines
//! are not shown. Lines that do not parse are skipped. The other event fields follow the
//! message as `key=value`, so the Log tab shows sizes, hashes and API codes too.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use dm_core::{
    error::AppError,
    ids::{DeviceId, JobId},
    ipc::{LogQuery, LogRecord},
    job::LogLevel,
};
use serde_json::{Map, Value};

/// `list_log` returns at most this many records.
pub const MAX_LOG_RECORDS: u32 = 5_000;
/// What `LogQuery::limit = None` returns.
pub const DEFAULT_LOG_RECORDS: u32 = 1_000;
/// At most this much of each file is read.
pub const MAX_LOG_FILE_BYTES: u64 = 64 << 20;
/// The newest this many files of each folder are read (the app keeps 14 days, the
/// helper 30).
pub const MAX_LOG_FILES: usize = 31;

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn field<'a>(
    fields: Option<&'a Map<String, Value>>,
    span: Option<&'a Map<String, Value>>,
    key: &str,
) -> Option<String> {
    fields
        .and_then(|f| f.get(key))
        .or_else(|| span.and_then(|s| s.get(key)))
        .map(text)
        .filter(|s| !s.is_empty())
}

/// One log line as a record; `None` for lines that do not parse and for DEBUG and TRACE.
pub fn parse_line(line: &str) -> Option<LogRecord> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let object = value.as_object()?;
    let level = match object.get("level")?.as_str()?.to_ascii_uppercase().as_str() {
        "INFO" => LogLevel::Info,
        "WARN" => LogLevel::Warn,
        "ERROR" => LogLevel::Error,
        _ => return None,
    };
    let at = object.get("timestamp")?.as_str()?.to_owned();
    let fields = object.get("fields").and_then(Value::as_object);
    let span = object.get("span").and_then(Value::as_object);
    let mut message = fields
        .and_then(|f| f.get("message"))
        .map(text)
        .unwrap_or_default();
    let extra: Vec<String> = fields
        .into_iter()
        .flatten()
        .filter(|(k, _)| !matches!(k.as_str(), "message" | "job_id" | "device_id"))
        .map(|(k, v)| format!("{k}={}", text(v)))
        .collect();
    if !extra.is_empty() {
        if !message.is_empty() {
            message.push(' ');
        }
        message.push('(');
        message.push_str(&extra.join(", "));
        message.push(')');
    }
    Some(LogRecord {
        at,
        level,
        message,
        job_id: field(fields, span, "job_id").map(JobId),
        device_id: field(fields, span, "device_id").map(DeviceId),
    })
}

fn matches(record: &LogRecord, query: &LogQuery, redacted_device: Option<&str>) -> bool {
    if let Some(job) = &query.job
        && record
            .job_id
            .as_ref()
            .is_none_or(|j| !j.0.eq_ignore_ascii_case(&job.0))
    {
        return false;
    }
    if let Some(device) = &query.device {
        let Some(have) = &record.device_id else {
            return false;
        };
        let redacted = redacted_device.unwrap_or_default();
        if !(have.0.eq_ignore_ascii_case(redacted) || have.0.eq_ignore_ascii_case(&device.0)) {
            return false;
        }
    }
    true
}

/// The newest [`MAX_LOG_FILES`] `*.jsonl` files directly in `dir` (by name, which starts
/// with the date for the app's files; by modification time otherwise). A missing folder
/// has none.
fn log_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = read
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("jsonl"))
        })
        .map(|p| {
            let modified = fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (modified, p)
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    files.truncate(MAX_LOG_FILES);
    files.into_iter().map(|(_, p)| p).collect()
}

fn read_capped(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    io::Read::read_to_end(
        &mut io::Read::take(fs::File::open(path)?, MAX_LOG_FILE_BYTES),
        &mut bytes,
    )?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// `list_log` over the given folders: the newest `limit` matching records (default
/// [`DEFAULT_LOG_RECORDS`], capped at [`MAX_LOG_RECORDS`]), returned oldest first. A folder
/// or file that cannot be read is skipped. Blocking.
pub fn list_log(dirs: &[&Path], query: &LogQuery) -> Result<Vec<LogRecord>, AppError> {
    let limit = query
        .limit
        .unwrap_or(DEFAULT_LOG_RECORDS)
        .min(MAX_LOG_RECORDS) as usize;
    let redacted = query.device.as_ref().map(DeviceId::redacted);
    let mut records = Vec::new();
    for dir in dirs {
        for file in log_files(dir) {
            let Ok(text) = read_capped(&file) else {
                continue;
            };
            records.extend(
                text.lines()
                    .filter_map(parse_line)
                    .filter(|r| matches(r, query, redacted.as_deref())),
            );
        }
    }
    // RFC 3339 UTC timestamps of one format sort as text.
    records.sort_by(|a, b| a.at.cmp(&b.at));
    let skip = records.len().saturating_sub(limit);
    records.drain(..skip);
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persist::tests::temp_dir;

    const DEVICE: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15\4&1&0&00E4";

    fn line(at: &str, level: &str, message: &str, extra: &str, span: &str) -> String {
        format!(
            r#"{{"timestamp":"{at}","level":"{level}","fields":{{"message":"{message}"{extra}}},"target":"x"{span}}}"#
        )
    }

    #[test]
    fn parses_tracing_json_lines() {
        let device = DeviceId::from(DEVICE).redacted().replace('\\', "\\\\");
        let l = line(
            "2026-12-14T21:44:10.623099Z",
            "INFO",
            "download finished",
            r#","bytes":1234,"sha256":"abcd""#,
            &format!(r#","span":{{"job_id":"j1","device_id":"{device}","name":"job.item"}}"#),
        );
        let r = parse_line(&l).unwrap();
        assert_eq!(r.level, LogLevel::Info);
        assert_eq!(r.at, "2026-12-14T21:44:10.623099Z");
        assert_eq!(r.message, "download finished (bytes=1234, sha256=abcd)");
        assert_eq!(r.job_id, Some(JobId::from("j1")));
        assert_eq!(
            r.device_id,
            Some(DeviceId(DeviceId::from(DEVICE).redacted()))
        );
        assert!(parse_line(&line("t", "DEBUG", "m", "", "")).is_none());
        assert!(parse_line("not json").is_none());
        assert!(parse_line(r#"{"level":"INFO"}"#).is_none());
        let warn = parse_line(&line("t", "WARN", "m", r#","job_id":"j2""#, "")).unwrap();
        assert_eq!(warn.level, LogLevel::Warn);
        assert_eq!(warn.message, "m");
        assert_eq!(warn.job_id, Some(JobId::from("j2")));
    }

    #[test]
    fn reads_both_folders_filters_and_keeps_the_newest_oldest_first() {
        let root = temp_dir("logs");
        let app = root.join("app");
        let helper = root.join("helper");
        fs::create_dir_all(&app).unwrap();
        fs::create_dir_all(&helper).unwrap();
        let device = DeviceId::from(DEVICE).redacted().replace('\\', "\\\\");
        let span = |job: &str| {
            format!(r#","span":{{"job_id":"{job}","device_id":"{device}","name":"job.item"}}"#)
        };
        fs::write(
            app.join("app.2026-12-13.jsonl"),
            [
                line("2026-12-13T10:00:00Z", "INFO", "old", "", &span("j1")),
                line("2026-12-13T10:00:01Z", "INFO", "other job", "", &span("j2")),
            ]
            .join("\n"),
        )
        .unwrap();
        fs::write(
            app.join("app.2026-12-14.jsonl"),
            [
                line("2026-12-14T10:00:00Z", "INFO", "new", "", &span("j1")),
                "garbage".to_owned(),
                line("2026-12-14T10:00:05Z", "INFO", "no span", "", ""),
            ]
            .join("\n"),
        )
        .unwrap();
        fs::write(
            helper.join("helper.2026-12-14.jsonl"),
            line("2026-12-14T10:00:03Z", "ERROR", "helper", "", &span("j1")),
        )
        .unwrap();
        fs::write(helper.join("notes.txt"), "ignored").unwrap();

        let dirs = [app.as_path(), helper.as_path(), &root.join("missing")];
        let messages = |q: &LogQuery| {
            list_log(&dirs, q)
                .unwrap()
                .into_iter()
                .map(|r| r.message)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            messages(&LogQuery::default()),
            ["old", "other job", "new", "helper", "no span"]
        );
        let job = LogQuery {
            job: Some(JobId::from("j1")),
            ..LogQuery::default()
        };
        assert_eq!(messages(&job), ["old", "new", "helper"]);
        let by_device = LogQuery {
            device: Some(DeviceId::from(DEVICE)),
            limit: Some(2),
            ..LogQuery::default()
        };
        assert_eq!(messages(&by_device), ["new", "helper"]);
        let other_device = LogQuery {
            device: Some(DeviceId::from(r"PCI\VEN_1\2")),
            ..LogQuery::default()
        };
        assert!(messages(&other_device).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
