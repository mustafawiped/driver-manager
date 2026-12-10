# matching_identification: identifying old devices, and finding, matching and pre-screening drivers for them

Research date: 2026-12-08. Target: Windows 10/11 x64 (Driver Manager, Tauri 2 + Rust).
Builds on `docs/research/ranking.md`, `enumeration.md`, `mscatalog_wua.md` (all 2026-12-07) and on the
teammate reports in this folder (`component_legacy.md` XC-1..XC-11, `competitors_commercial.md`,
`competitors_oss_vendor.notes.md`, `lit_notes.md`). Those are referenced, not repeated.

Evidence labels: **[verified]** = primary source opened or reproduced locally; **[partially_verified]** =
part confirmed, part inference or a single observation; **[unverified]** = not confirmed;
**[contradicted]** = a source says one thing, the evidence shows another.

## 0. Method and limits

- Read-only web reading of Microsoft Learn, Microsoft Support, the Windows IT Pro blog, the PCI ID and
  Linux USB ID projects, hwdata, LOLDrivers, linux-hardware.org and DeviceHunt. No executables,
  archives, driver packages or catalogs were downloaded. Text/JSON/CSV data files were read
  (pci.ids, usb.ids, pnp.ids, LOLDrivers drivers.csv and part of drivers.json).
- Local experiments on Windows 11 Pro 25H2, build 26200, x64, **unelevated** (IsInRole(Administrator) =
  False), 2026-12-08:
  - 29 synthetic, unsigned test INFs (one Models line `%D%=Inst,PCI\CC_0C0330`, Class=USB) to probe
    `[Manufacturer]` TargetOSVersion handling with `SetupDiGetActualModelsSectionW` (current platform and
    `SP_ALTPLATFORM_INFO_V3` emulation of amd64 6.1.7601, 10.0.19045, 10.0.22000, 10.0.26100, 10.0.26200,
    x86 10.0.19045, arm64 10.0.26100), `SetupDiGetActualSectionToInstallExW`, and the ranking oracle
    (`DI_ENUMSINGLEINF` + `DI_FLAGSEX_ALLOWEXCLUDEDDRVS`, `SPDIT_COMPATDRIVER`).
  - A Driver Store search for every present device (`DI_FLAGSEX_SEARCH_PUBLISHED_INFS`).
  - A scan of the `OSAttr` attribute in the 403 catalogs of the local Driver Store.
  - Reads of Code Integrity state (registry, WMI, event log, files).
  Hardware IDs shown in this report are generic examples or masked; nothing local was sent anywhere.
- Limits: one machine, one build; unsigned test INFs (signature-related behaviour of real signed
  down-level packages was not tested); no WebSearch was available for the second half of the session,
  so some leads (UEFI registry terms, a static HVCI scanner, academic papers on driver matching) stay
  unverified.

## 1. Summary

1. **Matching is exact string equality between a device ID and an INF ID**, scored by position
   (rank `0xSSGGTHHH`, ranking.md Q1-Q2). Search strategy must therefore be "query broad, accept
   exact": query sources with progressively less specific prefixes, then keep only packages whose INF
   (or published HWID list) contains one of the device's own hardware or compatible IDs. **On Windows 11
   26200 the PCI IDs `VEN&DEV&REV` and `VEN&DEV` are compatible IDs, not hardware IDs** (observed),
   so an old INF that lists only `PCI\VEN_x&DEV_y` still matches, with identifier score `0x2001`. [verified]
2. **TargetOSVersion on x64 (29-case test):** a Models section is usable on Windows 10/11 x64 only if
   its decoration names amd64 (`NTamd64`, case-insensitive). Undecorated, `.NT`, `.NTx86`, `NT.6.1`
   (no architecture), `NTia64`, `NTarm64` are **not** applicable. Down-level `NTamd64.5.2/6.0/6.1/6.3`
   apply forward to 10.0. Build suffixes are a numeric minimum (`...26200` applies on 26200,
   `...26201` does not). An empty section for a newer version excludes that OS. `NTamd64.6.1...7601`
   is invalid everywhere. The Learn page "Combining platform extensions" is **contradicted** on two
   points (section 2.4). [verified locally]
3. **The ranking oracle alone is not a sufficient applicability test for old packages:** an INF with
   an amd64 Models section but only an `.NTx86` install section still produced a driver node
   (rank `0x80FF2005`). Add an install-section resolution check
   (`SetupDiGetActualSectionToInstallExW` with an amd64 alt-platform) and a PE machine check. [verified locally]
4. **Naming unknown devices:** bundle pci.ids (v2026.12.08; 2,527 vendors, 21,934 devices, 18,273
   subsystems; GPL-2.0+ or BSD-3-Clause) and usb.ids (v2026.11.25; 3,427 vendors, 20,540 devices;
   GPL-2.0+ or BSD-3-Clause), plus hwdata `pnp.ids` (2,556 PNP vendor prefixes, derived from the UEFI
   registry; hwdata licence GPL-2.0+ or XFree86 1.0). All nine spot-checked 1990s/early-2000s
   devices were present.
   Do not use DeviceHunt (no terms found) or the unlicensed `linuxhw/IDs` files. [verified]
5. **Local sources:** the Driver Store is "trusted" (catalog signature checked at staging) and can
   be ranked unprivileged in a median 23.9 ms per device (195 devices, 12.7 s wall). On this PC it
   held no better driver for any present device, so its value is for missing-driver devices,
   reinstalls and `Windows.old` (kept 10 days after an upgrade). Store packages still need the app's
   own policy: 11 of 387 local packages are vendor-signed (not WHCP). [verified]
6. **Pre-screening old packages** needs five checks the current ARCHITECTURE pipeline lacks:
   install-section architecture, PE machine/format, removed driver models (XDDM, NDIS 5.x, filter
   intermediate, IrDA/ATM/Token Ring/802.3-emulating Wi-Fi/NDIS WAN), HVCI static rules (no W+X
   section, 4 KiB section alignment, IAT not in an executable section), and blocklists (LOLDrivers
   Authenticode SHA-256; Microsoft recommended driver block rules). Memory-integrity state,
   blocklist switch and Code Integrity events are all readable **unelevated**. [verified]
7. **Microsoft vulnerable driver blocklist:** default-on since the Windows 11 2022 update, enforced
   with HVCI / Smart App Control / S mode, updated quarterly plus monthly servicing; the
   downloadable XML is "usually" more complete than the in-box list (page ms.date 2026-05-01,
   updated 2026-10-08). The in-box `driversipolicy.p7b` is readable but its format is undocumented. [verified]
8. **LOLDrivers** (Apache-2.0): 719 entries (594 vulnerable, 125 malicious) with Authenticode
   (Authentihash) SHA-256 for 2,369 samples; its own semantics say exact file/Authenticode hashes are
   the only blocking indicators. [verified, snapshot 2026-12-08]
9. **Cross-signed trust removal** (blog published 2026-03-26, updated 2026-10-22): Windows 11 24H2,
   25H2, 26H1 and Server 2025 from the April 2026 update; evaluation mode until 250 h uptime and
   3 restarts (Windows 11) with no failing cross-signed driver; an allow list of widely used legacy
   drivers. The Learn "Driver Signing Policy" page (ms.date 2024-08-19) still lists the old
   cross-signing exceptions and is outdated. [verified]
10. **"Why no driver" taxonomy** (section 6): 12 reasons, each with a detectable evidence trail, so
    the UI can say *why* instead of "Unknown". This is where the app can beat every surveyed
    updater: none documents such a classification (competitors_commercial.md).
11. **Performance:** oracle cost grows with INF size: 1.8-2.2 ms per call for small INFs, 12 ms for a
    3.3 MB INF and 129-400 ms for two 5 MB INFs; decoration checks cost 0.21 ms per INF (9 platform
    evaluations). Pre-filter candidate INFs by exact ID membership before calling the oracle. [verified locally]

## 1a. Corrections to earlier documents

| Document and claim | Finding | Status |
|---|---|---|
| Learn "Combining Platform Extensions..." (ms.date 2022-06-15): undecorated Models is used "for all versions of all operating systems"; `nt.6.0` applies "on any supported hardware platform" | Both are x86-only on 26200 x64 (cases A, Q). ranking.md Q3a cites this page; its own line "non-x86 targets must be decorated" is the correct rule | contradicted |
| ranking.md Q3a / line 215: build table ends at 26100, newer builds "rely on the general rules" | Confirmed numerically on 26200: `...26200` applies, `...26201` does not; a BuildNumber with a pre-10.0 version is invalid | verified (extends) |
| ranking.md Q4a: `pnputil /enum-devices /drivers` "the docs say to run it elevated" | It and `/enum-drivers` (also `/format xml`) run unelevated on 26200 | verified (practice differs from docs) |
| ranking.md signer-score note: unsigned "0xC0000000 without" a `.nt` DDInstall | Unsigned test INFs with undecorated DDInstall (and `$Chicago$`) scored `0x80` | partially_verified |
| ARCHITECTURE 10.2 item 2: "Architecture or OS range that does not fit: NotApplicable" | Down-level (Windows 7/8.1) x64 sections apply forward to 10/11; only architecture or an explicit empty section excludes. Do not exclude by source OS labels | verified |
| ARCHITECTURE 10.2 item 5: estimate match type from the device's ID lists | Correct in principle, but on Windows 11 `PCI\VEN&DEV` and `VEN&DEV&REV` are compatible IDs (T=2), unlike Learn's PCI template | verified |
| ARCHITECTURE 10.3 / 11.2: the oracle is "definitive" | It returned a node for an INF whose install section exists only for x86 (case ZB): add install-section and PE checks | verified |
| Learn "Identifiers for PCI devices": `VEN&DEV&REV`, `VEN&DEV` listed as hardware IDs | Observed as compatible IDs on 26200 (the page's own note says Windows 10 moved some IDs) | contradicted (list), consistent (note) |
| Learn "Enable memory integrity": query `Win32_DeviceGuard` "from an elevated" session | Works unelevated on 26200 | verified (practice) |
| Learn "Driver Signing Policy" (ms.date 2024-08-19): cross-signed exceptions | Outdated for 24H2+ by the 2026 cross-signed trust removal | verified |
| enumeration.md: CHID string normalization not captured | Still open: neither the Learn CHID page nor fwupd's HWIDs page documents encoding/namespace | unverified (gap remains) |

## 2. Sub-question 1: search strategy

### 2.1 What a device reports (observed on 26200, values masked) [verified]

PCI (Learn "Identifiers for PCI devices", ms.date 2024-05-02, updated 2025-07-18, lists
`VEN&DEV&SUBSYS&REV, VEN&DEV&SUBSYS, VEN&DEV&REV, VEN&DEV, VEN&DEV&CC_ccsspp, VEN&DEV&CC_ccss` as
hardware IDs, and notes "In Windows 10, some IDs that previously appeared in the Hardware IDs list now
appear in the list of Compatible IDs"). Observed on a present PCI device:

```
Hardware IDs:   PCI\VEN_x&DEV_x&SUBSYS_x&REV_x
                PCI\VEN_x&DEV_x&SUBSYS_x
                PCI\VEN_x&DEV_x&CC_x          (ccsspp)
                PCI\VEN_x&DEV_x&CC_x          (ccss)
Compatible IDs: PCI\VEN_x&DEV_x&REV_x         <- index 0
                PCI\VEN_x&DEV_x               <- index 1
                PCI\VEN_x&CC_x  (x2), PCI\VEN_x, PCI\CC_x (ccsspp), PCI\CC_x (ccss)
```

SUBSYS is `s(4)n(4)`: subsystem ID followed by subsystem **vendor** ID; `0000`/`FFFF` are invalid
vendor codes (same Learn page).

USB device (observed): hardware IDs `USB\VID_x&PID_x&REV_x`, `USB\VID_x&PID_x`; compatible IDs
`USB\COMPAT_VID_x&Class_x&SubClass_x&Prot_x`, `...&SubClass_x`, `...&Class_x`, then
`USB\Class_x&SubClass_x&Prot_x`, `USB\Class_x&SubClass_x`, `USB\Class_x`.

HD Audio codec (observed): hardware IDs `HDAUDIO\FUNC_01&VEN_x&DEV_x&SUBSYS_x&REV_x`,
`HDAUDIO\FUNC_01&VEN_x&DEV_x&SUBSYS_x`; 13 compatible IDs mixing `CTLR_VEN`/`CTLR_DEV` (the HD Audio
controller) with codec `VEN/DEV/REV`, ending in `HDAUDIO\FUNC_01` (the generic match that lets the
in-box HD Audio driver bind).

### 2.2 How Windows treats less specific INF IDs [verified]

- The identifier score is `T×0x1000 + index` (ranking.md Q2): T=0 device hardware ID = INF hardware ID,
  T=1 device hardware ID = INF compatible ID, T=2 device compatible ID = INF hardware ID, T=3 both
  compatible. Lower is better; signature score (high byte) dominates.
- Reproduced: test INFs listing `PCI\CC_0C0330` matched an xHCI controller with `T/HHH = 2005`
  (compatible ID index 5); the in-box `usbxhci.inf` node had rank `0x00802005` (same identifier score,
  in-box signer score).
- Consequences for old INFs on Windows 10/11:
  - `PCI\VEN_v&DEV_d&SUBSYS_ssssnnnn` in the INF: hardware-ID match, score `0x0001` (or `0x0000` with REV).
  - `PCI\VEN_v&DEV_d` only (typical XP-era generic INF): compatible-ID match, score `0x2001`.
  - A different SUBSYS (another OEM's board): **no match at all**; prefixes are never matched.
  - `USB\VID_v&PID_p`: hardware-ID match, score `0x0001`.
- ARCHITECTURE 10.2 item 5 estimates match type/position "from the device's ID lists": it must use the
  device's real lists (above), not the Learn template, or `VEN&DEV` matches will be estimated as T=0.

### 2.3 Query ladder for sources [partially_verified: algorithm is a design built on verified rules]

```
inputs: device.hardware_ids[], device.compatible_ids[], system (manufacturer, model, SKU, CHIDs)
for each enabled source, in source priority order:
  WUA (mscatalog_wua.md): no ID input; Windows evaluates applicability itself. Keep as first source.
  Catalog / OEM / chip-vendor search by ID string:
    L1  most specific hardware ID              PCI\VEN&DEV&SUBSYS&REV | USB\VID&PID&REV | HDAUDIO\...&SUBSYS&REV
    L2  hardware ID without REV                PCI\VEN&DEV&SUBSYS     | USB\VID&PID       | HDAUDIO\...&SUBSYS
    L3  VEN&DEV (PCI compatible index 1), or HDAUDIO\FUNC_01&VEN&DEV       (recall step; many results)
    stop: never query class-only or vendor-only IDs (PCI\CC_*, PCI\VEN_v, USB\Class_*, HDAUDIO\FUNC_01):
          they are served by in-box class drivers (component_legacy.md XC-7) and return huge lists
  accept a result only if its published HWID list (Catalog ScopedViewInline driverhwIDs, OEM catalog
  HWID lists) contains, case-insensitively and as a whole string, one of device.hardware_ids or
  device.compatible_ids; record which one and its (T, index) -> estimated identifier score
  if L1/L2 returned accepted results, L3 is only needed when the device runs an in-box or no driver
```

Notes:
- The Catalog matches partial IDs (observation in mscatalog_wua.md Q3) and caps at 1,000 results; L3
  queries for popular chips (e.g. an Intel NIC returned 839 rows) must page and post-filter. For old
  devices the lists are short.
- A `SUBSYS`-specific result whose SUBSYS differs from the device is not a fallback candidate: Windows
  will not match it. Only an INF that also lists a matching less specific ID can install.
- OEM (CHID/model) targeting is invisible in the Catalog (mscatalog_wua.md Q3); keep the
  `NotOfferedByWindowsUpdate` risk flag and compare `Company` with the system manufacturer.

### 2.4 Which `[Manufacturer]` decorations Windows 10/11 x64 accepts (29-case test) [verified locally]

`yes` = `SetupDiGetActualModelsSectionW` returned a non-empty section; `no` = it returned FALSE with
error 0xD (ERROR_INVALID_DATA); `excl` = it returned an existing but empty section (the documented
exclusion). "Current" is the real platform (amd64 10.0.26200); other columns are V3 alt-platform
emulation (ProductType 1). Oracle = nodes from `SetupDiBuildDriverInfoList` on the real device.

| Case | Decoration(s) on the Manufacturer line | Current | amd64 6.1.7601 | amd64 10.0.19045 | amd64 10.0.22000 | amd64 10.0.26100 | x86 10.0.19045 | arm64 | Oracle |
|---|---|---|---|---|---|---|---|---|---|
| A | none (undecorated) | no | no | no | no | no | yes | no | 0 |
| B | `NT` | no | no | no | no | no | yes | no | 0 |
| C | `NTx86` | no | no | no | no | no | yes | no | 0 |
| D | `NTamd64` | yes | yes | yes | yes | yes | no | no | 1 |
| E | `NTamd64.5.2` | yes | yes | yes | yes | yes | no | no | 1 |
| F | `NTamd64.6.0` | yes | yes | yes | yes | yes | no | no | 1 |
| G | `NTamd64.6.1` | yes | yes | yes | yes | yes | no | no | 1 |
| H | `NTamd64.6.3` | yes | no | yes | yes | yes | no | no | 1 |
| I | `NTamd64.10.0` | yes | no | yes | yes | yes | no | no | 1 |
| W | `NTamd64.10` (major only) | yes | no | yes | yes | yes | no | no | 1 |
| J | `NTamd64.10.0...26100` | yes | no | no | no | yes | no | no | 1 |
| K | `NTamd64.10.0...26200` | yes | no | no | no | no | no | no | 1 |
| L | `NTamd64.10.0...26201` | no | no | no | no | no | no | no | 0 |
| M | `NTamd64.10.0...99999` | no | no | no | no | no | no | no | 0 |
| X | `NTamd64.11.0` | no | no | no | no | no | no | no | 0 |
| N | `NTamd64.6.1` + empty `NTamd64.10.0` | excl | yes | excl | excl | excl | no | no | 0 |
| O | `NTamd64.6.1` + empty `NTamd64.10.0...22000` | excl | yes | yes (6.1) | excl | excl | no | no | 0 |
| P | `NTamd64.6.1...7601` | no | no | no | no | no | no | no | 0 |
| Q | `NT.6.1` (no architecture) | no | no | no | no | no | yes | no | 0 |
| R | `NTamd64...1` (workstation) | yes | yes | yes | yes | yes | no | no | 1 |
| S | `NTamd64...3` (server) | no | no | no | no | no | no | no | 0 |
| T | `NTia64` | no | no | no | no | no | no | no | 0 |
| U | `NTarm64` | no | no | no | no | no | no | yes | 0 |
| V | `ntAMD64.6.1` (case) | yes | yes | yes | yes | yes | no | no | 1 |
| Y | `NTx86`, `NTamd64` declared but `[Models.NTamd64]` absent | name returned, section missing | same | same | same | same | yes | no | 0 |
| Z | `NTamd64`, `Signature="$Chicago$"` | yes | yes | yes | yes | yes | no | no | 1 |
| ZA | `NTamd64`, `Signature="$Windows 95$"` | yes | yes | yes | yes | yes | no | no | 1 |
| ZB | `NTamd64`; install section only `[Inst.NTx86]` | yes | yes | yes | yes | yes | no | no | **1** |
| ZC | `NTx86.6.1` + empty `NTamd64.6.1` | excl | excl | excl | excl | excl | yes | no | 0 |

(The emulated 10.0.26200 column equals "Current" in every case and is omitted. For INFs without an
x86 decoration, x86 emulation returned the undecorated name `Models`, which does not exist in those
INFs: shown as "no".)

Rules derived (all on 26200 x64):
1. An amd64 decoration is mandatory; matching is case-insensitive. ranking.md Q3a's "non-x86 targets
   must be decorated" holds. **[contradicted]** Learn "Combining Platform Extensions with Operating
   System Versions" (ms.date 2022-06-15, updated 2025-03-25) says an undecorated section is used "for
   all versions of all operating systems" and that `nt.6.0` applies "on any supported hardware
   platform"; cases A and Q show both are x86-only on this build.
2. Version: the highest decorated version not above the OS wins (H, I not applicable on emulated 6.1);
   a major-only `10` works; `11.0` is never applicable on Windows 11 (still 10.0).
3. BuildNumber is a numeric minimum compared with the real build (J, K, L, M); BuildNumber with a
   version below 10.0 makes the decoration invalid everywhere (P), as the Learn page states ("must
   both be greater than ... build 14310").
4. ProductType: workstation (1) applies, server (3) does not, on a client SKU.
5. An existing but empty section for a newer OS excludes the package on that OS even when an older
   section exists (N, O, ZC); this is how vendors mark "not for Windows 10/11" or "not for Windows 11".
6. If the selected section does not exist (Y), Windows does not fall back to another decoration on the
   same line: 0 nodes.
7. The `[Version] Signature` value is not a filter: `$Chicago$` and even `$Windows 95$` packages ranked.
8. Unsigned test INFs scored signer byte `0x80` (SIGNERSCORE_UNSIGNED) even with an undecorated
   DDInstall section and a `$Chicago$` signature; ranking.md Q-signature says `0xC0000000` (W9X_SUSPECT)
   is used "without .nt". On amd64 every applicable INF has an NT-decorated Models section, which may be
   why `0xC0` never appeared. [partially_verified; irrelevant to the app because unsigned is rejected]

### 2.5 Down-level packages (Windows 7 / 8.1 era) [verified with one inference]

- Forward applicability: a package whose only x64 section is `NTamd64.6.1` or `NTamd64.6.3` is
  applicable on Windows 10 and 11 unless it also carries an empty newer section (rules 2 and 5).
  Windows Update itself offers 8.1-era drivers forward (component_legacy.md XC-1).
  **Correction to ARCHITECTURE 10.2 item 2:** "OS range that does not fit: NotApplicable" must not
  use OS labels such as "Windows 7" from source metadata; only architecture and an explicit exclusion
  can rule a package out before the INF is read.
- Catalog `OSAttr` is not an applicability gate. 397 of 403 local Driver Store catalogs contain
  `2:10.0`; the 6 that do not (`2:5.1,...,2:6.3` or `...,2:6.4`, Arduino/Adafruit/Genuino/Linino,
  vendor-signed) are installed and working. Most common values across all 403 catalogs: `2:10.0`
  (370), `2:5.1,2:5.2,2:6.0,2:6.1,2:6.2,2:6.3,2:10.0` (17). [verified locally]
- Signature tier of old WHQL catalogs: ranking.md Q1 records that a WHQL signature "older than the class
  LowerLogoVersion" scores in the Authenticode band. Local values: MEDIA 5.1; 1394, Image, Infrared,
  MultiPortSerial, PnpPrinters, USB, USBDevice 5.2; Display, Net, Unknown 6.0 (registry
  `HKLM\SYSTEM\CurrentControlSet\Control\Class\{guid}\LowerLogoVersion`). So Windows 7/8.1 WHQL
  catalogs keep WHQL scoring in every class on this PC; XP/2003-era WHQL Display/Net catalogs would not.
  That `OSAttr` is the input of this comparison is an inference. [partially_verified]
- D8 (WHQL catalog required) is unaffected by OS age: a Windows 7 WHQL catalog carries the WHQL EKU.
  Whether the app should accept pre-Windows-10 WHQL catalogs is a policy decision (see section 9).

### 2.6 Checking applicability offline [verified locally]

Before download (metadata only):
- Exact ID membership of the source's published HWID list (2.3); architecture label when the source has
  one; nothing else. Keep `NeedsPackage` ("to be confirmed") as in ARCHITECTURE 10.2.

After download and extraction (unprivileged, no staging):
1. `SetupOpenInfFileW(INF_STYLE_WIN4)`; read `[Version]`, `[Manufacturer]` lines.
2. For each Manufacturer line: `SetupDiGetActualModelsSectionW(&ctx, alt=NULL)` for the real platform.
   FALSE + 0xD = not applicable on this OS/architecture; a returned name with `SetupGetLineCountW == 0`
   = explicitly excluded; `== -1` = declared but missing (package defect).
3. Optional classification: repeat with `SP_ALTPLATFORM_INFO_V3`
   (cbSize, Platform=2, Major, Minor, ProcessorArchitecture 9=amd64 / 0=x86 / 12=arm64, Flags,
   FirstValidatedMajor/Minor, ProductType=1, SuiteMask, BuildNumber; flags constants
   `SP_ALTPLATFORM_FLAGS_VERSION_RANGE`=1, `SP_ALTPLATFORM_FLAGS_SUITE_MASK`=2, from windows-sys) for
   x86 10.0 and amd64 6.1: "x86 only" = applicable on x86 but not amd64; "excluded on 10.0" =
   applicable on 6.1 but empty on 10.0.
4. For each matching Models line, resolve its install section with
   `SetupDiGetActualSectionToInstallExW(inf, section, alt=amd64 10.0.<build>)` and require the result to
   exist (`SetupGetLineCountW >= 0`). Case ZB shows the oracle does not do this.
5. Ranking oracle (ARCHITECTURE 10.3), unchanged.

Cost on 26200: steps 2-4 for 9 platforms plus 2 section lookups: 0.21 ms per small INF (n=145).
Oracle (step 5) per call: 1.83 ms (test INF, n=100), 2.2 ms (`usbxhci.inf`, 8 KB), 12.3 ms (3.3 MB INF),
128.7 ms and 400.3 ms (two 5 MB INFs, n=10 each). A store-wide search per device
(`DI_FLAGSEX_SEARCH_PUBLISHED_INFS`) cost a median 23.9 ms, p95 156 ms, max 416 ms, i.e. less than a
single large INF parsed through `DI_ENUMSINGLEINF`.

## 3. Sub-question 2: naming unknown devices

Naming never selects a package; it only gives the user a meaningful label and gives search a vendor
name. Order: `FriendlyName` > `DeviceDesc` > `BusReportedDeviceDesc` (enumeration.md; the bus-reported
string is often the only real name for a USB device without a driver) > ID databases > class name.

| Source | Content and size (2026-12-08) | Licence / terms | Update cadence | Old-device coverage | Access | Status |
|---|---|---|---|---|---|---|
| pci.ids (PCI ID Repository, pci-ids.ucw.cz) | Version 2026.12.08; 2,527 vendors, 21,934 devices, 18,273 subsystem lines; class-code section (`C 0c / 03 / 30` style) | "either the GNU General Public License (version 2 or higher) or the 3-clause BSD License"; "compilation of factual data ... copyright only covers the aggregation and formatting" | Dated snapshots (header Version = date; fetched copy dated 2026-12-08 03:15); exact cadence not documented on the pages read | Spot checks present: 8086:7110 PIIX4 ISA, 10ec:8139 RTL-8139, 1002:4752 Rage XL, 5333:8811 Trio32/64, 1106:3038 VIA UHCI, 13f6:0111 CMI8738 | `https://pci-ids.ucw.cz/v2.2/pci.ids` (HTTPS 200). Learn's PCI ID page links the repository | verified |
| usb.ids (Linux USB ID Repository) | Version 2026.11.25; 3,427 vendors, 20,540 devices; class section | linux-usb.org: "can be distributed under the terms of either the GNU General Public License (version 2 or later) or of the 3-clause BSD License" | Dated snapshots (last 2026-11-25) | Spot checks present: 046d:c00e Logitech mouse, 0781:5151 SanDisk Cruzer, 04b8:0005 Epson printer | `www.linux-usb.org` HTTPS failed (certificate mismatch earlier, connection failure now); `https://usb-ids.gowdy.us/usb.ids` serves the identical file (same size 730,648 B and Last-Modified) and is the database front-end linked from linux-usb.org | verified |
| pnp.ids (hwdata, from the UEFI PNP ID registry) | 2,556 three-letter vendor prefixes (e.g. `PNP` Microsoft, `DEL` Dell Inc., `HWP` Hewlett Packard, `LEN` Lenovo, `GSM` LG Electronics, `AUO` AU Optronics) | hwdata: "GNU General Public License, version 2 or later" or "XFree86 1.0 license"; the UEFI registry's own terms not read | hwdata Makefile notes the UEFI export "can't auto-download due to Cloudflare" and must be fetched manually | Monitors (EDID), ACPI `_HID`/PNP IDs of all ages | `https://raw.githubusercontent.com/vcrhonek/hwdata/master/pnp.ids` | partially_verified |
| UEFI PNP / ACPI ID registries (uefi.org/PNP_ID_List, /ACPI_ID_List, /uefi-pnp-export) | Authoritative registries | Not read: HTTP 403 (Cloudflare challenge) for both curl and WebFetch | n/a | ACPI 4-letter IDs only here | Blocked for automated clients | unverified |
| HD Audio codec IDs | `HDAUDIO\FUNC_01&VEN_vvvv&DEV_dddd...`: `VEN` resolved as a PCI vendor ID in pci.ids for the one local codec (n=1); pci.ids has no codec device names | as pci.ids | n/a | vendor name only | local | partially_verified |
| DeviceHunt (devicehunt.com) | "PCI & USB Hardware Database", "5,956 vendors" | No licence, terms or data-source statement found on the pages read | unknown | unknown | Website only; queries would disclose IDs to a third party (D14) | partially_verified: do not use |
| linux-hardware.org / github.com/linuxhw | Probe database "to anonymously collect hardware details of Linux-powered computers"; datasets `LsPCI`, `LsUSB`, `DevicePopulation`, `EDID`, `Drivers` are CC-BY-4.0; `SupportedIDs` BSD-3-Clause; `IDs` (copies of pci.ids, usb.ids, SIV lists, smartmontools drivedb) has **no licence** | GitHub API licence field | Last pushes 2025-01 to 2026-01 | Population statistics of PCI devices; Linux driver lists | GitHub | verified (licences); Linux-centric |

Recommendations:
- Bundle pci.ids and usb.ids under the BSD-3-Clause option (keeps the MSI free of GPL obligations;
  legal review still advised), converted at build time into a compact lookup table with the source
  version recorded in the app's "About/data sources" page. Refresh at each release; optional in-app
  refresh only from the two HTTPS URLs above (both would need allow-list entries for a "metadata"
  purpose).
- Use pnp.ids only for vendor prefixes (monitors, ACPI/PNP IDs) and label the result as "vendor prefix
  registered to ..." because `_HID` prefixes are not always used by their registrant.
- Naming fallbacks for ID shapes: `PCI\CC_ccss[pp]` and `USB\Class_cc` names come from the class
  sections of pci.ids/usb.ids; `ACPI\PNPxxxx` is the Microsoft (`PNP`) prefix.
- CHIDs (OEM matching) are covered by enumeration.md Q5c. The Learn CHID page (updated 2026-06-05)
  confirms SHA-1 GUIDs, HardwareID-0..14 field sets for Windows 10+, and "A CHID is only generated if
  every individual SMBIOS field used to create it is populated". fwupd's documentation lists the same
  15 combinations and says its output "matches the output of `ComputerHardwareIds.exe`", but does not
  document the string normalization; the enumeration.md gap remains open. [partially_verified]

## 4. Sub-question 3: official sources already on the PC

### 4.1 Driver Store [verified]

- Learn "Driver Store" (updated 2025-07-18): "a trusted collection of inbox and non-Microsoft driver
  packages"; "Only the driver packages in the Driver Store can be installed on a device"; before staging
  "the catalog file must be signed with a trusted digital signature" and the INF must be syntactically
  correct with all referenced files present.
- Unprivileged evaluation (this session): building the compatible list with
  `DI_FLAGSEX_SEARCH_PUBLISHED_INFS` (0x80000000) | `DI_FLAGSEX_ALLOWEXCLUDEDDRVS` (0x800) |
  `DI_FLAGSEX_EXCLUDE_OLD_INET_DRIVERS` (0x00800000) for all 195 present devices: 0 build failures,
  317 store nodes, 0 unsigned nodes, the installed node present in 191 lists, **0 devices with a
  better-ranked or same-rank-newer store node**, 0 missing-driver devices. Median 23.9 ms per device,
  p95 156.2 ms, max 415.6 ms; 12.7 s wall for all devices.
- `pnputil /enum-drivers` and `/enum-devices /drivers` ran unelevated on 26200 (ranking.md Q4a says the
  docs ask for elevation). `pnputil /enum-drivers /format xml` returned 387 packages with fields
  `DriverName, OriginalName, ProviderName, ClassName, ClassGuid, ClassVersion, ExtensionId,
  DriverVersion, SignerName, CatalogAttributes/Attribute, WhcpVersion`. SignerName: 376 "Microsoft
  Windows Hardware Compatibility Publisher", 11 vendor signers (Intel Corporation 4, three Arduino
  legal entities 5, Adafruit Industries 1, one other).
  CatalogAttributes: Universal 348, Declarative 28, Legacy 11 (all 11 vendor-signed packages were
  "Legacy"); WhcpVersion "Unknown" for all 387. The `/format xml` option and these fields were not
  found documented; do not parse them in production. [verified locally; documentation unverified]
- What the store is good for: devices with problem code 28 after a reset or a hardware swap,
  re-binding a device that lost its driver, and listing previous versions as rollback candidates.
  Windows already chooses the best store driver when it installs a device, so "better than installed"
  store hits should be rare (0 of 195 here).
- Policy still applies: staging only proves "trusted" (vendor Authenticode included). Before the app
  installs a store package it must pass D8 (WHQL catalog), the blocklists and the HVCI check (5.x).

### 4.2 Windows.old after an upgrade [partially_verified]

- Microsoft Support: "Ten days after you upgrade to Windows, your previous version of Windows is
  automatically deleted from your PC" (page undated).
- Method (designed, not run: no Windows.old on this PC): point `DriverPath` at
  `C:\Windows.old\Windows\System32\DriverStore\FileRepository` with `DI_FLAGSEX_RECURSIVESEARCH`
  (0x40000000) | `DI_FLAGSEX_ALLOWEXCLUDEDDRVS`; the same flags found the test INFs in a folder
  (1 device matched). Unknown: read ACLs inside Windows.old for a standard user, and the recursion cost
  for ~1,000 packages (one large INF can cost 0.4 s, section 2.6).
- Packages from Windows.old must be treated as downloads: copy to the job folder, then the full 11.2
  pipeline (catalog chain, membership, D8, blocklists, oracle). They are "official" in origin but
  may be old vendor-signed packages that D8 rejects.

### 4.3 OEM factory folders [unverified]

- Folder names such as `C:\SWSetup` (HP) or `C:\Drivers` are vendor conventions not confirmed by a
  vendor document in this session; none existed here. `DevicePath`
  (`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion`) was `C:\WINDOWS\inf` (default).
- If supported, treat any such folder as untrusted input: same pipeline as 4.2, never run installers
  found there.

## 5. Sub-question 4: pre-screening old candidates

### 5.1 Architecture and package integrity [verified]

- INF level: section 2.6 steps 2-4 (Models decoration, exclusion, install-section resolution).
- PE level, for every `.sys`/`.dll` the INF copies (PE format page, ms.date 2026-09-10):
  `Machine` must be `IMAGE_FILE_MACHINE_AMD64` (0x8664), not `I386` (0x14c), `IA64` (0x200) or
  `ARM64` (0xaa64); optional-header magic `0x20b` (PE32+), not `0x10b`; kernel drivers have
  `Subsystem = IMAGE_SUBSYSTEM_NATIVE` (1).
- Signature: the catalog route (ARCHITECTURE 11.2 step 7-8) stays the trust anchor; embedded
  signatures in old binaries are not considered.

### 5.2 Removed or unsupported driver models [verified / partially_verified]

| Model | Status on Windows 10/11 | Static detection | Evidence |
|---|---|---|---|
| XDDM display (and VGA) | "XDDM and VGA drivers will not compile or run on Windows 8 and later versions"; without a WDDM 1.2+ driver Windows uses the Microsoft Basic Display Driver | Display-class package whose miniport imports `VideoPortInitialize` (Videoprt.sys; "Every video miniport driver must call VideoPortInitialize") and no WDDM entry (`DxgkInitialize`, Dxgkrnl, "Windows Vista (WDDM 1.0)") | XDDM overview (previous-versions, updated 2024-08-30); VideoPortInitialize (updated 2024-02-22); DxgkInitialize (updated 2025-01-15). Model status verified; import heuristic is inference |
| NDIS 5.x and earlier miniports | "deprecated in Microsoft Windows versions after Windows 7. No new NDIS 5.x drivers will be WHQL certified" | Imports `NdisMRegisterMiniport`, `NdisMInitializeWrapper`, `NdisMRegisterUnloadHandler` or `NdisTerminateWrapper` (all "eliminated" in NDIS 6.0); NDIS 6+ uses `NdisMRegisterMiniportDriver` ("Supported in NDIS 6.0 and later") | NDIS 6.20 Backward Compatibility (updated 2025-07-18); Updating the DriverEntry Routine for NDIS 6.0 (updated 2021-10-21). Whether a 5.x miniport still loads on 10/11: unverified |
| NDIS filter intermediate drivers | NCF_FILTER (0x400): "Filter Intermediate drivers are not supported in Windows 10 or later" | `Characteristics` value with bit 0x400 in the DDInstall section of a network INF | DDInstall Section in a Network INF File (updated 2025-07-18) |
| IrDA miniports; 802.11 drivers that emulate 802.3; NDIS WAN; ATM; Token Ring | "will not be supported in Microsoft Windows versions after Windows 7" | Class/INF keywords and NDIS 5 imports (above) | NDIS 6.20 Backward Compatibility |
| Win9x VxD packages | Not loadable on NT (no NT Models section on amd64 anyway) | Fails 2.6 step 2 | Inference; covered by the decoration rules |

### 5.3 HVCI / memory integrity [verified rules; static checker partially_verified]

- Requirements (Learn "Driver Compatibility with HVCI", HLK testref, ms.date 2023-03-23): no section
  that is both writable and executable; "Section Alignment must be a multiple of 0x1000"; NX pool
  (`NonPagedPoolNx`); no dynamic code; IAT must not be in an executable section ("IAT in Executable
  Section", typically from `/MERGE`); unsupported straddling relocations matter only on 1507-1607.
  "If using standard settings with the old versions of the WDK and Visual Studio, a known issue is that
  the INIT section is marked as RWX. In Windows 10, however, the W will automatically be stripped."
- Static checks the app can run on each kernel binary (PE flags from the PE format page):
  1. any section with `IMAGE_SCN_MEM_EXECUTE` (0x20000000) and `IMAGE_SCN_MEM_WRITE` (0x80000000),
     **except** a section named `INIT` (known, auto-fixed) -> `HvciIncompatible`;
  2. `SectionAlignment % 0x1000 != 0` -> `HvciIncompatible`;
  3. the IAT data directory (optional-header offset 208 in PE32+) inside an executable section ->
     `HvciIncompatible`.
  Runtime violations (executable pool, executable MDL mappings) cannot be detected statically; imports
  of `ExAllocatePool`/`ExAllocatePoolWithTag` only hint at risk (the Learn page lists 46 affected APIs).
- Microsoft's tools are not usable as a pre-screen: Driver Verifier flag 0x02000000 needs the driver
  loaded and admin rights; the HLK "HyperVisor Code Integrity Readiness Test" is a lab test. A static
  "hvciscan"/readiness tool was not found in the documents opened. [unverified]
- State detection, unelevated on 26200 (Learn "Enable memory integrity", ms.date 2026-10-21, says to
  query from an elevated session): `Get-CimInstance Win32_DeviceGuard -Namespace
  root\Microsoft\Windows\DeviceGuard` returned SecurityServicesConfigured {2},
  SecurityServicesRunning {2} (2 = memory integrity), VirtualizationBasedSecurityStatus 2,
  CodeIntegrityPolicyEnforcementStatus 2. Gate the HVCI check on "running" contains 2.
- Behaviour to explain to users: memory integrity is on by default for most new Windows 11 devices;
  "if an incompatibility exists for a boot-critical driver, memory integrity protection will be
  silently turned off if it had been auto-enabled". Installing an HVCI-incompatible old driver can
  therefore either fail to load or lower the PC's protection.

### 5.4 Microsoft vulnerable driver blocklist [verified page; format of in-box list unverified]

- Learn "Microsoft recommended driver block rules" (ms.date 2026-05-01, updated 2026-10-08):
  enabled by default "Since the Windows 11 2022 update"; also enforced when HVCI, Smart App Control or
  S mode is active; "updated quarterly" plus monthly Windows updates; the downloadable list "usually
  contains a more complete set of known vulnerable drivers than the version in the OS"; distributed as
  App Control policy XML and binaries via `https://aka.ms/VulnerableDriverBlockList` (an archive with
  audit and enforced versions); "isn't guaranteed to block every driver found to have
  vulnerabilities". Submissions/updates via the Microsoft Security Intelligence portal.
- Rule semantics (Learn "App Control policy rules and file rules", ms.date 2026-10-28): Hash rules use
  the Authenticode/PE image hash (SHA-1, SHA-256, and page hashes), which excludes the checksum and
  certificate table; FileName/FilePublisher rules use version resources; for Deny rules a
  `MaximumFileVersion` alone blocks "version greater than or equal", a `MinimumFileVersion` alone blocks
  "less than or equal", both together block the closed range.
- Local, unelevated: `HKLM\SYSTEM\CurrentControlSet\Control\CI\Config\VulnerableDriverBlocklistEnable`
  = 1; `C:\Windows\System32\CodeIntegrity\driversipolicy.p7b` (244,922 bytes, modified 2026-11-15)
  readable (DER `30 83 ...`, a PKCS#7 container); its binary policy format is undocumented, so do not
  parse it.
- Using it: fetch the XML from Microsoft (allow-listed Microsoft download host, archive handled by the
  existing extraction rules) at release time or on demand, and evaluate each candidate binary: Hash
  deny (Authenticode SHA-1/SHA-256), FileName/version-range deny, signer deny. Exact archive layout and
  licence were not read (no archive download in this session). [unverified]

### 5.5 LOLDrivers [verified, snapshot 2026-12-08]

- `https://www.loldrivers.io/api/drivers.csv` and `.../drivers.json`; repository
  github.com/magicsword-io/LOLDrivers, Apache-2.0 (GitHub API), pushed 2026-12-07.
- 719 entries: 594 "vulnerable driver", 125 "malicious". CSV columns include
  `KnownVulnerableSamples_{MD5,SHA1,SHA256}`, `..._Authentihash_{MD5,SHA1,SHA256}`, Publisher, Company,
  Date, `Verified`, `Tags`, `IndicatorSemantics`, `ResearchEvidence`. JSON samples add
  `ResearchEvidence` with Filename, Signature, MachineType, OriginalFilename, Imphash,
  RichPEHeaderHash, Sections.
- Coverage: 2,324 file SHA-256, 2,369 Authentihash SHA-256, 2,374 Authentihash SHA-1; 15 entries have
  no Authentihash SHA-256. Created per year: 2023: 417, 2024: 64, 2025: 30, 2026: 208.
- Its semantics field: "Exact file/Authenticode hashes only for blocking; Tags are hunting names.
  ResearchEvidence is context-only." Match on Authentihash SHA-256 (survives re-signing), then file
  SHA-256; never on names.
- Overlap with Microsoft's list is partial by design (Microsoft holds some blocks back for
  compatibility); treat a LOLDrivers "malicious" hit as a hard block and a "vulnerable" hit as a hard
  block for new installs plus a warning for an installed driver.

### 5.6 Cross-signed trust removal (2026) [verified]

- Windows IT Pro blog "Advancing Windows driver security: removing trust for the cross-signed driver
  program" (published 2026-03-26, updated 2026-10-22, version 3.0): applies to Windows 11 24H2, 25H2,
  26H1 and Windows Server 2025 starting with the April 2026 update; evaluation mode audits driver loads
  and enforces after 250 system hours and 3 restarts on Windows 11 (2 restarts on Server 2025) when no
  cross-signed driver would fail (the uptime rose from 100 to 250 hours with the June 2026 release);
  any failing audited driver resets the evaluation; Microsoft keeps an allow list of reputable,
  widely used cross-signed drivers; enterprises can allow internal drivers with an App Control policy
  signed by an authority in the Secure Boot PK/KEK.
- For the app: D8 already rejects cross-signed/vendor-only packages for installation. The new impact
  is on **installed** old drivers: flag installed kernel drivers whose catalog/signer is not WHQL on
  24H2+ as "may stop loading". How to read the evaluation state was not documented. [unverified]
- Learn "Driver Signing Policy" (ms.date 2024-08-19, updated 2025-07-18) still lists the cross-signed
  exceptions (upgrade from pre-1607, Secure Boot off, end-entity certificate before 2015-07-29) without
  the 2026 change: outdated for 24H2+.

### 5.7 Evidence that a driver was blocked (unelevated) [verified]

- `Microsoft-Windows-CodeIntegrity/Operational` was readable unelevated: 1,129 events (3099 x302,
  3116 x302, 3089 x144, 3033 x120, 3105 x95, 3084 x73, ...).
- Meanings (Learn "Understanding App Control event IDs", ms.date 2026-11-12): 3004 kernel driver with an
  invalid signature ("may not be WHQL-signed on a system where WHQL is required"); 3023 "driver file
  under validation didn't meet the requirements to pass the App Control policy"; 3033 file did not
  meet policy (revoked/expired-lifetime signature); 3076/3077 audit/enforced block; 3082 audit block of
  a non-WHQL driver; 3084/3085 WHQL enforcement on/off this boot; 3089 signature details correlated by
  ActivityID; 3111 "didn't meet the hypervisor-protected code integrity (HVCI) policy"; 3099 policy
  loaded.
- Use: when a device has a problem code after an install, correlate 3077/3023/3033/3111 events naming
  its `.sys` to say "blocked by Windows code integrity" instead of a generic failure.

### 5.8 Combined pre-screen order (cheap first)

| Step | When | Check | Result |
|---|---|---|---|
| P0 | before download | exact ID membership; architecture label | drop or `NeedsPackage` |
| P1 | after extraction | INF parse; Models decoration for real platform; exclusion; install-section resolution | `NotApplicable(reason)` |
| P2 | after extraction | Catalog chain/EKU (existing 11.2 steps 7-9) | `SignatureUntrusted` |
| P3 | after extraction | PE machine/magic/subsystem per binary | `NotApplicable(NoX64Binary)` |
| P4 | after extraction | LOLDrivers + Microsoft block rules (Authenticode SHA-1/SHA-256, file SHA-256, version ranges) | `Blocked(VulnerableDriver)` |
| P5 | after extraction | Driver-model checks (5.2) | `NotApplicable(DriverModelRemoved)` |
| P6 | if memory integrity running | HVCI static checks (5.3) | `Blocked(HvciIncompatible)` |
| P7 | last | Ranking oracle (10.3) | verdict |

## 6. Sub-question 5: why no driver was found (taxonomy)

| Code | Meaning | Evidence that identifies it | How the app detects it | Evidence status | User-facing outcome |
|---|---|---|---|---|---|
| R1 `InboxIsBest` | Device runs a Microsoft in-box driver matched by a class/compatible ID and no candidate outranks it | Installed INF not `oem*.inf`, DNF_INBOX_DRIVER, rank T>=2 on `USB\Class_*`, `PCI\CC_*`, `HDAUDIO\FUNC_01`; oracle gives no better node | enumeration + oracle | verified (rank semantics, local nodes) | "Uses the Windows driver; no vendor driver needed" (extends D17 beyond keyboards/mice) |
| R2 `NoX64Package` | Only x86 (or ia64/arm64) packages exist | Packages found by ID whose Models resolve only for x86 (2.6 step 3) or whose binaries are 0x14c | P1/P3 | verified (test cases A-C, Q, Y, ZB, ZC) | "Only 32-bit drivers exist; Windows 10/11 x64 cannot use them" |
| R3 `OsExcluded` | Package excludes this OS/build: empty 10.0 section, minimum build above current, server-only | 2.6 step 2 empty section or FALSE with a higher build | P1 | verified (N, O, L, M, S) | "The maker marked this driver as not for this Windows version" |
| R4 `DriverModelRemoved` | XDDM/VGA display, NDIS 5.x miniport, filter intermediate, IrDA, ATM/Token Ring, 802.3-emulating Wi-Fi, NDIS WAN | Imports and INF keywords (5.2) | P5 | verified (model status); partially (heuristics) | "This driver type no longer works on Windows 10/11"; for display: Basic Display Driver is the fallback |
| R5 `SignatureNotAccepted` | Only vendor-only/cross-signed, attestation (without policy) or unsigned packages | Catalog EKU/chain (11.2 step 7) | P2 | verified (D8) | "Only packages without Microsoft WHQL signing exist" |
| R6 `BlockedVulnerable` | Candidate (or installed driver) is on LOLDrivers or Microsoft's block rules | Authenticode/file hash, version range | P4 | verified (datasets) | Hard block with the list name and date |
| R7 `BlockedHvci` | Binary violates HVCI rules while memory integrity runs | PE section/alignment/IAT checks; events 3111 | P6 | verified rules; partial detection | "Would not load with Memory integrity on" (never suggest turning it off) |
| R8 `ManagedByPolicy` | Organization policy restricts driver installs (D9) or App Control blocks it | Policy registry values; events 3077 | existing D9 checks | verified (D9 design) | report-only |
| R9 `OemTargetedOnly` | Matches exist only as other OEMs' CHID-targeted Catalog entries | Catalog `Company` differs from system manufacturer; WUA does not offer it | source metadata | partially_verified (mscatalog_wua.md) | "Offered by Windows Update only for other makers' PCs" |
| R10 `VendorArchiveGone` | Maker or chip vendor removed downloads (EOL) | Official endpoint 404/410 or EOL page; vendor archive lists (chip_vendors.md, component_legacy.md Part B) | source adapters record HTTP status and EOL markers | partially_verified (per vendor) | "The maker no longer publishes a driver" + link to the official support page |
| R11 `NoOfficialSource` | Every enabled allow-listed source searched with the full ladder, nothing matched | Search log covers L1-L3 for every source | coverage record per device | verified (design) | "No official driver found. Unofficial download sites are not used." Never say "only mirrors have it": the app does not search them |
| R12 `PackageDefective` / `Unidentified` | Package declares x64 but its section is missing, or files missing; or the device has no usable ID (vendor 0000/FFFF, unknown in all databases) | 2.6 `lines == -1`; staging check; ID databases | P1; naming | verified (Y, ZB); naming partial | "Broken package" / "Unknown device: vendor not registered" |

Notes:
- R1 should be evaluated before any network search (no fan-out), like D17.
- R2/R3/R4 can only be concluded after at least one package was found; before that the app only knows
  R11. Record the evidence (package, source, decoration, binary) so the explanation is checkable.
- Problem codes still matter: a device that has a driver but problem code 10/43 is a hardware or
  firmware issue, not a "no driver" case (out of scope, BIOS/firmware flashing is a non-goal).

## 7. Comparison with other applications (matching and identification)

| Aspect | Windows PnP / Windows Update | SDIO 2.0.9 (open source; competitors_oss_vendor.notes.md) | Commercial updaters (competitors_commercial.md) | This design (with this report) |
|---|---|---|---|---|
| ID matching | Exact string, rank `0xSSGGTHHH` | Re-implemented: identifier score + signature guess from `CatalogFile` presence + feature score; own decoration table (`nt.5`..`nt.10.0...26300`); Windows 11 mapped to 10 | Undocumented (DriverMax: "hardware and compatible IDs, then date, declared OS and behaviour on other users' machines") | Windows' own oracle after download; exact-membership pre-filter before |
| Old OS sections | Applies forward unless excluded (2.4) | Accepts Windows 7-only sections on 10/11 with a lower score (161 vs 164) | not stated | Windows rules, with the reason shown |
| Version tie-break | Date, then version | Date only (`cmpversion` unused) | not stated | Windows rule (ranking.md) |
| Catalog OSAttr | Not an applicability gate (2.5) | Used as a preference (`altsectscore`) by raw byte search, no crypto check | n/a | Shown as information only |
| Signature | Catalog verification at staging | "TODO: check signature"; no WinVerifyTrust | WHQL claims (Driver Booster, Driver Easy on 10/11, Systweak); Auslogics accepts attestation | WHQL catalog chain + EKU (D8) |
| Blocklists / HVCI | Enforced at load | none | Avast labels "Vulnerable"; others not stated | P4-P6 before offering |
| Device naming | INF strings | INF strings from its index | databases (not documented) | Bus-reported description + pci.ids/usb.ids/pnp.ids |
| "Why nothing found" | none | none | none documented | R1-R12 |
| Speed | per-device store search median 23.9 ms (measured) | precomputed binary index (not measured) | Auslogics claims "837,000 matches per hour" (= 4.3 ms/match, vendor claim) | Oracle 2 ms (small INF) to 400 ms (5 MB INF) per call; pre-filter keeps calls to INFs that contain a device ID |

Performance plan (to be measured in Phase 3):
1. Index each downloaded/extracted INF once: all Models-line IDs (lower-cased) -> devices.
2. Call the oracle only for (device, INF) pairs with an exact ID hit; large INFs are parsed once per
   device that matches, not once per device.
3. Keep SetupAPI calls on one worker thread until thread-safety is tested.
4. The Driver Store search via published INFs is cheap (median 24 ms) and can run for every
   missing-driver device without network access.

## 8. Literature and standards consulted

Primary specifications and datasets carry this topic; peer-reviewed work on driver crash causes and
WER (Glerum et al. 2009, Chou et al. 2001, Nooks) is covered by the literature_review teammate
(`lit_notes.md`: WER catalogs "over 2,000,000 unique device PNP IDs" and tags dumps with out-of-date
drivers). No academic paper specific to driver *matching* was located in this session (search budget
exhausted), so none is cited. Sources opened, with dates, are listed in section 11.

## 9. Design implications (for ARCHITECTURE / CONTRACTS)

1. 10.2 item 2: do not exclude by OS label; exclude only by architecture metadata. Add the search
   ladder of 2.3 with exact-membership acceptance and record (T, index) for the estimate.
2. 10.2 item 5: compute estimates from the device's actual hardware/compatible lists (VEN&DEV is a
   compatible ID on Windows 11).
3. 11.2: add steps P1 (Models + exclusion + install-section resolution), P3 (PE checks), P4
   (blocklists), P5 (driver models), P6 (HVCI when memory integrity runs) before the oracle. New
   `ErrorCode`/`RiskFlag` values: `NoX64Package`, `OsExcluded`, `DriverModelRemoved`,
   `BlockedVulnerable`, `HvciIncompatible`, `PackageDefective`.
4. CONTRACTS: add `NoDriverReason` (R1-R12) with an evidence list, returned per device after a
   search; the "Unknown" badge becomes the exception.
5. Bundle pci.ids + usb.ids (BSD-3-Clause option) and pnp.ids with versions in the About page; no
   runtime lookups on DeviceHunt or other third-party sites (D14).
6. Bundle a dated LOLDrivers hash snapshot (Apache-2.0, keep NOTICE) and refresh it each release; add
   Microsoft's recommended block rules XML once its archive layout is confirmed.
7. Read `Win32_DeviceGuard`, `VulnerableDriverBlocklistEnable` and Code Integrity events unelevated to
   explain blocked drivers and to gate the HVCI check.
8. Add a "Drivers already on this PC" source: Driver Store search for missing-driver devices and
   Windows.old (only while it exists); same verification pipeline as downloads.
9. Flag installed non-WHQL kernel drivers on 24H2+ as at risk under the cross-signed policy.
10. Keep the `$Windows NT$`/`$Chicago$` INF check: Windows itself accepted `$Windows 95$`.
11. Policy question for the user: accept pre-Windows-10 WHQL catalogs (Windows 7/8.1 era) for old
    hardware? They are WHQL-signed and Windows ranks them as WHQL for every class here, but they were
    never tested on Windows 10/11. Recommendation: accept, with a "built for Windows 7/8.1" warning
    and only when no Windows 10+ package matches.

## 10. Risks and unknowns

- One machine, one build (26200), unsigned synthetic INFs; Windows 10 22H2 and Windows 11 24H2 were
  only emulated through `SP_ALTPLATFORM_INFO_V3`.
- NDIS 5.x miniport load behaviour on Windows 10/11 x64, and XDDM detection on real packages, are
  unverified heuristics.
- HVCI static checks miss runtime violations; a package that passes can still fail to load.
- Microsoft's blocklist XML archive layout and licence are unknown; the in-box binary list cannot be
  parsed.
- LOLDrivers contains drivers Microsoft deliberately does not block; hard-blocking them may hide the
  only driver for an old device (accepted trade-off, explain it).
- Cross-signed allow list contents and evaluation-state detection are unknown.
- UEFI registry terms were not readable (403); pnp.ids redistribution relies on hwdata's licence.
- usb.ids is reachable over HTTPS only via usb-ids.gowdy.us; www.linux-usb.org HTTPS failed.
- pnputil XML output is undocumented and may change.
- Windows.old ACLs and recursive-search cost are untested.
- SetupAPI thread-safety for parallel oracle calls is untested; one 5 MB INF costs up to 0.4 s.
- The Catalog's partial-ID search semantics are observed, not documented.

## 11. Sources (opened 2026-12-07/08 unless stated)

Microsoft Learn / Support / blogs:
- Combining Platform Extensions with Operating System Versions, ms.date 2022-06-15, updated 2025-03-25:
  https://learn.microsoft.com/en-us/windows-hardware/drivers/install/combining-platform-extensions-with-operating-system-versions
- Identifiers for PCI Devices, ms.date 2024-05-02, updated 2025-07-18:
  https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices
- Driver Store, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-store
- Computer Hardware ID (CHID), updated 2026-06-05: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/computer-hardware-ids
- Specifying Hardware IDs for a Computer, updated 2026-06-05: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/specifying-hardware-ids-for-a-computer
- Driver Signing Policy, ms.date 2024-08-19, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-
- Driver Compatibility with HVCI, ms.date 2023-03-23: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard
- Enable memory integrity, ms.date 2026-10-21, updated 2026-11-17: https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
- Microsoft recommended driver block rules, ms.date 2026-05-01, updated 2026-10-08: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules
- App Control policy rules and file rules, ms.date 2026-10-28: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/select-types-of-rules-to-create
- Understanding App Control event IDs, ms.date 2026-11-12: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations
- XDDM Overview (previous versions), updated 2024-08-30: https://learn.microsoft.com/en-us/previous-versions/windows/drivers/display/windows-2000-display-driver-model-design-guide (reached via https://learn.microsoft.com/en-us/windows-hardware/drivers/display/windows-2000-display-driver-model-design-guide)
- DxgkInitialize, updated 2025-01-15: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/dispmprt/nf-dispmprt-dxgkinitialize
- VideoPortInitialize, updated 2024-02-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/video/nf-video-videoportinitialize
- NDIS Versions Overview, updated 2025-11-07: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/overview-of-ndis-versions
- NDIS 6.20 Backward Compatibility, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/ndis-6-20-backward-compatibility
- NDIS 6.0 Backward Compatibility (previous versions), updated 2021-10-21: https://learn.microsoft.com/en-us/previous-versions/windows/hardware/network/ndis-6-0-backward-compatibility
- Updating the DriverEntry Routine for an NDIS 6.0 Miniport Driver, updated 2021-10-21: https://learn.microsoft.com/en-us/previous-versions/windows/hardware/network/updating-the-driverentry-routine-for-an-ndis-6-0-miniport-driver
- NdisMRegisterMiniportDriver, updated 2024-02-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ndis/nf-ndis-ndismregisterminiportdriver
- DDInstall Section in a Network INF File, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/ddinstall-section-in-a-network-inf-file
- PE Format, ms.date 2026-09-10: https://learn.microsoft.com/en-us/windows/win32/debug/pe-format
- Delete your previous version of Windows (Support, undated): https://support.microsoft.com/en-us/windows/delete-your-previous-version-of-windows-f8b26680-e083-c710-b757-7567d69dbb74
- Advancing Windows driver security: removing trust for the cross-signed driver program (published
  2026-03-26, updated 2026-10-22): https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818
- windows-sys DeviceAndDriverInstallation constants (SP_ALTPLATFORM_INFO_V3, DI_FLAGSEX_*, DNF_*):
  https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/sys/src/Windows/Win32/Devices/DeviceAndDriverInstallation/mod.rs

ID databases and datasets:
- PCI ID Repository, pci.ids v2026.12.08: https://pci-ids.ucw.cz/v2.2/pci.ids ; https://pci-ids.ucw.cz/
- Linux USB ID Repository, usb.ids v2026.11.25: http://www.linux-usb.org/usb-ids.html ; https://usb-ids.gowdy.us/usb.ids
- hwdata (pnp.ids, LICENSE, Makefile): https://raw.githubusercontent.com/vcrhonek/hwdata/master/pnp.ids
- UEFI PNP/ACPI ID lists (HTTP 403): https://uefi.org/PNP_ID_List ; https://uefi.org/ACPI_ID_List ; https://uefi.org/uefi-pnp-export
- fwupd HWIDs documentation (libfwupdplugin 2.1.2): https://fwupd.github.io/libfwupdplugin/hwids.html
- DeviceHunt: https://devicehunt.com/
- linux-hardware.org: https://linux-hardware.org/ ; GitHub API https://api.github.com/users/linuxhw/repos ; READMEs of linuxhw/IDs, linuxhw/Drivers, linuxhw/DevicePopulation
- LOLDrivers: https://www.loldrivers.io/api/drivers.csv ; https://www.loldrivers.io/api/drivers.json ; https://api.github.com/repos/magicsword-io/LOLDrivers

Local evidence (Windows 11 Pro 25H2 build 26200 x64, unelevated, 2026-12-08), kept in
`research2/mi_work/`: `deco/*.inf` (29 test INFs), `probe/MiDeco.cs`, `probe/MiStore.cs`,
`deco_results.txt`, `store_results.txt`, `scripts/osattr_scan.py`, `osattr_scan.json`.
