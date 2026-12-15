//! The helper's log (ARCHITECTURE.md 18): JSON lines in
//! `%ProgramData%\DriverManager\logs\helper\helper.<date>.jsonl`, one file per day, the
//! last 30 kept. The folder lets Users read, so the app can show these logs. Every line
//! also goes to stderr, which is where a failure before the folder exists ends up.

use std::path::Path;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Days of helper logs kept.
pub const KEEP_FILES: usize = 30;

/// Starts logging. `dir` is `logs\helper` when it exists and passed the data folder
/// checks; `None` logs to stderr only. Fails only if a logger is already installed.
pub fn init(dir: Option<&Path>) -> Result<(), String> {
    let file = match dir {
        Some(dir) => Some(
            RollingFileAppender::builder()
                .rotation(Rotation::DAILY)
                .filename_prefix("helper")
                .filename_suffix("jsonl")
                .max_log_files(KEEP_FILES)
                .build(dir)
                .map_err(|e| format!("cannot open the helper log in {}: {e}", dir.display()))?,
        ),
        None => None,
    };
    let filter = EnvFilter::new("info");
    let stderr = fmt::layer().with_writer(std::io::stderr).with_ansi(false);
    let file_layer = file.map(|w| fmt::layer().json().with_writer(w).with_ansi(false));
    tracing_subscriber::registry()
        .with(filter)
        .with(stderr)
        .with(file_layer)
        .try_init()
        .map_err(|e| e.to_string())
}
