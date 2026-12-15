//! dm-helper: Driver Manager's elevated executor (ARCHITECTURE.md 4.3, 12, CONTRACTS.md 17).
//!
//! The binary (`main.rs`) hardens the process, checks where it is installed, validates or
//! prepares `%ProgramData%\DriverManager`, starts its log, then runs one of two modes:
//!
//! - `--pipe <name> --nonce <hex> --parent-pid <pid>`: one job from the app, over the pipe
//!   the app created ([`session`]), through the flow of 12.1 ([`flow`]).
//! - `--prepare-data-dir`: the MSI's deferred custom action ([`datadir::prepare`]).
//!
//! Everything that decides is in this library behind traits (`dm-core`'s `DriverInstaller`
//! and `RestorePoints`, this crate's [`system::HelperSystem`], [`stage::SourceFiles`] and
//! [`datadir::DataFs`]), so it is unit-tested in-process with fakes. [`windows`] holds the
//! implementations over `dm-windows`.
#![cfg(windows)]
#![forbid(unsafe_code)]

pub mod args;
pub mod datadir;
pub mod dialog;
pub mod exit;
pub mod flow;
pub mod history;
pub mod logging;
pub mod session;
pub mod stage;
pub mod system;
pub mod validate;
pub mod windows;
