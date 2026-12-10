# chip_vendors: Chip vendor driver sources (NVIDIA, AMD, Intel, Realtek) — lookup endpoints, package formats, signers, hosts, OEM guidance, Windows Update coverage, checksums (verified 2026-12-07)

## nvidia-lookup-endpoint [partially_verified]
Q: NVIDIA: official documented API/endpoint to look up the latest driver?
A: Conclusion: only undocumented endpoint. No documented public lookup API found; the only official machine-readable NVIDIA feed found (docs.nvidia.com/datacenter/tesla/drivers/releases.json) lists Linux data-center runfiles only. Reputable OSS (TinyNvidiaUpdateChecker, ZenitH-AT/nvidia-update) call GET https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid={pfid}&osID={osID}&dch=1 (TNUC appends &numberOfResults=10&languageCode=1078). JSON: Success, IDS[n].downloadInfo{Version, DownloadURL, ReleaseDateTime, IsWHQL, IsCRD, DetailsURL, ReleaseNotes,...}. pfid/osID come from https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3 (GPUs) / TypeID=4 (OS; XML LookupValueSearch>LookupValues>LookupValue{Name,Value}; Windows 10 64-bit=57, Windows 11=135). Live 2026-12-07: pfid 933 (RTX 3070) -> 621.47 (Dec 01, 2026). processFind.aspx: not seen in current OSS code (unverified).
Notes: UNDOCUMENTED / FRAGILE. ZenitH-AT/nvidia-data generates gpu-data.json (desktop/notebook name->pfid) and os-data.json from lookupValueSearch TypeID=3/4. The ElPumpo/TinyNvidiaUpdateChecker repo now resolves to HawaiiBeach/TinyNvidiaUpdateChecker (GitHub API download_url). nvidia-update allows overriding the service URL (.com -> .cn).
Sources: https://github.com/ZenitH-AT/nvidia-update ; https://raw.githubusercontent.com/ZenitH-AT/nvidia-update/main/nvidia-update.ps1 ; https://github.com/ElPumpo/TinyNvidiaUpdateChecker ; https://api.github.com/repos/ElPumpo/TinyNvidiaUpdateChecker/contents/TinyNvidiaUpdateChecker ; https://raw.githubusercontent.com/HawaiiBeach/TinyNvidiaUpdateChecker/master/TinyNvidiaUpdateChecker/MainConsole.cs ; https://raw.githubusercontent.com/HawaiiBeach/TinyNvidiaUpdateChecker/master/TinyNvidiaUpdateChecker/Handlers/OldMetadataHandler.cs ; https://github.com/ZenitH-AT/nvidia-data ; https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=4 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=2&languageCode=1033 ; https://docs.nvidia.com/datacenter/tesla/drivers/releases.json

## nvidia-lookup-observed-behaviour [partially_verified]
Q: NVIDIA: observed (undocumented) behaviour of the lookup service — deviceID, locale, flags
A: Observation only, no docs or OSS usage: the response 'Request' echo lists params incl. deviceID, psid, languageCode, isWHQL, beta, sort1, numberOfResults, theUserRequestedCRD. deviceID (hex PCI DEV, no prefix) works without pfid: 2484 -> 621.47; 1180 (GTX 680) -> 475.14 'GeForce Security Update Driver' (Jul 09, 2024). Adding upCRD=0 returned only Game Ready (IsCRD=0); without it the Studio driver (IsCRD=1) came first. Without languageCode, results mixed locales (en-GB, tr, th) with different hosts. The Studio entry reported IsWHQL '0' although its filename ends -whql.exe, so metadata flags are unreliable.
Notes: Parameter semantics inferred from a handful of live calls on 2026-12-07; not tested at scale (notebook device IDs, multi-GPU, unsupported GPUs).
Sources: https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&deviceID=2484&osID=57&dch=1&numberOfResults=1&languageCode=1033 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&deviceID=1180&osID=57&dch=1&numberOfResults=1&languageCode=1033&upCRD=0 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=3 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=2&languageCode=1033&upCRD=0

## nvidia-package-format [partially_verified]
Q: NVIDIA: package format; INF inside; official INF-only package?
A: One self-extracting .exe per release/form factor, ~1.04 GB (621.47 Game Ready: Content-Length 1,035,605,192). OSS (nvidia-update) extracts it with 7-Zip/WinRAR and keeps Display.Driver, NVI2, EULA.txt, ListDevices.txt, setup.cfg, setup.exe; TNUC's minimal install needs 7-Zip/WinRAR/NanaZip. NVIDIA officially documents: setup.exe -s -n Display.Driver (silent, display driver only; -n suppresses the reboot prompt) and -log:<dir> -loglevel:6; exit code 0 = success, 1 = success but reboot required. No official INF-only/ZIP GeForce package found; an INF+CAT form exists only via the Microsoft Update Catalog.
Notes: The installer URL was HEAD-requested only (no body downloaded). The SFX/7-Zip nature and folder layout come from OSS behaviour, not NVIDIA docs. The INF file name inside Display.Driver was not verified. NVIDIA's documented uninstall uses NVI2.DLL,UninstallPackage Display.Driver -silent -n.
Sources: https://raw.githubusercontent.com/ZenitH-AT/nvidia-update/main/nvidia-update.ps1 ; https://github.com/ElPumpo/TinyNvidiaUpdateChecker ; https://docs.nvidia.com/datacenter/tesla/driver-installation-guide/windows.html ; https://us.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe

## nvidia-signer [partially_verified]
Q: NVIDIA: Authenticode signer subject on installers/catalogs
A: User-mode NVIDIA EXEs (local read-only check): CN=NVIDIA Corporation, OU=2008B9F, O=NVIDIA Corporation, L=Santa Clara, S=California, C=US (a second variant had OU=1004yx4). Issuer: CN=DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1. NVIDIA driver-package catalogs and .sys files are catalog-signed by Microsoft Windows Hardware Compatibility Publisher, not NVIDIA. On the NVIDIA dev forum (Oct–Nov 2026), Nsight VSE 2026.3.0 shipped signed by an untrusted 'NVIDIA DVS Dev Signing' certificate, whereas 2026.2.0 used a DigiCert-issued 'NVIDIA Corporation' cert. NVIDIA staff then uploaded a fixed build.
Notes: No official NVIDIA document stating the subject was found. The OU value varies between certificates, so match CN+O, not the full DN.
Sources: https://forums.developer.nvidia.com/t/nsight-visual-studio-edition-installer-signed-with-an-untrusted-nvidia-dvs-dev-signing-certificate/387261 ; local read-only check on a Windows 11 x64 machine (pnputil /enum-drivers; Get-AuthenticodeSignature on installed NVIDIA binaries/DriverStore), 2026-12-07

## nvidia-download-hosts [verified]
Q: NVIDIA: official download hosts and URL patterns
A: The DownloadURL host depends on locale: languageCode=1033 gives us.download.nvidia.com; 1078 or omitted gives uk.download.nvidia.com; other locales gave tr. and th.download.nvidia.com. international.download.nvidia.com serves the same path (HEAD 200, identical Content-Length and ETag hash part as us.). Patterns: https://us.download.nvidia.com/Windows/{ver}/{ver}-desktop-win10-win11-64bit-international-dch-whql.exe; Studio: ...-international-nsd-dch-whql.exe; notebook: .../{ver}-notebook-win10-win11-64bit-international-dch-whql.exe; release notes: .../{ver}-geforce-win11-x64-release-notes.pdf. No Referer is needed: HEAD without one returned 200.
Notes: Download URLs were HEAD-requested only. The service itself never returned international.download.nvidia.com in these tests, although the host works.
Sources: https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=2&languageCode=1033 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=2&languageCode=1078 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=3 ; https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=1007&osID=57&dch=1&numberOfResults=1&languageCode=1033&upCRD=0 ; https://us.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe ; https://international.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe

## nvidia-oem-guidance [verified]
Q: NVIDIA: guidance on OEM-customized (notebook) drivers
A: Yes. NVIDIA's own driver metadata (ReleaseNotes field for notebook pfid 1007, RTX 4060 Laptop GPU) says Game Ready/Studio drivers can be installed on supported notebook GPUs, but the notebook OEM provides certified drivers for the specific model, and NVIDIA recommends checking with the OEM for updates. OtherNotes: notebooks with Hybrid Power technology are unsupported (Optimus is supported); some Sony VAIO and Fujitsu notebooks are excluded and their users are referred to the OEM.
Notes: nvidia.com driver pages are script-rendered; the text was read from the same NVIDIA service those pages use.
Sources: https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=1007&osID=57&dch=1&numberOfResults=1&languageCode=1033&upCRD=0 ; https://raw.githubusercontent.com/ZenitH-AT/nvidia-data/main/gpu-data.json

## nvidia-windows-update [verified]
Q: NVIDIA: published to Windows Update / Microsoft Update Catalog?
A: Yes. The catalog lists 'NVIDIA Display Driver Update (32.0.15.9671)' (Drivers (Video), Windows 11 24H2+ Servicing Drivers, 6/8/2026, 1165.2 MB), 'NVIDIA Driver Update (32.0.15.8195)' (11/17/2025) and older 'NVIDIA - Display - 32.0.15.7700'. Lag: 621.47 (Dec 1, 2026) maps to 32.0.16.2147 under TNUC's last-5-digits rule (31.0.15.3623 -> 536.23). The catalog returned no result for that version on 2026-12-07, while a search for 32.0.15.9671 returned 136 rows.
Notes: Catalog presence is verified. The lag conclusion relies on the OSS version-mapping rule (partially verified).
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=NVIDIA%20Display ; https://www.catalog.update.microsoft.com/Search.aspx?q=32.0.16.2147 ; https://www.catalog.update.microsoft.com/Search.aspx?q=32.0.15.9671 ; https://raw.githubusercontent.com/HawaiiBeach/TinyNvidiaUpdateChecker/master/TinyNvidiaUpdateChecker/Handlers/GPUHandler.cs

## nvidia-checksums [partially_verified]
Q: NVIDIA: published checksums?
A: None found. The lookup service's downloadInfo (about 43 fields) has no hash field. Driver detail pages are script-rendered and showed none. A 2019 NVIDIA developer-forum question asking for MD5/SHA checksums has no NVIDIA answer. The CDN ETag (e.g. '510ba01f…:timestamp') is undocumented and must not be treated as a checksum. Integrity must rely on Authenticode.
Notes: This is an absence-of-evidence finding.
Sources: https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=933&osID=57&dch=1&numberOfResults=1 ; https://www.nvidia.com/en-us/drivers/details/288950/ ; https://forums.developer.nvidia.com/t/md5-or-sha-checksum/79361

## amd-lookup-endpoint [partially_verified]
Q: AMD: official documented API/endpoint to look up the latest driver?
A: Conclusion: link-out only. No documented API found. Official product pages carry direct links: https://www.amd.com/en/support/downloads/drivers.html/{category}/{family}/{series}/{product}.html (e.g. .../graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html). AMD's own installer/Auto-Detect tool uses an undocumented JSON version feed on drivers.amd.com (fetched once: version strings and URLs, no hashes). No reputable OSS consumer was found, so it is neither named nor recommended. Reputable OSS (Chocolatey amd-ryzen-chipset, source github.com/dmariogatto/choco) hardcodes versioned URLs plus its own SHA-256 instead of querying an API.
Notes: Per policy, the feed URL is omitted because no reputable open-source project uses it. amd.com did not answer the plain HTTP fetcher; its pages were read in a real browser.
Sources: https://www.amd.com/en/support/downloads/drivers.html/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html ; https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-7000-series/amd-ryzen-3-7335u.html ; https://community.chocolatey.org/packages/amd-ryzen-chipset/2026.5.18

## amd-package-format [verified]
Q: AMD: package formats; INF-only offered?
A: Each product page offers two .exe files: the Auto-Detect and Install web installer (46 MB; 48,361,360 bytes) and the full 'AMD Software: Adrenalin Edition 26.11.2 WHQL (Recommended)' package (887 MB, 2026-11-18). The full-package filename varies by product: ...-26.11.2-win11-b.exe for RX 9070 XT, ...-win11-a.exe for Ryzen 3 7335U. The installer first unpacks setup files, then offers install types Default, Minimal and Driver Only. Its Factory Reset option removes earlier AMD software, pauses Windows Update and makes rollback to previous drivers impossible. Chipset package: amd_chipset_software_{ver}.exe, silent switch /S (per Chocolatey). No consumer INF-only package was found.
Notes: RSX2-INSTALL was last updated Feb 9, 2026. The linked 'Radeon Software Command Line Installation User Guide' PDF now redirects to AMD's documentation hub (not verified). The /S switch comes from OSS only.
Sources: https://www.amd.com/en/support/downloads/drivers.html/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html ; https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-7000-series/amd-ryzen-3-7335u.html ; https://www.amd.com/en/resources/support-articles/faqs/RSX2-install.html ; https://community.chocolatey.org/packages/amd-ryzen-chipset/2026.5.18

## amd-signer [unverified]
Q: AMD: Authenticode signer subject on installers/catalogs
A: Unverified. No AMD-signed binaries were available for local inspection, and no AMD page states the certificate subject. Third-party listings suggest variants of 'Advanced Micro Devices, Inc.', so do not hard-code a subject until checked on a genuine AMD installer. WHQL catalogs in AMD packages would be Microsoft-signed (see the cross-cutting finding). AMD's KB GPU-KB99 says hotfix releases may contain unsigned drivers (installer error 99) and suggests disabling Driver Signature Enforcement as a workaround.
Notes: The app must never disable Driver Signature Enforcement. Treat unsigned AMD hotfix packages as non-installable.
Sources: https://www.amd.com/en/resources/product-security/bulletin/amd-sb-9027.html ; https://www.amd.com/en/resources/support-articles/faqs/GPU-KB99.html

## amd-download-hosts [verified]
Q: AMD: official download hosts, URL patterns, Referer requirement
A: Host: drivers.amd.com. Patterns on official pages: https://drivers.amd.com/drivers/whql-amd-software-adrenalin-edition-{ver}-win11-{a|b}.exe and https://drivers.amd.com/drivers/installer/{branch, e.g. 26.20}/whql/amd-software-adrenalin-edition-{ver}-minimalsetup-{yymmdd}_web.exe. Chipset: https://drivers.amd.com/drivers/amd_chipset_software_{ver}.exe. AMD's Download-Incomplete article says downloads are refused when linked from outside AMD.com or sent without an HTTP referrer. Tested: HEAD without Referer -> 302 to https://www.amd.com/en/resources/support-articles/faqs/Download-Incomplete.html; with Referer https://www.amd.com/ -> 200 application/octet-stream. The download page states that clicking Download means agreeing to the EULA.
Notes: Download URLs were HEAD-requested only. Chocolatey sends Referer https://www.amd.com/en/support/chipsets/amd-socket-am4/a320. Spoofing the Referer runs against AMD's stated intent.
Sources: https://www.amd.com/en/resources/support-articles/faqs/download-incomplete.html ; https://www.amd.com/en/support/downloads/drivers.html/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html ; https://drivers.amd.com/drivers/installer/26.20/whql/amd-software-adrenalin-edition-26.11.2-minimalsetup-261118_web.exe ; https://community.chocolatey.org/packages/amd-ryzen-chipset/2026.5.18 ; https://github.com/subhra74/xdm/pull/824

## amd-oem-guidance [verified]
Q: AMD: guidance on OEM-customized drivers
A: Yes. Ryzen mobile driver pages carry a laptop/All-In-One notice: AMD recommends OEM-provided drivers, which are customized and validated for system-specific features. If problems occur with the AMD.com Adrenalin package, AMD says to install the OEM drivers for full support and compatibility.
Sources: https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-7000-series/amd-ryzen-3-7335u.html

## amd-windows-update [verified]
Q: AMD: published to Windows Update / Microsoft Update Catalog?
A: Yes. The catalog lists 'Advanced Micro Devices, Inc. Display Driver Update (32.0.32015.5008)' (Drivers (Video), Windows 11 22H2/24H2/25H2 Servicing Drivers, 10/9/2026, 803.7 MB), plus 32.0.31048.1 and 32.0.21045.12008. AMD's installer documents Windows Update interference: error 205 (Windows Update may have reverted the driver), errors 202/206 (Windows Update running or pending), and Factory Reset pausing Windows Update.
Notes: The mapping between Adrenalin release numbers (e.g. 26.11.2) and Windows driver versions (32.0.x) was not established, so catalog lag versus amd.com could not be measured.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=Advanced%20Micro%20Devices%20Display ; https://www.amd.com/en/resources/support-articles/faqs/RSX2-install.html

## amd-checksums [partially_verified]
Q: AMD: published checksums?
A: None published. A DOM scan of two official product pages (RX 9070 XT, Ryzen 3 7335U) found no SHA/MD5/checksum text, only revision, file size and release date. Chocolatey maintainers compute their own SHA-256. Integrity must rely on Authenticode.
Notes: This is an absence-of-evidence finding.
Sources: https://www.amd.com/en/support/downloads/drivers.html/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html ; https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-7000-series/amd-ryzen-3-7335u.html ; https://community.chocolatey.org/packages/amd-ryzen-chipset/2026.5.18

## amd-update-channel-security [verified]
Q: AMD: official evidence about insecure vendor update channels
A: AMD-SB-9027 (first published 2026-06-09, updated 2026-08-06) covers CVE-2026-40677, CVSS 4.0 score 7.7. AMD optional tools used insecure HTTP transport without digital-signature verification, allowing a man-in-the-middle to achieve code execution. Mitigated versions: AMD Management Console 14.0.0, Ryzen Master 2.14.3, µProf 5.3.
Notes: This supports verifying signatures independently of any vendor update channel.
Sources: https://www.amd.com/en/resources/product-security/bulletin/amd-sb-9027.html

## intel-lookup-endpoint [partially_verified]
Q: Intel: official documented API/endpoint to look up the latest driver?
A: Conclusion: link-out only. No documented API exists; HTML scraping is possible but fragile. Intel DSA, the official client, is documented to use www.intel.com, dsadata.intel.com and downloadmirror.intel.com on port 443, plus localhost ports 28385-28389. Its backend API is undocumented, and no reputable OSS consumer was found. Reputable OSS (the OSDeploy OSD PowerShell module's Get-IntelGraphicsDriverPack) scrapes download pages at https://www.intel.com/content/www/us/en/download/{id}/{slug}.html. It extracts downloadmirror .zip links and reads HTML meta tags, and records no hash.
Notes: The KB 000023000 'Intel DSA Fundamentals' article was last reviewed 07/07/2025. A live check of page 18231 did not show a 'DownloadVersion' meta tag, suggesting the OSD scraping approach is already brittle (unconfirmed).
Sources: https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html ; https://www.intel.com/content/www/us/en/support/topics/idsa-faq.html ; https://www.powershellgallery.com/packages/OSD/26.7.6.1/Content/Public%5CFunctions%5CCatalogs%5CIntel%5CGet-IntelGraphicsDriverPack.ps1 ; https://www.powershellgallery.com/packages/OSD/25.3.1.1/Content/Catalogs/IntelGraphicsDriverPack.json

## intel-package-format [verified]
Q: Intel: package formats; INF/ZIP for IT admins?
A: Graphics (Arc/Iris Xe, ID 785597): 32.0.101.9175 WHQL, Nov 4, 2026, offered only as gfx_win_101.9175.exe (862.6 MB) plus a release-notes PDF and readme.txt. KB 000005488: ZIPs are not provided for all graphics drivers; they target system administrators, integrators and OEMs, and most users should use the self-extracting EXE. Wi-Fi for IT Administrators (ID 18231): v24.80.0, Oct 20, 2026, WiFi-24.80.0-Driver64-Win10-Win11.zip (71.7 MB), a drivers-only package meant to be extracted and deployed on many systems. So INF-style ZIPs are official for some product lines but not for current graphics.
Notes: KB 000005488 was last reviewed 02/06/2025. KB 000057389 documents the installer's clean-installation checkbox.
Sources: https://www.intel.com/content/www/us/en/download/785597/intel-arc-iris-xe-graphics-windows.html ; https://www.intel.com/content/www/us/en/support/articles/000005488/graphics.html ; https://www.intel.com/content/www/us/en/download/18231/intel-proset-wireless-software-and-wi-fi-drivers-for-it-administrators.html

## intel-signer [partially_verified]
Q: Intel: Authenticode signer subject on installers/catalogs
A: Local read-only check. Intel EXEs: CN=Intel Corporation, O=Intel Corporation, L=Santa Clara, S=California, C=US (issuer CN=Sectigo RSA Code Signing CA). EV variant: CN=Intel Corporation, OU=OWR-EV, O=Intel Corporation, STREET=2200 Mission College Blvd, ..., SERIALNUMBER=2189074 (issuer CN=COMODO RSA Extended Validation Code Signing CA). Most Intel driver-package catalogs are signed by Microsoft Windows Hardware Compatibility Publisher. A few Intel software-component extension INF catalogs were vendor-signed CN=Intel Corporation (Sectigo). INF Provider strings vary: 'Intel Corporation', 'Intel', 'INTEL', 'Intel(R) Corporation'.
Notes: No Intel page states the signer. The DN differs between the standard and EV certificates, so match CN+O.
Sources: local read-only check on a Windows 11 x64 machine (pnputil /enum-drivers; Get-AuthenticodeSignature on installed Intel binaries and DriverStore catalogs), 2026-12-07

## intel-download-hosts [verified]
Q: Intel: official download hosts
A: downloadmirror.intel.com/{numericId}/{filename}. Examples: https://downloadmirror.intel.com/932449/gfx_win_101.9175.exe (HEAD 200, 904,495,280 bytes, Last-Modified 2026-11-30 although the page date is 2026-11-04) and https://downloadmirror.intel.com/930341/WiFi-24.80.0-Driver64-Win10-Win11.zip (HEAD 200, 75,205,598 bytes). The download page requires accepting an Intel license agreement in its UI before the download starts. The mirror itself answered HEAD without any Referer or cookie.
Notes: Mirror URLs were HEAD-requested only. The Wi-Fi IT package is covered by a Limited Distribution License Agreement (Commercial Use) [v2021.05.11].
Sources: https://www.intel.com/content/www/us/en/download/785597/intel-arc-iris-xe-graphics-windows.html ; https://www.intel.com/content/www/us/en/download/18231/intel-proset-wireless-software-and-wi-fi-drivers-for-it-administrators.html ; https://downloadmirror.intel.com/932449/gfx_win_101.9175.exe ; https://downloadmirror.intel.com/930341/WiFi-24.80.0-Driver64-Win10-Win11.zip ; https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html

## intel-oem-guidance [verified]
Q: Intel: guidance on OEM-customized vs generic drivers
A: Yes, explicit. KB 000058958: Intel's generic graphics driver is not validated for your specific PC; install a newer OEM driver if one exists. On 6th Gen and newer platforms, OEM customizations persist across upgrades, and OEMs can maintain them via Windows Update. Download page 785597: the generic driver overwrites the OEM driver, and corporate customers should use OEM drivers. The Wi-Fi page says the manufacturer may have changed or replaced Intel's driver and advises consulting it first. KB 000057389 says Intel supplies generic drivers and recommends checking the manufacturer first.
Notes: KB 000058958 was last reviewed 02/07/2025; KB 000057389 on 09/09/2026.
Sources: https://www.intel.com/content/www/us/en/support/articles/000058958/graphics.html ; https://www.intel.com/content/www/us/en/download/785597/intel-arc-iris-xe-graphics-windows.html ; https://www.intel.com/content/www/us/en/download/18231/intel-proset-wireless-software-and-wi-fi-drivers-for-it-administrators.html ; https://www.intel.com/content/www/us/en/support/articles/000057389/graphics.html

## intel-windows-update [verified]
Q: Intel: published to Windows Update / Microsoft Update Catalog?
A: Yes. The catalog lists 'Intel Corporation Display Driver Update (32.0.101.8991)' (Windows 10 Vibranium+ Servicing / Upgrade & Servicing, 8/23/2026, 744.8 MB), 32.0.101.8860 (6/24/2026) and 32.0.101.7088 (6/16/2026). Intel's site already offers 32.0.101.9175 (Nov 4, 2026), so the catalog lags. Intel's graphics page lists Windows Update offering an older driver after install as a known issue. KB 000058958 says OEMs deliver their customizations via Windows Update.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=Intel%20Corporation%20Display ; https://www.intel.com/content/www/us/en/download/785597/intel-arc-iris-xe-graphics-windows.html ; https://www.intel.com/content/www/us/en/support/articles/000058958/graphics.html

## intel-checksums [verified]
Q: Intel: published checksums?
A: Yes, but SHA-512 rather than SHA-1/SHA-256. Each file on a download page shows a 'SHA512:' label with 128 hex characters. Verified on graphics page 785597 (gfx_win_101.9175.exe) and Wi-Fi IT page 18231 (WiFi-24.80.0-Driver64-Win10-Win11.zip: f21b10f08bfd29b6c89784b1648eda9486c41b0bc29f6c8ffd9a80f37605654d06fed15aa86d362286ce85b6bf36aae9f74eddeb9984a98aa7504f8eba8525e6).
Notes: The task's SHA1/SHA256 assumption is outdated for current pages. The hash appears only in page HTML, with no API.
Sources: https://www.intel.com/content/www/us/en/download/785597/intel-arc-iris-xe-graphics-windows.html ; https://www.intel.com/content/www/us/en/download/18231/intel-proset-wireless-software-and-wi-fi-drivers-for-it-administrators.html

## realtek-lookup-endpoint [verified]
Q: Realtek: official documented API/endpoint to look up the latest driver?
A: Conclusion: link-out only. There is no API. Download lists live at https://www.realtek.com/Download/List?cate_id={id} (584 = PCIe FE/GbE/2.5GbE/5G/10G controllers; 593 = HD Audio Codecs software). Each item links to /Download/ToDownload?mode={first|second}&type={direct|agree}&downloadid={n} ('Fast Download' / 'Alternative Link'). The interstitial's script calls /Download/SubmitDownloadRequest?downloadItemid={n}&mode=..., then redirects to /Download/Captcha?token=.... type=agree also requires ticking a terms checkbox. A non-browser GET returned an empty 200 body (bot protection). Automated download is neither feasible nor acceptable.
Notes: The CAPTCHA was not attempted. The flow was read from realtek.com's own page script.
Sources: https://www.realtek.com/Download/List?cate_id=584 ; https://www.realtek.com/Download/List?cate_id=593&menu_id=298 ; https://www.realtek.com/Download/ToDownload?mode=first&type=direct&downloadid=4103

## realtek-package-format [partially_verified]
Q: Realtek: package formats; INF-only offered?
A: NIC list (cate 584): 'Win10/Win11 Auto Installation Program (NDIS)' 10.80.50 and 'Win11 Auto Installation Program (NetAdapterCx)' 11.031.50, both 2026/10/05 at 3–5 MB. There are also 'Not Support Power Saving', Server 2022/2025 and DASH variants. The container type is not stated. Audio list (cate 593) has only the legacy HD Audio R2.83 (2024) for Vista–Win10, as 'Driver only (ZIP file)' (409 MB) or 'Driver only (Executable file)'. realtek.com has no Windows 11/UAD (6.0.x) audio package; those appear only via the Microsoft Update Catalog or OEMs.
Notes: Package contents (setup.exe vs INF) were not inspected because downloading is CAPTCHA-gated.
Sources: https://www.realtek.com/Download/List?cate_id=584 ; https://www.realtek.com/Download/List?cate_id=593&menu_id=298 ; https://www.realtek.com/Download/Index?cate_id=195&menu_id=298

## realtek-signer [partially_verified]
Q: Realtek: Authenticode signer subject
A: Local read-only check. Realtek EXEs: CN=Realtek Semiconductor Corp., O=Realtek Semiconductor Corp., L=Hsinchu City, C=TW, SERIALNUMBER=22671299, OID.2.5.4.15=Private Organization, ... (one variant has L=HSINCHU). Issuer: CN=DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1. Realtek driver-package catalogs are signed by Microsoft Windows Hardware Compatibility Publisher. INF Provider strings: 'Realtek' and 'Realtek Semiconductor Corp.'.
Notes: No Realtek page states the signer. The locality field varies, so match CN+O.
Sources: local read-only check on a Windows 11 x64 machine (pnputil /enum-drivers; Get-AuthenticodeSignature on installed Realtek binaries and DriverStore catalogs), 2026-12-07

## realtek-download-hosts [partially_verified]
Q: Realtek: official download hosts
A: The entry point is www.realtek.com (/Download/ToDownload..., mode=first or mode=second). The final file host is unverified because the flow passes a CAPTCHA, which was not attempted. The site's CSP header lists wwwfile.realtek.com, realtekcdn.akamaized.net and rt-cdn-edp1.azureedge.net, but which of them serves driver files is unknown.
Sources: https://www.realtek.com/Download/ToDownload?mode=first&type=direct&downloadid=4103 ; https://www.realtek.com/Download/List?cate_id=584

## realtek-oem-guidance [unverified]
Q: Realtek: guidance on OEM-customized drivers
A: No OEM or system-manufacturer guidance was found on Realtek's NIC (584) or audio (593) download lists. In practice, current Realtek UAD audio drivers (6.0.x) reach users through Windows Update/OEMs, not realtek.com.
Sources: https://www.realtek.com/Download/List?cate_id=584 ; https://www.realtek.com/Download/List?cate_id=593&menu_id=298

## realtek-windows-update [verified]
Q: Realtek: published to Windows Update / Microsoft Update Catalog?
A: Yes. Audio: 'Realtek Semiconductor Corp. MEDIA Driver Update (6.0.10013.1)' (Drivers (Sound), Windows 10 Vibranium+ including S, 7/6/2026, 13.1 MB) and 6.0.9977.1 (4/13/2026, Windows 11 22H2/25H2). Networking: 'Realtek Semiconductor Corp. Net Driver Update (6102.24.108.354)' (5/18/2026), 'Realtek Net Driver Update (1125.30.50.508)' (5/7/2026) and 1168.29.50.202 (2/1/2026).
Notes: Catalog titles use both 'Realtek' and 'Realtek Semiconductor Corp.'.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=Realtek%20Semiconductor%20Corp.%20MEDIA ; https://www.catalog.update.microsoft.com/Search.aspx?q=Realtek%20Net

## realtek-checksums [partially_verified]
Q: Realtek: published checksums?
A: None. A DOM scan of the NIC list page found no SHA/MD5/checksum text, and the audio list page shows none either.
Notes: This is an absence-of-evidence finding.
Sources: https://www.realtek.com/Download/List?cate_id=584 ; https://www.realtek.com/Download/List?cate_id=593&menu_id=298

## xc-whcp-catalog-signing [verified]
Q: Cross-vendor: who signs catalogs of vendor driver packages distributed via WHCP/Windows Update, and how do WHCP and attestation signing differ?
A: Microsoft signs them. Microsoft always returns its own signed .cat for an approved submission and discards partner catalogs. When re-signing, it appends a Microsoft SHA-2 embedded signature, overwrites vendor embedded signatures, and creates a new catalog signed with a Microsoft SHA-2 certificate. To tell the types apart, check the 'Windows Hardware Driver Verification' EKU on the catalog's signing cert: the OID ends in 5 for WHCP and in 1 for attestation. Attestation-signed drivers for retail audiences are not published on Windows Update.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-validate ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation

## xc-whcp-catalog-subject [partially_verified]
Q: Cross-vendor: exact subject/issuer/EKUs of Microsoft-signed vendor catalogs
A: Observed locally on NVIDIA, Intel and Realtek packages. Subject: CN=Microsoft Windows Hardware Compatibility Publisher, O=Microsoft Corporation, L=Redmond, S=Washington, C=US. Issuer: CN=Microsoft Windows Third Party Component CA 2012. EKUs: 1.3.6.1.4.1.311.10.3.5, 1.3.6.1.4.1.311.10.3.39 and 1.3.6.1.5.5.7.3.3. pnputil /enum-drivers shows the same CN in 'Signer Name'. A 2012 Microsoft Q&A answer (no staff label) describes this as the publisher name Microsoft uses for WHQL-signed third-party software.
Notes: Inbox drivers showed CN=Microsoft Windows with issuers 'Microsoft Windows Production PCA 2011' and 'Microsoft Windows Production PCA 2026 RSA2048-SHA256', so intermediates rotate. Pin on EKU plus the Microsoft root, not on the issuer name.
Sources: https://learn.microsoft.com/en-us/answers/questions/2526977/does-microsoft-know-about-microsoft-windows-hardwa ; local read-only check on a Windows 11 x64 machine (pnputil /enum-drivers; Get-AuthenticodeSignature on DriverStore catalogs), 2026-12-07

## xc-cross-signed-trust-removal [verified]
Q: Cross-vendor: 2026 Windows policy on vendor-only (cross-signed) kernel drivers
A: Microsoft Windows IT Pro Blog (Mar 26, 2026; v3.0 updated Oct 22, 2026). From the April 2026 update, Windows 11 24H2/25H2/26H1 and Windows Server 2025 begin removing trust for drivers from the legacy cross-signed program. Evaluation mode audits driver loads. Enforcement activates only if every loaded driver is trusted after 250 hours plus 3 restarts (Server: 2). Microsoft keeps an allow list of reputable cross-signed drivers; other exceptions need an App Control policy signed by a Secure Boot PK/KEK authority. WHCP-signed drivers remain trusted.
Notes: The policy is still evolving; the post has been revised three times.
Sources: https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818

## xc-vulnerable-driver-blocklist [verified]
Q: Cross-vendor: can Windows refuse a properly signed vendor driver?
A: Yes. Microsoft's vulnerable driver blocklist has been on by default since the Windows 11 2022 update. It is also enforced when HVCI (memory integrity), Smart App Control or S mode is active, and is updated quarterly and through monthly Windows updates. A signed vendor driver on the blocklist will be blocked from loading.
Notes: The page (ms.date 2026-05-01) no longer embeds the XML; the list is distributed via aka.ms/VulnerableDriverBlockList (not opened).
Sources: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules

## DESIGN IMPLICATIONS
- Make Windows Update / Microsoft Update Catalog the default and only fully automated install source. All four vendors publish there, and the packages are INF plus a Microsoft-signed .cat, which fits PnP staging and rollback. Treat vendor sites as a 'newer version exists' signal.
- Classify vendor sources this way. NVIDIA: optional experimental adapter on the undocumented AjaxDriverService, behind a remote kill switch and strict JSON schema validation. Intel: link-out, plus verification of a file the user downloaded themselves. AMD and Realtek: link-out only, to the official product or list page.
- Never automate around vendor gates. AMD needs an amd.com Referer, and clicking Download counts as EULA acceptance. Intel requires license acceptance in its UI. Realtek routes downloads through terms plus a CAPTCHA. Spoofing or bypassing any of these would accept terms on the user's behalf.
- Use an HTTPS-only download host allowlist with no redirects off it: {us,uk,tr,th,international}.download.nvidia.com (or a suffix rule on '.download.nvidia.com') and downloadmirror.intel.com. drivers.amd.com and Realtek are deliberately not automated.
- Verify vendor installers with Authenticode (WinVerifyTrust-based, revocation on, timestamp required) and match signer CN and O exactly: NVIDIA 'NVIDIA Corporation', Intel 'Intel Corporation', Realtek 'Realtek Semiconductor Corp.'. Ignore OU, L, STREET, SERIALNUMBER and EV attributes, because observed DNs vary (NVIDIA OU=2008B9F vs 1004yx4; Realtek L=Hsinchu City vs HSINCHU; Intel standard vs EV). Keep AMD's expected subject as unresolved configuration until it is verified.
- For INF driver packages, require the catalog to chain to Microsoft with EKU 1.3.6.1.4.1.311.10.3.5 (WHCP). Reject attestation-only (EKU ending .1) and vendor-only cross-signed kernel drivers, which lose trust on Windows 11 24H2+/Server 2025 under the 2026 policy. Pin on EKU plus the Microsoft root, not on the intermediate CA name.
- Never offer packages that need Driver Signature Enforcement or test-signing turned off. AMD hotfix packages can contain unsigned drivers (installer error 99); surface them as not installable.
- Integrity: only Intel publishes hashes (SHA-512, in page HTML). For Intel, fetch the official page over HTTPS at verification time and compare SHA-512 before the Authenticode check. NVIDIA, AMD and Realtek publish no hashes, so Authenticode is the sole integrity control. Never treat CDN ETags as checksums.
- Never trust vendor metadata flags such as NVIDIA IsWHQL, which was inconsistent for Studio drivers. Derive trust only from verified signatures on the downloaded file.
- Identify vendors by PCI VEN/DEV from PnP hardware IDs, not INF Provider strings, which vary ('Intel', 'INTEL', 'Intel Corporation', 'Intel(R) Corporation'; 'NVIDIA', 'NVIDIA Corporation'; 'Realtek', 'Realtek Semiconductor Corp.'). NVIDIA = 10DE is confirmed via TinyNvidiaUpdateChecker code; confirm the AMD, Intel and Realtek IDs against the PCI ID registry.
- Build OEM-aware UX. Detect laptop/AIO (TinyNvidiaUpdateChecker uses Win32_SystemEnclosure.ChassisTypes in {1,8,9,10,11,12,14,18,21,31,32}) and OEM-customized drivers. On such systems default to Windows Update/OEM, show the vendor's OEM caveat (NVIDIA notebook, AMD laptop/AIO, Intel generic-overwrites-OEM), and require an explicit extra confirmation before replacing an OEM driver.
- Rollback: create a System Restore point and export the currently installed driver package(s) before any vendor installer runs. Never select AMD Factory Reset, which AMD documents as making rollback impossible. Assume vendor clean-install options remove old packages from the driver store.
- After installing a vendor driver, watch for Windows Update reverting or replacing it (AMD error 205; an Intel known issue) and tell the user. Changing Windows Update driver policy is a system-settings change that needs explicit user consent.
- Elevation boundary: lookups, downloads and verification run unelevated; only the final install step runs elevated. For NVIDIA the documented silent flags are 'setup.exe -s -n Display.Driver' with -log:<dir> -loglevel:6. Exit code 1 means success with a reboot required.
- Downloads are large (NVIDIA ~1.04 GB, AMD ~887 MB, Intel ~863 MB). Use resumable .part files, HEAD Content-Length checks and free-space checks, and verify only after the download completes, as TinyNvidiaUpdateChecker does.
- In the UI, label results as 'available from Microsoft (installable)' or 'newer on vendor site (opens browser)'. The catalog lags vendor sites: NVIDIA 621.47 (Dec 2026) was absent, and Intel's catalog shows 32.0.101.8991 while the site has 32.0.101.9175.
- Send NVIDIA lookups with languageCode=1033 for stable us. hosts. Cache results, rate-limit requests and use a generic User-Agent. Map product families via lookupValueSearch TypeID=3/4 data, or the observed deviceID parameter as an unsupported fallback.

## RISKS/UNKNOWNS
- NVIDIA AjaxDriverService and lookupValueSearch are undocumented and could change, be blocked or carry restrictive terms of use. The semantics of deviceID, upCRD and languageCode are inferred from a few live calls only.
- NVIDIA's download licence/EULA terms for automated downloads were not checked.
- AMD's Authenticode subject is unverified because no AMD binaries were available. The mapping between Adrenalin versions and Windows driver versions is unknown. Package filenames vary per product (-win11-a/-b), so download URLs cannot be derived from a device ID. AMD's own JSON feed exists but is not usable under the 'reputable OSS only' rule.
- Intel has no API, and HTML scraping is brittle: the OSD module's meta-tag approach did not match the live page. The mirror file's Last-Modified (2026-11-30) is later than its page date (2026-11-04), suggesting in-place re-uploads, so cached SHA-512 values could go stale. ZIP/INF availability is inconsistent across Intel product lines.
- Realtek's final download host and the container format of its NIC packages are unverified (CAPTCHA-gated). No OEM guidance was found on realtek.com. Its generic audio driver is legacy (R2.83, 2024).
- The vendor signer DNs come from a single Windows 11 machine. Vendors rotate certificates and CAs (DigiCert G4, Sectigo, COMODO EV seen) and occasionally ship mis-signed builds (NVIDIA Nsight 'DVS Dev Signing', Nov 2026), so the allowlists need remote updatability.
- The exact Microsoft catalog subject CN is confirmed only by local observation and a 2012 community Q&A answer, not an official doc page. Microsoft intermediates rotate (Third Party Component CA 2012/2014; Production PCA 2026 seen on inbox drivers).
- The 2026 cross-signed trust-removal policy is still being revised (v3.0, Oct 2026), and the contents of Microsoft's allow list are unknown, so some vendor-signed packages may load on some machines but not others.
- Catalog lag is inferred from TinyNvidiaUpdateChecker's 5-digit NVIDIA version mapping and from first-page catalog search results. Catalog ordering and coverage are not documented here.
- Bot protection on amd.com and realtek.com also blocks simple programmatic page reads (the HTTP fetcher timed out on amd.com; realtek.com returned empty bodies), so even link-health checks may fail.
