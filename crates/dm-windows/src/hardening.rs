//! Process hardening and the install-location rule (ARCHITECTURE.md 4.3, D10).
//!
//! [`harden_process`] is the first thing the helper's `main` does: it restricts every
//! later DLL load to System32 (`SetDefaultDllDirectories`; failing that, the helper
//! stops), then asks for the redirection-trust and image-load mitigations where Windows
//! offers them. [`check_install_location`] is the rule both ends apply to the helper's
//! executable: it must live under `%ProgramFiles%` (from `SHGetKnownFolderPath`), and the
//! file and every folder from it up to `%ProgramFiles%` must be owned by, and writable
//! only by, SYSTEM, Administrators or TrustedInstaller, with no reparse point on the way.

use std::path::{Component, Path, PathBuf};

use dm_core::error::PlatformError;
use windows::Win32::System::{
    LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
    Threading::{
        ProcessImageLoadPolicy, ProcessRedirectionTrustPolicy, SetProcessMitigationPolicy,
    },
};

use crate::{
    acl::{self, SID_ADMINISTRATORS, SID_SYSTEM, SID_TRUSTED_INSTALLER},
    known::{KnownFolder, known_folder},
};

/// `PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY` with `EnforceRedirectionTrust` (bit 0):
/// the process does not follow junctions and links created by non-admin users.
const ENFORCE_REDIRECTION_TRUST: u32 = 0x1;
/// `PROCESS_MITIGATION_IMAGE_LOAD_POLICY`: `NoRemoteImages` (bit 0),
/// `NoLowMandatoryLabelImages` (bit 1), `PreferSystem32Images` (bit 2).
const IMAGE_LOAD_POLICY: u32 = 0x1 | 0x2 | 0x4;

/// What [`harden_process`] could turn on beyond the mandatory DLL search order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hardening {
    pub redirection_trust: bool,
    pub image_load_policy: bool,
}

/// Restricts DLL loads to System32 (fatal on failure), then enables the redirection-trust
/// and image-load mitigations (best effort; older Windows builds lack the first).
pub fn harden_process() -> Result<Hardening, PlatformError> {
    // SAFETY: plain flag argument.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map_err(|e| crate::drvlist::platform_error("SetDefaultDllDirectories", &e))?;
    let set = |policy, flags: u32| {
        // SAFETY: each policy structure is a single 32-bit flags field; `flags` lives for
        // the call and its size is passed.
        unsafe {
            SetProcessMitigationPolicy(policy, (&flags as *const u32).cast(), size_of::<u32>())
        }
        .is_ok()
    };
    Ok(Hardening {
        redirection_trust: set(ProcessRedirectionTrustPolicy, ENFORCE_REDIRECTION_TRUST),
        image_load_policy: set(ProcessImageLoadPolicy, IMAGE_LOAD_POLICY),
    })
}

/// Pure. `true` when `path` is `root` or lies inside it, compared component by component
/// without regard to ASCII case. Both must be absolute; `..` anywhere fails.
pub fn is_within(path: &Path, root: &Path) -> bool {
    let norm = |p: &Path| -> Option<Vec<String>> {
        p.components()
            .map(|c| match c {
                Component::Prefix(x) => Some(x.as_os_str().to_string_lossy().to_ascii_lowercase()),
                Component::RootDir => Some("\\".into()),
                Component::Normal(n) => Some(n.to_string_lossy().to_ascii_lowercase()),
                Component::CurDir | Component::ParentDir => None,
            })
            .collect()
    };
    match (norm(path), norm(root)) {
        (Some(p), Some(r)) => {
            path.is_absolute() && root.is_absolute() && p.len() >= r.len() && p[..r.len()] == r[..]
        }
        _ => false,
    }
}

/// The objects whose security decides who can replace `exe`: the file, then each folder
/// up to and including `root`. Pure.
pub fn guarded_chain(exe: &Path, root: &Path) -> Vec<PathBuf> {
    let mut chain = vec![exe.to_path_buf()];
    let mut current = exe.parent();
    while let Some(dir) = current {
        if !is_within(dir, root) {
            break;
        }
        chain.push(dir.to_path_buf());
        current = dir.parent();
    }
    chain
}

/// Checks that `exe` is installed where only administrators can change it (D10).
pub fn check_install_location(exe: &Path) -> Result<(), String> {
    let root = known_folder(KnownFolder::ProgramFiles).map_err(|e| e.to_string())?;
    check_location_under(exe, &root)
}

fn check_location_under(exe: &Path, root: &Path) -> Result<(), String> {
    if !is_within(exe, root) || exe == root {
        return Err(format!("{} is not under {}", exe.display(), root.display()));
    }
    let trusted = [SID_SYSTEM, SID_ADMINISTRATORS, SID_TRUSTED_INSTALLER];
    for object in guarded_chain(exe, root) {
        let facts = acl::read_security(&object)
            .map_err(|e| format!("{}: {e}", object.display()))?
            .ok_or_else(|| format!("{} does not exist", object.display()))?;
        acl::admin_only(&facts, &trusted, &trusted)
            .map_err(|why| format!("{}: {why}", object.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containment_is_by_component() {
        let root = Path::new(r"C:\Program Files");
        assert!(is_within(
            Path::new(r"c:\program files\Driver Manager\dm-helper.exe"),
            root
        ));
        assert!(!is_within(Path::new(r"C:\Program Files (x86)\x.exe"), root));
        assert!(!is_within(
            Path::new(r"C:\Program Files\..\Users\x.exe"),
            root
        ));
        assert!(!is_within(Path::new(r"\\?\C:\Program Files\x.exe"), root));
        assert!(!is_within(Path::new(r"relative\x.exe"), root));
        assert_eq!(
            guarded_chain(Path::new(r"C:\Program Files\DM\bin\h.exe"), root),
            vec![
                PathBuf::from(r"C:\Program Files\DM\bin\h.exe"),
                PathBuf::from(r"C:\Program Files\DM\bin"),
                PathBuf::from(r"C:\Program Files\DM"),
                PathBuf::from(r"C:\Program Files"),
            ]
        );
    }

    /// Live, read-only: a Windows component under Program Files passes; this test
    /// executable, in a user-writable build folder, fails.
    #[test]
    fn install_locations_of_this_pc() {
        let root = known_folder(KnownFolder::ProgramFiles).expect("ProgramFiles");
        let candidates = [
            r"Windows Defender\MpCmdRun.exe",
            r"Windows NT\Accessories\wordpad.exe",
            r"Internet Explorer\iexplore.exe",
            r"Windows Mail\wab.exe",
            r"Common Files\microsoft shared\ink\TabTip.exe",
        ];
        let found: Vec<_> = candidates
            .iter()
            .map(|c| root.join(c))
            .filter(|p| p.is_file())
            .collect();
        for exe in &found {
            assert_eq!(check_install_location(exe), Ok(()), "{}", exe.display());
        }
        let me = std::env::current_exe().expect("exe");
        assert!(check_install_location(&me).is_err());
    }
}
