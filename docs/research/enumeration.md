# enumeration: Device enumeration, installed-driver metadata, system identity, windows-rs bindings

## Q1-enumeration-apis [verified]
Q: Which SetupAPI/CfgMgr32 calls enumerate present devices and read their properties, and what does Microsoft recommend between CfgMgr32 and SetupAPI?
A: CfgMgr32 (Universal): CM_Get_Device_ID_List_SizeW(&len, NULL, CM_GETIDLIST_FILTER_PRESENT=0x100) -> CM_Get_Device_ID_ListW(NULL, buf, len, 0x100), which returns a multi-sz; retry on CR_BUFFER_SMALL=26. For each ID: CM_Locate_DevNodeW(&dn, id, CM_LOCATE_DEVNODE_NORMAL=0), then CM_Get_DevNode_PropertyW(dn, &key, &type, buf, &size, 0) with a size query first (CR_NO_SUCH_VALUE=37 means not set), and CM_Get_DevNode_Status(&status, &problem, dn, 0); problem is valid only if DN_HAS_PROBLEM=0x400. SetupAPI (Desktop only): SetupDiGetClassDevsW(NULL,NULL,NULL,DIGCF_ALLCLASSES=4|DIGCF_PRESENT=2) -> SetupDiEnumDeviceInfo until ERROR_NO_MORE_ITEMS=259 -> SetupDiGetDevicePropertyW(Flags=0) and SetupDiGetDeviceInstanceIdW -> SetupDiDestroyDeviceInfoList. Microsoft's guidance: the SetupDi pages point to the CM_* functions for universal code; UWP does not support SetupApi; use unified-model DEVPKEYs.
Notes: Constant values come from the windows-sys sources (master and tag 101). The porting page says the CfgMgr32 subset is exposed through api-ms-win-devices-config-l1-1-0/l1-1-1 (onecore.lib on Windows 10+). To include non-present devices, use CM_LOCATE_DEVNODE_PHANTOM=1. CR_NO_SUCH_DEVNODE=13 means the device went away. MAX_DEVICE_ID_LEN=200.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdigetclassdevsw ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdienumdeviceinfo ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdigetdevicepropertyw ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdigetdeviceinstanceidw ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_device_id_listw ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_locate_devnodew ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_devnode_propertyw ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_devnode_status ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/porting-from-setupapi-to-cfgmgr32 ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/retrieving-the-status-and-problem-code-for-a-device-instance ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

## Q1-standard-user [partially_verified]
Q: Do these enumeration and property calls work for a standard (non-elevated) user?
A: Microsoft documents no privilege requirement for these read calls, and in fact the SetupDiGetDevicePropertyW page lists ERROR_ACCESS_DENIED for callers without administrator privileges. I tested empirically in a non-elevated process on Windows 11 build 26200:
- CfgMgr32 path: 199 present devices. CM_Locate_DevNodeW, CM_Get_DevNode_Status and CM_Get_DevNode_PropertyW succeeded for every device. 9 keys plus two SetupVerifyInfFileW calls took 124 ms.
- SetupDi path: the same 199 devices, ending with 0x103 (ERROR_NO_MORE_ITEMS). SetupDiGetDeviceInstanceIdW succeeded 199/199 and SetupDiGetDevicePropertyW(DriverVersion) 196/199; unset values returned ERROR_NOT_FOUND (0x490). Three lookups per device took about 14 ms.
Notes: Measured with local P/Invoke probes on one machine only. Windows 10 was not tested.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdigetdevicepropertyw ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_devnode_propertyw

## Q2-identity-devpkeys [verified]
Q: Exact DEVPKEY names and types for device identity/description properties, and readability without admin.
A: All are defined in Devpkey.h (Vista+). Types: STRING=0x12, STRING_LIST=0x2012, GUID=0xD.
- DEVPKEY_Device_HardwareIds: STRING_LIST
- DEVPKEY_Device_CompatibleIds: STRING_LIST
- DEVPKEY_Device_Class: STRING
- DEVPKEY_Device_ClassGuid: GUID
- DEVPKEY_Device_DeviceDesc: STRING, localized
- DEVPKEY_Device_FriendlyName: STRING
- DEVPKEY_Device_Manufacturer: STRING
- DEVPKEY_Device_LocationInfo: STRING
- DEVPKEY_Device_BusReportedDeviceDesc: STRING, Windows 7+
- DEVPKEY_Device_InstanceId: STRING
- DEVPKEY_Device_Parent: STRING, the parent instance ID; for a non-present device on Win8+, the last parent or root

Learn marks all of them read-only for installers except FriendlyName and LocationInfo, which are read/write. All were readable unelevated, but the optional ones are often unset: FriendlyName 64/199, BusReportedDeviceDesc 68/199, LocationInfo 37/199, CompatibleIds 141/199.
Notes: No Learn page states a read-privilege requirement, so non-admin readability rests on the local test only. In windows-rs the DEVPKEY_* constants live in windows::Win32::Devices::Properties, are gated on Win32_Foundation, and have type Win32::Foundation::DEVPROPKEY.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-hardwareids ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-compatibleids ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-class ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-classguid ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-devicedesc ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-friendlyname ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-manufacturer ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-locationinfo ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-busreporteddevicedesc ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-instanceid ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-parent ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/src/Windows/Win32/Devices/Properties/mod.rs

## Q2-driver-devpkeys [verified]
Q: Exact DEVPKEY names and types for installed-driver metadata, and readability without admin.
A: - DEVPKEY_Device_DriverVersion: STRING (the INF DriverVer)
- DEVPKEY_Device_DriverDate: FILETIME (0x10)
- DEVPKEY_Device_DriverProvider: STRING
- DEVPKEY_Device_DriverInfPath: STRING. It holds only the INF file name; third-party packages are installed as OemNnn.inf.
- DEVPKEY_Device_DriverInfSection: STRING
- DEVPKEY_Device_MatchingDeviceId: STRING
- DEVPKEY_Device_DriverRank: UINT32 (0x7)
- DEVPKEY_Device_DriverDesc: STRING, localized
- DEVPKEY_Device_DriverLogoLevel: UINT32; its meaning is undocumented

All are read-only. Unelevated read results: DriverVersion, DriverDate and DriverProvider 196/199; DriverInfPath, DriverInfSection, MatchingDeviceId, DriverRank and DriverDesc 195/199; DriverLogoLevel 0/199 (CR_NO_SUCH_VALUE on every device).
Notes: Locally, resolving %WINDIR%\INF\<DriverInfPath> worked for both an inbox INF and an oemNN.inf.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverversion ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverdate ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverprovider ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverinfpath ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverinfsection ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-matchingdeviceid ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverrank ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverdesc ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverlogolevel ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/src/Windows/Win32/Devices/Properties/mod.rs

## Q2-status-devpkeys [verified]
Q: DEVPKEYs for device status/problem and their types.
A: - DEVPKEY_Device_DevNodeStatus: UINT32 bitmask of DN_* flags, e.g. DN_DRIVER_LOADED=0x2, DN_STARTED=0x8, DN_HAS_PROBLEM=0x400, DN_DISABLEABLE=0x2000.
- DEVPKEY_Device_ProblemCode: documented as INT32 holding a CM_PROB_* value. The runtime type differs; see Q2-problemcode-type.
- DEVPKEY_Device_ProblemStatus (Windows 8+): an NTSTATUS that explains the problem.
- DEVPKEY_Device_IsPresent: BOOLEAN; see Q2-ispresent.

Microsoft's problem-code page recommends these unified-model keys over CM_Get_DevNode_Status, which returns the same status and problem pair. All are read-only. DevNodeStatus and ProblemCode were readable unelevated on 199/199 devices.
Notes: The numeric DEVPROPTYPE value for NTSTATUS was not verified.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-devnodestatus ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-problemcode ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/retrieving-the-status-and-problem-code-for-a-device-instance ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

## Q2-ispresent [partially_verified]
Q: Definition and type of DEVPKEY_Device_IsPresent.
A: There is no Learn reference page (devpkey-device-ispresent returns 404). winapi's devpkey.rs and windows-rs define it as fmtid {540b947e-8b40-45bc-a8a2-6a0b894cbda2}, pid 5. The same fmtid/pid is the documented shell property System.Devices.Present (Boolean), and windows-docs-rs lists the constant. At runtime the type was DEVPROP_TYPE_BOOLEAN (0x11) on 199/199 devices unelevated. With CM_GETIDLIST_FILTER_PRESENT enumeration it is redundant; it matters only when phantom devices are included.
Sources: https://docs.rs/winapi/0.3.9/src/winapi/shared/devpkey.rs.html ; https://learn.microsoft.com/en-us/windows/win32/properties/props-system-devices-present ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/Properties/constant.DEVPKEY_Device_IsPresent.html ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/src/Windows/Win32/Devices/Properties/mod.rs

## Q2-problemcode-type [contradicted]
Q: Is DEVPKEY_Device_ProblemCode really DEVPROP_TYPE_INT32?
A: Learn documents DEVPROP_TYPE_INT32 (6), but a non-elevated CM_Get_DevNode_PropertyW returned DEVPROP_TYPE_UINT32 (7) on all 199 devices tested. Both are 4 bytes, so a decoder should accept either type. CM_Get_DevNode_Status returns the problem number as a ULONG.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-problemcode ; https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_devnode_status

## Q3-problem-codes [verified]
Q: Device Manager problem codes 1, 10, 18, 22, 24, 28, 31, 37, 39, 43, 52 (constants and meanings).
A: All are defined in Cfg.h; meanings are paraphrased.
- 1 CM_PROB_NOT_CONFIGURED: no driver or ConfigFlags, typically because the INF was not found.
- 10 CM_PROB_FAILED_START: a driver in the stack failed IRP_MN_START_DEVICE; FailReasonString may replace the message.
- 18 CM_PROB_REINSTALL: drivers must be reinstalled; often transient.
- 22 CM_PROB_DISABLED: device is disabled.
- 24 CM_PROB_DEVICE_NOT_THERE: not present, not working, or drivers incomplete.
- 28 CM_PROB_FAILED_INSTALL: drivers not installed. ProblemStatus may be 0xC0000490 STATUS_PNP_NO_COMPAT_DRIVERS, 0xC0000491 STATUS_PNP_DRIVER_PACKAGE_NOT_FOUND, 0xC0000492 STATUS_PNP_DRIVER_CONFIGURATION_NOT_FOUND or 0xC0000494 STATUS_PNP_FUNCTION_DRIVER_REQUIRED. The documented fix is the manufacturer's latest driver.
- 31 CM_PROB_FAILED_ADD: AddDevice failed.
- 37 CM_PROB_FAILED_DRIVER_ENTRY: driver could not be initialized.
- 39 CM_PROB_DRIVER_FAILED_LOAD: driver corrupt or missing, including HVCI incompatibility.
- 43 CM_PROB_FAILED_POST_START: device reported PNP_DEVICE_FAILED.
- 52 CM_PROB_UNSIGNED_DRIVER: signature cannot be verified under kernel-mode code-signing policy.
Notes: The same numeric values appear in windows-sys, typed CM_PROB. Read the problem number only when DN_HAS_PROBLEM (0x400) is set.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/device-manager-error-messages ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-not-configured ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-failed-start ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-reinstall ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-disabled ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-device-not-there ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-failed-install ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-failed-add ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-failed-driver-entry ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-driver-failed-load ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-failed-post-start ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-unsigned-driver ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

## Q4a-setupverifyinffile [verified]
Q: SetupVerifyInfFileW with SP_INF_SIGNER_INFO_V2_W and SIGNERSCORE_* values.
A: Signature: BOOL SetupVerifyInfFileW(PCWSTR InfName, PSP_ALTPLATFORM_INFO AltPlatformInfo (NULL), PSP_INF_SIGNER_INFO_W InfSignerInfo). It verifies an INF through its catalog (XP+).

Pass SP_INF_SIGNER_INFO_V2_W {DWORD cbSize; WCHAR CatalogFile[260]; WCHAR DigitalSigner[260]; WCHAR DigitalSignerVersion[260]; DWORD SignerScore}, with cbSize = 1568.

SIGNERSCORE_* values: LOGO_PREMIUM 0x0D000001, LOGO_STANDARD 0x0D000002, INBOX 0x0D000003, UNCLASSIFIED 0x0D000004, WHQL 0x0D000005, AUTHENTICODE 0x0F000000, UNSIGNED 0x80000000, W9X_SUSPECT 0xC0000000, UNKNOWN 0xFF000000. Masks: SIGNED_MASK 0xF0000000, MASK 0xFF000000.

For an Authenticode-only INF, the call returns FALSE with ERROR_AUTHENTICODE_TRUSTED_PUBLISHER (0xE0000241) or ERROR_AUTHENTICODE_TRUST_NOT_ESTABLISHED (0xE0000242), yet still fills DigitalSigner and CatalogFile.

Unelevated local results: inbox INF returned TRUE, 0x0D000003, signer Microsoft Windows; oemNN.inf returned TRUE, 0x0D000005. Each call took 35-48 ms.
Notes: The struct page does not describe SignerScore; its values come from windows-sys and from the SetupAPI-log page, which shows Inbox = 0D000003. In the Authenticode case DigitalSignerVersion is not set. Other related errors: ERROR_AUTHENTICODE_DISALLOWED 0xE0000240, ERROR_AUTHENTICODE_PUBLISHER_NOT_TRUSTED 0xE0000243, ERROR_NO_CATALOG_FOR_OEM_INF 0xE000022F. The Authenticode-only path was not tested. The page carries the SetupAPI legacy banner; API set ext-ms-win-setupapi-classinstallers-l1-1-2.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_inf_signer_info_v2_w ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-setupapi-to-verify-driver-authenticode-signatures ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-rank-information-in-the-setupapi-log ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/sys/src/Windows/Win32/Foundation/mod.rs

## Q4b-win32-pnpsigneddriver [partially_verified]
Q: WMI Win32_PnPSignedDriver: properties, non-admin access, speed.
A: Win32_PnPSignedDriver (root\CIMV2, WhqlProv.mof / SignDrv.dll, XP+) is documented only under learn.microsoft.com/previous-versions (ms.date 2018-05-31). Properties include IsSigned (boolean), Signer (string), InfName, DriverVersion, DriverDate (string), DriverProviderName, DeviceID, HardWareID (a single string), CompatID, DeviceClass, ClassGuid, FriendlyName and Manufacturer. The page states no privilege or performance characteristics. Locally, a non-elevated Get-CimInstance returned 201 instances, 195 with IsSigned=True and a Signer, in about 4.9 s. The CfgMgr32 path read 9 keys plus two INF verifications in 124 ms.
Notes: Non-admin access and speed come from one local measurement only.
Sources: https://learn.microsoft.com/en-us/previous-versions/windows/desktop/whqlprov/win32-pnpsigneddriver

## Q4c-devpkey-signature [verified]
Q: Is there a DEVPKEY that exposes the installed driver's signature status or signer?
A: No documented DEVPKEY exposes the signer name or catalog. DEVPKEY_Device_DriverRank (UINT32) uses the 0xSSGGTHHH format, where SS is the signature score: lower is better, trusted signatures get the best score, and 0xFF000000 means unknown. Locally SS was 0x00 for all 195 installed drivers, inbox and OEM alike, so it only separates signed from unsigned or unknown. DEVPKEY_Device_DriverLogoLevel (UINT32) has no documented semantics and was unset on every device.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-ranks-driver-packages ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverrank ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverlogolevel

## Q4d-dnf-flags [verified]
Q: Documented SetupDi alternative for the installed driver's signing class.
A: Steps for an SP_DEVINFO_DATA from SetupDiEnumDeviceInfo:
1. Set SP_DEVINSTALL_PARAMS_W.FlagsEx |= DI_FLAGSEX_INSTALLEDDRIVER (0x04000000; the list then holds only the currently installed driver). Add DI_FLAGSEX_ALLOWEXCLUDEDDRVS (0x800) if needed. Apply with SetupDiSetDeviceInstallParamsW.
2. Call SetupDiBuildDriverInfoList with SPDIT_COMPATDRIVER=2 or SPDIT_CLASSDRIVER=1.
3. Call SetupDiEnumDriverInfoW, then SetupDiGetDriverInstallParamsW.
4. Read SP_DRVINSTALL_PARAMS.Flags: DNF_INF_IS_SIGNED 0x2000 (WHQL, inbox or Authenticode), DNF_AUTHENTICODE_SIGNED 0x20000, DNF_INSTALLEDDRIVER 0x40000, DNF_INBOX_DRIVER 0x100000.

This gives the signing class but no signer name.
Notes: Documented, but not tested here. Building a driver list per device is heavier than one INF check.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_drvinstall_params ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/ns-setupapi-sp_devinstall_params_w ; https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdibuilddriverinfolist ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

## Q4-recommendation [partially_verified]
Q: Recommended way for an unprivileged app to get the installed driver's signature status and signer.
A: Primary: call SetupVerifyInfFileW on %WINDIR%\INF\<DEVPKEY_Device_DriverInfPath>, once per unique INF, with the result cached.

Classify the result:
- TRUE with SIGNERSCORE_INBOX, WHQL, LOGO_* or UNCLASSIFIED: Microsoft-signed. Keep DigitalSigner and CatalogFile.
- FALSE with ERROR_AUTHENTICODE_TRUSTED_PUBLISHER or ERROR_AUTHENTICODE_TRUST_NOT_ESTABLISHED: Authenticode-signed; the signer is in DigitalSigner.
- Anything else: unsigned or unknown.

Use the DriverRank SS byte only as a cheap pre-filter. Keep the DNF_* flags or Win32_PnPSignedDriver for cross-checks and diagnostics (WMI took about 4.9 s per query).
Notes: This is my recommendation. Unelevated behaviour is empirical, and the Authenticode branch is untested.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-setupapi-to-verify-driver-authenticode-signatures ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-driverinfpath ; https://learn.microsoft.com/en-us/previous-versions/windows/desktop/whqlprov/win32-pnpsigneddriver

## Q5a-bios-registry [partially_verified]
Q: Registry BIOS key value names: documented or de facto?
A: HKLM\HARDWARE\DESCRIPTION\System\BIOS is readable unelevated; the local ACL grants Everyone ReadKey. Value names observed locally: BIOSVendor, BIOSVersion, BIOSReleaseDate, BiosMajorRelease, BiosMinorRelease, ECFirmwareMajorRelease, ECFirmwareMinorRelease, SystemManufacturer, SystemProductName, SystemFamily, SystemVersion, SystemSKU, BaseBoardManufacturer, BaseBoardProduct, BaseBoardVersion, EnclosureType. The only Microsoft document found that names any of them is MS-SQMCS2 Appendix B, which names BIOS\SystemSKU and BIOS\ComputerHardwareId. ComputerHardwareId was absent locally. Treat the names as de facto. Locally, the registry values matched the WMI values exactly (case-sensitive) for SystemManufacturer, SystemProductName, SystemFamily, SystemSKU, BaseBoardProduct and SystemVersion.
Notes: MS-SQMCS2 also references HKLM\System\CurrentControlSet\Control\SystemInformation (SystemProductName, BIOSVersion).
Sources: https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-sqmcs2/0442f736-8670-4ae4-8651-5732f3ba18dd

## Q5b-wmi-and-rsmb [verified]
Q: WMI Win32_ComputerSystem / Win32_ComputerSystemProduct / Win32_BaseBoard fields and GetSystemFirmwareTable('RSMB').
A: - Win32_ComputerSystem: Manufacturer and Model (SMBIOS Type 1 Manufacturer and Product Name), SystemFamily (Type 1 Family, Win10/Server 2016+), SystemSKUNumber (Type 1 SKU Number, Win10+).
- Win32_ComputerSystemProduct: Name, Version, Vendor, IdentifyingNumber, UUID (SMBIOS Type 1 UUID), SKUNumber.
- Win32_BaseBoard.Product: SMBIOS Type 2 Product.
- GetSystemFirmwareTable('RSMB'=0x52534D42, 0, NULL, 0) returns the needed size; the second call fills RawSMBIOSData {BYTE Used20CallingMethod; BYTE SMBIOSMajorVersion; BYTE SMBIOSMinorVersion; BYTE DmiRevision; DWORD Length; BYTE SMBIOSTableData[]}. Vista+; no privilege requirement is stated.

Unelevated local results: RSMB returned 4980 bytes (SMBIOS 3.5, with Type 1, 2 and 3 present). The three WMI classes answered in 15-495 ms. Win32_ComputerSystemProduct.SKUNumber was empty while SystemSKUNumber was populated.
Notes: Learn gives no SMBIOS mapping for Win32_ComputerSystemProduct Name or Version. In windows-rs, RSMB = FIRMWARE_TABLE_PROVIDER(1381190978).
Sources: https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-computersystem ; https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-computersystemproduct ; https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-baseboard ; https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemfirmwaretable ; https://learn.microsoft.com/en-us/windows-hardware/drivers/bringup/sample-powershell-script-to-query-smbios-locally ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/SystemInformation/mod.rs

## Q5c-chids [verified]
Q: Computer Hardware IDs (CHIDs) as an OEM-matching identity.
A: CHIDs are GUIDs derived by SHA-1 hashing combinations of SMBIOS fields. Windows regenerates them at every boot, and their inputs are case-sensitive. Windows 10+ defines HardwareID-0 through HardwareID-14, for example:
- 3 = Manufacturer+Family+ProductName+SKU+BaseboardManufacturer+BaseboardProduct
- 4 = Manufacturer+Family+ProductName+SKU
- 5 = Manufacturer+Family+ProductName
- 14 = Manufacturer

If the SKU is null, CHIDs 0, 3, 4, 6 and 7 are not generated. ComputerHardwareIds.exe from the WDK prints them. Windows Update (1709+) groups all CHID-targeted matches and then applies normal PnP ranking.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/computer-hardware-ids ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/using-chids

## Q5d-dell-key [partially_verified]
Q: Which identifier does Dell key its catalogs on?
A: Dell's DriverPackCatalog (compressed and signed; the KB gives https://downloads.dell.com/catalog/DriverPackCatalog.cab) lists SupportedSystems/Brand/Model entries with systemID and name attributes. Dell says systemID is not readily available through Microsoft WMI classes, so it prefers the model name. One name can map to several systemIDs and vice versa. Packages carry hashMD5 and size.

Update catalogs:
- CatalogIndexPC.cab (https://dl.dell.com/catalog/CatalogIndexPC.cab), updated Tuesday and Friday and used by Dell Command | Update 3.0+, points to per-platform catalogs named by system identifier.
- CatalogPC.cab (https://dl.dell.com/catalog/CatalogPC.cab) is quarterly.

That systemID equals the SMBIOS System SKU comes only from a non-Dell community post.
Notes: The .cab URLs are quoted from Dell KB pages and were not downloaded. Per the KB, the folder of the per-platform catalogs changes with each update.
Sources: https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog ; https://www.dell.com/support/kbdoc/en-us/000453493/dell-client-commercial-pcs-update-catalog-cadences?lang=en ; https://www.dell.com/support/kbdoc/en-us/000133115/dell-command-update-catalog ; https://www.dell.com/community/Enterprise-Client/WMI-Query-list-for-Dell-Enterprise-models/td-p/5183514

## Q5e-hp-key [verified]
Q: Which identifier does HP key its catalogs on?
A: HP CMSL docs: the Platform ID (product ID) is a 4-character hex string that corresponds to Win32_BaseBoard.Product (SMBIOS Type 2 Product). A platform may have several system IDs and vice versa (Get-HPDeviceDetails; default platform-list URL https://hpia.hpcloud.hp.com/ref). Get-HPSoftpaqList selects by Platform + Bitness (32/64/arm64) + Os (win10/win11) + OsVer. Its default ReferenceUrl is https://workforceexperience.hp.com/services/srs/api/1.1/recommendations/, with fallback https://hpia.hpcloud.hp.com/ref/. HPIA 5.3.7 release notes list error 514 (SoftPaq not signed by HP) and 515 (HP signature check failed because WinVerifyTrust returned an error).
Notes: File naming below /ref/ was not verified, and the HPIA user-guide PDF could not be parsed.
Sources: https://developers.hp.com/hp-client-management/doc/get-hpdeviceproductid ; https://developers.hp.com/hp-client-management/doc/get-hpdevicedetails ; https://developers.hp.com/hp-client-management/doc/get-hpsoftpaqlist ; https://ftp.ext.hp.com/pub/caps-softpaq/cmit/HPIA.html

## Q5f-lenovo-key [partially_verified]
Q: Which identifier does Lenovo key its catalogs on?
A: Lenovo documentation:
- System Update detects the machine type and model.
- Update Retriever downloads updates per machine type and OS.
- The LCU PowerShell cmdlets take 4-character machine types, e.g. Get-LnvUpdate -Model "20LS" and Get-LnvDownload -MachineType 21N2. They verify package signatures (Test-LnvSignature); -SkipSignatureCheck is discouraged.
- The ConfigMgr Updates Catalog covers only ThinkPad, ThinkStation and ThinkCentre.
- System Update creates a temporary admin account when a standard user runs it.

A Microsoft archived blog shows Lenovo putting the MTM in Win32_ComputerSystem.Model / Win32_ComputerSystemProduct.Name and the friendly model in Win32_ComputerSystemProduct.Version. Unverified: that the machine type is the first 4 characters of the MTM, and Lenovo catalog URL patterns.
Notes: psref.lenovo.com and Lenovo support articles were inaccessible.
Sources: https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch1/ ; https://docs.lenovocdrt.com/guides/lcu/comparison/ ; https://docs.lenovocdrt.com/guides/lcu/functions/get-lnvupdate/ ; https://docs.lenovocdrt.com/guides/luc/ ; https://docs.lenovocdrt.com/guides/sus/system_update_faq/ ; https://learn.microsoft.com/en-us/archive/blogs/alex_semi/computer-make-model-with-lenovo-real-models

## Q6a-windows-crate-version [verified]
Q: Latest windows crate version and relevant release facts.
A: windows 0.101.0 is the latest on crates.io: published 2026-11-30T18:04:55Z, rust_version 1.85, MIT OR Apache-2.0. The previous release is 0.62.2 (2025-10-06, rust_version 1.82); there is no 0.100.0 on crates.io. Release 101 gives all windows-rs crates one shared version. windows and windows-sys keep the previous metadata baseline, and newer metadata ships in windows-default. Breaking changes:
- VARIANT and PROPVARIANT no longer clear themselves on drop.
- COM implementations now require 'static + Send + Sync.
- The animation and composition APIs were removed.

docs.rs for 0.101.0 is only a stub; microsoft.github.io/windows-docs-rs still documents 0.62.2.
Sources: https://crates.io/api/v1/crates/windows ; https://crates.io/api/v1/crates/windows/0.101.0 ; https://crates.io/api/v1/crates/windows/0.62.2 ; https://docs.rs/crate/windows/0.101.0 ; https://github.com/microsoft/windows-rs/releases ; https://github.com/microsoft/windows-rs/releases/tag/101 ; https://microsoft.github.io/windows-docs-rs/

## Q6b-cargo-features [verified]
Q: Exact Cargo features needed.
A: Feature names verified in both 0.101.0 and 0.62.2: Win32_Devices_DeviceAndDriverInstallation, Win32_Devices_Properties, Win32_Security_WinTrust, Win32_Security_Cryptography_Catalog (depends on Win32_Security_Cryptography), Win32_System_Restore, Win32_System_UpdateAgent, Win32_System_Com, Win32_System_Ole, Win32_System_Variant, Win32_System_Wmi, Win32_System_Registry, Win32_System_SystemInformation, Win32_UI_Shell.

Extra cfg gates in the tag-101 source:
- CM_Get_DevNode_PropertyW and SetupDiGetDevicePropertyW: Win32_Devices_Properties + Win32_Foundation (DEVPROPKEY lives in Win32::Foundation).
- SetupVerifyInfFileW: Win32_System_Diagnostics_Debug + Win32_System_SystemInformation.
- SetupDiGetClassDevsW, DiInstallDriverW, DiRollbackDriver, DiUninstallDriverW, UpdateDriverForPlugAndPlayDevicesW, SRSetRestorePointW, WinVerifyTrust, RegGetValueW: Win32_Foundation.
- WINTRUST_DATA and WINTRUST_CATALOG_INFO: also Win32_Security_Cryptography.
- ShellExecuteExW: Win32_Foundation + Win32_System_Registry.
Notes: The features tool says one function may need several features when its parameter types span namespaces. CM_Get_Device_ID_ListW, CM_Locate_DevNodeW, CM_Get_DevNode_Status, SetupDiEnumDeviceInfo, SetupDiGetDeviceInstanceIdW, SetupDiBuildDriverInfoList, SetupIterateCabinetW and GetSystemFirmwareTable need only their module feature.
Sources: https://microsoft.github.io/windows-rs/features/ ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/Security/WinTrust/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/Restore/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/UI/Shell/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/Registry/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/src/Windows/Win32/Devices/Properties/mod.rs

## Q6c-functions-in-docs [verified]
Q: Do the needed functions exist in the windows-rs docs/source?
A: Confirmed in windows-docs-rs (0.62.2) and/or the tag-101 source.

DeviceAndDriverInstallation: SetupDiGetClassDevsW, SetupDiEnumDeviceInfo, SetupDiGetDevicePropertyW, SetupDiGetDeviceInstanceIdW, SetupDiDestroyDeviceInfoList, SetupDiBuildDriverInfoList, CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW (buffer: &mut [u16]), CM_Locate_DevNodeW, CM_Get_DevNode_Status, CM_Get_DevNode_PropertyW, SetupVerifyInfFileW, SetupIterateCabinetW, SetupCopyOEMInfW, SetupUninstallOEMInfW, DiInstallDriverW, DiRollbackDriver, DiUninstallDriverW, UpdateDriverForPlugAndPlayDevicesW, SIGNERSCORE_*, INSTALLFLAG_FORCE, ROLLBACK_FLAG_NO_UI.

Other modules: WinVerifyTrust; 36 CryptCAT* functions including CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminEnumCatalogFromHash and CryptCATCatalogInfoFromContext; SRSetRestorePointW; IUpdateSession; ShellExecuteExW; RegGetValueW; GetSystemFirmwareTable; IWbemLocator; CoInitializeEx.
Notes: Constants confirmed at tag 101:
- WINTRUST_ACTION_GENERIC_VERIFY_V2 = 00aac56b-cd44-11d0-8cc2-00c04fc295ee
- DRIVER_ACTION_VERIFY = f750e6c3-38ee-11d1-85e5-00c04fc295ee
- Restore: BEGIN_SYSTEM_CHANGE=100, END_SYSTEM_CHANGE=101, APPLICATION_INSTALL=0, DEVICE_DRIVER_INSTALL=10, MODIFY_SETTINGS=12, CANCELLED_OPERATION=13, MAX_DESC_W=256
- RESTOREPOINTINFOW {dwEventType, dwRestorePtType, llSequenceNumber: i64, szDescription: [u16;256]}
- WbemLocator CLSID = 4590f811-1d3a-11d0-891f-00aa004b2e24
- UpdateSession CLSID = 4cb43d7f-7eee-4906-8698-60da1c38f2fe

DIIRFLAG_* names were not seen in the windows-docs-rs index.
Sources: https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/DeviceAndDriverInstallation/index.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/DeviceAndDriverInstallation/fn.SetupDiGetClassDevsW.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/DeviceAndDriverInstallation/fn.DiRollbackDriver.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/DeviceAndDriverInstallation/fn.SetupVerifyInfFileW.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/DeviceAndDriverInstallation/fn.CM_Get_DevNode_PropertyW.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Security/WinTrust/fn.WinVerifyTrust.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Security/Cryptography/Catalog/index.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Restore/index.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/UpdateAgent/struct.IUpdateSession.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Shell/fn.ShellExecuteExW.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/SystemInformation/fn.GetSystemFirmwareTable.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Wmi/struct.IWbemLocator.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Registry/fn.RegGetValueW.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Com/fn.CoInitializeEx.html ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/Security/Cryptography/Catalog/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/SystemInformation/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/Wmi/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/101/crates/libs/windows/src/Windows/Win32/System/UpdateAgent/mod.rs

## Q6d-windows-sys-and-wmi [verified]
Q: Latest windows-sys and wmi crate versions and maintenance status.
A: windows-sys: latest 0.101.0 (2026-11-30); the previous release is 0.61.2.

wmi: latest 0.18.4 (2026-03-27); 0.18.0 was released 2025-11-01. It depends on windows >=0.59, <0.63 (features Win32_Foundation, Win32_Security, Win32_System_Com, Win32_System_Ole, Win32_System_Rpc, Win32_System_Wmi, Win32_System_Variant) and windows-core >=0.59, <0.63. Its types therefore cannot interoperate with windows 0.101; Cargo would build a second windows version. An unmerged Dependabot PR (#147, opened 2026-09-07) widens the windows-core range. The repo shows 4 open issues and 2 open PRs. It is maintained but lags the new windows release.
Sources: https://crates.io/api/v1/crates/windows-sys ; https://crates.io/api/v1/crates/wmi ; https://crates.io/api/v1/crates/wmi/0.18.4/dependencies ; https://github.com/ohadravid/wmi-rs ; https://github.com/ohadravid/wmi-rs/pulls ; https://docs.rs/windows-sys/0.61.2/windows_sys/Win32/Devices/DeviceAndDriverInstallation/fn.CM_Get_DevNode_PropertyW.html

## DESIGN IMPLICATIONS
- Run enumeration, property reads, INF signature checks and system-identity reads in the normal unelevated Tauri process. All of them worked unelevated in testing. Reserve the elevated helper for install-side calls: DiInstallDriverW, UpdateDriverForPlugAndPlayDevicesW, DiRollbackDriver and SRSetRestorePointW.
- Make CfgMgr32 the primary enumerator:
- CM_Get_Device_ID_List_SizeW/ListW with CM_GETIDLIST_FILTER_PRESENT (0x100), in a loop that retries on CR_BUFFER_SMALL (26).
- CM_Locate_DevNodeW with CM_LOCATE_DEVNODE_NORMAL (0).
- CM_Get_DevNode_PropertyW with two-call sizing.
- Map CR_NO_SUCH_VALUE (37) to None and CR_NO_SUCH_DEVNODE (13) to 'device removed'.
- Use SetupAPI only where it has no CfgMgr32 equivalent: SetupVerifyInfFileW, driver-info lists (DNF_* flags) and installation. Wrap HDEVINFO in an RAII guard that calls SetupDiDestroyDeviceInfoList.
- Write one DEVPROPTYPE-checked decoder for STRING 0x12, STRING_LIST 0x2012, GUID 0xD, FILETIME 0x10, UINT32 0x7, INT32 0x6 and BOOLEAN 0x11. Accept INT32 or UINT32 for ProblemCode, and treat every property as optional.
- Device model fields:
- InstanceId, HardwareIds, CompatibleIds, Class/ClassGuid, Manufacturer, Parent, LocationInfo, DevNodeStatus, ProblemCode and ProblemStatus.
- Display name: FriendlyName, else DeviceDesc, else BusReportedDeviceDesc. FriendlyName is set on only about a third of devices.
- Driver fields: DriverInfPath, DriverInfSection, DriverVersion, DriverDate (FILETIME), DriverProvider, MatchingDeviceId, DriverRank and DriverDesc.
- Use MatchingDeviceId and HardwareIds/CompatibleIds as the keys for vendor-catalog lookup. Map problem codes to UI states, reading the code only when DN_HAS_PROBLEM (0x400) is set:
- 1, 18 and 28 (with ProblemStatus 0xC0000490-0xC0000494): driver missing.
- 52: signature problem.
- 10, 31, 37, 39 and 43: failing driver.
- 22: disabled. Never auto-update.
- For signature status, a background worker calls SetupVerifyInfFileW once per unique INF (about 35-50 ms each) and caches the result by INF name plus file timestamp. It must interpret both TRUE+SIGNERSCORE_* and FALSE+ERROR_AUTHENTICODE_* results and store DigitalSigner and CatalogFile. Keep Win32_PnPSignedDriver (about 4.9 s) off the hot path; use it for diagnostics only.
- Build system identity from the BIOS registry values via RegGetValueW (fast, de facto names), validated against parsed SMBIOS Type 1/2 from GetSystemFirmwareTable(RSMB). Fall back to WMI. Persist the raw Manufacturer, ProductName, Family, SKU, Version and BaseBoardProduct strings so vendor keys can be recomputed when matching rules change.
- Write a vendor adapter for each OEM:
- HP: Win32_BaseBoard.Product (4-hex Platform ID) plus OS (win10/win11), OS version and bitness.
- Dell: SystemSKU as the candidate systemID, falling back to the model name.
- Lenovo: machine type taken from the MTM prefix in Model, with Version as the display name.
Adapters must handle many-to-many platform mappings and fail closed when nothing matches.
- Optionally compute CHIDs, which are case-sensitive and follow Microsoft's field order, to match CHID-targeted packages. Validate against ComputerHardwareIds.exe output before relying on them.
- Target windows = 0.101.0 (MSRV 1.85) with features: Win32_Foundation, Win32_Devices_DeviceAndDriverInstallation, Win32_Devices_Properties, Win32_System_Diagnostics_Debug, Win32_System_SystemInformation, Win32_System_Registry, Win32_System_Restore, Win32_System_Com, Win32_System_Ole, Win32_System_Variant, Win32_System_Wmi, Win32_System_UpdateAgent, Win32_Security_WinTrust, Win32_Security_Cryptography, Win32_Security_Cryptography_Catalog, Win32_UI_Shell.
- Do not use the wmi crate with windows 0.101, because wmi requires windows <0.63. Either call IWbemLocator directly or avoid WMI entirely; the registry and RSMB cover identity. Alternatively pin windows 0.62.2 across the workspace if the wmi crate is wanted.
- Code rules for 0.101: clear VARIANT/PROPVARIANT explicitly, since they no longer clear on drop. Make COM callback implementations (WUA progress callbacks, WMI sinks) 'static + Send + Sync. Check cfg gates against the 0.101 sources, because the hosted docs show 0.62.2.
- For downloaded packages, treat vendor hashes (Dell provides MD5 only) as integrity hints, not as trust. Base trust decisions on WinVerifyTrust (WINTRUST_ACTION_GENERIC_VERIFY_V2 for EXE/CAB; DRIVER_ACTION_VERIFY with a CryptCATAdmin catalog lookup for driver files) and on SetupVerifyInfFileW of the extracted INF before install.

## RISKS/UNKNOWNS
- Standard-user access is undocumented for CfgMgr32/SetupDi property reads, SetupVerifyInfFileW, RSMB and the WMI classes. It was verified only on one non-elevated Windows 11 build 26200 machine; Windows 10 is untested. The SetupDiGetDevicePropertyW docs even list ERROR_ACCESS_DENIED for non-admins.
- The behaviour of SetupVerifyInfFileW on an Authenticode-only (non-WHQL) INF is untested. SignerScore is not described on the struct page; its values come only from headers and the SetupAPI-log doc.
- DEVPKEY_Device_ProblemCode is documented as INT32 but returned UINT32 at runtime. DEVPKEY_Device_IsPresent has no Learn page. DriverLogoLevel is undocumented and was unset everywhere.
- The DriverRank signature-score byte was 0x00 for every installed driver, so it cannot tell inbox, WHQL and OEM-signed drivers apart.
- The BIOS registry value names are de facto; MS-SQMCS2 names only SystemSKU and ComputerHardwareId. They may be missing or empty on VMs or unusual firmware. Win32_ComputerSystemProduct.SKUNumber was empty locally.
- Only a community post says Dell systemID equals the SMBIOS SKU. Dell itself recommends matching on model name, and its mappings are many-to-many.
- Unverified: that the Lenovo machine type is the first 4 characters of the MTM, and Lenovo's catalog URLs. The HP file layout below hpia.hpcloud.hp.com/ref was not verified (the HPIA guide PDF was unreadable).
- Win32_PnPSignedDriver is documented only in archived 2018 docs, and the 4.9 s timing is a single local measurement.
- windows 0.101.0 is one week old (2026-11-30). docs.rs is a stub, windows-docs-rs still shows 0.62.2, there is no 0.100.0 on crates.io, and more breaking changes are possible. wmi 0.18.4 is incompatible. Tauri 2's own windows dependency version was not checked, so duplicate windows crates may increase build time.
- DIIRFLAG_* constant names for DiInstallDriverW were not confirmed in the windows-docs-rs index.
- CHID input normalization (string encoding and separators) was captured only as field combinations. An implementation needs parity tests against ComputerHardwareIds.exe.
- The SetupAPI reference pages carry a legacy banner. I found no CfgMgr32 replacement for SetupVerifyInfFileW or for driver-info lists, so reliance on SetupAPI remains.
