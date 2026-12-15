//! The source registry: builds every source the app has, for the composition root
//! (`src-tauri`). Searched sources, in priority order (ARCHITECTURE.md 9.1): Windows
//! Update and the Microsoft Update Catalog (1), Dell, HP and Lenovo (2), NVIDIA (3, off by
//! default) and the Driver Store (4). Link-only sources (ASUS, Acer, MSI, Surface, AMD,
//! Intel, Realtek) are never searched; they and the searched sources give link-outs
//! ([`SourceRegistry::link_sources`]). Whether a source runs is decided per search from
//! `Settings` (`dm-pipeline::search`); the registry holds all of them, on or off.
//!
//! The Dell and HP catalogs are signed CABs checked with a `PackageVerifier` before use.
//! The composition root sets one with [`SourceRegistry::set_package_verifier`]; until then
//! those two sources fail closed.
//!
//! The Catalog source is built again when the user changes the Catalog concurrency
//! (`Settings::catalog_concurrency`), because its HTTP client carries the limit. Its
//! parsed-result cache lives on disk under the data folder, so nothing is lost but the
//! in-memory part.

use std::{
    path::PathBuf,
    sync::{Arc, PoisonError, RwLock},
};

use dm_core::{
    error::SourceError,
    ids::SourceId,
    platform::{DriverStoreSearch, PackageVerifier, WindowsUpdateAgent},
    source::{DriverSource, SourceDescriptor},
};

use crate::{
    allowlist::allowlist,
    dell::{self, DellSource},
    driver_store::{self, DriverStoreSource},
    fragile::{
        lenovo::{self, LenovoSource},
        ms_catalog::{self, CatalogConfig, MsCatalogSource},
        nvidia::{self, NvidiaSource},
    },
    hp::{self, HpSource},
    links::{self, LinkOnlySource},
    offer_history::OfferHistory,
    vendor::{SharedVerifier, scratch_dir},
    windows_update::{self, WindowsUpdateSource},
};

/// The platform implementations the local and WUA sources need.
#[derive(Clone)]
pub struct PlatformServices {
    pub windows_update: Arc<dyn WindowsUpdateAgent>,
    pub driver_store: Arc<dyn DriverStoreSearch>,
}

/// Where the sources keep their files, and the Catalog's settings.
#[derive(Debug, Clone, Default)]
pub struct RegistryConfig {
    /// The app's data folder (`%LOCALAPPDATA%\DriverManager`): the Catalog cache goes to
    /// `cache\catalog`, the Windows Update offer history to `wua_offer_history.json`.
    /// `None` keeps both in memory.
    pub data_dir: Option<PathBuf>,
    /// `Settings::catalog_concurrency`: 1 or 2.
    pub catalog_concurrency: u8,
    /// Catalog language names of this Windows for the details gate; `None` turns the
    /// language check off.
    pub languages: Option<Vec<String>>,
}

/// The descriptor of a source the registry builds (searched or link-only); `None` for
/// sources of later phases (`WindowsOld`, `LocalFolder`).
pub fn descriptor(id: SourceId) -> Option<SourceDescriptor> {
    match id {
        SourceId::WindowsUpdate => Some(windows_update::DESCRIPTOR),
        SourceId::MicrosoftUpdateCatalog => Some(ms_catalog::DESCRIPTOR),
        SourceId::Dell => Some(dell::DESCRIPTOR),
        SourceId::Hp => Some(hp::DESCRIPTOR),
        SourceId::Lenovo => Some(lenovo::DESCRIPTOR),
        SourceId::Nvidia => Some(nvidia::DESCRIPTOR),
        SourceId::DriverStore => Some(driver_store::DESCRIPTOR),
        other => links::descriptor(other),
    }
}

/// The descriptors of every source the registry builds, in `SourceId` order.
pub fn descriptors() -> Vec<SourceDescriptor> {
    SourceId::ALL.into_iter().filter_map(descriptor).collect()
}

/// Every source of this build.
pub struct SourceRegistry {
    config: RegistryConfig,
    offer_history: Arc<OfferHistory>,
    windows_update: Arc<WindowsUpdateSource>,
    catalog: RwLock<Arc<MsCatalogSource>>,
    dell: Arc<DellSource>,
    hp: Arc<HpSource>,
    lenovo: Arc<LenovoSource>,
    nvidia: Arc<NvidiaSource>,
    driver_store: Arc<DriverStoreSource>,
    link_only: Vec<Arc<LinkOnlySource>>,
    verifier: SharedVerifier,
}

impl SourceRegistry {
    /// Builds the sources. Fails only when an HTTP client cannot be built (a source's
    /// allow-list rows are missing, or the TLS backend failed to start).
    pub fn new(platform: PlatformServices, config: RegistryConfig) -> Result<Self, SourceError> {
        let offer_history = Arc::new(match &config.data_dir {
            Some(dir) => OfferHistory::open(dir),
            None => OfferHistory::in_memory(),
        });
        let catalog = build_catalog(&config, &offer_history)?;
        let verifier: SharedVerifier = Arc::new(RwLock::new(None));
        let scratch = scratch_dir(config.data_dir.as_deref());
        Ok(Self {
            dell: Arc::new(DellSource::new(Arc::clone(&verifier), scratch.clone())?),
            hp: Arc::new(HpSource::new(Arc::clone(&verifier), scratch)?),
            lenovo: Arc::new(LenovoSource::new()?),
            nvidia: Arc::new(NvidiaSource::new()?),
            link_only: SourceId::ALL
                .into_iter()
                .filter_map(LinkOnlySource::new)
                .map(Arc::new)
                .collect(),
            verifier,
            windows_update: Arc::new(WindowsUpdateSource::new(
                platform.windows_update,
                Some(Arc::clone(&offer_history)),
            )),
            driver_store: Arc::new(DriverStoreSource::new(platform.driver_store)),
            catalog: RwLock::new(Arc::new(catalog)),
            offer_history,
            config,
        })
    }

    /// Every searched source, in `SourceId` order, which is also priority order. The
    /// pipeline leaves out the disabled ones (NVIDIA is off by default) and those that do
    /// not apply to the PC. Link-only sources are not here: they are never searched.
    pub fn sources(&self) -> Vec<Arc<dyn DriverSource>> {
        let catalog: Arc<dyn DriverSource> = self
            .catalog
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        vec![
            Arc::clone(&self.windows_update) as Arc<dyn DriverSource>,
            catalog,
            Arc::clone(&self.dell) as Arc<dyn DriverSource>,
            Arc::clone(&self.hp) as Arc<dyn DriverSource>,
            Arc::clone(&self.lenovo) as Arc<dyn DriverSource>,
            Arc::clone(&self.nvidia) as Arc<dyn DriverSource>,
            Arc::clone(&self.driver_store) as Arc<dyn DriverSource>,
        ]
    }

    /// Every source that gives link-outs (`DriverSource::links`), in `SourceId` order:
    /// Dell, HP, Lenovo, the link-only OEMs, NVIDIA and the link-only chip vendors. Pass
    /// them to `dm_pipeline::links::device_links`, which applies `Settings`.
    pub fn link_sources(&self) -> Vec<Arc<dyn DriverSource>> {
        let mut out: Vec<Arc<dyn DriverSource>> = vec![
            Arc::clone(&self.dell) as Arc<dyn DriverSource>,
            Arc::clone(&self.hp) as Arc<dyn DriverSource>,
            Arc::clone(&self.lenovo) as Arc<dyn DriverSource>,
            Arc::clone(&self.nvidia) as Arc<dyn DriverSource>,
        ];
        out.extend(
            self.link_only
                .iter()
                .map(|s| Arc::clone(s) as Arc<dyn DriverSource>),
        );
        out.sort_by_key(|s| SourceId::ALL.iter().position(|id| *id == s.descriptor().id));
        out
    }

    /// The descriptors of every searched and link-only source, in `SourceId` order.
    pub fn descriptors(&self) -> Vec<SourceDescriptor> {
        descriptors()
    }

    /// Sets the Authenticode verifier the Dell and HP sources check their signed catalog
    /// CABs with (`dm-windows`'s `PackageVerifier`). Until it is set, those sources fail
    /// closed: no catalog is used unverified.
    pub fn set_package_verifier(&self, verifier: Arc<dyn PackageVerifier>) {
        *self
            .verifier
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(verifier);
    }

    pub fn offer_history(&self) -> &Arc<OfferHistory> {
        &self.offer_history
    }

    /// The Catalog concurrency the Catalog source was built with.
    pub fn catalog_concurrency(&self) -> u8 {
        self.config.catalog_concurrency.clamp(1, 2)
    }

    /// Builds the Catalog source again with a new concurrency (`set_settings`). A search
    /// that is running keeps the source it started with.
    pub fn set_catalog_concurrency(&mut self, concurrency: u8) -> Result<(), SourceError> {
        if concurrency.clamp(1, 2) == self.catalog_concurrency() {
            return Ok(());
        }
        let config = RegistryConfig {
            catalog_concurrency: concurrency,
            ..self.config.clone()
        };
        let catalog = build_catalog(&config, &self.offer_history)?;
        *self.catalog.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(catalog);
        self.config = config;
        tracing::info!(concurrency, "Catalog source rebuilt");
        Ok(())
    }
}

fn build_catalog(
    config: &RegistryConfig,
    offer_history: &Arc<OfferHistory>,
) -> Result<MsCatalogSource, SourceError> {
    let concurrency = config.catalog_concurrency.clamp(1, 2);
    let client = MsCatalogSource::client(allowlist(), concurrency)?;
    Ok(MsCatalogSource::new(
        client,
        CatalogConfig {
            concurrency,
            cache_dir: config
                .data_dir
                .as_ref()
                .map(|d| d.join("cache").join("catalog")),
            max_cache_bytes: 0,
            languages: config.languages.clone(),
            offer_history: Some(Arc::clone(offer_history)),
        },
    ))
}

#[cfg(test)]
mod tests {
    use dm_core::{
        error::PlatformError,
        ids::DeviceId,
        platform::{Budget, StoreDriver, WuaDriverOffer, WuaQuery},
        source::TrustTier,
    };

    use super::*;

    struct NoWua;
    impl WindowsUpdateAgent for NoWua {
        fn search_drivers(
            &self,
            _: &WuaQuery,
            _: &Budget,
        ) -> Result<Vec<WuaDriverOffer>, PlatformError> {
            Ok(Vec::new())
        }
    }

    struct NoStore;
    impl DriverStoreSearch for NoStore {
        fn compatible_drivers(
            &self,
            _: &DeviceId,
            _: &Budget,
        ) -> Result<Vec<StoreDriver>, PlatformError> {
            Ok(Vec::new())
        }
    }

    fn platform() -> PlatformServices {
        PlatformServices {
            windows_update: Arc::new(NoWua),
            driver_store: Arc::new(NoStore),
        }
    }

    #[test]
    fn builds_the_searched_sources_in_priority_order() {
        let registry = SourceRegistry::new(
            platform(),
            RegistryConfig {
                catalog_concurrency: 1,
                ..RegistryConfig::default()
            },
        )
        .unwrap();
        let ids: Vec<SourceId> = registry
            .sources()
            .iter()
            .map(|s| s.descriptor().id)
            .collect();
        assert_eq!(
            ids,
            [
                SourceId::WindowsUpdate,
                SourceId::MicrosoftUpdateCatalog,
                SourceId::Dell,
                SourceId::Hp,
                SourceId::Lenovo,
                SourceId::Nvidia,
                SourceId::DriverStore
            ]
        );
        let priorities: Vec<u8> = registry
            .sources()
            .iter()
            .map(|s| s.descriptor().priority)
            .collect();
        assert!(priorities.windows(2).all(|w| w[0] <= w[1]));
        assert!(
            registry
                .sources()
                .iter()
                .all(|s| s.descriptor().tier != TrustTier::LinkOnly)
        );
        // Every built source is described, and every described one is built.
        let described: Vec<SourceId> = registry.descriptors().iter().map(|d| d.id).collect();
        let mut built: Vec<SourceId> = ids.clone();
        built.extend(registry.link_sources().iter().map(|s| s.descriptor().id));
        built.sort_by_key(|id| SourceId::ALL.iter().position(|x| x == id));
        built.dedup();
        assert_eq!(built, described);
        let links: Vec<SourceId> = registry
            .link_sources()
            .iter()
            .map(|s| s.descriptor().id)
            .collect();
        assert_eq!(
            links,
            [
                SourceId::Dell,
                SourceId::Hp,
                SourceId::Lenovo,
                SourceId::Asus,
                SourceId::Acer,
                SourceId::Msi,
                SourceId::Surface,
                SourceId::Nvidia,
                SourceId::Amd,
                SourceId::Intel,
                SourceId::Realtek
            ]
        );
    }

    #[test]
    fn nvidia_is_off_by_default_and_the_others_on() {
        let settings = dm_core::settings::Settings::default();
        assert!(!settings.is_enabled(SourceId::Nvidia));
        for id in [
            SourceId::Dell,
            SourceId::Hp,
            SourceId::Lenovo,
            SourceId::Asus,
            SourceId::Intel,
        ] {
            assert!(settings.is_enabled(id), "{id:?}");
        }
    }

    #[test]
    fn the_package_verifier_is_shared_by_the_vendor_sources() {
        // Dell and HP fail closed while the slot is empty (vendor.rs, dell.rs and hp.rs
        // tests); the composition root fills it once.
        let registry = SourceRegistry::new(platform(), RegistryConfig::default()).unwrap();
        assert!(registry.verifier.read().unwrap().is_none());
        registry.set_package_verifier(Arc::new(crate::test_support::FakeVerifier::invalid()));
        assert!(registry.verifier.read().unwrap().is_some());
    }

    #[test]
    fn descriptors_follow_the_source_table() {
        let wu = descriptor(SourceId::WindowsUpdate).unwrap();
        assert_eq!((wu.tier, wu.priority), (TrustTier::OfficialApi, 1));
        let catalog = descriptor(SourceId::MicrosoftUpdateCatalog).unwrap();
        assert_eq!(
            (catalog.tier, catalog.priority),
            (TrustTier::FragileScrape, 1)
        );
        let store = descriptor(SourceId::DriverStore).unwrap();
        assert_eq!((store.tier, store.priority), (TrustTier::LocalCopy, 4));
        assert!(SourceId::DriverStore.is_local());
        let dell = descriptor(SourceId::Dell).unwrap();
        assert_eq!((dell.tier, dell.priority), (TrustTier::OfficialCatalog, 2));
        let hp = descriptor(SourceId::Hp).unwrap();
        assert_eq!((hp.tier, hp.priority), (TrustTier::OfficialCatalog, 2));
        let lenovo = descriptor(SourceId::Lenovo).unwrap();
        assert_eq!(
            (lenovo.tier, lenovo.priority),
            (TrustTier::FragileScrape, 2)
        );
        let nvidia = descriptor(SourceId::Nvidia).unwrap();
        assert_eq!(
            (nvidia.tier, nvidia.priority),
            (TrustTier::FragileScrape, 3)
        );
        let asus = descriptor(SourceId::Asus).unwrap();
        assert_eq!((asus.tier, asus.priority), (TrustTier::LinkOnly, 2));
        let amd = descriptor(SourceId::Amd).unwrap();
        assert_eq!((amd.tier, amd.priority), (TrustTier::LinkOnly, 3));
        assert_eq!(descriptor(SourceId::WindowsOld), None);
        assert_eq!(descriptor(SourceId::LocalFolder), None);
        assert_eq!(descriptors().len(), 14);
        for d in descriptors() {
            assert!(!d.sends.tr.is_empty() && !d.sends.en.is_empty());
        }
    }

    #[test]
    fn concurrency_changes_rebuild_the_catalog_source() {
        let mut registry = SourceRegistry::new(
            platform(),
            RegistryConfig {
                catalog_concurrency: 1,
                ..RegistryConfig::default()
            },
        )
        .unwrap();
        let before = registry.sources()[1].clone();
        registry.set_catalog_concurrency(1).unwrap();
        assert!(Arc::ptr_eq(&before, &registry.sources()[1]));
        registry.set_catalog_concurrency(2).unwrap();
        assert_eq!(registry.catalog_concurrency(), 2);
        assert!(!Arc::ptr_eq(&before, &registry.sources()[1]));
    }
}
