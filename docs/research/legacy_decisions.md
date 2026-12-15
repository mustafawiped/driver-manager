# legacy_decisions: Proposed decisions D22-D44 for older hardware — approved 2026-12-10

Status: approved. On 2026-12-10 the user accepted every recommendation in this
file, including the answers recommended in "Questions for the user" and the
changes to D1-D21 listed in "How these relate to D1-D21". Where a
recommendation depends on a later test (D32 lab test, D25 licence review), that
condition stays.

Inputs: the critic's synthesis (synthesis.json, decisions D22-D44), corrected
by the fact-check of 2026-12-10 (verification.json and
evidence-2026-12-08/verification/verify_1.md to verify_6.md), and checked
against ARCHITECTURE.md section 1 (D1-D21, approved 2026-12-08) and SPEC.md.
Claims to verify are named V-n (critic_synthesis.md section 7); many of them
end in a lab test. Their verification status is one of: confirmed,
corrected (the claim was reworded; the corrected wording is used here),
unverifiable (no primary source settles it; a lab test or a later date must).

Evidence short names (as in critic_synthesis.md): LIT literature_review.md,
MSL microsoft_legacy.md, OEM oem_legacy.md, CMP component_legacy.md,
CC competitors_commercial.md, OSS competitors_oss_vendor.md,
MI matching_identification.md, BEN benchmark_methodology.md, all in
docs/research/evidence-2026-12-08/. "Synthesis I-n, C-n" are insights and
contradictions in critic_synthesis.md sections 2 and 3.

Fact-check totals for the 33 high- and medium-priority claims: 2 confirmed,
15 corrected, 16 unverifiable, 0 refuted. The seven low-priority claims
(V-32, V-34 to V-37, V-39, V-40) were not checked; they stay [unverified].

## Summary

| ID | Title | Recommendation (at most 12 words) | Phase |
| --- | --- | --- | --- |
| D22 | Catalog search across Windows generations | Query planner: ID ladder, partition every capped list, details gate, no name search | 3, 5 |
| D23 | Packages built for older Windows | Flagged, per-device opt-in only; never batch; never pre-Vista | 3, 4 |
| D24 | Official sources already on the PC | Driver Store and Windows.old; user folders opt-in; D8 checks still apply | 3, 4, 5 |
| D25 | Offline device naming | Bundle pci.ids and usb.ids for display only, after licence review | 2, 5 |
| D26 | Applicability and package pre-screens | Pre-screens in app and helper; co-installers always need consent | 3, 4 |
| D27 | Vulnerable-driver screen | Hard block on Microsoft rules and LOLDrivers; Microsoft list not bundled yet | 4, 5 |
| D28 | Memory integrity (HVCI) screen | Block when running; warn when off or unknown; never toggle it | 2, 4 |
| D29 | Risks of drivers already installed | Read-only flags; 2026 driver policy warnings on Windows 11 24H2+ only | 2, 3, 4 |
| D30 | Explaining why no driver exists | Per-device NoDriverReason R1-R12 with evidence and coverage record | 3, 4, 5 |
| D31 | Inbox and class drivers | Three inbox kinds with own wording and search policy; extends D17 | 2, 3 |
| D32 | Trust in Windows 7/8-era WHQL catalogs | Pin expired Microsoft roots; fail-closed revocation; lab test decides first | 4 |
| D33 | D8 review | Keep D8 unchanged; revisit only with benchmark data | 4, 5 |
| D34 | Windows Update optional drivers and expiry | Include optional WUA offers; treat disappearance as possible withdrawal | 3 |
| D35 | OEM sources for old models | Legacy-aware Lenovo, Dell, HP adapters; no scraping; yield unknown | 5 |
| D36 | Chip-vendor legacy rules and plain-HTTP links | Rewrite to HTTPS before connecting; prefer Catalog INF for NVIDIA | 3, 5 |
| D37 | Scan performance | Per-device streaming, budgets, priorities, cache; Catalog concurrency 1 | 3 |
| D38 | Offline transfer | Not in v1; never cache-only revocation | 5 or later |
| D39 | Signed data bundle and freshness | One signed bundle per release; warn on newer upstream data | 3, 4, 5 |
| D40 | Honest UX and minimal attack surface | No inflated claims; no listeners; CI test for listeners | 2-5 |
| D41 | Printers and scanners | Respect protected print mode and Windows Ready Print; queue IDs | 3, 5 |
| D42 | Health check after install | Problem code plus CodeIntegrity events, after install and restart | 4 |
| D43 | Benchmark harness and targets | Windows' own ranking as ground truth; per-age-stratum coverage targets | 3, 4, 5 |
| D44 | Host-OS scope and test matrix | Windows 10 22H2 and serviced Windows 11 (25H2, 26H2) first-class | 2-5 |
| D45 | Assistant (Claude API) | Opt-in, read-only tools, suggestions open the normal plan; key in Credential Manager | 6 |

## How these relate to D1-D21

Each item below changes, narrows or extends a decision the user approved on
2026-12-08. Each needs the user's explicit approval. Approving a D22-D44
proposal does not by itself approve the change to the older decision.

- **D17, changed by D31.** D31 generalizes the "no driver needed" idea from
  keyboards and mice to three inbox kinds (generic class driver,
  device-specific inbox driver, Basic Display). D17 stays as the rule for
  keyboards and mice. ARCHITECTURE 8.2 `driver.inbox` splits into three
  fields. See also "Already decided in Phase 2".
- **D8, reviewed by D33 and touched by D32.** D33 keeps D8 unchanged
  (vendor-only always rejected; attestation only by machine policy). D32 does
  not change D8's policy, but it widens the set of trusted roots behind
  11.2 step 7: it adds two expired Microsoft roots by thumbprint. That is a
  wider trust anchor and needs approval on its own.
- **D20, extended by D32 and D35.** The WHQL catalog stays the required trust
  anchor. D32 adds expired Microsoft roots to the pin set. D35 turns each
  OEM container signer pin into a per-vendor list with historical names.
- **D3, changed by D36.** NVIDIA stays fragile and off by default. D36 adds a
  `dch=0` retry for legacy GPUs and prefers the Catalog's WHQL INF package of
  the same branch over the NVIDIA EXE. It also rewrites NVIDIA `http://` links
  to `https://` before connecting.
- **D5, narrowed by D36 and extended by D26.** D36 makes the `VendorInstaller`
  deviation unnecessary for legacy NVIDIA GPUs that have a Catalog INF
  package. D26 P1c sets `RiskFlag::RunsVendorCode` for INF packages that
  register non-Microsoft co-installers or class installers. Today that flag
  covers only vendor EXEs (D5).
- **D16, extended by D26 and D27.** D16 keeps software components and
  extension INFs out of updates. Pre-Windows 10 packages have neither; they
  install vendor software through co-installers and class installers instead.
  D26 P1c treats those as vendor code (consent, never batch). D27 adds: never
  install kernel services that are not bound to the target device's IDs
  (service-only or root-enumerated INFs, bundled utility drivers).
- **D1, narrowed by D26 and D41.** The oracle stays the final ranking step.
  D26 adds pre-screens before it (P0-P6), because the oracle accepted an INF
  that cannot install on x64 (MI case ZB). D41: Windows Ready Print ranking
  applies at new printer installs and the oracle may not show it (V-29,
  corrected), so for IPP-capable printers on Windows 11 24H2+ the oracle's
  answer is not the whole story.
- **ARCHITECTURE 10.2 item 2 (part of the D1 design), replaced by D22.**
  Pre-download exclusion by OS range is dropped. Only architecture and the
  never-offered label classes exclude before download; the INF decides OS
  applicability after download (D26 P1).
- **D2, extended by D22 and D34.** D22 replaces the Catalog search plan in
  9.2. D34 adds optional (BrowseOnly) WUA offers. D2's structure (WUA primary,
  fragile Catalog adapter on by default) is unchanged.
- **D4, extended by D35.** The Lenovo fragile adapter gains Win8 and Win7
  catalogs. The link-out list grows (Panasonic, Samsung, Sony, Dynabook,
  Fujitsu, Gigabyte, ASRock, Medion). D35 also proposes allow-listing
  `dl.dell.com`, which 9.10 excludes today (see D35).
- **D6, narrowed by D23.** For a package flagged `BuiltForOlderWindows`, the
  "continue without a new restore point" consent must name the legacy risk.
- **D9, extended by D30.** R8 `ManagedByPolicy` explains D9's report-only mode
  per device. D9 itself is unchanged.
- **D12, kept by D34.** D34 never changes Windows Update policy.
- **D14, extended by D22, D25, D27 and D38.** D22 sends more Catalog queries (more
  hardware IDs to Microsoft; the D14 Catalog notice already covers this).
  D25 forbids runtime lookups on third-party sites. D38's manifest, if ever
  built, is shown before export. D27's fetch of Microsoft's block rules sends
  no device data, but it is a new network call, so the 9.11 notice should
  list it.
- **D21, extended by D23, D26, D27 and D28.** The helper re-runs the new
  screens on its staged copy, and its dialog shows the new risk flags.
- **The allow-list (ARCHITECTURE 9.10, SPEC "Keep an allow-list in config").**
  D27 may add `download.microsoft.com` (Microsoft block rules), and D35 may
  add `dl.dell.com`. Both are official vendor hosts, but each is a change to
  the approved allow-list. Each new D35 link-out OEM also needs a link-out
  row; those hosts are not in the evidence and must be checked in Phase 5.
- **Not changed:** D7, D10, D11 (D39 relies on the signed MSI), D13, D15,
  D18 and D19. No proposal touches them.

Where a synthesis recommendation conflicted with the user's security rules, a
non-goal or a fact-check result, this file changes it:

- D27: the synthesis bundled Microsoft's block rules. Microsoft publishes no
  redistribution grant (V-6), so this file has the app fetch them from an
  official Microsoft host over HTTPS instead.
- D32 option (c) and D38 option (c) would accept packages whose revocation
  status is unknown. That weakens the fail-closed rule behind "reject
  untrusted packages". Neither is recommended.
- D33 options (b), (c) and (d) would weaken D8. None is recommended.
- D36: the synthesis allowed an `http://` request before the HTTPS check.
  This file requires rewriting to HTTPS before connecting (V-28), so the app
  never makes a plaintext request ("HTTPS only").
- D25 and D27 use non-vendor hosts (`pci-ids.ucw.cz`, `usb-ids.gowdy.us`,
  `raw.githubusercontent.com` for pnp.ids if it is used, LOLDrivers) only at
  build time, only for display names or for blocking,
  never as driver sources. The user should confirm that this reading of
  "official vendor domains only" is acceptable.
- D24 user-chosen folders are a source of unknown origin. They stay within
  the rules only because the same WHQL catalog check applies.
- D35 keeps BIOS and firmware packages out (non-goal).

## Already decided in Phase 2

On 2026-12-10 the Phase 2 status rule was extended (ARCHITECTURE 8.3):
`NoDriverNeeded` now also covers devices that run without a driver: no
driver, the raw-mode capability `CM_DEVCAP_RAWDEVICEOK` set in
`DEVPKEY_Device_Capabilities`, and no problem code. Windows starts a device
without a function driver only when its bus driver allows raw mode. The
capability is read, not inferred. The test PC has three such devices (two
Bluetooth services and an Intel tile device).

This overlaps D31. D31 adds three more answers for working devices (generic
class driver, device-specific inbox driver, Basic Display). The Phase 2 rule
is already in ARCHITECTURE 8.3 and in the built Phase 2; D31 does not reopen
it. D31 must keep it: a raw-mode device with no driver
stays `NoDriverNeeded` and is not searched, unless it later gets a problem
code.

## D22. Catalog search across Windows generations [approved]

Question: How should the app search the Catalog so that it reaches Windows
7/8.1-era packages for old devices without offering wrong-OEM or wrong-device
packages?

Options:
(a) Keep ARCHITECTURE 9.2: most specific ID first, page up to the 1000-row cap, exclude by OS range (10.2 item 2). Simple, but misses rows outside the cap.
(b) A query planner: ID ladder, quoted OS-label partitions for capped lists, a details-page gate and a label classifier. More requests and more code; reaches more.
(c) Add search by device name as a fallback. Reaches more, but offers packages for other devices.

Recommendation: (b), never (c).
- Inputs are the device's real hardware and compatible ID lists (8.2).
- Ladder: L1 the most specific hardware ID; L2 the same without `REV`; L3 PCI
  `VEN&DEV`, USB `VID&PID` or `HDAUDIO\FUNC_01&VEN&DEV`. Never query
  class-only or vendor-only IDs (`PCI\CC_*` including `PCI\CC_*&DT_*`,
  `USB\Class_*`, `PCI\VEN_x`). Printers use the print queue's
  `USBPRINT\`/`WSDPRINT\` IDs (D41). No name search.
- Stop at the first level that yields a candidate passing the details gate
  with a current (Windows 10/11) label. Go deeper only when nothing passed,
  when only legacy-labelled candidates passed, or when the device has no
  driver, a problem code, a generic class driver or Basic Display.
- Changed after the fact-check (V-3, corrected): a capped list ("of 1000") is
  not the newest 1000 rows. It reached back to 2002 while it left out rows
  from 2003 to 2009, and 11 of 25 rows on one last page changed in two days.
  So partition every capped query with quoted OS labels ("Windows 11",
  "Windows 10", "Windows 8.1", "Windows 8", "Windows 7", "Vista"), whatever
  the device's age. Never page through a capped list. Mark coverage as
  partial while any partition is still capped.
- Deduplicate by update GUID, then by title and size. Split the Products cell
  only after normalising whitespace, on a comma followed by exactly one space.
- Label classifier: `current`, `smode` (collapsed into its twin), `legacy81`,
  `legacy7`, `pre-vista`, `excluded`. The last two are never offered. Changed
  after the fact-check (V-19, unverifiable): the meaning of the labels is not
  documented. Keep the label mapping as data, not code. Map both 8.1 labels
  to `legacy81`. Treat "... Dynamic update" products as upgrade-time
  publications and never offer them. Ignore a "... for testing" product, but
  keep a package that also carries a normal product. Labels never decide OS
  applicability; the INF does (D26 P1).
- Details gate before any download: Architecture AMD64; one of the device's
  IDs equal, as a whole case-insensitive string, to an entry of the details
  page's hardware ID list (record which ID, its type and index for the rank
  estimate); languages "all" or matching; record Company, Version and date.
  A Company that is neither the system maker nor the chip vendor sets
  `NotOfferedByWindowsUpdate` and feeds R9 [unverified: V-40 was not checked;
  Company can also be a board partner].
- Before download, exclude only by architecture and by the two never-offered
  label classes. This replaces 10.2 item 2.
- Politeness, changed after the fact-check (V-21, unverifiable): the Catalog
  publishes no rate or concurrency terms. Default to 1 concurrent request;
  2 is an opt-in. Use jittered pacing. Back off on 408, 429, 5xx and
  8DDD0010, and honour Retry-After if it appears. Fetch details only for rows
  that pass the label filter. Treat empty or short pages during incidents as
  "unknown", not "no driver" (MC1444442, mirror only).
- Cache parsed results, not HTML: searches 24 h, empty results 24 h to
  7 days, details by update ID 7 days, inside the 500 MiB cap (18). Never
  install from a cached candidate; re-query at plan time (V-5).
- A weekly fixture canary stores and compares the GUID sets of the first and
  last pages and checks the sort order, not only counts and dates (V-3). If
  the behaviour changes, partitions turn off and coverage is reported as
  partial.

Security impact: No new hosts and no new trust. Only Microsoft metadata on
allow-listed hosts is read before the gate, so fewer wrong packages are ever
downloaded or parsed. More requests carry hardware IDs to Microsoft; the D14
Catalog notice already covers this. The adapter stays `FragileSource`.
Dropping name search removes a class of wrong-device offers.

Effect on older hardware: The main lawful coverage gain. It reaches Windows
7/8.1-era WHQL packages that a capped list hides, turns wrong-OEM traps (E6)
into "no offer", and finds printer packages by the right IDs. Measured per
age stratum by D43. Whether legacy packages are installable depends on D32.

Changes: Phase 3 (planner, gate, classifier, cache, contracts); Phase 5
(printer queue IDs, canary in CI). ARCHITECTURE 9.2, 10.2 (item 2 replaced),
17, 18. CONTRACTS: coverage fields in `SourceReport` (ID levels, partitions,
capped flags, timestamps, result counts). New settings: Catalog concurrency
(1 default, 2 opt-in); "search deeper" per device. Data files: label map in
the data bundle (D39); canary fixtures.

Depends on: D26 (OS applicability from the INF), D32 (legacy trust), D37
(budgets), D39 (label map), D41 (printer IDs), D43 (measurement). Lab tests:
V-3 corrected (behaviour re-observed; window and stability refuted), V-19
unverifiable, V-21 unverifiable, V-5 unverifiable, V-15 confirmed (VEN&DEV is
also a compatible ID on Windows 10 and 11), V-40 not checked.

Evidence: MSL 10.2, 10.3 and S6; Synthesis I-1, I-2, I-3, C-5, C-21; BEN
8.4, 8.6. Fact-check: verify_4 V-3 (corrected), verify_4 V-19
(unverifiable), verify_1 V-21 (unverifiable), verify_4 V-5 (unverifiable),
verify_2 V-15 (confirmed).

## D23. Packages built for older Windows (7, 8, 8.1, Vista) [approved]

Question: May the app offer a Microsoft-signed package that was built for
Windows 7, 8 or 8.1 when no Windows 10/11 package exists for the device? If
so, under what conditions?

Options:
(a) Never offer pre-Windows 10 packages. Safest, but some devices then have no Microsoft-signed route at all.
(b) Offer them like any other candidate. Most coverage, but users get untested packages in batch updates.
(c) Offer them only as flagged, per-device opt-in candidates. Coverage for the cases that need it; one more click per device.

Recommendation: (c).
- One new flag, `RiskFlag::BuiltForOlderWindows`. Set it when the Catalog
  label class is `legacy81` or `legacy7`, when an OEM catalog OS key is Win8
  or Win7, or when the INF has no `NTamd64.10.0*` section and its catalog's
  OSAttr has no `2:10.0` entry. These are labels, not applicability gates.
- Never preselected and never part of "Install selected" batches. Shown only
  after a per-device opt-in, with the release date, the inbox alternative and
  the text "Made for Windows 7/8.1, signed by Microsoft. Windows Update does
  not offer it for this Windows version."
- Offered only when no unflagged candidate for the same device passes all
  checks. Otherwise it appears only in the all-candidates view. Windows' rank
  still decides, and the SPEC rule "Never offer a 'newer' driver that ranks
  lower than the installed one" holds.
- Mandatory for every such install: all D26-D28 screens, D32 trust, a dry run,
  D6's restore point (or its consent text naming the legacy risk), and D42's
  health check with a rollback offer.
- Changed after the fact-check (V-7, unverifiable): no source shows that WDDM
  1.0-1.2 display drivers work on Windows 11 24H2/25H2, and Windows 11's
  graphics minimum is WDDM 2.0. On Windows 11, do not offer display packages
  below WDDM 2.0 by default. Show them only in the all-candidates view with
  "may not work on Windows 11", and only with D42's check (no problem code,
  adapter not on Basic Display). The GMA 945 and 4 Series examples run on
  CPUs below Windows 11's processor requirement, so test them on Windows 10.
- Pre-Vista labels are never offered.

Security impact: The packages are still WHQL-signed and fully screened. They
were never tested on Windows 10/11 and come from the era that supplies most
vulnerable drivers, so D27 is mandatory for them. The per-device opt-in limits
the effect to one deliberate choice. No security rule is weakened.

Effect on older hardware: Enables outcome class E3. For the Canon LiDE 100
scanner and some RTL8187/RTL8139 subsystem variants, a Windows 7-era WHQL
package is the only Microsoft-signed route. Without (c) these devices stay on
generic drivers or none. Whether such packages load on Windows 10/11 at all is
V-1 (unverifiable); if V-1 or V-2 fails, this decision yields nothing.

Changes: Phase 3 (flag, classifier, UI wording); Phase 4 (install gating).
ARCHITECTURE 10.2, 10.5, 10.6, 10.7, 12.1 (helper dialog shows the flag), 19.
CONTRACTS: `RiskFlag::BuiltForOlderWindows`. New setting: none (the opt-in is
per device, not global). Data files: none.

Depends on: D22 (labels), D26, D27, D28, D32, D42, D6. Lab tests: V-1
unverifiable, V-2 unverifiable, V-7 unverifiable, V-11 corrected (removed
driver models).

Evidence: MSL 10.7, 10.12; BEN 2.2 (outcome classes); MI 9.11; Synthesis I-4.
Fact-check: verify_3 V-7 (unverifiable), verify_5 V-1 (unverifiable),
verify_1 V-2 (unverifiable), verify_2 new findings (two Learn pages disagree
on whether Windows 7-era WDDM 1.1 drivers survive an upgrade).

## D24. Official sources already on the PC (Driver Store, Windows.old, user folders) [approved]

Question: Should the app look for drivers that are already on the PC (the
Driver Store, Windows.old after an upgrade, folders the user kept), and how
does it keep that safe?

Options:
(a) None (current design). No new risk, but misses drivers that are already present.
(b) Driver Store only. Cheap and protected by Windows; no Windows.old or user folders.
(c) Driver Store, Windows.old while it exists, and opt-in user-chosen folders or `DevicePath` entries; factory folders never auto-scanned. Most coverage; local content of unknown origin.

Recommendation: (c), with the changes below.
- `SourceId::DriverStore`: unprivileged search with
  `DI_FLAGSEX_SEARCH_PUBLISHED_INFS` for devices with no driver, a problem
  code, Basic Display or a generic driver. It also lists rollback candidates.
  Staging in the Driver Store proves only "trusted" (vendor signatures
  included), so D8 and D26-D28 still apply.
- `SourceId::WindowsOld`, changed after the fact-check (V-30, corrected):
  check that `Windows.old` exists; do not assume 10 days (the default is
  10 days, an administrator can set 2 to 60 days with DISM, and it does not
  exist after Reset this PC or a clean install). Whether a standard user can
  read its FileRepository is unverified, so if access is denied, say so and
  never elevate the scan. Do not run a recursive SetupAPI search per device
  (about 9 s warm and 27 s cold for about 1,100 packages on one PC). Instead
  parse each INF once into an ID index, in the background and cancellable,
  and rank only matching INFs with `DI_ENUMSINGLEINF`. Chosen packages are
  copied to the job folder and run through the full 11.2 pipeline like
  downloads.
- `SourceId::LocalFolder`: opt-in; a folder the user picks, or the
  `DevicePath` entries. Copy into the job folder before any verification,
  as for a download; the helper verifies again on its own admin-only staged
  copy (11.2, 12.1). INF packages only. Nothing found there is ever executed.
  Label it "from a folder you chose; origin unknown".
- Never auto-scan vendor folder names (`C:\Drivers`, `C:\SWSetup`,
  `C:\Dell\Drivers`, `C:\eSupport`): any authenticated user can modify them
  under the default ACL. Ignore recovery partitions.

SPEC check: The SPEC's source rules ("official vendor domains only", "No
third-party driver mirrors, forums or file-sharing sites, ever") govern
network sources. A user-chosen
folder may hold files from anywhere. The app stays inside the rules only
because every local package must pass the same WHQL catalog check (D8, D20,
11.2 steps 6-10) as a download. Attestation-signed packages from local
folders follow D8 exactly. The user should confirm this reading.

Security impact: Local content is untrusted input, except the Driver Store's
protected copy. Copy-then-verify closes the time-of-check/time-of-use gap seen
in updater CVEs. The full pipeline including D8 applies. No network traffic,
so a privacy gain.

Effect on older hardware: Recovers drivers after resets or hardware swaps
(Code 28), the previous OEM driver while Windows.old exists, and driver
folders users kept. Old vendor-only packages found locally are still rejected
by D8 and explained as R5. A Driver Store search cost a median of 23.9 ms per
device on one PC.

Changes: Phase 3 (Driver Store search); Phase 4 (install from local sources);
Phase 5 (Windows.old index and folders). ARCHITECTURE 9.1, 11.2, 11.3, 12.1,
17 (index job budget). CONTRACTS: `SourceId::DriverStore`, `WindowsOld`,
`LocalFolder`; `TrustTier` for local sources. New settings: list of
user-chosen folders (empty by default). Data files: none.

Depends on: D8, D26-D28, D37 (budget for the Windows.old index). Lab tests:
V-30 corrected (standard-user access still unverified).

Evidence: MI 4.1 (Driver Store cost); OEM LOCAL-L2, LOCAL-L3; OSS V9
(time-of-check/time-of-use). Fact-check: verify_2 V-30 (corrected).

## D25. Offline device naming [approved]

Question: How should the app name devices that Windows shows as "Unknown
device", without sending their IDs to anyone?

Options:
(a) Windows-provided strings only. Nothing new to maintain; many old devices stay unnamed.
(b) Bundled ID databases. Names for old devices; licence and data-update work.
(c) Online lookups (DeviceHunt or similar). Current data, but sends hardware IDs to third parties.

Recommendation: (b), after a licence review.
- Bundle pci.ids (v2026.12.08) and usb.ids (v2026.11.25) under their
  BSD-3-Clause option. For vendor prefixes, hwdata pnp.ids is dual-licensed
  GPL-2.0-or-later or XFree86 1.0; use the XFree86 option only after legal
  review, or leave pnp.ids out.
- Convert at build time into a compact table. Show source, version and date in
  About.
- Name order: FriendlyName, DeviceDesc, BusReportedDeviceDesc, ID databases,
  class name. Today's 8.2 order also falls back to DriverDesc and the instance
  ID; keep those fallbacks when merging. Label pnp.ids results "vendor prefix
  registered to ...".
- Names are display-only and never used for matching.
- No runtime lookups on third-party sites (D14). Refresh per release, at build
  time, from `pci-ids.ucw.cz` and `usb-ids.gowdy.us` (the linux-usb.org HTTPS
  host failed on 2026-12-08). The build script treats the text as untrusted
  input (strict parser, size limits).
- Vendor 0000/FFFF, or a vendor unknown in all databases: R12 `Unidentified`.

SPEC check: these hosts (and `raw.githubusercontent.com`, the hwdata source
of pnp.ids, if pnp.ids is used) are not vendor domains. They are contacted
only by the build, never by the app, and they supply display names, not drivers. The
app's allow-list does not change. The user should confirm this reading.

Security impact: No new runtime hosts and no hardware IDs sent to third
parties. The build parses downloaded text as untrusted input.

Effect on older hardware: No new drivers. "Unknown device" entries for
1990s-2000s hardware get real vendor and device names (all nine spot checks
were present), and link-outs name the right maker.

Changes: Phase 2 inventory and UI (an addition to the built Phase 2); the data
build step lands with Phase 5 packaging. ARCHITECTURE 8.2 (name order), 19,
22. CONTRACTS: a name-source field on the device summary. Data files:
compiled ID table in the data bundle (D39), with licence notices.

Depends on: D39 (bundle), D30 (R12). Lab tests: none.

Evidence: MI 3 (pci.ids and usb.ids [verified]; pnp.ids licence
[partially_verified]; DeviceHunt has no published licence or data source, so
"do not use"). The licence and version facts were not re-checked in the
fact-check: none of V-1 to V-40 covers D25.

## D26. Applicability and package pre-screens [approved]

Question: Which checks must a package pass before the oracle ranks it, so that
the app never installs a package that cannot work on x64 Windows 10/11 or that
runs vendor code without consent?

Options:
(a) Rely on the ranking oracle (11.2 step 10). No new code, but the oracle accepted an INF that cannot install on x64 and does not see driver models, PE types or co-installers.
(b) Add pre-screens in the app only. Catches these cases, but a compromised app could skip them.
(c) Add them in the app and again in the helper on its staged copy. Catches them, and the helper decides alone; more code in the helper.

Recommendation: (c), cheapest first: P0 (D22 gate), P1, P1c, P2 (11.2 step
7), P3, P4 (D27), P5, P6 (D28), P7 (oracle).
- P1: resolve the amd64 Models section for the running build
  (`SetupDiGetActualModelsSectionW`; `SP_ALTPLATFORM_INFO_V3` in tests),
  apply exclusion (an empty newer section, a BuildNumber minimum above the
  host) and resolve the install section for each matching model
  (`SetupDiGetActualSectionToInstallExW`). No amd64 Models section:
  `NoX64Package`. A declared but missing install section: `PackageDefective`
  (case ZB). Excluded: `OsExcluded`. Strengthened by the fact-check (V-12,
  corrected): Learn has documented since Windows Server 2003 SP1 that Models
  sections without an amd64 decoration (undecorated, NT, NT.6.1) are not used
  on x64, so `NoX64Package` rests on a documented rule, not only on the local
  test. Whether case ZB occurs often is V-13 (unverifiable); the check is
  cheap (about 8 ms per INF), so keep it and measure its hit rate.
- P1c, changed after the fact-check (V-38, confirmed): this is a firm rule,
  not an interim one. An InfPackage install can run vendor DLL code as
  LocalSystem, outside the helper process, where T10's Job Object and timeout
  cannot contain it. Class co-installers run again for every later install in
  that class. Set `RiskFlag::RunsVendorCode` (consent, never batch) for any
  non-Microsoft `CoInstallers32` entry, any class co-installer AddReg (to
  `Control\CoDeviceInstallers`), any `ClassInstall32` `Installer32` or
  `EnumPropPages32` for a new class, and `AddSoftware` Type 1. Recommended
  for v1: refuse packages that register a class co-installer (a persistent
  change to every later install in the class). Microsoft WDF, WinUSB and UMDF
  co-installers are exempt only after a Microsoft Authenticode check.
  `DisableCoInstallers` is not documented by Microsoft: report its state, and
  never change it.
- P3: every binary copied to a kernel path must be Machine 0x8664, PE32+ magic
  0x20b and Subsystem 1 (native); otherwise `NoX64Binary`.
- P5, changed after the fact-check (V-11, corrected): the import rules in the
  synthesis were wrong. `NdisMInitializeWrapper` is a macro and never appears
  as an import; `DxgkInitialize` comes from a static library and never appears
  as an import. Use instead: network packages that import
  `NdisMRegisterMiniport`, `NdisInitializeWrapper` or
  `NdisIMRegisterLayeredMiniport` without `NdisMRegisterMiniportDriver`
  (NDIS 5.x); display packages that import `VideoPortInitialize` from
  `VIDEOPRT.SYS` (XDDM); NDIS 5-era intermediate filters (`NCF_FILTER`
  0x400); IrDA, ATM, Token Ring and NDIS WAN. Result: `DriverModelRemoved`,
  blocked by default with the documented reason ("not supported since
  Windows 8"), worded "will probably not work", not "cannot load": current
  `ndis.sys` and `videoprt.sys` still export the legacy entry points. Log the
  imports that matched. Error rates are unmeasured.
- Keep the `$Windows NT$`/`$Chicago$` check of 11.2 step 6.
- CONTRACTS: `NotApplicable` reasons `NoX64Package`, `NoX64Binary`,
  `OsExcluded`, `DriverModelRemoved`, `PackageDefective`, each mapped to a
  `NoDriverReason` (D30).

Security impact: Removes a class of wrong or broken installs. P1c closes a
vendor-code path that ARCHITECTURE T10 does not cover: V-38 confirmed that
Windows still runs co-installers, with more privilege than the helper.
Re-running the screens in the helper means a compromised app cannot push a
package that fails them. This strengthens the SPEC rule "never execute vendor
installers silently without user consent".

Effect on older hardware: Raises precision, not recall. Turns "Unknown" into
specific reasons (R2, R3, R4, R12). Some friction for older packages with
vendor co-installers, which are common in that era. Some risk of over-blocking
from the P5 import rules until the T1 bench measures them.

Changes: Phase 3 (contracts, P0); Phase 4 (P1-P5 in the app pipeline and in
the helper). ARCHITECTURE 10.2, 10.3, 11.2 (new steps between 6 and 10), 12.1,
13.1 (T10 extended). CONTRACTS: the five `NotApplicable` reasons;
`RunsVendorCode` scope widened. New settings: none. Data files: list of
Microsoft framework co-installer names (data bundle, D39).

Depends on: D22 (P0), D27 (P4), D28 (P6), D30 (reasons), D8 (P2). Lab tests:
V-38 confirmed, V-11 corrected, V-12 corrected, V-13 unverifiable, V-14
corrected (for P4).

Evidence: MI 2.4 (29-case test, case ZB), 2.5, 2.6, 5.1, 5.2, 5.8; Synthesis
I-5. Fact-check: verify_6 V-38 (confirmed), verify_2 V-11 (corrected),
verify_2 V-12 (corrected), verify_2 V-13 (unverifiable), verify_6 new findings
N-5 to N-8 and N-11 (co-installers, AddSoftware Type 1, finish-install
actions), verify_2 new findings (InfVerif 2010 and 1261; ndis.sys and
videoprt.sys exports).

## D27. Vulnerable-driver screen (Microsoft block rules plus LOLDrivers) [approved]

Question: How should the app refuse packages that contain known vulnerable
drivers, which old signed drivers often are?

Options:
(a) Rely on Windows' in-OS blocklist. No work, but Microsoft says the downloadable list usually contains more drivers, and the in-OS list is not enforced on every PC.
(b) Use Microsoft's downloadable block rules. Official data; redistribution terms are not published.
(c) (b) plus a reviewed LOLDrivers snapshot. Wider coverage; a community list, used only to block.
(d) Fetch either list at runtime from any host. Fresh, but loldrivers.io is not an official vendor domain.

Recommendation: (c), with the source of Microsoft's list changed.
- Changed after the fact-check (V-6, corrected): Microsoft publishes no
  licence or redistribution grant for the block rules archive, and its Terms
  of Use restrict redistribution. Do not bundle Microsoft's XML or P7B, or
  rules derived from them, until a legal review clears it. The compliant
  alternative: the app fetches the archive over HTTPS from
  `download.microsoft.com` (behind `aka.ms/VulnerableDriverBlockList`, which
  redirects there), at update time, records the policy version and hash in the
  log, and shows the list's date. `download.microsoft.com` is an official
  Microsoft host but is not on the allow-list today, so this adds a host
  (metadata purpose only). The archive carries no Authenticode signature of
  its own; whether its binaries are signed is undocumented.
- Parse Microsoft's rules with Learn's Deny semantics (both bounds: the closed
  range is blocked; only MinimumFileVersion: versions less than or equal are
  blocked; only MaximumFileVersion: versions greater than or equal are
  blocked; FileName rules default to OriginalFileName). Do not copy
  LOLDrivers' parser, which treats single-bound Deny rules differently. Test
  the parser against Windows audit-mode events in the lab.
- A dated LOLDrivers snapshot (Apache-2.0; keep the NOTICE), reviewed by hand,
  is compiled into the signed data bundle (D39). It is used only to block,
  never to allow, and is never fetched at runtime.
- Matching, changed after the fact-check (V-14, corrected): reuse the 11.2
  step 8 member hashes only after a parity test passes. Also compute the flat
  SHA-1 and SHA-256 of every kernel binary. Compare both hash kinds against
  Microsoft's Hash deny rules and both LOLDrivers columns. Ignore "Hash Page"
  rules unless a first-page hash is computed. Also match FileName or
  OriginalFileName with version bounds, and signer rules. Never match on names
  alone.
- A match is `Blocked(VulnerableDriver)`: a hard block for new installs, no
  override, naming the list, the file and the list's date. When the hit is a
  bundled helper file rather than the function driver, still block the
  package and name the file. Installed matches become D29 warnings.
- Apply the screen to vulnerable co-installer DLLs as well (V-38).
- Enforced in the app (P4) and again by the helper on its staged copy, with
  the rule data compiled into the helper or signature-checked by it.
  Open point: the LOLDrivers snapshot meets this rule through the signed
  bundle. Microsoft's rules, fetched by the unelevated app, do not: the
  archive has no signature of its own, and all downloads happen in the app
  (ARCHITECTURE 4.1).
  How the helper gets Microsoft rule data it can trust needs a decision in
  Phase 4. Until then, only the app enforces Microsoft's rules.
- Never install kernel services that are not bound to the target device's IDs
  (service-only or root-enumerated INFs, bundled utility drivers).
- Changed after the fact-check (V-18, corrected): Microsoft's update cadence
  is not a reliable predictor (its own page changed from "1-2 times per year"
  to "quarterly" in May 2026; the download has been version 10.0.29545.0
  since 2026-05-14). Ship our own snapshot and do not assume a cadence.
  Microsoft says the downloadable list usually contains more drivers than the
  in-OS list. But the in-OS `driversipolicy.p7b` on the research PC was
  rewritten on 2026-11-15, and its de facto version (event 3099) then read
  10.0.29545.0, the same as the download. So do not assume the download is
  newer either.

SPEC check: LOLDrivers is not an official vendor domain. It is used only at
build time, only to reject packages, and never as a source of drivers, so it
does not weaken "official vendor domains only". The user should confirm this
reading.

Security impact: A large gain against bring-your-own-vulnerable-driver
attacks and against the helper being used to install a vulnerable WHQL
driver. Authenticode-hash matching catches re-signed variants: in LOLDrivers,
131 Authentihash SHA-256 values each cover more than one file hash (up to 30
files). Residual: both lists are incomplete by design, and data ages between
releases (D39 warns).

Effect on older hardware: A small, non-zero loss. A heuristic pass over the
LOLDrivers data [partially_verified] found a few real device drivers or files
shipped in device packages: Realtek `rtsper.sys` and Realsil `rtsuer.sys`
(card readers), Logitech `lv561av.sys` (webcam), SUNIX `snxpsamd.sys`
(serial), Realtek `rtsupx`/`cmupx`/`rtstpx` (USB and Type-C), Intel
`iqvw64e`/`iqvw64` (NIC diagnostic driver in Intel NIC packages), Rivet
`KfeCoDrv.sys`. Such devices get R6 instead of an install. The real count is
V-27 (unverifiable until measured on the corpus).

Changes: Phase 4 (screen in app and helper); Phase 5 (bundle pipeline,
update-time fetch of Microsoft's list). ARCHITECTURE 9.10 (allow-list:
`download.microsoft.com`, metadata), 9.11 (notice), 11.2, 12.1, 13.1, 18,
22. CONTRACTS:
`Blocked(VulnerableDriver)` verdict with list name, date and file. New
settings: none (no override). Data files: LOLDrivers snapshot and NOTICE in
the data bundle; Microsoft rules cached by the app, not bundled.

Depends on: D26 (P4 position), D29, D39, D42. Lab tests: V-6 corrected
(terms, layout), V-14 corrected (parity test still required), V-27
unverifiable, V-18 corrected, V-17 corrected (in-OS version via event 3099).

Evidence: LIT 4.4, B3-B4; MI 5.4, 5.5; Synthesis I-9, C-2. Fact-check:
verify_3 V-6 (corrected), verify_3 V-14 (corrected), verify_3 V-27
(unverifiable), verify_1 V-18 (corrected), verify_4 V-17 (corrected),
verify_6 V-38 (confirmed).

## D28. Memory integrity (HVCI) screen [approved]

Question: How should the app treat a package whose kernel binaries are
incompatible with memory integrity (HVCI)?

Options:
(a) Ignore. Simple; the driver may not load, or may stop Windows from turning on memory integrity.
(b) Warn only. Informs, but lets the app lower a platform protection.
(c) Block when memory integrity runs; warn with acknowledgement when it is off; always block boot-critical incompatible drivers. Protects; blocks some old drivers.
(d) Block always. Strictest; blocks drivers that would work on PCs where memory integrity stays off.

Recommendation: (c), with three states.
- Changed after the fact-check (V-20, unverifiable): read the state as
  running, not running or unknown, from documented sources in this order:
  (1) `Win32_DeviceGuard` SecurityServicesRunning contains 2; (2) the volatile
  value `HKLM\System\CurrentControlSet\Control\CI\State\HVCIEnabled`;
  (3) `NtQuerySystemInformation(SystemCodeIntegrityInformation)` flag 0x400,
  linked at run time. The
  `DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity` values are
  configuration, not running state; never read them as "running". Treat
  "unknown" as "possibly on": run the checks and warn. The helper reads the
  state again itself. Read it at every scan: it can change between scans
  (V-9).
- Static checks per kernel binary: a section both writable and executable
  (other than `INIT`); SectionAlignment not a multiple of 0x1000; the IAT
  inside an executable section. Changed after the fact-check (V-8,
  unverifiable): Microsoft gives no figure for how often these miss. Label a
  failure "known image-level incompatibility", not "will not load".
- Running: `Blocked(HvciIncompatible)`, "would not load with Memory integrity
  on".
- Off or unknown: a warning with per-device acknowledgement, "may stop Windows
  from turning on Memory integrity".
- With `RiskFlag::BootCritical` and a static failure: blocked in every state,
  because an auto-enabled memory integrity is silently turned off when a
  boot-critical driver proves incompatible (V-9, corrected: this mechanism is
  documented).
- Before installing, warn about known incompatible drivers named by
  Microsoft (for example `PxHlpa64.sys` 3.1.16 or older) (V-9).
- Never suggest turning memory integrity off. Never touch its settings.
  Post-install events are read by D42.

Corrected background (V-9): The synthesis said "Windows enables memory
integrity on eligible PCs from October 2026" and "most old PCs are below the
auto-enable floor (Intel 8th generation, AMD Zen 2)". The fact-check found: the
expansion ships in KB5127936 (2026-10-28 preview, Windows 11 25H2/26H2) as a
staged rollout on "supported PCs"; Microsoft published no detailed
eligibility criteria; Windows skips PCs where users or administrators turned
memory integrity off, and enables it only after compatibility checks and a
restart. The hardware floor comes from an outdated OEM page, so the claim
about old PCs is dropped.

Security impact: Keeps a platform protection from being silently lowered or
kept from turning on. Static checks miss runtime violations (for example
executable pool allocations); D42 reads the events after install.

Effect on older hardware: Blocks some old drivers on Windows 11 PCs with
memory integrity on, typically new PCs with old peripherals. Where it is off,
the user is warned and decides per device. How many old PCs get memory
integrity turned on by the rollout is unknown.

Changes: Phase 2 (state read in inventory, an addition to the built Phase 2);
Phase 4 (screen in app and helper). ARCHITECTURE 8.4 (state read), 11.2,
12.1, 19. CONTRACTS: `Blocked(HvciIncompatible)`; a three-state memory
integrity field in `SystemInfo`. New settings: none. Data files: list of
known incompatible drivers (data bundle, D39).

Depends on: D26 (P6 position), D42, D44 (matrix with memory integrity on and
off). Lab tests: V-20 unverifiable (Windows 10 22H2 Home and Pro, Windows 11
Home), V-8 unverifiable (miss rate against real loads, events and Microsoft's
hvciscan tool in the lab only), V-9 corrected.

Evidence: MI 5.3; Synthesis C-3. Fact-check: verify_3 V-20 (unverifiable),
verify_3 V-8 (unverifiable), verify_4 V-9 (corrected), verify_4 new findings
(outdated OEM page, PxHlpa64.sys, boot-crash safeguard), verify_3 new
findings (hvciscan; running-state sources; pages disagree on auto-enable).

## D29. Report risks of drivers already installed [approved]

Question: Should the app tell users when a driver already installed is
vulnerable, may stop loading under Windows' 2026 driver policy, or may block
memory integrity?

Options:
(a) Nothing. No false alarms; users learn only when a device stops working.
(b) Read-only, unelevated flags per device. Informs; needs a false-alarm budget.
(c) Automatic remediation (disable or remove drivers). Acts for the user; can break working devices.

Recommendation: (b).
- Changed after the fact-check (V-10, corrected): the 2026 cross-signed trust
  removal applies to Windows 11 24H2, 25H2, 26H1 and later (26H2 included)
  and to Windows Server 2025. No Microsoft source includes Windows 10 22H2.
  Show "may stop loading under Windows' 2026 driver policy" for an installed
  kernel driver whose catalog or signer is not WHQL, on Windows 11 24H2 and
  later only, never on Windows 10. The allow list is not published.
  Microsoft pages disagree on the evaluation length (250 hours in the blog and
  Support page; "at least 100 hours" in KB5083631 and the 26H2 what's-new
  page). If a figure is shown, use 250 hours and cite the blog, as the
  fact-check advises, and do not present it as exact.
- Detect the policy state by policy GUID only, never by friendly name (the
  enforce policy is {8F9CB695-5D48-48D6-A329-7202B44607E3}, audit
  {784C4414-79F4-4C32-A6A5-F0FB42A51D0D}). Unelevated, use the
  `CiPolicies\Active` .cip presence and the latest 3099 events; this worked
  on one PC but is undocumented, so otherwise report "unknown". The helper may
  use `citool -lp -json` (documented, elevated).
- Attribute 3076/3077 events by Policy ID and EventData "File Name" (V-16,
  corrected: documented for these two events only).
- A D27 match: "known vulnerable driver (list, date)", pointing to an official
  update when one exists, or to the device maker.
- Memory integrity off plus a D28 static failure: "may prevent Memory
  integrity".
- Show the in-OS blocklist version as "blocklist ID (de facto version)" from
  the newest event 3099 for policy {d2bda982-ccf6-4344-ac5b-0b44427b6816};
  if no event exists, show "unknown", not "absent" (V-17, corrected).
- Never remove or disable anything automatically. Never suggest
  `CiTool --remove-policy`, disabling Secure Boot or any policy change. No
  alarm styling and no issue counts (D40).

Security impact: Information only. It helps users replace vulnerable or
soon-untrusted drivers through official paths. False alarms are limited by
the M7 budget (D43). No setting is changed.

Effect on older hardware: Users learn before a 24H2 upgrade or the memory
integrity rollout which old device may stop working, and may be shown a WHQL
replacement.

Changes: Phase 2 (signature kind, already read in 8.2); Phase 3 (flags);
Phase 4 (blocklist and memory integrity data). ARCHITECTURE 8.3, 8.4 (policy
state), 10.6, 19. CONTRACTS: per-device installed-driver warnings. New
settings: none. Data files: D27 rule data.

Depends on: D27, D28, D40, D42. Lab tests: V-10 corrected (attestation and
Windows 7-era WHQL drivers under enforcement still need a lab test), V-16
corrected, V-17 corrected.

Evidence: MI 5.6, 5.7; Synthesis I-7. Fact-check: verify_5 V-10 (corrected),
verify_1 V-16 (corrected), verify_4 V-17 (corrected), verify_5 new findings
(policy GUIDs; evaluation length disagreement; custom kernel signers is the
only supported organization override).

## D30. Explaining why no driver exists (NoDriverReason) [approved]

Question: When the app finds no driver it may offer, what should it tell the
user?

Options:
(a) Badges only ("Missing driver", "Unknown"). Simple; the user learns nothing and may turn to unofficial sites.
(b) A per-device `NoDriverReason` with an evidence trail and a coverage record. Honest, specific answers; more contract and UI work.

Recommendation: (b).
- Reasons: R1 `InboxIsBest`, R2 `NoX64Package`, R3 `OsExcluded`,
  R4 `DriverModelRemoved`, R5 `SignatureNotAccepted`, R6 `BlockedVulnerable`,
  R7 `BlockedHvci`, R8 `ManagedByPolicy`, R9 `OemTargetedOnly`,
  R10 `VendorArchiveGone`, R11 `NoOfficialSource`, R12 `PackageDefective` or
  `Unidentified`.
- Each carries evidence (candidates found, the step that rejected each) and a
  coverage record (sources, ID levels, partitions, timestamps, result counts).
  When a source returned partial or capped results (D22, D37), the reason
  says "search incomplete" instead of a final answer.
- R9 rests on the Catalog Company signal, which is [unverified] (V-40, not
  checked). Word R9 as "probably made for another maker's computers".
- R10 uses the EOL knowledge file (D36) and links the maker's official page.
  The vendor lifecycle statements it would quote are [unverified] (V-35, not
  checked) and must be re-checked on the vendor's page before they ship.
- Wording: never say that only unofficial sites have a driver. State plainly
  that the app does not use unofficial download sites.
- Each reason maps to a benchmark outcome class E0-E6 (D43).

Security impact: Honest answers reduce the pull toward mirror and forum
downloads. Nothing leaves the PC.

Effect on older hardware: No new drivers, but most "Unknown" results for old
devices become specific, checkable answers. No surveyed tool, Windows
included, gives a reasoned "no driver" answer.

Changes: Phase 3 (R1, provisional R3, R9, R11, R12); Phase 4 (R2-R7);
Phase 5 (R10 vendor data). ARCHITECTURE 10.6, 10.7, 19. CONTRACTS:
`NoDriverReason` enum with per-device evidence and coverage record. New
settings: none. Data files: EOL knowledge file (D36, D39).

Depends on: D22, D26, D27, D28, D9 (R8), D36 (R10), D43 (E0-E6). Lab tests:
V-40 and V-35 not checked (low priority).

Evidence: MI 6 (taxonomy); Synthesis I-19. Fact-check: no V-claim covers the
taxonomy itself.

## D31. Inbox and class drivers as first-class answers [approved]

Question: Should the app treat a working Windows inbox or class driver as a
complete answer for more devices than keyboards and mice?

Options:
(a) Keep D17 for keyboards and mice only. No change; other devices on good inbox drivers look "Unknown" or invite replacement.
(b) Generalize with three inbox kinds and a search policy. Correct answers for many old devices; changes 8.2 fields.

Recommendation: (b).
- Detect three kinds: a generic class driver
  (`DEVPKEY_Device_GenericDriverInstalled`); a device-specific inbox driver
  (a Microsoft INF, not `oem*.inf`, matched by hardware ID, such as
  `netrtl64`); Basic Display.
- Wording: "Uses Windows' built-in class driver"; "Up to date (driver
  included with Windows)"; "Basic display driver: limited resolution and no
  acceleration". Never call a device-specific inbox driver generic.
- Search policy: the WUA scan covers every device. Per-device Catalog and OEM
  lookups for devices on a generic driver run only with a problem code or on
  request. Basic Display and missing drivers are always searched.
- Split ARCHITECTURE 8.2 `driver.inbox` into `inbox_generic`,
  `inbox_device_specific` and `basic_display`.
- D17 stays the "no driver needed" rule for keyboards and mice. The Phase 2
  raw-mode rule (8.3, 2026-12-10) stays as it is.
- New fact (verify_4 new findings): cumulative updates can remove inbox
  drivers. KB5074109 (2026-01-13, Windows 11 24H2/25H2) removed four inbox
  modem drivers. So "inbox" is a state read at each scan, never a fixed list.

Security impact: Fewer unnecessary installs. A working inbox driver is the
safest driver.

Effect on older hardware: Correct answers for many old devices: 24 of 41 test
devices work with inbox or class drivers (14 inbox by exact ID, 10 by class).
No pressure to replace working inbox drivers with old vendor drivers.

Changes: Phase 2 (detection, an addition to the built Phase 2); Phase 3
(wording, search policy). ARCHITECTURE 8.2, 8.3, 10.6, 19. CONTRACTS:
`DeviceStatus` and the three device summary fields. New settings: none.
Data files: none.

Depends on: D17 (changed), D37 (search priority). Lab tests: none of V-1 to
V-40.

Evidence: CMP XC-13 (24 of 41 devices); MI 2.1. Fact-check: verify_4 new
findings (KB5074109 inbox modem driver removal, verified).

## D32. Trust in Windows 7/8-era WHQL catalogs (expired roots, SHA-1, revocation) [approved]

Question: Should the app trust WHQL catalogs signed under Microsoft roots that
have since expired, and what happens when their revocation status cannot be
determined?

Options:
(a) Pin only the current Microsoft roots (2010, 2011). Every legacy WHQL catalog is rejected; no legacy Catalog or OEM path works.
(b) Also pin the expired Microsoft roots by thumbprint (Microsoft Root Authority `A43489159A520F0D93D032CCAF37E7FE20A8B419`; Microsoft Root Certificate Authority `CDD4EEAE6000AC7F40C3802C171E30148030C072`), evaluate each chain at its timestamp, require the WHQL EKU `1.3.6.1.4.1.311.10.3.5`, keep revocation fail closed. Legacy paths work only where revocation can still be checked.
(c) Like (b), but accept "revocation unknown" for expired Microsoft chains with the WHQL EKU and a timestamp before expiry. More legacy coverage; weakens fail-closed revocation.

Recommendation: (b), and make V-1 and V-2 the first Phase 4 lab gate. Legacy
installs stay off until that gate passes.
- Require the timestamp countersignature to chain to a pinned Microsoft root
  as well [proposal].
- Changed after the fact-check (V-2, unverifiable): the timestamp time governs
  only time validity and the "revoked as of" comparison. Root trust uses
  today's root store, and a CRL must be valid now
  (`CertGetCertificateChain`). The CRL for the 2001 root is still republished
  (Last-Modified 2026-02-18). The CRL for the "Microsoft Windows Hardware
  Compatibility PCA" chain was last published 2020-06-01. If its nextUpdate
  has passed, every Windows 7/8-era WHQL catalog on that chain returns
  "revocation unknown" and (b) rejects it. That nextUpdate must be read in the
  lab first.
- Add a release-time canary that fails the build if any pinned legacy chain's
  CRL stops being currently valid.
- Keep `SetupVerifyInfFileW` (11.2 step 9) and add `WinVerifyTrust` with
  `DRIVER_ACTION_VERIFY` as a cross-check. Never set
  `WTD_LIFETIME_SIGNING_FLAG`.
- Changed after the fact-check (SHA-1, contradicted in verify_1 new
  findings): Microsoft's pages disagree on SHA-1 code signing. "Time Stamping
  Authenticode Signatures" (2026-07-16) says SHA-1 is distrusted for code
  signing, while the archived SHA-1 enforcement page lists code signing as
  "Unaffected" and states an intent to distrust SHA-1 everywhere, with no
  date. Code Integrity VerificationError 20 shows an undocumented SHA-1
  timestamp cutoff. Add a kill switch (in the data bundle) that turns off
  SHA-1 WHQL acceptance without a code change. Add VerificationError 20 and
  `WTD_USE_DEFAULT_OSVER_CHECK` on Windows 7-only catalogs to the lab matrix.
- Pin roots by thumbprint, never intermediates and never by expiry date.
  Current intermediates rotate (for example "Microsoft Windows Third Party
  Component CA 2012" expires 2027-04-19). Never pin non-Microsoft roots.
- On option (c): if the lab shows the PCA CRL is stale, the only exception the
  evidence supports is narrow: pinned expired Microsoft roots, WHQL EKU, and
  both `SetupVerifyInfFileW` and `DRIVER_ACTION_VERIFY` passing. Even that
  narrow form weakens the fail-closed rule of ARCHITECTURE 11.2 (part of the
  SPEC rule "reject untrusted packages"). It needs its own explicit approval
  after the lab result, and it is not recommended now.

Security impact: (b) widens trust to signatures made under expired Microsoft
roots, which Windows itself honours for signatures made before expiry if not
revoked (KB 293781). Fail-closed revocation still holds. (c) would accept
packages whose revocation cannot be checked; that weakens a security rule and
is not recommended.

Effect on older hardware: Decisive. With (a), the legacy Catalog and OEM WHQL
paths produce nothing installable. With (b), they work only if V-1 and V-2
pass, and only for chains whose CRL is still valid. With (c), more would
work, at a security cost.

Changes: Phase 4 (first lab test; results recorded in ARCHITECTURE 11.2 and
23). ARCHITECTURE 11.2 (step 7 root set, notes on pTime and CRLs), 13.1, 20,
23. CONTRACTS: none. New settings: none for users; a data-bundle kill switch
for SHA-1 acceptance. Data files: Microsoft root pins (D39).

Depends on: D8 (unchanged), D20 (extended), D39 (pins, kill switch), D44
(matrix). Lab tests: V-1 unverifiable, V-2 unverifiable; both are high
priority and gate D22, D23 and D35 for legacy packages.

Evidence: MSL 10.6, 12.1; CMP XC-12; OEM 8.13; Synthesis I-6, C-29.
Fact-check: verify_5 V-1 (unverifiable), verify_1 V-2 (unverifiable),
verify_1 new findings (SHA-1 contradicted; CRL headers; CertGetCertificateChain
semantics), verify_5 new findings (pin roots, not intermediates).

## D33. D8 review: keep the signature policy (no change justified now) [approved]

Question: To reach more old devices, should the app relax D8 and accept
vendor-only (cross-signed) or attestation-signed packages?

Options:
(a) Keep D8: a WHQL catalog for INF installs; attestation only via the `AllowAttestationSigned` machine policy; vendor-only and cross-signed always rejected. Highest bar; some old devices get an explanation instead of an install.
(b) Allow vendor-only kernel packages on Windows 10 hosts only, behind an administrator machine policy, with all D26-D28 screens. More Windows 10 coverage; adds vulnerable-driver exposure and per-vendor signer pins.
(c) Accept attestation-signed packages by default. Little legacy gain; packages without hardware lab testing.
(d) Allow vendor-only packages after per-device user consent. Most coverage; hands users a kernel trust decision.

Recommendation: (a).
- The trade-off: on Windows 10 22H2 (consumer ESU through 2027-10-12,
  verified), Windows itself still loads cross-signed drivers whose end-entity
  certificate predates 2015-07-29, and any cross-signed driver with Secure
  Boot off. Under (a), an old device whose only official driver is
  vendor-signed gets an R5 explanation and a link to the maker's official
  page instead of an install.
- Reasons to keep D8: old vendor-signed kernel drivers are the main supply of
  vulnerable drivers; WHQL adds Microsoft testing and a revocable Microsoft
  signature; Windows 11 24H2 and later is removing trust in the same packages,
  so (b) helps only Windows 10, for a limited time.
- Supported by the fact-check (V-10, corrected): the 2026 cross-signed
  removal covers Windows 11 24H2 and later only, not Windows 10. Attestation
  signing is now "for testing purposes only" and not Windows Certified, which
  supports keeping attestation off by default; label it "test-scope, not
  Windows Certified" when an administrator allows it.
- (b), (c) and (d) would weaken the SPEC rule "reject unsigned or untrusted
  packages" as D8 implements it. (c) and (d) are never recommended.
- Revisit trigger: if D43 shows that more than an agreed share (proposal:
  5%) of reachable legacy cases on Windows 10 have only vendor-signed drivers,
  bring (b) back to the user as an administrator-only policy like
  `AllowAttestationSigned`.

Security impact: (a) keeps the highest bar and keeps the app from becoming a
delivery channel for vulnerable vendor-signed drivers. (b) would add
vulnerable-driver exposure (partly offset by D27), legacy signer pins and
policy complexity. (c) and (d) lower the bar for every user.

Effect on older hardware: Some loss, on Windows 10 only. In the 41-ID set, 37
devices have a Microsoft-signed path. The cost falls on devices like the other
four (Audigy, CMI8738, QuickCam STX, Intuos3). How many of those have
vendor-signed x64 drivers was not measured. On Windows 11 24H2 and later,
Windows itself is removing trust in cross-signed drivers, with an
unpublished allow list (V-10), so the loss there is smaller.

Changes: Phase 4 (no change to D8 or 11.2 step 7); Phase 5 (benchmark-driven
review). ARCHITECTURE D8 (unchanged), 11.2, 19 (R5 wording and attestation
label). CONTRACTS: none. New settings: none. Data files: none.

Depends on: D8, D30 (R5), D43 (revisit data), D44. Lab tests: V-33
corrected (ESU date confirmed), V-10 corrected (attestation and Windows
7-era WHQL drivers under enforcement still need a lab test).

Evidence: CMP (41-ID set); CC 6; Synthesis I-7, I-9, gap G-7. Fact-check:
verify_6 V-33 (corrected; the D33 wording is correct), verify_5 V-10
(corrected), verify_5 new findings (attestation "for testing purposes only").

## D34. Windows Update optional drivers and expiry [approved]

Question: Should the WUA search include optional drivers, and how should the
app treat drivers that Windows Update stops offering?

Options:
(a) Automatic WUA offers only. Simple; misses optional drivers.
(b) Include optional (BrowseOnly) offers. More drivers found; no rule for withdrawn drivers.
(c) (b) plus rules for drivers that disappear from Windows Update. Most complete; needs a metadata cache.

Recommendation: (c), with the expiry rule weakened to what the evidence
supports.
- Run the WUA driver search twice: `Type='Driver' and IsInstalled=0` with
  `BrowseOnly=0`, and again with `BrowseOnly=1`. Show optional ones as
  "Optional update from Windows Update". Use `BeginSearch` with
  `ISearchJob::RequestAbort`, so budgets and cancel work (V-22).
- At equal Windows rank, prefer a WU-offered package over a Catalog-only one.
- Changed after the fact-check (V-5, unverifiable): Catalog presence does not
  prove a package is still approved, and absence does not prove expiry
  ("Limit Public Disclosure" keeps a driver on Windows Update while hiding it
  from the Catalog). Treat a Catalog listing and a WU offer as independent
  signals. When a previously offered driver disappears from WUA, treat it as
  possibly withdrawn: do not offer its Catalog copy by default (all-candidates
  view only, with the reason), and show the replacement if there is one.
  Re-query at every scan; never install from cached candidates. Never mirror
  or re-host withdrawn packages.
- Changed after the fact-check (V-4, unverifiable): no source says that
  Windows Update still offers the Windows 10-labelled legacy packages (Intel
  945, 4 Series, HD 3000; Radeon HD 4800; GeForce 8600 GT/8800 GT) to current
  PCs. Ship no rule that assumes it. Label Catalog-only candidates "not
  offered by Windows Update" (`NotOfferedByWindowsUpdate`); legacy ones also
  get D23. On Windows 11 PCs with unsupported CPUs or GPUs, say that
  Microsoft states such PCs are not entitled to updates.
- D12 unchanged: never change Windows Update policy.

Security impact: WU offers carry Microsoft's staged rollout and quality
gates. Not offering possibly withdrawn drivers by default avoids reinstalling
drivers Microsoft pulled.

Effect on older hardware: Surfaces optional drivers (expanded 8.1 drivers,
CHID-targeted OEM drivers) that users rarely find. Whether WU still serves old
devices on current Windows is unknown (V-4); the Catalog path (D22) is the
fallback.

Changes: Phase 3. ARCHITECTURE 9.2, 10.5, 17 (WUA by measured budget, not
the 5-minute timeout), 18 (offer history cache), 19. CONTRACTS: an "optional"
marker on WUA candidates; a "possibly withdrawn" reason. New settings: none.
Data files: none.

Depends on: D2, D12, D22, D23, D37. Lab tests: V-4 unverifiable (25H2, 26H2,
24H2 Enterprise/Education, Windows 10 22H2 with and without ESU), V-5
unverifiable, V-22 unverifiable (WUA scan time and bytes).

Evidence: MSL 4, W5; CC DI-5. Fact-check: verify_4 V-4 (unverifiable),
verify_4 V-5 (unverifiable), verify_1 V-22 (unverifiable), verify_4 new
findings (Limit Public Disclosure; ineligible Windows 11 hardware).

## D35. OEM sources for old models (Lenovo, Dell, HP; others link-out) [approved]

Question: How should the Phase 5 OEM adapters reach drivers for 2007-2015
business models without weakening the trust rules?

Options:
(a) Current 9.3-9.6: Windows 11/10 catalogs only, strict SHA-256 and XML-DSig assumptions. Safe, but finds nothing for older models.
(b) Legacy-aware adapters. Reaches Win7/8-era OEM WHQL packages; more parsing, fragile sources.
(c) Scrape static archives and FTP trees. More reach; unsigned HTML, no hashes, fragile and unsafe.

Recommendation: (b), never (c).
- Lenovo (fragile, D4): OS chain Win11, Win10, Win8, Win7 (XP and Vista only
  to explain). `<CRC>` by length (40 hex SHA-1, 64 hex SHA-256) as a
  corruption check only. XML-DSig verified when present; absence is normal.
  Ignore descriptor `_OS` dependencies (the INF decides). Try 4- and
  5-character machine-type keys [unverified: V-36 not checked]. BIOS and
  firmware packages excluded (non-goal). Never `catalog.xml` or
  `catalogv2.xml` for Win7/8.
- Changed after the fact-check (V-23, corrected): System Update maintenance
  ended 2026-10-31 and its EOL is 2027-03-31. The per-machine-type catalogs
  (Win7, Win8 and Win10 keys sampled) were still rebuilt daily on
  2026-12-10, but no documented Lenovo tool uses the Win7/Win8 catalogs and
  the successors cover only Windows 10/11. Treat them as at risk after
  2027-03-31: monitor the docs.lenovocdrt.com notice, run monthly HEAD checks
  from April 2027, and on 404 or more than 30 days of staleness show "source
  unavailable" and link out. Never mirrors.
- Dell: `DriverPackCatalog.cab` only after Authenticode and its pin. Packs for
  the running OS first; 8.1, 8 and 7 packs flagged (D23). Rewrite
  `baseLocation` to HTTPS on an allow-listed Dell host; reject other schemes
  and hosts (Dell's own KB says HTTP and FTP are allowed by default). MD5 as a
  corruption check only (it is the only published hash). Sniff the CAB
  signature (MSCF); do not trust Content-Type (CABs are served as
  text/plain). Cache the last verified catalog and re-fetch before reporting
  "no driver", because the catalog can shrink for a while.
- Changed after the fact-check (verify_6 new findings N-9, verified):
  a HEAD request to `dl.dell.com` on 2026-12-10 returned the same
  `DriverPackCatalog.cab` as `downloads.dell.com` (same ETag, date and size).
  Dell KB 000324804, written for PowerEdge enterprise catalogs, tells users to
  swap to `dl.dell.com` when catalogs lag, and says other catalog types "may
  also be affected". The fact-check recommends allow-listing it as an
  official alias. ARCHITECTURE 9.10 excludes `dl.dell.com` today because it
  returned 403 to non-browser clients; the 2026-12-10 HEAD result conflicts
  with that, but a full download by a non-browser client was not tested.
  Adding it is an allow-list change and needs the user's approval; until
  then, use `downloads.dell.com` only.
- No static-archive scraping in v1: Dell's archive pages publish no hashes,
  per-model legacy KB pages are being removed, and no retirement date is
  published (V-24, unverifiable).
- HP: reference files newest to oldest (`11.0.<ver>`, `10.0.22h2`,
  `10.0.2009`, `10.0.1809`, `10.0.1607`), older ones flagged. Cache 404s. A
  CVA without a hash means "no published hash". Prefer `DPB_Compliant=1`
  SoftPaqs with `[Devices_INFPath]`. Never crawl `ftp.hp.com`. Whether
  2013-2015 SoftPaqs still download over HTTPS is [unverified] (V-34 not
  checked).
- Per-vendor historical signer pins, built only from Phase 5 lab fixtures. A
  legacy container that fails its pin becomes a link-out, never a soft
  accept. Do not copy HP's own looser check (Authenticode status "Valid" with
  no signer pin). Expect some revoked legacy signatures; fail-closed
  revocation rejects them (V-25, unverifiable).
- Link-out only: ASUS, Surface (MSIs bundle firmware), Panasonic, Samsung,
  Sony, Dynabook, Fujitsu, Acer, MSI, Gigabyte, ASRock, Medion. Never
  allow-list generic storage hosts such as S3.
- Source health checks for Lenovo, Dell and HP: "source unavailable" and
  link-out, never mirrors.

Security impact: SHA-1 and MD5 grant no trust; trust stays with Authenticode
pins and WHQL catalogs. HTTPS rewrite-or-reject (D36). No scraping of
unsigned HTML archives. Firmware stays out (non-goal).

Effect on older hardware: Adds Win7/8-era OEM WHQL packages for 2007-2015
business models (Lenovo ThinkPad and ThinkCentre, Dell Latitude and OptiPlex
packs, HP business platforms); consumer models stay link-out. The real yield
is unknown (V-26, unverifiable). Do not promise legacy OEM coverage until the
Phase 5 fixture study and D43 publish a number.

Changes: Phase 5. ARCHITECTURE 9.3-9.6, 9.10 (possible `dl.dell.com`), 11.2
steps 2-4. CONTRACTS: source health state in `SourceReport`. New settings:
none. Data files: historical signer pins (D39).

Depends on: D4, D20, D23, D32, D36, D39, D43. Lab tests: V-23 corrected,
V-24 unverifiable, V-25 unverifiable, V-26 unverifiable, V-34 and V-36 not
checked.

Evidence: OEM (Lenovo, Dell, HP legacy sections; SIGN-L3; 8.13); Synthesis
C-6 to C-8. Fact-check: verify_5 V-23 (corrected), verify_6 V-24
(unverifiable), verify_5 V-25 (unverifiable), verify_5 V-26 (unverifiable),
verify_6 new findings N-9 and N-10.

## D36. Chip-vendor legacy rules and plain-HTTP official links [approved]

Question: How should the app handle legacy NVIDIA GPUs and official vendor
links that are published as `http://`?

Options:
(a) Current 9.7 (NVIDIA `dch=1` only) and reject every `http://` link. Safe; legacy GPUs and many official links get nothing.
(b) A legacy retry, Catalog preference, one rewrite-to-HTTPS-or-reject rule and an EOL knowledge file. Reaches legacy GPUs; one more rule to test.

Recommendation: (b).
- NVIDIA (still fragile and off by default, D3): when `dch=1` returns
  `DriverDownloadIDNotFound`, retry with `dch=0`. Prefer the Catalog's WHQL
  INF package of the same branch (342.01 = 21.21.13.4201; 391.35 =
  23.21.13.9135) over the NVIDIA EXE. This avoids the D5 `VendorInstaller`
  deviation.
- One rule for all sources, changed after the fact-check (V-28, corrected):
  rewrite an official `http://` link to `https://` on the same allow-listed
  host before connecting. Never connect over HTTP and never follow an HTTP
  hop. Require HTTPS 200 or 206 with a valid certificate on an allow-listed
  host at every hop. FTP, other schemes and hosts not on the allow-list give
  `InsecureUrl`. Rewrite `www.nvidia.com` DetailsURLs as well (they redirect
  through two plaintext hops). Drop the planned HTTP-versus-HTTPS size or ETag
  comparison: HTTP serves no bytes (301 to the same HTTPS path), and ETags
  differ per host. NVIDIA publishes only a rounded size, so treat size as "not
  published"; integrity rests on Authenticode with the NVIDIA signer pin.
- Windows' own CRL and OCSP fetches over HTTP are operating-system traffic for
  signed data, outside the app's rule.
- EOL knowledge file in the data bundle: per vendor and family, the last
  branch, the EOL date and the official page (NVIDIA 340 for GeForce 8-300,
  390 for Fermi, 470 for Kepler; Intel's April 2026 removals; AMD Radeon HD
  2000-4000 via Windows Update only). The lifecycle statements are
  [unverified] (V-35 not checked; the AMD item was partially verified in
  CMP). Re-check each on the vendor's page before it ships.

Security impact: No cleartext downloads; the rule matches what NVIDIA's own
site does. WHQL INF packages are preferred over vendor EXEs, so no vendor code
runs. The SPEC rule "HTTPS only" is kept strictly.

Effect on older hardware: Tesla- and Fermi-era NVIDIA GPUs get a WHQL path
through the Catalog. EOL families get honest answers (R10) instead of dead
links.

Changes: Phase 3 (rewrite rule in `dm-net` and the Microsoft adapter);
Phase 5 (NVIDIA adapter, EOL file). ARCHITECTURE 9.7, 9.8, 9.10, 11.1, 11.2
steps 1-2. CONTRACTS: none new (`InsecureUrl` exists). New settings: none.
Data files: EOL knowledge file (D39).

Depends on: D3, D5, D22, D30 (R10), D39. Lab tests: V-28 corrected, V-35
not checked.

Evidence: CMP CORR-1, B-2; Synthesis C-28. Fact-check: verify_1 V-28
(corrected), verify_1 new findings (NVIDIA redirects, verified).

## D37. Scan performance (streaming, budgets, priorities, caching) [approved]

Question: How should a search over many old devices stay fast and polite to
vendor hosts, given that one Catalog search plus one details page costs about
5.6 s at the medians?

Options:
(a) Keep whole-source results and the 2-minute per-source timeout. Simple; covers about 21 devices at measured latencies, and partial results are undefined.
(b) Per-device streaming with time budgets, priorities, caching and gated oracle calls. More devices answered; more scheduling code.

Recommendation: (b).
- Emit `DeviceUpdated` per device. Per-source time budgets keep partial
  results, and devices not reached show "not checked yet" (amend ARCHITECTURE
  15 rule 8 and 17).
- Priority: problem devices (Code 28, 1, 10, 18 and similar), then missing
  drivers and Basic Display, then generic drivers, then old driver dates.
  Network adapters without a driver first. Skip ROOT and SWD software devices
  and HID (E0).
- Cache per D22, with conditional GET. Catalog concurrency 1 by default
  (V-21).
- Call the oracle only after P0-P6, once per candidate INF. Run SetupAPI work
  on one dedicated thread (V-31, unverifiable: parallel speed-up was
  inconsistent). Never share one `HDEVINFO` between threads. Use
  `SetupDiCancelDriverInfoSearch` from a watchdog to enforce budgets.
- WUA runs on its own thread with `BeginSearch` and `RequestAbort`, and never
  blocks the device list. Budget it by measurement, not by the 5-minute
  timeout in ARCHITECTURE 17 (V-22). Never schedule scans at fixed times.
- The Windows.old index (D24) is one background job of about 9-27 s, slower
  on hard disks (V-30).
- Tracing spans (`inventory`, `source.search`, `catalog.request`,
  `oracle.rank`, `job.*`) and a `--bench` JSON-lines switch. Targets in D43.

Security impact: None negative. Budgets and the concurrency cap keep the app
polite to vendor hosts. Partial results are labelled, so "no driver" is never
claimed for a device that was not searched.

Effect on older hardware: More devices answered within a normal wait. Deep
legacy partitions run on demand ("search deeper").

Changes: Phase 3. ARCHITECTURE 15, 16, 17, 18, 19. CONTRACTS: `DeviceUpdated`
event, "not checked yet" state. New settings: Catalog concurrency (D22).
Data files: none.

Depends on: D22, D24, D26, D43. Lab tests: V-21 unverifiable, V-22
unverifiable, V-30 corrected, V-31 unverifiable.

Evidence: BEN 8.3, 8.4, 8.6, 8.7; MI 4.1; Synthesis C-11. Fact-check:
verify_1 V-21 and V-22 (unverifiable), verify_2 V-30 (corrected), verify_2
V-31 (unverifiable).

## D38. Offline transfer for PCs without a network driver [approved]

Question: Should the app help a PC whose network adapter has no driver, by
letting the user fetch packages on another PC?

Options:
(a) No offline mode in v1. Nothing new to secure; a common legacy case is only partly solved.
(b) Export a device manifest, fetch on an online PC, import a bundle and re-verify everything, with CA-signed CRLs carried in the bundle. Solves the case if Windows uses carried CRLs.
(c) (b) with cache-only revocation (`WTD_CACHE_ONLY_URL_RETRIEVAL`) after explicit consent. Always works offline; weakens fail-closed revocation.

Recommendation: (a) for v1. (b) later, only if a Phase 4 test proves Windows
uses carried CRLs for these chains. Never (c): it would weaken a security
rule.
- Manifest (for (b)): hardware and compatible IDs, class, installed driver
  version and date, OS build, architecture; maker and model only when an OEM
  source needs them; no serial numbers or user names; shown before export.
- On the target the full pipeline runs again. Trust comes from catalog
  signatures, never from the bundle. Network adapters first.
- Until then, a PC whose network adapter has no driver gets the Driver Store
  and Windows.old (D24), inbox NIC drivers (D31), and instructions to fetch
  the maker's driver from the official page on another PC.
- Note from the fact-check (verify_1 new findings): `CertGetCertificateChain`
  requires a CRL valid at the current time, and `WTD_CACHE_ONLY_URL_RETRIEVAL`
  means "use only the local cache for revocation checks". So carried CRLs
  help only while they are current, and for legacy chains whose CRL is no
  longer republished (D32), (b) may never work.

Security impact: (c) would weaken fail-closed revocation. (b) keeps it if the
CRL test passes. An imported bundle is untrusted input and is re-verified end
to end.

Effect on older hardware: (a) leaves a common legacy case (clean install,
network adapter with Code 28) only partly solved. (b) would close most of it.

Changes: Phase 5 or later (needs a Phase 4 CRL test). ARCHITECTURE 11.2
notes, 19, a new section. CONTRACTS: none in v1. New settings: none. Data
files: none.

Depends on: D24, D31, D32. Lab tests: V-2 unverifiable (revocation behaviour
for legacy chains); a carried-CRL test that no V-claim covers yet.

Evidence: CC DI-1; Synthesis section 5 D38. Fact-check: verify_1 V-2
(unverifiable), verify_1 new findings (CRL and `WTD_CACHE_ONLY_URL_RETRIEVAL`
semantics).

## D39. Signed data bundle and metadata freshness [approved]

Question: Where should the app keep the data that legacy support needs (ID
databases, blocklists, EOL facts, signer pins, root pins), and how does it warn
when that data or vendor metadata is stale?

Options:
(a) Data scattered in code without dates. No pipeline; users cannot tell how old the data is.
(b) One signed data bundle per release, with dated sources and freshness checks. Visible dates and one review point; a release pipeline to maintain.

Recommendation: (b).
- Contents: ID databases (D25), the reviewed LOLDrivers snapshot (D27), EOL
  knowledge (D36), historical signer pins (D35), Microsoft root pins and the
  SHA-1 kill switch (D32), the Catalog label map (D22), known
  memory-integrity-incompatible drivers (D28), Microsoft framework
  co-installer names (D26). Each with source, version and date in About.
- Changed after the fact-check (V-6, corrected): Microsoft's block rules are
  not in the bundle until a legal review clears redistribution. The app
  fetches them from `download.microsoft.com` (D27) and records version and
  hash.
- Freshness (ideas from The Update Framework): record per source the last
  seen catalog timestamp and version; warn when vendor metadata goes backwards
  or is older than a threshold; show "data as of" in candidate details.
- Changed after the fact-check (V-18, corrected): base the blocklist warning
  on "a newer upstream version exists" (Download Center version and date), not
  on absolute age. A 120-day threshold would fire on a fresh build today,
  because the upstream list has not changed since 2026-05-14. Optionally use
  KB release notes as a second signal.
- No runtime fetching from non-vendor hosts. A named owner reviews each bundle
  update.

Security impact: Integrity comes from the signed MSI (D11). Partial defence
against freeze and mix-and-match attacks on unsigned vendor metadata (Lenovo
XML, HP CVA). Staleness between releases is the residual risk, and it is made
visible.

Effect on older hardware: Neutral. It keeps legacy knowledge (EOL data, pins,
IDs) current per release.

Changes: Phase 3 (freshness records); Phase 4 (root pins, rule data);
Phase 5 (bundle pipeline). ARCHITECTURE 9.1, 11.1, 18, 22. CONTRACTS: data
source records for About; "data as of" on candidates. New settings: none.
Data files: the bundle itself, with licence notices.

Depends on: D11 (signed MSI), D25, D27, D32, D35, D36. Lab tests: V-6
corrected, V-18 corrected.

Evidence: LIT (The Update Framework ideas); Synthesis section 5 D39.
Fact-check: verify_3 V-6 (corrected), verify_1 V-18 (corrected).

## D40. Honest UX and minimal attack surface [approved]

Question: Which user-interface and attack-surface rules should the app add so
that it does not repeat the faults of other driver updaters?

Options:
(a) Rely on the current ARCHITECTURE 13 and 14. No new work; the rules stay implicit.
(b) Add explicit UX rules and automated attack-surface tests. Clear rules, checked in CI.

Recommendation: (b).
- Count only oracle-confirmed offers. No database-size or speed claims. No
  alarm styling for old but working drivers. No security claims unless a
  blocklist matched. No bundling, upsell or pre-ticked offers. False-alarm
  budget M7 at most 0.02.
- No listening sockets, no URI scheme handler, no browser-to-app channel;
  Tauri IPC only. The helper accepts only its typed command set. A CI test
  asserts that no app process listens after start and after a scan.
- System32-only DLL search for the app, the installer and the helper.

Security impact: Addresses the listener, exaggerated-claims and DLL-hijacking
classes seen across competitor and OEM updater CVEs, and avoids
potentially-unwanted-application classification.

Effect on older hardware: Neutral.

Changes: Phases 2-5 (CI test from Phase 2). ARCHITECTURE 13, 14, 19, 20, 22.
CONTRACTS: none. New settings: none. Data files: none.

Depends on: D43 (M7). Lab tests: none of V-1 to V-40.

Evidence: LIT and OSS (updater CVE classes); CC (claims and PUA
classifications); Synthesis I-16. Fact-check: no V-claim covers D40.

## D41. Printers and scanners [approved]

Question: Should printers and scanners follow their own rules, given
Microsoft's end of servicing for third-party printer drivers?

Options:
(a) Treat printers like other devices. Simple; can push v3/v4 drivers that Windows now avoids.
(b) Printer-specific rules. Respects Windows' print changes; more cases.

Recommendation: (b).
- Check protected print mode first; if it is on, never offer third-party print
  drivers. Whether its state can be read unelevated is [unverified] (V-39 not
  checked); if it cannot be read, treat it as "possibly on" and do not offer.
- Changed after the fact-check (V-29, corrected): Windows Ready Print driver
  ranking is a new-install policy, not a PnP rank fact, and the oracle may not
  show it. It ships in KB5095093 and later for Windows 11 24H2 (26100.8737+)
  and 25H2 (26200.8737+), in 26H1 (KB5101681) and in 26H2. For new installs
  through an IPP-capable connection, an IPP-capable printer gets the Microsoft
  IPP Class Driver even when a vendor v3/v4 driver exists. Existing installs,
  non-IPP printers and direct TCP/IP printers are unchanged. It is on by
  default and controlled by the `ConfigureWindowsReadyPrintDriverRanking`
  policy and a Settings toggle. So: read that policy; on those builds, do not
  offer vendor v3/v4 drivers for new installs of IPP-capable printers; show
  existing vendor-driver installs as unchanged. No source covers Windows 10.
- Search the Catalog by the print queue's `USBPRINT\`/`WSDPRINT\` IDs, not
  the USB VID/PID, and never by name (D22). Pre-2016 non-IPP USB printers and
  Windows 10 keep these Catalog and link-out rules.
- Host-based legacy USB printers: link out to the maker.
- Explain the end-of-servicing timeline in the printer's details
  (2026-01-15 no new third-party printer drivers on Windows Update for Windows
  11 and later, case by case; 2026-07-01 Windows Ready Print ranking;
  2027-07-01 security fixes only; existing drivers can still be installed).
- Scanners: Catalog by USB ID for WIA packages. TWAIN packages are vendor
  installers, so link out.

Security impact: Respects a Windows hardening mode and Microsoft's print
driver transition. Does not push v3/v4 drivers where Windows avoids them.

Effect on older hardware: Honest answers for legacy printers on Windows 11,
which often have no third-party path. Legacy scanners such as the LiDE 100
are reachable through D23.

Changes: Phase 3 (ID rules in the Catalog planner); Phase 5 (print checks and
wording). ARCHITECTURE 8.1 (print queue IDs), 8.4 (print policy reads), 9.2,
10.6, 19. CONTRACTS: printer-specific status text. New settings: none. Data
files: none.

Depends on: D1 (narrowed for printers), D22, D23. Lab tests: V-29 corrected
(record the driver chosen at first install as well as the oracle ranks), V-39
not checked.

Evidence: MSL 7; CMP (LiDE 100). Fact-check: verify_5 V-29 (corrected),
verify_5 new findings (Windows Ready Print CSP and ADMX).

## D42. Health check after install (problem codes plus CodeIntegrity evidence) [approved]

Question: How should the app confirm, after an install, that the new driver
actually loaded and was not blocked by Windows?

Options:
(a) Keep 12.1 step 9 (problem codes only). Simple; misses code integrity blocks.
(b) Add CodeIntegrity evidence and a check after the next restart. Catches blocks that static checks miss; event fields are partly undocumented.

Recommendation: (b), with event handling corrected.
- After install and again after the next restart, check the device's problem
  code and read `Microsoft-Windows-CodeIntegrity/Operational` events since the
  job start.
- Changed after the fact-check (V-16, corrected): only 3076 (audit) and 3077
  (enforced block) are documented to name the driver (EventData "File Name")
  and carry a Policy ID; attribute them by both. Treat 3087 and 3111 as
  candidate memory-integrity evidence whose fields must be learned in the lab.
  Label 3074 "page-hash failure", not "incompatible with memory integrity".
  Parse field names per event ID (3004 and 3033 use `FileNameBuffer` and
  `ProcessNameBuffer`). Correlate by time window, device problem code and the
  3089 Correlation ActivityID, not by file name alone.
- The log is circular at about 1 MiB, so copy the evidence into history right
  away. Unelevated reading is verified on one Windows 11 build 26300 PC only;
  confirm it on Windows 10 22H2 and Windows 11 24H2/25H2.
- On failure: explain ("blocked by Windows code integrity") and offer
  rollback. For D23 installs, propose rollback automatically. Record the
  evidence in history.
- Never change code integrity policy.

Security impact: Catches what static checks miss. Changes nothing in Windows'
policy.

Effect on older hardware: Makes the D23 opt-in safer, which is what justifies
offering E3 candidates at all.

Changes: Phase 4. ARCHITECTURE 12.1 (step 9), 12.4, 12.5, 16, 19. CONTRACTS:
health-check evidence in history entries. New settings: none. Data files:
event ID map (D39).

Depends on: D23, D28, D29, D44. Lab tests: V-16 corrected.

Evidence: MI 5.7; LIT B5-B6; Synthesis C-15. Fact-check: verify_1 V-16
(corrected), verify_1 new findings (channel ACL and log size, observed on one
PC).

## D43. Benchmark harness and targets [approved]

Question: How will the project measure legacy coverage and safety, and
compare the app with Windows alone and with other tools?

Options:
(a) Only the end-to-end VM checklist of ARCHITECTURE 20. Little work; no comparative numbers.
(b) A comparative benchmark with Windows' own ranking as ground truth. Real numbers per age stratum; a lab to build.

Recommendation: (b).
- Corpus in `bench/` as JSON lines (IDs, class, bus, vendor status, newest
  official driver date, expected outcome E0-E6, host OS, tier, source of each
  fact). T4 about 400 IDs; T1/T2 at least 150 cases; seeded stratified
  sampling with a published seed. Tiers: T0 development PC (app only), T1
  physical legacy bench, T2 VMs with emulated devices, T3 synthetic devnodes,
  T4 source-only lookups.
- Ground truth: in a disposable VM, stage pooled candidates with
  `pnputil /add-driver` (no `/install`) and read ranks with
  `pnputil /enum-devices /instanceid <id> /drivers` (`/drivers` needs
  Windows 10 2004 or later). `/deviceids` and `/bus` need Windows 11 21H2, so
  on Windows 10 read IDs through CfgMgr32/SetupAPI (V-15).
- Arms: Windows alone (inbox, automatic WU, optional WU), the app, the app
  plus vendor sources, and competitors only in disposable VMs after the user
  approves each download. Scan-only, install and rollback arms.
- Metrics M1-M15 and harm events H1-H10; Wilson intervals, exact zero-event
  bounds, McNemar tests; strata by driver age, class, vendor status, bus, ID
  specificity, expected outcome, host OS and memory integrity state.
- Targets: H1-H10 zero over at least 300 installs (upper bound under 1%);
  precision at least 0.98 with Wilson lower bound at least 0.95 (about 200
  offers); coverage not below the Windows baseline in any age stratum, at
  least 0.90 of the ceiling, and better than the best competitor on 2015 or
  earlier strata (McNemar p < 0.05); M5 at least 0.9 of reachable Code 28
  cases; M6 at least 95% optimal; M7 at most 0.02; M14 identical over 3
  scans; M15 100%; T_inv p95 at most 1 s; T_first p95 at most 20 s; warm
  re-scan at most 5 s; at most 10 MB cold and 1 MB warm; at most 4
  interactions plus 1 UAC prompt.
- Changed after the fact-check (V-21, unverifiable): the target "T_scan p95
  at most 120 s for 50 devices" assumes Catalog concurrency 2, which has no
  documented allowance. Keep it provisional until a lab soak test, and also
  report T_scan at concurrency 1.
- These targets are proposals from the synthesis; no external standard sets
  them.

Security impact: Lab only. No competitor software on the development PC; no
third-party driver packs in the app's pipeline; T0 device IDs never
published; EULAs reviewed before naming results.

Effect on older hardware: Measures legacy coverage per age stratum and host
OS. It drives the D33 revisit, the D23 defaults and any coverage claim for
D35.

Changes: Phase 3 (T3/T4 ground truth, matching regression); Phase 4 (install
arms, harm gates); Phase 5 (head-to-head runs, release gates). ARCHITECTURE
20, 23, new `bench/` folder. CONTRACTS: none. New settings: `--bench` switch
(D37). Data files: the corpus.

Depends on: D30 (E0-E6), D33, D37, D44. Lab tests: V-21 unverifiable, V-15
confirmed, V-26 unverifiable (OEM yield), V-27 unverifiable (blocklist cost).

Evidence: BEN 2.2, 8.3-8.7; critic_synthesis.md section 6. Fact-check:
verify_1 V-21 (unverifiable), verify_2 V-15 (confirmed), verify_2 new
findings (pnputil switch versions).

## D44. Host-OS scope and test matrix [approved]

Question: Which Windows versions must the app treat as first-class, given
that old PCs run Windows 10 and old peripherals run in new Windows 11 PCs?

Options:
(a) Test mainly on the newest Windows 11. Less lab work; misses Windows 10 behaviour where most old PCs are.
(b) Treat Windows 10 22H2 x64 and the serviced Windows 11 releases x64 as first-class. More lab work; matches where old hardware runs.

Recommendation: (b), with the Windows 11 list corrected.
- Changed after the fact-check (V-33 corrected; verify_4 new findings):
  Windows 10 consumer ESU runs through 2027-10-12 (Microsoft extended it on
  2026-06-25); commercial ESU can run a third year, and IoT Enterprise LTSC
  2021 is supported until January 2032. No source links ESU to driver
  servicing. Keep Windows 10 22H2 first-class through at least 2027-10-12.
- Changed after the fact-check (verify_4 new findings): the synthesis matrix
  (Windows 11 24H2 and 25H2) is outdated. Windows 11 24H2 Home/Pro servicing
  ended 2026-10-13; 25H2 runs to 2027-10-12; 26H2 runs 2026-09-29 to
  2028-10-09; 26H1 runs 2026-02-10 to 2028-03-14. Matrix: Windows 10 22H2
  (Secure Boot on; memory integrity off and on; with and without ESU);
  Windows 11 25H2 and 26H2 (cross-signed policy in audit and enforced; memory
  integrity on and off); 24H2 Enterprise/Education only; the physical T1
  bench.
- Messages per OS: cross-signed policy warnings only on Windows 11 24H2 and
  later (V-10); WDDM 1.x caution only on Windows 11 (V-7).
- Review the Windows 10 and Windows 11 lifecycle dates before each release.

Security impact: Tests catch OS-specific trust and code integrity behaviour
(D32, D28, D29) before users do.

Effect on older hardware: Matches where old hardware runs: old PCs mostly on
Windows 10 22H2, old peripherals in new Windows 11 PCs.

Changes: Phases 2-5. ARCHITECTURE 19, 20, 23, 24. CONTRACTS: none. New
settings: none. Data files: none.

Depends on: D28, D29, D32, D33, D43. Lab tests: V-33 corrected, V-10
corrected, V-7 unverifiable, V-4 unverifiable.

Evidence: Synthesis I-8. Fact-check: verify_6 V-33 (corrected), verify_6
new findings N-1 to N-4, verify_4 new findings (Windows 11 lifecycle).

## D45. Assistant powered by the Claude API [approved by the user, 2026-12-15]

Question: Should the app have an assistant that helps with research,
installs and problems, using the user's own Anthropic API key?

The user asked for it and supplies the key.

Decision:
- **Model and API.** Claude Opus 5.5 (`claude-opus-5-5`) through the
  Anthropic Messages API, called by the backend over HTTPS.
  - There is no Rust SDK, so `dm-assistant` builds the requests itself.
  - It streams, uses adaptive thinking at effort `medium`, and caches the
    prompt.
  - It opts into server-side fallbacks for refusals (`fallbacks: "default"`).
  - History is append-only, so thinking blocks stay valid.
  - The webview never talks to the API, so the CSP is unchanged.
  - Managed Agents was not chosen. The tools read this PC, so they must run
    in the app, and conversations should not be stored on Anthropic's side.
- **Key.** Stored in the user's Windows Credential Manager, per user and not
  roaming. It never goes into `settings.json`, logs, errors, IPC responses or
  the webview's state after it is saved.
- **Network.** One new allow-list row, `api.anthropic.com`, with the new
  purpose `assistant`. No source can use it.
- **Consent.** Off by default. Settings lists what is sent before the user
  turns it on (as D14 does for sources).
- **Read-only.** The assistant's tools only read:
  - system summary and device list;
  - device details with candidates;
  - history;
  - recent log lines.

  The one action is `suggest_plan`, which shows the user a button. The button
  opens the normal plan and confirmation (ARCHITECTURE 10), and then the
  helper's own dialog and UAC. The assistant never plans, installs, rolls back
  or changes a setting.
- **Privacy.** Device instance IDs, the user name, the computer name and
  profile paths are never sent. Tools refer to devices and candidates by
  short per-conversation references.
- **Web research.** Optional and on by default. It uses Anthropic's
  server-side web search and web fetch tools.
- **Untrusted content.** Tool results and web pages are treated as untrusted
  data. A prompt injection can at most produce a wrong suggestion, which the
  plan, signature and rank checks still gate.
- **No persistence.** Conversations live in memory only.

Security impact:
- One new outbound host, contacted only when the user has turned the
  assistant on and stored a key.
- No new elevated path: the assistant cannot reach the helper except through
  a plan the user confirms.
- The key is a secret at rest, protected by the user's Credential Manager.

Changes: ARCHITECTURE 25, phase plan row 6; CONTRACTS (assistant types,
`HostPurpose::Assistant`, `SecretStore`, six commands); allow-list.

## Questions for the user

Only decisions whose recommendation is a real trade-off are listed. Each
question gives the recommended answer.

1. D33. Keep D8 unchanged, so that an old device whose only official driver
   is vendor-signed gets an explanation and a link to the maker instead of an
   install, even on Windows 10 where Windows itself would load that driver?
   Recommended: yes, keep D8; revisit only if the benchmark shows more than an
   agreed share (proposal: 5%) of reachable legacy cases are affected.
2. D32. Trust Windows 7/8-era WHQL catalogs signed under the two expired
   Microsoft roots, with revocation still fail closed, and enable legacy
   installs only after the first Phase 4 lab test passes? Recommended: yes.
   Accepting "revocation unknown" for these chains (option c) is not
   recommended; if the lab shows the old CRL is stale, it comes back to you
   as a separate question.
3. D23. Offer Microsoft-signed packages built for Windows 7/8/8.1 when
   nothing newer exists, only as a flagged, per-device opt-in that is never
   part of a batch? Recommended: yes.
4. D38. Leave offline transfer (fetching drivers on another PC) out of v1?
   Recommended: yes; a PC without a network driver gets the Driver Store,
   Windows.old, inbox drivers and instructions instead.
5. D25. Bundle pci.ids and usb.ids under their BSD-3-Clause option for
   offline device names, and add pnp.ids only after a legal review of its
   XFree86 option? The build would fetch these files from non-vendor hosts
   (`pci-ids.ucw.cz`, `usb-ids.gowdy.us`); the app never contacts them and
   uses them only for display names. Is that reading of "official vendor
   domains only" acceptable? Recommended: yes; leave pnp.ids out if the
   review is not done.
6. D27. Have the app fetch Microsoft's vulnerable driver block rules from
   `download.microsoft.com` (a new allow-list host) instead of bundling them,
   because Microsoft publishes no redistribution terms; and bundle a reviewed
   LOLDrivers snapshot (a community list, fetched at build time only) used
   only to block? A match is a hard block with no override, and a few real
   device drivers are on LOLDrivers (for example a Realtek card-reader
   driver; a heuristic, partially verified pass), so a few old devices get
   an explanation instead of an install.
   Recommended: yes to both.
7. D24. Allow folders the user picks (and `DevicePath`) as an opt-in local
   source, with the same WHQL catalog check as downloads, even though the
   app cannot know where those files came from? Recommended: yes, opt-in
   only, labelled "origin unknown".
8. D26. Refuse, in v1, packages that register a class co-installer (code that
   runs at every later install in that device class), rather than only asking
   for consent? Recommended: yes, refuse in v1.
9. D35. Add `dl.dell.com` to the allow-list as an official alias of
   `downloads.dell.com`? The fact-check recommends it: on 2026-12-10 a HEAD
   request got the same catalog from both hosts, and a Dell KB documents the
   swap. 9.10 excluded it for returning 403 to non-browser clients, and full
   downloads were not re-tested. Recommended: not now; use
   `downloads.dell.com` only, and decide in Phase 5 after a non-browser
   download test.
10. D28. Block a memory-integrity-incompatible driver when memory integrity
    is running, and only warn (with acknowledgement) when it is off or its
    state is unknown? Recommended: yes; boot-critical incompatible drivers
    are blocked in every state.
