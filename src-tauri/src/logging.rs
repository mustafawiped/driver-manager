//! Structured logging (ARCHITECTURE.md 16): JSON lines in
//! `%LOCALAPPDATA%\DriverManager\logs\app\`, a new file each day, 14 files kept, written
//! by a background thread. Debug builds also print readable lines to stderr.
//!
//! Logging starts before the Tauri app is built, so a failure to create the window or the
//! WebView is logged too. Panics are written to the log file synchronously by the panic
//! hook, because release builds abort on panic and the background writer would never get
//! to write a queued line.

use std::{
    fs::OpenOptions,
    io::Write,
    panic::PanicHookInfo,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
};

use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description};
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Environment variable that overrides the log filter, e.g. `DM_LOG=debug`.
const FILTER_ENV: &str = "DM_LOG";
const DEFAULT_FILTER: &str = "info,tao=warn,wry=warn";
const KEEP_FILES: usize = 14;
const FILE_PREFIX: &str = "app";
const FILE_SUFFIX: &str = "jsonl";

/// The folder of the file log, once file logging has started. The panic hook appends to
/// the current file in it.
static FILE_DIR: OnceLock<PathBuf> = OnceLock::new();
/// Flushes the background writer when dropped: on exit, or before a release build aborts.
static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);

/// `%LOCALAPPDATA%\DriverManager\logs\app`, resolved without the Tauri app (the same
/// known-folder lookup Tauri's `local_data_dir` uses), so logging can start first.
pub fn default_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|base| base.join("DriverManager").join("logs").join("app"))
}

/// Starts logging: to files under `dir` when it can be written, otherwise to stderr only
/// (debug builds; release builds have no console). Returns whether file logging started.
/// Installs the panic hook in both cases. Call once, before anything else logs.
pub fn start(dir: Option<&Path>) -> bool {
    let Some(dir) = dir else {
        init_console_only();
        tracing::error!("file logging unavailable: the local app data folder is unknown");
        return false;
    };
    match init(dir) {
        Ok(()) => true,
        Err(e) => {
            init_console_only();
            tracing::error!(error = %e, "file logging unavailable");
            false
        }
    }
}

/// Flushes queued lines to the file and stops the background writer. Lines logged later
/// are dropped (panic lines still reach the file). Called on exit.
pub fn close() {
    let guard = GUARD.lock().unwrap_or_else(PoisonError::into_inner).take();
    drop(guard);
}

/// Starts logging to files under `dir`.
fn init(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(FILE_PREFIX)
        .filename_suffix(FILE_SUFFIX)
        .max_log_files(KEEP_FILES)
        .build(dir)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);

    let file = fmt::layer()
        .json()
        .with_ansi(false)
        .with_current_span(true)
        .with_span_list(false)
        .with_writer(writer);
    let console = cfg!(debug_assertions).then(|| fmt::layer().with_writer(std::io::stderr));

    tracing_subscriber::registry()
        .with(filter())
        .with(file)
        .with(console)
        .try_init()?;
    *GUARD.lock().unwrap_or_else(PoisonError::into_inner) = Some(guard);
    let _ = FILE_DIR.set(dir.to_owned());
    log_panics();
    Ok(())
}

/// Console-only logging, used when the log directory cannot be written.
fn init_console_only() {
    let _ = tracing_subscriber::registry()
        .with(filter())
        .with(fmt::layer().with_writer(std::io::stderr))
        .try_init();
    log_panics();
}

fn filter() -> EnvFilter {
    EnvFilter::try_from_env(FILTER_ENV).unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER))
}

/// Logs panics before the previous hook runs. With a log file, the line is appended to it
/// synchronously; release builds (`panic = "abort"`) first flush the lines still queued for
/// the background writer, since the process ends right after the hooks.
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        match FILE_DIR.get() {
            Some(dir) => {
                if cfg!(panic = "abort") {
                    flush_before_abort();
                }
                // Nowhere left to report a failed write.
                let _ = append_panic_line(dir, info);
            }
            None => tracing::error!(panic = %info, "panic"),
        }
        previous(info);
    }));
}

/// Drops the writer guard so queued lines reach the file before the abort. `try_lock`:
/// a panic while the guard is locked must not deadlock.
fn flush_before_abort() {
    let guard = match GUARD.try_lock() {
        Ok(mut slot) => slot.take(),
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().take(),
        Err(std::sync::TryLockError::WouldBlock) => None,
    };
    drop(guard);
}

/// Appends one JSON line for the panic to the current log file, in the same shape as the
/// subscriber's lines, with one `write` so it cannot interleave with the writer thread's.
fn append_panic_line(dir: &Path, info: &PanicHookInfo<'_>) -> std::io::Result<()> {
    let now = OffsetDateTime::now_utc();
    let thread = std::thread::current();
    let line = panic_line(now, thread.name(), &info.to_string());
    append_line(&current_file(dir, now), &line)
}

/// Appends `line` to `file` in one `write`, creating the file if needed.
fn append_line(file: &Path, line: &str) -> std::io::Result<()> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(line.as_bytes())
}

/// The file the daily appender writes on `now` (its dates are UTC): `app.2026-12-10.jsonl`.
pub(crate) fn current_file(dir: &Path, now: OffsetDateTime) -> PathBuf {
    let date = now
        .date()
        .format(format_description!("[year]-[month]-[day]"))
        .unwrap_or_default();
    dir.join(format!("{FILE_PREFIX}.{date}.{FILE_SUFFIX}"))
}

/// One JSON line, newline included, like the subscriber writes for
/// `tracing::error!(panic = %info, "panic")`.
pub(crate) fn panic_line(now: OffsetDateTime, thread: Option<&str>, panic: &str) -> String {
    let mut line = serde_json::json!({
        "timestamp": now.format(&Rfc3339).unwrap_or_default(),
        "level": "ERROR",
        "fields": {
            "message": "panic",
            "panic": panic,
            "thread": thread.unwrap_or("<unnamed>"),
        },
        "target": module_path!(),
    })
    .to_string();
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn current_file_matches_the_daily_appender_name() {
        let file = current_file(Path::new("logs"), datetime!(2026-12-10 23:59:59 UTC));
        assert_eq!(file, Path::new("logs").join("app.2026-12-10.jsonl"));
    }

    #[test]
    fn panic_line_is_one_json_line() {
        let line = panic_line(
            datetime!(2026-12-10 08:00:00 UTC),
            Some("main"),
            "panicked at src\\lib.rs:1:1:\nboom \"quoted\"",
        );
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
        let value: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
        assert_eq!(value["level"], "ERROR");
        assert_eq!(value["fields"]["message"], "panic");
        assert_eq!(value["fields"]["thread"], "main");
        assert_eq!(
            value["fields"]["panic"],
            "panicked at src\\lib.rs:1:1:\nboom \"quoted\""
        );
        assert_eq!(value["timestamp"], "2026-12-10T08:00:00Z");
    }

    #[test]
    fn append_line_keeps_existing_lines() {
        let dir = std::env::temp_dir().join(format!("dm-logging-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = current_file(&dir, datetime!(2026-12-10 08:00:00 UTC));
        std::fs::write(&file, "{\"queued\":1}\n").unwrap();
        let line = panic_line(datetime!(2026-12-10 08:00:01 UTC), None, "boom");
        append_line(&file, &line).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(text, format!("{{\"queued\":1}}\n{line}"));
        assert!(line.contains("\"thread\":\"<unnamed>\""));
    }
}
