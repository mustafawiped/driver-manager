//! Win32 implementations of the `dm-core` platform traits.
//!
//! Phase 2 covers the unprivileged inventory: CfgMgr32 enumeration, the device property
//! decoder, INF signature status (`SetupVerifyInfFileW`, the system catalog database for
//! in-box INFs whose own catalog is not installed, and the catalog's signer certificate),
//! system identity (registry and SMBIOS) and the update policy. Phase 3 adds the in-box
//! driver kinds (D31), whether memory integrity runs (D28), the Windows Update Agent driver
//! search (`wua`), the Driver Store source (`driverstore`, D24) and the ranking oracle
//! (`oracle`, ARCHITECTURE.md 10.3). Those parts are read-only. Phase 4 and 5 add what
//! the elevated helper and the app need to change the system, each behind a `dm-core`
//! trait: WinVerifyTrust package checks (`wintrust`), the driver installer, backup and
//! rollback (`install`, `devinfo`), restore points (`restore`), the helper launcher and
//! named pipe (`launcher`, `pipe`, `frame`), process hardening (`hardening`, `token`,
//! `jobobject`), data folder ACLs (`acl`), the D21 dialog and disk space. Only the
//! helper calls the parts that change the system. Phase 6 adds the current user's
//! Credential Manager (`credentials`) for the assistant's API key (D45).
//!
//! This is the only crate of the workspace with `unsafe` code. Every `unsafe` block
//! carries a `// SAFETY:` comment that says why the call is sound.
#![cfg(windows)]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::undocumented_unsafe_blocks)]

pub mod acl;
mod catalog;
mod cfgmgr;
mod com;
pub mod credentials;
pub mod devinfo;
mod devprop;
pub mod dialog;
pub mod diskspace;
mod driverstore;
mod drvlist;
pub mod frame;
pub mod hardening;
mod hvci;
pub mod infparse;
pub mod install;
mod inventory;
pub mod jobobject;
pub mod known;
pub mod launcher;
mod oracle;
pub mod pipe;
mod policy;
mod reg;
pub mod restore;
mod setupapi;
mod setupapi_thread;
pub mod shell;
mod smbios;
mod syscat;
mod sysinfo;
pub use sysinfo::windows_ui_is_turkish;
mod syslib;
pub mod token;
mod trustapi;
mod wide;
pub mod wintrust;
mod wua;

pub use credentials::WindowsSecretStore;
pub use diskspace::WindowsDiskSpace;
pub use driverstore::WindowsDriverStore;
pub use install::WindowsDriverInstaller;
pub use inventory::WindowsInventory;
pub use jobobject::WindowsVendorExtractor;
pub use launcher::WindowsHelperLauncher;
pub use oracle::WindowsRankingOracle;
pub use restore::WindowsRestorePoints;
pub use wintrust::WindowsPackageVerifier;
pub use wua::WindowsUpdateSearcher;
