//! Security descriptors: building them from SDDL for objects this code creates, and reading
//! the owner and DACL of an existing file or directory without following reparse points
//! (ARCHITECTURE.md 4.3, 18). The rule "only SYSTEM and Administrators may change this" is
//! a pure function over the facts read ([`admin_only`]), so it is unit-tested without
//! touching the file system.

use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle},
    },
    path::Path,
};

use dm_core::error::PlatformError;
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_NAME_NORMALIZED,
    FILE_SHARE_NONE, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, VOLUME_NAME_DOS,
};
use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree},
        Security::{
            ACL,
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
            },
            DACL_SECURITY_INFORMATION, GetAce, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
            PSID, SECURITY_ATTRIBUTES,
        },
    },
    core::{PCWSTR, PWSTR},
};

use crate::wide::to_wide;

/// `S-1-5-18`, LocalSystem.
pub const SID_SYSTEM: &str = "S-1-5-18";
/// `S-1-5-32-544`, BUILTIN\Administrators.
pub const SID_ADMINISTRATORS: &str = "S-1-5-32-544";
/// `NT SERVICE\TrustedInstaller`, which owns the Windows and Program Files folders.
pub const SID_TRUSTED_INSTALLER: &str =
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
/// `S-1-3-0`, CREATOR OWNER: a placeholder that only inherit-only ACEs carry.
pub const SID_CREATOR_OWNER: &str = "S-1-3-0";

/// Rights that let a principal change an object or what a directory holds:
/// `FILE_WRITE_DATA` (`FILE_ADD_FILE`), `FILE_APPEND_DATA` (`FILE_ADD_SUBDIRECTORY`),
/// `FILE_DELETE_CHILD`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `GENERIC_WRITE` and
/// `GENERIC_ALL` (ARCHITECTURE.md 4.3).
pub const WRITE_RIGHTS: u32 = 0x0000_0002
    | 0x0000_0004
    | 0x0000_0040
    | 0x0001_0000
    | 0x0004_0000
    | 0x0008_0000
    | 0x4000_0000
    | 0x1000_0000;

/// `FILE_ATTRIBUTE_REPARSE_POINT`.
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
/// `FILE_ATTRIBUTE_DIRECTORY`.
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
/// `FILE_FLAG_OPEN_REPARSE_POINT`.
pub const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// `FILE_FLAG_BACKUP_SEMANTICS`: needed to open a directory.
pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `FILE_READ_ATTRIBUTES`.
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
/// `INHERIT_ONLY_ACE`.
const INHERIT_ONLY_ACE: u8 = 0x08;
/// `ACCESS_ALLOWED_ACE_TYPE` and `ACCESS_DENIED_ACE_TYPE`.
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
/// The deny ACE types (plain, object, callback, callback object). Every other DACL ACE
/// type is treated as one that may grant.
const DENY_ACE_TYPES: [u8; 4] = [ACCESS_DENIED_ACE_TYPE, 0x06, 0x0A, 0x0C];
/// `ERROR_FILE_NOT_FOUND` and `ERROR_PATH_NOT_FOUND`.
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_PATH_NOT_FOUND: i32 = 3;
/// `ERROR_INVALID_PARAMETER`.
const ERROR_INVALID_PARAMETER: u32 = 87;

/// A self-relative security descriptor built from SDDL, freed on drop.
pub(crate) struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    pub(crate) fn from_sddl(sddl: &str) -> Result<Self, PlatformError> {
        let wide = to_wide(sddl);
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `wide` is NUL-terminated and outlives the call; `sd` is a valid out
        // pointer; the size is not requested.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(wide.as_ptr()),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
        }
        .map_err(|e| {
            crate::drvlist::platform_error(
                "ConvertStringSecurityDescriptorToSecurityDescriptorW",
                &e,
            )
        })?;
        Ok(Self(sd))
    }

    /// The descriptor, valid while `self` lives.
    pub(crate) fn raw(&self) -> PSECURITY_DESCRIPTOR {
        self.0
    }

    /// `SECURITY_ATTRIBUTES` that point to this descriptor; valid while `self` lives.
    pub(crate) fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by
        // ConvertStringSecurityDescriptorToSecurityDescriptorW with LocalAlloc, and is
        // freed exactly once, here.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// One ACE of a DACL, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AceFact {
    /// A deny ACE. Deny ACEs never grant anything.
    pub deny: bool,
    /// The trustee as a string SID; `None` for an ACE type whose SID this code does not
    /// decode (object and callback ACEs), which counts as an unknown trustee.
    pub sid: Option<String>,
    pub mask: u32,
    /// The ACE applies only to objects created inside a directory, not to the directory.
    pub inherit_only: bool,
}

/// What a file or directory's attributes and security descriptor say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityFacts {
    /// `FILE_ATTRIBUTE_REPARSE_POINT` on the object itself (a junction, a symbolic link or
    /// any other reparse point).
    pub reparse_point: bool,
    pub directory: bool,
    /// The owner as a string SID.
    pub owner: Option<String>,
    /// `None` for a NULL DACL, which grants everyone everything.
    pub dacl: Option<Vec<AceFact>>,
}

/// Why an object fails the "only SYSTEM and Administrators can change it" rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAdminOnly {
    ReparsePoint,
    /// The owner is someone else (an owner can always rewrite the DACL).
    Owner(Option<String>),
    NullDacl,
    /// An ACE grants one of [`WRITE_RIGHTS`] to this trustee (`None`: not decoded).
    WriteGranted {
        sid: Option<String>,
        mask: u32,
    },
}

impl std::fmt::Display for NotAdminOnly {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReparsePoint => f.write_str("it is a reparse point (junction or link)"),
            Self::Owner(Some(sid)) => write!(f, "its owner is {sid}"),
            Self::Owner(None) => f.write_str("its owner is unknown"),
            Self::NullDacl => f.write_str("it has no access control list"),
            Self::WriteGranted { sid, mask } => write!(
                f,
                "it grants write access ({mask:#010x}) to {}",
                sid.as_deref().unwrap_or("an undecoded trustee")
            ),
        }
    }
}

/// Pure. Checks that `facts` describe an object only `owners` may own and only `writers`
/// may change. An inherit-only CREATOR OWNER ACE is accepted: it never applies to the
/// object itself, and on a child it names whoever created the child, who already needed
/// write access to the directory.
pub fn admin_only(
    facts: &SecurityFacts,
    owners: &[&str],
    writers: &[&str],
) -> Result<(), NotAdminOnly> {
    if facts.reparse_point {
        return Err(NotAdminOnly::ReparsePoint);
    }
    match &facts.owner {
        Some(owner) if owners.iter().any(|o| o.eq_ignore_ascii_case(owner)) => {}
        other => return Err(NotAdminOnly::Owner(other.clone())),
    }
    let Some(dacl) = &facts.dacl else {
        return Err(NotAdminOnly::NullDacl);
    };
    for ace in dacl {
        if ace.deny || ace.mask & WRITE_RIGHTS == 0 {
            continue;
        }
        let trusted = match &ace.sid {
            Some(sid) => {
                writers.iter().any(|w| w.eq_ignore_ascii_case(sid))
                    || (ace.inherit_only && sid.eq_ignore_ascii_case(SID_CREATOR_OWNER))
            }
            None => false,
        };
        if !trusted {
            return Err(NotAdminOnly::WriteGranted {
                sid: ace.sid.clone(),
                mask: ace.mask,
            });
        }
    }
    Ok(())
}

/// Opens `path` for reading its attributes and security, without following a reparse
/// point at its last component. `Ok(None)` when nothing exists there.
pub(crate) fn open_no_follow(path: &Path) -> Result<Option<File>, PlatformError> {
    let opened = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES)
        // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE: only looking.
        .share_mode(0x7)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path);
    match opened {
        Ok(file) => Ok(Some(file)),
        Err(e)
            if matches!(
                e.raw_os_error(),
                Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(io_error("CreateFileW", &e)),
    }
}

pub fn io_error(api: &'static str, e: &std::io::Error) -> PlatformError {
    PlatformError {
        api,
        code: e
            .raw_os_error()
            .map_or(ERROR_INVALID_PARAMETER, |c| c as u32),
        message: e.to_string(),
    }
}

/// The attributes, owner and DACL of `path`, read without following a reparse point at
/// its last component. `Ok(None)` when nothing exists there.
pub fn read_security(path: &Path) -> Result<Option<SecurityFacts>, PlatformError> {
    let Some(file) = open_no_follow(path)? else {
        return Ok(None);
    };
    let attributes = file
        .metadata()
        .map_err(|e| io_error("GetFileInformationByHandle", &e))?
        .file_attributes();
    let (owner, dacl) = owner_and_dacl(&file)?;
    Ok(Some(SecurityFacts {
        reparse_point: attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0,
        directory: attributes & FILE_ATTRIBUTE_DIRECTORY != 0,
        owner,
        dacl,
    }))
}

/// Frees a buffer from `GetSecurityInfo` on drop.
struct LocalBuffer(*mut c_void);

impl Drop for LocalBuffer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the buffer came from GetSecurityInfo, which allocates it with
            // LocalAlloc; it is freed once, here, after the last use of the pointers into
            // it.
            unsafe { LocalFree(Some(HLOCAL(self.0))) };
        }
    }
}

type OwnerAndDacl = (Option<String>, Option<Vec<AceFact>>);

fn owner_and_dacl(file: &File) -> Result<OwnerAndDacl, PlatformError> {
    let mut owner = PSID::default();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the handle is open with READ_CONTROL; every out pointer is valid; the
    // returned owner and DACL point into `sd`, which is freed by the guard below after
    // their last use.
    let err = unsafe {
        GetSecurityInfo(
            HANDLE(file.as_raw_handle()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            Some(&mut dacl),
            None,
            Some(&mut sd),
        )
    };
    let _guard = LocalBuffer(sd.0);
    if err != ERROR_SUCCESS {
        return Err(PlatformError {
            api: "GetSecurityInfo",
            code: err.0,
            message: "cannot read the security descriptor".into(),
        });
    }
    let owner = (!owner.0.is_null()).then(|| sid_string(owner)).flatten();
    if dacl.is_null() {
        return Ok((owner, None));
    }
    // SAFETY: `dacl` is non-null and points to the ACL inside `sd`, which is alive.
    let count = unsafe { (*dacl).AceCount };
    let mut aces = Vec::with_capacity(usize::from(count));
    for index in 0..u32::from(count) {
        let mut ace: *mut c_void = std::ptr::null_mut();
        // SAFETY: `dacl` is a valid ACL and `index` is below its ACE count; `ace` is a
        // valid out pointer.
        unsafe { GetAce(dacl, index, &mut ace) }
            .map_err(|e| crate::drvlist::platform_error("GetAce", &e))?;
        // SAFETY: GetAce returned a pointer to an ACE inside the ACL; every ACE starts
        // with ACE_HEADER { AceType: u8, AceFlags: u8, AceSize: u16 } followed by the
        // 32-bit access mask, for every DACL ACE type.
        let (ace_type, flags, size, mask) = unsafe {
            let bytes = ace as *const u8;
            (
                *bytes,
                *bytes.add(1),
                std::ptr::read_unaligned(bytes.add(2) as *const u16),
                std::ptr::read_unaligned(bytes.add(4) as *const u32),
            )
        };
        let sid = if ace_type == ACCESS_ALLOWED_ACE_TYPE || ace_type == ACCESS_DENIED_ACE_TYPE {
            if size < 12 {
                None
            } else {
                // SAFETY: for these two types the SID starts at offset 8
                // (`SidStart`), inside the ACE's `size` bytes.
                sid_string(PSID(unsafe { (ace as *mut u8).add(8) } as *mut c_void))
            }
        } else {
            None
        };
        aces.push(AceFact {
            deny: DENY_ACE_TYPES.contains(&ace_type),
            sid,
            mask,
            inherit_only: flags & INHERIT_ONLY_ACE != 0,
        });
    }
    Ok((owner, Some(aces)))
}

fn sid_string(sid: PSID) -> Option<String> {
    let mut text = PWSTR::null();
    // SAFETY: `sid` points to a SID inside a live security descriptor; `text` is a valid
    // out pointer.
    unsafe { ConvertSidToStringSidW(sid, &mut text) }.ok()?;
    // SAFETY: on success `text` is a NUL-terminated string allocated with LocalAlloc.
    let value = unsafe { text.to_string() }.ok();
    // SAFETY: freed once, after the last read.
    unsafe { LocalFree(Some(HLOCAL(text.0 as *mut c_void))) };
    value
}

/// Creates the directory `path` (its parent must exist) with the security descriptor
/// `sddl`. Fails if anything already exists there.
pub fn create_directory(path: &Path, sddl: &str) -> Result<(), PlatformError> {
    let descriptor = SecurityDescriptor::from_sddl(sddl)?;
    let attributes = descriptor.attributes();
    let wide = crate::wide::path_to_wide(path);
    // SAFETY: `wide` is NUL-terminated; `attributes` points to `descriptor`, which
    // outlives the call.
    unsafe { CreateDirectoryW(PCWSTR(wide.as_ptr()), Some(&attributes)) }
        .map_err(|e| crate::drvlist::platform_error("CreateDirectoryW", &e))
}

/// Creates the empty file `path` with the security descriptor `sddl` (`CREATE_NEW`:
/// fails if anything already exists there, and never follows a link at that name).
pub fn create_new_file(path: &Path, sddl: &str) -> Result<(), PlatformError> {
    let descriptor = SecurityDescriptor::from_sddl(sddl)?;
    let attributes = descriptor.attributes();
    let wide = crate::wide::path_to_wide(path);
    // SAFETY: `wide` is NUL-terminated; `attributes` points to `descriptor`; no template.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            // GENERIC_WRITE, only to create it.
            0x4000_0000,
            FILE_SHARE_NONE,
            Some(&attributes),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|e| crate::drvlist::platform_error("CreateFileW", &e))?;
    // SAFETY: a new handle that nothing else owns; closed on drop.
    drop(unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(handle.0) });
    Ok(())
}

/// The path Windows resolves an open file or directory to
/// (`GetFinalPathNameByHandleW`, normalized, with a drive letter: `\\?\C:\...`).
pub fn final_path(file: &File) -> Result<std::path::PathBuf, PlatformError> {
    let mut buf = vec![0u16; 32_768];
    // SAFETY: the handle is open; the slice gives the buffer and its length.
    let len = unsafe {
        GetFinalPathNameByHandleW(
            HANDLE(file.as_raw_handle()),
            &mut buf,
            GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
        )
    } as usize;
    if len == 0 || len >= buf.len() {
        let e = windows::core::Error::from_thread();
        return Err(crate::drvlist::platform_error(
            "GetFinalPathNameByHandleW",
            &e,
        ));
    }
    Ok(std::path::PathBuf::from(crate::wide::from_wide(
        &buf[..len],
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADMINS: [&str; 2] = [SID_SYSTEM, SID_ADMINISTRATORS];

    fn allow(sid: &str, mask: u32) -> AceFact {
        AceFact {
            deny: false,
            sid: Some(sid.into()),
            mask,
            inherit_only: false,
        }
    }

    fn facts(owner: &str, dacl: Vec<AceFact>) -> SecurityFacts {
        SecurityFacts {
            reparse_point: false,
            directory: true,
            owner: Some(owner.into()),
            dacl: Some(dacl),
        }
    }

    #[test]
    fn the_protected_data_dir_acl_passes() {
        // D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FR;;;BU): full access for SYSTEM and
        // Administrators, read for Users.
        let f = facts(
            SID_ADMINISTRATORS,
            vec![
                allow(SID_SYSTEM, 0x001F_01FF),
                allow(SID_ADMINISTRATORS, 0x001F_01FF),
                allow("S-1-5-32-545", 0x0012_0089),
            ],
        );
        assert_eq!(admin_only(&f, &ADMINS, &ADMINS), Ok(()));
    }

    #[test]
    fn loose_acls_owners_and_links_fail() {
        let users_write = facts(
            SID_SYSTEM,
            vec![allow(SID_SYSTEM, 0x001F_01FF), allow("S-1-5-32-545", 0x2)],
        );
        assert!(matches!(
            admin_only(&users_write, &ADMINS, &ADMINS),
            Err(NotAdminOnly::WriteGranted { .. })
        ));
        // A user who owns the folder can rewrite its DACL.
        let user_owned = facts("S-1-5-21-1-2-3-1001", vec![]);
        assert!(matches!(
            admin_only(&user_owned, &ADMINS, &ADMINS),
            Err(NotAdminOnly::Owner(_))
        ));
        let mut junction = facts(SID_SYSTEM, vec![]);
        junction.reparse_point = true;
        assert_eq!(
            admin_only(&junction, &ADMINS, &ADMINS),
            Err(NotAdminOnly::ReparsePoint)
        );
        let null_dacl = SecurityFacts {
            dacl: None,
            ..facts(SID_SYSTEM, vec![])
        };
        assert_eq!(
            admin_only(&null_dacl, &ADMINS, &ADMINS),
            Err(NotAdminOnly::NullDacl)
        );
        // Each forbidden right on its own, including the generic ones.
        for bit in [
            0x2,
            0x4,
            0x40,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x4000_0000,
            0x1000_0000,
        ] {
            let f = facts(SID_SYSTEM, vec![allow("S-1-1-0", bit)]);
            assert!(admin_only(&f, &ADMINS, &ADMINS).is_err(), "{bit:#x}");
        }
        // An undecoded ACE type that grants write counts against the object.
        let odd = facts(
            SID_SYSTEM,
            vec![AceFact {
                deny: false,
                sid: None,
                mask: 0x2,
                inherit_only: false,
            }],
        );
        assert!(admin_only(&odd, &ADMINS, &ADMINS).is_err());
    }

    #[test]
    fn deny_aces_read_rights_and_creator_owner_inheritance_pass() {
        let f = facts(
            SID_ADMINISTRATORS,
            vec![
                AceFact {
                    deny: true,
                    sid: Some("S-1-1-0".into()),
                    mask: 0x001F_01FF,
                    inherit_only: false,
                },
                allow("S-1-1-0", 0x0012_0089),
                AceFact {
                    deny: false,
                    sid: Some(SID_CREATOR_OWNER.into()),
                    mask: 0x1000_0000,
                    inherit_only: true,
                },
            ],
        );
        assert_eq!(admin_only(&f, &ADMINS, &ADMINS), Ok(()));
        // CREATOR OWNER on the object itself is not inherit-only: refused.
        let f = facts(SID_ADMINISTRATORS, vec![allow(SID_CREATOR_OWNER, 0x2)]);
        assert!(admin_only(&f, &ADMINS, &ADMINS).is_err());
    }

    /// Live, read-only: `C:\Windows\System32` is owned by TrustedInstaller and only
    /// TrustedInstaller, SYSTEM and Administrators may change it.
    #[test]
    fn system32_is_admin_only() {
        let dir = crate::syslib::system_directory().expect("system dir");
        let facts = read_security(&dir).expect("read").expect("exists");
        assert!(facts.directory && !facts.reparse_point);
        let trusted = [SID_SYSTEM, SID_ADMINISTRATORS, SID_TRUSTED_INSTALLER];
        assert_eq!(admin_only(&facts, &trusted, &trusted), Ok(()), "{facts:?}");
        // Without TrustedInstaller the owner check fails.
        assert!(admin_only(&facts, &ADMINS, &ADMINS).is_err());
        assert_eq!(
            read_security(Path::new(r"C:\no\such\folder")).expect("read"),
            None
        );
    }

    /// Live, harmless: a directory and a file created in the temp folder carry exactly
    /// the protected DACL asked for, and the final path of an open file is absolute.
    #[test]
    fn objects_are_created_with_their_descriptor() {
        let dir = std::env::temp_dir().join(format!("dm-acl-{}", uuid::Uuid::new_v4()));
        // Owner rights for this (unelevated) user so the test can clean up.
        create_directory(&dir, "D:P(A;OICI;FA;;;OW)(A;OICI;FA;;;SY)").expect("dir");
        assert!(create_directory(&dir, "D:P(A;;FA;;;OW)").is_err());
        let file = dir.join("history.jsonl");
        create_new_file(&file, "D:P(A;;FA;;;OW)(A;;FR;;;BU)").expect("file");
        assert!(create_new_file(&file, "D:P(A;;FA;;;OW)").is_err());
        let facts = read_security(&file).expect("read").expect("exists");
        let dacl = facts.dacl.expect("dacl");
        assert_eq!(dacl.len(), 2);
        assert!(
            dacl.iter()
                .any(|a| a.sid.as_deref() == Some("S-1-5-32-545") && a.mask == 0x0012_0089)
        );
        let opened = File::open(&file).expect("open");
        let fin = final_path(&opened).expect("final");
        assert!(
            fin.to_string_lossy().starts_with(r"\\?\"),
            "{}",
            fin.display()
        );
        drop(opened);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn sddl_descriptors_are_built() {
        assert!(SecurityDescriptor::from_sddl("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)").is_ok());
        assert!(SecurityDescriptor::from_sddl("not sddl").is_err());
    }
}
