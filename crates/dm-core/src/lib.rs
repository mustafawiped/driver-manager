//! Platform-agnostic domain model, IPC contracts, traits and pure logic.
//! No I/O and no `unsafe` in this crate; platform crates implement the traits.
#![forbid(unsafe_code)]

pub mod assistant;
pub mod candidate;
pub mod device;
pub mod error;
pub mod helper_proto;
pub mod history;
pub mod ids;
pub mod ipc;
pub mod job;
pub mod lang;
pub mod plan;
pub mod platform;
pub mod rank;
pub mod search;
pub mod settings;
pub mod signature;
pub mod source;
pub mod system;
pub mod version;
