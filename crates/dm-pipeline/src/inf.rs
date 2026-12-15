//! The `[Version]` section of a driver INF, for the app's pre-check of ARCHITECTURE.md
//! 11.2 step 6 (INF sanity). The helper repeats the check on its own copy with
//! `SetupOpenInfFileW`; this reader only has to be strict, not complete.
//!
//! Encodings: UTF-16LE or UTF-16BE with a byte-order mark, UTF-8 with or without one, and
//! otherwise single-byte text read as Latin-1 (the `[Version]` keys and the values checked
//! here are ASCII). Comments start at `;` outside double quotes. `%token%` values are
//! looked up in `[Strings]`.

use std::collections::HashMap;

use dm_core::version::{DriverDate, DriverVersion};

use crate::matching::is_excluded_class;

/// The class GUIDs of the classes D16 excludes (`Firmware`, `Extension`,
/// `SoftwareComponent`), for INFs that name only a `ClassGuid`.
const EXCLUDED_CLASS_GUIDS: [&str; 3] = [
    "{f2e7dd72-6468-4e36-b6f1-6488f42c1b52}",
    "{e2f84ce7-8efa-411c-aa69-97454ca4cb57}",
    "{5c4c3332-344d-483c-8739-259e934c9cc8}",
];

/// What step 6 needs from `[Version]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfVersion {
    pub signature: Option<String>,
    pub class: Option<String>,
    pub class_guid: Option<String>,
    pub provider: Option<String>,
    /// `CatalogFile.NTamd64` when present, else `CatalogFile`.
    pub catalog_file: Option<String>,
    pub date: Option<DriverDate>,
    pub version: Option<DriverVersion>,
}

/// Decodes INF bytes by their byte-order mark (see the module documentation).
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if le {
                    u16::from_le_bytes(*c)
                } else {
                    u16::from_be_bytes(*c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// The line without its comment: `;` outside double quotes starts one.
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(v)
        .to_owned()
}

/// `key = value` lines of each section, keys and section names lowercased. Lines that
/// end in `\` continue on the next line.
fn sections(text: &str) -> HashMap<String, Vec<(String, String)>> {
    let mut out: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut current: Option<String> = None;
    let mut pending = String::new();
    for raw in text.lines() {
        let line = strip_comment(raw).trim_end();
        if let Some(head) = line.strip_suffix('\\') {
            pending.push_str(head);
            continue;
        }
        pending.push_str(line);
        let line = std::mem::take(&mut pending);
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(name.trim().to_ascii_lowercase());
            continue;
        }
        let (Some(section), Some((key, value))) = (&current, line.split_once('=')) else {
            continue;
        };
        out.entry(section.clone())
            .or_default()
            .push((key.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    out
}

/// Replaces a whole-value `%token%` from `[Strings]`; anything else is returned as is.
fn expand(value: &str, strings: &HashMap<String, String>) -> String {
    let v = unquote(value);
    match v.strip_prefix('%').and_then(|s| s.strip_suffix('%')) {
        Some(token) if !token.contains('%') => strings
            .get(&token.to_ascii_lowercase())
            .cloned()
            .unwrap_or(v),
        _ => v,
    }
}

/// `mm/dd/yyyy[,w.x.y.z]`.
fn parse_driver_ver(value: &str) -> (Option<DriverDate>, Option<DriverVersion>) {
    let (date, version) = match value.split_once(',') {
        Some((d, v)) => (d, Some(v)),
        None => (value, None),
    };
    (
        DriverDate::from_inf(date.trim()).ok(),
        version.and_then(|v| v.trim().parse().ok()),
    )
}

/// Reads `[Version]` from INF text.
pub fn parse_version(text: &str) -> InfVersion {
    let all = sections(text);
    let strings: HashMap<String, String> = all
        .get("strings")
        .map(|lines| lines.iter().map(|(k, v)| (k.clone(), unquote(v))).collect())
        .unwrap_or_default();
    let version = all.get("version").map(Vec::as_slice).unwrap_or_default();
    let get = |key: &str| {
        version
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| expand(v, &strings))
            .filter(|v| !v.is_empty())
    };
    let (date, driver_version) = get("driverver")
        .map(|v| parse_driver_ver(&v))
        .unwrap_or_default();
    InfVersion {
        signature: get("signature"),
        class: get("class"),
        class_guid: get("classguid"),
        provider: get("provider"),
        catalog_file: get("catalogfile.ntamd64").or_else(|| get("catalogfile")),
        date,
        version: driver_version,
    }
}

/// ARCHITECTURE.md 11.2 step 6: `Signature` is `$Windows NT$` or `$Chicago$`, `DriverVer`
/// has a valid date, the class is not `Firmware`, `Extension` or `SoftwareComponent`, and
/// a `CatalogFile` entry exists. `Err` says what failed.
pub fn check_sanity(inf: &InfVersion) -> Result<(), String> {
    let signature = inf.signature.as_deref().unwrap_or_default();
    if !(signature.eq_ignore_ascii_case("$Windows NT$")
        || signature.eq_ignore_ascii_case("$Chicago$"))
    {
        return Err(format!("unexpected INF signature {signature:?}"));
    }
    if inf.date.is_none() {
        return Err("the INF has no valid DriverVer date".into());
    }
    if inf.class.as_deref().is_some_and(is_excluded_class) {
        return Err(format!(
            "the INF class {:?} is not a device driver class",
            inf.class.as_deref().unwrap_or_default()
        ));
    }
    if inf.class_guid.as_deref().is_some_and(|g| {
        EXCLUDED_CLASS_GUIDS
            .iter()
            .any(|x| x.eq_ignore_ascii_case(g.trim()))
    }) {
        return Err("the INF class GUID is not a device driver class".into());
    }
    if inf.catalog_file.is_none() {
        return Err("the INF names no catalog file".into());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = "; Sample driver\r\n\
[Version]\r\n\
Signature   = \"$WINDOWS NT$\"\r\n\
Class       = Net ; network\r\n\
ClassGuid   = {4d36e972-e325-11ce-bfc1-08002be10318}\r\n\
Provider    = %Vendor%\r\n\
CatalogFile = generic.cat\r\n\
CatalogFile.NTamd64 = rt640x64.cat\r\n\
DriverVer   = 05/04/2025,10.75.425.2025\r\n\
\r\n\
[Strings]\r\n\
Vendor = \"Realtek; Inc.\"\r\n";

    #[test]
    fn reads_version_fields_and_strings() {
        let v = parse_version(SAMPLE);
        assert_eq!(v.signature.as_deref(), Some("$WINDOWS NT$"));
        assert_eq!(v.class.as_deref(), Some("Net"));
        assert_eq!(v.provider.as_deref(), Some("Realtek; Inc."));
        assert_eq!(v.catalog_file.as_deref(), Some("rt640x64.cat"));
        assert_eq!(v.date, DriverDate::new(2025, 5, 4));
        assert_eq!(v.version, Some("10.75.425.2025".parse().unwrap()));
        assert_eq!(check_sanity(&v), Ok(()));
    }

    #[test]
    fn decodes_utf16_and_utf8_with_or_without_a_bom() {
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(SAMPLE.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&utf16), SAMPLE);
        let mut be = vec![0xFE, 0xFF];
        be.extend(SAMPLE.encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(decode(&be), SAMPLE);
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend(SAMPLE.as_bytes());
        assert_eq!(decode(&utf8), SAMPLE);
        assert_eq!(decode(b"caf\xe9"), "caf\u{e9}");
    }

    #[test]
    fn sanity_refuses_what_step_6_refuses() {
        let good = parse_version(SAMPLE);
        let cases = [
            InfVersion {
                signature: Some("$Windows 95$".into()),
                ..good.clone()
            },
            InfVersion {
                date: None,
                ..good.clone()
            },
            InfVersion {
                class: Some("Extension".into()),
                ..good.clone()
            },
            InfVersion {
                class: None,
                class_guid: Some("{5C4C3332-344D-483C-8739-259E934C9CC8}".into()),
                ..good.clone()
            },
            InfVersion {
                catalog_file: None,
                ..good.clone()
            },
        ];
        for case in cases {
            assert!(check_sanity(&case).is_err(), "{case:?}");
        }
        let chicago = InfVersion {
            signature: Some("$Chicago$".into()),
            ..good
        };
        assert_eq!(check_sanity(&chicago), Ok(()));
    }

    #[test]
    fn continuation_lines_and_missing_sections() {
        let text = "[version]\nsignature=$Windows NT$\nDriverVer=01/02/2024,\\\n1.2.3.4\nCatalogFile=a.cat\n";
        let v = parse_version(text);
        assert_eq!(v.version, Some("1.2.3.4".parse().unwrap()));
        assert_eq!(v.catalog_file.as_deref(), Some("a.cat"));
        let empty = parse_version("no sections here");
        assert_eq!(empty.signature, None);
        assert!(check_sanity(&empty).is_err());
    }
}
