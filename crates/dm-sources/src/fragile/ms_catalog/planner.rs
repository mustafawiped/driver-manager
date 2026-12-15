//! The Catalog query planner (D22, D41): which of a device's real IDs are searched, in
//! which order, and when the search stops.
//!
//! - The ID ladder ([`IdLevel`]): L1 the most specific hardware ID; L2 the same without its
//!   `REV_` part; L3 PCI `VEN&DEV`, USB `VID&PID` or `HDAUDIO\FUNC_01&VEN&DEV`.
//! - Never a class-only or vendor-only ID (`PCI\CC_*`, `PCI\CC_*&DT_*`, `USB\Class_*`,
//!   `PCI\VEN_x`), never a device name. Print queue IDs (`USBPRINT\`, `WSDPRINT\`) come in
//!   Phase 5.
//! - Stop rule: stop after the first level that yields a candidate passing the details
//!   gate with a current (Windows 10 or 11) label, unless the device has no driver, a
//!   problem code, a generic class driver or Basic Display, or "search deeper" is set.

use dm_core::{device::Device, device::InboxKind, search::IdLevel};

/// One planned search: an ID and its rung on the ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedQuery {
    pub level: IdLevel,
    /// A hardware or compatible ID of the device, exactly as the device reports it.
    pub id: String,
}

/// Longest ID the planner sends.
const MAX_ID_LEN: usize = 200;

/// Enumerators whose IDs are never searched: software devices, the root enumerator, and
/// print queues (Phase 5, D41).
const SKIPPED_ENUMERATORS: &[&str] = &["ROOT", "SWD", "SW", "HTREE", "USBPRINT", "WSDPRINT"];

/// The ladder for one device, L1 to L3 without repeats. Empty when the device has no ID
/// the Catalog may be asked about (no hardware IDs, a software device, an unidentified
/// device with vendor ID 0000 or FFFF, or a class-only or vendor-only ID).
pub fn plan_queries(device: &Device) -> Vec<PlannedQuery> {
    let Some(l1) = device.hardware_ids.first() else {
        return Vec::new();
    };
    if !is_searchable_id(l1) {
        return Vec::new();
    }
    let mut plan = vec![PlannedQuery {
        level: IdLevel::MostSpecific,
        id: l1.clone(),
    }];
    let mut push = |level: IdLevel, id: Option<String>| {
        if let Some(id) = id
            && is_searchable_id(&id)
            && !plan.iter().any(|q| q.id.eq_ignore_ascii_case(&id))
        {
            plan.push(PlannedQuery { level, id });
        }
    };
    push(IdLevel::WithoutRevision, without_revision(l1));
    push(IdLevel::VendorDevice, vendor_device(l1));
    plan
}

/// The text sent as `q`: the ID, plus a quoted OS label for a partition.
pub fn query_text(id: &str, partition: Option<&str>) -> String {
    match partition {
        Some(label) => format!("{id} {}", quoted(label)),
        None => id.to_owned(),
    }
}

/// `"Windows 10"`, with its quotes, as `QueryRecord::partition` records it.
pub fn quoted(label: &str) -> String {
    format!("\"{label}\"")
}

/// The device needs a driver more than most: no driver, a problem code, a generic class
/// driver or Basic Display. The planner then goes past the stop rule (D22).
pub fn needs_deeper_search(device: &Device) -> bool {
    match &device.driver {
        None => true,
        Some(driver) => {
            device.state.problem.is_some()
                || matches!(
                    driver.inbox,
                    Some(InboxKind::Generic | InboxKind::BasicDisplay)
                )
        }
    }
}

/// `ENUM\body` split at the first backslash.
fn split_id(id: &str) -> Option<(&str, &str)> {
    let (enumerator, body) = id.split_once('\\')?;
    (!enumerator.is_empty() && !body.is_empty()).then_some((enumerator, body))
}

/// The `&`-separated segments of an ID's body (after the enumerator), up to any further
/// backslash.
fn segments(body: &str) -> impl Iterator<Item = &str> {
    body.split('\\').next().unwrap_or_default().split('&')
}

fn segment_value<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    segments(body).find_map(|s| {
        let (k, v) = s.split_once('_')?;
        (k.eq_ignore_ascii_case(key) && !v.is_empty()).then_some(v)
    })
}

/// A class-only or vendor-only ID, or one with a class code: never searched, and never
/// used to pass the details gate (D22).
pub fn is_class_or_vendor_only(id: &str) -> bool {
    let Some((enumerator, body)) = split_id(id) else {
        return true;
    };
    let has_class = segments(body).any(|s| {
        let upper = s.to_ascii_uppercase();
        upper.starts_with("CC_") || upper.starts_with("CLASS_") || upper.starts_with("DT_")
    });
    if has_class {
        return true;
    }
    match enumerator.to_ascii_uppercase().as_str() {
        "PCI" => segment_value(body, "DEV").is_none(),
        "USB" => {
            segment_value(body, "PID").is_none()
                && !body.to_ascii_uppercase().starts_with("ROOT_HUB")
        }
        "HDAUDIO" => segment_value(body, "DEV").is_none(),
        _ => false,
    }
}

/// An ID the Catalog may be asked about: a plain hardware ID of a known shape, not
/// class-only or vendor-only, not of a skipped enumerator, not from an unidentified
/// device, and without characters that would change the query (quotes, spaces,
/// percent signs or control characters).
pub fn is_searchable_id(id: &str) -> bool {
    if id.is_empty() || id.len() > MAX_ID_LEN {
        return false;
    }
    let chars_ok = id.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'\\'
                    | b'&'
                    | b'_'
                    | b'-'
                    | b'.'
                    | b'#'
                    | b'{'
                    | b'}'
                    | b'+'
                    | b'('
                    | b')'
                    | b':'
                    | b'*'
            )
    });
    if !chars_ok {
        return false;
    }
    let Some((enumerator, body)) = split_id(id) else {
        return false;
    };
    if !enumerator
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return false;
    }
    if SKIPPED_ENUMERATORS
        .iter()
        .any(|e| e.eq_ignore_ascii_case(enumerator))
    {
        return false;
    }
    if is_class_or_vendor_only(id) {
        return false;
    }
    let vendor = segment_value(body, "VEN").or_else(|| segment_value(body, "VID"));
    !vendor.is_some_and(|v| v == "0000" || v.eq_ignore_ascii_case("FFFF"))
}

/// L2: the ID without its `REV_` segment; `None` when it has none.
fn without_revision(id: &str) -> Option<String> {
    let (enumerator, body) = split_id(id)?;
    let (head, tail) = match body.split_once('\\') {
        Some((head, tail)) => (head, Some(tail)),
        None => (body, None),
    };
    let kept: Vec<&str> = head
        .split('&')
        .filter(|s| !s.to_ascii_uppercase().starts_with("REV_"))
        .collect();
    if kept.len() == head.split('&').count() || kept.is_empty() {
        return None;
    }
    let mut out = format!("{enumerator}\\{}", kept.join("&"));
    if let Some(tail) = tail {
        out.push('\\');
        out.push_str(tail);
    }
    Some(out)
}

/// L3: PCI `VEN&DEV`, USB `VID&PID`, `HDAUDIO\FUNC_01&VEN&DEV`; `None` for other buses.
fn vendor_device(id: &str) -> Option<String> {
    let (enumerator, body) = split_id(id)?;
    match enumerator.to_ascii_uppercase().as_str() {
        "PCI" => {
            let ven = segment_value(body, "VEN")?;
            let dev = segment_value(body, "DEV")?;
            Some(format!("{enumerator}\\VEN_{ven}&DEV_{dev}"))
        }
        "USB" => {
            let vid = segment_value(body, "VID")?;
            let pid = segment_value(body, "PID")?;
            Some(format!("{enumerator}\\VID_{vid}&PID_{pid}"))
        }
        "HDAUDIO" => {
            let func = segment_value(body, "FUNC")?;
            if func != "01" {
                return None;
            }
            let ven = segment_value(body, "VEN")?;
            let dev = segment_value(body, "DEV")?;
            Some(format!("{enumerator}\\FUNC_01&VEN_{ven}&DEV_{dev}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::device;

    fn ladder(hw: &[&str]) -> Vec<(IdLevel, String)> {
        plan_queries(&device("d", hw, &[]))
            .into_iter()
            .map(|q| (q.level, q.id))
            .collect()
    }

    #[test]
    fn pci_ladder_has_three_rungs() {
        assert_eq!(
            ladder(&[
                r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15",
                r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462",
            ]),
            [
                (
                    IdLevel::MostSpecific,
                    r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15".to_owned()
                ),
                (
                    IdLevel::WithoutRevision,
                    r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462".to_owned()
                ),
                (IdLevel::VendorDevice, r"PCI\VEN_10EC&DEV_8168".to_owned()),
            ]
        );
    }

    #[test]
    fn rungs_that_repeat_are_dropped() {
        // No REV: L2 equals L1. USB VID&PID&REV: L3 equals L2.
        assert_eq!(
            ladder(&[r"PCI\VEN_8086&DEV_A0F0&SUBSYS_00000000"])
                .into_iter()
                .map(|(l, _)| l)
                .collect::<Vec<_>>(),
            [IdLevel::MostSpecific, IdLevel::VendorDevice]
        );
        assert_eq!(
            ladder(&[r"USB\VID_0BDA&PID_8153&REV_3000"]),
            [
                (
                    IdLevel::MostSpecific,
                    r"USB\VID_0BDA&PID_8153&REV_3000".to_owned()
                ),
                (
                    IdLevel::WithoutRevision,
                    r"USB\VID_0BDA&PID_8153".to_owned()
                ),
            ]
        );
        assert_eq!(
            ladder(&[r"USB\VID_8087&PID_0026&REV_0002&MI_00"])
                .into_iter()
                .map(|(_, id)| id)
                .collect::<Vec<_>>(),
            [
                r"USB\VID_8087&PID_0026&REV_0002&MI_00",
                r"USB\VID_8087&PID_0026&MI_00",
                r"USB\VID_8087&PID_0026",
            ]
        );
    }

    #[test]
    fn hdaudio_vendor_device_only_for_function_01() {
        assert_eq!(
            ladder(&[r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0256&SUBSYS_1462D002&REV_1000"])
                .last()
                .unwrap()
                .1,
            r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0256"
        );
        assert!(
            ladder(&[r"HDAUDIO\FUNC_02&VEN_14F1&DEV_2C06&SUBSYS_14F1000F&REV_1000"])
                .iter()
                .all(|(l, _)| *l != IdLevel::VendorDevice)
        );
    }

    #[test]
    fn never_class_only_vendor_only_software_or_unidentified() {
        for hw in [
            r"PCI\CC_0200",
            r"PCI\CC_030000&DT_0",
            r"PCI\VEN_10EC&CC_020000",
            r"PCI\VEN_10EC",
            r"USB\Class_03&SubClass_01",
            r"USB\VID_046D",
            r"ROOT\SYSTEM",
            r"SWD\MMDEVAPI\{0.0.0.00000000}",
            r"USBPRINT\HPLaserJet_1020",
            r"WSDPRINT\CanonMX920_seriesF3B9",
            r"PCI\VEN_FFFF&DEV_0001&SUBSYS_00000000",
            r"PCI\VEN_0000&DEV_0000",
            "HID_DEVICE_SYSTEM_KEYBOARD",
            r#"PCI\VEN_10EC&DEV_8168 "Windows 7""#,
            r"PCI\VEN_10EC&DEV_8168%26",
            "",
        ] {
            assert!(ladder(&[hw]).is_empty(), "{hw}");
        }
        assert!(plan_queries(&device("d", &[], &[r"PCI\VEN_10EC&DEV_8168"])).is_empty());
        assert!(is_class_or_vendor_only(r"PCI\VEN_10EC&CC_0200"));
        assert!(!is_class_or_vendor_only(r"ACPI\VEN_INT&DEV_33A0"));
        assert!(is_searchable_id(r"ACPI\VEN_INT&DEV_33A0"));
        assert!(is_searchable_id(r"USB\ROOT_HUB30"));
    }

    #[test]
    fn query_texts_and_partitions() {
        assert_eq!(
            query_text(r"PCI\VEN_10EC&DEV_8168", None),
            r"PCI\VEN_10EC&DEV_8168"
        );
        assert_eq!(
            query_text(r"PCI\VEN_10EC&DEV_8168", Some("Windows 11")),
            r#"PCI\VEN_10EC&DEV_8168 "Windows 11""#
        );
        assert_eq!(quoted("Vista"), "\"Vista\"");
    }

    #[test]
    fn deeper_search_for_devices_that_need_a_driver() {
        use dm_core::device::{InboxKind, ProblemCode};
        let mut d = device("d", &[r"PCI\VEN_10EC&DEV_8168"], &[]);
        assert!(needs_deeper_search(&d), "no driver");
        d.driver = Some(crate::test_support::installed("oem3.inf", None));
        assert!(!needs_deeper_search(&d));
        d.state.problem = Some(ProblemCode::FAILED_START);
        assert!(needs_deeper_search(&d), "problem code");
        d.state.problem = None;
        for (kind, needy) in [
            (InboxKind::Generic, true),
            (InboxKind::BasicDisplay, true),
            (InboxKind::DeviceSpecific, false),
        ] {
            d.driver.as_mut().unwrap().inbox = Some(kind);
            assert_eq!(needs_deeper_search(&d), needy, "{kind:?}");
        }
    }
}
