# ranking: Windows driver ranking and INF semantics (rank 0xSSGGTHHH, selection tie-breaks, INF decorations/[Version], unprivileged rank evaluation via SetupAPI, DEVPKEY_Device_DriverRank, signing tiers and kernel signing policy) — verified 2026-12-07

## Q1a [verified]
Q: Exact rank format and meaning
A: The rank is a DWORD laid out as 0xSSGGTHHH. Lower is better and 0 is the best match. It is the sum of three parts: the signature score (0xSS000000), the feature score (0x00GG0000) and the identifier score (0x0000THHH). An unknown signature score is 0xFF000000 and an unspecified feature score is 0x00FF0000. Among matching driver nodes, Windows picks the one with the lowest rank.
Notes: The old URL how-windows-ranks-drivers--windows-vista-and-later- now returns 404. The current page is how-windows-ranks-driver-packages.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-ranks-driver-packages ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/overview-of-the-driver-selection-process

## Q1b [verified]
Q: Signature score values and where the trusted/untrusted boundary sits
A: There are four tiers, best to worst:
1. Trusted signature: premium or standard WHQL, inbox, Windows SE, or trusted third-party Authenticode (Enterprise CA, Class 3 CA, MakeCert).
2. No valid signature, but the DDInstall section has a .nt decoration.
3. No valid signature and no .nt decoration.
4. Unsigned or unknown.

The SIGNERSCORE_* constants in setupapi.h are: LOGO_PREMIUM 0x0D000001, LOGO_STANDARD 0x0D000002, INBOX 0x0D000003, UNCLASSIFIED 0x0D000004, WHQL 0x0D000005, AUTHENTICODE 0x0F000000, UNSIGNED 0x80000000, W9X_SUSPECT 0xC0000000, UNKNOWN 0xFF000000. Masks: SIGNERSCORE_MASK 0xFF000000 and SIGNERSCORE_SIGNED_MASK 0xF0000000; if rank & 0xF0000000 == 0, the driver is signed.
Notes: The numeric values come from windows-sys 0.101.0 on docs.rs, which is generated from Windows SDK metadata. The archived constants page gives the ranges: [AUTHENTICODE, UNSIGNED) means Authenticode or a WHQL signature older than the class LowerLogoVersion; [UNSIGNED, W9X_SUSPECT) means unsigned with .nt; [W9X_SUSPECT, UNKNOWN) means unsigned without .nt; >= UNKNOWN means unknown. The low byte is an internal signer-type indicator and does not affect rank.

Important practical caveat: the AllSigningEqual policy (GPO 'Treat all digitally signed drivers equally in the driver ranking and selection process') has been on by default since Windows 7. In practice the SS byte of a rank is 0x00 for every trusted signer, and the signer score is reported separately:
- Microsoft's own log example: Driver Rank 00FF3101 with Signer Score 'Inbox (0D000003)'.
- Windows Embedded Standard 7 blog: Rank 0x00ff0000 with Signer Score WHQL.
- OSR community log: 'Authenticode (0F000000)' with rank 00FB2001, and 'Unsigned (80000000)' with rank 80FB2001.
- Local test: a modified, unsigned INF gave 0x80FF0001.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later- ; https://learn.microsoft.com/en-us/previous-versions//ff552248(v=vs.85)?redirectedfrom=MSDN ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_WHQL.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_AUTHENTICODE.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_UNSIGNED.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_W9X_SUSPECT.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_UNKNOWN.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_INBOX.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_LOGO_PREMIUM.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_LOGO_STANDARD.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_UNCLASSIFIED.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_MASK.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SIGNERSCORE_SIGNED_MASK.html ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-rank-information-in-the-setupapi-log ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/allsigningequal-group-policy ; https://learn.microsoft.com/en-us/archive/blogs/embedded/diagnosis-of-driver-setup-issues-in-windows-embedded-standard-7-part-2 ; https://community.osr.com/t/pnputil-signerscore/59956

## Q1c [verified]
Q: Feature score (FeatureScore directive) and its default
A: The GG byte. It is set by FeatureScore=xx, which is honoured only when placed directly in the [DDInstall] section (Windows Vista and later). The value is a single-byte hex number from 0x00 to 0xFF, and the feature score is featurescore × 0x10000. If the directive is absent, the default is 0xFF, giving 0x00FF0000 ('no preference'). Lower is better and 0x00 is best. Microsoft defines feature-score usage per device setup class; INFs should not set it unless their class gives guidance.
Notes: The doc example 'FeatureScore=xFD' gives 0x00FD0000. Locally, the inbox generic usbxhci.inf node had rank 0x00802005, so GG=0x80; GG is not always 0xFF.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/feature-score--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-featurescore-directive

## Q1d [verified]
Q: Identifier score: hardware-ID vs compatible-ID matches and the index part
A: THHH is the match-type score (T×0x1000) plus a list-position index (HHH). Index 0 is the first, most specific ID.
- T=0, range 0x0000–0x0FFF: a device hardware ID matched the INF hw-id. HHH is its index in the device's hardware-ID list.
- T=1, range 0x1000–0x1FFF: a device hardware ID matched an INF compatible ID. HHH is the device hardware-ID index.
- T=2, range 0x2000–0x2FFF: a device compatible ID matched the INF hw-id. HHH is the device compatible-ID index.
- T=3, range 0x3000–0x3FFF: compatible-to-compatible match. HHH = j + k×0x100, where j is the device compatible-ID index and k is the index within the INF entry's compatible-ID list.

An INF Models entry has only one hw-id, so its own position is always 0.
Notes: Confirmed locally on two devices:
- Rank 0x00802005: T=2, index 5, and the device's compat[5] = PCI\CC_0C0330, which equals DEVPKEY_Device_MatchingDeviceId.
- Rank 0x00FF0001: hardware ID index 1, which equals MatchingDeviceId.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifier-score--windows-vista-and-later-

## Q2 [verified]
Q: Tie-break among equal-rank drivers, special rules, and what 'How Windows selects a driver' says
A: Order: lowest rank, then most recent DriverVer date, then highest DriverVer version. If all three are equal, Windows may pick any. There is no documented in-box preference beyond the signature tier. With AllSigningEqual (on by default since Windows 7), all trusted signatures rank equally. If it is disabled, Microsoft-signed packages beat Authenticode even when they otherwise match worse.

A missing or invalid DriverVer date counts as 00/00/0000, and a DDInstall-level DriverVer overrides the one in [Version].

The selection page (Windows 10+): first install the best match from the driver store, then search DevicePath and Windows Update and replace it if something better is found. Since 1703, if a local match exists, the WU search waits for the daily scan (up to 24 h). From 1709, WU offers the best match, not necessarily the newest. From 2004, WU offers only Automatic or critical drivers automatically.
Notes: - Extension INFs (Class=Extension) do not compete with base drivers. Among those with the same ExtensionId, Windows picks by date, then version.
- Microsoft Support (KB5070538) says the driver date is descriptive and can be any date the provider chooses.
- Microsoft's log examples show inbox INFs dated 06/21/2006, so a third-party package of equal rank with a later date would win. But serviced inbox INFs can have current dates: the local usbxhci.inf was dated 2026-11-08.
- DiInstallDriver with Flags=0 and UpdateDriverForPlugAndPlayDevices without INSTALLFLAG_FORCE install only if the package is a 'better match'.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/overview-of-the-driver-selection-process ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-selects-a-driver-for-a-device ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/allsigningequal-group-policy ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-driverver-directive ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-an-extension-inf-file ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/understanding-windows-update-automatic-and-optional-rules-for-driver-distribution ; https://support.microsoft.com/help/5070538 ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-rank-information-in-the-setupapi-log

## Q3a [verified]
Q: INF TargetOSVersion decoration syntax, fields and selection rules
A: From Windows 10 1607 (build 14310+) the syntax is NT[Architecture][.[OSMajorVersion][.[OSMinorVersion][.[ProductType][.[SuiteMask][.[BuildNumber]]]]]], for example NTamd64.10.0...19041.
- Architecture: x86, ia64, amd64, arm, arm64. Non-x86 targets must be decorated since Server 2003 SP1.
- ProductType: 0x0000001 VER_NT_WORKSTATION, 0x0000002 VER_NT_DOMAIN_CONTROLLER, 0x0000003 VER_NT_SERVER.
- SuiteMask: VER_SUITE_* bits 0x1–0x400; all must match.
- BuildNumber: minimum build, evaluated only when major.minor equals the OS exactly. Windows 10 and 11 are both 10.0; Windows 11 builds are 22000, 22621, 22631, 26100.

Selection: the highest version not above the OS wins; then the closest product-type/suite match, but a specific version beats type/suite. Each Manufacturer line yields at most one section. An empty Models section excludes that OS. No match means the package is not installed.
Notes: - If no decorated section matches, Windows uses a section with a matching platform extension, or none.
- For other sections, Windows looks for .nt<arch>, then .nt, then undecorated.
- .ntarm64 is supported from Windows 10 1709; .ntarm from Windows 8.
- Models entry syntax: device-description=install-section-name,[hw-id][,compatible-id...]. At least one ID is required.
- The docs' build table ends at 26100 (24H2).
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/combining-platform-extensions-with-operating-system-versions ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-models-section ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/creating-inf-files-for-multiple-platforms-and-operating-systems

## Q3b [verified]
Q: [Version] entries: DriverVer, CatalogFile/CatalogFile.NTamd64, Provider, Class/ClassGuid, PnpLockdown
A: - Signature: "$Windows NT$" or "$Chicago$".
- Class (32 chars max) and ClassGuid: both required for PnP drivers.
- Provider=%token%: required for PnP.
- ExtensionId: only for Class=Extension with ClassGuid {e2f84ce7-8efa-411c-aa69-97454ca4cb57}.
- CatalogFile: CatalogFile=x.cat plus optional .nt, .ntx86, .ntia64, .ntamd64, .ntarm (Win8+), .ntarm64 (Win10 1709+). The decorated entry wins for its platform; the undecorated one is the fallback. Catalogs must be uncompressed and in the INF's directory. With no CatalogFile entry, the driver is treated as unsigned.
- DriverVer=mm/dd/yyyy,w.x.y.z: two-digit month and day, four-digit year, '-' allowed as separator. Each version field is 0–65534; 0.0.0.0 is invalid. Required since Windows 2000.
- PnpLockdown=0|1 (Vista+): 1 stops apps modifying CopyFiles files and is recommended; a future Windows may require it.
Notes: System-supplied INFs have no CatalogFile entry; they are validated against the system catalogs. In SP_DRVINFO_DATA_V2_W, DriverDate is a FILETIME and DriverVersion is a DWORDLONG: w = bits 63–48, x = 47–32, y = 31–16, z = 15–0. This follows Microsoft's DevCon sample (dump.cpp) and matched locally.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-version-section ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-driverver-directive ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-an-extension-inf-file

## Q3c [contradicted]
Q: Is driver package isolation required for Windows 10 2004+?
A: No source supports a Windows 10 2004 requirement.
- Isolation means files run from the driver store via DIRID 13, registry and file state are relative to HKR or OS-supplied locations, and nothing uses hard-coded paths.
- It is mandatory only for 'Windows Drivers', checked with infverif /w (/wbuild sets a minimum OS for the checks).
- Docs say it is not mandatory for desktop-only drivers.
- WHCP does not mandate full isolation, but adds isolation-related requirements starting with Windows 11 24H2.
- Driver Verifier isolation checks (verifier /rc 33 36) exist from Windows 11.
- Version 2004 only added helper APIs (GetServiceRegistryStateKey, GetServiceDirectory). The DriverData directory dates from 1803.
Notes: The page get-started-developing-windows-drivers now serves 'Windows Driver Types' (canonical URL develop/windows-driver-types).
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/driver-isolation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/validating-windows-drivers ; https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/get-started-developing-windows-drivers

## Q4a [partially_verified]
Q: Is there an official, unprivileged way to have Windows compute a candidate INF's rank for a device without installing?
A: Yes, with documented SetupAPI calls. Nothing is staged or installed:
1. SetupDiCreateDeviceInfoList and SetupDiOpenDeviceInfoW(instance ID).
2. SetupDiGetDeviceInstallParamsW.
3. Set Flags |= DI_ENUMSINGLEINF (0x00010000), FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS (0x00000800), and DriverPath = INF path (WCHAR[MAX_PATH]).
4. SetupDiSetDeviceInstallParamsW.
5. SetupDiBuildDriverInfoList(SPDIT_COMPATDRIVER = 2).
6. For each node from SetupDiEnumDriverInfoW: SetupDiGetDriverInstallParamsW gives Rank and Flags; SetupDiGetDriverInfoDetailW gives InfFileName, SectionName and the INF entry's hw-id/compat IDs (not the matched device ID).

Microsoft's DevCon drivernodes sample uses this pattern. The docs state no privilege requirement for this, whereas DiInstallDriver and DiRollbackDriver explicitly require admin.
Notes: Status is partially_verified because privilege behaviour is undocumented. A local read-only test ran in a non-elevated PowerShell + C# P/Invoke process on Windows 11 build 26200. Every call above succeeded. A DI_ENUMSINGLEINF build of the installed driver's driver-store INF returned the same Rank and date/version as the installed node.

Other details:
- When DriverPath pointed at a driver-store INF, InfFileName was reported as the published C:\Windows\INF\oemNN.inf.
- Other FlagsEx options: DI_FLAGSEX_INSTALLEDDRIVER (0x04000000) lists only the installed node; DI_FLAGSEX_RECURSIVESEARCH, APPENDDRIVERLIST and SEARCH_PUBLISHED_INFS also exist. DRIVERLIST_FROM_URL is documented as not supporting URLs.
- The alternative 'pnputil /enum-devices /drivers' (Windows 10 2004+) shows ranks only for packages already in the driver store, and the docs say to run it elevated.
- The matched device ID is not returned directly. Derive it from the rank's T/HHH fields plus DEVPKEY_Device_HardwareIds/CompatibleIds.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdibuilddriverinfolist ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_devinstall_params_w ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_drvinstall_params ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdigetdriverinstallparamsw ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_drvinfo_detail_data_w ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_drvinfo_data_v2_w ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devcon-drivernodes ; https://raw.githubusercontent.com/microsoft/Windows-driver-samples/main/setup/devcon/dump.cpp ; https://raw.githubusercontent.com/microsoft/Windows-driver-samples/main/setup/devcon/cmds.cpp ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DI_ENUMSINGLEINF.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DI_FLAGSEX_ALLOWEXCLUDEDDRVS.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.SPDIT_COMPATDRIVER.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DI_FLAGSEX_INSTALLEDDRIVER.html ; https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-diinstalldriverw ; https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-dirollbackdriver

## Q4b [partially_verified]
Q: Caveats: when signatures are verified, catalog placement, DNF_* flags
A: - During Build Driver List, SetupAPI checks the INF's hash against the catalog in the INF's folder. Microsoft's log shows _VERIFY_FILE_SIGNATURE with Catalog = <INF dir>\delta.cat, followed by 'Signer Score - WHQL'.
- It then sets DNF_INF_IS_SIGNED (0x00002000) for WHQL, inbox or Authenticode, and DNF_AUTHENTICODE_SIGNED (0x00020000) for Authenticode. Other flags: DNF_INSTALLEDDRIVER 0x00040000, DNF_INBOX_DRIVER 0x00100000, DNF_EXCLUDEFROMLIST 0x4, DNF_COMPATIBLE_DRIVER 0x40.
- At this point only the INF is checked. All package files are validated when the package is staged into the driver store (install time, admin).
- Local tests: a modified INF lost DNF_INF_IS_SIGNED and ranked 0x80FF0001. An unmodified INF with no .cat beside it was still 'signed', because the same INF was in an already-installed catalog.
- SetupVerifyInfFileW returns SP_INF_SIGNER_INFO_V2_W.SignerScore: 0x0D000005 for WHQL, 0x0D000003 for inbox. It failed with 0x80092003 when the named catalog was missing.
Notes: - The SignerScore field's semantics are undocumented; the values above are what the local test returned.
- A modified INF with its original .cat beside it failed with 0x800B0100 (TRUST_E_NOSIGNATURE).
- With Authenticode signatures, SetupVerifyInfFile returns FALSE with ERROR_AUTHENTICODE_TRUSTED_PUBLISHER or ERROR_AUTHENTICODE_TRUST_NOT_ESTABLISHED.
- The ExcludeFromSelect behaviour differed from the docs; see risks_and_unknowns.
- Microsoft's Windows Embedded Standard 7 log shows that DIF_SELECTBESTCOMPATDRV loads class-installer DLLs (e.g., sccls.dll).
Sources: https://learn.microsoft.com/en-us/archive/blogs/embedded/diagnosis-of-driver-setup-issues-in-windows-embedded-standard-7-part-2 ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-setupapi-to-verify-driver-authenticode-signatures ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_drvinstall_params ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-categories-and-driver-installation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-version-section ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_inf_signer_info_v2_w ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_INF_IS_SIGNED.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_AUTHENTICODE_SIGNED.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_INSTALLEDDRIVER.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_INBOX_DRIVER.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_EXCLUDEFROMLIST.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Devices/DeviceAndDriverInstallation/constant.DNF_COMPATIBLE_DRIVER.html ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/troubleshooting-driver-signing-installation

## Q5 [partially_verified]
Q: Is DEVPKEY_Device_DriverRank the same format as SP_DRVINSTALL_PARAMS.Rank and directly comparable?
A: Yes in practice. DEVPKEY_Device_DriverRank has key {a8b865dd-2e3d-4094-ad97-e593a70c75d6}, pid 14. It is DEVPROP_TYPE_UINT32, read-only, set by Windows, and holds the installed driver's rank. Microsoft's 'Accessing Device Driver Properties' says the pre-Vista way to get this same property is SetupDiGetDriverInstallParams → SP_DRVINSTALL_PARAMS.Rank.

In a non-elevated local test, 79 of 79 devices had a DEVPKEY value equal to the Rank of the DNF_INSTALLEDDRIVER node built with DI_FLAGSEX_INSTALLEDDRIVER. Every SS byte was 0x00.

Compare the full tuple, not rank alone: rank, then DEVPKEY_Device_DriverDate (pid 2, FILETIME), then DEVPKEY_Device_DriverVersion (pid 3, string). DEVPKEY_Device_MatchingDeviceId is pid 8 and DEVPKEY_Device_DriverInfPath is pid 5.
Notes: No doc explicitly states that the two encodings are bit-identical. The evidence is the doc's equivalence statement plus the local test. Read the property with CM_Get_DevNode_PropertyW or SetupDiGetDevicePropertyW; the local test read it without elevation.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverrank ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/accessing-device-driver-properties ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/Properties/mod.rs ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-ranks-driver-packages

## Q6a [partially_verified]
Q: How are WHQL, attestation, third-party Authenticode and unsigned packages scored?
A: - WHQL/WHCP: SIGNERSCORE_WHQL 0x0D000005. Locally, SetupVerifyInfFileW on a WHQL OEM INF returned 0x0D000005, signer 'Microsoft Windows Hardware Compatibility Publisher'.
- Inbox: 0x0D000003, signer 'Microsoft Windows'.
- Third-party Authenticode: 0x0F000000. It counts as signed only if the publisher is trusted (Trusted Publishers store). With unknown trust, admins get a prompt and standard users are silently refused; an untrusted publisher is refused.
- Unsigned: 0x80000000 with a .nt DDInstall section, 0xC0000000 without.
- With AllSigningEqual (default), all trusted signatures rank equally; observed ranks carry SS 0x00 for trusted and 0x80 for unsigned.
- Attestation: Microsoft re-signs the catalog with a SHA-2 Microsoft certificate. Its EKU is 1.3.6.1.4.1.311.10.3.5.1 (szOID_ATTEST_WHQL_CRYPTO) versus WHQL 1.3.6.1.4.1.311.10.3.5 (szOID_WHQL_CRYPTO). Its PnP signer-score category is not documented.
Notes: - Other EKU constants from windows-sys: szOID_NT5_CRYPTO 1.3.6.1.4.1.311.10.3.6, szOID_OEM_WHQL_CRYPTO 1.3.6.1.4.1.311.10.3.7, szOID_EV_WHQL_CRYPTO 1.3.6.1.4.1.311.10.3.39.
- Per Microsoft's validation page, an attested signature's Windows Hardware Driver Verification OID ends in .1, and a HLK/HCK-signed one ends in 5. The Microsoft Support page says the attested EKU text is 'Windows Hardware Driver Attested Verification'.
- PnP install requires the catalog to be signed; 64-bit kernel-mode code signing adds load-time rules.
- Windows 10 in S mode, and architectures other than x86/amd64, require WHQL-signed catalogs.
Sources: https://learn.microsoft.com/en-us/previous-versions//ff552248(v=vs.85)?redirectedfrom=MSDN ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-categories-and-driver-installation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-rank-information-in-the-setupapi-log ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/allsigningequal-group-policy ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-validate ; https://learn.microsoft.com/en-us/troubleshoot/windows-server/setup-upgrade-and-drivers/support-policy-third-party-kernel-level-attestation ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/Cryptography/mod.rs ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later- ; https://community.osr.com/t/pnputil-signerscore/59956

## Q6b [verified]
Q: Kernel-mode signing requirements on Windows 10 1607+ and Windows 11 with Secure Boot on; cross-signing expiry
A: - Windows 10 1607+ loads new kernel-mode drivers only if Microsoft signed them via Hardware Dev Center (HLK/WHCP or attestation).
- Cross-signed drivers are still allowed if the PC was upgraded from a release before 1607, Secure Boot is off, or the end-entity certificate was issued before 2015-07-29 and chains to a supported cross-signed CA.
- With Secure Boot on (1607+ and 1803+), SHA2 signatures must chain to Microsoft Root Authority 2010, Microsoft Root Certificate Authority or Microsoft Root Authority.
- Most cross-certificates expired in July 2021, all are now expired, cross-signing is no longer accepted, and Microsoft is the sole source of production kernel signatures.
- Windows 11: the vulnerable-driver blocklist has been on by default since the 2022 update, and HVCI is on by default on most new devices.
- From April 2026 (11 24H2/25H2/26H1, Server 2025), trust for cross-signed-program drivers is removed: evaluation runs 250 h plus 3 restarts (2 on Server), with an allow list. Event 3076 means audited and 3077 means blocked.
Notes: - The Microsoft blog was published 2026-03-26 and last updated 2026-10-22 (v3.0). The uptime threshold rose from 100 h to 250 h with the June 9, 2026 (6B) release.
- An App Control policy can override the new kernel policy; it must be signed by an authority in the Secure Boot PK or KEK.
- To check status, run 'citool -lp -json' as admin.
- Boot-start drivers need an embedded signature.
- When a cross-signed boot driver is not blocked under the 1607 rules, the Program Compatibility Assistant removes it.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/deprecation-of-software-publisher-certificates-and-commercial-release-certificates ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings ; https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules ; https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818 ; https://support.microsoft.com/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443

## Q6c [verified]
Q: Attestation-signing restrictions (current docs)
A: Attestation signing is now documented as 'for testing scenarios':
- It needs an EV certificate and no HLK testing.
- Drivers cannot be published to Windows Update for retail audiences; only CoDev and Test Registry Key / Surface SSRK options are allowed.
- It works only on Windows 10 Desktop and later, and Windows Server 2016+ does not accept it.
- Attested drivers are not 'Windows Certified' and DUA does not support them.
- Microsoft replaces the submitted catalog with its own SHA-2-signed one.
- WDAC can require at least attestation signing.
- The kernel signing page still lists attestation as a valid way to meet the 1607+ load rule.
Notes: The driver-signing-offerings page is dated 2026-03-23. Neither the 2026 kernel-policy blog nor the Windows Driver Policy support page mentions attestation-signed drivers.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later-

## DESIGN IMPLICATIONS
- Let Windows compute the ranks. The unelevated scanner should run the SetupAPI sequence on each extracted candidate INF: SetupDiOpenDeviceInfoW → Get/SetDeviceInstallParamsW (DI_ENUMSINGLEINF 0x00010000, DI_FLAGSEX_ALLOWEXCLUDEDDRVS 0x00000800, DriverPath) → SetupDiBuildDriverInfoList(SPDIT_COMPATDRIVER=2) → SetupDiEnumDriverInfoW / SetupDiGetDriverInstallParamsW / SetupDiGetDriverInfoDetailW. Take each candidate's best node as min rank, then newest date, then highest version. Do not reimplement INF matching, decoration rules or FeatureScore in Rust.
- Get the installed baseline without elevation via CM_Get_DevNode_PropertyW: DEVPKEY_Device_DriverRank {a8b865dd-2e3d-4094-ad97-e593a70c75d6}/14, DriverDate /2, DriverVersion /3, DriverInfPath /5 and MatchingDeviceId /8. Cross-checking is optional: SetupDi with DI_FLAGSEX_INSTALLEDDRIVER (0x04000000) returns the same rank.
- Classify each candidate into three outcomes: (a) 'Windows-preferred update' when the rank is lower, or equal rank with a newer date, or equal rank and date with a higher version; (b) 'newer but outranked', which would need DIIRFLAG_FORCE_INF or INSTALLFLAG_FORCE and explicit extra consent, and may later be replaced by PnP or Windows Update; (c) not an update. Do not equate a newer version with a better driver: date beats version, and both are provider-chosen.
- Never offer a node with (rank & 0xF0000000) != 0, i.e. unsigned. Treat DNF_INF_IS_SIGNED and DNF_AUTHENTICODE_SIGNED as preliminary: they cover only the INF and can be satisfied by an already-installed catalog. Run our own verification before marking anything 'verified':
- SetupVerifyInfFileW, for SignerScore, signer name and catalog path.
- WinVerifyTrust on the .cat (pick CatalogFile.ntamd64 or .ntarm64 over CatalogFile).
- A hash of every package file checked against the catalog.
- The EKU check: 1.3.6.1.4.1.311.10.3.5 for WHQL/WHCP, 1.3.6.1.4.1.311.10.3.5.1 for attestation, which should be labelled 'Microsoft-signed, not certified'.
- For kernel-mode packages, require a Microsoft (Hardware Dev Center) signature chain. Block third-party-only or cross-signed kernel drivers, because they will not load on 1607+ with Secure Boot or under the 2026 kernel trust policy. After install, read the Code Integrity Operational log (events 3076/3077) and the device problem code (52 = unsigned) to detect load failures and offer rollback.
- Extract each candidate package into its own short directory, keeping the .cat next to the INF. DriverPath is WCHAR[MAX_PATH=260], so long paths will fail. Never point DriverPath at an untrusted directory without DI_ENUMSINGLEINF.
- In the scanner, avoid SetupDiCallClassInstaller(DIF_SELECTBESTCOMPATDRV), because it loads class-installer DLLs in-process. Use only the list-building and query APIs, and implement the min-rank/date/version selection in Rust.
- Install path, run in a separate elevated helper only after user confirmation and a restore point:
- DiInstallDriverW with Flags=0, or UpdateDriverForPlugAndPlayDevicesW without INSTALLFLAG_FORCE, so Windows itself enforces 'better match only'. ERROR_NO_MORE_ITEMS means it was not better.
- Both need admin and return ERROR_ACCESS_DENIED otherwise.
- Rollback: DiRollbackDriver is admin-only and keeps at most one backup driver, set only after a successful, working install. Also record the published oemNN.inf so a failed update can be removed with pnputil /delete-driver /uninstall.
- Treat extension INFs (Class=Extension, ClassGuid {e2f84ce7-8efa-411c-aa69-97454ca4cb57}) separately. They do not compete on rank; among INFs with the same ExtensionId, Windows picks by DriverVer date, then version.
- Show users the decoded rank as signature tier / feature score / match type plus the matched device ID, derived from the T/HHH fields and the device's HardwareIds/CompatibleIds. This explains why Windows would or would not choose a candidate.
- Rust bindings: windows-sys 0.101.0 modules Win32::Devices::DeviceAndDriverInstallation (SetupDi*, DNF_*, DI_*, SIGNERSCORE_*), Win32::Devices::Properties (DEVPKEY_*) and Win32::Security::Cryptography (szOID_*). Cargo features: Win32_Devices_DeviceAndDriverInstallation, Win32_Devices_Properties, Win32_Foundation, Win32_Security_Cryptography, Win32_Security_WinTrust, Win32_System_Restore.

## RISKS/UNKNOWNS
- Privilege behaviour of SetupDiBuildDriverInfoList and SetupVerifyInfFileW is undocumented. It was confirmed only empirically on one Windows 11 build (26200), non-elevated. Re-test on Windows 10 22H2 and with a true standard (non-admin) account.
- The documented SIGNERSCORE values (0x0D…/0x0F…) do not match observed ranks, which show SS=0x00 for trusted signers under the default AllSigningEqual policy. Rank behaviour with AllSigningEqual disabled was not tested.
- The PnP signer-score category for attestation-signed packages is undocumented. Whether attestation-signed kernel drivers keep kernel trust under the April 2026 policy is also unverified; Microsoft's posts mention only WHCP versus cross-signed.
- DNF_INF_IS_SIGNED can be set without the package's own catalog if an identical INF is in an installed catalog (local observation). It covers only the INF; per Microsoft docs, full-file validation happens only at staging.
- DI_FLAGSEX_ALLOWEXCLUDEDDRVS: the docs say it is required for PnP drivers, but locally a compat list still returned an ExcludeFromSelect node flagged DNF_EXCLUDEFROMLIST (0x4) without it. Behaviour may differ by OS version, so always set it.
- The installed DEVPKEY_Device_DriverRank is computed at install time and could drift from a fresh SetupDi computation after OS servicing. No drift was seen on 79 local devices.
- Signing docs conflict for pre-2015 cross-signed certificates. The Driver Signing Policy exceptions have no version cap, while the Driver Signing Options table says 'No (as of Windows 10 1809)'. Per-machine evaluation or enforcement state of the 2026 kernel trust policy needs admin to query (citool -lp -json).
- Windows Update can later replace an app-installed driver, either because it outranks it or through Automatic driver delivery. WU also uses CHID targeting, which is not visible in PnP rank, so an app-installed driver may not persist.
- DriverVer dates are provider-chosen and descriptive, so the date-before-version tie-break can prefer an older build. The TargetOSVersion build table in the docs stops at 26100, so newer builds rely on the general rules only.
