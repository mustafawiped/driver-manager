//! Parser for the raw SMBIOS table that `GetSystemFirmwareTable('RSMB')` returns
//! (DMTF DSP0134). Pure code. Serial numbers and UUIDs are never read (ARCHITECTURE.md 16).

/// Fields of the structures the app uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Smbios {
    /// Type 0: BIOS version.
    pub bios_version: Option<String>,
    /// Type 0: BIOS release date, as the table spells it (`mm/dd/yyyy`).
    pub bios_release_date: Option<String>,
    /// Type 1.
    pub manufacturer: Option<String>,
    pub product_name: Option<String>,
    pub version: Option<String>,
    pub sku: Option<String>,
    pub family: Option<String>,
    /// Type 2.
    pub baseboard_manufacturer: Option<String>,
    pub baseboard_product: Option<String>,
    /// Type 3, byte 5, raw (bit 7 is the chassis-lock flag).
    pub chassis_type: Option<u8>,
}

/// Size of the `RawSMBIOSData` header before the table: calling method, major, minor,
/// DMI revision (one byte each), then the table length (u32).
const RAW_HEADER: usize = 8;

/// Parses a `RawSMBIOSData` buffer. Returns `None` when the header is malformed. Stops at
/// the first malformed structure and keeps what it read before it.
pub(crate) fn parse(raw: &[u8]) -> Option<Smbios> {
    let header = raw.get(..RAW_HEADER)?;
    let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    let table = raw.get(RAW_HEADER..RAW_HEADER.checked_add(length)?)?;

    let mut out = Smbios::default();
    let mut seen = [false; 4];
    let mut pos = 0usize;
    while pos + 4 <= table.len() {
        let ty = table[pos];
        let len = usize::from(table[pos + 1]);
        if len < 4 || pos + len > table.len() {
            break;
        }
        let formatted = &table[pos..pos + len];
        let Some(strings_end) = find_double_nul(table, pos + len) else {
            break;
        };
        let strings: Vec<&[u8]> = if strings_end == pos + len {
            Vec::new()
        } else {
            table[pos + len..strings_end].split(|&b| b == 0).collect()
        };
        let text = |offset: usize| string_at(formatted, &strings, offset);

        // Only the first structure of each type counts.
        match ty {
            0 if !seen[0] => {
                seen[0] = true;
                out.bios_version = text(0x05);
                out.bios_release_date = text(0x08);
            }
            1 if !seen[1] => {
                seen[1] = true;
                out.manufacturer = text(0x04);
                out.product_name = text(0x05);
                out.version = text(0x06);
                // 0x07 is the serial number and 0x08..0x18 the UUID: not read.
                out.sku = text(0x19);
                out.family = text(0x1A);
            }
            2 if !seen[2] => {
                seen[2] = true;
                out.baseboard_manufacturer = text(0x04);
                out.baseboard_product = text(0x05);
            }
            3 if !seen[3] => {
                seen[3] = true;
                out.chassis_type = formatted.get(0x05).copied();
            }
            127 => break,
            _ => {}
        }
        pos = strings_end + 2;
    }
    Some(out)
}

/// Index of the first byte of the `\0\0` that ends the string set starting at `start`.
fn find_double_nul(table: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i + 1 < table.len() {
        if table[i] == 0 && table[i + 1] == 0 {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The string whose 1-based index sits at `offset` of the formatted area. Index 0 means
/// "no string". Placeholder values that some firmware ships are treated as absent.
fn string_at(formatted: &[u8], strings: &[&[u8]], offset: usize) -> Option<String> {
    let index = usize::from(*formatted.get(offset)?);
    let bytes = strings.get(index.checked_sub(1)?)?;
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    (!is_placeholder(text)).then(|| text.to_owned())
}

/// Empty text, or a placeholder some firmware ships instead of a value. Shared by the
/// SMBIOS parser and the registry fallback (`sysinfo`), which repeats the same strings.
pub(crate) fn is_placeholder(text: &str) -> bool {
    let text = text.trim();
    text.is_empty()
        || text.eq_ignore_ascii_case("To Be Filled By O.E.M.")
        || text.eq_ignore_ascii_case("Default string")
        || text.eq_ignore_ascii_case("System Product Name")
        || text.eq_ignore_ascii_case("Not Applicable")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One structure: header, formatted area (after the 4 header bytes), strings.
    fn structure(ty: u8, body: &[u8], strings: &[&str]) -> Vec<u8> {
        let mut s = vec![ty, (4 + body.len()) as u8, 0x00, 0x01];
        s.extend_from_slice(body);
        if strings.is_empty() {
            s.extend_from_slice(&[0, 0]);
        } else {
            for text in strings {
                s.extend_from_slice(text.as_bytes());
                s.push(0);
            }
            s.push(0);
        }
        s
    }

    fn raw(structures: &[Vec<u8>]) -> Vec<u8> {
        let table: Vec<u8> = structures.concat();
        let mut out = vec![0, 3, 4, 0];
        out.extend_from_slice(&(table.len() as u32).to_le_bytes());
        out.extend_from_slice(&table);
        out
    }

    #[test]
    fn reads_system_board_chassis_and_bios() {
        // Type 0: vendor 1, version 2, start segment, release date 3.
        let bios = structure(
            0,
            &[1, 2, 0, 0, 3, 0],
            &["Dell Inc.", "1.24.0", "03/14/2024"],
        );
        // Type 1 (SMBIOS 2.4+): manufacturer 1, product 2, no version string (index 0),
        // serial 3, UUID, wake-up type, SKU 4, family 5.
        let mut sys = vec![1, 2, 0, 3];
        sys.extend_from_slice(&[0xAA; 16]);
        sys.extend_from_slice(&[6, 4, 5]);
        let system = structure(
            1,
            &sys,
            &["Dell Inc.", "XPS 13 9310", "SERIAL-NOT-READ", "0991", "XPS"],
        );
        let board = structure(2, &[1, 2, 0, 0], &["Dell Inc.", "0DXP1F"]);
        let chassis = structure(3, &[1, 0x8A, 0], &["Dell Inc."]);
        let end = structure(127, &[], &[]);
        let parsed = parse(&raw(&[bios, system, board, chassis, end])).unwrap();

        assert_eq!(parsed.bios_version.as_deref(), Some("1.24.0"));
        assert_eq!(parsed.bios_release_date.as_deref(), Some("03/14/2024"));
        assert_eq!(parsed.manufacturer.as_deref(), Some("Dell Inc."));
        assert_eq!(parsed.product_name.as_deref(), Some("XPS 13 9310"));
        assert_eq!(parsed.version, None, "string index 0 means no string");
        assert_eq!(parsed.sku.as_deref(), Some("0991"));
        assert_eq!(parsed.family.as_deref(), Some("XPS"));
        assert_eq!(parsed.baseboard_product.as_deref(), Some("0DXP1F"));
        // Raw value kept, lock bit included.
        assert_eq!(parsed.chassis_type, Some(0x8A));
    }

    #[test]
    fn short_type1_has_no_sku_or_family() {
        // SMBIOS 2.0 type 1 ends after the version string index.
        let system = structure(1, &[1, 2, 0], &["Acme", "Box 1"]);
        let parsed = parse(&raw(&[system])).unwrap();
        assert_eq!(parsed.product_name.as_deref(), Some("Box 1"));
        assert_eq!(parsed.sku, None);
        assert_eq!(parsed.family, None);
    }

    #[test]
    fn placeholders_and_malformed_tables() {
        let system = structure(1, &[1, 2, 0], &["To Be Filled By O.E.M.", "Default string"]);
        let parsed = parse(&raw(&[system])).unwrap();
        assert_eq!(parsed.manufacturer, None);
        assert_eq!(parsed.product_name, None);

        assert_eq!(parse(&[0, 3]), None, "header too short");
        let mut truncated = raw(&[structure(2, &[1, 2, 0, 0], &["A", "B"])]);
        truncated.truncate(truncated.len() - 3);
        // The declared length no longer fits the buffer.
        assert_eq!(parse(&truncated), None);
    }

    #[test]
    fn stops_at_a_structure_that_overruns_the_table() {
        let good = structure(3, &[1, 0x09, 0], &["Lenovo"]);
        let mut bad = structure(1, &[1, 2, 0], &["X", "Y"]);
        bad[1] = 200; // claims a formatted area longer than the table
        let parsed = parse(&raw(&[good, bad])).unwrap();
        assert_eq!(parsed.chassis_type, Some(0x09));
        assert_eq!(parsed.manufacturer, None);
    }
}
