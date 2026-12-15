//! The helper's process exit codes. The app reads the job's outcome from the pipe, not
//! from the exit code; the MSI custom action (`--prepare-data-dir`) and logs use these.

/// Done: the job's result was sent, or the data folder was prepared.
pub const OK: i32 = 0;
/// An unexpected internal error (a panic, or the log could not start).
pub const INTERNAL: i32 = 1;
/// The command line is not one of the two documented forms.
pub const BAD_ARGUMENTS: i32 = 2;
/// Process hardening failed, or the executable is not installed where only
/// administrators can change it (ARCHITECTURE.md 4.3, D10).
pub const UNSAFE_LOCATION: i32 = 3;
/// `%ProgramData%\DriverManager` failed the 4.3 checks (job mode), or could not be
/// prepared (`--prepare-data-dir`).
pub const DATA_DIR: i32 = 4;
/// The pipe could not be opened, its server is not the app that started the helper, or
/// the handshake failed (wrong nonce, wrong protocol, no job).
pub const PIPE: i32 = 5;
