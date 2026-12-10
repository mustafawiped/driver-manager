//! The app's pipeline: inventory and status (Phase 2). Search, matching, plans and jobs
//! arrive in later phases. Platform access goes only through the `dm-core` traits, so
//! everything here runs against fakes in tests.

#![forbid(unsafe_code)]

pub mod inventory;
pub mod status;
