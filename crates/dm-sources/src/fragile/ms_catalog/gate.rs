//! The details gate (D22): a Catalog row becomes a passing draft only when its details
//! page says AMD64, lists one of the device's own IDs (whole string, case-insensitive,
//! never a class-only or vendor-only ID), and, when a language filter is configured,
//! serves one of its languages. The details page's Company is compared with the system's
//! maker and the chip vendor for `MadeForOtherMaker` (R9; the Company signal itself is
//! [unverified], V-40).

use std::{collections::HashMap, sync::OnceLock};

use dm_core::{
    candidate::{MatchKind, NotApplicableReason},
    device::Device,
    system::{Arch, OemVendor, SystemInfo},
};
use serde::Deserialize;

use super::{parse::CatalogDetails, planner::is_class_or_vendor_only};

const CHIP_VENDORS_JSON: &str = include_str!("../../../data/chip_vendors.json");

/// The device ID the package matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdMatch {
    /// The device's own ID, as the device reports it.
    pub id: String,
    pub kind: MatchKind,
    /// Position in the device's hardware or compatible ID list (0 = most specific).
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateVerdict {
    Passed(IdMatch),
    Failed {
        reason: NotApplicableReason,
        detail: &'static str,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReport {
    pub verdict: GateVerdict,
    /// The architecture the details page lists, when it is one the app knows.
    pub arch: Option<Arch>,
    /// The Company is neither the system's maker nor the chip vendor (R9). Only set when
    /// all three names are known.
    pub made_for_other_maker: bool,
}

impl GateReport {
    pub fn passed(&self) -> Option<&IdMatch> {
        match &self.verdict {
            GateVerdict::Passed(m) => Some(m),
            GateVerdict::Failed { .. } => None,
        }
    }
}

/// Runs the gate. `languages`: the Catalog language names the user's Windows uses
/// (for example `English`); `None` turns the language check off.
pub fn check(
    device: &Device,
    details: &CatalogDetails,
    system: &SystemInfo,
    languages: Option<&[String]>,
) -> GateReport {
    let arch = details_arch(&details.architectures);
    let made_for_other_maker = made_for_other_maker(device, details, system);
    let fail = |reason, detail| GateReport {
        verdict: GateVerdict::Failed { reason, detail },
        arch,
        made_for_other_maker,
    };
    let amd64 = details
        .architectures
        .iter()
        .any(|a| a.eq_ignore_ascii_case("AMD64"));
    if !amd64 {
        return if arch.is_some() {
            fail(
                NotApplicableReason::Architecture,
                "the package is not for x64 (AMD64)",
            )
        } else {
            fail(
                NotApplicableReason::DetailsGate,
                "the details page lists no known architecture",
            )
        };
    }
    let Some(id_match) = match_id(device, &details.hardware_ids) else {
        return fail(
            NotApplicableReason::DetailsGate,
            "the package lists none of the device's IDs",
        );
    };
    if let Some(wanted) = languages
        && !language_ok(&details.languages, wanted)
    {
        return fail(
            NotApplicableReason::DetailsGate,
            "the package is not published for this Windows language",
        );
    }
    GateReport {
        verdict: GateVerdict::Passed(id_match),
        arch: Some(Arch::X64),
        made_for_other_maker,
    }
}

fn details_arch(architectures: &[String]) -> Option<Arch> {
    let has = |name: &str| architectures.iter().any(|a| a.eq_ignore_ascii_case(name));
    if has("AMD64") || has("X64") {
        Some(Arch::X64)
    } else if has("ARM64") {
        Some(Arch::Arm64)
    } else if has("X86") {
        Some(Arch::X86)
    } else {
        None
    }
}

/// The first of the device's hardware IDs, then compatible IDs, that the package lists,
/// compared as whole strings without regard to case. Class-only and vendor-only IDs never
/// count.
pub fn match_id(device: &Device, package_ids: &[String]) -> Option<IdMatch> {
    let listed: std::collections::HashSet<String> = package_ids
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let lists = [
        (MatchKind::HardwareId, &device.hardware_ids),
        (MatchKind::CompatibleId, &device.compatible_ids),
    ];
    for (kind, ids) in lists {
        for (index, id) in ids.iter().enumerate() {
            if is_class_or_vendor_only(id) {
                continue;
            }
            if listed.contains(&id.to_ascii_lowercase()) {
                return Some(IdMatch {
                    id: id.clone(),
                    kind,
                    index,
                });
            }
        }
    }
    None
}

fn language_ok(published: &[String], wanted: &[String]) -> bool {
    if published.is_empty() || wanted.is_empty() {
        return true;
    }
    published.iter().any(|p| {
        p.eq_ignore_ascii_case("all")
            || p.eq_ignore_ascii_case("all languages")
            || wanted.iter().any(|w| w.eq_ignore_ascii_case(p))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChipVendorFile {
    #[allow(dead_code)]
    version: String,
    #[allow(dead_code)]
    about: String,
    pci: HashMap<String, Vec<String>>,
    usb: HashMap<String, Vec<String>>,
}

fn chip_vendors() -> &'static ChipVendorFile {
    static TABLE: OnceLock<ChipVendorFile> = OnceLock::new();
    TABLE.get_or_init(|| {
        // A compiled-in file: the unit tests parse it, so a broken file never ships.
        serde_json::from_str(CHIP_VENDORS_JSON).expect("chip_vendors.json is valid (unit-tested)")
    })
}

/// Names of the device's chip vendor: from the vendor ID of its first hardware ID, and
/// the device's own manufacturer string unless it is a placeholder such as
/// "(Standard system devices)".
pub fn chip_vendor_names(device: &Device) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(id) = device.hardware_ids.first()
        && let Some((enumerator, body)) = id.split_once('\\')
    {
        let segment = |key: &str| {
            body.split('&').find_map(|s| {
                let (k, v) = s.split_once('_')?;
                k.eq_ignore_ascii_case(key).then(|| v.to_ascii_uppercase())
            })
        };
        let table = chip_vendors();
        let found = match enumerator.to_ascii_uppercase().as_str() {
            "PCI" | "HDAUDIO" => segment("VEN").and_then(|v| table.pci.get(&v)),
            "USB" => segment("VID").and_then(|v| table.usb.get(&v)),
            _ => None,
        };
        if let Some(found) = found {
            names.extend(found.iter().cloned());
        }
    }
    if let Some(m) = &device.manufacturer {
        let m = m.trim();
        if !m.is_empty() && !m.starts_with('(') && !is_placeholder(m) {
            names.push(m.to_owned());
        }
    }
    names
}

/// SMBIOS strings that name no one.
fn is_placeholder(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n.is_empty()
        || n.contains("o.e.m")
        || [
            "system manufacturer",
            "system product name",
            "default string",
            "not applicable",
            "not specified",
            "unknown",
            "oem",
            "none",
            "n/a",
        ]
        .contains(&n.as_str())
}

/// Lowercase words without corporate suffixes.
fn significant_tokens(name: &str) -> Vec<String> {
    const NOISE: &[&str] = &[
        "corp",
        "corporation",
        "inc",
        "incorporated",
        "ltd",
        "limited",
        "co",
        "llc",
        "gmbh",
        "ag",
        "sa",
        "plc",
        "the",
        "r",
        "tm",
    ];
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty() && !NOISE.contains(t))
        .map(str::to_owned)
        .collect()
}

/// Two company names name the same company: the same first significant word, or the same
/// known PC maker.
pub fn same_company(a: &str, b: &str) -> bool {
    let (ta, tb) = (significant_tokens(a), significant_tokens(b));
    if let (Some(x), Some(y)) = (ta.first(), tb.first())
        && x == y
    {
        return true;
    }
    let (va, vb) = (
        OemVendor::from_manufacturer(a),
        OemVendor::from_manufacturer(b),
    );
    va == vb && va != OemVendor::Other
}

fn made_for_other_maker(device: &Device, details: &CatalogDetails, system: &SystemInfo) -> bool {
    let Some(company) = details.company.as_deref() else {
        return false;
    };
    if same_company(company, "Microsoft") {
        return false;
    }
    let Some(maker) = system
        .manufacturer
        .as_deref()
        .filter(|m| !is_placeholder(m))
    else {
        return false;
    };
    let chips = chip_vendor_names(device);
    if chips.is_empty() {
        return false;
    }
    !same_company(company, maker) && !chips.iter().any(|c| same_company(company, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fragile::ms_catalog::parse::parse_details,
        test_support::{device, fixture, system},
    };

    const L1: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15";

    fn details() -> CatalogDetails {
        parse_details(
            &fixture("details_realtek_net_10.71.312.2024_version_na_in_list.html"),
            None,
        )
        .unwrap()
    }

    fn msi_realtek() -> Device {
        device(
            r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15\4&1",
            &[L1, r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462"],
            &[
                r"PCI\VEN_10EC&DEV_8168&REV_15",
                r"PCI\VEN_10EC&DEV_8168",
                r"PCI\VEN_10EC&CC_020000",
                r"PCI\VEN_10EC",
                r"PCI\CC_020000",
            ],
        )
    }

    #[test]
    fn the_chip_vendor_table_parses() {
        assert!(chip_vendors().pci.contains_key("10EC"));
        assert!(chip_vendors().usb.contains_key("8087"));
        for key in chip_vendors().pci.keys().chain(chip_vendors().usb.keys()) {
            assert!(
                key.len() == 4
                    && key
                        .chars()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()),
                "{key}"
            );
        }
    }

    #[test]
    fn passes_on_amd64_and_a_whole_hardware_id() {
        let sys = system(Some("Micro-Star International Co., Ltd."), 26_200);
        let report = check(&msi_realtek(), &details(), &sys, None);
        assert_eq!(
            report.passed(),
            Some(&IdMatch {
                id: L1.to_owned(),
                kind: MatchKind::HardwareId,
                index: 0
            })
        );
        assert_eq!(report.arch, Some(Arch::X64));
        // Realtek is the chip vendor.
        assert!(!report.made_for_other_maker);
    }

    #[test]
    fn a_compatible_id_match_is_recorded_with_its_kind_and_index() {
        let mut d = details();
        d.hardware_ids = vec![r"pci\ven_10ec&dev_8168&rev_15".into()];
        let sys = system(Some("Micro-Star International"), 26_200);
        let report = check(&msi_realtek(), &d, &sys, None);
        assert_eq!(
            report.passed(),
            Some(&IdMatch {
                id: r"PCI\VEN_10EC&DEV_8168&REV_15".to_owned(),
                kind: MatchKind::CompatibleId,
                index: 0
            })
        );
    }

    #[test]
    fn never_on_a_class_only_vendor_only_or_partial_id() {
        let sys = system(Some("MSI"), 26_200);
        for listed in [
            r"pci\ven_10ec&cc_020000",
            r"pci\ven_10ec",
            r"pci\cc_020000",
            r"pci\ven_10ec&dev_8168&subsys_13b91462&rev_1",
            r"pci\ven_10ec&dev_8168&subsys_13b91462&rev_15&x",
        ] {
            let mut d = details();
            d.hardware_ids = vec![listed.to_owned()];
            let report = check(&msi_realtek(), &d, &sys, None);
            assert_eq!(
                report.verdict,
                GateVerdict::Failed {
                    reason: NotApplicableReason::DetailsGate,
                    detail: "the package lists none of the device's IDs"
                },
                "{listed}"
            );
        }
    }

    #[test]
    fn architecture_and_language() {
        let sys = system(Some("MSI"), 26_200);
        let mut d = details();
        d.architectures = vec!["X86".into()];
        let r = check(&msi_realtek(), &d, &sys, None);
        assert!(matches!(
            r.verdict,
            GateVerdict::Failed {
                reason: NotApplicableReason::Architecture,
                ..
            }
        ));
        assert_eq!(r.arch, Some(Arch::X86));
        d.architectures = vec![];
        assert!(matches!(
            check(&msi_realtek(), &d, &sys, None).verdict,
            GateVerdict::Failed {
                reason: NotApplicableReason::DetailsGate,
                ..
            }
        ));
        let d = details();
        assert!(
            d.languages.iter().any(|l| l == "English"),
            "{:?}",
            d.languages
        );
        let english = vec!["english".to_owned()];
        assert!(
            check(&msi_realtek(), &d, &sys, Some(&english))
                .passed()
                .is_some()
        );
        let klingon = vec!["Klingon".to_owned()];
        assert!(
            check(&msi_realtek(), &d, &sys, Some(&klingon))
                .passed()
                .is_none()
        );
        let mut all = details();
        all.languages = vec!["all".into()];
        assert!(
            check(&msi_realtek(), &all, &sys, Some(&klingon))
                .passed()
                .is_some()
        );
    }

    #[test]
    fn made_for_other_maker_needs_all_three_names() {
        let mut d = details();
        d.company = Some("Lenovo".into());
        let dev = msi_realtek();
        assert!(
            check(
                &dev,
                &d,
                &system(Some("Micro-Star International Co., Ltd."), 26_200),
                None
            )
            .made_for_other_maker
        );
        // The system's own maker.
        assert!(!check(&dev, &d, &system(Some("LENOVO"), 26_200), None).made_for_other_maker);
        // Unknown or placeholder system maker.
        assert!(!check(&dev, &d, &system(None, 26_200), None).made_for_other_maker);
        assert!(
            !check(
                &dev,
                &d,
                &system(Some("To Be Filled By O.E.M."), 26_200),
                None
            )
            .made_for_other_maker
        );
        // Microsoft is never another maker.
        d.company = Some("Microsoft Corporation".into());
        assert!(!check(&dev, &d, &system(Some("Dell Inc."), 26_200), None).made_for_other_maker);
        // No chip vendor known.
        d.company = Some("Lenovo".into());
        let mut unknown_chip = device("x", &[r"PCI\VEN_ABCD&DEV_0001"], &[]);
        unknown_chip.manufacturer = Some("(Standard system devices)".into());
        assert!(
            !check(&unknown_chip, &d, &system(Some("Dell Inc."), 26_200), None)
                .made_for_other_maker
        );
        // No company on the page.
        d.company = None;
        assert!(!check(&dev, &d, &system(Some("Dell Inc."), 26_200), None).made_for_other_maker);
    }

    #[test]
    fn company_names() {
        assert!(same_company("Realtek Semiconductor Corp", "Realtek"));
        assert!(same_company("Intel(R) Corporation", "Intel"));
        assert!(same_company(
            "Advanced Micro Devices, Inc.",
            "Advanced Micro Devices"
        ));
        assert!(same_company("Hewlett-Packard", "HP Inc."));
        assert!(same_company("Micro-Star International Co., Ltd.", "MSI"));
        assert!(!same_company("Lenovo", "Realtek"));
        assert!(!same_company("Dell Inc.", "Micro-Star International"));
        let mut d = device("x", &[r"USB\VID_8087&PID_0026"], &[]);
        d.manufacturer = Some("Intel Corporation".into());
        assert_eq!(chip_vendor_names(&d), ["Intel", "Intel Corporation"]);
    }
}
