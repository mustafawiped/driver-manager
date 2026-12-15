//! System identity and OS facts (ARCHITECTURE.md 8.4). Unprivileged and read-only.

use dm_core::system::{Arch, FormFactor, OemVendor, OsInfo, SystemInfo};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            SystemInformation::{
                FIRMWARE_TABLE_PROVIDER, GetNativeSystemInfo, GetSystemFirmwareTable,
                IMAGE_FILE_MACHINE, IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64,
                IMAGE_FILE_MACHINE_I386, PROCESSOR_ARCHITECTURE_AMD64,
                PROCESSOR_ARCHITECTURE_ARM64, PROCESSOR_ARCHITECTURE_INTEL, SYSTEM_INFO,
            },
            Threading::GetCurrentProcess,
        },
    },
    core::{BOOL, s, w},
};

use crate::{hvci, policy, reg, smbios};

const BIOS_KEY: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
const CURRENT_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

/// `'RSMB'`, the raw SMBIOS firmware table provider.
const RSMB: u32 = u32::from_be_bytes(*b"RSMB");

/// Reads identity, OS and policy. Every field the PC does not report stays `None`; nothing
/// here fails the call.
pub(crate) fn read() -> SystemInfo {
    let table = read_smbios().unwrap_or_default();
    let field = |name: &'static str, from_table: Option<String>| {
        merge(name, reg::string(BIOS_KEY, name), from_table)
    };

    let manufacturer = field("SystemManufacturer", table.manufacturer);
    let product_name = field("SystemProductName", table.product_name);
    let product_version = field("SystemVersion", table.version);
    let sku = field("SystemSKU", table.sku);
    let family = field("SystemFamily", table.family);
    let baseboard_manufacturer = field("BaseBoardManufacturer", table.baseboard_manufacturer);
    let baseboard_product = field("BaseBoardProduct", table.baseboard_product);
    let bios_version = field("BIOSVersion", table.bios_version);
    let bios_release_date = field("BIOSReleaseDate", table.bios_release_date);
    let chassis_type = table.chassis_type.or_else(|| {
        // De facto registry fallback, observed next to the other BIOS values.
        reg::dword(BIOS_KEY, "EnclosureType").and_then(|v| u8::try_from(v).ok())
    });

    let os = os_info();
    let policy = policy::read();
    let memory_integrity = hvci::read();
    let managed = policy.is_managed();
    let read_only = os.native_arch != Arch::X64;
    let info = SystemInfo {
        oem: manufacturer
            .as_deref()
            .map_or(OemVendor::Other, OemVendor::from_manufacturer),
        form_factor: chassis_type.map_or(FormFactor::Unknown, FormFactor::from_smbios_chassis),
        manufacturer,
        product_name,
        product_version,
        sku,
        family,
        baseboard_manufacturer,
        baseboard_product,
        bios_version,
        bios_release_date,
        chassis_type,
        os,
        policy,
        memory_integrity,
        managed,
        read_only,
    };
    tracing::info!(
        oem = ?info.oem,
        form_factor = ?info.form_factor,
        os_build = info.os.build,
        native_arch = ?info.os.native_arch,
        managed = info.managed,
        memory_integrity = ?info.memory_integrity,
        read_only = info.read_only,
        "system identity read"
    );
    info
}

/// Registry and SMBIOS agree, or one of them is absent: take what exists. They differ:
/// SMBIOS wins and the conflict is logged. The registry repeats the firmware's strings,
/// placeholders included, so its value passes the same placeholder filter as the table's
/// (DMW-03).
fn merge(name: &'static str, registry: Option<String>, table: Option<String>) -> Option<String> {
    let registry = registry.filter(|s| !smbios::is_placeholder(s));
    match (registry, table) {
        (Some(r), Some(t)) => {
            if r != t {
                tracing::warn!(field = name, registry = %r, smbios = %t, "registry and SMBIOS disagree; using SMBIOS");
            }
            Some(t)
        }
        (r, t) => t.or(r),
    }
}

fn read_smbios() -> Option<smbios::Smbios> {
    let provider = FIRMWARE_TABLE_PROVIDER(RSMB);
    // SAFETY: size query: no buffer is passed.
    let size = unsafe { GetSystemFirmwareTable(provider, 0, None) };
    if size == 0 {
        tracing::warn!("SMBIOS table unavailable");
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` is a writable buffer of `size` bytes; the slice carries its length.
    let written = unsafe { GetSystemFirmwareTable(provider, 0, Some(&mut buf)) };
    if written == 0 || written as usize > buf.len() {
        tracing::warn!(size, written, "SMBIOS table read failed");
        return None;
    }
    buf.truncate(written as usize);
    let parsed = smbios::parse(&buf);
    if parsed.is_none() {
        tracing::warn!("SMBIOS table malformed");
    }
    parsed
}

fn os_info() -> OsInfo {
    let build = reg::string(CURRENT_VERSION_KEY, "CurrentBuildNumber")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let major = reg::dword(CURRENT_VERSION_KEY, "CurrentMajorVersionNumber").unwrap_or(10);
    let minor = reg::dword(CURRENT_VERSION_KEY, "CurrentMinorVersionNumber").unwrap_or(0);
    let ubr = reg::dword(CURRENT_VERSION_KEY, "UBR").unwrap_or(0);
    let registry_name = reg::string(CURRENT_VERSION_KEY, "ProductName");
    OsInfo {
        product_name: product_name(build, registry_name.as_deref()),
        version: format!("{major}.{minor}.{build}"),
        build,
        ubr,
        display_version: reg::string(CURRENT_VERSION_KEY, "DisplayVersion"),
        native_arch: native_arch(),
        process_arch: process_arch(),
    }
}

/// The product name from the build number (builds 22000 and later are Windows 11), with
/// the edition taken from the registry `ProductName`, which still says "Windows 10" on
/// Windows 11.
fn product_name(build: u32, registry: Option<&str>) -> String {
    if let Some(server) = registry
        .map(str::trim)
        .filter(|name| name.starts_with("Windows Server"))
    {
        // Server names carry their own version ("Windows Server 2022 Datacenter"); the
        // client family from the build number does not apply.
        return server.to_owned();
    }
    let family = match build {
        22_000.. => "Windows 11",
        10_240.. => "Windows 10",
        _ => "Windows",
    };
    let edition = registry
        .map(str::trim)
        .map(|name| {
            ["Windows 11", "Windows 10", "Windows"]
                .iter()
                .find_map(|prefix| name.strip_prefix(prefix))
                .unwrap_or("")
                .trim()
        })
        .unwrap_or("");
    if edition.is_empty() {
        family.to_owned()
    } else {
        format!("{family} {edition}")
    }
}

/// `IsWow64Process2` (kernel32, Windows 10 1709 and later), as kernel32 declares it:
/// `BOOL (HANDLE hProcess, USHORT *pProcessMachine, USHORT *pNativeMachine)`.
type IsWow64Process2Fn =
    unsafe extern "system" fn(HANDLE, *mut IMAGE_FILE_MACHINE, *mut IMAGE_FILE_MACHINE) -> BOOL;

/// The native architecture. `IsWow64Process2` is resolved at run time, not imported, so
/// that the executable still loads on Windows 10 builds before 1709 (DMW-04); there the
/// architecture comes from `GetNativeSystemInfo`, which is exact for this process because
/// those builds cannot run x64 code under emulation.
fn native_arch() -> Arch {
    let Some(is_wow64_process2) = resolve_is_wow64_process2() else {
        tracing::info!("IsWow64Process2 not available; using GetNativeSystemInfo");
        return native_arch_from_system_info();
    };
    let mut process = IMAGE_FILE_MACHINE::default();
    let mut native = IMAGE_FILE_MACHINE::default();
    // SAFETY: `is_wow64_process2` is kernel32's IsWow64Process2, whose signature
    // `IsWow64Process2Fn` matches; GetCurrentProcess returns a pseudo-handle that needs no
    // closing; both out pointers are valid, writable u16-sized locals for the call.
    let ok = unsafe { is_wow64_process2(GetCurrentProcess(), &mut process, &mut native) };
    if ok.as_bool() {
        arch_of(native)
    } else {
        let e = windows::core::Error::from_thread();
        // Unknown architecture keeps the app read-only (D15), the safe side.
        tracing::warn!(error = %e, "IsWow64Process2 failed; native architecture unknown");
        Arch::Unknown
    }
}

fn resolve_is_wow64_process2() -> Option<IsWow64Process2Fn> {
    // SAFETY: kernel32 is loaded in every Win32 process and is never unloaded, so the
    // module handle (which needs no release) stays valid; the name is a static
    // NUL-terminated string.
    let kernel32 = unsafe { GetModuleHandleW(w!("kernel32.dll")) }.ok()?;
    // SAFETY: `kernel32` is a valid module handle; the name is a static NUL-terminated
    // ANSI string.
    let proc = unsafe { GetProcAddress(kernel32, s!("IsWow64Process2")) }?;
    // SAFETY: the export named IsWow64Process2 has exactly the `IsWow64Process2Fn`
    // signature (documented on learn.microsoft.com); both are `extern "system"` function
    // pointers of the same size, and the address stays valid because kernel32 is never
    // unloaded.
    Some(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, IsWow64Process2Fn>(proc)
    })
}

fn native_arch_from_system_info() -> Arch {
    let mut info = SYSTEM_INFO::default();
    // SAFETY: `info` is a writable SYSTEM_INFO; the call has no other preconditions.
    unsafe { GetNativeSystemInfo(&mut info) };
    // SAFETY: GetNativeSystemInfo fills the processor-architecture variant of the union.
    let arch = unsafe { info.Anonymous.Anonymous.wProcessorArchitecture };
    if arch == PROCESSOR_ARCHITECTURE_AMD64 {
        Arch::X64
    } else if arch == PROCESSOR_ARCHITECTURE_ARM64 {
        Arch::Arm64
    } else if arch == PROCESSOR_ARCHITECTURE_INTEL {
        Arch::X86
    } else {
        Arch::Unknown
    }
}

fn arch_of(machine: IMAGE_FILE_MACHINE) -> Arch {
    if machine == IMAGE_FILE_MACHINE_AMD64 {
        Arch::X64
    } else if machine == IMAGE_FILE_MACHINE_ARM64 {
        Arch::Arm64
    } else if machine == IMAGE_FILE_MACHINE_I386 {
        Arch::X86
    } else {
        Arch::Unknown
    }
}

/// The build target (ARCHITECTURE.md 8.4): x64 emulation on ARM64 is not WOW64, so
/// `IsWow64Process2` cannot report it.
fn process_arch() -> Arch {
    if cfg!(target_arch = "x86_64") {
        Arch::X64
    } else if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else if cfg!(target_arch = "x86") {
        Arch::X86
    } else {
        Arch::Unknown
    }
}

/// `true` when the current user's Windows display language is Turkish (any region). The app
/// uses it for the "Follow Windows" language setting.
pub fn windows_ui_is_turkish() -> bool {
    // SAFETY: GetUserDefaultUILanguage takes no arguments and only returns a LANGID.
    is_turkish_langid(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

/// A LANGID whose primary language (its low 10 bits) is `LANG_TURKISH`, 0x1F.
fn is_turkish_langid(langid: u16) -> bool {
    langid & 0x3FF == 0x1F
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_is_the_primary_language_id_0x1f() {
        assert!(is_turkish_langid(0x041F));
        assert!(!is_turkish_langid(0x0409));
        assert!(!is_turkish_langid(0x0809));
        assert!(!is_turkish_langid(0x0407));
    }

    #[test]
    fn product_name_follows_the_build() {
        assert_eq!(
            product_name(26_200, Some("Windows 10 Pro")),
            "Windows 11 Pro"
        );
        assert_eq!(
            product_name(19_045, Some("Windows 10 Enterprise")),
            "Windows 10 Enterprise"
        );
        assert_eq!(product_name(22_631, None), "Windows 11");
        assert_eq!(
            product_name(26_100, Some("Windows 11 Home")),
            "Windows 11 Home"
        );
        assert_eq!(
            product_name(9_600, Some("Windows 8.1 Pro")),
            "Windows 8.1 Pro"
        );
    }

    #[test]
    fn server_names_are_kept() {
        assert_eq!(
            product_name(20_348, Some("Windows Server 2022 Datacenter")),
            "Windows Server 2022 Datacenter"
        );
        assert_eq!(
            product_name(26_100, Some("Windows Server 2025 Standard ")),
            "Windows Server 2025 Standard"
        );
    }

    #[test]
    fn merge_prefers_smbios() {
        assert_eq!(
            merge("f", Some("A".into()), Some("B".into())).as_deref(),
            Some("B")
        );
        assert_eq!(merge("f", Some("A".into()), None).as_deref(), Some("A"));
        assert_eq!(merge("f", None, None), None);
    }

    #[test]
    fn registry_placeholders_do_not_come_back() {
        assert_eq!(
            merge("f", Some("To Be Filled By O.E.M.".into()), None),
            None
        );
        assert_eq!(merge("f", Some("Default string".into()), None), None);
        assert_eq!(merge("f", Some("  ".into()), None), None);
        assert_eq!(
            merge("f", Some("To Be Filled By O.E.M.".into()), Some("B".into())).as_deref(),
            Some("B")
        );
    }

    #[test]
    fn both_ways_to_the_native_architecture_agree() {
        let arch = native_arch();
        assert_ne!(arch, Arch::Unknown);
        // On ARM64 an x64 process sees an emulated AMD64 through GetNativeSystemInfo;
        // compare only where emulation is not in play.
        if arch == Arch::X64 {
            assert_eq!(native_arch_from_system_info(), Arch::X64);
        }
        assert!(resolve_is_wow64_process2().is_some(), "Windows 10 1709+");
    }

    #[test]
    fn rsmb_signature() {
        assert_eq!(RSMB, 0x5253_4D42);
    }
}
