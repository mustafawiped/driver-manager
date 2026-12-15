//! FRAGILE: every source that depends on an undocumented endpoint, URL pattern or HTML
//! page lives here (ARCHITECTURE.md 9.1). Their candidates carry
//! `TrustTier::FragileScrape` and `RiskFlag::FragileSource`, and the UI labels them "from
//! an undocumented source". A page these parsers no longer understand fails with
//! `SourceError::FormatChanged`, never with a guess.
//!
//! The Microsoft Update Catalog ([`ms_catalog`], Phase 3), Lenovo's catalogs
//! ([`lenovo`]) and NVIDIA's driver lookup ([`nvidia`], off by default), Phase 5.

pub mod lenovo;
pub mod ms_catalog;
pub mod nvidia;
