//! Read-only registry access under `HKEY_LOCAL_MACHINE`. Nothing here writes.

use std::ffi::c_void;

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS},
        System::Registry::{
            HKEY_LOCAL_MACHINE, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_SZ, REG_VALUE_TYPE,
            RRF_NOEXPAND, RRF_RT_ANY, RegGetValueW,
        },
    },
    core::PCWSTR,
};

use crate::wide::{bytes_to_u16, from_wide, split_multi_sz, to_wide};

/// A decoded registry value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RegValue {
    Dword(u32),
    Text(String),
    MultiText(Vec<String>),
    /// Any other type, kept only for diagnostics.
    Other(u32),
}

/// Reads `HKLM\<subkey>\<value>`. `None` when the key or value is absent or unreadable;
/// unexpected failures are logged.
pub(crate) fn read(subkey: &str, value: &str) -> Option<RegValue> {
    let key = to_wide(subkey);
    let name = to_wide(value);
    let mut data: Vec<u8> = Vec::new();
    for _ in 0..4 {
        let mut ty = REG_VALUE_TYPE(0);
        let mut size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let buffer = if data.is_empty() {
            None
        } else {
            Some(data.as_mut_ptr() as *mut c_void)
        };
        // SAFETY: `key` and `name` are NUL-terminated and outlive the call; `ty` and
        // `size` are valid out pointers; `buffer` is absent (size query) or points to
        // `data`, which holds exactly `size` writable bytes.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_ANY | RRF_NOEXPAND,
                Some(&mut ty),
                buffer,
                Some(&mut size),
            )
        };
        let size_query = data.is_empty() && err == ERROR_SUCCESS && size > 0;
        if err == ERROR_MORE_DATA || size_query {
            data = vec![0u8; size as usize];
            continue;
        }
        if err != ERROR_SUCCESS {
            if err != ERROR_FILE_NOT_FOUND {
                tracing::debug!(subkey, value, code = err.0, "registry value unreadable");
            }
            return None;
        }
        data.truncate(size as usize);
        return Some(decode(ty, &data));
    }
    None
}

fn decode(ty: REG_VALUE_TYPE, data: &[u8]) -> RegValue {
    if ty == REG_DWORD {
        if let Ok(array) = <[u8; 4]>::try_from(data) {
            return RegValue::Dword(u32::from_le_bytes(array));
        }
    } else if ty == REG_SZ || ty == REG_EXPAND_SZ {
        return RegValue::Text(from_wide(&bytes_to_u16(data)));
    } else if ty == REG_MULTI_SZ {
        return RegValue::MultiText(split_multi_sz(&bytes_to_u16(data)));
    }
    RegValue::Other(ty.0)
}

/// A `REG_DWORD` value.
pub(crate) fn dword(subkey: &str, value: &str) -> Option<u32> {
    match read(subkey, value)? {
        RegValue::Dword(v) => Some(v),
        other => {
            tracing::debug!(subkey, value, found = ?other, "registry value is not a REG_DWORD");
            None
        }
    }
}

/// A string value: `REG_SZ`, `REG_EXPAND_SZ` (not expanded) or the first string of a
/// `REG_MULTI_SZ`. Trimmed; an empty string counts as absent.
pub(crate) fn string(subkey: &str, value: &str) -> Option<String> {
    let text = match read(subkey, value)? {
        RegValue::Text(s) => s,
        RegValue::MultiText(list) => list.into_iter().next()?,
        other => {
            tracing::debug!(subkey, value, found = ?other, "registry value is not a string");
            return None;
        }
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// `true` when `HKLM\<subkey>\<value>` is the `REG_DWORD` 1, the way Group Policy writes an
/// enabled setting.
pub(crate) fn is_enabled(subkey: &str, value: &str) -> bool {
    dword(subkey, value) == Some(1)
}
