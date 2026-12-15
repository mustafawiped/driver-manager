//! Link-out pages (ARCHITECTURE.md 9.6, 9.8, 9.9, Phase 5): official vendor pages the user
//! opens in the browser, for sources the app cannot check automatically and for optional
//! companion software. Nothing here touches the network: every URL is a compiled-in
//! constant whose host is a `linkOut` row of the allow-list (a unit test checks it), and
//! none is built from device data. A page was added only after it was opened and seen to be
//! the vendor's driver or software page, on 2026-12-15.
//!
//! - OEM pages (Dell, HP, ASUS, Surface) for the whole PC, when the PC is that maker's.
//!   Lenovo, Acer and MSI refused automated requests (403 or time-outs), so their pages are
//!   not listed yet and those sources give no link.
//! - Chip-vendor pages (NVIDIA, AMD, Intel, Realtek) for a device whose PCI, HD Audio or USB
//!   vendor ID is that vendor's.
//! - Companion software for input devices, keyed by USB vendor ID ([`companion_links`]).

use async_trait::async_trait;
use dm_core::lang::Text;
use dm_core::{
    candidate::LinkKind,
    device::{Device, DeviceCategory},
    error::SourceError,
    ids::SourceId,
    source::{
        DriverSource, LinkDraft, SearchOutcome, SearchSink, SourceDescriptor, SourceQuery,
        TrustTier,
    },
    system::{OemVendor, SystemInfo},
};

/// ARCHITECTURE.md 9.11.
pub const SENDS: Text = Text::new(
    "Uygulamadan hiçbir şey. Tarayıcı, sayfayı yalnızca kullanıcı bir bağlantıya tıkladığında açar.",
    "Nothing from the app. The browser opens the page only when the user clicks a link.",
);

/// One OEM support page.
struct OemPage {
    source: SourceId,
    oem: OemVendor,
    label: Text,
    url: &'static str,
}

const OEM_PAGES: &[OemPage] = &[
    OemPage {
        source: SourceId::Dell,
        oem: OemVendor::Dell,
        label: Text::new(
            "Dell sürücüleri ve indirmeleri",
            "Dell drivers and downloads",
        ),
        url: "https://www.dell.com/support/home/en-us",
    },
    OemPage {
        source: SourceId::Hp,
        oem: OemVendor::Hp,
        label: Text::new("HP yazılımları ve sürücüleri", "HP software and drivers"),
        url: "https://support.hp.com/us-en/drivers",
    },
    OemPage {
        source: SourceId::Asus,
        oem: OemVendor::Asus,
        label: Text::same("ASUS Download Center"),
        url: "https://www.asus.com/support/download-center/",
    },
    OemPage {
        source: SourceId::Surface,
        oem: OemVendor::Microsoft,
        label: Text::new(
            "Surface sürücüleri ve donanım yazılımı",
            "Surface drivers and firmware",
        ),
        url: "https://support.microsoft.com/en-us/surface/drivers-firmware/download-drivers-and-firmware-for-surface",
    },
];

/// One chip vendor's driver page and the vendor IDs that lead to it.
struct ChipPage {
    source: SourceId,
    label: Text,
    url: &'static str,
    /// PCI (and HD Audio) vendor IDs.
    pci: &'static [&'static str],
    /// USB vendor IDs.
    usb: &'static [&'static str],
}

const CHIP_PAGES: &[ChipPage] = &[
    ChipPage {
        source: SourceId::Nvidia,
        label: Text::new("NVIDIA sürücüleri", "NVIDIA drivers"),
        url: "https://www.nvidia.com/en-us/drivers/",
        pci: &["10DE"],
        usb: &[],
    },
    ChipPage {
        source: SourceId::Amd,
        label: Text::new("AMD sürücüleri ve desteği", "AMD drivers and support"),
        url: "https://www.amd.com/en/support/download/drivers.html",
        pci: &["1002", "1022"],
        usb: &[],
    },
    ChipPage {
        source: SourceId::Intel,
        label: Text::same("Intel Driver & Support Assistant"),
        url: "https://www.intel.com/content/www/us/en/support/detect.html",
        pci: &["8086"],
        usb: &["8087"],
    },
    ChipPage {
        source: SourceId::Realtek,
        label: Text::new("Realtek indirmeleri", "Realtek downloads"),
        url: "https://www.realtek.com/Download/Index",
        pci: &["10EC"],
        usb: &["0BDA"],
    },
];

/// One companion application (ARCHITECTURE.md 9.9).
struct Companion {
    usb: &'static str,
    label: &'static str,
    url: &'static str,
}

const COMPANIONS: &[Companion] = &[
    Companion {
        usb: "046D",
        label: "Logi Options+ (Logitech)",
        url: "https://www.logitech.com/en-us/software/logi-options-plus",
    },
    Companion {
        usb: "046D",
        label: "Logitech G HUB",
        url: "https://www.logitechg.com/en-us/innovation/g-hub",
    },
    Companion {
        usb: "1532",
        label: "Razer Synapse",
        url: "https://www.razer.com/synapse-4",
    },
    Companion {
        usb: "1B1C",
        label: "Corsair iCUE",
        url: "https://www.corsair.com/us/en/s/icue",
    },
];

/// The 4-hex vendor ID after `marker` in an ID (`VEN_`, `VID_`), uppercase.
fn vendor_after(id: &str, marker: &str) -> Option<String> {
    let at = id.find(marker)? + marker.len();
    let v = id.get(at..at + 4)?;
    v.bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then(|| v.to_owned())
}

/// The device's PCI or HD Audio vendor ID and its USB vendor ID (from USB, HID or
/// Bluetooth IDs that carry a USB-IF vendor ID).
fn vendor_ids(device: &Device) -> (Option<String>, Option<String>) {
    let mut pci = None;
    let mut usb = None;
    for id in device.hardware_ids.iter().chain(&device.compatible_ids) {
        let u = id.to_ascii_uppercase();
        if pci.is_none() && (u.starts_with(r"PCI\") || u.starts_with(r"HDAUDIO\")) {
            pci = vendor_after(&u, "VEN_");
        }
        if usb.is_none() {
            if u.starts_with(r"USB\") || u.starts_with(r"HID\") {
                usb = vendor_after(&u, "VID_");
            } else if u.starts_with(r"BTHENUM\")
                || u.starts_with(r"BTHLEDEVICE\")
                || u.starts_with(r"HID\{")
            {
                // `..._VID&0002046D_...`: vendor ID source 2 is the USB-IF.
                usb = vendor_after(&u, "VID&0002");
            }
        }
    }
    (pci, usb)
}

/// The links one source gives for `query`: its OEM page for the whole PC, and its chip page
/// for each device of that vendor. Never touches the network.
pub fn source_links(source: SourceId, query: SourceQuery<'_>) -> Vec<LinkDraft> {
    let mut out = Vec::new();
    for page in OEM_PAGES
        .iter()
        .filter(|p| p.source == source && p.oem == query.system.oem)
    {
        out.push(LinkDraft {
            device_id: None,
            kind: LinkKind::DriverPage,
            label: page.label.get().to_owned(),
            url: page.url.to_owned(),
        });
    }
    for page in CHIP_PAGES.iter().filter(|p| p.source == source) {
        for device in query.devices {
            let (pci, usb) = vendor_ids(device);
            let hit = pci.is_some_and(|v| page.pci.contains(&v.as_str()))
                || usb.is_some_and(|v| page.usb.contains(&v.as_str()));
            if hit {
                out.push(LinkDraft {
                    device_id: Some(device.id.clone()),
                    kind: LinkKind::DriverPage,
                    label: page.label.get().to_owned(),
                    url: page.url.to_owned(),
                });
            }
        }
    }
    out
}

/// Companion-software links for an input device, by its USB vendor ID. These links come
/// from a curated table, not a source (`VendorLink::source` is `None`).
pub fn companion_links(device: &Device) -> Vec<LinkDraft> {
    if device.category != DeviceCategory::Input {
        return Vec::new();
    }
    let Some(usb) = vendor_ids(device).1 else {
        return Vec::new();
    };
    COMPANIONS
        .iter()
        .filter(|c| c.usb == usb)
        .map(|c| LinkDraft {
            device_id: Some(device.id.clone()),
            kind: LinkKind::CompanionSoftware,
            label: c.label.to_owned(),
            url: c.url.to_owned(),
        })
        .collect()
}

/// A source the app only links to (`TrustTier::LinkOnly`): ASUS, Acer, MSI and Surface
/// (OEMs, priority 2) and AMD, Intel and Realtek (chip vendors, priority 3). It is not
/// searched (it is not in `SourceRegistry::sources`); it only gives links.
pub struct LinkOnlySource {
    descriptor: SourceDescriptor,
    oem: Option<OemVendor>,
}

impl LinkOnlySource {
    /// `None` for a source that is not link-only.
    pub fn new(id: SourceId) -> Option<Self> {
        let descriptor = descriptor(id)?;
        let oem = match id {
            SourceId::Asus => Some(OemVendor::Asus),
            SourceId::Acer => Some(OemVendor::Acer),
            SourceId::Msi => Some(OemVendor::Msi),
            SourceId::Surface => Some(OemVendor::Microsoft),
            _ => None,
        };
        Some(Self { descriptor, oem })
    }
}

/// The descriptor of a link-only source.
pub fn descriptor(id: SourceId) -> Option<SourceDescriptor> {
    let (name, priority) = match id {
        SourceId::Asus => ("ASUS", 2),
        SourceId::Acer => ("Acer", 2),
        SourceId::Msi => ("MSI", 2),
        SourceId::Surface => ("Microsoft Surface", 2),
        SourceId::Amd => ("AMD", 3),
        SourceId::Intel => ("Intel", 3),
        SourceId::Realtek => ("Realtek", 3),
        _ => return None,
    };
    Some(SourceDescriptor {
        id,
        name,
        tier: TrustTier::LinkOnly,
        priority,
        sends: SENDS,
    })
}

#[async_trait]
impl DriverSource for LinkOnlySource {
    fn descriptor(&self) -> SourceDescriptor {
        self.descriptor
    }

    fn applies_to(&self, system: &SystemInfo) -> bool {
        self.oem.is_none_or(|oem| system.oem == oem)
    }

    /// Link-only sources are never searched; a call reports that rather than an empty
    /// result that would read as "nothing found".
    async fn search(
        &self,
        _query: SourceQuery<'_>,
        _sink: &mut dyn SearchSink,
    ) -> Result<SearchOutcome, SourceError> {
        Err(SourceError::Unavailable(format!(
            "{} is a link-only source",
            self.descriptor.name
        )))
    }

    fn links(&self, query: SourceQuery<'_>) -> Vec<LinkDraft> {
        source_links(self.descriptor.id, query)
    }
}

#[cfg(test)]
mod tests {
    use dm_core::ipc::HostPurpose;
    use dm_net::Url;

    use super::*;
    use crate::{
        allowlist::allowlist,
        test_support::{budget, device, system},
    };

    fn allowed(url: &str, source: Option<SourceId>) -> bool {
        let parsed = Url::parse(url).unwrap();
        parsed.scheme() == "https"
            && allowlist().iter().any(|row| {
                row.source == source
                    && row.purpose == HostPurpose::LinkOut
                    && Some(row.host.as_str()) == parsed.host_str()
            })
    }

    #[test]
    fn every_link_is_https_on_an_allow_listed_link_out_host_of_its_source() {
        for p in OEM_PAGES {
            assert!(allowed(p.url, Some(p.source)), "{}", p.url);
        }
        for p in CHIP_PAGES {
            assert!(allowed(p.url, Some(p.source)), "{}", p.url);
        }
        for c in COMPANIONS {
            assert!(allowed(c.url, None), "{}", c.url);
        }
    }

    #[test]
    fn oem_pages_follow_the_maker_and_chip_pages_the_vendor_id() {
        let dell = system(Some("Dell Inc."), 26_200);
        let gpu = device(r"PCI\VEN_10DE&DEV_2504\1", &[r"PCI\VEN_10DE&DEV_2504"], &[]);
        let codec = device(
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257\1",
            &[r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257"],
            &[],
        );
        let bt = device(r"USB\VID_8087&PID_0033\1", &[r"USB\VID_8087&PID_0033"], &[]);
        let devices = vec![gpu.clone(), codec.clone(), bt.clone()];
        let b = budget();
        let q = SourceQuery {
            system: &dell,
            devices: &devices,
            deeper: false,
            budget: &b,
        };
        let dell_links = source_links(SourceId::Dell, q);
        assert_eq!(dell_links.len(), 1);
        assert_eq!(dell_links[0].device_id, None);
        assert!(source_links(SourceId::Hp, q).is_empty());
        let nv = source_links(SourceId::Nvidia, q);
        assert_eq!(nv.len(), 1);
        assert_eq!(nv[0].device_id.as_ref(), Some(&gpu.id));
        assert_eq!(
            source_links(SourceId::Realtek, q)[0].device_id.as_ref(),
            Some(&codec.id)
        );
        assert_eq!(
            source_links(SourceId::Intel, q)[0].device_id.as_ref(),
            Some(&bt.id)
        );
        assert!(source_links(SourceId::Amd, q).is_empty());
        // Unverified pages give no link.
        let lenovo = system(Some("LENOVO"), 26_200);
        let q = SourceQuery {
            system: &lenovo,
            devices: &devices,
            deeper: false,
            budget: &b,
        };
        assert!(source_links(SourceId::Lenovo, q).is_empty());
    }

    #[test]
    fn link_only_sources_apply_to_their_maker_and_never_search() {
        let asus = LinkOnlySource::new(SourceId::Asus).unwrap();
        assert!(asus.applies_to(&system(Some("ASUSTeK COMPUTER INC."), 26_200)));
        assert!(!asus.applies_to(&system(Some("Dell Inc."), 26_200)));
        let intel = LinkOnlySource::new(SourceId::Intel).unwrap();
        assert!(intel.applies_to(&system(Some("Dell Inc."), 26_200)));
        assert_eq!(intel.descriptor().priority, 3);
        assert_eq!(intel.descriptor().tier, TrustTier::LinkOnly);
        assert!(LinkOnlySource::new(SourceId::Dell).is_none());
    }

    #[test]
    fn companion_software_for_input_devices_by_usb_vendor() {
        let mut mouse = device(
            r"HID\VID_046D&PID_C52B&MI_00\1",
            &[r"HID\VID_046D&PID_C52B&MI_00"],
            &[],
        );
        mouse.category = DeviceCategory::Input;
        let links = companion_links(&mouse);
        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|l| l.kind == LinkKind::CompanionSoftware));
        let mut bt = device(
            r"BTHLEDEVICE\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B023\1",
            &[r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&00021532_PID&0083"],
            &[],
        );
        bt.category = DeviceCategory::Input;
        assert_eq!(companion_links(&bt)[0].label, "Razer Synapse");
        mouse.category = DeviceCategory::Usb;
        assert!(companion_links(&mouse).is_empty());
    }
}
