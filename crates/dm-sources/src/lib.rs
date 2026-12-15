//! Driver sources (ARCHITECTURE.md 5 and 9): one [`DriverSource`](dm_core::source::DriverSource)
//! per source, the compiled-in allow-list and the data the sources need.
//!
//! The searched sources:
//!
//! - [`windows_update::WindowsUpdateSource`]: the Windows Update Agent's automatic and
//!   optional driver offers (D34), through the `dm-core` trait
//!   [`WindowsUpdateAgent`](dm_core::platform::WindowsUpdateAgent), with an offer history
//!   ([`offer_history::OfferHistory`]) for "possibly withdrawn" drivers;
//! - [`fragile::ms_catalog::MsCatalogSource`]: the Microsoft Update Catalog, an undocumented
//!   HTML site, with the D22 query planner, details gate, label classifier and parsed-result
//!   cache. Metadata only: nothing is downloaded in Phase 3;
//! - [`driver_store::DriverStoreSource`]: what Windows itself would choose from the packages
//!   already on this PC (D24), through [`DriverStoreSearch`](dm_core::platform::DriverStoreSearch);
//! - [`dell::DellSource`] and [`hp::HpSource`]: the official, signed OEM catalogs (Phase 5);
//! - [`fragile::lenovo::LenovoSource`]: Lenovo's catalogs, hash-checked descriptors (Phase 5);
//! - [`fragile::nvidia::NvidiaSource`]: NVIDIA's driver lookup, off by default (Phase 5).
//!
//! [`links`] holds the link-out pages (link-only sources and companion software), and
//! [`extract`] the fixed extract-only arguments of vendor packages. [`vendor`] is the
//! plumbing the Phase 5 sources share (signed-CAB check, CAB and XML parsing).
//!
//! [`registry::SourceRegistry`] builds them from `Settings` for the composition root, and
//! [`allowlist::allowlist`] is the read-only allow-list (`get_allowlist`).
#![forbid(unsafe_code)]

pub mod allowlist;
mod clock;
pub mod dell;
pub mod driver_store;
pub mod extract;
pub mod fragile;
pub mod hp;
pub mod links;
pub mod offer_history;
pub mod registry;
pub mod vendor;
pub mod windows_update;

#[cfg(test)]
pub(crate) mod test_support;

pub use allowlist::{AllowlistEntry, CURRENT_PHASE, allowlist, planned_allowlist};
pub use dell::DellSource;
pub use driver_store::DriverStoreSource;
pub use extract::extract_args;
pub use fragile::lenovo::LenovoSource;
pub use fragile::ms_catalog::{CatalogConfig, MsCatalogSource};
pub use fragile::nvidia::NvidiaSource;
pub use hp::HpSource;
pub use links::{LinkOnlySource, companion_links};
pub use offer_history::{OfferHistory, OfferRecord, OfferStatus};
pub use registry::{PlatformServices, RegistryConfig, SourceRegistry, descriptor, descriptors};
pub use windows_update::WindowsUpdateSource;
