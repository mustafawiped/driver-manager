# verify_install: Package verification, installation, restore points, rollback, extraction and elevation for a Tauri 2 + Rust driver updater on Windows 10/11 x64

## Q1a [verified]
Q: How do I verify an Authenticode-signed .exe/.cab with WinVerifyTrust (WINTRUST_ACTION_GENERIC_VERIFY_V2 + WINTRUST_FILE_INFO), and which flags, state actions and UI choice should I use?
A: Call WinVerifyTrust(hwnd = INVALID_HANDLE_VALUE (no interactive user), &WINTRUST_ACTION_GENERIC_VERIFY_V2 {00AAC56B-CD44-11D0-8CC2-00C04FC295EE}, &WINTRUST_DATA). Set dwUnionChoice = WTD_CHOICE_FILE (1) with WINTRUST_FILE_INFO {cbStruct, pcwszFilePath, hFile, pgKnownSubject}. Set dwUIChoice = WTD_UI_NONE (2), fdwRevocationChecks = WTD_REVOKE_WHOLECHAIN (1) or WTD_REVOKE_NONE (0), and dwStateAction = WTD_STATEACTION_VERIFY (1). Always call again with WTD_STATEACTION_CLOSE (2). The return is a LONG and only 0 means trusted; failures include TRUST_E_NOSIGNATURE, TRUST_E_EXPLICIT_DISTRUST, TRUST_E_SUBJECT_NOT_TRUSTED and CRYPT_E_SECURITY_SETTINGS. dwProvFlags bits: WTD_REVOCATION_CHECK_END_CERT 0x20, WTD_REVOCATION_CHECK_CHAIN 0x40, WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT 0x80, WTD_HASH_ONLY_FLAG 0x200, WTD_USE_DEFAULT_OSVER_CHECK 0x400, WTD_LIFETIME_SIGNING_FLAG 0x800, WTD_CACHE_ONLY_URL_RETRIEVAL 0x1000, WTD_DISABLE_MD2_MD4 0x2000, WTD_MOTW 0x4000.
Notes: Doc quote: 'To ensure the WinVerifyTrust function does not attempt any network retrieval when verifying code signatures, WTD_CACHE_ONLY_URL_RETRIEVAL must be set in the dwProvFlags parameter.' WTD_SAFER_FLAG 0x100 is not supported. dwUIContext is WTD_UICONTEXT_EXECUTE 0 or WTD_UICONTEXT_INSTALL 1. Microsoft's sample says GENERIC_VERIFY_V2 accepts 'a code signing EKU or no EKU', so check publisher and EKU yourself. EnableCertPaddingCheck=1 under HKLM\Software\Microsoft\Cryptography\Wintrust\Config can produce TRUST_E_SUBJECT_NOT_TRUSTED; it does not affect catalog-signed PE files. The PE Authenticode hash skips the checksum and the Certificate Table. windows-rs also defines WTD_CODE_INTEGRITY_DRIVER_MODE = 32768, which is undocumented. WINTRUST_DATA is marked 'may be altered or unavailable in subsequent versions'.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust ; https://learn.microsoft.com/en-us/windows/win32/seccrypto/example-c-program--verifying-the-signature-of-a-pe-file ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/WinTrust/mod.rs ; https://learn.microsoft.com/en-us/windows/win32/secbp/understanding-pe-signatures

## Q1a-revoke [contradicted]
Q: Is WTD_REVOKE_WHOLECHAIN a dwProvFlags flag, as the question assumes?
A: No. WTD_REVOKE_NONE (0) and WTD_REVOKE_WHOLECHAIN (1) are the documented values of WINTRUST_DATA.fdwRevocationChecks, a separate field. Revocation-scope bits that do belong in dwProvFlags are WTD_REVOCATION_CHECK_END_CERT 0x20, WTD_REVOCATION_CHECK_CHAIN 0x40 and WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT 0x80. WTD_CACHE_ONLY_URL_RETRIEVAL (0x1000) is a dwProvFlags bit; the docs say it must be set to make sure WinVerifyTrust does no network retrieval.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/WinTrust/mod.rs

## Q1b [partially_verified]
Q: How do I verify the signature of a standalone .cat file itself?
A: SignTool documents signing catalog files through a registered SIP, so verify the .cat as a file. Use WinVerifyTrust with WTD_CHOICE_FILE (pcwszFilePath = the .cat) and either WINTRUST_ACTION_GENERIC_VERIFY_V2 or DRIVER_ACTION_VERIFY {F750E6C3-38EE-11D1-85E5-00C04FC295EE}. Softpub.h describes the latter as 'Verify the authenticity of a Windows Hardware Quality Labs (WHQL) signed driver. This is an Authenticode add-on policy provider.' SignTool verify uses the Windows Driver Verification Policy unless /pa is given; /kp selects the x64 kernel-mode driver signing policy. CryptCATOpen's CRYPTCAT_OPEN_VERIFYSIGHASH checks only the signature, not the certificates, so it is not a trust decision. As an OS cross-check, SetupVerifyInfFileW(InfName, AltPlatformInfo, PSP_INF_SIGNER_INFO_W) returns TRUE for WHQL or system-signed packages. Authenticode-only packages fail with ERROR_AUTHENTICODE_TRUSTED_PUBLISHER or ERROR_AUTHENTICODE_TRUST_NOT_ESTABLISHED, but CatalogFile and DigitalSigner are still filled in.
Notes: No Microsoft page shows WTD_CHOICE_FILE applied to a .cat. The DRIVER_VER_INFO page (DRIVER_ACTION_VERIFY policy data) returned 404, so its OS-version semantics are unverified.
Sources: https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatopen ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/WinTrust/mod.rs ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-setupapi-to-verify-driver-authenticode-signatures ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew

## Q1c [verified]
Q: How do I check that a file is a member of a catalog (WINTRUST_CATALOG_INFO + CryptCATAdminAcquireContext2 / CryptCATAdminCalcHashFromFileHandle2 / CryptCATOpen / CryptCATGetMemberInfo)?
A: 1) CryptCATAdminAcquireContext2(&hCatAdmin, &DRIVER_ACTION_VERIFY, L"SHA256" (BCRYPT_SHA256_ALGORITHM), NULL, 0). Windows 8+. A NULL algorithm uses the OS default, which per the docs 'In Windows 8 ... is SHA1'. An unknown algorithm gives NTE_BAD_ALGID. 2) CryptCATAdminCalcHashFromFileHandle2(hCatAdmin, hFile, &cbHash, pbHash, 0); call first with pbHash = NULL to get the size. 3) pcwszMemberTag is the hash as a hex string (MakeCat: the hash 'in ASCII string form'). 4) Optional: CryptCATOpen(path, CRYPTCAT_OPEN_EXISTING, 0, CRYPTCAT_VERSION_1 0x100 or CRYPTCAT_VERSION_2 0x200, 0), then CryptCATGetMemberInfo(hCat, tag) (NULL means not a member; do not free the result), then CryptCATClose. 5) Call WinVerifyTrust with WTD_CHOICE_CATALOG (2) and WINTRUST_CATALOG_INFO {cbStruct, dwCatalogVersion, pcwszCatalogFilePath, pcwszMemberTag, pcwszMemberFilePath, hMemberFile, pbCalculatedFileHash, cbCalculatedFileHash, pcCatalogContext, hCatAdmin}. The docs say hCatAdmin 'can be zero only for a SHA1 file hash'. Finish with CryptCATAdminReleaseContext.
Notes: The opened pages do not state whether member tags are upper- or lower-case hex; test with real catalogs. The pages for the *2 functions say 'This function has no associated import library' (use LoadLibrary/GetProcAddress on Wintrust.dll), yet their requirements tables list Wintrust.lib. That pwszHashAlgorithm takes CNG identifiers is inferred from the documented 'SHA1' default. BCRYPT_SHA256_ALGORITHM = L"SHA256" and BCRYPT_SHA1_ALGORITHM = L"SHA1" (Bcrypt.h) are verified.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatadminacquirecontext2 ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatadmincalchashfromfilehandle2 ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatopen ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatgetmemberinfo ; https://learn.microsoft.com/en-us/windows/win32/seccrypto/makecat ; https://learn.microsoft.com/en-us/windows/win32/seccng/cng-algorithm-identifiers

## Q1d [verified]
Q: How do I extract the signer certificate and its EKUs (WTHelperProvDataFromStateData, WTHelperGetProvSignerFromChain, CertGetEnhancedKeyUsage)?
A: After the VERIFY call and before CLOSE: CRYPT_PROVIDER_DATA* pData = WTHelperProvDataFromStateData(wtd.hWVTStateData), then CRYPT_PROVIDER_SGNR* pSgnr = WTHelperGetProvSignerFromChain(pData, 0 /*idxSigner*/, FALSE /*fCounterSigner*/, 0 /*idxCounterSigner*/). Use fCounterSigner = TRUE for the timestamp countersigner. Take the leaf certificate from the signer's chain; WTHelperGetProvCertFromChain exists in windows-rs, but its doc page was not opened. Read the EKUs with CertGetEnhancedKeyUsage(pCertContext, 0 | CERT_FIND_EXT_ONLY_ENHKEY_USAGE_FLAG | CERT_FIND_PROP_ONLY_ENHKEY_USAGE_FLAG, pUsage, &cb) from Crypt32.dll. If cUsageIdentifier == 0, GetLastError() == CRYPT_E_NOT_FOUND means valid for all uses and 0 means no valid uses. windows-rs gates both WTHelper functions on Win32_Foundation + Win32_Security_Cryptography_Catalog + Win32_Security_Cryptography_Sip. WinVerifyTrust itself needs only Win32_Foundation.
Notes: WTHelper* pages are marked 'may be altered or unavailable' and point to CertGetCertificateChain/CertVerifyCertificateChainPolicy as alternatives. CRYPT_PROVIDER_SGNR field names were not verified. The module feature name Win32_Security_WinTrust is inferred from the module path.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-wthelperprovdatafromstatedata ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-wthelpergetprovsignerfromchain ; https://learn.microsoft.com/en-us/windows/win32/api/wincrypt/nf-wincrypt-certgetenhancedkeyusage ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/WinTrust/mod.rs

## Q1e [verified]
Q: What are the EKU OIDs for WHQL (1.3.6.1.4.1.311.10.3.5?), attested (1.3.6.1.4.1.311.10.3.5.1?) and related signing?
A: Both are confirmed.
- szOID_WHQL_CRYPTO = 1.3.6.1.4.1.311.10.3.5, 'Windows Hardware Driver Verification' (XCN_OID_WHQL_CRYPTO).
- szOID_ATTEST_WHQL_CRYPTO = 1.3.6.1.4.1.311.10.3.5.1, 'Windows Hardware Driver Attested Verification'. Microsoft: an OID ending in 5 means not attestation-signed, and 'If the driver is attestation signed, the OID ends with a 1'.
- szOID_NT5_CRYPTO = 1.3.6.1.4.1.311.10.3.6, Windows System Component Verification (SignTool /uw).
- szOID_OEM_WHQL_CRYPTO = 1.3.6.1.4.1.311.10.3.7; szOID_EMBEDDED_NT_CRYPTO = 1.3.6.1.4.1.311.10.3.8.
- szOID_KP_KERNEL_MODE_CODE_SIGNING = 1.3.6.1.4.1.311.61.1.1; szOID_PKIX_KP_CODE_SIGNING = 1.3.6.1.5.5.7.3.3; the EKU extension itself is 2.5.29.37.
Attestation-signed drivers are not Windows Certified, cannot go to Windows Update for retail audiences, and are only for Windows 10/11 desktop editions. Windows Server 2016+ loads only dashboard-signed drivers that pass HLK.
Notes: Two more OIDs come only from an OpenSSL issue (partially verified): 1.3.6.1.4.1.311.10.3.39 'Windows Hardware Driver Extended Verification' and 1.3.6.1.4.1.311.61.5.1 'HAL Extension'. Contradiction: Microsoft's CERTENROLL_OBJECTID page lists XCN_OID_NT5_CRYPTO as 1.3.6.1.4.1.311.10.3.7, while windows-rs and SignTool give 1.3.6.1.4.1.311.10.3.6; the page is likely wrong. szOID_DRM = 1.3.6.1.4.1.311.10.5.1.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-validate ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation ; https://learn.microsoft.com/en-us/troubleshoot/windows-server/setup-upgrade-and-drivers/support-policy-third-party-kernel-level-attestation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings ; https://learn.microsoft.com/en-us/windows/win32/api/certenroll/ne-certenroll-certenroll_objectid ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Security/Cryptography/mod.rs ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Security/Cryptography/constant.szOID_WHQL_CRYPTO.html ; https://docs.rs/windows-sys/latest/windows_sys/Win32/Security/Cryptography/constant.szOID_ATTEST_WHQL_CRYPTO.html ; https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool ; https://github.com/openssl/openssl/issues/20791

## Q1f [verified]
Q: SHA1 vs SHA256 catalog member tags: which applies when?
A: MakeCat CatalogVersion=1 produces CRYPTCAT_VERSION_1 (0x100) catalogs with SHA1 member hashes. CatalogVersion=2 (0x200) requires HashAlgorithms=SHA256 and is not supported on Windows 7 and earlier. Hash members with a CryptCATAdmin context of the catalog's algorithm; hCatAdmin may be 0 only for SHA1. Catalog verification loads a SIP only for PE and CAB files; 'Other file types are signed and validated using a flat file hash'. The PE SIP hash excludes the checksum and the Certificate Table, so the catalog tag of a .sys or .dll is not a plain SHA-256 of the file. Dashboard and attestation signing 'Create and sign a new catalog file with an SHA-2 Microsoft certificate'. Approach: try a SHA256 context first, then SHA1 for v1 catalogs.
Notes: MakeCat says attribute flag 0x01000000 'will not be replicated to SHA1 entries in a CatalogVersion 2 catalog'. That implies v2 catalogs can also hold SHA1 entries (an inference). SignTool verify supports /hash {SHA1|SHA256}.
Sources: https://learn.microsoft.com/en-us/windows/win32/seccrypto/makecat ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info ; https://learn.microsoft.com/en-us/windows/win32/secbp/understanding-pe-signatures ; https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation ; https://learn.microsoft.com/en-us/answers/questions/596496/makecat-sha256-in-windows-is-different-than-expect

## Q2a [verified]
Q: What is the exact pnputil syntax and minimum Windows version per command?
A: Windows 10 1607+:
- `pnputil /add-driver <filename.inf | *.inf> [/subdirs] [/install] [/reboot]`
- `/delete-driver <oem#.inf> [/uninstall] [/force] [/reboot]`
- `/export-driver <oem#.inf | *> <target directory>`
- `/enum-drivers`, with `[/class <name|GUID>]` from Win11 21H2 and `[/files]` from Win11 22H2

`/enum-devices` (Windows 10 1903+) options by version:
- 1903: /connected, /disconnected, /instanceid, /class, /problem [<code>], /relations
- 2004: /drivers
- Win11 21H2: /bus, /deviceids, /services, /stack, /interfaces, /properties
- Win11 22H2: /deviceid, /resources

Other commands:
- 2004: /scan-devices, /disable-device, /enable-device, /restart-device, /remove-device
- 1903: /enum-interfaces
- Win11 22H2: /enum-classes
- Win11 23H2: /enum-containers, /enum-devicetree

The legacy forms -a [-i], -d [-f] and -e still exist.
Notes: PnPUtil has shipped in System32 since Vista. A Microsoft driver-inventory example uses /enum-drivers /devices, which is not on the syntax page.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil ; https://learn.microsoft.com/en-us/windows-hardware/drivers/driversecurity/create-a-driver-inventory

## Q2b [partially_verified]
Q: Does pnputil support /format xml|csv, and from which version?
A: The syntax page documents `/format <txt | xml | csv>` and `/output-file [<filename>]` only under /enum-containers (Windows 11 23H2). Microsoft's driver-inventory guidance shows `pnputil /enum-drivers /files /format CSV /output-file MyDriverFileInventory.CSV` and `pnputil /enum-drivers /devices /format xml`. It also warns: 'Don't use scripts to process the default output or the 'text' /format option since that output can change and is localized.' No Microsoft page gives the minimum build for /format on /enum-drivers or /enum-devices.
Notes: Community snippets seen only in search results (not opened, not primary) suggest /format on /enum-devices may need Windows 11 24H2 (build 26100). Treat this as unverified and feature-detect at runtime.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://learn.microsoft.com/en-us/windows-hardware/drivers/driversecurity/create-a-driver-inventory

## Q2c [verified]
Q: What are pnputil's exit codes?
A: Documented exit codes:
- 0 ERROR_SUCCESS
- 259 ERROR_NO_MORE_ITEMS: 'No devices match the supplied driver or the target device is already using a better or newer driver'
- 3010 ERROR_SUCCESS_REBOOT_REQUIRED
- 1641 ERROR_SUCCESS_REBOOT_INITIATED (with /reboot)

Microsoft recommends `pnputil /add-driver <inf> /install` with one INF per call so the exit code can be acted on. Details are logged to %windir%\inf\setupapi.dev.log.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-return-values ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-examples

## Q2d [verified]
Q: Does /install only install a better match, and does pnputil need admin?
A: Yes, /install only applies a better match. `/add-driver <inf> /install` stages the package in the driver store and installs it on matching present devices only when it is the highest-ranked driver: 'If the driver is not the highest ranked driver on the system, PnPUtil will not force it onto the device' (exit code 259). PnPUtil has no force-install option; forcing needs DiInstallDriverW with DIIRFLAG_FORCE_INF, UpdateDriverForPlugAndPlayDevicesW with INSTALLFLAG_FORCE, or DiInstallDevice. Admin is required: 'Administrator rights are required for most PnPUtil commands', and Microsoft's examples run it from an elevated (Run as Administrator) prompt.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-examples ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax

## Q3a [verified]
Q: How does DiInstallDriverW behave (DIIRFLAG_* flags, admin, reboot)?
A: Signature: BOOL DiInstallDriverW(HWND hwndParent, LPCWSTR InfPath, DWORD Flags, PBOOL NeedReboot); newdev.h / Newdev.dll, Vista+. With Flags = 0 it preinstalls the package into the driver store and installs it on present devices only where it is a better match. DIIRFLAG_FORCE_INF (0x2) installs regardless of rank; the docs caution it can replace a more compatible or newer driver. DIIRFLAG_INSTALL_AS_SET (0x40, Windows 10 1709+) treats InfPath as a directory, stages the packages and applies them at the next shutdown; FORCE_INF is then ignored. It returns TRUE once the package is preinstalled, even if no device was updated. Errors: ERROR_ACCESS_DENIED (caller not an Administrator), ERROR_FILE_NOT_FOUND, ERROR_INVALID_FLAGS, ERROR_IN_WOW64 (32-bit caller on 64-bit Windows). With NeedReboot = NULL the system prompts for a restart itself; with a pointer, the caller must handle it.
Notes: windows-rs also defines undocumented flags: DIIRFLAG_HW_USING_THE_INF 0x4, DIIRFLAG_HOTPATCH 0x8, DIIRFLAG_NOBACKUP 0x10, DIIRFLAG_PRE_CONFIGURE_INF 0x20. Do not use them.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-diinstalldriverw ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

## Q3b [verified]
Q: How does UpdateDriverForPlugAndPlayDevicesW behave (INSTALLFLAG_FORCE)?
A: Signature: BOOL UpdateDriverForPlugAndPlayDevicesW(HWND hwndParent, LPCWSTR HardwareId, LPCWSTR FullInfPath, DWORD InstallFlags, PBOOL bRebootRequired); Windows 2000+. By default it installs only if the INF's driver beats both the current driver and the drivers in %SystemRoot%\inf. Flags:
- INSTALLFLAG_FORCE (0x1) installs 'whether better drivers already exist' and can put an older driver over a newer one.
- INSTALLFLAG_READONLY (0x2).
- INSTALLFLAG_NONINTERACTIVE (0x4) returns FALSE instead of showing UI; the device may be left in an indeterminate state.
TRUE means at least one device was updated. Errors: ERROR_NO_MORE_ITEMS (not a better match and no FORCE), ERROR_NO_SUCH_DEVINST (no present device with that hardware ID), ERROR_FILE_NOT_FOUND, ERROR_INVALID_FLAGS, ERROR_IN_WOW64. It sends IRP_MN_QUERY_REMOVE_DEVICE; if that fails, a reboot is needed.
Notes: This page does not state an admin requirement explicitly. The sibling Di* APIs return ERROR_ACCESS_DENIED to non-admins, so call it from the elevated helper.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-updatedriverforplugandplaydevicesw

## Q3c [verified]
Q: How does DiInstallDevice work?
A: Signature: BOOL DiInstallDevice(HWND hwndParent, HDEVINFO DeviceInfoSet, PSP_DEVINFO_DATA DeviceInfoData, PSP_DRVINFO_DATA DriverInfoData, DWORD Flags, PBOOL NeedReboot); Vista+. It installs a driver that is already in the driver store on one specific device. With DriverInfoData = NULL it picks the best-ranked store driver. To install a particular driver, pass an SP_DRVINFO_DATA obtained via SetupDiOpenDeviceInfo, SetupDiBuildDriverInfoList and SetupDiEnumDriverInfo. Flags: DIIDFLAG_SHOWSEARCHUI 0x1, DIIDFLAG_NOFINISHINSTALLUI 0x2, DIIDFLAG_INSTALLNULLDRIVER 0x4, DIIDFLAG_INSTALLCOPYINFDRIVERS 0x8. Errors: ERROR_ACCESS_DENIED (Administrator required), ERROR_INVALID_FLAGS, ERROR_IN_WOW64.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-diinstalldevice

## Q3d [verified]
Q: How does DiRollbackDriver work (ROLLBACK_FLAG_NO_UI, which backup, limits)?
A: Signature: BOOL DiRollbackDriver(HDEVINFO DeviceInfoSet, PSP_DEVINFO_DATA DeviceInfoData, HWND hwndParent, DWORD Flags, PBOOL NeedReboot); Vista+. Flags is 0 or ROLLBACK_FLAG_NO_UI (0x1). It reinstalls the device's backup driver regardless of rank. 'Windows maintains at most one backup driver for a device.' Windows sets a backup only after a driver installs successfully and the device works correctly. The replaced package is removed from the store unless it is inbox or used by other devices. ERROR_NO_MORE_ITEMS means no backup driver is set. Other errors: ERROR_ACCESS_DENIED (Administrator required), ERROR_IN_WOW64.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-dirollbackdriver

## Q3e [verified]
Q: How does DiUninstallDriverW work, and what is its minimum version?
A: Signature: BOOL DiUninstallDriverW(HWND hwndParent, LPCWSTR InfPath, DWORD Flags, PBOOL NeedReboot); minimum client Windows 10 version 1703. It moves devices using the package to their next-best matching driver (or the null driver) and removes the package from the driver store. DIURFLAG_NO_REMOVE_INF (0x1) keeps the package in the store; DIURFLAG_RESERVED is 0x2. Administrator is required (ERROR_ACCESS_DENIED otherwise). The CLI equivalent is `pnputil /delete-driver oemNN.inf /uninstall`. windows-rs links all newdev functions from newdev.dll behind Win32_Foundation.
Notes: The module feature name Win32_Devices_DeviceAndDriverInstallation is inferred from the module path.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-diuninstalldriverw ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax

## Q4a [verified]
Q: How do I call SRSetRestorePointW, and what are the RESTOREPOINTINFOW values?
A: Signature: BOOL SRSetRestorePointW(PRESTOREPOINTINFOW pRestorePtSpec, PSTATEMGRSTATUS pSMgrStatus); srrestoreptapi.h, SrClient.dll; minimum server 'None supported'. Do not use load-time linking: call LoadLibraryW(L"srclient.dll") and GetProcAddress("SRSetRestorePointW"). First call CoInitializeEx and CoInitializeSecurity, allowing NetworkService, LocalService and System. The sample uses SDDL O:BAG:BAD:(A;;0x1;;;LS)(A;;0x1;;;NS)(A;;0x1;;;PS)(A;;0x1;;;SY)(A;;0x1;;;BA), RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IDENTIFY and EOAC_DISABLE_AAA | EOAC_NO_CUSTOM_MARSHAL. RESTOREPOINTINFOW is {dwEventType, dwRestorePtType, llSequenceNumber (0 when beginning), szDescription[MAX_DESC_W = 256]}. Event types: BEGIN_SYSTEM_CHANGE 100, END_SYSTEM_CHANGE 101, BEGIN_NESTED_SYSTEM_CHANGE 102, END_NESTED_SYSTEM_CHANGE 103. Restore point types: APPLICATION_INSTALL 0, APPLICATION_UNINSTALL 1, DEVICE_DRIVER_INSTALL 10, MODIFY_SETTINGS 12, CANCELLED_OPERATION 13. To cancel, send END_SYSTEM_CHANGE + CANCELLED_OPERATION with the returned sequence number, or call SRRemoveRestorePoint.
Notes: MAX_DESC (ANSI) is 64. The call is not usable in safe mode. windows-sys links SRSetRestorePointW from 'sfc.dll' (module Win32_System_Restore, Win32_Foundation gate) and declares the structs #[repr(C, packed(1))]. Prefer the documented dynamic load of srclient.dll.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointw ; https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/ns-srrestoreptapi-restorepointinfow ; https://learn.microsoft.com/en-us/windows/win32/sr/calling-srsetrestorepoint ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/System/Restore/mod.rs

## Q4b [verified]
Q: What does STATEMGRSTATUS.nStatus report, and what happens when System Restore is disabled?
A: STATEMGRSTATUS is {DWORD nStatus; INT64 llSequenceNumber}. nStatus values:
- ERROR_SUCCESS
- ERROR_BAD_ENVIRONMENT (safe mode)
- ERROR_DISK_FULL (System Restore in standby because of low disk space)
- ERROR_INTERNAL_ERROR
- ERROR_INVALID_DATA (bad sequence number)
- ERROR_SERVICE_DISABLED (System Restore disabled)
- ERROR_TIMEOUT (timed out waiting for a mutex)
The function 'fails if System Restore has been disabled': it returns FALSE with nStatus = ERROR_SERVICE_DISABLED. Microsoft's sample reports 'System Restore is turned off.'
Sources: https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/ns-srrestoreptapi-statemgrstatus ; https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointw ; https://learn.microsoft.com/en-us/windows/win32/sr/calling-srsetrestorepoint

## Q4c [verified]
Q: Does the 24-hour SystemRestorePointCreationFrequency limit apply to SRSetRestorePointW or only to WMI?
A: It applies to both SRSetRestorePointW and WMI SystemRestore.CreateRestorePoint (Windows 8+). If any restore point was created in the previous 24 hours, a new one is skipped silently: SRSetRestorePointW returns TRUE with nStatus = ERROR_SUCCESS and llSequenceNumber set to the earlier point's sequence number, and CreateRestorePoint returns S_OK. To override, set the DWORD SystemRestorePointCreationFrequency (in minutes) under HKLM\Software\Microsoft\Windows NT\CurrentVersion\SystemRestore. A value of 0 means never skip. The value does not exist by default.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointw ; https://learn.microsoft.com/en-us/windows/win32/sr/createrestorepoint-systemrestore ; https://learn.microsoft.com/en-us/windows/win32/sr/systemrestore

## Q4d [unverified]
Q: Does SRSetRestorePointW require administrator rights?
A: The opened SRSetRestorePointW, RESTOREPOINTINFOW, Calling SRSetRestorePoint and Using System Restore pages do not say. Indirect hints: Microsoft's sample COM security descriptor uses Administrators (BA) as owner and group, and the frequency override lives under HKLM. Assume elevation is required and call it from the elevated helper.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointw ; https://learn.microsoft.com/en-us/windows/win32/sr/calling-srsetrestorepoint ; https://learn.microsoft.com/en-us/windows/win32/sr/using-system-restore

## Q4e [verified]
Q: Is System Protection on by default on Windows 11?
A: No. Microsoft Support's System Protection page (applies to Windows 11 and 10) says: 'The feature is not enabled by default but is recommended.' So SRSetRestorePointW will often fail with ERROR_SERVICE_DISABLED. A separate Windows 11 feature, Point-in-time restore, is generally available on 24H2 and later (Microsoft Tech Community post, June 23, 2026). It is VSS-based and restored from WinRE, and no app-facing API is described. The post lists default-on rules (Home, and Pro devices that are not domain-joined or enterprise-managed, with an OS volume of at least 200 GB). However, an editor's note dated Oct 29, 2026 says it 'remains off by default in Windows 11, version 26H2'.
Notes: Per the post, Point-in-time restore uses a 24 h cadence, 72 h retention and about 2% of the disk. It does not replace an app-created restore point.
Sources: https://support.microsoft.com/windows/system-protection-e9126e6e-fa64-4f5f-874d-9db90e57645a ; https://techcommunity.microsoft.com/blog/Windows-ITPro-blog/point-in-time-restore-for-windows-11-is-now-generally-available/4508101

## Q4f [partially_verified]
Q: Does Windows create a restore point automatically when a driver is installed?
A: This is not documented. The Restore Points page lists automatic points only before installs by System Restore-compliant installers, before Windows Update/Automatic Updates installs, and before restore operations. Scheduled points (Windows 7+) are created only if none exists in the previous 7 days. Driver installation is not listed, so the app must create its own point with DEVICE_DRIVER_INSTALL (10). Space allowance: on disks over 64 GB, up to 5% (max 10 GB); on disks of 64 GB or less, up to 3%.
Sources: https://learn.microsoft.com/en-us/windows/win32/sr/restore-points ; https://learn.microsoft.com/en-us/windows/win32/sr/using-system-restore

## Q5a [verified]
Q: How does SetupIterateCabinetW work (SPFILENOTIFY_FILEINCABINET, FILE_IN_CABINET_INFO_W)?
A: Signature: BOOL SetupIterateCabinetW(PCWSTR CabinetFile, DWORD Reserved, PSP_FILE_CALLBACK_W MsgHandler, PVOID Context); setupapi.dll. Notifications: SPFILENOTIFY_CABINETINFO 0x10, SPFILENOTIFY_FILEINCABINET 0x11, SPFILENOTIFY_NEEDNEWCABINET 0x12, SPFILENOTIFY_FILEEXTRACTED 0x13, SPFILENOTIFY_FILEOPDELAYED 0x14. For FILEINCABINET, Param1 is a FILE_IN_CABINET_INFO_W {NameInCabinet, FileSize, Win32Error, DosDate, DosTime, DosAttribs, FullTargetName[MAX_PATH]}. The callback writes FullTargetName and returns FILEOP_DOIT (1), FILEOP_SKIP (2) or FILEOP_ABORT (0). There is no default callback, so the caller chooses every target path. The supported compression methods are not documented for this API.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupiteratecabinetw ; https://learn.microsoft.com/en-us/windows/win32/setupapi/spfilenotify-fileincabinet ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-file_in_cabinet_info_w

## Q5b [partially_verified]
Q: How does FDI (cabinet.dll) work, and which compression types does it support (MSZIP/LZX/Quantum)?
A: FDI lives in cabinet.dll (fdi.h, Windows 2000+). Call sequence: FDICreate, FDIIsCabinet, then FDICopy(hfdi, pszCabinet /*file name only*/, pszCabPath, 0, pfnfdin, NULL, pvUser), then FDIDestroy. Callbacks use the C ABI. In fdintCOPY_FILE, return 0 to skip, -1 to abort, or an open file handle to extract. Type constants: tcompTYPE_NONE 0, tcompTYPE_MSZIP 1, tcompTYPE_QUANTUM 2, tcompTYPE_LZX 3. The LZX window is 15–21 (TCOMPfromLZXWindow); FCIAddFile documents NONE, MSZIP and LZX. The Cabinet Format spec says 'At this time, MSZIP and LZX are the compression formats supported by Microsoft.' Whether today's cabinet.dll can decompress Quantum is not documented.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/fdi/nf-fdi-fdicreate ; https://learn.microsoft.com/en-us/windows/win32/api/fdi/nf-fdi-fdicopy ; https://learn.microsoft.com/en-us/windows/win32/api/fdi/nf-fdi-fnfdinotify ; https://learn.microsoft.com/en-us/windows/win32/api/fci/nf-fci-fciaddfile ; https://learn.microsoft.com/en-us/windows/win32/api/fdi_fci_types/nf-fdi_fci_types-tcompfromlzxwindow ; https://learn.microsoft.com/en-us/previous-versions/bb417343(v=msdn.10) ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Storage/Cabinets/mod.rs

## Q5c [verified]
Q: What path-traversal risks does CAB extraction carry?
A: FNFDINOTIFY warns: 'If the cabinet file is malicious, the name may contain illegal or malicious file name characters.' The Cabinet Format spec says CFFILE.szName 'may include path separator characters'. Attribute _A_NAME_IS_UTF (0x80) marks UTF-8 names; _A_EXEC (0x40) means run after extraction, and executing it is left to the application. With both OS APIs the caller builds every output path (FDI via fdintCOPY_FILE, SetupAPI via FullTargetName). The cab crate documents no sanitization: FileEntry::name() returns a raw &str, and is_name_utf() and is_exec() expose the flags. The extractor must validate every name itself.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/fdi/nf-fdi-fnfdinotify ; https://learn.microsoft.com/en-us/previous-versions/bb417343(v=msdn.10) ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-file_in_cabinet_info_w ; https://docs.rs/cab/0.6.0/cab/struct.FileEntry.html

## Q5d [verified]
Q: What is the expand.exe syntax?
A: Documented forms:
- `expand [-r] <source> <destination>`
- `expand -r <source> [<destination>]`
- `expand -i <source> [<destination>]` (-i 'Renames expanded files but ignores the directory structure')
- `expand -d <source>.cab [-f:<files>]` (lists contents)
- `expand <source>.cab -f:<files> <destination>`
The page's 'Applies to' section lists only Windows Server versions. As a child process with text output, it offers no per-file hook to validate paths.
Sources: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/expand

## Q5e [verified]
Q: What is the latest Rust cab crate version, and which compression does it support?
A: cab 0.6.0 is the latest: published 2024-04-05, MIT licence, 8,165,008 downloads at check time, repo github.com/mdsteele/rust-cab, pure Rust. docs.rs support table: Uncompressed and MSZIP can be read and written; LZX can only be decompressed; Quantum is not supported. API: enum CompressionType { None, MsZip, Quantum(u16, u16), Lzx(WindowSize) }; FileEntry::name() -> &str, is_name_utf(), is_exec(), uncompressed_size(), datetime(). No path sanitization is documented.
Sources: https://crates.io/api/v1/crates/cab ; https://github.com/mdsteele/rust-cab ; https://docs.rs/cab/0.6.0/cab/ ; https://docs.rs/cab/0.6.0/cab/enum.CompressionType.html ; https://docs.rs/cab/0.6.0/cab/struct.FileEntry.html

## Q6a [verified]
Q: How do I elevate with ShellExecuteExW("runas")?
A: Fill SHELLEXECUTEINFOW: cbSize; fMask = SEE_MASK_NOCLOSEPROCESS (0x40) | SEE_MASK_NOASYNC (0x100) | SEE_MASK_UNICODE (0x4000); lpVerb = L"runas"; lpFile = the helper's fully qualified path; lpParameters; nShow. 'runas' 'Launches an application as Administrator. User Account Control (UAC) will prompt the user for consent...'. On success hProcess is returned and the caller must close it. If the user cancels, the call returns FALSE with ERROR_CANCELLED. Initialize COM first with CoInitializeEx(NULL, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE). SEE_MASK_FLAG_NO_UI (0x400) suppresses error UI, but security prompts are exempt. Microsoft's DLL-security guidance says to use fully qualified paths with ShellExecute, CreateProcess and LoadLibrary.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shellexecuteinfow ; https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw ; https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-security

## Q6b [verified]
Q: What manifest does the helper need to require administrator?
A: Embed this in the helper exe as a manifest resource: `<trustInfo xmlns="urn:schemas-microsoft-com:asm.v2"><security><requestedPrivileges xmlns="urn:schemas-microsoft-com:asm.v3"><requestedExecutionLevel level="requireAdministrator" uiAccess="false"/></requestedPrivileges></security></trustInfo>`. Levels are asInvoker, requireAdministrator and highestAvailable. With requireAdministrator, 'If the opening process isn't running with administrative permissions, the system prompts for credentials'. uiAccess defaults to false. Keep the Tauri UI asInvoker.
Sources: https://learn.microsoft.com/en-us/windows/win32/sbscs/application-manifests

## Q6c [verified]
Q: How do I secure the named pipe (security descriptor and flags)?
A: The default pipe security descriptor grants full control to LocalSystem, Administrators and the creator owner, and read access to Everyone and the anonymous account. So always pass explicit SECURITY_ATTRIBUTES. FILE_APPEND_DATA and FILE_CREATE_PIPE_INSTANCE have the same value, so FILE_GENERIC_WRITE lets a client create pipe instances; grant individual rights such as FILE_READ_DATA | FILE_WRITE_DATA instead. Microsoft recommends putting the logon SID in the DACL to keep out other sessions and remote users. CreateNamedPipeW flags:
- FILE_FLAG_FIRST_PIPE_INSTANCE 0x00080000: fails with ERROR_ACCESS_DENIED if an instance already exists, which stops name squatting
- PIPE_REJECT_REMOTE_CLIENTS 0x8
- PIPE_TYPE_MESSAGE 0x4
- PIPE_READMODE_MESSAGE 0x2
- PIPE_UNLIMITED_INSTANCES 255
Pipe names have the form \\.\pipe\name and can be up to 256 characters.
Sources: https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights ; https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createnamedpipew

## Q6d [verified]
Q: How can each side verify its pipe peer?
A: Helper (server): after ConnectNamedPipe, call GetNamedPipeClientProcessId(HANDLE Pipe, PULONG ClientProcessId) (Vista+) and compare it with the UI PID passed on the command line. UI (client): GetNamedPipeServerProcessId(HANDLE Pipe, PULONG ServerProcessId) (Vista+, Kernel32.dll) should equal the PID of the hProcess returned by ShellExecuteExW. If the helper impersonates, 'the calling process should always check the return value' of ImpersonateNamedPipeClient and run no client request if it failed; clients can limit this with SecurityIdentification. Per the integrity mechanism, lower-integrity processes cannot open higher-integrity process, thread or token objects, so a medium-IL UI cannot inject into the elevated helper.
Notes: The GetNamedPipeServerProcessId page says the handle 'must be created by the CreateNamedPipe function', so its use from the client end is not explicitly documented. PID checks are subject to PID reuse and do not stop same-user malware from driving the UI. The overall peer-check scheme is a design recommendation, not a Microsoft-documented pattern.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid ; https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeserverprocessid ; https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-impersonatenamedpipeclient ; https://learn.microsoft.com/en-us/previous-versions/dotnet/articles/bb625963(v=msdn.10) ; https://learn.microsoft.com/en-us/previous-versions/dotnet/articles/bb625964(v=msdn.10)

## Q6e [partially_verified]
Q: How do I avoid TOCTOU on staged files (copy into an admin-only directory, re-verify), and what does Microsoft's guidance say?
A: No dedicated Microsoft TOCTOU page was found. The relevant Microsoft statements are:
- Files have an implicit medium integrity label with the NO_WRITE_UP policy, and even objects created by high-IL processes get only that implicit medium label. Protection therefore depends on the DACL, so stage in a directory whose DACL admits only SYSTEM and Administrators.
- DLL planting against an admin process can lead to 'local privilege elevation'. Use SetDefaultDllDirectories with LOAD_LIBRARY_SEARCH_* flags and fully qualified paths.
- RedirectionGuard (PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY.EnforceRedirectionTrust via SetProcessMitigationPolicy) stops the process following junctions created by non-admin users.
- Handle-based verification is supported: WINTRUST_FILE_INFO.hFile, WINTRUST_CATALOG_INFO.hMemberFile and CryptCATAdminCalcHashFromFileHandle2.
Sources: https://learn.microsoft.com/en-us/previous-versions/dotnet/articles/bb625963(v=msdn.10) ; https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-security ; https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-process-mitigation-redirection-trust-policy ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data ; https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info ; https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatadmincalchashfromfilehandle2

## Q6f [verified]
Q: How do Tauri v2 install mode and sidecars relate to elevation?
A: The default NSIS mode installs for the current user only, into %LOCALAPPDATA%, without Administrator privileges. `installMode: "perMachine"` installs system-wide and requires Administrator; `"both"` lets the user choose, and the docs note it requires Administrator. Sidecars are declared in bundle.externalBin with binaries suffixed -$TARGET_TRIPLE, spawned through the shell plugin's sidecar() API, and allowed via the shell:allow-execute / shell:allow-spawn capabilities with "sidecar": true. The sidecar docs mention no elevation option, so launch the elevated helper from Rust with ShellExecuteExW("runas").
Sources: https://v2.tauri.app/distribute/windows-installer/ ; https://v2.tauri.app/develop/sidecar/

## DESIGN IMPLICATIONS
- Process split: a Tauri UI running asInvoker at medium IL handles enumeration, catalog lookup, download and a first verification pass. A separate small x86_64 Rust helper exe, with an embedded requireAdministrator manifest, does all privileged work: restore point, staging copy, CAB extraction, final verification, install and rollback. Launch it per job with ShellExecuteExW(lpVerb="runas", fMask=SEE_MASK_NOCLOSEPROCESS|SEE_MASK_NOASYNC, absolute lpFile) after CoInitializeEx(COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE). Map FALSE + ERROR_CANCELLED to 'elevation declined'. Do not launch the helper through the Tauri shell/sidecar plugin, which documents no elevation support.
- Ship per-machine (NSIS installMode "perMachine", or MSI) so the helper and its DLLs sit in admin-only Program Files. The default per-user NSIS install puts an elevating binary in user-writable %LOCALAPPDATA%, which allows privilege escalation by replacing the binary or planting DLLs. At helper start-up, call SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32), load srclient.dll, newdev.dll, wintrust.dll and cabinet.dll by System32 path, and enable RedirectionGuard via SetProcessMitigationPolicy.
- The helper is the only trust boundary. It accepts a narrow, schema-validated request {job id, device instance ID, staged path, expected SHA-256, operation}. It copies the package into a fresh directory with a protected DACL (SYSTEM + Administrators only, for example %ProgramData%\<app>\staging\<job>). It re-hashes, extracts and re-verifies there using open handles (WINTRUST_FILE_INFO.hFile, WINTRUST_CATALOG_INFO.hMemberFile, CryptCATAdminCalcHashFromFileHandle2), keeps those handles open without write sharing until install has finished, and never trusts verdicts computed by the UI.
- IPC: the helper creates \\.\pipe\<app>-<128-bit random> with FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE|PIPE_READMODE_MESSAGE and nMaxInstances=1. Its explicit DACL grants the user's logon SID only FILE_READ_DATA|FILE_WRITE_DATA; never FILE_GENERIC_WRITE, because that includes FILE_CREATE_PIPE_INSTANCE. The helper checks GetNamedPipeClientProcessId against the UI PID and a one-time nonce passed on its command line. The UI checks GetNamedPipeServerProcessId against the PID of the hProcess from ShellExecuteExW. The helper exits after the job. Same-user malware can still drive the UI, so real protection comes from the helper's signer policy.
- Verification pipeline (UI pre-check; helper decides):
(1) The flat SHA-256 of the download matches the vendor-published value.
(2) EXE/CAB containers pass WinVerifyTrust(WINTRUST_ACTION_GENERIC_VERIFY_V2, WTD_CHOICE_FILE, WTD_UI_NONE, fdwRevocationChecks=WTD_REVOKE_WHOLECHAIN, dwProvFlags=WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, plus WTD_CACHE_ONLY_URL_RETRIEVAL only in an explicit offline mode) == 0, and the signer matches a per-vendor allow-list.
(3) The INF's CatalogFile .cat passes WinVerifyTrust.
(4) Every file the INF references is a catalog member: SHA256 CryptCATAdmin context first, SHA1 fallback for v1 catalogs, then WTD_CHOICE_CATALOG.
(5) Classify the signer EKU: 1.3.6.1.4.1.311.10.3.5 = WHQL/Microsoft-signed; 1.3.6.1.4.1.311.10.3.5.1 = attestation-signed, warn 'not Windows Certified'; code-signing only (1.3.6.1.5.5.7.3.3) = reject by default.
(6) Optionally cross-check with SetupVerifyInfFileW.
Always issue WTD_STATEACTION_CLOSE.
- The data model needs two hash kinds: the vendor 'download SHA-256' (a flat hash, for the integrity of what was fetched) and per-member catalog hashes (SIP hashes from CryptCATAdminCalcHashFromFileHandle2, for authenticity). For PE/CAB files the two never match, so never compare one with the other.
- Install: default to DiInstallDriverW(hwnd, inf, 0, &needReboot), or `pnputil /add-driver <inf> /install` with one INF per call (exit codes 0/259/3010/1641). DiInstallDriverW returns TRUE even when it only staged the package, so re-enumerate the device's driver afterwards and show 'staged, a better driver is already in use' as its own state (equivalent to 259 / ERROR_NO_MORE_ITEMS). For single-device installs, use UpdateDriverForPlugAndPlayDevicesW(hardwareId) or DiInstallDevice with a chosen SP_DRVINFO_DATA. Allow DIIRFLAG_FORCE_INF / INSTALLFLAG_FORCE only after an explicit downgrade warning. Always pass a NeedReboot pointer and show reboot-required in the UI. Build the helper x86_64 only (ERROR_IN_WOW64).
- Rollback: before installing, persist per device {instance ID, hardware IDs, current oemNN.inf, provider, version, date}, export the current package with `pnputil /export-driver oemNN.inf <admin-only dir>`, and never delete it. Rollback order: (a) DiRollbackDriver(..., ROLLBACK_FLAG_NO_UI, &needReboot), where ERROR_NO_MORE_ITEMS means there is no backup; (b) DiInstallDevice with the recorded old driver node; (c) DiUninstallDriverW or `pnputil /delete-driver oemNN.inf /uninstall` on the new package (Windows 10 1703+); (d) System Restore as a user-initiated last resort.
- Restore point: the helper loads srclient.dll dynamically rather than using the windows-sys sfc.dll binding, and initializes COM security as in Microsoft's sample. It calls SRSetRestorePointW(BEGIN_SYSTEM_CHANGE, DEVICE_DRIVER_INSTALL, description of at most 255 WCHARs) before install and END_SYSTEM_CHANGE with the returned llSequenceNumber afterwards (CANCELLED_OPERATION on abort). Detect the silent 24-hour skip by comparing with the newest point from WMI root\default SystemRestore, and tell the user an existing point will be used. On ERROR_SERVICE_DISABLED (System Protection is off by default), require explicit consent before continuing without a point. Never enable System Protection or write SystemRestorePointCreationFrequency without consent.
- CAB extraction happens inside the helper with the pure-Rust cab 0.6.0 crate (MSZIP and LZX decode). Reject Quantum folders, or fall back to cabinet.dll FDI. For every CFFILE name:
- honour _A_NAME_IS_UTF and normalize '/' and '\'
- reject absolute, drive, UNC and device paths, '..' segments, ':' (alternate data streams), control characters, trailing dots or spaces, and reserved DOS names
- join the name to the staging root and confirm the canonical result stays under it
- create files with CREATE_NEW
- cap file count, per-file size and total uncompressed size
- ignore _A_EXEC
Avoid shelling out to expand.exe.
- Inventory: prefer in-process SetupAPI/CfgMgr32. If pnputil is used, use /format xml|csv only after runtime feature detection, with a fallback, and never parse the localized text output.
- UX states to design: elevation declined; restore point disabled or skipped (24 h); reboot required; better driver already installed; attestation-signed warning; vendor-only Authenticode blocked; rollback backup unavailable.

## RISKS/UNKNOWNS
- No Microsoft page gives the minimum build for pnputil /format on /enum-drivers and /enum-devices; the syntax page lists it only under /enum-containers (Windows 11 23H2). Unopened community snippets suggest Windows 11 24H2 for /enum-devices, so feature-detect.
- Whether SetupIterateCabinetW or cabinet.dll FDI can decompress Quantum is undocumented, and cab 0.6.0 cannot decode Quantum.
- Microsoft does not document whether SRSetRestorePointW needs admin; the design assumes elevation.
- Standalone .cat verification: no Microsoft page shows WTD_CHOICE_FILE on a .cat. The DRIVER_VER_INFO page (DRIVER_ACTION_VERIFY OS-version policy) returned 404, so its semantics are unverified.
- The opened pages do not document whether catalog member tags use upper- or lower-case hex; validate with real catalogs.
- OIDs 1.3.6.1.4.1.311.10.3.39 and 1.3.6.1.4.1.311.61.5.1 come only from an OpenSSL issue. Microsoft's certenroll page lists NT5_CRYPTO as ...10.3.7, contradicting windows-rs and SignTool (...10.3.6).
- Doc inconsistencies:
- CryptCATAdmin*2 and WTHelper* pages say 'no associated import library' yet list Wintrust.lib.
- WINTRUST_DATA and WTHelper* are marked 'may be altered or unavailable in subsequent versions'.
- WTD_CODE_INTEGRITY_DRIVER_MODE (32768) is undocumented.
- windows-sys binds SRSetRestorePointW to sfc.dll, while Microsoft documents a dynamic load of SrClient.dll; check before relying on the binding.
- Windows 11 Point-in-time restore: the Microsoft post gives default-on rules but an Oct 29, 2026 note says it 'remains off by default in Windows 11, version 26H2'. It has no app API, and the long-term future of classic System Restore is unknown.
- DiRollbackDriver may have nothing to restore: Windows keeps at most one backup and sets it only after a successful, working install. Rollback must not depend on it.
- Undocumented DiInstallDriverW flags in windows-rs (HW_USING_THE_INF 0x4, HOTPATCH 0x8, NOBACKUP 0x10, PRE_CONFIGURE_INF 0x20) have unknown semantics. The UpdateDriverForPlugAndPlayDevicesW page does not state an admin requirement, and INSTALLFLAG_NONINTERACTIVE can leave a device in an indeterminate state.
- The RedirectionGuard page lists Windows 8.1 as the minimum, which is doubtful; test on target builds. No dedicated Microsoft TOCTOU guidance for elevated helpers was found.
- PID-based pipe peer checks are open to PID reuse and cannot stop same-user malware driving the UI. Microsoft does not explicitly document calling GetNamedPipeServerProcessId from the client end.
- Attestation-signed drivers are not Windows Certified and cannot go to Windows Update retail. Memory integrity (HVCI) or WDAC policies may still block a driver whose signature verifies; this was not researched in depth.
- Revocation: WTD_REVOKE_WHOLECHAIN needs network access for revocation data, so offline and soft-fail policy is still undecided. EnableCertPaddingCheck=1 can change results for embedded PE signatures.
- windows-rs Cargo feature names (Win32_Security_WinTrust, Win32_System_Restore, Win32_Storage_Cabinets, Win32_Devices_DeviceAndDriverInstallation) are inferred from module paths; confirm against the chosen crate version. CRYPT_PROVIDER_SGNR field names are unverified.
- Whether Windows creates a restore point automatically on driver install is undocumented (it is not among the listed triggers).
