//! Link-outs for one device (ARCHITECTURE.md 9.6, 9.8, 9.9; `DeviceDetail::links`): the
//! official pages the sources point to, and companion software for input devices. Pure: no
//! network, no platform calls. The sources' tables hold only fixed, allow-listed URLs.
//!
//! The composition root calls [`device_links`] from `device_detail` with
//! `SourceRegistry::link_sources()` and `dm_sources::companion_links(device)`, and keeps the
//! returned `VendorLink`s so that `open_link(id)` re-reads the URL from backend state.

use std::{
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use dm_core::{
    candidate::{LinkKind, VendorLink},
    device::Device,
    ids::{LinkId, SourceId},
    platform::Budget,
    settings::Settings,
    source::{DriverSource, LinkDraft, SourceQuery},
    system::SystemInfo,
};

/// The links for `device`, in display order: the PC maker's page first, then chip-vendor
/// pages (each group by source priority, then `SourceId` order), then companion software.
///
/// A source gives links only while it is enabled in `settings` and applies to this PC, so
/// turning a source off removes its links too (NVIDIA's page shows only while the NVIDIA
/// source is on). A link is kept when it is for the whole PC (`device_id: None`) or for
/// this device. The same URL is listed once. Link IDs are stable for a source and URL.
pub fn device_links(
    device: &Device,
    system: &SystemInfo,
    settings: &Settings,
    link_sources: &[Arc<dyn DriverSource>],
    companion: &[LinkDraft],
) -> Vec<VendorLink> {
    // `links` never touches the network; the budget only completes the query.
    let budget = Budget::new(
        Arc::new(AtomicBool::new(false)),
        Instant::now() + Duration::from_secs(1),
    );
    let devices = std::slice::from_ref(device);
    let query = SourceQuery {
        system,
        devices,
        deeper: false,
        budget: &budget,
    };
    let mut sources: Vec<&Arc<dyn DriverSource>> = link_sources
        .iter()
        .filter(|s| {
            let id = s.descriptor().id;
            settings.is_enabled(id) && s.applies_to(system)
        })
        .collect();
    sources.sort_by_key(|s| {
        let d = s.descriptor();
        (d.priority, SourceId::ALL.iter().position(|id| *id == d.id))
    });

    let mut out: Vec<VendorLink> = Vec::new();
    let mut push = |source: Option<SourceId>, draft: LinkDraft| {
        if draft.device_id.as_ref().is_some_and(|id| *id != device.id)
            || !draft.url.starts_with("https://")
            || out.iter().any(|l| l.url == draft.url)
        {
            return;
        }
        out.push(VendorLink {
            id: link_id(source, &draft.url),
            source,
            kind: draft.kind,
            label: draft.label,
            url: draft.url,
        });
    };
    for source in sources {
        let id = source.descriptor().id;
        for draft in source.links(query) {
            push(Some(id), draft);
        }
    }
    for draft in companion
        .iter()
        .filter(|d| d.kind == LinkKind::CompanionSoftware)
    {
        push(None, draft.clone());
    }
    out
}

/// `l` and 16 hex digits of a 64-bit FNV-1a hash of the source and URL.
fn link_id(source: Option<SourceId>, url: &str) -> LinkId {
    let key = format!("{source:?}|{url}");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    LinkId(format!("l{hash:016x}"))
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use dm_core::{
        device::{DevNodeState, DeviceCategory},
        error::SourceError,
        ids::DeviceId,
        source::{SearchOutcome, SearchSink, SourceDescriptor, TrustTier},
        system::{Arch, FormFactor, MemoryIntegrity, OemVendor, OsInfo, UpdatePolicy},
    };

    use super::*;

    struct FakeLinks {
        id: SourceId,
        priority: u8,
        oem: Option<OemVendor>,
        links: Vec<LinkDraft>,
    }

    #[async_trait]
    impl DriverSource for FakeLinks {
        fn descriptor(&self) -> SourceDescriptor {
            SourceDescriptor {
                id: self.id,
                name: "fake",
                tier: TrustTier::LinkOnly,
                priority: self.priority,
                sends: dm_core::lang::Text::same("Nothing."),
            }
        }

        fn applies_to(&self, system: &SystemInfo) -> bool {
            self.oem.is_none_or(|o| o == system.oem)
        }

        async fn search(
            &self,
            _: SourceQuery<'_>,
            _: &mut dyn SearchSink,
        ) -> Result<SearchOutcome, SourceError> {
            Err(SourceError::Unavailable("link only".into()))
        }

        fn links(&self, _: SourceQuery<'_>) -> Vec<LinkDraft> {
            self.links.clone()
        }
    }

    fn link(device: Option<&str>, kind: LinkKind, url: &str) -> LinkDraft {
        LinkDraft {
            device_id: device.map(DeviceId::from),
            kind,
            label: url.to_owned(),
            url: url.to_owned(),
        }
    }

    fn system(oem: OemVendor) -> SystemInfo {
        SystemInfo {
            manufacturer: None,
            product_name: None,
            product_version: None,
            sku: None,
            family: None,
            baseboard_manufacturer: None,
            baseboard_product: None,
            bios_version: None,
            bios_release_date: None,
            chassis_type: None,
            form_factor: FormFactor::Portable,
            oem,
            os: OsInfo {
                product_name: "Windows 11 Pro".into(),
                version: "10.0.26200".into(),
                build: 26_200,
                ubr: 1,
                display_version: Some("25H2".into()),
                native_arch: Arch::X64,
                process_arch: Arch::X64,
            },
            policy: UpdatePolicy::default(),
            memory_integrity: MemoryIntegrity::Running,
            managed: false,
            read_only: false,
        }
    }

    fn device(id: &str) -> Device {
        Device {
            id: DeviceId::from(id),
            name: "GPU".into(),
            manufacturer: None,
            class_name: Some("Display".into()),
            class_description: None,
            class_guid: None,
            category: DeviceCategory::Display,
            hardware_ids: vec![r"PCI\VEN_10DE&DEV_2504".into()],
            compatible_ids: vec![],
            state: DevNodeState {
                present: true,
                started: true,
                disabled: false,
                problem: None,
                problem_status: None,
                hidden: false,
                raw_device_ok: false,
            },
            driver: None,
            location: None,
            parent: None,
        }
    }

    fn sources() -> Vec<Arc<dyn DriverSource>> {
        vec![
            Arc::new(FakeLinks {
                id: SourceId::Nvidia,
                priority: 3,
                oem: None,
                links: vec![
                    link(
                        Some("gpu"),
                        LinkKind::DriverPage,
                        "https://www.nvidia.com/en-us/drivers/",
                    ),
                    link(
                        Some("other"),
                        LinkKind::DriverPage,
                        "https://www.nvidia.com/other",
                    ),
                ],
            }),
            Arc::new(FakeLinks {
                id: SourceId::Dell,
                priority: 2,
                oem: Some(OemVendor::Dell),
                links: vec![link(
                    None,
                    LinkKind::DriverPage,
                    "https://www.dell.com/support/home/en-us",
                )],
            }),
            Arc::new(FakeLinks {
                id: SourceId::Intel,
                priority: 3,
                oem: None,
                links: vec![link(
                    None,
                    LinkKind::DriverPage,
                    "https://www.dell.com/support/home/en-us",
                )],
            }),
        ]
    }

    #[test]
    fn links_follow_settings_the_maker_and_the_device() {
        let mut settings = Settings::default();
        let dell = system(OemVendor::Dell);
        let companion = [
            link(
                Some("gpu"),
                LinkKind::CompanionSoftware,
                "https://www.logitech.com/x",
            ),
            link(
                Some("gpu"),
                LinkKind::DriverPage,
                "https://not-companion.example/",
            ),
        ];
        // NVIDIA is off by default: only the OEM page and the companion link.
        let links = device_links(&device("gpu"), &dell, &settings, &sources(), &companion);
        let urls: Vec<&str> = links.iter().map(|l| l.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://www.dell.com/support/home/en-us",
                "https://www.logitech.com/x"
            ]
        );
        assert_eq!(links[0].source, Some(SourceId::Dell));
        assert_eq!(links[1].source, None);

        for s in &mut settings.sources {
            if s.id == SourceId::Nvidia {
                s.enabled = true;
            }
        }
        let links = device_links(&device("gpu"), &dell, &settings, &sources(), &[]);
        let urls: Vec<&str> = links.iter().map(|l| l.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://www.dell.com/support/home/en-us",
                "https://www.nvidia.com/en-us/drivers/"
            ]
        );
        // Another maker: no Dell page.
        let hp = system(OemVendor::Hp);
        let links = device_links(&device("gpu"), &hp, &settings, &sources(), &[]);
        assert_eq!(links.len(), 2, "the Intel link stands in for the same URL");
        assert_eq!(links[1].source, Some(SourceId::Intel));
    }

    #[test]
    fn link_ids_are_stable_and_distinct() {
        let a = link_id(Some(SourceId::Dell), "https://www.dell.com/");
        assert_eq!(a, link_id(Some(SourceId::Dell), "https://www.dell.com/"));
        assert_ne!(a, link_id(None, "https://www.dell.com/"));
        assert_eq!(a.0.len(), 17);
    }
}
