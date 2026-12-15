//! The assistant (D45): a chat with Claude through the Anthropic Messages API.
//!
//! Claude reads this PC's state through read-only client tools ([`tools`], over the
//! [`World`] trait the app implements) and researches the web through Anthropic's server
//! tools. It can only *suggest* an install or a dry-run check: the UI turns a suggestion
//! into a button that opens the app's own plan and confirmation. Nothing here plans,
//! downloads or installs anything.
//!
//! Requests go through the allow-listed `dm-net` client to `api.anthropic.com` only. The
//! user's API key is passed per call ([`ApiKey`]); it is never stored, logged or returned.
//! Log lines carry counts, durations, stop reasons and usage only, never message text.

#![forbid(unsafe_code)]

pub mod accumulate;
pub mod api;
pub mod key;
pub mod prompt;
pub mod service;
pub mod sse;
pub mod tools;
pub mod transport;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod service_tests;

pub use key::ApiKey;
pub use service::Assistant;
pub use tools::{PrivateStrings, SearchStatus, World};
pub use transport::{NetTransport, Transport};
