//! Win32 implementations of the `dm-core` platform traits.
//!
//! Phase 2 covers the unprivileged inventory: CfgMgr32 enumeration, the device property
//! decoder, INF signature status (`SetupVerifyInfFileW`, the system catalog database for
//! in-box INFs whose own catalog is not installed, and the catalog's signer certificate),
//! system identity (registry and SMBIOS) and the update policy.
//!
//! This is the only crate of the workspace with `unsafe` code. Every `unsafe` block
//! carries a `// SAFETY:` comment that says why the call is sound.
#![cfg(windows)]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::undocumented_unsafe_blocks)]

mod catalog;
mod cfgmgr;
mod devprop;
mod inventory;
mod policy;
mod reg;
mod setupapi;
mod smbios;
mod syscat;
mod sysinfo;
mod wide;

pub use inventory::WindowsInventory;
