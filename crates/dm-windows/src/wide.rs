//! UTF-16 helpers for Win32 strings.

use std::{iter, os::windows::ffi::OsStrExt, path::Path};

/// `s` as a NUL-terminated UTF-16 buffer.
pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(iter::once(0)).collect()
}

/// `path` as a NUL-terminated UTF-16 buffer.
pub(crate) fn path_to_wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect()
}

/// The text up to the first NUL, or the whole slice when it has none. Invalid UTF-16
/// becomes U+FFFD.
pub(crate) fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Splits a `REG_MULTI_SZ` or `DEVPROP_TYPE_STRING_LIST` buffer into its strings.
/// Empty entries (the list terminator) are dropped.
pub(crate) fn split_multi_sz(buf: &[u16]) -> Vec<String> {
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// Little-endian bytes as UTF-16 code units. A trailing odd byte is ignored.
pub(crate) fn bytes_to_u16(bytes: &[u8]) -> Vec<u16> {
    let (pairs, _odd) = bytes.as_chunks::<2>();
    pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_sz_splits_and_drops_terminators() {
        let buf: Vec<u16> = "A\0BB\0\0".encode_utf16().collect();
        assert_eq!(
            split_multi_sz(&buf),
            vec!["A".to_string(), "BB".to_string()]
        );
        assert!(split_multi_sz(&[0, 0]).is_empty());
    }

    #[test]
    fn from_wide_stops_at_nul() {
        let buf: Vec<u16> = "abc\0def".encode_utf16().collect();
        assert_eq!(from_wide(&buf), "abc");
        let no_nul: Vec<u16> = "xyz".encode_utf16().collect();
        assert_eq!(from_wide(&no_nul), "xyz");
    }

    #[test]
    fn bytes_decode_little_endian() {
        assert_eq!(
            bytes_to_u16(&[0x41, 0x00, 0x42, 0x00, 0x01]),
            vec![0x41, 0x42]
        );
    }
}
