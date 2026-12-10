# oem_sources: OEM driver sources (Dell, HP, Lenovo, ASUS, Microsoft Surface; briefly Acer and MSI): official machine-readable catalogs, keys, metadata, signing, download hosts. Checked 2026-12-07.

## DELL-1 [verified]
Q: Which official Dell client catalogs exist, at what URLs, and how often are they updated?
A: Dell KB 000453493 lists these catalogs. The index, CatalogIndexPC.cab, is at https://dl.dell.com/catalog/CatalogIndexPC.cab. It is updated every Tuesday and Friday and used by DCU 3.0+, DCCRM and SupportAssist. Each platform has its own catalog, 'named by platform system identifier'. Its folder changes with every update, and its link is found inside the Index catalog. CatalogPC.cab is quarterly, for tools older than DCU 3.0. The others are DellSDPCatalogPC.cab (MECM) and DellAppCatalogPC.cab. KB 000122176 gives https://downloads.dell.com/catalog/DriverPackCatalog.cab. On 2026-12-07 the same CABs under https://downloads.dell.com/catalog/ returned 200 (application/vnd.ms-cab-compressed). The index was 454,946 B, Last-Modified 2026-12-04. dl.dell.com returned 403 from AkamaiGHost to both curl and WebFetch.
Notes: The DCU 3.1 guide (May 2020) says the default source location is downloads.dell.com. I could not open the internal path format from the index to the platform catalogs, because that needs CAB extraction.
Sources: https://www.dell.com/support/kbdoc/en-us/000453493/dell-client-commercial-pcs-update-catalog-cadences?lang=en ; https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog ; https://downloads.dell.com/catalog/CatalogIndexPC.cab (HEAD + 64-byte header) ; https://downloads.dell.com/catalog/CatalogPC.cab (HEAD + header) ; https://downloads.dell.com/catalog/DriverPackCatalog.cab (HEAD + header) ; https://dl.dell.com/catalog/CatalogIndexPC.cab (HEAD/1-byte GET -> 403) ; https://downloads.dell.com/topicspdf/command-update_Users-Guide4_en-us.pdf

## DELL-2 [verified]
Q: What format are the Dell catalogs and how is a model keyed?
A: Each catalog is a CAB wrapping one XML file. DriverPackCatalog.cab contains DriverPackCatalog.xml with root DriverPackManifest. The download URL is baseLocation + DriverPackage@path, and the catalog version format is YYYY.MM.RN. Dell's official schemas are https://downloads.dell.com/catalog/schema/DriverPackManifest.xsd, DataModelCore.xsd and Package.xsd (v2.19, updated 2023-03-20). Models are keyed by SupportedSystems/Brand/Model@systemID (xs:hexBinary, 'Represents the BIOS ID for the system') and Model@name ('SMBIOS name… Win32_ComputerSystem.Model'). The KB says one model name can map to several systemIDs and vice versa. It recommends 'name' because systemID 'is not readily accessible' via WMI. Platform catalogs are keyed by system identifier (KB 000453493).
Sources: https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog ; https://downloads.dell.com/catalog/schema/DriverPackManifest.xsd ; https://downloads.dell.com/catalog/schema/DataModelCore.xsd ; https://downloads.dell.com/catalog/schema/Package.xsd ; https://www.dell.com/support/kbdoc/en-us/000453493/dell-client-commercial-pcs-update-catalog-cadences?lang=en

## DELL-3 [verified]
Q: What per-package metadata do Dell catalogs carry (version, date, PnP IDs, OS, URL, hash, size, criticality)?
A: Package.xsd defines these SoftwareComponent attributes: releaseID, releaseDate, dateTime, vendorVersion, dellVersion, packageType, packageID, path, size, hashMD5 (optional), hash + hashAlgorithm (optional; enum SHA0|SHA1|SHA2|SHA256|SHA512), rebootRequired, signFile and predecessorID. Its elements are:
- Criticality@value: 1=Recommended, 2=Urgent, 3=Optional.
- SupportedDevices/Device@componentID, with PCIInfo (deviceID, vendorID, subDeviceID, subVendorID) or PnPInfo (PNPID|ACPIID + PnPProductID).
- SupportedSystems/Brand/Model@systemID.
- SupportedOperatingSystems/OperatingSystem (osCode, osVendor, osArch, majorVersion, minorVersion).

DriverPackage has hashMD5 (required), hash/hashAlgorithm (optional), format cab|zip|wim|exe and type win|winpe.
Notes: This is the schema only. I did not check whether live client catalogs actually fill in hash/hashAlgorithm=SHA256 or PCIInfo/PnPInfo. The OSD module's parser of CatalogPC.xml reads Manifest.SoftwareComponent: dateTime, dellVersion, vendorVersion, path, size, packageID, packageType, ReleaseID, HashMD5, Criticality, SupportedSystems.Brand.Model.systemID and OperatingSystem.osArch.
Sources: https://downloads.dell.com/catalog/schema/Package.xsd ; https://downloads.dell.com/catalog/schema/DataModelCore.xsd ; https://downloads.dell.com/catalog/schema/DriverPackManifest.xsd ; https://powershellgallery.com/packages/OSD/25.2.8.1/Content/Public/Functions/Catalogs/Parent/Get-DellSystemCatalog.ps1

## DELL-4 [partially_verified]
Q: Are Dell catalog CABs digitally signed, and how can they be verified?
A: KB 000122176 says the XML is 'compressed, digitally signed' as DriverPackCatalog.cab, but gives no way to verify it. I read only the 64-byte headers and the appended blobs of CatalogIndexPC.cab and DriverPackCatalog.cab, plus the header of CatalogPC.cab. All three set cfhdrRESERVE_PRESENT with a 20-byte reserve pointing to a PKCS#7 blob after the cabinet (10,432–11,064 B). That is the layout of an Authenticode-signed CAB. The signer is CN=Dell Technologies Inc., O=Dell Technologies Inc., OU=DUP Client Creation Service (Round Rock, TX), issued by DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1. The client CABs have no detached .sign or .sha512.sign file (404). Only the server catalog has one, Catalog.xml.gz.sha512.sign (200). To verify: WinVerifyTrust on the .cab, then pin the signer.
Notes: I did not run a cryptographic validation, because that needs the full CAB and the rules forbid downloading binaries. I did not check the per-platform catalogs.
Sources: https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog ; https://downloads.dell.com/catalog/CatalogIndexPC.cab (header + appended PKCS#7 bytes only) ; https://downloads.dell.com/catalog/DriverPackCatalog.cab (header + appended PKCS#7 bytes only) ; https://downloads.dell.com/catalog/CatalogPC.cab (header only) ; https://www.dell.com/support/kbdoc/en-us/000132986/dell-emc-catalog-links-for-poweredge-servers ; https://downloads.dell.com/catalog/CatalogPC.cab.sign (HEAD 404) ; https://downloads.dell.com/catalog/Catalog.xml.gz.sha512.sign (HEAD 200)

## DELL-5 [verified]
Q: Are Dell DUPs signed and downloaded over HTTPS from Dell domains? What does DCU do before installing?
A: KB 000127316 says each DUP is 'digitally signed by Dell using SHA256 or greater'. The DUP hash and signature are validated before deployment, and an invalid package will not install. Dell Repository Manager refuses unsigned DUPs. The DCU 3.1 User's Guide says:
- The default source location is downloads.dell.com.
- The install step is 'Digital signature validation and creation of a restore point'.
- DCU 'does not check for signatures on any source location that is not available in the Dell.com site'.

The DUP guide says a Windows DUP's signature is checked under file Properties > Digital Signatures. Dell's HTTPS catalog, schema and guide URLs on downloads.dell.com all returned 200.
Sources: https://www.dell.com/support/kbdoc/en-us/000127316/dell-update-package ; https://downloads.dell.com/topicspdf/command-update_Users-Guide4_en-us.pdf ; https://downloads.dell.com/topicspdf/dell-update-packages_users-guide_en-us.pdf

## DELL-6 [verified]
Q: What command-line switches and exit codes do Dell DUPs support, including extraction of driver/INF content?
A: Dell Update Packages User's Guide (June 2020), Windows CLI:
- /s or /silent (required with /e, /f, /c, /l and /u)
- /e=<path> or /extract=<path> (extracts all files)
- /drivers=<path> ('extracts only driver contents from the DUP')
- /driveronly
- /f or /force (downgrade)
- /c or /check
- /l=<file> (ASCII log) and /u=<file> (Unicode log)
- /r (reboot if required)
- /? or /h

KB 000148745 exit codes: 0 SUCCESSFUL, 1 UNSUCCESSFUL, 2 REBOOT_REQUIRED, 3 DEP_SOFT_ERROR, 4 DEP_HARD_ERROR, 5 QUAL_HARD_ERROR, 6 REBOOTING_SYSTEM, 7 password validation error, 8 DOWNGRADE_BAN, 9 RPM_VERIFY_FAILED, 10 EC_UNSPECIFIED_ERROR. The KB also notes that /e 'does not appear to be commonly supported on many DUP BIOS packages'.
Notes: The DUP guide covers the generic DUP framework and is largely server-oriented. Support for /drivers= on every client driver DUP is not guaranteed, so test each package type.
Sources: https://downloads.dell.com/topicspdf/dell-update-packages_users-guide_en-us.pdf ; https://www.dell.com/support/kbdoc/en-us/000148745/dup-bios-updates

## DELL-7 [partially_verified]
Q: How is the Dell systemID obtained on Windows?
A: Microsoft documents Win32_ComputerSystem.SystemSKUNumber as SMBIOS Type 1 'SKU Number' (Windows 10+), and Model as Type 1 'Product Name'. Dell's XSD calls systemID the hex 'BIOS ID'. The rest is community evidence only. One thread shows a DCU log 'Failed to get system ID from WMI using OEMStringArray Property', and a working PC whose OEMStringArray contains '1[0A20]'. Another Dell community thread matches SystemSKUNumber '0293' to a catalog SystemID. I found no official Dell document mapping systemID to a specific WMI property.
Notes: The '0293' thread is from search-result text only. I did not open that thread.
Sources: https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-computersystem ; https://downloads.dell.com/catalog/schema/DataModelCore.xsd ; https://www.dell.com/community/en/conversations/endpoint-management/dcus-servicelog-shows-failed-to-get-system-id-from-wmi-using-oemstringarray-property/6582fb6b10a0e11f6b7120c2

## HP-1 [verified]
Q: Where are HP Image Assistant reference files, and what is the URL pattern?
A: From the CMSL docs:
- Pattern: $ReferenceUrl/<pid>/<pid>_64_<10.0|11.0>.<osver>.cab, e.g. 83b2_64_10.0.2009.cab or 8a05_64_11.0.22h2.cab.
- Default ReferenceUrl: https://hpia.hpcloud.hp.com/ref/. Custom URLs 'must be HTTPS'.
- Parameters: Os win10|win11, OsVer from 1809 to 25H2, and -PreferLTSC.
- Get-HPSoftpaqList now defaults to https://workforceexperience.hp.com/services/srs/api/1.1/recommendations/ and falls back to hpia ref.

The HPIA guide names a primary location (https://hpia.hpcloud.hp.com/) and a secondary one (https://ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/), with automatic failover. HPIA's user agent is 'HPIA <major>.<minor>.<revision>'. Both hosts returned 200 with identical sizes, and so did ref/platformList.cab. Current versions: HPIA 5.3.7 (2026-09-08) and HPCMSL 1.9.1 (2026-11-13).
Notes: I did not inspect the XML schema inside the reference CAB. The format of the workforceexperience API is undocumented.
Sources: context7:/websites/developers_hp_hp-client-management_doc (mirror of developers.hp.com CMSL pages get-hpsoftpaqlist, new-hpdriverpack, new-hpuwpdriverpack, invoke-hprepositorysync; direct fetch returned 403) ; https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/HPIAUserGuide2.pdf ; https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html ; https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.22h2.cab (HEAD) ; https://ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/8a05/8a05_64_11.0.22h2.cab (HEAD) ; https://hpia.hpcloud.hp.com/ref/83b2/83b2_64_10.0.2009.cab (HEAD) ; https://hpia.hpcloud.hp.com/ref/platformList.cab (HEAD) ; https://www.powershellgallery.com/packages/HPCMSL

## HP-2 [verified]
Q: How is an HP model keyed?
A: Get-HPDeviceProductID: 'The product ID (Platform ID) is a 4-character hexadecimal string. It corresponds to the Product field in the Win32_BaseBoard WMI class.' Reference files sit in per-platform folders such as /ref/8a05/, using the lowercase ID in the path. CVA files list the applicable platforms as [System Information] SysIdNN=0x8F14 and SysNameNN=...
Sources: context7:/websites/developers_hp_hp-client-management_doc (get-hpdeviceproductid) ; https://ftp.hp.com/pub/softpaq/sp174501-175000/sp174560.cva

## HP-3 [verified]
Q: What per-SoftPaq metadata does HP publish in CVA files (hashes, PnP IDs, OS, install)?
A: A CVA is an INI-style text file next to each SoftPaq (…/spN.cva), CVASyntaxVersion 2.1A6. Sections and keys I saw:
- [General]: Version, Category (e.g. Driver-Network), VendorVersion.
- [Softpaq]: SoftpaqNumber, SupersededSoftpaqNumber, SoftPaqMD5, SoftPaqSHA256, SoftPaqSHA512.
- [Devices]: PnP IDs, e.g. PCI\VEN_8086&DEV_7F70='Intel WLAN AX211'.
- [Devices_INFPath]: e.g. W11_24H2_INFPath=src\Drivers.
- [System Information]: SysIdNN.
- [Operating Systems]: e.g. W11_24H2=OEM.
- [Install Execution]: SilentInstall, e.g. 'HPUP.exe'.
- [ReturnCode]: 0, 259 and 3010 mean success.
- [Private]: Private_SSMCompliant, DPB_Compliant, Private_ReleaseType (e.g. Routine).

The CVA itself is unsigned. CMSL Out-HPSoftpaqField exposes SoftPaqSHA256.
Notes: Size and ReleaseDate come from the reference data (Get-HPSoftpaqList output), not the CVA. I did not hash a SoftPaq .exe, so the hash semantics rest on the field names.
Sources: https://ftp.hp.com/pub/softpaq/sp173501-174000/sp173986.cva ; https://ftp.hp.com/pub/softpaq/sp174501-175000/sp174560.cva ; context7:/websites/developers_hp_hp-client-management_doc (out-hpsoftpaqfield, get-hpsoftpaqmetadata)

## HP-4 [verified]
Q: What is HP's SoftPaq download URL pattern, and is it HTTPS?
A: HP's driver-pack matrix links SoftPaqs as https://ftp.hp.com/pub/softpaq/sp<a>-<b>/sp<N>.exe, in buckets of 500 numbers (e.g. sp174501-175000/sp174560.exe). The .cva and .html files sit alongside and fetched fine over HTTPS. CMSL: with no URL given, 'ftp.hp.com is used via HTTPS protocol', and alternate URLs 'must be HTTPS'. Get-HPSoftpaqList output fields are Id, Name, Category, Version, Vendor, ReleaseType (Critical|Recommended|Routine), SSM, DPB, Url, ReleaseNotes, Metadata (the CVA URL), Size, ReleaseDate and UWP.
Sources: https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HP_Driverpack_Matrix_x64.html ; https://ftp.hp.com/pub/softpaq/sp173501-174000/sp173986.exe (HEAD only) ; context7:/websites/developers_hp_hp-client-management_doc (get-hpsoftpaq, get-hpsoftpaqlist)

## HP-5 [partially_verified]
Q: Where is HPClientDriverPackCatalog.cab, and what does it contain?
A: https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HPClientDriverPackCatalog.cab returned 200 (190,468 B, Last-Modified 2026-12-04). An identical-size copy is at https://ftp.hp.com/pub/caps-softpaq/cmit/HPClientDriverPackCatalog.cab. HP's Driver Packs page links the x86/x64 matrices in the same folder and says the packs contain drivers 'in .INF-based installation format'. I found no HP page that names the CAB itself. The OSDCloud module reads ProductOSDriverPack (SystemId, SystemName, OSName, OSId, SoftPaqId) and SoftPaq (Id, Url, MD5, DateReleased), both under NewDataSet/HPClientDriverPackCatalog.
Notes: I did not inspect the XML inside, so whether it has SHA256 or Size fields is unverified.
Sources: https://www.hp.com/us-en/solutions/client-management-solutions/drivers-pack.html ; https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HPClientDriverPackCatalog.cab (HEAD + header) ; https://ftp.hp.com/pub/caps-softpaq/cmit/HPClientDriverPackCatalog.cab (HEAD) ; https://www.powershellgallery.com/packages/OSDCloud/26.8.1.1/Content/private%5Ccore%5CGet-OSDCloudCatalogHP.ps1

## HP-6 [partially_verified]
Q: Are HP reference and driver-pack catalog CABs signed?
A: I found no HP document describing signature checks on these CABs. I read only the headers and appended blobs of 8a05_64_11.0.22h2.cab, ref/platformList.cab and HPClientDriverPackCatalog.cab. All three use the Authenticode-in-CAB layout: cfhdrRESERVE_PRESENT, a 20-byte reserve, and a 10,368-B PKCS#7 blob at the end. The signer is CN=HP Inc., O=HP Inc. (Palo Alto, CA), issued by DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1. To verify: WinVerifyTrust, then pin O=HP Inc. CVA files are plain text, so their only protection is HTTPS.
Notes: I did not run a full cryptographic validation.
Sources: https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.22h2.cab (header + appended PKCS#7 only) ; https://hpia.hpcloud.hp.com/ref/platformList.cab (header only) ; https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HPClientDriverPackCatalog.cab (header + appended PKCS#7 only)

## HP-7 [verified]
Q: How does HP verify SoftPaq authenticity, and what TLS does it require?
A: The HPIA guide says /VerifySoftPaq:<path> 'Verifies the specified SoftPaq EXE integrity/signature'. Its return codes:
- 1: SoftPaq not found.
- 2: exception.
- 3: signed by an invalid company.
- 4: authenticode failed.
- 5: certificate chain failed.

The HPUP.exe wrapper codes are 512 (file missing), 513 (exception), 514 ('not signed by HP'), 515 (WinVerifyTrust error), 516 (x509Chain error) and 517 (configuration file corrupted). HPIA code 4102 means 'TLS 1.2 or higher is required'. CMSL Get-HPSoftpaq 'performs a signature authentication check after a download'. By default it deletes files with an invalid or missing signature unless -KeepInvalidSigned is given.
Notes: The exact signer subject on SoftPaq EXEs was not checked.
Sources: https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/HPIAUserGuide2.pdf ; https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html ; context7:/websites/developers_hp_hp-client-management_doc (get-hpsoftpaq)

## HP-8 [partially_verified]
Q: Do HP SoftPaqs have documented silent and extract switches, and INF content?
A: Documented paths:
- CMSL Get-HPSoftpaq -Extract [-DestinationPath].
- CMSL -Action install|silentinstall. 'Silentinstall information is retrieved from the SoftPaq metadata (CVA)'.
- HPIA /Action:Extract and /SoftPaqExtractFolder:<path>.
- HPIA /InstallType:INFInstallable, which 'Selects SoftPaqs which are DPB-compliant'.

A CVA with DPB_Compliant=1 plus [Devices_INFPath] gives the INF folder after extraction, and driver packs ship INF drivers. Raw SoftPaq EXE switches such as '-pdf -f<path> -s' or '-e -s -f' appear only in an HP community FAQ (403 to fetch) and third-party pages.
Notes: The raw SoftPaq EXE switches are unverified. The 2018 HP imaging whitepaper I opened had no switch details.
Sources: context7:/websites/developers_hp_hp-client-management_doc (get-hpsoftpaq) ; https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/HPIAUserGuide2.pdf ; https://ftp.hp.com/pub/softpaq/sp173501-174000/sp173986.cva ; https://www.hp.com/us-en/solutions/client-management-solutions/drivers-pack.html

## LEN-1 [partially_verified]
Q: What is Lenovo's per-machine-type update catalog (System Update, Thin Installer, Update Retriever)?
A: I observed it on Lenovo's server but found it named in no Lenovo doc I could open:
- URLs: https://download.lenovo.com/catalog/<MT>_Win10.xml and <MT>_Win11.xml (text/xml, refreshed daily).
- Structure: root <packages count='N'>. Each <package> has <location> (the https URL of a descriptor XML under download.lenovo.com/pccbbs/...), <category>, <oslangs> and <checksum type='sha256'>.
- The checksum equals the descriptor's SHA-256 (12 of 12 matched).
- An unknown MT returns 404. An MT with no packages returns <packages count='0' />.
- The catalog file itself is unsigned.

Lenovo's docs say Lenovo.Client.Update 'is based on the LSU Client community solution'. LSUClient builds this URL from 'https://download.lenovo.com/catalog' + '${Model}_Win$OS.xml'.
Notes: Consumer MTs (e.g., 82JU, 82LM) also return catalogs. Lenovo docs describe System Update finding packages on 'Lenovo's Content Delivery Network' but do not name the URL scheme.
Sources: https://download.lenovo.com/catalog/21HM_Win11.xml ; https://download.lenovo.com/catalog/83DR_Win10.xml ; https://download.lenovo.com/catalog/ZZZZ_Win11.xml (HEAD 404) ; https://docs.lenovocdrt.com/guides/lcu/ ; https://github.com/jantari/LSUClient ; https://raw.githubusercontent.com/jantari/LSUClient/HEAD/public/Get-LSUpdate.ps1 ; https://raw.githubusercontent.com/jantari/LSUClient/HEAD/private/Get-PackagesInRepository.ps1

## LEN-2 [verified]
Q: What does a Lenovo package descriptor contain (PnP IDs, date, OS, hash, size, extract/install)?
A: The descriptor (<?pcdDescriptor version='0230'?>) contains:
- <Package name id version>, <Title><Desc>.
- <Severity type>, <Reboot type>, <PackageType type>.
- <ReleaseDate>YYYY-MM-DD</ReleaseDate>, <DiskSpaceNeeded>.
- <ExtractCommand>, e.g. 'n3xtc02w.exe /VERYSILENT /DIR=%PACKAGEPATH% /EXTRACT="YES"'.
- <Install rc='0,259,3010' type='cmd'><Cmdline>.
- <DetectInstall> / <DetectVersion>.
- <Dependencies>: _OS WIN11, _WindowsBuildVersion, and _Driver/HardwareID (e.g. PCI\VEN_8086&DEV_A76D) with a Version.
- <Files><Installer><File><Name>, <CRC>, <Size>.

<CRC> is a 64-hex SHA-256. It matched for the 6 sampled readmes whose size was unchanged; the other 6 readmes had been changed after publication. The installer <Size> (981280) equalled the HTTP Content-Length.
Notes: This was observed in Lenovo's own files. Lenovo publishes no schema doc, and I established that <CRC> holds SHA-256 by testing. The SU guide's IgnoreRMLicCRCSize setting confirms CRC and size checks for readme and license files.
Sources: https://download.lenovo.com/pccbbs/mobiles/n3xtc02w_2_.xml ; https://download.lenovo.com/pccbbs/mobiles/n3xtc02w.exe (HEAD only) ; https://download.lenovo.com/pccbbs/mobiles/n3xtc02w.txt ; https://download.lenovo.com/pccbbs/mobiles/n3acx09w_2_.xml ; https://download.lenovo.com/pccbbs/mobiles/n2tbr09w_2_.xml ; https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch6/

## LEN-3 [partially_verified]
Q: Are Lenovo catalogs and descriptors signed, and what does Lenovo's tooling verify?
A: All 12 sampled descriptors embed an enveloped XML-DSig (c14n-20010315). Older ones use rsa-sha1/sha1 and newer ones rsa-sha256/sha256. The X509 certificate is CN=Lenovo, O=Lenovo (Morrisville, NC), issued by DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1. Many of these certificates have expired (notAfter 2024-05-08, 2025-03-26, 2026-02-19), and XML-DSig has no timestamp. catalogv2.xml is also XML-DSig signed (rsa-sha1 with a sha256 digest; cert valid 2026-05-14 to 2027-06-17). The per-MT catalogs are unsigned. Lenovo.Client.Update docs: 'Digital signatures are verified to ensure package authenticity - unsigned packages are removed'. Checking can be turned off with -SkipSignatureCheck, and the module ships Lenovo.CertificateValidation.dll.
Notes: Lenovo docs do not say which signatures (XML-DSig or Authenticode on the EXE) Get-LnvUpdate checks.
Sources: https://download.lenovo.com/pccbbs/mobiles/n3xtc02w_2_.xml ; https://download.lenovo.com/pccbbs/mobiles/fwnva70_2_.xml ; https://download.lenovo.com/pccbbs/mobiles/n4ody12w_w10w11_2_.xml ; https://download.lenovo.com/cdrt/td/catalogv2.xml ; https://docs.lenovocdrt.com/guides/lcu/ ; https://docs.lenovocdrt.com/guides/lcu/functions/get-lnvupdate/

## LEN-4 [partially_verified]
Q: What is Lenovo's driver-pack catalog (catalogv2.xml)?
A: https://download.lenovo.com/cdrt/td/catalogv2.xml is 1,411,483 B, Last-Modified 2026-12-01. The legacy catalog.xml was last changed 2021-07-28. Structure of catalogv2.xml:
- <ModelList version='1.0'><Model name arch>, with <Types><Type>10M4</Type>….
- <BIOS version image date crc md5>URL</BIOS>.
- <SCCM os='win10|win11' version='22H2|*' date crc md5>https://download.lenovo.com/pccbbs/…exe</SCCM>.
- <HSA>, <GFX>, and <Tool name sha256 version> (e.g. System Update 5.08.03.59).

The crc values are 64-hex. Lenovo.Client.Scripting Find-LnvDriverPack returns OS, OSVersion, SHA256, MD5, DateReleased and URL, which matches this file.
Notes: No Lenovo doc page that I could open names catalogv2.xml.
Sources: https://download.lenovo.com/cdrt/td/catalogv2.xml ; https://download.lenovo.com/cdrt/td/catalog.xml (HEAD) ; https://docs.lenovocdrt.com/guides/lcsm/lcsm_top/

## LEN-5 [verified]
Q: How is a Lenovo model keyed, and what do the severity, reboot and package-type values mean?
A: Lenovo.Client.Scripting 2.4.2 (2026-04-16): Get-LnvMachineType 'Returns the 4-character machine type'. Find-LnvUpdate filter values:
- -PackageType: 1=App, 2=Driver, 3=BIOS, 4=Firmware.
- -RebootType: 1=Forced reboot, 3=Requires reboot, 4=Shutdown, 5=Delayed reboot.
- -Severity: 1=Critical, 2=Recommended, 3=Optional.
- -WindowsVersion: 10|11.

Lenovo.Client.Update 1.0.7 (2026-11-04) Get-LnvUpdate returns Title, Version, ReleaseDate, Category, Severity, URL, PackageID, FileSize, IsApplicable and IsInstalled. LSUClient takes the MT as the first 4 characters of CIM_ComputerSystem.Model. The SU guide says the tools detect 'machine type, model number'.
Sources: https://docs.lenovocdrt.com/guides/lcsm/lcsm_top/ ; https://docs.lenovocdrt.com/guides/lcu/ ; https://docs.lenovocdrt.com/guides/lcu/functions/get-lnvupdate/ ; https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch1/ ; https://raw.githubusercontent.com/jantari/LSUClient/HEAD/public/Get-LSUpdate.ps1

## MS-1 [verified]
Q: Does Microsoft Surface have an official driver catalog or API? How are drivers distributed?
A: No machine-readable catalog or API is documented. The Learn article 'Manage & deploy Surface driver & firmware updates' (updated 2026-11-10) lists these channels:
- Windows Update / WUfB.
- Intune with the Surface Management Portal.
- ConfigMgr.
- Per-model cumulative .msi files on www.microsoft.com/download/details.aspx?id=N. Example: id=106120 points to https://download.microsoft.com/download/b7ca2c3f-d320-4795-be0f-529a0117abb4/SurfaceLaptop7_ARM_Win11_26100_26.101.6391.0.msi (506.4 MB, HEAD 200).

The naming convention since Aug 2019 is [Product]_[Windows release]_[build]_[MSI version].[revision]. The download page shows no hashes. Windows 10 support ended Oct 14, 2025.
Sources: https://learn.microsoft.com/en-us/surface/manage-surface-driver-and-firmware-updates ; https://www.microsoft.com/download/details.aspx?id=106120 ; https://download.microsoft.com/download/b7ca2c3f-d320-4795-be0f-529a0117abb4/SurfaceLaptop7_ARM_Win11_26100_26.101.6391.0.msi (HEAD only)

## MS-2 [verified]
Q: How is a Surface model identified, and how are Surface MSIs installed?
A: The Surface System SKU reference says to read (Get-CimInstance -Namespace root\wmi -ClassName MS_SystemInformation).SystemSKU, e.g. Surface_Pro_9_2038 or Surface_Laptop_7th_Edition_For_Business_2036. The SKU tells apart devices that share a System Model. The MSIs are standard Windows Installer packages. Per the msiexec reference they install with msiexec /i <msi> /quiet (or /qn) /norestart, and /a means administrative installation. Microsoft documents no INF-extraction procedure for Surface MSIs. Each MSI bundles cumulative drivers and firmware (UEFI, EC, SAM, ME and others).
Notes: I did not check the Authenticode signer of the Surface MSIs.
Sources: https://learn.microsoft.com/en-us/surface/surface-system-sku-reference ; https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/msiexec ; https://learn.microsoft.com/en-us/surface/manage-surface-driver-and-firmware-updates

## ASUS-1 [partially_verified]
Q: Does ASUS have an official driver API or catalog?
A: I found no documented public API or catalog. ASUS's business 'Driver Management' page (PA4ITP, https://commercialservice.asus.com/) mentions Driver & Repacks, Driver Command, Image Maker, SCCM package generation and CVE insights, but no API or feed. The official support download pages list version, date, size and a 'SHA-256' value for each file. Their embedded data uses relative paths such as /pub/ASUS/Desktop/D700TD/X64W11_22H2_SWP_D700TD_03.01_SCCM_7f658c88.zip, which resolve at https://dlcdnets.asus.com (HEAD 200, Server AmazonS3). The page HTML also calls undocumented internal endpoints: www.asus.com/support/api/product.asmx/GetPDOS, GetPDCPUName, GetPDSupportTab, GetPDWarranty, and odinapi.asus.com/recent-data/apiv2/... These are fragile and unofficial.
Notes: The server-side HTML showed no driver-list endpoint; the list is likely loaded client-side. Do not hard-code any guessed endpoint.
Sources: https://www.asus.com/sg/business/services/driver-management/ ; https://www.asus.com/us/supportonly/d700td/helpdesk_download ; https://dlcdnets.asus.com/pub/ASUS/Desktop/D700TD/X64W11_22H2_SWP_D700TD_03.01_L.zip (HEAD only) ; https://dlcdnets.asus.com/pub/ASUS/Desktop/D700TD/X64W11_22H2_SWP_D700TD_03.01_SCCM_7f658c88.zip (HEAD only)

## ACER-1 [unverified]
Q: Does Acer have an official driver API or catalog?
A: I found none. Search turned up only the Acer 'Drivers and Manuals' web UI, which looks up a device by serial number, SNID or model. Acer product-support pages timed out and community.acer.com returned 403 from this environment. Acer's download host (e.g. global-download.acer.com) and whether Acer publishes hashes are unverified.
Sources: https://www.acer.com/us-en/support/product-support/PredatorPO3-620/downloads (timed out) ; https://www.acer.com/au-en/support/product-support/AN17-42 (timed out) ; https://community.acer.com/kb/articles/117-downloading-and-installing-drivers-for-acer-products (403)

## MSI-1 [unverified]
Q: Does MSI (Micro-Star) have an official driver API or catalog?
A: I found none. msi.com returned 403 to automated requests (WebFetch and plain curl). Search snippets show only web-UI guidance (download from the product support page; EXE, INF or BAT installers). MSI's download host (e.g. download.msi.com) and whether it publishes hashes or signatures are unverified.
Sources: https://www.msi.com/support/technical_details/NB_Driver_Update (403)

## ALLOW-1 [partially_verified]
Q: Which official download domains can go on the allow-list?
A: Verified:
- downloads.dell.com: Dell KBs and DCU default; HTTPS 200.
- dl.dell.com: named in a Dell KB, but returns Akamai 403 to non-browser clients.
- ftp.hp.com: CMSL default via HTTPS; SoftPaqs, CVAs and secondary reference files.
- hpia.hpcloud.hp.com: reference files and driver-pack catalog.
- download.lenovo.com: Lenovo docs link to /cdrt/; catalogs, descriptors and EXEs over HTTPS.
- download.microsoft.com and www.microsoft.com/download: Surface MSIs.

Partially verified:
- ftp.ext.hp.com: linked from an HP FAQ; serves HPIA.html.
- dlcdnets.asus.com: referenced on an ASUS support page; its /pub/ASUS/ paths return 200.
- workforceexperience.hp.com: CMSL default API, format undocumented.

Unverified: Acer (e.g. global-download.acer.com) and MSI (e.g. download.msi.com).
Sources: https://www.dell.com/support/kbdoc/en-us/000453493/dell-client-commercial-pcs-update-catalog-cadences?lang=en ; https://downloads.dell.com/topicspdf/command-update_Users-Guide4_en-us.pdf ; https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/HPIAUserGuide2.pdf ; https://www.hp.com/us-en/solutions/client-management-solutions/faq.html ; https://ftp.ext.hp.com/pub/caps-softpaq/cmit/HPIA.html (HEAD) ; https://docs.lenovocdrt.com/ ; https://www.microsoft.com/download/details.aspx?id=106120 ; https://www.asus.com/us/supportonly/d700td/helpdesk_download

## DESIGN IMPLICATIONS
- Build one trusted source provider for each of Dell, HP and Lenovo, each with the same stages: fetch the catalog, authenticate it, parse it, match devices, download the package and verify it. Surface, ASUS, Acer and MSI get the status 'no trusted machine-readable source', with a link to the vendor support page and/or the Windows Update path. ASUS page parsing, if built at all, stays behind an experimental opt-in flag.
- Identify the model through WMI with the wmi crate:
- Dell: Win32_ComputerSystem.SystemSKUNumber as systemID, falling back to an OEMStringArray entry like '1[XXXX]' and then Model name.
- HP: Win32_BaseBoard.Product (4 hex characters, lowercase in the reference path).
- Lenovo: first 4 characters of Win32_ComputerSystem.Model.
- Surface: root\wmi MS_SystemInformation.SystemSKU.
- CAB pipeline for Dell and HP:
1. Download to a private temp folder.
2. Run WinVerifyTrust on the .cab.
3. Require the leaf signer O='Dell Technologies Inc.' or 'HP Inc.', chaining to DigiCert. Pin on subject, not thumbprint, so certificate rotation does not break it.
4. Only then extract, using cabinet.dll FDI or expand.exe, into an isolated directory.
5. Parse the XML with DTDs and external entities disabled and with size limits.
- Lenovo pipeline:
1. HTTPS GET of https://download.lenovo.com/catalog/<MT>_Win11.xml (falling back to _Win10). The catalog is unsigned, so trust here rests on TLS plus the host allow-list.
2. Check each descriptor against its catalog <checksum type='sha256'>.
3. Optionally verify the XML-DSig. It must accept rsa-sha1 and rsa-sha256, and treat an expired Lenovo certificate as valid, since there is no timestamp.
4. Match _Driver/HardwareID against PnP IDs.
5. Download the installer from the descriptor's directory and check that <CRC> equals SHA-256(file) and <Size> matches. Ignore readme CRC mismatches.
- Accept a package only after all of these pass, and before showing the user the install confirmation:
- HTTPS on an exact-host allow-list for every hop. Disable automatic redirects, or re-check the allow-list after each one.
- The strongest published hash. That is HP SoftPaqSHA256/512, Lenovo CRC (SHA-256), or Dell hash/hashAlgorithm when present. Dell hashMD5 counts only as a corruption check.
- A valid Authenticode signature from the expected vendor (Dell, HP Inc., Lenovo).
- Matching inputs per vendor:
- Dell: SupportedDevices PCIInfo/PnPInfo, SupportedOperatingSystems, and Criticality (1=Recommended, 2=Urgent, 3=Optional).
- HP: CVA [Devices] and [Operating Systems] keys (e.g. W11_24H2), plus Private_ReleaseType.
- Lenovo: Dependencies (_Driver HardwareID, _OS, _WindowsBuildVersion) and Severity (1=Critical, 2=Recommended, 3=Optional).

Then compare against the installed driver version and date, from the device enumeration module.
- To keep rollback possible, prefer extracting INF payloads and installing through the driver store:
- Dell: '/s /drivers=<dir>' or '/s /e=<dir>'.
- HP: SoftPaq extraction plus [Devices_INFPath] when DPB_Compliant=1.
- Lenovo: <ExtractCommand>.

Use vendor silent installers only with an explicit 'no automatic rollback' warning: Dell '/s /l=<log>', the HP CVA SilentInstall command, or the Lenovo <Install> Cmdline. Exclude BIOS and firmware by default: Dell BIOS/firmware component types, HP Category BIOS/Firmware, Lenovo PackageType 3/4, and Surface MSIs because they bundle firmware.
- Normalize vendor exit codes:
- Dell: 0 SUCCESSFUL, 2 REBOOT_REQUIRED, 3 DEP_SOFT_ERROR (same or older version, so skip), 4 and 5 hard errors.
- HP: per the CVA [ReturnCode] list (0, 259 and 3010 are success).
- Lenovo: per the <Install rc='…'> list.

Treat everything else as failure and offer rollback.
- Networking:
- Use https://downloads.dell.com, not dl.dell.com, which sends 403 to non-browser clients. Send an honest, descriptive User-Agent and never spoof one.
- HP: hpia.hpcloud.hp.com first, with ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/ as fallback.
- Require TLS 1.2+ (HPIA requires it).
- Use conditional GET and a local cache. Dell's index changes Tuesday and Friday; Lenovo and HP reference data change about daily.
- Do not depend on HP's workforceexperience.hp.com recommendations API, whose format is undocumented. Use the documented reference-file layout <pid>/<pid>_64_<10.0|11.0>.<osver>.cab, with the OS version string lowercase, e.g. 22h2.
- Store provenance with every install record for the audit and rollback UI: catalog URL and version or date, package URL, hash and algorithm, signer subject and thumbprint, and vendor package ID (Dell releaseID, HP SoftPaq number, Lenovo package id).

## RISKS/UNKNOWNS
- Dell's per-platform catalog content was not inspected. Still unverified: whether live client catalogs fill in hash/hashAlgorithm (SHA-256) or only hashMD5, whether they carry PCIInfo/PnPInfo, the path format from the index to the platform catalogs, and whether the platform CABs are signed like the index.
- dl.dell.com sits behind Akamai and blocked non-browser clients with 403. If Dell moves the catalogs or DUPs there exclusively, the app may be blocked unless Dell offers an official route.
- For the CABs, the Authenticode layout and signer certificates were observed, but no full cryptographic validation was run. Signer subjects can change when certificates rotate (Dell's OU 'DUP Client Creation Service'; HP Inc.; Lenovo).
- HP: the XML schema inside the reference files and any per-entry hash fields are unverified. CMSL now defaults to an undocumented workforceexperience.hp.com API, so the reference files might be deprecated later. HPClientDriverPackCatalog.cab is not named on any HP page I could open. developers.hp.com blocks automated fetching, so the CMSL text was read through a Context7 mirror.
- HP CVA files and Lenovo per-MT catalogs are unsigned, so their integrity depends on TLS alone. Neither the CVA nor the Lenovo descriptor format has a published official schema.
- Lenovo: the URL scheme <MT>_Win10/11.xml is not documented by Lenovo. Descriptor XML-DSig certificates are often expired with no timestamp, and older descriptors use SHA-1. Readme CRCs are frequently stale. Coverage for consumer machine types (IdeaPad, Legion) is unclear.
- Raw installer switches vary by package. HP SoftPaq EXE switches are unverified, and Dell /e and /drivers= are not supported by every DUP. Lenovo extract commands differ per package, so always read <ExtractCommand>.
- Surface: no API, Download Center IDs change between releases, no published hashes, and the MSI signer was not verified. MSIs bundle firmware that generally cannot be rolled back.
- ASUS: the internal web endpoints are undocumented and may change or be blocked. Acer and MSI could not be checked at all, because their sites timed out or returned 403 to automated access.
- Vendor terms of use for automated use of catalogs and download hosts were not reviewed. Rate limits and bot protection could also affect production use.
- All dates, sizes and versions are as observed on 2026-12-07 and may change.
