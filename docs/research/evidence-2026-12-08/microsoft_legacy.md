# microsoft_legacy: Microsoft channels and Windows policy for drivers of older hardware (Windows 10/11 x64)

Research date: 2026-12-08. Topic owner: microsoft_legacy (research team for Driver Manager, Tauri 2 + Rust + React).
"Older hardware" here means devices released before about 2016 whose last drivers target Windows 7/8/8.1 or early Windows 10, end-of-life products, and products of defunct or merged vendors.

This report builds on the 2026-12-07 research (`docs/research/mscatalog_wua.md`, `ranking.md`, `chip_vendors.md`, `docs/ARCHITECTURE.md`). It also cross-checks the teammate file `research2/component_legacy.md` (XC-1 to XC-11). Section 9 lists what is wrong or out of date in that earlier work.

---

## 0. Method, evidence types and limits

| Evidence type | What was done | Limits |
| --- | --- | --- |
| Primary documents | About 60 Microsoft pages: Learn, Support, Microsoft-authored Tech Community posts and the Catalog FAQ. Every claim below names its source and the source's date. | The WebSearch budget ran out early in the session, so I used no search engine. I fetched only URLs I already knew. Some items stay unverified for that reason, for example TWAIN status, WDDM 1.x on Windows 11, and the in-OS blocklist file name. |
| Live Microsoft Update Catalog reads | 2026-12-08, about 14:13 to 14:50 UTC. Searched 15 generic, well-known legacy hardware IDs (result pages 0 to 3 each), plus last-page reads, narrowed queries, a synthetic-ID test and 13 details pages, about 85 HTML requests 2 to 3 s apart. Only HTML search and details pages were read: no DownloadDialog, no CAB or package downloads. | The Catalog is undocumented. These are observations, not contracts. |
| Local, read-only inbox INF scan | On the research PC (Windows 11 Pro 25H2, build 10.0.26200), read 1,851 INF files under `C:\Windows\INF` (excluding `oem*.inf`) and `DriverStore\FileRepository`. Searched only for the same generic example IDs. Nothing was sent anywhere. | One machine and one build. The inbox set can differ by build or edition. |
| Cross-check | Ran the same ordering check over the teammates' 49 saved Catalog captures (`research2/mscat_html`, `research2/cl_cat`); 43 of them contain two or more dated rows. | They are other people's captures, but I re-parsed them myself. |

Status labels: **verified** (primary source or direct observation), **partially_verified**, **unverified**, **contradicted**.

---

## 1. Summary

1. **The Catalog still holds deep legacy content.** As of 2026-12-08 it holds entries dated 2003 to 2017 for 12 of 15 legacy hardware IDs. Three IDs return nothing: a Creative `PCI\VEN_1102&DEV_0002`, a Ricoh `PCI\VEN_1180&DEV_0832` and a Logitech `USB\VID_046D&PID_08F0`. Six of the twelve have packages labelled for Windows 10/11: Mobile Intel 945 (WDDM 1.0), Intel 4 Series (WDDM 1.1), Radeon HD 4800, GeForce 8600 GT, Atheros AR928x and Realtek ALC662. The details pages confirm AMD64 builds for the first four. The other six have only XP, Vista, 7 or 8.1 entries. (verified, observed)
2. **Search behaviour matters more than the 1000 cap.**
   - Results come in *Last Updated, newest first* order. All 55 result lists checked follow this order (12 from this run and 43 saved by teammates), which contradicts teammate note XC-3.
   - The 1000-result window holds the newest 1000. For a busy ID such as Realtek ALC662, the Windows 7-era entries fall outside it: page 40 ends in 2014.
   - Adding a quoted product phrase reaches them: "Windows 7" gives 96 results, "Windows 8.1 and later drivers" gives 17, "Vista" gives 62.
   - A more specific ID does **not** match less-specific entries. The synthetic `...&SUBSYS_00000000` query returned 0 results, against 316 for the two-part ID.
   - Architecture (X86 or AMD64) appears **only on the details page**, and X86 and AMD64 siblings share the same title.

   (verified, observed; undocumented)
3. **Name search gives false matches.** The query "HP LaserJet 1020" returns "HP LaserJet Tank 1020 PCLm-S (V4)", a different product. Printer packages are keyed by `USBPRINT\...` IDs, not by the USB VID/PID. (verified, observed)
4. **Windows Update offers drivers "forward", but only Windows 8.1 drivers can be expanded up to Windows 10.**
   - Windows 7-only packages are never targeted at Windows 10/11.
   - Expanded 8.1-era packages appear under Windows 10 product labels with their original 2012/2013 dates.
   - Since Windows 10 2004, Manual drivers appear only under Optional updates, and Device Manager searches only the local machine.

   (verified for the rules; partially verified for today's WU behaviour on Windows 11)
5. **Windows Update cleanup of legacy drivers.** The first batch of "legacy drivers that have newer replacements already on Windows Update" was expired on 2026-02-23. Later rounds follow "at a set cadence" with no further announcements. Microsoft does not say whether expired drivers stay in the Catalog. (verified; Catalog effect unverified)
6. **Signatures.**
   - WHQL signatures for Windows 7/8/8.1 still rank as WHQL, because the default LowerLogoVersion for system classes is 5.1.
   - Expired Microsoft roots still validate earlier signatures if not revoked.
   - Whether SHA-1-only Windows 7-era WHQL catalogs pass kernel Code Integrity and `WinVerifyTrust` on 24H2/25H2, including fail-closed revocation checks, is **unverified**. This is the biggest open risk for using legacy Catalog packages.
7. **The 2026 removal of trust for cross-signed kernel drivers** affects Windows 11 24H2, 25H2 and 26H1 and Server 2025 from April 2026.
   - Evaluation needs 250 h of uptime and 3 restarts.
   - Microsoft keeps an unpublished allow list.
   - From the July 2026 update the policy can be removed with CiTool.
   - Windows 10 and attestation signing are not addressed.

   This confirms decision D8: reject vendor-only (cross-signed) packages. (verified)
8. **Run-time blockers are growing.**
   - Memory integrity (HVCI) is being turned on automatically for eligible Windows 11 devices from October 2026. An incompatible driver installs but is blocked at load, with "A driver can't load on this device".
   - The vulnerable driver blocklist is on by default and is also enforced under HVCI, Smart App Control or S mode.
   - S mode accepts only WHQL, INF-only packages.

   (verified)
9. **Driver models that are gone on Windows 8 and later:**
   - XDDM display drivers (replaced by Microsoft Basic Display);
   - NDIS 5.x and earlier, IrDA, NetDMA and Token Ring;
   - 32-bit drivers on 64-bit Windows.

   Third-party v3/v4 printer drivers are in staged end of servicing:
   - 2026-01-15: no new printer drivers on Windows Update;
   - 2026-07-01: the IPP class driver is always preferred, and Windows Ready Print becomes the default;
   - 2027-07-01: security fixes only.

   Deprecated on 2026-12-01, but not removed: the IEEE 1394 stack, the EHCI/OHCI/UHCI host controller drivers and SerCx v1. (verified)
10. **Inbox fallbacks on Windows 11 25H2 are of two kinds.**
    - Generic class drivers that declare `GenericDriverInstalled,,,,1`: HD Audio (`hdaudio.inf`), Microsoft Basic Display (`display.inf`), UVC (`usbvideo.inf`) and USB Audio 1/2.
    - Old device-specific vendor drivers shipped inbox with a Microsoft provider: `netrtl64.inf` (RTL8139, 2008), `netwlv64.inf` (Intel 3945/4965-era, 2010), `netbc63a.inf` (BCM4312, 2012), `netathrx.inf` (AR928x) and `net8187bv64.inf` (RTL8187B).

    Several of these match only specific subsystem IDs. Windows exposes `DEVPKEY_Device_GenericDriverInstalled` ("provides only basic device functionality"). The ARCHITECTURE flag `driver.inbox` (INF name is not `oem<N>.inf`) mixes the two kinds. (verified, local plus documentation)

---

## 2. Q1: Catalog depth for old devices

### 2.1 Coverage matrix (live Catalog plus local inbox scan, 2026-12-08)

The IDs are generic and well known; none comes from this PC's own hardware. Device names come from Catalog titles or inbox INF strings. A name is not given where no source confirmed it.

| # | Hardware ID (generic) | Device, per source | Catalog hits (summary text) | Newest entry / label family | Windows 10/11-labelled AMD64 package? | Inbox on Win11 25H2 (local INF) | Outcome class |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `PCI\VEN_10EC&DEV_8139` | Realtek RTL8139/810x Fast Ethernet | 1000 (capped); page 40 = 2006 XP entries | 2013-03-14; Win7 and "Win7, Win8, Win8.1 and later drivers" | None ("Windows 10" query: 0). The "Windows 8.1" query gives 35 hits, e.g. AMD64 v6.111.723.2009 for `...&subsys_00560e11&rev_20` | **Yes**: `netrtl64.inf` (Msft, 6.111.530.2008, NTamd64, generic and REV lines) | Inbox device driver; legacy 8.1-labelled OEM-SUBSYS packages exist |
| 2 | `PCI\VEN_8086&DEV_27A2` | Mobile Intel 945 Express Chipset Family | 76 | 2012-09-30; "Windows 10 and later upgrade & servicing drivers" | **Yes**: AMD64 and X86, v8.15.10.2697, "(Microsoft Corporation - WDDM 1.0)" | No (only Basic Display through `PCI\CC_0300`) | Windows 10-labelled WDDM 1.0 package |
| 3 | `PCI\VEN_8086&DEV_2A42` | Mobile Intel 4 Series Express Chipset Family | 127 | 2013-03-10; Win10 upgrade & servicing | **Yes**: AMD64 and X86, v8.15.10.2702, WDDM 1.1 | No (Basic Display) | Windows 10-labelled WDDM 1.1 package |
| 4 | `PCI\VEN_1002&DEV_9440` | ATI Radeon HD 4800 Series | 316 | 2015-11-16; "Windows 10 and later drivers" | **Yes**: AMD64 v15.201.1301.0 and X86 v15.300.1025.0, Company "Sapphire Technology Limited", generic HWID | No | Windows 10-labelled package (WDDM1.1/1.3/2.0 sections in title) |
| 5 | `PCI\VEN_10DE&DEV_0402` | NVIDIA GeForce 8600 GT | 149 | 2016-11-13; Win10 / AU / CU servicing | **Yes**: AMD64 v21.21.13.4201 (example `subsys_043910de`) | No | Windows 10-labelled package |
| 6 | `PCI\VEN_1102&DEV_0002` | Creative (VEN_1102), model not confirmed | **NO RESULTS** | none | none | No | No Microsoft-channel driver |
| 7 | `HDAUDIO\FUNC_01&VEN_10EC&DEV_0662` | Realtek HD Audio codec (ALC662) | 1000 (capped); page 40 = 2014-2015 | 2026-08-10; Win11 22H2/24H2/25H2/26H1 | Yes (modern Realtek "MEDIA" packages, many OEM-specific) | Generic: `hdaudio.inf` matches `HDAUDIO\FUNC_01` | WU first; generic fallback |
| 8 | `PCI\VEN_168C&DEV_002A` | Atheros AR928x wireless | 1000 (capped); page 40 = 2008-12-28 Vista | 2017-09-19; Win10 AU/CU/FCU servicing (Qualcomm Atheros 10.0.x) | Yes (labels seen; architecture not sampled) | **Partial**: `netathrx.inf` (Msft, 3.0.2.202, NTamd64.6.2) has 99 lines for DEV_002A, all SUBSYS-specific | WU first; inbox only for listed subsystems |
| 9 | `PCI\VEN_8086&DEV_4222` | Intel PRO/Wireless 3945ABG | 411 | 2007-12-19; Vista / Win7 / XP | None ("Windows 10": 0; "Windows 7": 248) | **Partial**: `netwlv64.inf` (Msft, 13.3.0.137, NTamd64.6.1) has 31 lines, all SUBSYS-specific | Inbox for listed subsystems; otherwise legacy only |
| 10 | `USB\VID_0BDA&PID_8187` | Realtek RTL8187/RTL8187B USB wireless | 205 | 2012-05-30; "Windows 8, Windows 8.1 and later drivers" | None ("Windows 10": 0) | **Partial**: `net8187bv64.inf` matches only `...&REV_0200` (RTL8187B) | Inbox for the B revision; legacy 8.1-labelled entries otherwise |
| 11 | `USB\VID_03F0&PID_2B17` | HP USB printer, model not confirmed | 102 | 2003-10-13; "Windows 2000, Windows XP, Windows Server 2003" ("USB Printing Support") | None | Transport only: `usbprint.inf` (`USB\Class_07`) | No print driver found by USB ID; must query `USBPRINT\` IDs |
| 12 | `USB\VID_04A9&PID_1904` | Canon CanoScan LiDE 100 | 8 | 2009-05-06; "Vista, Windows 7, Windows 8, Windows 8.1 and later drivers" | No Windows 10 label, but an **AMD64** v14.0.3.45 8.1-labelled entry exists | No | **Legacy Catalog package is the only Microsoft-channel option** |
| 13 | `PCI\VEN_1180&DEV_0832` | Ricoh (VEN_1180), function not confirmed | **NO RESULTS** | none | none | No device-specific INF; if it is a 1394 OHCI function, `1394.inf` matches `PCI\CC_0C0010` | Class driver at most |
| 14 | `PCI\VEN_14E4&DEV_4315` | Broadcom 802.11b/g WLAN (also Dell Wireless 1395) | 46 | 2008-10-21; Vista / Win7 / XP | None ("Windows 10": 0) | **Yes**: `netbc63a.inf` (Msft, 5.100.245.200, NTamd64.6.1, includes a generic line) | Inbox device driver is best |
| 15 | `USB\VID_046D&PID_08F0` | Logitech (VID_046D), model not confirmed | **NO RESULTS** | none | none | No (`usbvideo.inf` covers only `USB\Class_0E`, i.e. UVC devices) | No Microsoft-channel driver unless the device is UVC |

Sources: live Catalog pages `https://www.catalog.update.microsoft.com/Search.aspx?q=<ID>` (with `&p=N`), and details pages `https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=<GUID>` with GUIDs:

| Example | Update GUID |
| --- | --- |
| 945 WDDM 1.0, AMD64 | b6edc19f-f3de-4b52-8013-1b7ced686f05 |
| 945 WDDM 1.0, X86 | 6f12d285-70ee-46c6-a1f6-c1b2f0870118 |
| 4 Series, AMD64 | 37052336-0dda-48e4-bc37-d9062cde567a |
| 4 Series, X86 | c3c8140e-e9d0-4534-ab04-101679288f0b |
| HD 4800, AMD64 | b7afcdd1-51e6-4346-95f8-64526b02fe09 |
| HD 4800, X86 | b5c1aaf5-7965-4e5c-8a3e-fdd79e75cc9f |
| 8600 GT, AMD64 | 573938a3-83f3-4bd7-86e8-60537a30d6e0 |
| 8600 GT, X86 | 3a1f6aaf-bf44-45db-b94a-0e8a942a28fa |
| RTL8139, AMD64 | 54b6316a-1286-4b7c-b216-93ff66fecc7e |
| RTL8139, X86 | 2b1a0ce3-29e1-46a6-84f5-b0de0b435c17 |
| LiDE 100, AMD64 | c93b98fc-3a01-486f-991e-0a65bcdb3c0d |
| HP LaserJet Tank 1020 (V4) | 0b91f9ef-f8b6-4484-8921-a44c333af05a |

The local inbox data comes from the INF files named in the table, on Windows 11 build 10.0.26200. Status: **verified (observed 2026-12-08)**.

**What the matrix says about older hardware:**
- **GPUs from 2006 to 2010** usually have a Windows 10-labelled AMD64 package. These are expanded or re-published by Microsoft and the IHVs between 2012 and 2016. Microsoft Basic Display is the only inbox fallback.
- **Wi-Fi and Ethernet from 2006 to 2010** often have *inbox* device-specific drivers that Microsoft still ships. These are frequently limited to listed subsystem IDs, and the Catalog has only Vista/7/8.1 entries for them.
- **Scanners and webcams** have no inbox driver unless they implement the class standard (UVC; eSCL scanning only for IPP-over-USB devices). For these, a legacy-labelled AMD64 Catalog package (LiDE 100) is the only Microsoft-signed option.
- **Pre-Vista devices** (PCI audio, early webcams) often have no Catalog entry at all.

### 2.2 Catalog search behaviour (observed; not documented by Microsoft)

| # | Behaviour | Evidence (2026-12-08) | Status |
| --- | --- | --- | --- |
| S1 | Default order is the **Last Updated column, newest first** | All 12 of my queries that returned results (up to 100 rows each) and all 43 teammate captures with two or more dated rows are in non-increasing date order (55 of 55). Sort headers are ASP.NET postbacks (`DateComputed`, `Products`, `DriverVerVersion`, ...), not GET parameters. | verified (observed) |
| S2 | The cap is 1000 results, 25 per page, with `&p=N` 0-based (as in the 12-07 research). The 1000-row window is the **newest** 1000. | `PCI\VEN_10EC&DEV_8139` page 40 (`p=39`): "976 - 1000 of 1000", dated 2006-12-11. ALC662 page 40: 2014-09-29 to 2015-05-04. AR928x page 40: 2008-12-28. Older ALC662 entries are not reachable by plain paging. | verified (observed) |
| S3 | **Narrowing with product phrases** works (terms are AND-ed and match the Products field) | ALC662: plain gives 1000+ (capped); `"Windows 7"` gives 96; `"Windows 8.1 and later drivers"` gives 17; `Vista` gives 62. `PCI\VEN_8086&DEV_27A2 "Windows 10"` gives exactly the 2 Windows 10 entries (positive control). | verified (observed) |
| S4 | **No fallback from specific to generic IDs** | `PCI\VEN_1002&DEV_9440&SUBSYS_00000000` (synthetic) gives NO RESULTS, against 316 for `PCI\VEN_1002&DEV_9440`. A real `PCI\VEN_10DE&DEV_0402&SUBSYS_043910DE` gives the 21-entry subset. Partial (shorter) IDs do match longer ones. | verified (observed) |
| S5 | Quoting a two-part HWID does not change the result | `"PCI\VEN_10EC&DEV_8139"`: same 1000-capped list | verified (observed) |
| S6 | **Name search gives false matches** | Teammate query "HP LaserJet 1020" (199 results): top entries are "HP - Printer - 36.1.2004.9583", Driver Model "HP LaserJet Tank 1020 PCLm-S (V4)", HWID `usbprint\hphp_laserjet_tank_1595b` | verified (observed) |
| S7 | The listing has no Architecture column; the **Version column is "n/a"** on most old rows | 945 / HD 4800 / RTL8139 rows show "n/a"; version only on the details page | verified (observed) |
| S8 | Products cells: product names contain commas followed by **two** spaces; products are separated by a comma and **one** space in the listing, and by " , " on the details page | Raw cell: `Windows 11 Client,  version 24H2 and later,  Servicing Drivers, Windows 11 Client,  version 24H2 ...` | verified (observed; fragile) |
| S9 | Many duplicates: one package appears once per OS label, CHID or OEM submission, and per architecture | RTL8139: 35 "Windows 8.1" hits are mostly OEM-branded copies (ZyXEL, NETGEAR, Acer, ...) at two sizes (69,353 and 71,223 bytes) | verified (observed) |

Microsoft documents only the search fields: title, description, products, classifications, KB numbers, and for drivers "driver model, manufacturer, class, or a 4-part hardware id". It also documents double quotes for an exact string (Catalog FAQ, undated; WSUS and the Microsoft Update Catalog, updated 2025-12-01). Nothing documents ordering, the cap or narrowing semantics.

### 2.3 Product labels seen in the Catalog (from 21 saved result pages)

| Label family (exact strings seen) | Meaning for Windows 10/11 x64 | Status |
| --- | --- | --- |
| `Windows 10 and later drivers`, `Windows 10 and later upgrade & servicing drivers`, `Windows 10 Anniversary Update and Later Servicing Drivers` / `... Upgrade & Servicing Drivers`, `Windows 10 Creators Update and Later ...`, `Windows 10 Fall Creators Update and Later Servicing Drivers`, `Windows 10, version 1809 and later, ...`, `Windows 10, Vibranium and later, ...`, `Windows - Client, version 21H2 and later, ...`, `Windows 11 Client, version 22H2/24H2/25H2/26H1 and later, Servicing Drivers` / `..., Upgrade & Servicing Drivers` | Published for Windows 10/11; WU-eligible (subject to CHID, Automatic/Manual and expiry). "Upgrade & Servicing" corresponds to Dynamic Update plus servicing. | verified (labels seen); the mapping to delivery options is partially verified (Automatic/Manual doc) |
| `Windows 10 S ...`, `Windows - Client S ...`, `Windows 11 Client S ...` | S mode variants of the same publication | verified (labels) |
| `Windows 10 S Version 1709 and Later Servicing Drivers for testing` | Label says "for testing"; meaning undocumented. Treat as non-production. | unverified meaning |
| `Windows 8.1 and later drivers`, `Windows 8.1 Drivers`, `Windows 8` | Built for 8 or 8.1; offered on Windows 10 only if expanded (then also listed under a Windows 10 label) | partially_verified |
| `Windows 7`, `Windows Vista` | Built for 7 or Vista; WU never targets them at Windows 10/11 | partially_verified (expansion rule) |
| `Windows XP`, `Windows XP 64-Bit Edition Version 2003`, `Windows 2000`, `Windows Server 2003` | Pre-Vista driver models. Never applicable. | verified (removed models, see Q6) |
| `Windows Next Graphics Driver Dynamic update` | Seen on 2013-2015 NVIDIA and Intel graphics entries; meaning undocumented (likely upgrade-time dynamic update) | unverified meaning |
| `Windows Server 2012, Windows Server 2012 R2 Drivers`, `Windows Server 2016 and Later Servicing Drivers`, `Windows Server 2019 and later, Servicing Drivers` | Server-only unless a client label is also present | verified (labels) |

### 2.4 Details page (ScopedViewInline.aspx)

Fields seen on 13 details pages:

| Field | Notes |
| --- | --- |
| `Architecture:` | **X86 or AMD64**. Sibling X86 and AMD64 entries share title and date. |
| `Supported products:` | |
| `Supported languages:` | One LiDE 100 entry says "Japanese NEC"; most say "all" or list languages. |
| `Company` | Can be an OEM or board partner, e.g. "Sapphire Technology Limited" on an AMD package. |
| `Driver Manufacturer`, `Driver Class`, `Driver Model`, `Driver Provider` | |
| `Version`, `Version Date` | |
| Restart behaviour / "May request user input" | |
| `driverhwIDs` | Lower-case hardware IDs, often SUBSYS- or REV-specific, e.g. `pci\ven_10ec&dev_8139&subsys_00560e11&rev_20`. |

The 12-07 research already noted the details-page fields but not the Architecture field. **Status: verified (observed).**

### 2.5 Will a Windows 7/8/8.1 package install and work on Windows 10/11 x64?

The answer is conditional. All of the following must hold:

| # | Condition | Rule | Status | Source |
| --- | --- | --- | --- | --- |
| C1 | 64-bit binaries | "32-bit *drivers* are not supported on 64-bit versions of Windows." Catalog Architecture must be **AMD64**. | verified | Porting your Driver to 64-Bit Windows (updated 2025-03-25); details pages |
| C2 | INF decoration applies to 10.0 | `NTamd64` or `NTamd64.6.x` applies to that version and later. Inbox INFs still active on 25H2 use `NTamd64.6.1` (`netwlv64`, `netbc63a`, `net8187bv64`) and `NTamd64.6.2` (`netathrx`). | verified | `ranking.md` (12-07); local INF scan |
| C3 | Hardware ID match | The device's hardware ID list must contain an ID from the package. Old Catalog packages are often SUBSYS- or REV-specific (RTL8139 `subsys_00560e11&rev_20`; 8600 GT `subsys_043910de`). | verified (observed) | details pages |
| C4 | Driver model still supported | XDDM display: no (Windows 8 and later). NDIS 5.x and earlier, IrDA, NetDMA, Token Ring: no. WDDM 1.3: yes on Windows 10. Native (pre-WDI) WLAN: "continue to work in Windows 10, but functionality is limited". PortCls 8.1 audio: yes. KMDF 1.9 / 1.11 / 1.13 drivers run on later Windows. | verified for Windows 10; **WDDM 1.0/1.1 on Windows 11 unverified** | XDDM page and Driver Convergence page (both updated 2025-07-18); NDIS 6.30 backward compatibility (updated 2025-07-18); KMDF version history (updated 2025-07-18) |
| C5 | PnP signature and rank | A WHQL release signature for a Windows version at or above LowerLogoVersion gets the best signer score. The default for system-defined classes is "5.1", so Windows 7 (6.1) and 8/8.1 (6.2/6.3) WHQL signatures score as WHQL. | verified | LowerLogoVersion (updated 2025-07-18); signature score (updated 2025-07-18) |
| C6 | Kernel Code Integrity accepts the signature on 24H2/25H2 | The KMCS table for 1607+ with Secure Boot lists the roots "Microsoft Root Authority 2010, Microsoft Root Certificate Authority, Microsoft Root Authority" and signature algorithm "SHA2". That conflicts with SHA-1-era Windows 7 WHQL catalogs. Expired, unrevoked roots still validate earlier signatures (KB 293781). | **unverified end to end** (lab test needed) | KMCS policy (ms.date 2024-08-19); Required trusted root certificates (updated 2026-02-18) |
| C7 | Not cross-signed-only | A vendor-only cross-signed kernel package is blocked on 24H2+ once the 2026 policy enforces, unless allow-listed. | verified | Cross-signed blog v3.0 (2026-10-22); "The Windows driver policy" |
| C8 | HVCI-compatible if memory integrity is on | Requirements: NX allocations, 0x1000 section alignment, no executable IAT, no dynamic code. Old-WDK INIT RWX has W stripped automatically. Incompatible drivers are blocked at load. | verified | HLK "Driver Compatibility with HVCI" (ms.date 2023-03-23); Support pages |
| C9 | Not on the vulnerable driver blocklist | | verified | Recommended driver block rules (updated 2026-10-08) |
| C10 | INF-only install; WHQL-only in S mode | | verified | S mode driver requirements (updated 2025-07-18) |

---

## 3. Q2: Windows Update versus the Catalog for old drivers

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| W1 | Drivers are "always offered forward": a driver published to an OS release reaches later releases. Publishers "only need to publish to the lowest OS release". Ceilings are limited to select partners with a business justification. | verified | limit-driver-distribution (updated 2026-05-23) |
| W2 | "Only Windows 8.1 drivers can be expanded upward to target Windows 10 systems." Expansion creates "Extended" Windows 10 1507/1511 (TH1) entries and Server 2016 TH1 entries. It can be done once, by the original owner, and not with `[BuildNumber]` decorations. It "doesn't change or add to your driver's certification level". | verified | same |
| W3 | Evidence of expansion in the Catalog: Intel GMA 945 and 4 Series packages from 2012/2013 now appear under "Windows 10 and later upgrade & servicing drivers" (AMD64 and X86) with their original dates. | verified (observed) | details pages above |
| W4 | **Does WU on Windows 11 offer Windows 7/8.1-only drivers?** Windows 7-only: no, because they cannot be expanded. Windows 8.1: only if expanded, and then they are offered forward to Windows 11, unless expired, ceilinged, CHID-limited or Manual (Optional). No live WUA scan was possible here. | partially_verified | W1, W2, cleanup post |
| W5 | Delivery: Automatic versus Manual. On plug-in, a local driver is installed first and WU is checked within 24 h; if there is no local driver, WU is searched at once for the highest-ranking **Automatic** driver. From 2004, Manual drivers appear only under Settings > Optional updates > Driver updates, and Device Manager "Update driver" searches only the local machine. On 1909 and earlier, Manual drivers were used when only a *generic* driver was present. | verified | Understanding WU rules for driver distribution (updated 2025-03-25) |
| W6 | CHID targeting narrows applicability before PnP ranking. Since 1709, all applicable CHID-targeted drivers are grouped and then PnP-ranked. The Catalog details page shows "Company" but not CHIDs. | verified | using-chids (updated 2026-06-05); 12-07 research |
| W7 | "Limit Public Disclosure" keeps a driver on WU but hides it from the Catalog and WSUS. Old OEM drivers offered by WU may therefore be invisible in the Catalog. | verified | Publish a driver to WU (updated 2025-08-05) |
| W8 | New `CeilingOsCode` (the last OS whose INF still lists an ID) for packages submitted from the end of May 2026. It is not backfilled, and Microsoft says it will be used to improve WU targeting. | verified | HDC post 4511758 (published 2026-04-15, v5.0 2026-05-22) |
| W9 | The 2021-06-17 change stopped WU publication for Windows 7 SP1 and Server 2008/2008 R2, so no new Windows 7 drivers reach WU. | verified | Windows Hardware Certification blog 2459992 (2021-06-17) |

**Implication:** WU, through WUA with `BrowseOnly` optional drivers included, is the best *first* source for old devices. It sees expanded 8.1 drivers, CHID-targeted OEM drivers and Limit-Public-Disclosure drivers. The Catalog is the *only* Microsoft channel for Windows 7/8-labelled packages (LiDE 100, RTL8187, RTL8139 OEM subsystems).

---

## 4. Q3: Microsoft's 2025-2026 cleanup of legacy drivers on Windows Update

| Item | Detail | Status |
| --- | --- | --- |
| Source | Hardware Dev Center blog "Removal of unwanted drivers from Windows Update", author Cymoki. Published 2025-06-19; v2.0 updated 2026-02-24. | verified |
| Criteria | "The first phase targets legacy drivers that have newer replacements already on Windows Update." | verified |
| Mechanism | "expiring a driver means removing all its audience assignments in Hardware Development Center", which "stops Windows Update from offering that driver to devices." | verified |
| Partner window | Partners get a 6-month window to raise concerns. "If no action is taken, the drivers will be permanently removed from windows update." Republishing may need a business justification. | verified |
| Dates | The v2.0 note is headed "2/24/2025 update" (sic) and says "Microsoft has completed the expiration of the first batch of drivers as of 02/23/2026." Later iterations "will occur at a set cadence", with no further blog updates, and "new publishing guidelines" are coming. | verified |
| Catalog | Not stated. Reader questions (2025-06-23 on Catalog persistence; 2026-07-20 asking for a list) have no Microsoft reply. **No list of expired drivers is published.** | unverified |
| Observation | On 2026-12-08 the Catalog still lists 2003 to 2017 entries for the IDs in 2.1. Whether any expired driver is among them cannot be determined. | verified (observation only) |

**Impact on old hardware:**
- An old WU driver that has a newer replacement on WU disappears from WU offers. This is intended, because the replacement should be offered instead.
- An old driver *without* a replacement is, per the stated criterion, not in phase 1.
- Future phases' criteria are unknown.
- The app must treat WU as authoritative and must not silently "resurrect" an expired WU driver from the Catalog.

---

## 5. Q4: Signatures on old drivers

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| G1 | Signer score: WHQL for a version ≥ LowerLogoVersion gets the best score, and WHQL for an *earlier* version scores as Authenticode. The default for system-defined classes is "5.1". The table gives Windows 7 = 6.1, Vista = 6.0, Server 2003 = 5.2, XP = 5.1, 2000 = 5.0. So Windows 7/8/8.1 WHQL packages rank as WHQL. Custom classes can set a higher LowerLogoVersion. | verified | LowerLogoVersion (updated 2025-07-18); SetupAPI log labels page (2025-07-18) |
| G2 | Prompts: standard users get a silent install only for packages from the Windows signing authority or a trusted publisher; admins are prompted when trust is unknown. A WHQL package installs without a prompt. | verified | Signature categories and driver installation (2025-07-18) |
| G3 | PnP requirement: the catalog must be WHQL-signed or release-signed by a third party. S mode and non-x86/amd64 platforms require WHQL. | verified | PnP signing requirements (ms.date 2022-03-03) |
| G4 | SHA-1 timeline: SHA-1-signed content was removed from the Download Center on 2020-08-03, and the Microsoft SHA-1 root expired on 2021-05-09. "SHA-1 certificates are expired and are already no longer a publishing option for Windows Update" (2021-06-17). Windows 7 WHCP submissions continued through January 2023 for ESU. | verified | SHA-1 retired (published 2020-08-10, updated 2021-04-28); blog 2459992 (2021-06-17) |
| G5 | Expired roots: "As long as expired certificates aren't revoked, they can be used to validate anything that was signed before their expiration." Microsoft Root Authority (expires 2020-12-31) and Microsoft Root Certificate Authority (2021-05-09) are still listed as required. | verified | Required trusted root certificates (KB 293781, updated 2026-02-18) |
| G6 | KB5003341 warns of "warnings or errors when you try to install or use applications or drivers that are only SHA-1 signed". Which Windows versions show this, and how, is not stated precisely. | partially_verified | KB5003341 (undated) |
| G7 | The July 29, 2015 rule: on 1607+ with Secure Boot, cross-signed drivers are still permitted if Secure Boot is off or the end-entity certificate was "issued prior to July 29th 2015" and chains to a supported cross-signed CA (also on upgrades). | verified | KMCS policy (ms.date 2024-08-19) |
| G8 | Cross-signed roots: all are expired. "As long as driver packages are timestamped before the expiration date of the leaf-signing certificate, the packages continue working". Drivers for Windows 7/8/8.1 must be signed through WHCP. | verified | Deprecation of software publisher certificates (ms.date 2025-07-11, updated 2026-03-31) |
| G9 | **2026 cross-signed trust removal.** <br>Scope: Windows 11 24H2, 25H2, 26H1 and Server 2025, from the April 2026 update. <br>Evaluation: 250 h (raised from 100 h with the 2026-06-09 6B release) plus 3 restarts (2 on Server); any failing audited driver resets evaluation. <br>Allow list: of "reputable" cross-signed drivers, not published. <br>Override: an App Control policy signed by the PK or KEK authority. <br>Events and status: 3076 (audit) and 3077 (block) in CodeIntegrity/Operational; audit GUID `{784C4414-79F4-4C32-A6A5-F0FB42A51D0D}`, enforce GUID `{8F9CB695-5D48-48D6-A329-7202B44607E3}`; check with `citool -lp -json`. <br>Turning it off: from the July 2026 update, `CiTool.exe --remove-policy <enforce GUID>` plus a restart; on older builds, Secure Boot off and deletion of the .cip files. <br>Not addressed: Windows 10, attestation, older WHQL and inbox drivers (an attestation question from 2026-12-07 is unanswered). | verified | Cross-signed blog 4504818 (published 2026-03-26, v3.0 2026-10-22); "The Windows driver policy" (undated, references the July 2026 update) |
| G10 | `WinVerifyTrust` offers `DRIVER_ACTION_VERIFY` ("Verify the authenticity of a Windows Hardware Quality Labs (WHQL) signed driver"), alongside `WINTRUST_ACTION_GENERIC_VERIFY_V2`. The `DRIVER_VER_INFO` reference page returned 404, so OS-range semantics are unverified. | partially_verified | WinVerifyTrust (updated 2025-08-15) |
| G11 | Inf2Cat `/os:` identifiers run from `10_X64` up to `10_25H2_X64` and `Server2025_X64`. The current page lists no Windows 7/8 identifiers, which fits the end of down-level signing in current kits. | verified | Inf2Cat (ms.date 2023-05-31, updated 2026-02-06) |

**Gap (most important open question):** Windows 7-era WHQL catalogs are SHA-1-signed and chain to roots that expired in 2020/2021. It is unknown whether they:
- pass kernel Code Integrity on 24H2/25H2;
- pass the app's own `WinVerifyTrust` check with `WTD_REVOKE_WHOLECHAIN`;
- pass the app's fail-closed rejection of `CERT_TRUST_REVOCATION_STATUS_UNKNOWN` and offline revocation (ARCHITECTURE 11.2, steps 7 and 8).

If revocation data for expired intermediates is no longer served, the current design would reject every such package. A lab test is needed (section 12).

---

## 6. Q5: Run-time blockers

### 6.1 Memory integrity (HVCI)

**Detection** (Enable memory integrity page, ms.date 2026-10-21, updated 2026-11-17):
- Registry: `HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity`, values `Enabled`, `Locked` and `WasEnabledBy`.
- WMI: `Win32_DeviceGuard`. `SecurityServicesRunning` containing 2 means memory integrity is running; `VirtualizationBasedSecurityStatus` is 0, 1 or 2.

Status: verified.

**Default state:**
- "enabled by default on many new Windows 11 devices"; Microsoft "is also expanding enablement to eligible existing Windows 11 devices" (same page).
- The rollout starts **October 2026** through quality updates, after readiness and compatibility checks. Explicit disables are respected. Newly imaged devices may get it during OOBE (Microsoft comment reply). The post says nothing on how incompatible drivers are handled.

Source: blog "Expanding memory integrity protection across Windows devices" (Peter_Waxman, published 2026-08-31). Status: verified.

**Install versus load:**
- With memory integrity on, an incompatible driver is blocked at load. Windows notifies "A driver can't load on this device", naming the driver and the company, and advises Windows Update, the manufacturer, or turning memory integrity off.
- With memory integrity off, incompatible drivers keep it from being turned on. Windows Security lists them, and the advice is not to delete drivers blindly.
- "if an incompatibility exists for a boot-critical driver, memory integrity protection will be silently turned off if it had been auto-enabled."
- Compatibility has been a requirement for all drivers since 1607.
- Requirements: NX opt-in and `NonPagedPoolNx`; no dynamic code; 0x1000 section alignment; no IAT in an executable section; the old-WDK INIT RWX section has W stripped automatically on Windows 10.

Sources: Support "A driver can't load on this device"; "Why do incompatible drivers prevent using memory integrity" (both undated); HLK "Driver Compatibility with HVCI" (ms.date 2023-03-23). Status: verified.

**Effect on old hardware:** many pre-2016 kernel drivers were never tested for HVCI. A legacy package may install, then fail to load on an auto-enabled Windows 11. Or it may block a later auto-enable, which weakens security without the user knowing. This is an inference from the above; per-driver failure rates are unknown.

### 6.2 Vulnerable driver blocklist

Source: "Microsoft recommended driver block rules", ms.date 2026-05-01, updated 2026-10-08. Status: verified.
- **Default and enforcement:** on by default since the Windows 11 2022 update, with a toggle in Windows Security. Except on Server 2016, it is also enforced whenever HVCI, Smart App Control or S mode is active.
- **Update channel:** updated quarterly and through monthly Windows updates.
- **Downloadable version:** at `aka.ms/VulnerableDriverBlockList` (XML plus binaries; audit and enforced versions; rename to `SiPolicy.p7b`, copy to `%windir%\system32\CodeIntegrity`, refresh). It "usually contains a more complete set" than the in-OS list.
- **Confirmation:** event **3099** in CodeIntegrity/Operational confirms a policy was applied.
- **ASR rule:** "Block abuse of exploited vulnerable signed drivers" stops a vulnerable driver from being *written*, but does not block one already on disk.

**How a third-party app can check a candidate** (format from the App Control rules page, ms.date 2026-10-28):
- **Hash rules** use the Authenticode/PE image hash: SHA-1 and SHA-256, plus page hashes. This hash leaves out the checksum and certificate table, so it is stable across re-signing.
- **FileName rules** use `OriginalFileName` from the version resource, with `MinimumFileVersion` and/or `MaximumFileVersion`. For a *Deny* rule with only a maximum, files at "greater than or equal to the specified version are blocked"; with only a minimum, files at "less than or equal to the specified version are blocked". These are the page's exact words.
- **Signer rules** (Publisher, LeafCertificate, PcaCertificate, WHQL variants) cover the rest.

A candidate's `.sys` files can be hashed, have their version resource read, and be compared with the Deny rules in the downloaded XML. Status: verified for the rule format. The structure of the downloadable zip was not opened, because it is an archive.

### 6.3 Smart App Control (SAC)

Source: Support "What is Smart App Control?" (undated; Windows 11). Status: verified.
- It uses the cloud service's verdict, then the signature: "If the app is unsigned, or the signature is invalid, Smart App Control will consider it untrusted."
- "Recent Windows updates allow Smart App Control to be enabled without requiring a clean installation" and to be re-enabled.
- No driver-specific statement, but the blocklist is enforced when SAC is on (6.2).

**Effect:** the Driver Manager binary and any vendor installer it starts must carry valid Authenticode signatures, or SAC blocks them.

### 6.4 S mode

Source: Windows 10 in S mode driver requirements, updated 2025-07-18. Status: verified.
- Drivers must be signed with Windows, WHQL, ELAM or Store certificates and installed through INF only.
- Not allowed: exe, msi or cab payloads that extract unsigned binaries; UI components; updater apps.
- Blocked inbox components include `cmd`, `powershell`, `reg`, `regedit` and `infdefaultinstall`.

---

## 7. Q6: Driver models that no longer work, and 24H2/25H2 changes

| Area | Status on Windows 10/11 x64 | Status | Source (date) |
| --- | --- | --- | --- |
| XDDM display | "XDDM drivers are not supported for Windows 8 and will not install or run". Microsoft Basic Display (MSBDD) runs until a compatible driver is installed. In the upgrade table, a Win7 OTB WDDM driver is kept when there is no inbox support. MSBDD uses UEFI GOP or VBIOS; on UEFI no mode changes are possible; it is always paired with BasicRender (WARP); from Windows 11 it runs from the DriverStore. | verified | XDDM page (2025-07-18); MSBDD page (2025-11-07) |
| WDDM 1.x | "WDDM 1.3 continues to be supported in Windows 10"; D3D12 needs WDDM 2.0. Windows 10-labelled WDDM 1.0/1.1 packages exist in the Catalog (945, 4 Series, HD 4800). **Whether WDDM 1.0-1.2 drivers load on Windows 11 24H2/25H2 is unverified.** | partially_verified | Driver Convergence (2025-07-18); Catalog |
| NDIS | Removed in Windows 8+: "NDIS 5.x and earlier", IrDA miniports, NetDMA, Token Ring. Not supported: filter intermediate drivers, 802.11 drivers emulating 802.3, NDIS WAN drivers, IPsec offload v1. | verified | NDIS 6.30 backward compatibility (2025-07-18) |
| WLAN | "Vendor-supplied native WLAN drivers continue to work in Windows 10, but functionality is limited to the version of Windows for which they were developed." | verified | Driver Convergence |
| 32-bit drivers | "32-bit *drivers* are not supported on 64-bit versions of Windows." | verified | Porting to 64-bit (2025-03-25) |
| KMDF | Drivers built for KMDF 1.9 run on "Windows XP and later", 1.11 on "Windows Vista and later", 1.13 on "Windows 8.1 and later". | verified | KMDF version history (2025-07-18) |
| Audio | "Existing Windows 8.1 drivers that link to PortClass continue to work" on Windows 10. WaveRT has been the Vista+ model, and no page opened says WaveCyclic or WavePci was removed. The Creative `PCI\VEN_1102&DEV_0002` has no Catalog entry at all, so this is a coverage gap rather than a confirmed model removal. | partially_verified | Driver Convergence; Introducing WaveRT (2025-03-25) |
| Printers (third-party v3/v4) | End of servicing. Timeline: Sept 2023 announcement; 2026-01-15 no new printer drivers published to WU for Windows 11+ and Server 2025+ (case by case); **2026-07-01 ranking always prefers the IPP inbox class driver**; 2027-07-01 only security-related updates. "Existing printer drivers can be installed on Windows PCs, even after the end of servicing." Signing continues for non-Mopria devices, packages with a ceiling ≤ Windows 10, and ARM64. Multi-function devices: IPP print, IPP Fax Out, WS-Scan or eSCL; over USB only in IPP-over-USB mode, with eSCL-only scanning. | verified | EOS plan (ms.date 2025-05-09, updated 2025-07-18) |
| Windows Ready Print | From July 2026 new installs "default to Windows Ready Print where supported"; existing devices are unaffected. Controlled by a Settings toggle and the GPO "Configure Windows Ready Print driver ranking"; the OEM driver can still be chosen. With protected print mode, devices without Windows Ready Print support "cannot be installed". The blog lists no OS versions. | verified | Blog 4527563 (2026-06-12, v2.0 2026-10-19); Windows Ready Print page (2026-06-18) |
| Protected print mode | Enabling it uninstalls printers that use third-party drivers and deletes those drivers from the print driver store; XPS and fax are removed. | verified | Protected print mode page (updated 2026-09-02) |
| Scanners (WIA/TWAIN) | WIA is current ("built-in driver support for ... PTP"). Business Scanning (DSM) was removed in 1809. eSCL/WS-Scan are the scan paths for IPP multi-function devices. No page opened on the current status of TWAIN. | partially_verified | WIA drivers (2025-03-25); Removed features (2026-08-25); EOS plan |
| Deprecated 2026-12-01 (not removed) | IEEE 1394 stack ("does not remove the driver or disable existing IEEE 1394 devices"); legacy USB host controller drivers EHCI/OHCI/UHCI ("does not remove these drivers"); SerCx v1; UcmTcpciCx; UfxChipidea. **Nov 2026:** MTP over Bluetooth (MTP over USB continues). **May 2025:** device metadata, replaced by Driver Package Container Metadata. | verified | Deprecated features (ms.date 2026-12-01, updated 2026-12-02) |
| Removed | Windows Mixed Reality in 24H2; XDDM-based remote display driver; Business Scanning (1809); WMIC (24H2+). | verified | Removed features (ms.date 2026-08-25) |
| 24H2 driver changes | No driver-model removals listed. Additions include WDDM 3.2, UMDF NetAdapterCx, WiFiCx Wi-Fi 7 and ACX. | verified | Driver changes for 24H2 (updated 2025-09-24) |

---

## 8. Q7: Inbox class-driver fallbacks, and presenting "the built-in driver is the best available"

### 8.1 What exists inbox on Windows 11 25H2 (local scan, build 26200)

| Class | Inbox INF (matching ID) | `GenericDriverInstalled,,,,1` in INF | Notes |
| --- | --- | --- | --- |
| HD Audio codec | `hdaudio.inf` (`HDAUDIO\FUNC_01`, with `ExcludeID` entries) | yes | DriverVer 10/25/2026, 10.0.26100.9818 |
| Display | `display.inf`, MSBDA on `PCI\CC_0300` | yes | Microsoft Basic Display Adapter |
| USB video (UVC) | `usbvideo.inf` (`USB\CLASS_0E`) | yes | non-UVC webcams get nothing |
| USB audio | `usbaudio2.inf` (`USB\Class_01&SubClass_0x&Prot_20`); `wdma_usb.inf` (`USB\CLASS_01`) | yes | USB Audio 2.0 since 1703 |
| 1394 OHCI | `1394.inf` (`PCI\CC_0C0010`) | no | stack deprecated 2026-12-01 |
| USB printer transport | `usbprint.inf` (`USB\Class_07`) | no | transport only; the print driver is separate |
| Legacy device-specific (Microsoft provider) | `netrtl64.inf` (RTL8139), `netwlv64.inf` (Intel 3945/4965-era; also DEV 4227/4228/4229/422D/4230/4233/423A/423B), `netbc63a.inf` (BCM4312), `netathrx.inf` (AR928x), `net8187bv64.inf` (RTL8187B) | no | DriverVer 2006-2012; some match only listed SUBSYS or REV IDs |

The USB class driver table (updated 2025-08-15) documents Usbaudio, Usbser, UsbNcm, wmbclass, HID, Usbscan (WIA USB transport), Usbprint, Usbstor/Uaspstor, hubs, CCID, Usbvideo, Bthusb and Rndismp, with WinUSB for vendor-specific class FFh. It notes that "Windows class drivers might not support all of the features". USB Audio 2.0 (ms.date 2025-10-27): "If a partner driver exists on the system or Windows Update, that driver is installed and overrides the class driver". The INF entry `GenericDriverInstalled,,,,1` marks the class driver as generic. Status: verified.

### 8.2 Detection signals

| Signal | Meaning | Status / source |
| --- | --- | --- |
| `DEVPKEY_Device_GenericDriverInstalled` | DEVPROP_TYPE_BOOLEAN, set by Windows. TRUE means "the driver installed for a device instance provides only basic device functionality". Read with `CM_Get_DevNode_Property`; Vista and later. The windows-rs crate exposes `DEVPKEY_Device_GenericDriverInstalled`. | verified. Learn page (updated 2023-02-28); windows-docs-rs |
| `DriverInfPath` not `oem<N>.inf`, plus `DriverProvider` Microsoft | Inbox package, either generic *or* device-specific | verified (local INF data) |
| INF `display.inf` / Basic Display service | Basic display: no GPU acceleration; on UEFI, no mode changes | verified (MSBDD page) |
| Device problem code after install; CodeIntegrity events 3076/3077; "A driver can't load on this device" | Policy or HVCI block | verified (driver policy page, Support pages) |

### 8.3 How to present it

The wording below is a proposal.
- **Inbox device-specific driver, no better Microsoft-signed driver found:** "Windows includes a driver made for this device. No newer Microsoft-signed driver for this Windows version was found." Show "Up to date".
- **Generic class driver** (GenericDriverInstalled = TRUE): "Windows is using its standard driver. Basic functions work. Maker-specific features may be missing. No Microsoft-signed maker driver for this Windows version was found." Offer legacy candidates only behind an explicit opt-in.
- **Microsoft Basic Display:** "Basic display mode: no graphics acceleration, limited resolutions." If a Windows 10-labelled WDDM package exists (the 945, 4 Series and HD 4800 cases), offer it.
- **No driver possible on this Windows:** XDDM-only display, NDIS 5 network, 32-bit-only package, or nothing in any Microsoft channel. Say so plainly, and link to the maker only through the existing vendor link-out rules.

---

## 9. Where the 2026-12-07 research is wrong, incomplete or outdated

| # | Earlier statement | Correction | Status |
| --- | --- | --- | --- |
| R1 | `component_legacy.md` XC-3 note: "results are not sorted by date" | All 55 result lists with two or more dated rows (12 mine and 43 saved by teammates) are in descending "Last Updated" order. Sorting by other columns needs ASP.NET postbacks. | contradicted |
| R2 | `mscatalog_wua.md`: 1000 cap; `&p=N`; details fields | Correct, but missing: (a) the window is the newest 1000, so old entries for busy IDs are unreachable by paging; (b) narrowing with quoted product phrases; (c) no specific-to-generic HWID fallback; (d) Architecture only on the details page, with X86/AMD64 twins under the same title; (e) Version is "n/a" in the listing; (f) "for testing" labels; (g) name-search false positives; (h) printers keyed by `USBPRINT\` IDs. | extended |
| R3 | ARCHITECTURE `driver.inbox` = INF name is not `oem<N>.inf` | Mixes generic class drivers with inbox device-specific legacy drivers. Add `DEVPKEY_Device_GenericDriverInstalled` and Basic Display detection. | corrected (design) |
| R4 | ARCHITECTURE 11.2 steps 7 and 8: chain "to a pinned Microsoft root"; fail closed on `CERT_TRUST_REVOCATION_STATUS_UNKNOWN` and offline revocation | May reject every Windows 7-era WHQL catalog, whose roots are Microsoft Root Authority (expired 2020-12-31) and Microsoft Root Certificate Authority (2021-05-09). Pin these legacy roots explicitly and lab-test revocation behaviour before release. | open risk |
| R5 | `ranking.md` Q6b / ARCHITECTURE cross-signed facts (blog v3.0, 250 h, 3076/3077, `citool -lp -json`) | Still current on 2026-12-08. New: the `CiTool.exe --remove-policy` turn-off path from the July 2026 update. Windows 10 is not covered. | current; minor addition |
| R6 | `chip_vendors.md` xc-vulnerable-driver-blocklist (cites ms.date 2026-05-01) | The page is updated 2026-10-08 with the same substance. Add the Deny-rule semantics (FileName min/max) needed for a pre-check. | updated |
| R7 | (not in the 12-07 research) | New since then or not captured: WU cleanup first batch expired 2026-02-23; HVCI auto-enable rollout from October 2026; 1394/EHCI/OHCI/UHCI/SerCx v1 deprecations dated 2026-12-01; IPP ranking and Windows Ready Print default from July 2026; SAC can now be re-enabled without a clean install. | new |
| R8 | `component_legacy.md` XC-1 implication: "an old driver published once to Windows 10 TH1 (2015) is still offered by Windows Update to Windows 11 today" | Only if not expired by the WU cleanup, not CHID-limited, not ceilinged, and Automatic (otherwise it appears under Optional updates). | qualified |

---

## 10. Design implications: best legal and safe coverage of old hardware

1. **Search order for a legacy device:**
   - (1) Read the current driver state (inbox generic, inbox device-specific, OEM, Basic Display, or problem code).
   - (2) Run a WUA scan that includes Manual/optional drivers (`BrowseOnly`). This covers expanded 8.1 drivers, CHID-targeted OEM drivers and Limit-Public-Disclosure drivers.
   - (3) Search the Catalog by hardware ID.
   - (4) Use vendor link-outs (other topics).
   - (5) If nothing applies, give an explicit "no driver possible" verdict.
2. **Catalog enumeration for old hardware** (extends `mscatalog_wua.md`):
   - Query every ID in `DEVPKEY_Device_HardwareIds`, from most to least specific (no fallback exists, S4). For printers, query the `USBPRINT\` / `WSDPRINT\` IDs of the print queue's devnode, not the USB VID/PID.
   - If the summary reads "of 1000", re-query with partitions `"Windows 11"`, `"Windows 10"`, `"Windows 8.1"`, `"Windows 8"`, `"Windows 7"` and `"Vista"` until each partition is under 1000.
   - Deduplicate by update GUID, then by size and title.
   - Never match by name (S6).
3. **Label classifier.** Parse Products with the double-space rule (S8), or take it from the details page.
   - Classes: `current` (Windows 10/11 labels), `smode` (S variants), `legacy81` (8 / 8.1), `legacy7` (7 / Vista), `pre-vista` (XP / 2000 / 2003) and `excluded` (server-only, "for testing").
   - Pre-Vista and excluded entries are never offered.
4. **Details-page gate before any download:**
   - Architecture must be **AMD64**.
   - One of the device's IDs must appear exactly in `driverhwIDs`; prefer SUBSYS or REV matches.
   - Supported languages must be "all" or match.
   - Record Company, Version and Version Date.
   - Fetch details only for candidates that pass the label filter, with caching and a 2-3 s pace.
5. **Legacy acceptance oracle**, added to ARCHITECTURE 11.2:
   - C1-C10 from 2.5.
   - For Display, offer `legacy7` packages only when the title or details state WDDM. XDDM-era Windows 7/Vista display packages cannot run (Windows 8+ rule).
   - For Net, warn that Vista/7-only packages may be NDIS 5.x. A proposed static check is to inspect `.sys` imports for NDIS 6 registration, which is unverified (12).
   - Run the vulnerable-blocklist Deny-rule pre-check (Authenticode hashes, OriginalFileName plus version, signer).
   - If HVCI is running, run a static PE check (RWX sections, non-0x1000 alignment, IAT in an executable section) and warn that the driver "may be blocked by memory integrity". Never turn HVCI off.
6. **Trust policy for legacy WHQL catalogs:**
   - Keep D8: WHQL required, attestation only by policy, cross-signed rejected.
   - Explicitly pin the legacy Microsoft roots (Microsoft Root Authority, Microsoft Root Certificate Authority) next to the 2010/2011 roots.
   - Decide how `REVOCATION_STATUS_UNKNOWN` on *expired Microsoft WHQL chains* is handled only after the lab test (12). Proposal: accept only if the leaf has EKU `1.3.6.1.4.1.311.10.3.5`, the chain ends at a pinned Microsoft root, and `SetupVerifyInfFileW` / `DRIVER_ACTION_VERIFY` also pass.
7. **UX for legacy candidates:**
   - Label them "Made for Windows 7/8.1, signed by Microsoft. Windows Update does not offer it for this Windows version." Show them only after an explicit opt-in per device.
   - Show the release date and the inbox alternative.
   - Always create a restore point, run a dry run first, and roll back automatically if the device reports a problem code or CodeIntegrity 3077 / "can't load" after install.
8. **Show "built-in driver is the best available"** using the signals in 8.2 and the wording in 8.3. Distinguish generic, device-specific inbox and Basic Display. Do not call a device-specific inbox driver "generic".
9. **Printers:**
   - Check for protected print mode first; if it is on, never offer third-party print drivers.
   - Prefer the IPP class driver / Windows Ready Print when the device supports IPP.
   - For host-based legacy USB printers, do not chase Catalog print drivers by USB ID; link out to the maker.
   - Explain the end-of-servicing timeline.
10. **Respect WU expiry:**
    - Cache Catalog and WUA metadata (not packages) with timestamps.
    - If a WU candidate disappears, assume Microsoft expired it, show the replacement WU offers, and do not reinstall the expired package from the Catalog by default.
11. **Never weaken platform security:**
    - No disabling of HVCI, SAC, the blocklist or the driver policy, and no `CiTool --remove-policy`.
    - When the 2026 driver policy blocks a legacy driver, show Microsoft's own guidance: Optional updates, the manufacturer, or ask the vendor for a WHCP build.
12. **Benchmark against Windows' own path.** For a lab corpus, measure the outcome class per device:
    - Windows alone: inbox plus Automatic WU plus Optional WU.
    - The app: adds the Catalog legacy path.
    - The app plus vendors.

    On this 15-ID sample:
    - The legacy Catalog path is the *only* Microsoft-signed route for the LiDE 100 scanner and some RTL8187/RTL8139 subsystem variants.
    - Inbox drivers cover six IDs fully or for listed subsystems only: RTL8139, BCM4312, AR928x, 3945ABG, RTL8187B and ALC662 (generic).
    - Six IDs have Windows 10/11-labelled packages that WU may already offer.
    - Three IDs have nothing in any Microsoft channel.

---

## 11. Risks and unknowns

- **SHA-1 legacy WHQL chains:**
  - Kernel CI acceptance on 24H2/25H2 is unknown (the KMCS table says "SHA2").
  - `WinVerifyTrust` time-validity and revocation behaviour are unknown.
  - Either can make the whole legacy Catalog path unusable or force a policy exception.
- **Catalog fragility:**
  - No API, no SLA.
  - The ordering, cap, product-phrase narrowing and the two-space separator are undocumented and can change.
  - Throttling or blocking of automated clients is possible.
- **WU cleanup:**
  - The criteria of later phases and the cadence are unpublished, and there is no list.
  - Whether expired drivers stay in the Catalog is unknown.
- **WDDM 1.x on Windows 11** is unverified. The Windows 10-labelled 945, 4 Series and HD 4800 packages may not load there.
- **The cross-signed allow list is unpublished.** Windows 10 and attestation behaviour are undocumented.
- **HVCI auto-enable** (from October 2026) increases load failures for old drivers. There is no reliable static predictor; the HLK test is the real test.
- **Inbox coverage is build- and SUBSYS-dependent.** The local scan covers one PC (25H2, 26200).
- **The legacy USB host controller and 1394 stacks are deprecated** (2026-12-01). They are not removed, but future removal would strand old controllers.
- **Printer policy is in transition.** The IPP preference is from July 2026 and the GPO's ADMX availability is reported missing by readers, so behaviour may differ by build.
- **Windows 10 22H2** reached end of support on 2025-10-14 (Lifecycle, ms.date 2024-09-17). ESU terms were not verified in this session.
- **Research limits.** The WebSearch budget ran out, and some Microsoft pages (DRIVER_VER_INFO) returned 404.

---

## 12. Claims to verify in a lab

1. **Windows 7-era SHA-1 WHQL catalogs** (Catalog `legacy7` AMD64 packages):
   - Do they pass `WinVerifyTrust` (`GENERIC_VERIFY_V2` and `DRIVER_ACTION_VERIFY`) on 25H2?
   - What revocation status is returned for the expired chain?
   - Do they install and load with Secure Boot on?
2. **WU offers on Windows 11 25H2 real hardware:** does WUA (with BrowseOnly) still offer the Windows 10-labelled 945 / 4 Series / HD 4800 / 8600 GT packages, or were they expired?
3. **WDDM 1.0/1.1** (945 v8.15.10.2697, 4 Series v8.15.10.2702): do they load on Windows 11 24H2/25H2?
4. **Catalog persistence:** does the Catalog remove drivers that the WU cleanup expired (compare snapshots over time)?
5. **Product labels:** what do "Windows 8.1 and later drivers" (versus "Windows 8.1 Drivers"), "Windows Next Graphics Driver Dynamic update" and "... for testing" mean?
6. **In-OS blocklist:** where is the in-OS blocklist stored, and how is its version read (file name and event)? Only the download path and event 3099 are documented.
7. **NDIS 5 detection:** is a static `.sys` import check reliable (NDIS 5 versus 6 registration APIs)?
8. **HVCI static pre-check:** how accurate are the RWX / alignment / IAT checks against the HLK HVCI test results?
9. **Windows Ready Print / IPP ranking:** which builds have it, and what is the ADMX availability?
10. **Attestation-signed kernel drivers** under the 2026 policy (an open reader question, 2026-12-07).

---

## 13. Sources

Every source below was opened in this session. Dates are as shown on the page; "undated" means the page shows none.

**Windows Update, the Catalog and publishing**
- https://techcommunity.microsoft.com/blog/hardware-dev-center/removal-of-unwanted-drivers-from-windows-update/4425647 (Cymoki; published 2025-06-19, v2.0 2026-02-24)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/limit-driver-distribution (updated 2026-05-23)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/understanding-windows-update-automatic-and-optional-rules-for-driver-distribution (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update (2025-08-05)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/using-chids (2026-06-05)
- https://techcommunity.microsoft.com/blog/hardware-dev-center/upcoming-changes-to-driver-metadata-and-publishing-validations-in-hardware-dev-c/4511758 (2026-04-15, v5.0 2026-05-22)
- https://techcommunity.microsoft.com/t5/windows-hardware-certification/changes-to-driver-publication-for-windows-7-sp1-windows-server/ba-p/2459992 (2021-06-17)
- https://techcommunity.microsoft.com/t5/windows-hardware-certification/changes-to-driver-signing-for-windows-7-windows-server-2008-r2/ba-p/2460039 (2021)
- https://www.catalog.update.microsoft.com/FAQ.aspx (undated)
- https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site (2025-12-01)
- Live Catalog pages listed in section 2.1 (read 2026-12-08)

**Signing and trust**
- https://learn.microsoft.com/en-us/lifecycle/announcements/sha-1-signed-content-retired (2020-08-10, updated 2021-04-28)
- https://techcommunity.microsoft.com/t5/windows-it-pro-blog/microsoft-to-use-sha-2-exclusively-starting-may-9-2021/ba-p/2261924
- https://support.microsoft.com/topic/kb5003341-issues-you-might-encounter-when-sha-1-trusted-root-certificate-authority-expires-529ae5de-5419-4ae8-a7fc-6dedef110e6b (undated)
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/certificates-and-public-key-infrastructure-pki/trusted-root-certificates-are-required (2026-02-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/lowerlogoversion (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later- (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-rank-information-in-the-setupapi-log (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-categories-and-driver-installation (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later- (ms.date 2022-03-03)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later- (ms.date 2024-08-19)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later- (ms.date 2017-04-20)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/deprecation-of-software-publisher-certificates-and-commercial-release-certificates (ms.date 2025-07-11, updated 2026-03-31)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/whql-release-signature (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/inf2cat (ms.date 2023-05-31, updated 2026-02-06)
- https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust (2025-08-15)
- https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818 (Peter_Waxman; 2026-03-26, v3.0 2026-10-22)
- https://support.microsoft.com/en-us/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443 (undated; references July 2026)

**Run-time protections**
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules (ms.date 2026-05-01, updated 2026-10-08)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/select-types-of-rules-to-create (ms.date 2026-10-28)
- https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity (ms.date 2026-10-21, updated 2026-11-17)
- https://techcommunity.microsoft.com/blog/windows-itpro-blog/expanding-memory-integrity-protection-across-windows-devices/4551984 (published 2026-08-31)
- https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard (ms.date 2023-03-23)
- https://support.microsoft.com/en-us/windows/why-do-incompatible-drivers-prevent-using-memory-integrity-0b7ae567-74de-ee03-1030-9e6fe0d6f4b6 (undated)
- https://support.microsoft.com/en-us/windows/a-driver-can-t-load-on-this-device-8eea34e5-ff4b-16ec-870d-61a4a43b3dd5 (undated)
- https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003 (undated)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/windows10sdriverrequirements (2025-07-18)

**Driver models, deprecations and inbox drivers**
- https://learn.microsoft.com/en-us/windows-hardware/drivers/display/xddm-drivers--not-supported-for-windows-8- (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/display/microsoft-basic-display-driver (2025-11-07)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/display/wddm-in-windows-8 (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/driver-model-convergence (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/network/ndis-6-30-backward-compatibility (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/porting-your-driver-to-64-bit-windows (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/wdf/kmdf-version-history (2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/introducing-the-wavert-port-driver (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/driver-changes-for-windows-11-version-24h2 (2025-09-24)
- https://learn.microsoft.com/en-us/windows/whats-new/deprecated-features (ms.date 2026-12-01)
- https://learn.microsoft.com/en-us/windows/whats-new/removed-features (ms.date 2026-08-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows (ms.date 2025-05-09)
- https://techcommunity.microsoft.com/blog/windows-itpro-blog/introducing-windows-ready-print-and-modernized-driver-selection/4527563 (2026-06-12, v2.0 2026-10-19)
- https://learn.microsoft.com/en-us/windows/modern-print/windows-ready-print (2026-06-18)
- https://learn.microsoft.com/en-us/windows/modern-print/windows-protected-print-mode/windows-protected-print-mode (2026-09-02)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/image/windows-image-acquisition-drivers (2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes (2025-08-15)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/usb-2-0-audio-drivers (ms.date 2025-10-27)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-genericdriverinstalled (2023-02-28)
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Devices/Properties/constant.DEVPKEY_Device_GenericDriverInstalled.html
- https://learn.microsoft.com/en-us/lifecycle/products/windows-10-home-and-pro (ms.date 2024-09-17)

---

## Appendix A: Raw data and scripts (scratchpad, read-only evidence)

- Catalog search JSON and page-0 HTML: `research2/mslegacy/raw/` (15 queries; `run1.log` holds the summaries).
- Last pages, narrowed queries and details pages: `research2/mslegacy/raw2/`.
- Scripts:
  - `research2/mslegacy/tools/cat.py`: search pages, HTML only, 2 s pacing.
  - `catpage.py`: one search page, or a details page.
  - `summ.py`: ordering, labels and date ranges.
  - `infscan.py` / `infcount.py`: local inbox INF scan, UTF-16 aware.
- Saved texts of the pages fetched earlier: `research2/mslegacy/fetched/`.
