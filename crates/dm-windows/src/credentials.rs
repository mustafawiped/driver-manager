//! The current user's Windows Credential Manager as a [`SecretStore`], for the assistant's
//! API key (D45, `dm_core::assistant::API_KEY_SECRET`). Unprivileged and blocking.
//!
//! Each value is a generic credential (`CRED_TYPE_GENERIC`) whose target name is the
//! secret's name and whose blob is the value's UTF-8 bytes. It persists for this user on
//! this PC only (`CRED_PERSIST_LOCAL_MACHINE`: never roams with the profile). Values never
//! appear in errors or log lines, and the buffers this module owns are overwritten with
//! zeros after use.

use dm_core::{error::PlatformError, platform::SecretStore};
use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_FLAGS, CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE,
            CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
        },
    },
    core::{PCWSTR, PWSTR},
};

use crate::{
    drvlist::{platform_error, win32_code},
    wide::to_wide,
};

/// Longest target name Credential Manager accepts for a generic credential
/// (`CRED_MAX_GENERIC_TARGET_NAME_LENGTH`).
const MAX_TARGET_CHARS: usize = 32_767;

/// Overwrites `bytes` with zeros in a way the optimizer keeps.
fn wipe(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

fn invalid(api: &'static str, message: &str) -> PlatformError {
    PlatformError {
        api,
        // ERROR_INVALID_PARAMETER.
        code: 87,
        message: message.to_owned(),
    }
}

fn target(api: &'static str, name: &str) -> Result<Vec<u16>, PlatformError> {
    if name.is_empty() || name.chars().count() > MAX_TARGET_CHARS || name.contains('\0') {
        return Err(invalid(
            api,
            "the secret's name is empty, too long or has a NUL",
        ));
    }
    Ok(to_wide(name))
}

/// Windows Credential Manager, current user, this PC only.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsSecretStore;

impl WindowsSecretStore {
    pub fn new() -> Self {
        Self
    }
}

impl SecretStore for WindowsSecretStore {
    fn get(&self, name: &str) -> Result<Option<String>, PlatformError> {
        let name = target("CredReadW", name)?;
        let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `name` is NUL-terminated and outlives the call; `credential` is a valid
        // out pointer that receives a buffer Windows allocates, freed below with CredFree.
        let read = unsafe {
            CredReadW(
                PCWSTR(name.as_ptr()),
                CRED_TYPE_GENERIC,
                None,
                &raw mut credential,
            )
        };
        if let Err(e) = read {
            if win32_code(&e) == ERROR_NOT_FOUND.0 {
                return Ok(None);
            }
            return Err(platform_error("CredReadW", &e));
        }
        if credential.is_null() {
            return Ok(None);
        }
        // SAFETY: CredReadW succeeded, so `credential` points to a valid CREDENTIALW whose
        // `CredentialBlob` holds `CredentialBlobSize` bytes (or is null when the size is
        // 0). The bytes are copied out, then overwritten while the buffer is still ours,
        // then the whole allocation is released once with CredFree.
        let mut bytes = unsafe {
            let c = &*credential;
            let size = c.CredentialBlobSize as usize;
            let copy = if c.CredentialBlob.is_null() || size == 0 {
                Vec::new()
            } else {
                let blob = std::slice::from_raw_parts_mut(c.CredentialBlob, size);
                let copy = blob.to_vec();
                wipe(blob);
                copy
            };
            CredFree(credential.cast_const().cast());
            copy
        };
        if bytes.is_empty() {
            return Ok(None);
        }
        match String::from_utf8(std::mem::take(&mut bytes)) {
            Ok(value) => Ok(Some(value)),
            Err(e) => {
                let mut raw = e.into_bytes();
                wipe(&mut raw);
                Err(invalid("CredReadW", "the stored value is not UTF-8 text"))
            }
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), PlatformError> {
        let mut name = target("CredWriteW", name)?;
        if value.is_empty() || value.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
            return Err(invalid(
                "CredWriteW",
                "the value is empty or longer than Credential Manager allows",
            ));
        }
        let mut blob = value.as_bytes().to_vec();
        let mut comment = to_wide("Driver Manager");
        let credential = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            Comment: PWSTR(comment.as_mut_ptr()),
            // The length was checked against CRED_MAX_CREDENTIAL_BLOB_SIZE above.
            CredentialBlobSize: u32::try_from(blob.len()).unwrap_or(u32::MAX),
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..CREDENTIALW::default()
        };
        // SAFETY: every pointer in `credential` points into a buffer of this function
        // (`name`, `comment`, `blob`) that outlives the call; the strings are
        // NUL-terminated; the blob size matches the buffer. CredWriteW copies everything.
        let written = unsafe { CredWriteW(&raw const credential, 0) };
        wipe(&mut blob);
        written.map_err(|e| platform_error("CredWriteW", &e))
    }

    fn delete(&self, name: &str) -> Result<(), PlatformError> {
        let name = target("CredDeleteW", name)?;
        // SAFETY: `name` is NUL-terminated and outlives the call.
        match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            Err(e) if win32_code(&e) == ERROR_NOT_FOUND.0 => Ok(()),
            Err(e) => Err(platform_error("CredDeleteW", &e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_names_and_values_fail_before_any_call() {
        let store = WindowsSecretStore::new();
        assert_eq!(store.get("").unwrap_err().code, 87);
        assert_eq!(store.delete("a\0b").unwrap_err().code, 87);
        let err = store.set("DriverManager/Test", "").unwrap_err();
        assert_eq!(err.code, 87);
        let long = "k".repeat(CRED_MAX_CREDENTIAL_BLOB_SIZE as usize + 1);
        let err = store.set("DriverManager/Test", &long).unwrap_err();
        assert!(!err.to_string().contains("kkkk"), "{err}");
    }
}
