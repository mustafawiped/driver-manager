//! Decoder for `CM_Get_DevNode_PropertyW` values (ARCHITECTURE.md 8.1).
//!
//! Every value's `DEVPROPTYPE` is checked against the types its field accepts. A value of
//! another type gives "absent" (`None`) and a warning, never a panic. Pure code: the FFI
//! that fetches the bytes lives in `cfgmgr`.

use dm_core::version::DriverDate;

use crate::wide::{bytes_to_u16, from_wide, split_multi_sz};

// DEVPROPTYPE values from devpropdef.h (the same values as `windows::Win32::Devices::Properties`).
pub(crate) const TYPE_INT32: u32 = 0x0000_0006;
pub(crate) const TYPE_UINT32: u32 = 0x0000_0007;
pub(crate) const TYPE_GUID: u32 = 0x0000_000D;
pub(crate) const TYPE_FILETIME: u32 = 0x0000_0010;
pub(crate) const TYPE_BOOLEAN: u32 = 0x0000_0011;
pub(crate) const TYPE_STRING: u32 = 0x0000_0012;
pub(crate) const TYPE_NTSTATUS: u32 = 0x0000_0018;
/// `DEVPROP_TYPEMOD_LIST | DEVPROP_TYPE_STRING`.
pub(crate) const TYPE_STRING_LIST: u32 = 0x0000_2012;

/// One property as `CM_Get_DevNode_PropertyW` returned it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawProperty {
    /// The `DEVPROPTYPE`.
    pub ty: u32,
    pub data: Vec<u8>,
}

/// A device's setup class GUID, kept as the 16 bytes Windows returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct GuidBytes(pub [u8; 16]);

impl GuidBytes {
    pub(crate) fn data1(self) -> u32 {
        u32::from_le_bytes([self.0[0], self.0[1], self.0[2], self.0[3]])
    }

    pub(crate) fn data2(self) -> u16 {
        u16::from_le_bytes([self.0[4], self.0[5]])
    }

    pub(crate) fn data3(self) -> u16 {
        u16::from_le_bytes([self.0[6], self.0[7]])
    }

    pub(crate) fn data4(self) -> [u8; 8] {
        let mut out = [0u8; 8];
        out.copy_from_slice(&self.0[8..16]);
        out
    }
}

impl std::fmt::Display for GuidBytes {
    /// Registry form, lowercase and braced: `{4d36e972-e325-11ce-bfc1-08002be10318}`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d4 = self.data4();
        write!(
            f,
            "{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}}}",
            self.data1(),
            self.data2(),
            self.data3(),
            d4[0],
            d4[1],
            d4[2],
            d4[3],
            d4[4],
            d4[5],
            d4[6],
            d4[7]
        )
    }
}

impl RawProperty {
    /// The bytes, when the type is one of `accepted`. Otherwise logs a warning naming
    /// `key` and returns `None`.
    fn typed(&self, key: &str, accepted: &[u32]) -> Option<&[u8]> {
        if accepted.contains(&self.ty) {
            Some(&self.data)
        } else {
            tracing::warn!(
                property = key,
                found = format_args!("{:#x}", self.ty),
                expected = ?accepted,
                "device property has an unexpected type; treated as absent"
            );
            None
        }
    }

    /// `DEVPROP_TYPE_STRING`. An empty string counts as absent.
    pub(crate) fn string(&self, key: &str) -> Option<String> {
        let bytes = self.typed(key, &[TYPE_STRING])?;
        let text = from_wide(&bytes_to_u16(bytes));
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// `DEVPROP_TYPE_STRING_LIST`, in the order Windows stores it.
    pub(crate) fn string_list(&self, key: &str) -> Option<Vec<String>> {
        let bytes = self.typed(key, &[TYPE_STRING_LIST])?;
        Some(split_multi_sz(&bytes_to_u16(bytes)))
    }

    /// `DEVPROP_TYPE_GUID`.
    pub(crate) fn guid(&self, key: &str) -> Option<GuidBytes> {
        let bytes = self.typed(key, &[TYPE_GUID])?;
        let array: [u8; 16] = bytes.try_into().ok().or_else(|| {
            tracing::warn!(
                property = key,
                len = bytes.len(),
                "GUID property has the wrong size"
            );
            None
        })?;
        Some(GuidBytes(array))
    }

    /// `DEVPROP_TYPE_UINT32`.
    pub(crate) fn u32(&self, key: &str) -> Option<u32> {
        let bytes = self.typed(key, &[TYPE_UINT32])?;
        read_u32(key, bytes)
    }

    /// `DEVPROP_TYPE_UINT32` or `DEVPROP_TYPE_INT32`, bit for bit (problem codes).
    pub(crate) fn u32_or_i32(&self, key: &str) -> Option<u32> {
        let bytes = self.typed(key, &[TYPE_UINT32, TYPE_INT32])?;
        read_u32(key, bytes)
    }

    /// `DEVPROP_TYPE_NTSTATUS`, `DEVPROP_TYPE_INT32` or `DEVPROP_TYPE_UINT32`, bit for bit.
    pub(crate) fn status_bits(&self, key: &str) -> Option<u32> {
        let bytes = self.typed(key, &[TYPE_NTSTATUS, TYPE_INT32, TYPE_UINT32])?;
        read_u32(key, bytes)
    }

    /// `DEVPROP_TYPE_BOOLEAN`: one byte, `DEVPROP_TRUE` is 0xFF and `DEVPROP_FALSE` 0.
    pub(crate) fn boolean(&self, key: &str) -> Option<bool> {
        let bytes = self.typed(key, &[TYPE_BOOLEAN])?;
        match bytes {
            [b] => Some(*b != 0),
            _ => {
                tracing::warn!(
                    property = key,
                    len = bytes.len(),
                    "boolean property has the wrong size"
                );
                None
            }
        }
    }

    /// `DEVPROP_TYPE_FILETIME`, as the UTC calendar date (driver dates carry no time of day).
    pub(crate) fn filetime_date(&self, key: &str) -> Option<DriverDate> {
        let bytes = self.typed(key, &[TYPE_FILETIME])?;
        let array: [u8; 8] = bytes.try_into().ok().or_else(|| {
            tracing::warn!(
                property = key,
                len = bytes.len(),
                "FILETIME property has the wrong size"
            );
            None
        })?;
        filetime_to_date(u64::from_le_bytes(array))
    }
}

fn read_u32(key: &str, bytes: &[u8]) -> Option<u32> {
    match <[u8; 4]>::try_from(bytes) {
        Ok(array) => Some(u32::from_le_bytes(array)),
        Err(_) => {
            tracing::warn!(
                property = key,
                len = bytes.len(),
                "32-bit property has the wrong size"
            );
            None
        }
    }
}

/// 100-nanosecond intervals per day.
const TICKS_PER_DAY: u64 = 864_000_000_000;
/// Days from 1601-01-01 (the FILETIME epoch) to 1970-01-01.
const DAYS_1601_TO_1970: i64 = 134_774;

/// UTC calendar date of a FILETIME value (100 ns ticks since 1601-01-01 UTC).
pub(crate) fn filetime_to_date(ticks: u64) -> Option<DriverDate> {
    // At most 2^64 / TICKS_PER_DAY ≈ 21 million days, so the cast cannot overflow.
    let days_since_1970 = (ticks / TICKS_PER_DAY) as i64 - DAYS_1601_TO_1970;
    let (year, month, day) = civil_from_days(days_since_1970);
    let year = u16::try_from(year).ok()?;
    DriverDate::new(year, month, day)
}

/// Proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // `day` is 1..=31 and `month` 1..=12 by construction.
    (year, month as u8, day as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(ty: u32, data: &[u8]) -> RawProperty {
        RawProperty {
            ty,
            data: data.to_vec(),
        }
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn strings_decode_and_wrong_types_are_absent() {
        let p = prop(TYPE_STRING, &utf16("Intel(R) Wi-Fi 6E AX211\0"));
        assert_eq!(p.string("k").as_deref(), Some("Intel(R) Wi-Fi 6E AX211"));
        assert_eq!(p.u32("k"), None);
        assert_eq!(prop(TYPE_STRING, &utf16(" \0")).string("k"), None);
    }

    #[test]
    fn string_lists_keep_device_order() {
        let p = prop(
            TYPE_STRING_LIST,
            &utf16("PCI\\VEN_8086&DEV_51F0\0PCI\\VEN_8086\0\0"),
        );
        assert_eq!(
            p.string_list("k").unwrap(),
            vec![
                "PCI\\VEN_8086&DEV_51F0".to_string(),
                "PCI\\VEN_8086".to_string()
            ]
        );
        assert_eq!(prop(TYPE_STRING, &utf16("x\0")).string_list("k"), None);
    }

    #[test]
    fn integers_accept_the_documented_types() {
        let code = 28u32.to_le_bytes();
        assert_eq!(prop(TYPE_UINT32, &code).u32_or_i32("k"), Some(28));
        assert_eq!(prop(TYPE_INT32, &code).u32_or_i32("k"), Some(28));
        assert_eq!(prop(TYPE_INT32, &code).u32("k"), None);
        let status = 0xC000_0490u32.to_le_bytes();
        assert_eq!(
            prop(TYPE_NTSTATUS, &status).status_bits("k"),
            Some(0xC000_0490)
        );
        assert_eq!(prop(TYPE_UINT32, &[1, 2]).u32("k"), None);
    }

    #[test]
    fn booleans_follow_devprop_true() {
        assert_eq!(prop(TYPE_BOOLEAN, &[0xFF]).boolean("k"), Some(true));
        assert_eq!(prop(TYPE_BOOLEAN, &[0]).boolean("k"), Some(false));
        assert_eq!(prop(TYPE_BOOLEAN, &[0, 0]).boolean("k"), None);
    }

    #[test]
    fn guids_format_like_the_registry() {
        // {4d36e972-e325-11ce-bfc1-08002be10318}, the Net class.
        let bytes = [
            0x72, 0xe9, 0x36, 0x4d, 0x25, 0xe3, 0xce, 0x11, 0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1,
            0x03, 0x18,
        ];
        let guid = prop(TYPE_GUID, &bytes).guid("k").unwrap();
        assert_eq!(guid.to_string(), "{4d36e972-e325-11ce-bfc1-08002be10318}");
        assert_eq!(prop(TYPE_GUID, &bytes[..15]).guid("k"), None);
    }

    #[test]
    fn filetimes_become_utc_dates() {
        // 1970-01-01T00:00:00Z.
        assert_eq!(
            filetime_to_date(116_444_736_000_000_000),
            DriverDate::new(1970, 1, 1)
        );
        // 2024-03-01T00:00:00Z: 19 783 days after 1970-01-01.
        assert_eq!(
            filetime_to_date(133_537_248_000_000_000),
            DriverDate::new(2024, 3, 1)
        );
        // 2006-06-21, the date of most in-box drivers: 13 320 days after 1970-01-01.
        let ticks = 116_444_736_000_000_000 + 13_320 * TICKS_PER_DAY;
        assert_eq!(filetime_to_date(ticks), DriverDate::new(2006, 6, 21));
        // Any time of day maps to the same date.
        assert_eq!(
            filetime_to_date(ticks + TICKS_PER_DAY - 1),
            DriverDate::new(2006, 6, 21)
        );
        let p = prop(TYPE_FILETIME, &133_537_248_000_000_000u64.to_le_bytes());
        assert_eq!(p.filetime_date("k"), DriverDate::new(2024, 3, 1));
    }
}
