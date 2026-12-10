//! SetupAPI calls used by the inventory: setup class descriptions and the INF signature
//! check (`SetupVerifyInfFileW`, research/enumeration.md Q4a). Unprivileged.

use std::path::Path;

use windows::{
    Win32::{
        Devices::DeviceAndDriverInstallation::{
            SP_INF_SIGNER_INFO_V2_W, SetupDiGetClassDescriptionW, SetupVerifyInfFileW,
        },
        Foundation::GetLastError,
    },
    core::{GUID, PCWSTR},
};

use crate::{
    devprop::GuidBytes,
    wide::{from_wide, path_to_wide},
};

/// `ERROR_AUTHENTICODE_TRUSTED_PUBLISHER`: Authenticode-signed by a publisher in the
/// Trusted Publishers store.
const AUTHENTICODE_TRUSTED_PUBLISHER: u32 = 0xE000_0241;
/// `ERROR_AUTHENTICODE_TRUST_NOT_ESTABLISHED`: Authenticode-signed, publisher not yet
/// trusted.
const AUTHENTICODE_TRUST_NOT_ESTABLISHED: u32 = 0xE000_0242;
/// `ERROR_NO_CATALOG_FOR_OEM_INF`: a third-party INF without a catalog.
const NO_CATALOG_FOR_OEM_INF: u32 = 0xE000_022F;
/// `ERROR_SIGNATURE_OSATTRIBUTE_MISMATCH`: signed, but not for this version of Windows.
const SIGNATURE_OSATTRIBUTE_MISMATCH: u32 = 0xE000_0244;
/// `TRUST_E_NOSIGNATURE`: no signature, or the file's hash is in no catalog.
const TRUST_E_NOSIGNATURE: u32 = 0x800B_0100;
/// `TRUST_E_SUBJECT_NOT_TRUSTED`.
const TRUST_E_SUBJECT_NOT_TRUSTED: u32 = 0x800B_0004;
/// `CERT_E_EXPIRED` ..= `CERT_E_INVALID_NAME`: the chain and policy failures of
/// FACILITY_CERT, `TRUST_E_FAIL` and `TRUST_E_EXPLICIT_DISTRUST` included.
const CERT_E_FIRST: u32 = 0x800B_0101;
const CERT_E_LAST: u32 = 0x800B_0114;
/// `CERT_E_REVOCATION_FAILURE`: revocation could not be checked (offline); says nothing
/// about the signature itself.
const CERT_E_REVOCATION_FAILURE: u32 = 0x800B_010E;
/// `TRUST_E_NO_SIGNER_CERT` ..= `TRUST_E_FINANCIAL_CRITERIA`: broken signer,
/// counter-signer, signature, time stamp or digest. (`TRUST_E_SYSTEM_ERROR`, 0x80096001,
/// is outside the range on purpose.)
const TRUST_E_SIGNATURE_FIRST: u32 = 0x8009_6002;
const TRUST_E_SIGNATURE_LAST: u32 = 0x8009_601E;
/// `NTE_BAD_ALGID`: signed with a hash algorithm Windows no longer accepts.
const NTE_BAD_ALGID: u32 = 0x8009_0008;
/// `CRYPT_E_SECURITY_SETTINGS`: the administrator's settings refuse the signature.
const CRYPT_E_SECURITY_SETTINGS: u32 = 0x8009_2026;
/// `STATUS_INVALID_SIGNATURE` and `STATUS_INVALID_IMAGE_HASH`: NTSTATUS values that the
/// catalog code passes through unchanged (a corrupted catalog signature gives 0xC000A000).
const STATUS_INVALID_SIGNATURE: u32 = 0xC000_A000;
const STATUS_INVALID_IMAGE_HASH: u32 = 0xC000_0428;
/// `CRYPT_E_FILE_ERROR`: the catalog the INF names could not be read: missing, empty or
/// truncated.
const CRYPT_E_FILE_ERROR: u32 = 0x8009_2003;
/// `CRYPT_E_BAD_ENCODE`.
const CRYPT_E_BAD_ENCODE: u32 = 0x8009_2002;
/// `CRYPT_E_MSG_ERROR` and the other message errors: the catalog is not a well-formed
/// PKCS #7 message.
const CRYPT_E_MSG_FIRST: u32 = 0x8009_1001;
const CRYPT_E_MSG_LAST: u32 = 0x8009_10FF;
/// `CRYPT_E_ASN1_*`: the catalog's ASN.1 does not decode.
const CRYPT_E_ASN1_FIRST: u32 = 0x8009_3100;
const CRYPT_E_ASN1_LAST: u32 = 0x8009_3FFF;

/// Setup class description (`SetupDiGetClassDescriptionW`), or `None` when Windows has
/// none for the class.
pub(crate) fn class_description(class: GuidBytes) -> Option<String> {
    let guid = GUID::from_values(class.data1(), class.data2(), class.data3(), class.data4());
    // LINE_LEN (256) is the documented maximum length of a class description.
    let mut buf = [0u16; 256];
    // SAFETY: `guid` is a valid GUID that outlives the call; the slice gives the API the
    // buffer and its length; the required-size out pointer is optional.
    let result = unsafe { SetupDiGetClassDescriptionW(&guid, &mut buf, None) };
    match result {
        Ok(()) => {
            let text = from_wide(&buf);
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        }
        Err(e) => {
            tracing::debug!(class = %class, error = %e, "no setup class description");
            None
        }
    }
}

/// What `SetupVerifyInfFileW` said about one INF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InfSignature {
    /// The call succeeded: Windows verified the INF through its catalog. `score` is
    /// `SP_INF_SIGNER_INFO_V2_W.SignerScore` (`SIGNERSCORE_*`).
    Verified {
        score: u32,
        signer: Option<String>,
        catalog: Option<String>,
    },
    /// The call failed with `ERROR_AUTHENTICODE_*`: signed by its publisher's Authenticode
    /// certificate, not by Microsoft.
    Authenticode {
        signer: Option<String>,
        catalog: Option<String>,
    },
    /// Any other failure, with the code from `GetLastError`; [`classify_failure`] says
    /// what it means.
    Failed { code: u32 },
}

/// What a failed signature check means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The check ran and found no signature: no catalog for a third-party INF, or the
    /// INF's hash is in no catalog (an INF changed after signing ends here too).
    NoSignature,
    /// The check ran and found a signature that is broken or not trusted: bad signature
    /// or digest, untrusted or revoked chain, wrong usage, refused algorithm, signed for
    /// another Windows version.
    Untrusted,
    /// The catalog the INF names is missing, empty, truncated or does not decode.
    CatalogUnusable,
    /// The check itself could not run (I/O, access, INF syntax, internal error): the
    /// signature is not known.
    CheckFailed,
}

/// Maps a `SetupVerifyInfFileW` or `WinVerifyTrust` failure code to its meaning. Pure. The
/// SetupAPI (0xE...), HRESULT (0x8...) and NTSTATUS (0xC...) codes arrive as they are.
pub(crate) fn classify_failure(code: u32) -> Failure {
    match code {
        NO_CATALOG_FOR_OEM_INF | TRUST_E_NOSIGNATURE => Failure::NoSignature,
        CERT_E_REVOCATION_FAILURE => Failure::CheckFailed,
        TRUST_E_SUBJECT_NOT_TRUSTED
        | SIGNATURE_OSATTRIBUTE_MISMATCH
        | NTE_BAD_ALGID
        | CRYPT_E_SECURITY_SETTINGS
        | STATUS_INVALID_SIGNATURE
        | STATUS_INVALID_IMAGE_HASH
        | CERT_E_FIRST..=CERT_E_LAST
        | TRUST_E_SIGNATURE_FIRST..=TRUST_E_SIGNATURE_LAST => Failure::Untrusted,
        CRYPT_E_FILE_ERROR
        | CRYPT_E_BAD_ENCODE
        | CRYPT_E_MSG_FIRST..=CRYPT_E_MSG_LAST
        | CRYPT_E_ASN1_FIRST..=CRYPT_E_ASN1_LAST => Failure::CatalogUnusable,
        _ => Failure::CheckFailed,
    }
}

/// Verifies `inf` through its catalog, the way Device Manager reports it.
pub(crate) fn verify_inf(inf: &Path) -> InfSignature {
    let path = path_to_wide(inf);
    let mut info = SP_INF_SIGNER_INFO_V2_W {
        cbSize: size_of::<SP_INF_SIGNER_INFO_V2_W>() as u32,
        ..Default::default()
    };
    // SAFETY: `path` is NUL-terminated and outlives the call; `info` is a writable
    // SP_INF_SIGNER_INFO_V2_W whose `cbSize` names its own size, as the API requires; no
    // alternate platform is passed.
    let verified = unsafe { SetupVerifyInfFileW(PCWSTR(path.as_ptr()), None, &mut info) };
    // Read before any other call can overwrite it. The SetupAPI and trust codes arrive
    // as they are (0xE0000241, 0x800B0100, ...).
    // SAFETY: no preconditions.
    let code = unsafe { GetLastError() }.0;
    let signer = non_empty(from_wide(&info.DigitalSigner));
    let catalog = non_empty(from_wide(&info.CatalogFile));
    if verified.as_bool() {
        return InfSignature::Verified {
            score: info.SignerScore,
            signer,
            catalog,
        };
    }
    match code {
        AUTHENTICODE_TRUSTED_PUBLISHER | AUTHENTICODE_TRUST_NOT_ESTABLISHED => {
            InfSignature::Authenticode { signer, catalog }
        }
        _ => InfSignature::Failed { code },
    }
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_codes_are_classified() {
        // Seen on this PC and in the review's tamper probes (DMW-01).
        assert_eq!(classify_failure(0x800B_0100), Failure::NoSignature);
        assert_eq!(classify_failure(0xE000_022F), Failure::NoSignature);
        assert_eq!(classify_failure(0x8009_2003), Failure::CatalogUnusable);
        assert_eq!(classify_failure(0x8009_6004), Failure::Untrusted);
        assert_eq!(classify_failure(0xC000_A000), Failure::Untrusted);
        // CERT_E_EXPIRED, CERT_E_UNTRUSTEDROOT, TRUST_E_FAIL, CERT_E_REVOKED,
        // TRUST_E_EXPLICIT_DISTRUST, CERT_E_INVALID_NAME, TRUST_E_NO_SIGNER_CERT,
        // TRUST_E_BAD_DIGEST, TRUST_E_SUBJECT_NOT_TRUSTED, OS attribute mismatch.
        for code in [
            0x800B_0101,
            0x800B_0109,
            0x800B_010B,
            0x800B_010C,
            0x800B_0111,
            0x800B_0114,
            0x8009_6002,
            0x8009_6010,
            0x800B_0004,
            0xE000_0244,
        ] {
            assert_eq!(classify_failure(code), Failure::Untrusted, "{code:#x}");
        }
        // CRYPT_E_MSG_ERROR, CRYPT_E_ASN1_EOD, CRYPT_E_BAD_ENCODE: a catalog that does
        // not decode.
        for code in [0x8009_1001, 0x8009_3102, 0x8009_2002] {
            assert_eq!(
                classify_failure(code),
                Failure::CatalogUnusable,
                "{code:#x}"
            );
        }
        // Real errors: file not found, access denied, sharing violation, an INF syntax
        // error (ERROR_EXPECTED_SECTION_NAME), revocation offline, TRUST_E_SYSTEM_ERROR,
        // TRUST_E_PROVIDER_UNKNOWN, E_OUTOFMEMORY.
        for code in [
            2,
            5,
            32,
            0xE000_0100,
            0x800B_010E,
            0x8009_6001,
            0x800B_0001,
            0x8007_000E,
        ] {
            assert_eq!(classify_failure(code), Failure::CheckFailed, "{code:#x}");
        }
    }
}
