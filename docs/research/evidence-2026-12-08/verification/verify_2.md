# verify_2: adversarial fact-check of V-31, V-15, V-12, V-13, V-30, V-11

Date: 2026-12-10. Batch: `verify_2`. Checker stance: every claim treated as suspect; "confirmed" only
when a primary source I opened settles it; otherwise "unverifiable". Local observations are labelled
as such and are never counted as a primary source on their own.

## 0. Method and limits

- Web: Microsoft Learn (driver docs, Win32 API reference, DDI reference, previous-versions pages),
  Microsoft Support, the MicrosoftDocs and microsoft/Windows-driver-samples GitHub repositories
  (text, JSON and diff pages only), and one third-party GitHub project (labelled non-primary).
  No executables, archives, catalogs or driver packages were downloaded.
- Local, read-only, unelevated, on this PC. Note: the PC now reports **Windows 11, DisplayVersion 26H2,
  build 26300.10248** (`ndis.sys` 10.0.26100.9949, `dxgkrnl.sys` 10.0.26100.10248), not the build 26200
  recorded in matching_identification.md on 2026-12-08. No `C:\Windows.old` exists.
  - PE export/import tables of in-box binaries read with a byte-level parser (`verify2_work/pe_exports.ps1`,
    `pe_imports.ps1`); nothing was executed or loaded.
  - SetupAPI timing and consistency probes (`verify2_work/RecProbe.cs`, `ParProbe.cs`, `ParProbe2.cs`,
    `ZbScan.cs`, `ZbScanNames.cs`): driver-list builds and INF parsing only; nothing staged or installed.
    Outputs print class names, counts and timings only (no hardware or instance IDs).
- Limits: one PC, one build; Windows 10 22H2 and Windows 11 24H2 were not available; no Windows.old;
  no WDK, so InfVerif was not run.

## 1. Verdicts

| # | Claim (short) | Verdict | Confidence | Decisive evidence |
|---|---|---|---|---|
| V-31 | SetupAPI oracle calls are safe on several threads | unverifiable | medium | No Learn page states thread safety; only cross-thread cancel is documented. Local: 24 parallel passes, 0 mismatches |
| V-15 | On Windows 10 22H2, PCI `VEN&DEV&REV` and `VEN&DEV` are compatible IDs; `VEN&DEV`-only INFs rank as compatible-ID matches | confirmed | medium | Learn PCI page lists both as the first two compatible IDs and notes the Windows 10 move; DevCon example output (pre-Windows 10) shows the same layout; Identifier Score page gives 0x2000+position |
| V-12 | Undecorated, `NT`, `NT.6.1` Models sections ignored on x64 (22H2, 24H2, 25H2) "contrary to Learn" | corrected | high | Learn INF Manufacturer Section and "Creating INF Files for Multiple Platforms" document exactly this rule since Windows Server 2003 SP1; only the "Combining Platform Extensions" examples disagree |
| V-13 | Real signed ZB-type packages exist in meaningful numbers | unverifiable | medium | No prevalence data exists. InfVerif error 1261 targets this defect; local store scan: 0 of 58,184 model entries unresolved |
| V-30 | Windows.old driver store readable by a standard user; recursive search over ~1,000 packages affordable | corrected | medium | Readability untested (no Windows.old; Support says admin is needed for user folders in Windows.old). Local: recursive search over 1,113 packages costs 8.6-9.3 s warm, 27.4 s cold **per device** |
| V-11 | NDIS 5.x and XDDM cannot load on 10/11 x64; the import heuristics detect them reliably | corrected | high | Removal is documented, but `ndis.sys`/`videoprt.sys` still export the legacy entry points; `NdisMInitializeWrapper` is a macro for `NdisInitializeWrapper`; `DxgkInitialize` is never an import |

## 2. Per-claim findings

### V-31 SetupAPI thread safety — unverifiable (medium)

Claim: "The SetupAPI calls used by the ranking oracle are safe to run concurrently on several threads."

Searched: Learn "Guidelines for Using SetupAPI" (updated 2025-03-25), "Device Information Sets"
(updated 2025-07-18), `SetupDiBuildDriverInfoList` (updated 2024-02-22), `SetupOpenInfFileW` (updated
2024-11-20), `SetupDiCancelDriverInfoSearch` (updated 2024-02-22); two web searches (standard and
extended) for SetupAPI thread safety. **No page states that SetupAPI, an `HDEVINFO` or an `HINF` is
thread-safe or unsafe.** [verified absence in the pages opened]

The only threading statements:
- `SetupDiBuildDriverInfoList`: "Another thread can terminate the building of a driver list by a call to
  SetupDiCancelDriverInfoSearch."
- `SetupDiCancelDriverInfoSearch`: it "cancels a driver list search that is currently in progress in a
  different thread"; it is synchronous and returns when the search thread responds.

Local stress test (build 26300, unelevated, 195 present devices; one `HDEVINFO` per thread; results
compared field by field, rank/version/date/description, against a serial baseline):

| Probe | Passes | Errors | Mismatches vs serial | Wall time |
|---|---|---|---|---|
| Published-INF search (`DI_FLAGSEX_SEARCH_PUBLISHED_INFS`), 2/4/8 threads | 9 | 0 | 0 | serial 1,077 ms; parallel 368-1,261 ms (no consistent speed-up) |
| Oracle-style `DI_ENUMSINGLEINF` on each device's own INF (191 devices with nodes, 221 nodes), 2/4/8 threads | 15 | 0 | 0 | serial 633-922 ms; parallel 111-1,304 ms (5.7x in one run, none in another) |

Interpretation: consistent with, but not proof of, safety for separate device information sets. Rare
races cannot be excluded by 24 passes on one build. Shared-`HDEVINFO` use was not tested and is not
recommended.

Design effect: keep D37's single SetupAPI thread as the default (safe, and per-call costs are
milliseconds, so the loss is small). A small pool with one `HDEVINFO` per thread can be an opt-in
optimization after a longer soak on 22H2, 24H2 and 25H2. Use `SetupDiCancelDriverInfoSearch` from a
watchdog thread to enforce per-source budgets (documented cross-thread cancel).

### V-15 PCI compatible IDs on Windows 10 22H2 — confirmed (medium)

Claim: "On Windows 10 22H2, PCI VEN&DEV&REV and VEN&DEV are also compatible IDs (as on 26200), so
VEN&DEV-only INFs rank as compatible-ID matches."

- Learn "Identifiers for PCI Devices" (updated 2025-07-18): the **compatible-ID** list begins
  `PCI\VEN_v(4)&DEV_d(4)&REV_r(2)`, `PCI\VEN_v(4)&DEV_d(4)`, then `VEN&CC` forms, `VEN`, and class codes,
  including PCI Express-only `PCI\CC_c(2)s(2)p(2)&DT_d(4)` and `PCI\CC_c(2)s(2)&DT_d(4)`. Note on the
  page: "In Windows 10, some IDs that previously appeared in the Hardware IDs list now appear in the
  list of Compatible IDs." The same page's hardware-ID template still also lists the two IDs, so the
  page is internally inconsistent, not contradicted by the 26200 observation.
- Page history (GitHub API, MicrosoftDocs/windows-driver-docs): the note was added on 2018-12-19
  (commit efebac0c5e, "in win10 some hw ids now appear in compatible ids"); the diff adds only the note.
  The 2024-05-02 commit (7f2593de79) changed only the SUBSYS wording.
- Learn "DevCon Examples" (updated 2025-07-24) shows real `devcon hwids =net` output for a PCI NIC with
  a non-zero SUBSYS: hardware IDs `VEN&DEV&SUBSYS&REV`, `VEN&DEV&SUBSYS`, `VEN&DEV&CC_020000`,
  `VEN&DEV&CC_0200`; compatible IDs start with `VEN&DEV&REV`, `VEN&DEV`. The example device (3Com 3C920,
  WAN Miniport entries) dates the capture to the XP era, so the layout predates Windows 10.
- Learn "Identifier Score" (updated 2025-07-18): a match between a device compatible ID and an INF
  hardware ID is the third-best type, score 0x2000 plus the compatible ID's list position. `VEN&DEV`
  at compatible index 1 therefore scores 0x2001.
- Not available: a primary capture from a 22H2 machine. Learn's suggested command
  `pnputil /enum-devices /bus PCI /deviceids` cannot run on Windows 10: PnPUtil Command Syntax (updated
  2025-11-12) lists `/bus` and `/deviceids` as "available starting in Windows 11, version 21H2".

Design effect: estimate `VEN&DEV`-only INF matches as T=2 (0x2001) on Windows 10 and 11 alike; keep
using the device's real ID lists (ARCHITECTURE 10.2 item 5 fix stands). Reword C-5 from
"contradiction" to "Learn template inconsistency". V-15's VM check becomes a low-priority smoke test
and must read IDs with CfgMgr32/SetupAPI or Device Manager, not pnputil. Add `PCI\CC_*&DT_*` to the
query ladder's "never query" list.

### V-12 Architecture decoration on x64 — corrected (high)

Claim: "Undecorated, NT and NT.6.1 Models sections are ignored on x64 on Windows 10 22H2, Windows 11
24H2 and 25H2, as observed on build 26200, contrary to Learn."

- Learn "INF Manufacturer Section" (updated 2025-05-22): "Prior to Windows Server 2003 SP1, if
  Architecture is not specified, the associated INF Models section can be used with any hardware
  platform." and "Starting with Windows Server 2003 SP1, Architecture must be specified in INF Models
  sections names for non-x86 target operating system versions."
- Learn "Creating INF Files for Multiple Platforms and Operating Systems" (updated 2025-03-25): for
  `.nt` and for "(no platform extension)": "Starting with Windows Server 2003 SP1, the section contains
  instructions for installing ... on x86-based systems". Same page: on Server 2003 SP1 and later, INF
  files "must decorate entries in the INF Models section with .ntia64, .ntarm, .ntarm64 or .ntamd64".
- Learn "INF Validation Errors and Warnings" (updated 2025-10-23), warning 2010: an undecorated section
  "will be implicitly treated as the x86 architecture."
- The disagreeing text is only in "Combining Platform Extensions with Operating System Versions"
  (updated 2025-03-25): `nt.6.0` and `nt.10.0...14393` are selected "on any supported hardware
  platform", and step 2 falls back to a section with "no platform extension". Its sentence "for all
  versions of all operating systems" is about OS versions; the INF Manufacturer Section repeats it but
  adds the architecture rule.
- Local re-run on build 26300 (`deco_on_26300.txt`): A (undecorated), B (`NT`), Q (`NT.6.1`) still give no
  applicable amd64 Models section; case L (`NTamd64.10.0...26201`) now applies, as the documented
  BuildNumber-minimum rule predicts for 26300.

Corrected claim: On every Windows 10/11 x64 build, Models sections without an amd64 decoration
(undecorated, `NT`, `NT.6.1`) are not used. This is the documented Learn rule since Windows Server 2003
SP1 (INF Manufacturer Section; Creating INF Files for Multiple Platforms; InfVerif warning 2010), so it
is not "contrary to Learn". Only the examples on the "Combining Platform Extensions" page conflict with
it. Observed on 26200 and 26300; 22H2 and 24H2 were only emulated.

Design effect: D26 P1 can cite the normative pages and classify such packages as x86-only
(`NoX64Package`) with high confidence. C-4 becomes a Learn-internal inconsistency; fix the ranking.md
citation. V-12 drops to a low-priority smoke test.

### V-13 Prevalence of ZB-type defects — unverifiable (medium)

Claim: "Real signed packages with case-ZB defects (an amd64 Models section pointing to an install
section that resolves only for x86) exist in meaningful numbers."

- No primary source gives prevalence; the lab corpus does not exist yet.
- Learn "Creating INF Files for Multiple Platforms" (2025-03-25) documents the install-section lookup:
  `section.nt<architecture>`, then `section.nt`, then the undecorated section. A ZB package has none of
  these for amd64, so it cannot install on x64. [verified rule]
- InfVerif error 1261 (Learn, 2025-10-23): "Undefined device ... The device install section for the
  specified device could not be found." Errors are "must fix", and "You must fix all errors in order to
  pass driver tests in Hardware Dev Center." So packages that went through InfVerif should not carry
  ZB defects. InfVerif was not run here, and whether 1261 fires per architecture for case ZB is
  unverified. When Hardware Dev Center began requiring InfVerif was not established.
- Local scan of the live Driver Store (build 26300, `zbscan_store.txt`): 1,113 INFs, 996 with an
  applicable amd64 Models section, 58,184 model entries; **0 unresolved install sections, 0 declared
  but missing Models sections**. The scanner flags synthetic case ZB and case Y correctly. Caveat:
  staging requires the INF to be "syntactically correct" (Learn "Driver Store", 2025-07-18), which may
  filter such packages out, so the store is a biased sample.

Design effect: keep the P1 install-section check. It is cheap (the whole-store pass took 9.3 s for
1,113 INFs, about 8 ms per INF including resolution). Expect it to fire rarely on post-InfVerif
packages and mainly on pre-2015 or vendor-signed packages; measure on the Phase 4/5 legacy corpus.

### V-30 Windows.old readability and recursive-search cost — corrected (medium)

Claim: "The Windows.old driver store is readable by a standard user, and a recursive search over about
1,000 packages is affordable."

Readability (unverified):
- No Windows.old on this PC; no Microsoft document describes the ACLs of Windows.old system folders.
- Microsoft Support "Retrieve files from the Windows.old folder after a Windows upgrade" (Applies to
  Windows 11, Windows 10; undated): "An account with administrator privileges is required so user
  folders can be accessed in the Windows.old folder." If a non-administrator account is used, UAC
  prompts for an administrator's credentials. This covers user folders only.
- The live `DriverStore\FileRepository` grants `Everyone:(I)(OI)(CI)(RX)` (inherited from `DriverStore`).
  Whether a moved tree keeps that ACL inside Windows.old is unverified.

Cost (local measurement, build 26300; live FileRepository with 1,113 package folders as a proxy):

| Operation | Time |
|---|---|
| `SetupDiBuildDriverInfoList` + `DI_FLAGSEX_RECURSIVESEARCH` over FileRepository, Display device | 27,361 ms (first run), 8,589 ms (second) |
| Same, USB device | 9,321 ms, 8,776 ms |
| Published-INF search, same devices | 201 ms (Display), 7 ms (USB) |
| One pass over all 1,113 INFs: open, resolve Models and install sections (`ZbScan`) | 9,345 ms |

So a recursive search costs about 9 s warm and 27 s cold **per device** (slower on an HDD). It is
affordable for one or two devices on demand, not for a scan.

Retention facts:
- Microsoft Support "Delete your previous version of Windows" (undated): "Ten days after you upgrade
  to Windows, your previous version of Windows is automatically deleted from your PC."
- Learn "DISM Operating System uninstall Command-Line Options" (updated 2023-06-13): `/Set-OSUninstallWindow`
  sets the days; "If you specify a value less than two or greater than 60, the system uses the default
  value of 10." `/Remove-OSUninstall` removes the rollback ability.
- "The Reset this PC feature doesn't create a Windows.old folder"; a clean install from media formats
  the drive (Support, Retrieve files page).

Corrected claim: Whether a standard user can read `Windows.old\Windows\System32\DriverStore\FileRepository`
is unverified (Microsoft requires administrator rights for user folders in Windows.old). A per-device
recursive SetupAPI search over about 1,100 packages costs about 9 s warm and 27 s cold on this PC, so it
is affordable only for a few devices. Parse every INF once (about 9 s in total) into an ID index, then
rank only the matching INFs with `DI_ENUMSINGLEINF`. Windows.old lasts 10 days by default (2 to 60 days
when an administrator sets it), and is absent after Reset this PC or a clean install.

Design effect: D24 `SourceId::WindowsOld` should test for existence (not assume 10 days), build a
one-time ID index in the background (cancellable), and fall back gracefully if access is denied
(never elevate the scan just for this). It should feed D37's budget as a single ~9-27 s job, not a
per-device cost.

### V-11 NDIS 5.x and XDDM load behaviour and import heuristics — corrected (high)

Claim: "NDIS 5.x miniports and XDDM display drivers cannot load on Windows 10/11 x64, and the import
heuristics (NdisMRegisterMiniport or NdisMInitializeWrapper without NdisMRegisterMiniportDriver;
VideoPortInitialize without DxgkInitialize) detect them reliably."

Documented status [verified]:
- Learn "NDIS 6.30 Backward Compatibility" (updated 2025-07-18): "The following features have been
  removed from Windows 8 and later: NDIS 5.x and earlier, IrDA miniport drivers, NetDMA, Token Ring".
- Learn "NDIS 6.20 Backward Compatibility" (2025-07-18): NDIS 5.x drivers "are deprecated in Microsoft
  Windows versions after Windows 7. No new NDIS 5.x drivers will be WHQL certified."
- Learn "XDDM Overview" (previous versions, updated 2024-08-30): "XDDM and VGA drivers will not compile
  or run on Windows 8 and later versions." Learn "XDDM Drivers Not Supported for Windows 8" (2025-07-18):
  "will not install or run on Windows 8".

Load behaviour [contradicted between sources / unverified at run time]:
- Local: `ndis.sys` 10.0.26100.9949 still **exports** `NdisMRegisterMiniport`, `NdisInitializeWrapper`,
  `NdisTerminateWrapper`, `NdisMRegisterUnloadHandler`, `NdisIMRegisterLayeredMiniport`,
  `NdisMSetAttributesEx` and other NDIS 5 entry points; `videoprt.sys` 10.0.26100.1150 still exports
  `VideoPortInitialize`. Such binaries therefore resolve their imports; any failure happens later
  (registration), and that was not tested.
- Third party (non-primary): the PCnet project's PR #91 (merged 2026-11-24) states that NDIS "still
  loads NDIS 5.1 miniports through its compatibility layer" on Windows 11 25H2, but its evidence is an
  import/export comparison only (issue #82 contains no runtime result).

Heuristics [refuted as worded]:
- `NdisMInitializeWrapper`: the Learn page (updated 2024-02-22) shows the syntax `VOID NdisInitializeWrapper(`
  with macro-style parameters `_a`..`_d`, and `ndis.sys` exports `NdisInitializeWrapper` but no
  `NdisMInitializeWrapper`. The import name a binary carries is `NdisInitializeWrapper`; the heuristic's
  name never matches.
- NDIS 5.x intermediate drivers "must call NdisIMRegisterLayeredMiniport instead of
  NdisMRegisterMiniport" (Learn `NdisMRegisterMiniport`, previous versions, updated 2021-10-21), so they
  are missed.
- `DxgkInitialize`: the Learn page (2025-01-15) lists no library or DLL and says it loads Dxgkrnl.sys.
  `DxgkInitializeDisplayOnlyDriver` (2024-02-22) lists "Library: Displib.lib". Microsoft's KMDOD sample
  project links only `displib.lib` and `ntoskrnl.lib`. Locally, `dxgkrnl.sys` (338 exports),
  `ntoskrnl.exe`, `watchdog.sys` and `dxgmms2.sys` export no `DxgkInitialize`, and the in-box WDDM
  `BasicDisplay.sys` imports only from ntoskrnl, HAL, an API set and watchdog. It has no `Dxgk*Initialize*`
  import, but does import `ZwLoadDriver`, `IoGetDeviceObjectPointer` and `IoBuildDeviceIoControlRequest`.
  "Without DxgkInitialize" is therefore always true in an import table, and the rule reduces to
  "imports VideoPortInitialize".
- Reliability (false-positive and false-negative rates) is unmeasured.

Corrected claim: Microsoft documents NDIS 5.x and earlier as removed from Windows 8 and later, and
XDDM/VGA drivers as unable to run on Windows 8 and later. Current `ndis.sys` and `videoprt.sys` still
export the legacy entry points, so these drivers are not blocked at image load, and whether NDIS 5.x
miniports fail at registration on 10/11 is unverified. The heuristics as worded are unreliable. Test
`NdisMRegisterMiniport`, `NdisInitializeWrapper` and `NdisIMRegisterLayeredMiniport` (not
`NdisMInitializeWrapper`) without `NdisMRegisterMiniportDriver`. For display, test a `VideoPortInitialize`
import from `VIDEOPRT.SYS`; `DxgkInitialize` is statically linked (Displib) and never appears as an
import.

Design effect: fix the P5 rule names before implementation. Keep P5 worded "probably will not work"
and log the matched imports. Treat NDIS 5.x as "not supported by Microsoft since Windows 8" (a
documented reason) and block by default, but do not claim "cannot load". The T1 bench (V-11) stays
high priority, and should add NDIS 5 IM and dual-registration binaries to its cases.

## 3. New findings (verified unless stated)

1. **InfVerif warning 2010** (Learn, 2025-10-23): an undecorated section "will be implicitly treated as
   the x86 architecture". This is a third normative statement of the x64 decoration rule.
2. **InfVerif error 1261** targets ZB-type defects ("device install section ... could not be found");
   HDC requires all InfVerif errors fixed.
3. **pnputil limits on Windows 10**: `/enum-devices /deviceids` and `/bus` need Windows 11 21H2;
   `/enum-devices` needs Windows 10 1903; `/drivers` needs 2004. `/format <txt|xml|csv>` is documented
   only for `/enum-containers` (Windows 11 23H2), so matching_identification 4.1's caution about
   `/enum-drivers /format xml` stands (PnPUtil Command Syntax, 2025-11-12).
4. **Windows.old window is configurable**: 2 to 60 days, default 10 (`DISM /Set-OSUninstallWindow`,
   Learn 2023-06-13). It can be removed early (`/Remove-OSUninstall`, Disk Cleanup), and it is not
   created by Reset this PC or a clean install (Support).
5. **Documented cross-thread cancel**: `SetupDiCancelDriverInfoSearch` cancels an in-progress driver-list
   build from another thread (Learn, 2024-02-22). Use it for budgets.
6. **Cost asymmetry** (local, 26300): a recursive folder search costs about 9 s warm and 27 s cold per
   device, against a one-time INF index pass of about 9 s for 1,113 INFs. The published-INF search
   costs 7-201 ms.
7. **Legacy NDIS 5 and videoport exports are still present** in the 26100-branch `ndis.sys` and
   `videoprt.sys` (local). `NdisMInitializeWrapper` is not exported (macro).
8. **WDDM drivers do not import `DxgkInitialize*`** (local: in-box BasicDisplay.sys; Learn Displib.lib;
   KMDOD sample).
9. **PCI Express compatible IDs** include `PCI\CC_ccsspp&DT_d(4)` and `PCI\CC_ccss&DT_d(4)` (Learn PCI
   page). They are absent from matching_identification 2.1's observed list and should join the "never
   query" class-only IDs.
10. **Learn-internal conflict on WDDM level** [contradicted between Learn pages]:
    - The XDDM Overview (2024-08-30) says that without a driver "certified to support WDDM 1.2 or later"
      Windows 8 defaults to Microsoft Basic Display.
    - The "XDDM Drivers Not Supported" upgrade table (2025-07-18) keeps a "Win7 OTB Driver" (WDDM 1.1)
      on upgrade.
    - This bears on the open question of whether WDDM 1.0/1.1 Windows 7-era packages work on 10/11
      (microsoft_legacy C4).
11. **This PC's build changed**: it reports 26H2, build 26300.10248, so all "26200" local results in
    research2 were taken on the earlier build. The re-run here reproduced the decoration results, with
    case L now applying, as the BuildNumber rule predicts.

## 4. Sources (opened 2026-12-10)

Microsoft Learn / Support:
- Guidelines for Using SetupAPI, updated 2025-03-25: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/guidelines-for-using-setupapi
- Device Information Sets, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/device-information-sets
- SetupDiBuildDriverInfoList, updated 2024-02-22: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdibuilddriverinfolist
- SetupDiCancelDriverInfoSearch, updated 2024-02-22: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdicanceldriverinfosearch
- SetupOpenInfFileW, updated 2024-11-20: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupopeninffilew
- Identifiers for PCI Devices, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices
- Page history: https://api.github.com/repos/MicrosoftDocs/windows-driver-docs/commits?path=windows-driver-docs-pr/install/identifiers-for-pci-devices.md ; https://github.com/MicrosoftDocs/windows-driver-docs/commit/efebac0c5e.diff (2018-12-19) ; https://github.com/MicrosoftDocs/windows-driver-docs/commit/7f2593de79.diff (2024-05-02)
- Identifier Score, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifier-score--windows-vista-and-later-
- Device Console (DevCon.exe) Examples, updated 2025-07-24: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devcon-examples
- PnPUtil Command Syntax, updated 2025-11-12: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax
- PnPUtil Command Examples, updated 2025-11-13: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-examples
- INF Manufacturer Section, updated 2025-05-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section
- Creating INF Files for Multiple Platforms and Operating Systems, updated 2025-03-25: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/creating-inf-files-for-multiple-platforms-and-operating-systems
- Combining Platform Extensions with Operating System Versions, updated 2025-03-25: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/combining-platform-extensions-with-operating-system-versions
- INF Validation Errors and Warnings, updated 2025-10-23: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/inf-validation-errors-and-warnings
- Driver Store, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-store
- DISM Operating System uninstall Command-Line Options, updated 2023-06-13: https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/dism-uninstallos-command-line-options?view=windows-11
- Delete your previous version of Windows (Support, undated): https://support.microsoft.com/en-us/windows/delete-your-previous-version-of-windows-f8b26680-e083-c710-b757-7567d69dbb74
- Retrieve files from the Windows.old folder after a Windows upgrade (Support, Applies to Windows 11, Windows 10; undated): https://support.microsoft.com/en-us/windows/f668ada4-701b-204a-73c3-952bc5ceb1c8
- NDIS 6.30 Backward Compatibility, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/ndis-6-30-backward-compatibility
- NDIS 6.20 Backward Compatibility, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/ndis-6-20-backward-compatibility
- NdisMInitializeWrapper, updated 2024-02-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ndis/nf-ndis-ndisminitializewrapper
- NdisMRegisterMiniport (previous versions), updated 2021-10-21: https://learn.microsoft.com/en-us/previous-versions/windows/hardware/network/ff553602(v=vs.85) (opened through the zh-cn URL, which serves the English page with this canonical URL)
- XDDM Drivers Not Supported for Windows 8, updated 2025-07-18: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/xddm-drivers--not-supported-for-windows-8-
- XDDM Overview (previous versions), updated 2024-08-30: https://learn.microsoft.com/en-us/previous-versions/windows/drivers/display/windows-2000-display-driver-model-design-guide
- DxgkInitialize, updated 2025-01-15: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/dispmprt/nf-dispmprt-dxgkinitialize
- DxgkInitializeDisplayOnlyDriver, updated 2024-02-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/dispmprt/nf-dispmprt-dxgkinitializedisplayonlydriver
- VideoPortInitialize, updated 2024-02-22: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/video/nf-video-videoportinitialize

Official repository:
- microsoft/Windows-driver-samples, KMDOD sample project (main branch, read 2026-12-10): https://raw.githubusercontent.com/microsoft/Windows-driver-samples/main/video/KMDOD/Sample/SampleDisplay.vcxproj ; listing https://api.github.com/repos/microsoft/Windows-driver-samples/contents/video/KMDOD/Sample

Third party (non-primary, recorded for the contradiction only):
- Zero3K/PCnet PR #91 (opened and merged 2026-11-24): https://github.com/Zero3K/PCnet/pull/91 ; issue #82 (2026-11-22..24): https://github.com/Zero3K/PCnet/issues/82

Local evidence (`research2/verify2_work/`): `pe_exports.ps1`, `pe_imports.ps1`, `ndis_exports.txt`,
`videoprt_exports.txt`, `dxgkrnl_exports.txt`, `watchdog_exports.txt`, `basicdisplay_imports.txt`,
`RecProbe.cs` + `recprobe_run1.txt`, `ParProbe.cs` + `parprobe_run1.txt`, `ParProbe2.cs` +
`parprobe2_run1.txt`, `parprobe2_run2.txt`, `ZbScan.cs` + `zbscan_store.txt`, `ZbScanNames.cs` +
`deco_on_26300.txt`.
