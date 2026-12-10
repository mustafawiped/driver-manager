# verify_6: adversarial fact-check of V-24, V-33, V-38

Checked 2026-12-10. Method: every claim treated as suspect; accepted only when a primary source opened in this
session settles it. Web pages, JSON, XML, text and one vendor-advisory PDF only. No executable, archive, CAB,
security catalog or driver package was downloaded or run. Dell CABs and the Dell catalog CAB were checked with
HTTP HEAD only (status, Last-Modified, size, ETag). Two Dell archive HTML pages were fetched as HTML. Local
evidence for V-38 came from reading this PC's own `C:\Windows\INF\setupapi.dev*.log` files and inbox INF text, plus
`sc qc PlugPlay`; no hardware IDs, serials or user details are recorded here or were sent anywhere.

Verdict scale: confirmed / corrected / refuted / unverifiable. Finding status: verified (primary source opened),
verified (observed) (seen directly, one machine or one live query), partially_verified, unverified, contradicted.

## Summary table

| ID | Claim (short) | Verdict | Confidence | One-line reason |
|---|---|---|---|---|
| V-24 | Dell DriverPackCatalog still lists Win7/8.1 packs for 2012-era models (E6430); hashes and base locations; archive retirement date | unverifiable | high | The only listing source is the signed CAB, which may not be opened under the research rules; no HTML/XML rendition exists; no retirement date is published anywhere (the archive's own "Learn more" link is dead) |
| V-33 | Consumer ESU runs through 2027-10-12; ESU does or does not change driver servicing on 22H2 | corrected | high (date) / low (drivers) | Date confirmed by three Microsoft pages (extension announced 2026-06-25); no Microsoft source links ESU to driver offers or Catalog publishing; ESU is "security updates only" |
| V-38 | Windows 10/11 still call co-installers and class installers of older signed INF packages during install, in a privileged account | confirmed | high (co-installers) / medium (third-party class installers) | Synaptics advisory CVE-2025-11772 (2025-12-01: co-installer runs a tool "with elevated privileges"), Reversec (2025-12-15: "as SYSTEM", "modern Windows 10 and 11") and Plug and Pwn (DEF CON 34, August 2026: SYSTEM on fully updated Windows 11); Learn: core install runs as LocalSystem; local logs on Windows 11 26H2 show co-installer calls |

---

## V-24. Dell DriverPackCatalog: Win7/8.1 packs for 2012-era models, hashes, base locations; static-archive retirement

Verdict: **unverifiable** (confidence high that it cannot be settled from public HTML; the CAB check stays a lab task).

Findings
1. [verified] Dell KB 000122176 "Driver Pack Catalog" (Version 11, Last Modified 09 Nov 2026), re-read 2026-12-10:
   - "Driver Packs are built and released only for client operating systems such as Windows XP, Windows Vista,
     Windows 7, Windows 8, Windows 8.1" (no Windows 10/11 named: stale text).
   - "The driver Pack Catalog contains only the latest Driver Packs for a given Model and Operating System." and
     "The earlier versions are removed from the site with every update."
   - Catalog URLs: `https://downloads.dell.com/catalog/DriverPackCatalog.cab`,
     `ftps://downloads.dell.com/catalog/DriverPackCatalog.cab`, `ftps://ftps.dell.com/catalog/DriverPackCatalog.cab`;
     the XML is "compressed, digitally signed and delivered over the Internet as" a CAB.
   - Attributes named: baseLocation, path, hashMD5 ("MD5 for .EXE file"), size, dateTime, format, vendorVersion,
     dellVersion, releaseID, type, baseLocationAccessProtocols. No SHA-256. "By Default HTTP and FTP are allowed."
   - The KB names no models and gives no per-model OS list.
   - https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog
2. [verified (observed)] HEAD, 2026-12-10:
   - `https://downloads.dell.com/catalog/DriverPackCatalog.cab`: 200, Last-Modified Wed, 09 Dec 2026 10:24:21 GMT,
     337,273 bytes, ETag "dccb5074c787dd1:0". (oem_legacy saw 2026-11-24; the catalog was republished since.)
   - `https://dl.dell.com/catalog/DriverPackCatalog.cab`: identical (same ETag, date, size).
   - `https://downloads.dell.com/catalog/DriverPackCatalog.xml`: 404. No plain-XML rendition exists.
   - `CatalogPC.cab` on both hosts: 200, Last-Modified 23 Jun 2026, 3,064,394 bytes, same ETag.
   The CAB was **not** opened (research rule). So whether the current catalog lists E6430 Win7 or Win8.1 packs, and
   with which `hashMD5` and `baseLocation`, is not known.
3. [verified] Per-model Dell KB pages that used to describe old packs are gone: WebFetch of
   `https://www.dell.com/support/kbdoc/000122052` (Latitude E6430/E6430ATG Windows 8 Driver CAB, still in search
   indexes) and `https://www.dell.com/support/kbdoc/en-sg/000121931/latitude-6430u-windows-8-driver-cab` returned
   404 on 2026-12-10, while 000122176, 000109893 (v240, 2026-11-13), 000180534 (v159, 2026-11-24) and 000124139
   (v30, 2026-11-02) returned 200 with the same tool.
4. [verified] Current Dell pack pages are Windows 10/11 only: 000109893 (Latitude driver packs, v240, 2026-11-13) has
   only Windows 10 and 11 columns and no E6430; 000180534 (Family Driver Packs, v159, 2026-11-24) covers only
   Windows 10/11 and says packs are "sustained based on Microsoft's Windows life cycle"; 000124139 (v30,
   2026-11-02) says the format "is changing from .cab to DUP" while "the older Driver Packs still support .cab
   format", and has no older-OS links.
5. [verified (observed)] Static archive, 2026-12-10:
   - `https://downloads.dell.com/published/pages/index.html`: 200, Last-Modified Fri, 11 Sep 2020 15:53:36 GMT,
     443,155 bytes (also served at `https://dl.dell.com/published/pages/index.html`, same ETag). Banner: "This page
     is to be retired." with a "Learn more" link to `https://www.dell.com/support/article/SLN321834`, which returns
     404 (WebFetch); a web search for SLN321834 finds nothing. **No retirement date is published.**
   - `https://downloads.dell.com/published/pages/latitude-e6430.html`: 200, Last-Modified 2020-09-11, same banner;
     819 unique links. CAB links include Win7 A03 to A13 (latest `/FOLDER03481138M/1/E6430-win7-A13-YTNXR.CAB`),
     Win8 A00 to A06, Win8.1 A00 to A03 (latest `/FOLDER02757548M/1/E6430-Win8.1-A03-P20XM.CAB`), Win10 A00 to A01
     (latest `/FOLDER03647870M/1/E6430-win10-A01-6GCWC.CAB`), WinPE packs.
   - The archive pages contain no MD5 or SHA strings at all: files reached through the archive have no published
     hash.
   - HEAD of the three latest CABs: all 200 over HTTPS; sizes 790,325,198 / 737,841,711 / 674,383,165 bytes;
     Last-Modified 30 Jun 2020 (a 2020 re-upload timestamp, not the release date); **Content-Type text/plain**.
6. [verified] Dell KB 000324804 (v5, Last Modified 23 May 2026; PowerEdge Enterprise Catalogs): "The latest version
   of the Dell Enterprise Catalogs may not be available at downloads.dell.com" because of "potential sync delays";
   workaround: use `https://dl.dell.com/catalog/...` and "change the portal name to dl.dell.com in place of
   downloads.dell.com". It says other catalog types "may also be affected" (client catalogs not named).
7. [unverified, third-party] Foundry (an OSD tool) GitHub issue #448 (opened 2026-10-16): Dell's
   `DriverPackCatalog.cab` "version 2026.10.02 (Last-Modified 2026-10-14)" listed "842 driver packs instead of 1125,
   and only 5 Windows 11 packs instead of 292"; restored days later; removed files stayed downloadable. Not a Dell
   source; it does mention neither Windows 7 nor 8.1. Shows the catalog can shrink and recover within days.
   https://github.com/foundry-osd/foundry/issues/448

What would settle V-24: open the signed `DriverPackCatalog.cab` in the Phase 5 lab VM (after its Authenticode check),
count `DriverPackage` entries whose `SupportedSystems` include E6430-era models and whose `osCode` is Windows 7 or
8.1, record `baseLocation`, `baseLocationAccessProtocols`, `path` and `hashMD5`, and keep the CAB as a dated fixture.
Re-check `SLN321834`/the archive banner each release; no date exists today.

Design effect (D35 Dell adapter):
- Yield for 2012-era Dell models stays unknown; keep "Win7/8.1 packs flagged" as a possibility, not a promise.
- Allow-list `dl.dell.com` as an official alias of `downloads.dell.com` (identical catalog ETag; Dell documents the
  swap in KB 000324804). The `baseLocation` rewrite must accept both and still reject other hosts and schemes.
- MD5 stays the only published hash (corruption check only). The archive has no hashes, which is one more reason
  for "no static-archive scraping in v1".
- Do not rely on `Content-Type` for Dell downloads (CABs are served as text/plain); sniff the CAB signature
  (`MSCF`) and size before verification.
- Treat catalog shrinkage as transient: cache the last verified catalog, and never turn "entry missing today" into
  "no driver exists" without a second fetch.
- Do not plan around an archive retirement date: none is published; Dell is already removing per-model legacy KB
  pages (000122052, 000121931).

---

## V-33. Windows 10 consumer ESU through 2027-10-12; does ESU change driver servicing (WU offers, Catalog) on 22H2?

Verdict: **corrected** (the date is confirmed; the driver half is unverifiable and needs exact wording).

Corrected claim: Windows 10 consumer ESU runs through 2027-10-12. Microsoft extended it on 2026-06-25 from the
original end of 2026-10-13, which is the date in C-27's search snippet. No Microsoft source says that ESU changes
driver servicing. Microsoft defines ESU as critical and important security updates only, and it excludes
non-security updates. Hardware Dev Center still accepts Windows 10 HLK packages. Drivers labelled for Windows 10
are still being published to the Catalog (an entry dated 2026-12-01 was observed). Whether Windows Update keeps
offering drivers to Windows 10 22H2 PCs, enrolled in ESU or not, is undocumented and unverified.

Findings
1. [verified] Consumer ESU page (`https://www.microsoft.com/en-us/windows/extended-security-updates`, no page date):
   "Both enrollment options provide extended security updates through October 12, 2027." and "You can enroll in
   ESU any time until the program ends on October 12, 2027"; "ESU enrollment does not provide other types of fixes,
   feature improvements, or product enhancements." Drivers are not mentioned.
2. [verified] Windows Experience Blog post of 2025-06-24 ("Stay secure with Windows 11, Copilot+ PCs and Windows 365
   before support ends for Windows 10"), editor's note dated **June 25, 2026**: the ESU program "for personal use
   devices is being provided for an additional year, with coverage now available through Oct. 12, 2027." The post
   says ESU "doesn't include new features, non-security updates, design change requests or technical support."
   https://blogs.windows.com/windowsexperience/2025/06/24/stay-secure-with-windows-11-copilot-pcs-and-windows-365-before-support-ends-for-windows-10/
3. [verified] End-of-support page (`https://www.microsoft.com/en-us/windows/end-of-support`): "ESU updates will only be
   provided through October 12, 2027, regardless of when you enroll."; "ESU includes critical and important security
   updates only."; Microsoft 365 security updates on Windows 10 continue "ending on October 10, 2028". No sentence
   with October 13, 2026 remains (C-27's snippet is the superseded text; search indexes still show it for en-US).
4. [verified] Learn "Extended Security Updates (ESU) program for Windows 10" (updated 2026-11-12): commercial devices
   can get "security updates for a maximum of three years after end of support"; ESU excludes "New features",
   "Customer-requested nonsecurity updates", "Design change requests"; without ESU, from 2025-10-14 Microsoft no
   longer provides "Quality updates (including security and reliability fixes)". Drivers are not mentioned.
   https://learn.microsoft.com/en-us/windows/whats-new/extended-security-updates
5. [verified] Learn "Enable Windows 10 ESU" (updated 2026-04-22): prerequisites are Windows 10 22H2 with KB5066791 and
   KB5072653; "Windows 10 Long Term Servicing releases (LTSB/LTSC) have their own lifecycles and are NOT covered via
   the Windows 10 ESU program." Year 1-3 activation IDs listed; no year end dates; no drivers.
6. [verified] Windows Hardware Certification blog "Windows Hardware Compatibility Program - Windows 10 Certification
   Deprecation Plan" (AndyW, published 2025-09-26, v2.0 updated 2025-10-07): WHCP "will begin deprecating the
   certification process for Windows 10 following its official end-of-support date"; "Windows 10 LTSC 2021 release
   (22H2) and HLK 22H2, which will remain supported" through ESU "in 2026"; "HDC will continue to accept HLK packages
   for all Windows 10 versions"; further timelines "will be shared on our blog". Nothing about Windows Update driver
   offers. The blog's category page (newest post 2026-11-11) and the Hardware Dev Center blog category page (newest
   2026-09-28) list no later Windows 10 post.
7. [verified] Learn "Publish a driver to Windows Update" (updated 2025-08-05): no Windows 10 end date, no ESU
   condition, Windows 10 S-mode targeting still described; "Limit Public Disclosure" hides a label from the Catalog
   and WSUS while it stays on WU.
8. [verified] support.microsoft.com "Automatically get recommended and updated hardware drivers" (undated): applies to
   Windows 11 and 10; "Windows 10 uses Windows Update to install recommended drivers automatically" next to a note
   "After October 14, 2025, Microsoft will no longer provide free software updates from Windows Update". It does not
   say whether drivers are included in that statement.
9. [verified (observed)] Microsoft Update Catalog, 2026-12-10, newest-first lists: query
   `"Windows 10 and later drivers"` tops with entries labelled "Windows 10 and later drivers" dated **12/1/2026**;
   query `"Windows 10, version 1903 and later"` tops with "Windows 10, version 1903 and later, Servicing Drivers"
   entries dated 9/16/2026. Windows 10 labels also apply forward to Windows 11, so this proves continued publishing
   with Windows 10 targets, not delivery to Windows 10 PCs.
10. [verified] Lifecycle: Windows 10 IoT Enterprise LTSC 2021, values as served: Mainstream End Date "1/13/2027
    6:59:59 AM", Extended End Date "1/14/2032 6:59:59 AM" (the page says dates are shown in Pacific time; page
    updated 2022-11-02). https://learn.microsoft.com/en-us/lifecycle/products/windows-10-iot-enterprise-ltsc-2021
11. [secondary] BleepingComputer 2026-06-25 reports the same extension and cites the blog note. No secondary source
    found discusses drivers.

Searches that found nothing primary: Microsoft statements on driver offers to Windows 10 after end of support or under
ESU (Learn, support.microsoft.com, Tech Community WHCP and HDC blogs, Partner Center docs).

Design effect:
- D44: keep Windows 10 22H2 x64 a first-class target through at least 2027-10-12 (consumer); commercial ESU can
  extend to a third year (Learn: maximum three years) and IoT LTSC 2021 runs to 2032, so do not drop Windows 10
  code paths at the consumer date without re-checking.
- D33: the stated trade-off (Windows 10 still loads pre-2015 cross-signed drivers) lasts at least until 2027-10-12
  for consumers; wording in D33 is correct.
- Driver servicing: model ESU as irrelevant to driver applicability (no source links them) but treat WU driver
  offers to Windows 10 as undocumented; keep the lab observation of enrolled and unenrolled 22H2 PCs. The Catalog
  remains usable for Windows 10-labelled packages (observed 2026-12-01).
- C-27 is resolved in favour of 2027-10-12.

---

## V-38. Do Windows 10/11 still call co-installers and class installers of older signed INF packages, in a privileged account?

Verdict: **confirmed** (high for device and class co-installers; medium for third-party class installers, which
use the same documented path but were not observed directly).

Findings: Microsoft Learn
1. [verified] "Writing a Co-installer" and "Co-installer Operation" (previous-versions, both updated 2025-06-20):
   "Features described in this section are not supported and driver packages containing them will no longer receive
   a Microsoft signature." "For each DIF request, SetupDiCallClassInstaller calls any class co-installers registered
   for the device's setup class, any device co-installers registered for the specific device, and then the Class
   Installer". Class co-installers are "called for all DIF requests during device installation" of any device in
   that class.
2. [verified] "INF DDInstall.CoInstallers Section" (updated 2024-02-02): "Starting in Windows 11 version 22H2, a
   driver package using this section is no longer eligible for a signature from Hardware Developer Center." "After
   the listed co-installers are registered, the system's device installer calls them at each subsequent step of the
   installation process for that device." Class co-installers are registered by AddReg to
   `HKLM,System\CurrentControlSet\Control\CoDeviceInstallers,{SetupClassGUID}` (appended, flags 0x00010008).
3. [verified] "Removing Co-installers from Driver Packages" (updated 2025-03-25): "Starting in January 2023, driver
   packages containing a co-installer are no longer signed by the Hardware Developer Center portal." and "The WDF
   co-installer and WinUSB co-installer are not required on any system running Windows 10 and later." (A signing
   policy, not a runtime change.)
4. [verified] "Using a Universal INF File" (updated 2025-03-25): "Some editions of Windows use only a subset of the
   driver installation methods that are available on Windows 10 Desktop"; co-installers are invalid in a universal
   INF "because requiring code in an additional DLL to run as part of installation" makes the result unpredictable.
   Implies desktop editions still run them.
5. [verified] "Debugging Device Installations" (current docs, updated 2025-03-25): "On Windows Vista and later
   versions of Windows, the core stages of device installation are always run in a non-interactive context known as
   server-side installations. The host process for device installation (DrvInst.exe) runs under the security
   context of the LocalSystem account." It then describes debugging "class-installer and co-installer DLLs" in that
   context.
6. [verified] "Overview of Finish-Install Actions" (previous-versions, updated 2025-06-20): finish-install actions of
   class installers and co-installers run after the device starts, "only in the context of a user who has
   administrator privileges" (UAC consent if needed). So co-installer code can also run later in an admin session.
7. [verified] "INF ClassInstall32 Section" (updated 2024-09-10): `Installer32` registers a class installer DLL, and
   `EnumPropPages32` a property-page provider; "the system processes a ClassInstall32 section only if a class is not
   already installed" and it cannot add a class co-installer to an installed class. A third-party class installer
   therefore takes effect only for a new (custom) setup class.

Findings: vendor advisory, CVE and research
8. [verified] Synaptics Security Advisory, CVE-2025-11772 (PDF dated 2025-12-01 in its path): "The CheckFPDatabase.exe
   utility is run with elevated privileges by the co-installer, during setup of the Synaptics Fingerprint Driver."
   Fixed families 5.5.3537.1066 (2025-11-05) and 5.5.4022.1052 (2025-11-06). NVD (CNA Synaptics, published
   2025-12-01, modified 2026-10-18): code execution "with elevated privileges during driver installation"; CVSS 3.1
   6.6, CWE-427.
   https://www.synaptics.com/sites/default/files/2025-12/fingerprint-driver-co-installer-security-brief-2025-12-01.pdf
9. [verified, research] Reversec Labs, "Local Privilege Escalation via Vulnerable USB Co-Installers" (Finlay
   Richardson, 2025-12-15): "previously signed drivers that use co-installers still exist on modern Windows operating
   systems and can be triggered by connecting the correct USB device"; the Synaptics co-installer ran an executable
   "as SYSTEM"; packages came from the Microsoft Update Catalog and Windows Update; refers to "modern Windows 10 and
   11 systems". https://reversec.com/labs/posts/2025/12/local-privilege-escalation-via-vulnerable-usb-co-installers
10. [verified, research] Plug and Pwn (Alejandro Hernando and Borja Martinez, DEF CON 34; BleepingComputer report
    2026-08-12): on "a fully updated Windows 11" machine, emulated USB devices make Windows install signed vendor
    packages (the Intel RealSense package via Windows Update) whose co-installers (Sony `felica_coinst.dll`, RealSense
    co-installer), services and support executables run as SYSTEM with no UAC prompt. The site names DSMSVC (in
    svchost) and DRVINST in the install sequence. No CVE; framed as documented PnP behaviour; no Microsoft response
    found. https://plugandpwn.com/
11. [verified] SySS advisory SYSS-2021-058 (CVE-2021-44226, disclosed 2022-03-23): Razer Synapse could be installed
    "without any elevated privileges by plugging in a Razer device ... if device-specific co-installers are not
    disabled." (Windows 10 era precedent.)
12. [unverified as Microsoft guidance] `DisableCoInstallers` (DWORD 1 under
    `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Device Installer`): published by Will Dormann (CERT/CC) in 2021 and
    recommended by the Plug and Pwn authors, who say "It doesn't stop the class of attack". No Microsoft Learn page
    documents it (search 2026-12-10).

Findings: local observation (this PC, Windows 11 Pro 26H2, build 26300)
13. [verified (observed)] 19 inbox INFs in `C:\Windows\INF` still register `CoInstallers32` (for example
    `wpdmtp.inf`: `HKR,,CoInstallers32,0x00010000,"WUDFCoinstaller.dll"`) and 8 class INFs (`c_*.inf`) register
    `Installer32`. Three third-party INFs in the store register co-installers (WDF, WinUSB and UMDF redistributables);
    a fourth has the `CoInstallers32` line commented out.
14. [verified (observed)] `setupapi.dev*.log` (six files, Nov 2025 to Dec 2026): "Device Install (Hardware initiated)"
    sections show `CoInstaller 1 == WUDFCoinstaller.dll`, "Using exported function 'CoDeviceInstall' in module
    'C:\WINDOWS\system32\WUDFCoinstaller.dll'", "CoInstaller 1: Enter/Exit" and "(Post Processing)" for inbox WPD
    packages; Microsoft class installers MsPorts.Dll, wpd_ci.dll and mdminst.dll are loaded the same way. No
    third-party co-installer call appears in these logs.
15. [verified (observed)] No log line mentions DrvInst (0 matches in six logs; no "Creating Install Process" lines).
    Per-device installs started by Windows Update (`wuaucltcore.exe`), pnputil (`DrvSetupInstallDriver`) and
    `DiInstallDriver` (InfDefaultInstall) appear as "Plug and Play Service: Device Install for ..." blocks (75, 10 and 1
    sections respectively); in a Windows Update case the Ports class installer (MsPorts.Dll) is loaded inside that
    block. `sc qc PlugPlay`: `svchost.exe -k DcomLaunch -p`, SERVICE_START_NAME LocalSystem.
    Inference (partially_verified): on this build the core install, and any co-installer it calls, runs in a
    LocalSystem service, not in the process that called the install API. Learn's DrvInst wording (finding 5) may be
    outdated for current builds; the account (LocalSystem) is the same either way.

Design effect:
- The D26 P1c gap is real: an `InfPackage` install through `DiInstallDriverW` can run vendor DLL code as LocalSystem,
  outside the helper process, so the helper's Job Object, timeout and unelevated-extraction controls (T10) cannot
  contain it. Device co-installers also run again on later hardware-initiated installs of matching devices; class
  co-installers run for every later install of any device in that class (a persistent system change).
- Make P1c a rule, not an "until V-38" fallback: set `RunsVendorCode` (consent, never batch, explanation) for any
  non-Microsoft device co-installer (`CoInstallers32`), any class co-installer AddReg to `...\Control\CoDeviceInstallers`,
  any `ClassInstall32` with `Installer32` or `EnumPropPages32` for a class not yet installed, and AddSoftware Type 1
  (new finding N-7). Consider refusing class co-installers outright in v1.
- Keep the Microsoft framework exception (WDF, WinUSB, UMDF co-installers) only with a Microsoft Authenticode check of
  the DLL in the package; Learn says they are not needed on Windows 10+ but they still execute.
- Extend D27: vulnerable co-installer packages (CVE-2025-11772 class) are not covered by kernel-driver blocklists.
- `DisableCoInstallers` is undocumented by Microsoft; the app may report its state but must not change it without
  explicit administrator consent.
- Lab method correction: watch image loads in svchost (PlugPlay/DcomLaunch, DsmSvc) and DrvInst, not DrvInst only,
  and read `CoInstaller N ==` and "Using exported function" lines in `setupapi.dev.log`.

---

## New findings (verified unless marked)

| # | Finding | Status | Source (date) | Affects |
|---|---|---|---|---|
| N-1 | Consumer ESU extended on 2026-06-25 from 2026-10-13 to 2027-10-12; microsoft.com ESU and end-of-support pages state 2027-10-12; Microsoft 365 security updates on Windows 10 end 2028-10-10 | verified | Windows Experience Blog note 2026-06-25; microsoft.com pages (checked 2026-12-10) | C-27, D33, D44 |
| N-2 | LTSB/LTSC are not covered by Windows 10 ESU; IoT Enterprise LTSC 2021 extended support runs to January 2032 (served value "1/14/2032 6:59:59 AM"); commercial ESU maximum three years after end of support | verified | Learn Enable ESU (2026-04-22); Lifecycle page (2022-11-02); Learn ESU (2026-11-12) | D44 |
| N-3 | WHCP plan: HDC keeps accepting HLK packages for all Windows 10 versions; HLK 22H2 supported through ESU in 2026; no later Windows 10 post on the WHCP or HDC blogs | verified | Tech Community 2025-09-26 (v2.0 2025-10-07); category pages to 2026-11-11 | V-33, D44 |
| N-4 | The Catalog still publishes Windows 10-labelled drivers after end of support ("Windows 10 and later drivers" dated 2026-12-01) | verified (observed) | catalog.update.microsoft.com, 2026-12-10 | V-33, Catalog source |
| N-5 | Plug and Pwn (DEF CON 34, 2026): fully updated Windows 11 installs signed vendor packages for emulated USB devices; co-installers, services and helper EXEs run as SYSTEM; no CVE; `DisableCoInstallers` only partial | verified (researchers' site) | plugandpwn.com; BleepingComputer 2026-08-12 | V-38, T10, D26 |
| N-6 | CVE-2025-11772: Synaptics fingerprint co-installer runs CheckFPDatabase.exe with elevated privileges from a user-writable folder; fixed 5.5.3537.1066 / 5.5.4022.1052 (Nov 2025) | verified | Synaptics advisory (2025-12-01); NVD (2025-12-01, mod. 2026-10-18) | D27, D26 |
| N-7 | AddSoftware Type 1 (Windows 10 1703+, desktop-only, Component INF): the system queues a vendor EXE or `msiexec /i ... /quiet /qn` from the driver store to run silently after device installation; execution account not documented | verified (mechanism); account unverified | Learn INF AddSoftware (2025-03-25) | D26 P1c, T10 |
| N-8 | On Windows 11 26H2 (build 26300) co-installers are still called (inbox WPD INFs); no DrvInst process in six logs; installs run under the Plug and Play service (LocalSystem) | verified (observed, one PC) | local setupapi logs, `sc qc PlugPlay` | V-38 lab method |
| N-9 | `dl.dell.com` serves the same DriverPackCatalog.cab (same ETag, republished 2026-12-09); Dell documents swapping downloads.dell.com for dl.dell.com when catalogs lag | verified | HEAD 2026-12-10; Dell KB 000324804 (v5, 2026-05-23) | D35, allow-list |
| N-10 | Dell per-model legacy KB pages (000122052 E6430 Win8 CAB, 000121931) now 404; the 2020 static archive still serves E6430 Win7 A13 / Win8.1 A03 / Win10 A01 CABs over HTTPS as text/plain, with no hashes on the pages | verified (observed) | WebFetch and HEAD 2026-12-10 | D35, D36 |
| N-11 | Finish-install actions of co-installers run "only in the context of a user who has administrator privileges" after the device starts | verified | Learn (previous-versions, 2025-06-20) | T10 |

Contradiction log
- C-27 (ESU end): resolved; 2026-10-13 was the original consumer end date, superseded on 2026-06-25.
- Learn "Debugging Device Installations" (DrvInst.exe hosts core installs) vs local logs on build 26300 (no DrvInst;
  "Plug and Play Service: Device Install"): contradicted for this build on one PC; both agree on LocalSystem.

## Sources opened (dates as shown by the source; all accessed 2026-12-10)

Microsoft
- https://www.microsoft.com/en-us/windows/extended-security-updates (no date shown)
- https://www.microsoft.com/en-us/windows/end-of-support (no date shown)
- https://blogs.windows.com/windowsexperience/2025/06/24/stay-secure-with-windows-11-copilot-pcs-and-windows-365-before-support-ends-for-windows-10/ (2025-06-24; editor's note 2026-06-25)
- https://learn.microsoft.com/en-us/windows/whats-new/extended-security-updates (updated 2026-11-12)
- https://learn.microsoft.com/en-us/windows/whats-new/enable-extended-security-updates (updated 2026-04-22)
- https://learn.microsoft.com/en-us/lifecycle/products/windows-10-iot-enterprise-ltsc-2021 (updated 2022-11-02)
- https://techcommunity.microsoft.com/blog/windows-hardware-certification/windows-hardware-compatibility-program---windows-10-certification-deprecation-pl/4457374 (2025-09-26; v2.0 2025-10-07)
- https://techcommunity.microsoft.com/category/winhec-online/blog/windows-hardware-certification (list to 2026-11-11)
- https://techcommunity.microsoft.com/category/winhec-online/blog/hardware-dev-center (list to 2026-09-28)
- https://techcommunity.microsoft.com/blog/hardware-dev-center/introducing-cloud-initiated-driver-recovery-for-windows-update/4519075 (2026-05-12; names no Windows version)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update (updated 2025-08-05)
- https://support.microsoft.com/en-us/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers (undated)
- https://support.microsoft.com/topic/ecd2a78c-750c-415d-93f2-e37302ce0443 ("The Windows Driver Policy", undated; not relevant to these claims)
- https://www.catalog.update.microsoft.com/Search.aspx?q=%22Windows%2010%20and%20later%20drivers%22 and ...q=%22Windows%2010%2C%20version%201903%20and%20later%22 (observed)
- https://learn.microsoft.com/en-us/previous-versions/windows/drivers/install/writing-a-co-installer (2025-06-20)
- https://learn.microsoft.com/en-us/previous-versions/windows/drivers/install/co-installer-operation (2025-06-20)
- https://learn.microsoft.com/en-us/previous-versions/windows/drivers/install/overview-of-finish-install-actions (2025-06-20)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-ddinstall-coinstallers-section (2024-02-02)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-classinstall32-section (2024-09-10)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-a-universal-inf-file (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/debugging-device-installations--windows-vista-and-later- (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/removing-coinstallers (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/windows10sdriverrequirements (2025-07-18; no co-installer statement)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/windows-driver-types (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-addsoftware-directive (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-universal-drivers (2025-07-18; no co-installer statement)

Vendors, CVE, research
- https://www.synaptics.com/sites/default/files/2025-12/fingerprint-driver-co-installer-security-brief-2025-12-01.pdf (advisory PDF, 2 pages)
- https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-11772 (published 2025-12-01; modified 2026-10-18)
- https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2021-44226 (published 2022-03-23; modified 2026-06-17)
- https://www.syss.de/fileadmin/dokumente/Publikationen/Advisories/SYSS-2021-058.txt (disclosed 2022-03-23)
- https://reversec.com/labs/posts/2025/12/local-privilege-escalation-via-vulnerable-usb-co-installers (2025-12-15)
- https://plugandpwn.com/ (DEF CON 34; no date on page)
- https://www.bleepingcomputer.com/news/security/plug-and-pwn-attack-uses-fake-usb-devices-for-windows-system-access/ (2026-08-12; secondary)
- https://www.bleepingcomputer.com/news/microsoft/how-to-block-windows-plug-and-play-auto-installing-insecure-apps/ (2021-09-01; secondary)
- https://www.bleepingcomputer.com/news/microsoft/microsoft-quietly-extends-free-windows-10-esu-support-to-october-2027/ (2026-06-25; secondary)

Dell
- https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog (v11, 2026-11-09)
- https://www.dell.com/support/kbdoc/en-us/000109893/dell-command-deploy-driver-packs-for-latitude-models (v240, 2026-11-13)
- https://www.dell.com/support/kbdoc/en-us/000180534/dell-family-driver-packs (v159, 2026-11-24)
- https://www.dell.com/support/kbdoc/en-us/000124139/dell-command-deploy-driver-packs-for-enterprise-client-os-deployment (v30, 2026-11-02)
- https://www.dell.com/support/kbdoc/en-us/000324804/incorrect-old-version-of-dell-enterprise-catalogs-for-poweredge-are-available-as-latest-versions-in-downloads-dell-com (v5, 2026-05-23)
- https://www.dell.com/support/kbdoc/000122052 and https://www.dell.com/support/kbdoc/en-sg/000121931/latitude-6430u-windows-8-driver-cab (404)
- https://www.dell.com/support/article/SLN321834 (404; the archive's "Learn more" target)
- HEAD: https://downloads.dell.com/catalog/DriverPackCatalog.cab, https://dl.dell.com/catalog/DriverPackCatalog.cab, .../CatalogPC.cab on both hosts, https://downloads.dell.com/catalog/DriverPackCatalog.xml (404), three E6430 CABs listed above
- HTML: https://downloads.dell.com/published/pages/index.html and https://downloads.dell.com/published/pages/latitude-e6430.html (Last-Modified 2020-09-11)
- Third-party: https://github.com/foundry-osd/foundry/issues/448 (2026-10-16)

Local (this PC; no identifiers recorded)
- `C:\Windows\INF\setupapi.dev.log` and five rotated logs (2025-11-27 to 2026-12-10); `C:\Windows\INF\*.inf` text; `sc qc PlugPlay`.
