# Synthesis: finding drivers for older hardware safely, and doing better than other tools

Critic and synthesizer report for Driver Manager (Tauri 2, Rust, React; Windows 10/11 x64).
Written 2026-12-10. Inputs: `docs/SPEC.md`, `docs/ARCHITECTURE.md` (decision table D1-D21,
sections 3, 8-13, 15, 17-24), `docs/CONTRACTS.md` (enums), the seven 2026-12-07 research notes in
`docs/research/`, and the eight 2026-12-08 track reports in this folder:

| Short name | File | Focus |
| --- | --- | --- |
| LIT | `literature_review.md` | 50-source literature review (reliability, BYOVD, updater security, evaluation) |
| MSL | `microsoft_legacy.md` | Catalog depth and behaviour, Windows Update rules, signatures, run-time blockers, removed models, inbox fallbacks |
| OEM | `oem_legacy.md` | OEM and motherboard sources for old models; local sources |
| CMP | `component_legacy.md` | Chip and peripheral vendors, 41 public legacy IDs, inbox/class fallbacks |
| CC | `competitors_commercial.md` | 18 commercial and freeware updaters |
| OSS | `competitors_oss_vendor.md` | SDIO, open-source tools, Microsoft enterprise channels, OEM/chip-vendor updaters |
| MI | `matching_identification.md` | ID matching, INF decorations (29-case test), naming, local sources, pre-screens, "why no driver" |
| BEN | `benchmark_methodology.md` | Metrics, ground truth, corpora, statistics, measured latencies, targets |

Note on numbering: the task text places the decision table in ARCHITECTURE section 2. In the file
it is section 1 ("Decisions needed before Phase 2"); section 2 lists spec deviations. New decisions
below continue the D-numbering at D22, in the style of section 1.

## 0. Method and evidence tags

- I read SPEC.md in full, the ARCHITECTURE decision texts D1-D21 and sections 3, 8-13, 15 and
  17-24, the CONTRACTS enums (`RiskFlag`, `SignatureKind`, `TrustTier`, `ErrorCode`, `Verdict`,
  `InstallMethod`, `SourceId`), the relevant parts of the seven earlier research notes, and the
  summaries, corrections, design implications and claims of all eight track reports.
- I re-checked seven high-impact or time-sensitive points myself on 2026-12-10 (section 9):
  the HVCI event IDs (3087 versus 3111), the HVCI auto-enable hardware floor, Windows 11 minimum
  requirements, the Windows 10 consumer ESU end date, the host behind `aka.ms/VulnerableDriverBlockList`
  (headers only, no archive downloaded), Microsoft's statement on SHA-1 driver signatures, and the
  status of INF co-installers (a topic none of the eight reports covered).
- No executables, archives, driver packages or catalogs were downloaded; no software was run; no
  hardware IDs of this PC were sent anywhere.
- Tags: **verified** (confirmed in a primary source a report or I opened), **partially_verified**,
  **unverified**, **contradicted** (sources disagree; the entry says which side the evidence favours).
  "Observed" means a live or local measurement on one machine or day, not a vendor guarantee.

## 1. Summary

1. **The Microsoft Update Catalog is the main official archive for pre-2016 hardware, and its
   undocumented mechanics decide how much of it the app can reach.** Results come newest first,
   only the newest 1000 are reachable by paging, specific IDs do not fall back to generic ones, the
   architecture is only on the details page, and Windows 8.1 packages expanded to Windows 10 keep
   their old dates. A query planner with an ID ladder, OS-label partitions and a details-page gate
   (D22) is the single largest coverage lever that stays inside the spec.
2. **For old packages, Windows' rank (D1) is necessary but not sufficient.** The oracle ranked an INF
   that cannot install on x64, and it cannot see removed driver models, HVCI incompatibility or
   known-vulnerable drivers. Pre-screens (D26-D28) must run in the app and again in the elevated
   helper, or the helper can be used to install a vulnerable but WHQL-signed driver.
3. **One question gates the whole legacy path:** whether Windows 7/8-era SHA-1 WHQL catalogs that
   chain to expired Microsoft roots pass the app's own verification (pinned roots, fail-closed
   revocation) and load on Windows 11 24H2/25H2. As written, ARCHITECTURE 11.2 may reject all of
   them. D32 makes this the first Phase 4 lab test.
4. **D8 should not change** (D33). Windows 11 24H2+ is removing trust from cross-signed drivers,
   old vendor-signed drivers are the main BYOVD supply, and most legacy devices already have a
   Microsoft-signed path (37 of 41 public test IDs). The cost is stated: devices whose only official
   driver is vendor-signed are explained and linked, not installed.
5. **The old-hardware population is split.** Old PCs mostly run Windows 10 22H2 (consumer ESU now
   runs to 2027-10-12, checked 2026-12-10), where the cross-signed removal does not apply and the
   blocklist is enforced by default only with HVCI, Smart App Control or S mode. Old peripherals in
   new Windows 11 PCs meet HVCI auto-enable, the default blocklist and the cross-signed removal.
   Tests, messages and benchmark strata must separate the two.
6. **Inbox and class drivers are first-class answers** (24 of 41 test devices work with them), and
   Windows Update's Optional drivers are hidden by Windows itself since 2004. Surfacing both, plus
   explaining "why no driver" with evidence (D30), is where the app beats every surveyed tool: none
   documents such a classification.
7. **Competitors' legacy coverage comes from methods the spec forbids** (mirrors, harvested packages,
   "alternative" drivers, force install, vendor-only signatures, unverified community packs). No
   independent test measures precision or harm. The winnable ground is precision, safety and
   explanation, proven by a benchmark that uses Windows' own ranking as ground truth (D43).
8. **Performance needs a different shape, not a bigger timeout.** One Catalog search plus one details
   page costs about 5.6 s at the medians, so the 2-minute per-source timeout covers about 21 devices.
   Per-device streaming, priorities, caching, polite concurrency and gated oracle calls (D37) are
   required to be competitive.

## 2. Cross-cutting insights

Each insight names its supporting reports and evidence status.

**I-1. The Catalog is the deepest official archive for pre-2016 hardware, often the only one left.**
Vendors removed or never published Windows 10/11 downloads (Intel removed 7th-10th Gen graphics
drivers older than 31.0.101.2141 and Arc drivers older than 32.0.101.6987 in April 2026; Intel
7260/3160 are EOL with no drivers; AMD says Radeon HD 2000-4000 drivers for Windows 8.1/10 come only
through Windows Update). The Catalog still holds entries dated 2003-2017 for 12 of 15 legacy IDs,
826 entries (2009-2017) for one 2009 Wi-Fi chip, and Windows 10-labelled AMD64 WHQL packages for
GPUs from 2006-2010 (GMA 945 WDDM 1.0, 4 Series WDDM 1.1, HD 4800, GeForce 8600/8800 GT).
Sources: MSL 2.1, CMP 0 and XC-3/XC-14, LIT A1. Status: verified (live observations 2026-12-08,
one snapshot); vendor removals verified for Intel and NVIDIA, partially verified for AMD.

**I-2. Catalog mechanics, not the 1000 cap, decide reach.** Observed and undocumented: newest-first
order (55 of 55 lists), the reachable window is the newest 1000 rows (ALC662 page 40 ends in 2014),
quoted product phrases narrow results ("Windows 7": 96, "Windows 8.1 and later drivers": 17,
"Vista": 62 for ALC662), no specific-to-generic fallback (a synthetic `SUBSYS_00000000` query gave 0
against 316), shorter IDs match longer ones, architecture only on the details page with X86/AMD64
twins under one title, Version "n/a" in listings, a two-space separator inside product names, and
false matches from name search (LaserJet 1020 versus LaserJet Tank 1020). Synthesis inference:
because expanded Windows 8.1 packages keep their 2012-2013 dates under Windows 10 labels (MSL W3),
they can fall outside the newest-1000 window of a busy ID, so OS-label partitions, not paging, are
the way to reach them. Sources: MSL 2.2-2.4 and W3, CMP XC-15, BEN 8.1. Status: verified (observed);
the window inference is partially verified.

**I-3. VEN&DEV matching is a trap for old hardware.** A Catalog search for AMD PCnet
`PCI\VEN_1022&DEV_2000` returned 173 rows, all 25 on page 1 Allied Telesis packages; 4 of 5 details
pages inspected listed only another OEM's SUBSYS ID, and Windows never matches a different SUBSYS.
VirtualBox documents no 64-bit PCnet driver, so the correct answer is "no official driver". An
exact-ID gate on the details page (device's own hardware or compatible IDs against `driverhwIDs`)
must run before a draft is shown, and such traps belong in the benchmark. Sources: BEN F02/F03,
MI 2.2-2.3, MSL S4 and C3. Status: verified.

**I-4. INF decorations and Windows decide applicability, not OS labels, OSAttr or DriverVer
dates.** On build 26200 x64: `NTamd64` and `NTamd64.5.2`-`6.3` apply forward to 10/11; undecorated,
`NT` and `NT.6.1` sections are x86-only (contradicting Learn "Combining platform extensions");
an empty newer section excludes; build suffixes are numeric minimums; `NTamd64.11.0` never
applies. Catalog `OSAttr` is not a gate (397 of 403 local catalogs contain `2:10.0`; the other six
work). DriverVer dates are meaningless as age (inbox INFs dated 2006, Intel chipset INFs dated 1968).
So ARCHITECTURE 10.2 item 2 must not exclude by source OS labels. Sources: MI 2.4-2.5, LIT A2,
CMP XC-16, MSL C2. Status: verified locally on one build; Learn contradicted.

**I-5. The SetupAPI oracle (D1) is necessary but not sufficient for old packages.** It returned a
driver node (rank `0x80FF2005`) for an INF whose amd64 Models section points to an x86-only install
section (case ZB). It cannot see removed driver models (XDDM, NDIS 5.x, filter intermediate), PE
machine type, HVCI incompatibility or blocklisting. Pre-screens are needed around it (D26-D28).
A further blind spot found while writing this synthesis: older INF packages can register
co-installer DLLs, which SetupAPI calls for each device-installation request. Microsoft Learn
(previous-versions pages, updated 2025-06-20) says the feature is "not supported" and that packages
containing it "will no longer receive a Microsoft signature", but packages signed earlier exist. If
Windows 10/11 still call them, an `InfPackage` install of such a package runs vendor code during
installation without the `RunsVendorCode` consent that ARCHITECTURE T10 requires for other vendor
code (claim V-38).
Sources: MI 1a, 2.6, 5.1-5.8; MSL 2.5 (C1-C10); LIT D2; Learn co-installer pages (checked
2026-12-10). Status: verified for case ZB and the rules; the XDDM and NDIS 5.x import heuristics are
partially verified; co-installer execution on Windows 10/11 is unverified.

**I-6. Trust in Windows 7/8-era WHQL catalogs is the gate for the whole legacy path.** These
catalogs are SHA-1 and chain to roots that expired in 2020-2021 (Microsoft Root Authority; Microsoft
Root Certificate Authority, via Microsoft Windows Hardware Compatibility PCA, expired 2020-06-05).
KB 293781 says expired, unrevoked roots validate anything signed before expiry. Locally, a 2016
SHA-1 WHQL catalog validated at its timestamp time, its CRL is still served, and at the current time
it shows `NotTimeValid` with no revocation flags. Microsoft Learn says "SHA1 deprecation does not
apply to drivers" and that a package for Windows 10, 8.1, 8 and 7 "can have a single SHA1
signature" (checked 2026-12-10); the KMCS table lists "SHA2" for 1607+ with Secure Boot.
ARCHITECTURE 11.2 pins roots "collected from real WHQL catalogs in Phase 4" and fails closed on
unknown or offline revocation, so it may reject every such catalog. Sources: MSL G4-G10, C6, R4;
CMP XC-4, XC-12; OEM SIGN-L1; Learn "Signing a Driver for Public Release" (updated 2025-04-14).
Status: partially verified; end-to-end acceptance and kernel load are unverified.

**I-7. 2026 platform policy shrinks what old drivers can load, which makes D8 cheap to keep and the
pre-screens mandatory.** Cross-signed trust removal on Windows 11 24H2/25H2/26H1 and Server 2025
(evaluation 250 h plus 3 restarts; unpublished allow list; turn-off path through CiTool from July
2026); memory integrity auto-enabled on eligible existing Windows 11 devices from October 2026; the
vulnerable-driver blocklist on by default since the Windows 11 2022 update; Smart App Control
re-enablable without reinstall; protected print mode removing third-party print drivers; the IPP
class driver preferred from 2026-07-01. Windows 10 and attestation signing are not addressed by the
cross-signed text. Sources: MSL G9 and 6.1-7; CMP XC-5, XC-9; MI 5.6; LIT B5. Status: verified for
the policies; effects on specific legacy drivers unverified.

**I-8. The old-hardware population is split between old PCs on Windows 10 and old peripherals on
Windows 11.** Windows 11 requires TPM 2.0, UEFI with Secure Boot capability, a "compatible" 64-bit
CPU and a DirectX 12 GPU "with WDDM 2.0 driver" (checked 2026-12-10). Memory integrity auto-enables
only above a hardware floor (Intel 8th generation or later, AMD Zen 2 or later, 8 GB RAM, SSD of at
least 64 GB; OEM enablement page, updated 2026-06-12). Windows 10 consumer ESU now runs to
2027-10-12 (ESU page, checked 2026-12-10). So most pre-2017 PCs are on Windows 10, where the
cross-signed removal does not apply and the OS blocklist is enforced by default only with HVCI,
Smart App Control or S mode (MSL 6.2), while old PCI/PCIe cards and USB devices in new PCs face all
2026 controls. Legacy GPUs with WDDM 1.x drivers are below Windows 11's stated graphics minimum.
Sources: my checks (section 9), MSL 6.1-6.2 and 11, BEN F07. Status: requirements verified; the
population split is an inference.

**I-9. Old signed drivers are the main BYOVD supply; WHQL is not proof of safety, and the
elevated helper must not become an install broker.** Eclypsium (over 40 drivers from at least 20
vendors), POPKORN (38 bugs in 27 of 212 signed drivers), Carbon Black (34 drivers, 237 hashes), Dell
dbutil CVE-2021-21551 (CISA KEV). Microsoft's list is deliberately incomplete and its cadence is
disputed (I-C2). Check Point saw more than 2,500 validly signed variants made by editing bytes that
Authenticode excludes; matching on the Authenticode (PE image) hash, which equals the catalog member
hash the pipeline already computes in 11.2 step 8, catches such variants, while file hashes do not.
LOLDrivers lists 719 entries with Authentihash SHA-256 for 2,369 samples. Design inference: unless
the helper enforces the screen on its staged copy, same-user malware can ask it to install a
vulnerable WHQL driver, gated only by the D21 dialog. Sources: LIT B2-B4, MI 5.4-5.5, MSL 6.2.
Status: verified facts; the hash equality needs a parity test; the broker risk is a design inference.

**I-10. Inbox and class drivers are first-class answers, and Windows hides its own Optional
drivers.** In the 41-ID set, 14 devices have an inbox driver by exact ID (Microsoft-republished
vendor INFs such as `netrtl64`, `netbc63a`, `netathrx`, many SUBSYS-limited) and 10 a class driver;
`DEVPKEY_Device_GenericDriverInstalled` separates generic class drivers from device-specific ones.
ARCHITECTURE's `driver.inbox` mixes the two, and D17 covers only keyboards and mice. Since
Windows 10 2004, Manual drivers appear only under Optional updates and Device Manager searches only
the local machine, so surfacing WU Optional drivers for devices on generic drivers or Basic Display
is a real gain over Windows' own UX. Sources: CMP XC-13, Part C; MSL W5, 8.1-8.3; MI R1; LIT D3.
Status: verified.

**I-11. Windows Update is the best quality signal available without telemetry, and the authority
on expiry.** Drivers are offered forward; only Windows 8.1 drivers can be expanded to Windows 10;
Windows 7-only packages never are; CHID targeting, gradual rollout with pauses and expiry, and
Cloud-Initiated Driver Recovery sit behind WU offers. Microsoft expired a first batch of "legacy
drivers that have newer replacements" on 2026-02-23, publishes no list, and has not said whether
expired drivers stay in the Catalog. Catalog-only legacy finds lack this gate: flag them, never
auto-select them, and never resurrect an expired WU driver by default. Sources: MSL W1-W9 and
section 4; CMP XC-1; CC 4.6; BEN F11. Status: rules verified; WU's current offers on Windows 11
for legacy devices unverified (no WUA scan was run, for privacy).

**I-12. OEM legacy sources are deep but fragile, and they break the 2026-12-07 assumptions.**
Lenovo per-machine-type catalogs exist for WinXP, WinVista, Win7, Win8, Win10 and Win11 (Win81 is
404), with 42-55 Win7 packages per 2007-2010 ThinkPad, but 66 of 81 legacy `<CRC>` values are SHA-1
and 32 of 41 legacy descriptors are unsigned; System Update EOL is reported as 2027-03-31. Dell's KB
still lists XP-8.1 driver packs (latest only, MD5, HTTP/FTP base locations) and a static archive
marked for retirement still serves superseded CABs. HP has Windows 10 references for 36 of 82 older
business platforms and none for 2011-2012 notebooks. ASUS legacy pages have no hashes and include
non-WHQL drivers. How many old OEM packages contain WHQL INFs is unknown. Sources: OEM 1-3, 3.14.
Status: verified observations; Lenovo EOL dates partially verified; WHQL share unknown.

**I-13. Chip vendors are mostly a dead end for legacy hardware, with one useful twist.** NVIDIA's
undocumented lookup returns nothing for Tesla and Fermi with `dch=1` (the ARCHITECTURE 9.7
setting); `dch=0` returns 342.01 and 391.35, four of five `DownloadURL`s are `http://`. The Catalog
carries the same final branches as WHQL INF packages (8800 GT 21.21.13.4201 = 342.01; GTX 580
23.21.13.9135 = 391.35), which install as `InfPackage` without the D5 `VendorInstaller` deviation.
An EOL knowledge file avoids dead link-outs. Sources: CMP CORR-1, B-1-B-3, DI-6, DI-7, DI-11.
Status: verified for NVIDIA and Intel; AMD partially verified (site unreachable).

**I-14. Competitors get legacy coverage with forbidden methods, and nobody measures accuracy.**
Self-hosted mirrors, packages harvested from users, "alternative" drivers after a waiting period,
Force install (Driver Easy, October 2026), vendor-only signatures, and SDIO's 40-79 GB community
packs (HTTP-fetched `.torrent`, `INSTALLFLAG_FORCE`, an auto-clicker for Windows warning dialogs, no
`WinVerifyTrust` call in trunk r894). No magazine, lab or academic test measured precision or harm;
heise 2024 found Norton reporting "up to date" after installing 2 of 5 drivers. Sources: CC 1, 4.4,
4.5; OSS SDIO-1-SDIO-9; BEN F12; LIT C5. Status: verified as vendor claims and source code;
accuracy claims unverified because none exist.

**I-15. Several competitor features are compatible with the spec and worth adopting.** Offline
transfer for PCs without a network driver (needs a revocation design), per-device ignore lists
(which also break the D12 loop), an all-candidates view with version choice, backup of all drivers,
progressive results, network drivers first, and a verbose candidate log. Sources: CC 5 and 7
(DI-1-DI-10); OSS 9 (A1-A14). Status: verified as vendor features.

**I-16. Updaters are high-value targets with a poor record.** Six recurring CVE classes across OEM
and third-party updaters: spoofable transport, trusting any vendor-signed file, local web servers,
privileged work on user-writable paths, DLL search-order hijacking, and vulnerable vendor kernel
drivers (ShadowHammer CVE-2025-59374 and dbutil CVE-2021-21551 are in CISA KEV; ASUS DriverHub
CVE-2025-3462/3463 and CVE-2026-1880; IObit CVE-2022-24140). Microsoft's unwanted-software criteria
(updated 2026-12-05) cover exaggerated device-health claims; Defender has `PUA:Win32/DriverPack` and
`PUA:Win32/DriverUpdate`. ARCHITECTURE covers most classes; missing are a no-listener test, a
false-alarm budget, a helper-enforced blocklist and data freshness. Sources: OSS 1, 6, 7; CC 4.1-4.3;
LIT C1, C3. Status: verified (CVE records, Microsoft criteria); the Duo 2016 study is contested
(C-14).

**I-17. Per-device Catalog lookups dominate scan time.** Search median 3.62 s (1.66-35.13 s, n=13),
details median 2.02 s (n=9), 42-131 KB per page; about 5.6 s per device, so the 2-minute per-source
timeout of ARCHITECTURE 17 covers about 21 devices serially and nothing says partial results
survive. The oracle costs 1.8 ms to 400 ms per INF (large INFs); a Driver Store search costs a
median 23.9 ms per device; WUA duration is unknown. Competitors answer in seconds from server-side
databases. Sources: BEN 8.1-8.6, MI 2.6. Status: measured on one client and day (small n); WUA
unverified.

**I-18. A credible "better than others" claim needs Windows' ranking as ground truth.** Stage
candidates with `pnputil /add-driver` (no `/install`) in a disposable VM and read Windows' own match
list and ranks with `pnputil /enum-devices /instanceid <id> /drivers`; pool candidates; score
precision first (updates are a rare positive class) with Wilson intervals and McNemar paired tests;
apply zero-harm gates; stratify by driver age; include honesty probes (devices with zero Catalog
results) and wrong-OEM traps; and always include a "Windows alone" arm (inbox, automatic WU,
Optional WU). Sources: BEN 1-5 and 9; LIT C4; MSL 10.12; CMP Part D. Status: methods verified;
targets are proposals.

**I-19. "Why no driver" explanations are the clearest differentiator.** Twelve reasons (inbox is
best, no x64 package, OS excluded, driver model removed, signature not accepted, blocked as
vulnerable, blocked by HVCI, managed by policy, OEM-targeted only, vendor archive gone, no official
source, defective or unidentified) each have a detectable evidence trail, and outcome classes E0-E6
make them testable. No surveyed tool, including Windows and SDIO, documents such a classification.
Sources: MI 6; BEN 2.2; CC DI-4; LIT design implications. Status: design built on verified signals.

**I-20. Naming and local sources are cheap, private wins.** Bundled pci.ids (v2026.12.08) and
usb.ids (v2026.11.25) under their BSD-3-Clause option, plus hwdata pnp.ids, name 1990s-2000s devices
without sending IDs anywhere (all nine spot checks present). Driver Store ranking is unprivileged and
fast; Windows.old exists for 10 days after an upgrade; OEM factory folders are undocumented and the
default `C:\` ACL lets Authenticated Users modify subfolders, so they are untrusted input. Sources:
MI 3-4, OEM LOCAL-L1-L4, LIT A7. Status: naming and store verified; Windows.old untested; factory
folders unverified.

## 3. Contradictions and how the evidence resolves them

| # | Issue | Sides | Resolution |
| --- | --- | --- | --- |
| C-1 | Catalog result order | CMP XC-3/XC-14: "results are not sorted by date"; older-only classifications are lower bounds. MSL S1/R1: 55 of 55 lists (including 43 CMP captures) are newest first | MSL wins (larger sample, includes CMP's own pages). Keep CMP's lower-bound caveat for a different reason: old-dated expanded packages can sit outside the newest-1000 window; partition queries fix it (D22) |
| C-2 | Blocklist update cadence | Microsoft Learn (ms.date 2026-05-01, updated 2026-10-08): quarterly plus monthly servicing. Check Point (2025-02-24): the auto-updated list changes once or twice a year | Unresolved as a fact. Design assumes the in-OS list can lag: ship our own snapshot (D27) and refresh per release (D39); measure the in-OS cadence (claim V-18) |
| C-3 | Who gets memory integrity by default | ranking.md Q6b and the OEM enablement page (updated 2026-06-12): new devices / "only clean installs, not upgrades". Blog (2026-08-31) and "Enable memory integrity" (ms.date 2026-10-21): expansion to eligible existing Windows 11 devices from October 2026 | Later sources win; the OEM page and ranking.md are outdated on this point. The OEM page's hardware floor probably still applies to the expansion (unverified) |
| C-4 | Undecorated and `NT.6.1` Models sections | Learn "Combining Platform Extensions" (ms.date 2022-06-15, updated 2025-03-25): used for all OSes / any platform. MI 29-case test on 26200 x64: x86 only | MI (direct observation, and consistent with ranking.md's "non-x86 targets must be decorated"). Re-test on Windows 10 22H2 and 24H2 (V-12) |
| C-5 | PCI `VEN&DEV&REV` and `VEN&DEV` | Learn "Identifiers for PCI devices" lists them as hardware IDs; observed as compatible IDs on 26200 (the page's own note says Windows 10 moved some IDs) | Use the device's real ID lists; ARCHITECTURE 10.2 item 5 must not use the Learn template, or VEN&DEV matches are mis-estimated as T=0 |
| C-6 | OEM metadata integrity | oem_sources.md LEN-2 (`<CRC>` is SHA-256), LEN-3 (descriptors XML-DSig signed), ASUS-1 (SHA-256 per file), HP-3 (CVA carries MD5/SHA-256/SHA-512). OEM: legacy X230 Win7 `<CRC>` 66 of 81 SHA-1; 32 of 41 descriptors unsigned; ASUS legacy `sha256` empty 14 of 14; pre-2016 CVAs have no hashes | Both are right for their era. ARCHITECTURE 9.4/9.5 must accept both forms (length-based CRC, missing XML-DSig normal, missing hash means "no published hash") (D35) |
| C-7 | Lenovo machine-type key | ARCHITECTURE 9.5: first 4 characters of `SystemProductName` [unverified rule]. OEM: 5-character key `20344` returns a valid catalog | Try both forms; confirm with fixtures (V-36) |
| C-8 | Dell legacy availability | Dell KB 000122176: Driver Pack Catalog keeps only the latest pack per model and OS. OEM: the static archive still serves superseded CABs (E6430: 54) | Both true at different layers. Do not build on the archive (HTML, http links, retiring with no date) |
| C-9 | NVIDIA lookup | chip_vendors.md and ARCHITECTURE 9.7: `dch=1`, HTTPS file pattern. CMP CORR-1: `dch=1` finds nothing for Tesla/Fermi; `dch=0` returns 342.01/391.35 with mostly `http://` URLs | CMP (live lookups). Add a `dch=0` retry with rewrite-or-reject, and prefer the Catalog's WHQL INF equivalents (D36) |
| C-10 | Pre-download OS exclusion | ARCHITECTURE 10.2 item 2: "Architecture or OS range that does not fit: NotApplicable". MI 2.5, LIT A2, MSL C2: down-level `NTamd64.6.x` applies forward; labels are not applicability | Exclude before download only by architecture metadata (AMD64 from the details page); exclude by OS only after INF parsing (empty section) (D22, D26) |
| C-11 | Source timeout | ARCHITECTURE 17: 2 minutes per non-WUA source. BEN 8.2: about 21 devices fit; partial drafts not defined | Budgets with partial results and streaming (D37) |
| C-12 | "No driver needed" scope | D17: keyboards and mice only. CMP XC-13, MSL 8, MI R1: many old devices are correctly served by inbox or class drivers | Generalize (D31) |
| C-13 | Completeness of verification | ARCHITECTURE 11.2 has no install-section, PE, driver-model, HVCI or vulnerable-driver step. MI case ZB, MSL C1-C10, LIT D2 show these failures are common for legacy packages | Add P1-P6 (D26-D28) |
| C-14 | Duo Labs 2016 OEM-updater study | LIT C1: PDF opened at `https://duo.com/assets/pdf/out-of-box-exploitation_oem-updaters.pdf` [verified]. OSS OEM-11: the blog URL redirects to decipher.sc and the PDF tried was an unrelated 2014 file [unverified] | LIT names the exact URL it read; accept it as verified. Low design impact: the related CVE records stand on their own |
| C-15 | Event ID for HVCI load blocks | LIT B5/B6: 3087 (from the OEM enablement page). MI 5.7: 3111 (from "Understanding App Control event IDs") | Both are right; checked 2026-12-10: the OEM page (updated 2026-06-12) says "Generally, memory integrity compatibility events have EventID=3087"; the App Control page (updated 2026-11-17) lists 3111 "didn't meet the hypervisor-protected code integrity (HVCI) policy" and 3074 (page hash failure while HVCI is on), not 3087. Watch 3087, 3111 and 3074 (D42) |
| C-16 | Elevation for `Win32_DeviceGuard` | Learn "Enable memory integrity": query from an elevated session. MI-22: works unelevated on 26200 | Practice works on one build; implement with a registry fallback and test on Windows 10 22H2 and Home editions (V-20) |
| C-17 | LowerLogoVersion | MSL G1: default "5.1" for system-defined classes. MI 2.5: local values MEDIA 5.1; USB and others 5.2; Display, Net, Unknown 6.0 | No conflict in effect: Windows 7/8.x WHQL (6.1-6.3) keeps the WHQL score in every class; XP/2003-era WHQL Display/Net catalogs would score as Authenticode. Keep pre-Vista labels excluded; read the per-class value for explanations |
| C-18 | NDIS 5.x status | MI 5.2: "deprecated in versions after Windows 7" (NDIS 6.20 page). MSL Q6: "removed in Windows 8+" (NDIS 6.30 page) | A consistent timeline; treat NDIS 5.x as not supported on 10/11. Actual load behaviour remains unverified (V-11) |
| C-19 | SHA-1 WHQL signatures for the kernel | KMCS/"Driver Signing Policy" table (ms.date 2024-08-19): 1607+ with Secure Boot, signature algorithm "SHA2". "Signing a Driver for Public Release" (updated 2025-04-14): a single SHA1 signature installs on Windows 10, 8.1, 8 and 7; "SHA1 deprecation does not apply to drivers". Local: a 2016 SHA-1 WHQL catalog is present in the driver store | Unresolved for Windows 11 24H2/25H2 kernel CI; the SHA2 column likely describes current signing, but no source says so. Lab gate (D32, V-1, V-2) |
| C-20 | Cross-signed exceptions | Learn "Driver Signing Policy" still lists the pre-2015-07-29 exceptions. Blog 4504818 v3.0 (2026-10-22): trust removed on Windows 11 24H2+ after evaluation | The blog wins for 24H2+; the Learn page is outdated there and still describes Windows 10 |
| C-21 | Catalog stop rule | BEN 8.6: stop at the first ID level whose published IDs intersect; never page capped VEN/DEV lists. MSL 10.2: query every ID; partition capped lists by OS label | Combined in D22: descend L1 to L3 only while no gated current-labelled candidate exists; partitions instead of paging, only for devices without a working device-specific driver or on request |
| C-22 | HVCI-incompatible candidates | LIT and MI: block when memory integrity runs. MSL 10.5: warn that it "may be blocked" | D28: block when running; warn with acknowledgement when off; always block BootCritical plus incompatible |
| C-23 | LOLDrivers "vulnerable" entries | MI 5.5: hard block for new installs. CC 4.7 / Avast: label only; Microsoft holds some blocks back for compatibility | D27: hard block for new installs with an explanation; warning for installed drivers; quantify the coverage cost (V-27) |
| C-24 | Offline installs | CC DI-1 and verify_install.md: cache-only revocation (`WTD_CACHE_ONLY_URL_RETRIEVAL`) with consent. ARCHITECTURE 11.2: fail closed offline | D38: no cache-only consent; carry CA-signed CRLs in the bundle if a Phase 4 test proves it works; otherwise no offline install |
| C-25 | Lenovo System Update temporary admin account | enumeration.md: it creates one for standard users. OSS U6: not in the deployment guide opened | Unverified; do not use it as design rationale until confirmed |
| C-26 | Microsoft enterprise channels | Earlier notes cite the WUfB deployment service and MDT. OSS U1/U2: docs moved to Autopatch "Programmatic controls" (Graph beta, updated 2026-11-21); MDT retired (release notes 2026-08-31) | OSS (current pages). Update references; D9 detection is unaffected |
| C-27 | Windows 10 ESU end | MSL 11: ESU terms not verified. A search snippet of Microsoft's end-of-support page: October 13, 2026 (not opened). Microsoft ESU page, opened 2026-12-10: "extended security updates through October 12, 2027" | The opened ESU page wins; keep Windows 10 22H2 x64 a first-class test target through 2027-10-12 (V-33) |
| C-28 | HTTP links on official sources | SPEC: HTTPS only. mscatalog_wua.md and D2: Microsoft serves WU content over plain HTTP; ARCHITECTURE rewrites to the HTTPS CDN host. Legacy adds NVIDIA `http://` URLs, Dell `baseLocation` HTTP/FTP, VIA and Lenovo `http://` page links | Resolved by one rewrite-or-reject rule (D36). Windows' own chain engine fetching Microsoft CRLs over `http://` is OS traffic of signed data, not an app download, so it does not breach the app's rule |
| C-29 | Root expiry date | MSL/KB 293781: Microsoft Root Certificate Authority expired 2021-05-09. CMP XC-12: NotAfter 2021-05-10 | Time-zone rendering of the same certificate (OEM SIGN-L1); pin by thumbprint, not date |
| C-30 | Minor product facts | HPIA 5.3.7 date (oem_sources.md 2026-09-08 vs a DD/MM reading, OSS U3); SDI/SDIO status (OSS SDIO-1); competitor database sizes (IObit 1M/19M/23M; Systweak thousands/7M/14M) | No design impact; never cite database sizes; never use SDI or SDIO packs |

## 4. Where the 2026-12-07 research and ARCHITECTURE are wrong, outdated or incomplete

| Document and place | Statement | Finding | Status | Decision |
| --- | --- | --- | --- | --- |
| research/mscatalog_wua.md (Catalog) | 1000 cap, `&p=N`, details fields | Missing: newest-first order and newest-1000 window, OS-label narrowing, no specific-to-generic fallback, Architecture only on details pages (X86/AMD64 twins), Version "n/a", "for testing" labels, name-search false matches, printers keyed by `USBPRINT\` IDs, latency and page sizes | extended | D22, D37 |
| research/ranking.md Q6b | Memory integrity on by default on most new devices | Expansion to eligible existing Windows 11 devices from October 2026 | outdated | D28 |
| research/ranking.md Q3a | Cites Learn "Combining Platform Extensions" | Two of its statements are wrong on x64 (C-4); the rule "non-x86 targets must be decorated" holds | contradicted in part | D26 |
| research/ranking.md Q4a | `pnputil /enum-devices /drivers` needs elevation per docs | Runs unelevated on 26200 (also `/format xml`, undocumented) | practice differs | D43 |
| research/chip_vendors.md (NVIDIA) | `dch=1` lookup; HTTPS file pattern | Covers Kepler and newer only; legacy URLs are `http://` and named differently | incomplete | D36 |
| research/chip_vendors.md (blocklist) | Page ms.date 2026-05-01; facts only | Updated 2026-10-08; Deny-rule semantics (FileName Min/Max) and the download host now known; no design section uses it | incomplete | D27 |
| research/chip_vendors.md (Intel, AMD) | Link-out to official pages | Intel removed many legacy downloads in April 2026; AMD legacy Radeon only through WU | outdated for legacy | D30, D36 |
| research/oem_sources.md LEN-1-LEN-4, HP-1, HP-3, HP-5, DELL-1-3, ASUS-1, MS-1 | Current-model findings | Legacy differences listed in C-6 to C-8; Lenovo has WinXP-Win8 keys; HP holds 10.0.1607 references; Dell KB lists XP-8.1 packs | incomplete for legacy | D35 |
| research/verify_install.md | Cache-only revocation for an explicit offline mode; pinned roots | Offline design needs a decision (D38); pinned roots must include expired Microsoft roots and judge chains at the timestamp (D32) | undecided | D32, D38 |
| research/enumeration.md | CHID normalization; Lenovo temporary admin; timings | CHID normalization still open; temporary admin unverified; single-run timings need medians and p95 | open | D43 |
| ARCHITECTURE section 3 (facts) | HVCI and cross-signed facts | Add the October 2026 HVCI expansion, the CiTool removal path, Windows 10's non-coverage, and the ESU date | outdated | D28, D29 |
| ARCHITECTURE 8.2 `driver.inbox` | INF name is not `oem<N>.inf` | Mixes generic class drivers and device-specific inbox drivers; add `GenericDriverInstalled` and Basic Display | incomplete | D31 |
| ARCHITECTURE 9.2 | Most specific ID first; details give version and IDs | No rule that the details page's IDs must intersect the device's IDs, no AMD64 gate, no plan for capped lists | missing rules | D22 |
| ARCHITECTURE 9.5 | Win11 then Win10; `<CRC>` is SHA-256; MT = 4 characters | Win8/Win7 keys exist; legacy CRC is SHA-1; 5-character keys exist | incomplete | D35 |
| ARCHITECTURE 9.7 | `dch=1` | See chip_vendors.md row | incomplete | D36 |
| ARCHITECTURE 10.2 items 2 and 5 | OS-range exclusion from metadata; estimate from ID lists | Do not exclude by OS labels; estimate from the device's real lists | wrong | D22, D26 |
| ARCHITECTURE 10.3 | Oracle "definitive" | Definitive for rank, not for applicability (case ZB) | overstated | D26 |
| ARCHITECTURE 11.2 | Steps 1-10 | No install-section, PE, driver-model, HVCI or vulnerable-driver steps; root pins may omit expired roots; chain time unspecified | incomplete | D26-D28, D32 |
| ARCHITECTURE 13.1 T10 and 11.2 step 6 | Vendor code runs only in `ExtractedInf` and `VendorInstaller` | Older INF packages may register co-installers or class installers that run during an `InfPackage` install; no step detects them | not covered | D26 |
| ARCHITECTURE 11.3 | CABs only in v1 | Legacy Surface, ASUS, Samsung packages are ZIPs: they stay link-out; the Microsoft block rules are a ZIP (handle at build time) | gap | D27, D35 |
| ARCHITECTURE 12.1 step 9 | Health check: code 52 or failing-driver codes | Add CodeIntegrity events, HVCI state and a post-reboot check | incomplete | D42 |
| ARCHITECTURE 15 rule 8, 17 | Partial results across sources; 2-minute timeout | Partial results within a source and budgets are missing | incomplete | D37 |
| ARCHITECTURE 20, 23 | VM end-to-end checklist | No comparative benchmark, legacy corpus, harm metrics or performance budgets | missing | D43 |
| ARCHITECTURE D17 | Keyboards and mice | Too narrow | incomplete | D31 |


## 5. Decisions D22 onwards

Same form as ARCHITECTURE section 1: a table, then one paragraph per decision with options, a
recommendation, the security impact, the effect on old-hardware coverage and the phases affected.
"Affects" names ARCHITECTURE sections; CONTRACTS changes are listed where needed. Phases follow
ARCHITECTURE 23: 2 hardware detection, 3 Microsoft source and matching, 4 download/verify/install/
rollback, 5 remaining sources, polish, MSI. Nothing here changes D1-D21 except where a paragraph says
so (D17 is generalized by D31; D8 is reviewed in D33 and kept).

| ID | Decision | Recommendation | Affects | Phases |
| --- | --- | --- | --- | --- |
| D22 | Catalog search across Windows generations | Query planner: ID ladder L1-L3, OS-label partitions for capped lists, details-page gate (AMD64 plus exact ID), label classifier, no name search, polite and cached | 9.2, 10.2, 17, 18; CONTRACTS `SourceReport` | 3, 5 |
| D23 | Packages built for older Windows (7, 8, 8.1, Vista) | Allowed only as flagged, per-device opt-in candidates (`BuiltForOlderWindows`), never in batch; pre-Vista never | 10.2, 10.5-10.7, 19; CONTRACTS `RiskFlag` | 3, 4 |
| D24 | Official sources already on the PC | Driver Store search; Windows.old while it exists; user-chosen folders and DevicePath as opt-in; never auto-scan factory folders; ignore recovery partitions; full pipeline for all | 9.1, 11.2, 11.3, 12.1; CONTRACTS `SourceId` | 3, 4, 5 |
| D25 | Naming devices offline | Bundle pci.ids, usb.ids (BSD-3-Clause option) and pnp.ids with versions in About; display only; no runtime lookups | 8.2, 19, 22 | 2 |
| D26 | Applicability and package pre-screens | P1 decorations, exclusion and install-section resolution; P1c co-installers; P3 PE checks; P5 removed driver models; in the app and again in the helper | 10.2, 10.3, 11.2, 12.1, 13.1; CONTRACTS | 3, 4 |
| D27 | Vulnerable-driver screen | Microsoft block rules plus a reviewed LOLDrivers snapshot, both at build time; hard block for new installs, enforced by the helper too | 11.2, 12.1, 13.1, 18, 22; CONTRACTS | 4, 5 |
| D28 | Memory integrity (HVCI) | Block incompatible binaries when memory integrity runs; warn and require acknowledgement when off; always block boot-critical ones; never suggest turning it off | 8.4, 11.2, 12.1, 19; CONTRACTS | 2, 4 |
| D29 | Risks of drivers already installed | Read-only flags: non-WHQL kernel drivers on 24H2+, blocklisted drivers, HVCI blockers; no automatic removal | 8.3, 10.6, 19 | 2, 3, 4 |
| D30 | Explaining why no driver exists | Per-device `NoDriverReason` R1-R12 with an evidence trail and a coverage record; EOL knowledge file | 10.6, 10.7, 19; CONTRACTS | 3, 4, 5 |
| D31 | Inbox and class drivers (generalizes D17) | Three inbox kinds (generic class, device-specific inbox, Basic Display) with their own wording and search policy | 8.2, 8.3, 10.6, 19; CONTRACTS | 2, 3 |
| D32 | Trust in Windows 7/8-era WHQL catalogs | Pin the expired Microsoft roots by thumbprint, evaluate at timestamp time, keep fail-closed revocation until the first Phase 4 lab test decides | 11.2, 13.1, 20, 23 | 4 |
| D33 | D8 review | Keep D8 unchanged; revisit only with benchmark data, and then only as an administrator policy for Windows 10 | D8, 11.2, 19 | 4, 5 |
| D34 | Windows Update optional drivers and expiry | Include optional (BrowseOnly) WUA offers; prefer WU-offered at equal rank; never resurrect an expired WU driver by default | 9.2, 10.5, 18, 19 | 3 |
| D35 | OEM sources for old models | Legacy-aware Lenovo, Dell and HP adapters; old hash forms as corruption checks only; historical signer pins; health checks; others link-out | 9.3-9.6, 9.10, 11.2 | 5 |
| D36 | Chip-vendor legacy rules and plain-HTTP official links | NVIDIA `dch=0` retry and Catalog-INF preference; one rewrite-to-HTTPS-or-reject rule; EOL knowledge file | 9.7, 9.8, 9.10, 11.2 | 3, 5 |
| D37 | Scan performance | Per-device streaming, budgets with partial results, priorities, caching, oracle only after screens, SetupAPI on one thread | 15, 16, 17, 18, 19 | 3 |
| D38 | Offline transfer for PCs without a network driver | Not in v1; later only with carried CRLs proven in a test; never cache-only revocation | 11.2, 19, new section | 5 or later |
| D39 | Data bundle and metadata freshness | One signed data bundle per release with dated sources; freshness and rollback warnings for vendor metadata | 9.1, 11.1, 18, 22 | 3, 4, 5 |
| D40 | Honest UX and minimal attack surface | No size or speed claims, oracle-confirmed counts only, false-alarm budget, no listeners, CI test for listeners | 13, 14, 19, 20, 22 | 2-5 |
| D41 | Printers and scanners | Protected print mode check, IPP preference, `USBPRINT\` IDs, end-of-servicing explanation | 8.1, 9.2, 10.6, 19 | 3, 5 |
| D42 | Health check after install | Problem code plus CodeIntegrity events after install and after restart; explain and offer rollback | 12.1, 12.4, 12.5, 16, 19 | 4 |
| D43 | Benchmark harness and targets | Windows' ranking as ground truth, E0-E6, M1-M15, H1-H10 gates, strata by age and host OS, published targets | 20, 23, new `bench/` | 3, 4, 5 |
| D44 | Host-OS scope and test matrix | Windows 10 22H2 and Windows 11 24H2/25H2 are both first-class; messages per OS | 19, 20, 23, 24 | 2-5 |

**D22. Catalog search across Windows generations.** The Catalog is the deepest official archive for
old devices (I-1), but its undocumented behaviour decides reach (I-2) and VEN&DEV searches return
mostly other OEMs' packages (I-3). ARCHITECTURE 9.2 queries "most specific ID first" with no
acceptance gate and no plan for capped lists, and 10.2 item 2 excludes by OS range.
Options: (a) keep 9.2 and page up to the cap; (b) a query planner; (c) add name search as a fallback.
Recommendation: (b), never (c).
- Inputs are the device's real hardware and compatible ID lists (8.2), never the Learn templates (C-5).
- Ladder: L1 the most specific hardware ID; L2 the same without `REV`; L3 PCI `VEN&DEV`, USB
  `VID&PID` or `HDAUDIO\FUNC_01&VEN&DEV`. Never class-only or vendor-only IDs (`PCI\CC_*`,
  `USB\Class_*`, `PCI\VEN_x`). Printers use the print queue's `USBPRINT\`/`WSDPRINT\` IDs (D41). No
  name search ever (MSL S6).
- Stop rule (C-21): stop at the first level that yields a candidate passing the details gate with a
  current (Windows 10/11) label. Descend further only when nothing passed, when only legacy-labelled
  candidates passed, or when the device has no driver, a problem code, a generic class driver or
  Basic Display.
- Capped lists (summary "of 1000"): do not page through them. For devices in the descend set, or when
  the user asks "search deeper", re-query with quoted partitions "Windows 11", "Windows 10",
  "Windows 8.1", "Windows 8", "Windows 7" and "Vista" until each is under the cap (MSL 10.2).
- Deduplicate by update GUID, then by title and size.
- Label classifier (MSL 10.3): `current`, `smode` (collapsed into its twin), `legacy81`, `legacy7`,
  `pre-vista`, `excluded` (server-only and "for testing"). The last two are never offered.
- Details gate before any download: Architecture AMD64; one of the device's IDs equal, as a whole
  case-insensitive string, to an entry of `driverhwIDs` (record which ID and its type and index for
  the 10.2 estimate); languages "all" or matching; record Company, Version and date. A Company that is
  neither the system manufacturer nor the chip vendor feeds R9 and `NotOfferedByWindowsUpdate`.
- Before download, exclude only by architecture and by the two never-offered label classes; OS
  applicability is decided from the INF after download (D26). This replaces 10.2 item 2.
- Politeness: at most 2 concurrent Catalog requests, default 1 until V-21 is answered; jittered
  pacing; back-off on 429 and 5xx; details only for rows that pass the label filter (proposal: the
  newest 3 per label class and ID level).
- Cache parsed results, not HTML: searches 24 h, empty results 24 h to 7 days, details by update ID
  7 days (BEN 8.6), inside the 500 MiB cap (18).
- A weekly fixture canary (V-3) watches order, cap and labels; if they change, partitions turn off
  and coverage is reported as partial.

Security impact: no new hosts and no new trust; only metadata is fetched before the gate, so fewer
wrong packages are ever downloaded. More requests carry device IDs to Microsoft, which the D14 notice
for the Catalog already covers. The adapter stays `FragileSource`.
Old-hardware coverage: the main legal gain. Reaches Windows 7/8.1-era packages outside the newest-1000
window of busy IDs, removes wrong-OEM traps (E6), and finds printer packages by the right IDs.
Phases: 3 (planner, gate, classifier, cache), 5 (printer queue IDs, canary in CI).
Evidence: behaviour [verified, observed 2026-12-08, undocumented]; window inference [partially_verified].

**D23. Packages built for older Windows.** E3 cases (BEN 2.2) exist: for the LiDE 100 scanner and
some RTL8187/RTL8139 subsystem variants, a Windows 7-era WHQL package is the only Microsoft-signed
route (MSL 10.12). OEM proposes `OlderOsPackage`, LIT `LegacyDriver`; MI 9.11 asks the policy question.
Options: (a) never offer pre-Windows 10 packages; (b) offer them like any other candidate; (c) offer
them only as flagged, per-device opt-in candidates.
Recommendation: (c).
- One new flag, `RiskFlag::BuiltForOlderWindows`, replacing both proposals. Set it when the Catalog
  label class is `legacy81` or `legacy7`, when an OEM catalog OS key is Win8 or Win7, or when the INF
  has no `NTamd64.10.0*` section and its catalog's OSAttr has no `2:10.0` entry. These are labels, not
  applicability gates (I-4).
- Never preselected, never part of "update all". Shown only after a per-device opt-in, with the
  release date, the inbox alternative and the text "Made for Windows 7/8.1, signed by Microsoft.
  Windows Update does not offer it for this Windows version" (MSL 10.7).
- Offered only when no unflagged candidate for the same device passes all checks; otherwise it
  appears only in the all-candidates view. Windows' rank still decides among offered candidates, and
  the SPEC rule (never offer a lower rank than the installed driver) holds.
- Mandatory: every D26-D28 screen, D32 trust, a dry run, D6's restore point or its explicit consent
  text naming the legacy risk, and D42's health check with a rollback offer.
- Display packages on Windows 11 carry "may not work on Windows 11" until V-7 is answered (Windows 11
  requires a WDDM 2.0 driver for its graphics minimum).
- Pre-Vista labels are never offered.

Security impact: the packages are still WHQL and still screened, but they were never tested on
Windows 10/11, and old drivers are BYOVD-prone, so D27 is mandatory for them. The opt-in limits the
blast radius to one device and one deliberate choice.
Old-hardware coverage: enables outcome class E3; without it, these devices stay on generic drivers or
none.
Phases: 3 (flag, classifier, UI), 4 (install gating).

**D24. Official sources already on the PC.** Driver Store search is unprivileged and cheap (median
23.9 ms per device, MI 4.1); Windows.old exists for 10 days after an upgrade; factory folders are
undocumented and modifiable by any authenticated user under the default `C:\` ACL (OEM LOCAL-L3).
Options: (a) none (current design); (b) Driver Store only; (c) Driver Store, Windows.old, and opt-in
folders.
Recommendation: (c).
- `SourceId::DriverStore`: search with `DI_FLAGSEX_SEARCH_PUBLISHED_INFS` for devices with no driver,
  a problem code, Basic Display or a generic driver; also lists rollback candidates. Staging proved
  only "trusted" (vendor signatures included), so D8 and D26-D28 still apply.
- `SourceId::WindowsOld`: only while `C:\Windows.old` exists; search its FileRepository with
  `DI_FLAGSEX_RECURSIVESEARCH`; copy chosen packages to the job folder; full 11.2 pipeline as for a
  download.
- `SourceId::LocalFolder`: opt-in; a folder the user picks, or the `DevicePath` entries; copied to the
  admin-only staging folder before verification; INF packages only; nothing found there is ever run.
- Never auto-scan vendor folder names (`C:\Drivers`, `C:\SWSetup`, `C:\Dell\Drivers`, `C:\eSupport`).
  Ignore recovery partitions (push-button reset is image-less on Windows 10/11, OEM LOCAL-L2).

Security impact: local content is untrusted input except the Driver Store's protected copy; copying
before verifying closes the time-of-check/time-of-use gap seen in updater CVEs (OSS V9). No network
traffic, so a privacy gain.
Old-hardware coverage: recovers drivers after a reset or hardware swap (Code 28), finds the old
OEM driver within 10 days of an upgrade, and uses driver folders users kept. Old vendor-only packages
found locally are still rejected by D8 and explained as R5.
Phases: 3 (Driver Store search), 4 (install from local sources), 5 (Windows.old and folders).

**D25. Naming devices offline.** A device without a driver often shows only "Unknown device".
Options: (a) Windows strings only; (b) bundled ID databases; (c) online lookups such as DeviceHunt.
Recommendation: (b).
- Bundle pci.ids (v2026.12.08) and usb.ids (v2026.11.25) under their BSD-3-Clause option, and hwdata
  pnp.ids for vendor prefixes (GPL-2.0-or-later or XFree86 1.0; prefer the XFree86 option; legal review
  advised). Convert at build time into a compact table; show source, version and date in About.
- Order: FriendlyName, DeviceDesc, BusReportedDeviceDesc, ID databases, class name. Label pnp.ids
  results "vendor prefix registered to ...".
- Names are display-only and never influence matching.
- No runtime lookups on third-party sites (D14). Refresh per release from `pci-ids.ucw.cz` and
  `usb-ids.gowdy.us` (the linux-usb.org HTTPS host failed on 2026-12-08).
- Vendor 0000/FFFF or a vendor unknown in all databases: R12 `Unidentified`.

Security impact: no new runtime hosts; the build script parses text from the internet, so it uses a
strict parser with size limits.
Old-hardware coverage: no new drivers, but users can recognize 1990s-2000s devices, and link-outs
name the right maker.
Phases: 2.

**D26. Applicability and package pre-screens.** The oracle accepted an INF that cannot install on x64
(case ZB) and cannot see removed driver models, PE types or co-installers (I-5). ARCHITECTURE 11.2
has no step for them.
Options: (a) rely on the oracle (11.2 step 10); (b) pre-screens in the app only; (c) pre-screens in
the app and again in the helper on its staged copy.
Recommendation: (c), in this order, cheapest first: P0 (D22 gate), P1, P1c, P2 (11.2 step 7),
P3, P4 (D27), P5, P6 (D28), P7 (oracle).
- P1: resolve the Models section for amd64 on the running build (`SetupDiGetActualModelsSectionW`,
  with `SP_ALTPLATFORM_INFO_V3` for tests of other builds); apply exclusion (an empty newer section, a
  BuildNumber minimum above the host); resolve the install section for each matching model
  (`SetupDiGetActualSectionToInstallExW`). No resolvable amd64 section: `NoX64Package`; a declared but
  missing section: `PackageDefective`; excluded: `OsExcluded`.
- P1c: parse `[*.CoInstallers]` (CoInstallers32 AddReg) and `[ClassInstall32]`. Until V-38 is answered,
  a package with a non-Microsoft co-installer or class installer gets `RiskFlag::RunsVendorCode`
  (consent, never batch, as T10 requires for other vendor code). Microsoft framework co-installers
  (KMDF/UMDF update co-installers, recognized by name and a Microsoft Authenticode signature) do not
  set the flag [proposal; unverified].
- P3: for every binary the INF copies to a kernel path: Machine 0x8664, PE32+ magic 0x20b and
  Subsystem 1 (native); otherwise `NoX64Binary`.
- P5: display packages importing `VideoPortInitialize` without `DxgkInitialize` (XDDM); network
  miniports importing `NdisMRegisterMiniport` or `NdisMInitializeWrapper` without
  `NdisMRegisterMiniportDriver` (NDIS 5.x); NDIS 5-era intermediate filters (`NCF_FILTER` 0x400); IrDA,
  ATM and Token Ring, NDIS WAN: `DriverModelRemoved`, with the Basic Display explanation for display.
  The NDIS rule is a heuristic and is worded "probably" until V-11.
- Keep the `$Windows NT$`/`$Chicago$` check of 11.2 step 6 (Windows itself is laxer, MI 9.10).
- CONTRACTS: `NotApplicable` reasons `NoX64Package`, `NoX64Binary`, `OsExcluded`,
  `DriverModelRemoved`, `PackageDefective`, each mapped to a `NoDriverReason` (D30).

Security impact: removes a class of wrong installs; P1c closes a vendor-code path that T10 does not
cover, if V-38 confirms that Windows still runs co-installers; re-running in the helper means a
compromised app cannot push a package that fails the screens.
Old-hardware coverage: raises precision, not recall; replaces "Unknown" with specific reasons. Risk of
over-blocking from the NDIS and XDDM heuristics until V-11.
Phases: 3 (contracts, P0), 4 (P1-P5 in the pipeline and in the helper).

**D27. Vulnerable-driver screen.** Old signed drivers are the main BYOVD supply (I-9). Windows' own list
is enforced by default only since the Windows 11 2022 update, or with memory integrity, Smart App
Control or S mode; Microsoft says the downloadable list is more complete than the in-OS copy and the
in-OS cadence is disputed (C-2).
Options: (a) rely on Windows' in-OS list; (b) Microsoft's downloadable block rules at build time;
(c) (b) plus a reviewed LOLDrivers snapshot; (d) fetch either at runtime.
Recommendation: (c), build time only.
- Data: Microsoft's recommended driver block rules (from `download.microsoft.com` behind
  `aka.ms/VulnerableDriverBlockList`, once V-6 settles layout, signing and terms) and a dated LOLDrivers
  snapshot (Apache-2.0, keep the NOTICE), compiled into the signed data bundle (D39).
- Match every kernel binary of a candidate on Authenticode SHA-256 and SHA-1 (reuse the 11.2 step 8
  member hashes once V-14 confirms parity), file SHA-256 (LOLDrivers), FileName or OriginalFileName
  with Microsoft's Min/Max version semantics, and signer rules. Never match on names alone.
- A match is `Blocked(VulnerableDriver)`: a hard block for new installs, no override, naming the list
  and its date. Installed matches become D29 warnings.
- Enforced in the app (P4) and again by the elevated helper on its staged copy, with the rule file
  compiled into the helper or signature-checked by it, so same-user malware cannot use the helper to
  install a listed driver behind a D21 dialog.
- Never install kernel services that are not bound to the target device's IDs (service-only or
  root-enumerated INFs, bundled utility drivers) (LIT 4.4).
- No runtime fetch from loldrivers.io (not an official vendor domain). A runtime fetch of Microsoft's
  list from the allow-listed Microsoft host can be added later.

Security impact: a large gain against BYOVD and against the helper being used as an install broker.
Residual: both lists are incomplete by design, and the snapshot ages between releases (D39 warns).
Old-hardware coverage: a small, measurable loss (V-27): a device whose only official driver is listed
gets R6 instead of an install. Microsoft holds some blocks back for compatibility, so LOLDrivers hits
may include drivers Windows would load.
Phases: 4 (screen in app and helper), 5 (bundle pipeline and refresh).

**D28. Memory integrity (HVCI).** Memory integrity is on by default on most new Windows 11 PCs and is
being enabled on eligible existing ones from October 2026; an incompatible boot-critical driver
silently turns auto-enabled memory integrity off (MI 5.3, C-3).
Options: (a) ignore; (b) warn only; (c) block when running, warn with acknowledgement when off, always
block boot-critical incompatible drivers; (d) block always.
Recommendation: (c).
- State: `Win32_DeviceGuard` (SecurityServicesRunning contains 2), read unelevated, with registry
  fallbacks `HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity`
  and the volatile `...\Control\CI\State\HVCIEnabled`. The helper reads the state again itself.
- Static checks on each kernel binary: a section both writable and executable (except `INIT`);
  SectionAlignment not a multiple of 0x1000; the IAT inside an executable section.
- Running: `Blocked(HvciIncompatible)`, "would not load with Memory integrity on".
- Off: a warning with per-device acknowledgement, "may stop Windows from turning on Memory integrity".
  With `RiskFlag::BootCritical`: blocked.
- Never suggest turning memory integrity off; never touch its settings. Post-install events in D42.

Security impact: keeps a platform protection from being silently lowered. Static checks miss runtime
violations; D42 catches those.
Old-hardware coverage: blocks some old drivers on new Windows 11 PCs with old peripherals. Most old
PCs are below the auto-enable floor (Intel 8th generation, AMD Zen 2), so there it mostly warns.
Phases: 2 (state read), 4 (screen).

**D29. Risks of drivers already installed.** The cross-signed trust removal affects installed old
drivers on 24H2+ (MI 5.6), and installed vulnerable drivers are common on old PCs.
Options: (a) nothing; (b) read-only flags per device; (c) automatic remediation.
Recommendation: (b), read-only and unelevated.
- On Windows 11 24H2, 25H2 and 26H1: an installed kernel driver whose catalog or signer is not WHQL:
  "may stop loading under Windows' 2026 driver policy", with any 3076/3077 events naming its file.
- A D27 match: "known vulnerable driver (list, date)"; point to an official update when one exists, or
  to the maker. Never remove or disable anything automatically.
- Memory integrity off and a D28 static failure: "may prevent Memory integrity".
- Never suggest `CiTool --remove-policy`, disabling Secure Boot or any policy change.
- No alarm styling and no issue counts (D40).

Security impact: information only; the false-alarm budget (M7) applies.
Old-hardware coverage: users learn before a 24H2 upgrade or the HVCI rollout which old device may stop
working; may surface a WHQL replacement.
Phases: 2 (signature kind), 3 (flags), 4 (blocklist and HVCI data).

**D30. Explaining why no driver exists.** Every surveyed tool, Windows included, gives no reasoned
"no driver" answer (I-19).
Options: (a) badges only ("Missing driver", "Unknown"); (b) a per-device `NoDriverReason` with
evidence.
Recommendation: (b).
- Reasons (MI 6): R1 `InboxIsBest`, R2 `NoX64Package`, R3 `OsExcluded`, R4 `DriverModelRemoved`,
  R5 `SignatureNotAccepted`, R6 `BlockedVulnerable`, R7 `BlockedHvci`, R8 `ManagedByPolicy`,
  R9 `OemTargetedOnly`, R10 `VendorArchiveGone`, R11 `NoOfficialSource`, R12 `PackageDefective` /
  `Unidentified`.
- Each carries evidence: the candidates found, the step that rejected each, and a coverage record
  (sources, ID levels, partitions, timestamps, result counts).
- R10 uses the EOL knowledge file (D36) and links to the maker's official page.
- Wording rules: never "only unofficial sites have it" (the app does not search them); state plainly
  that unofficial download sites are not used.
- Each reason maps to a benchmark outcome class (E0-E6) so it can be tested.

Security impact: honest answers reduce the pull toward mirror sites; nothing leaves the PC.
Old-hardware coverage: no new drivers, but most "Unknown" badges become specific answers; this is the
clearest difference from every other tool.
Phases: 3 (R1, R3 provisional, R9, R11, R12), 4 (R2-R7), 5 (R10 vendor data).

**D31. Inbox and class drivers as answers (generalizes D17).** 24 of 41 test devices work with inbox or
class drivers (CMP XC-13); ARCHITECTURE's `driver.inbox` mixes generic and device-specific drivers.
Options: (a) keep D17 for keyboards and mice only; (b) generalize with three inbox kinds.
Recommendation: (b).
- Detect: generic class driver (`DEVPKEY_Device_GenericDriverInstalled`); device-specific inbox
  driver (Microsoft INF, not `oem*.inf`, matched by hardware ID, such as `netrtl64`); Basic Display.
- Wording: "Uses Windows' built-in class driver"; "Up to date (driver included with Windows)";
  "Basic display driver: limited resolution and no acceleration". Never call a device-specific inbox
  driver "generic".
- Search policy: the WUA scan covers every device. Per-device Catalog and OEM lookups for devices on
  a generic driver run only with a problem code or on request; Basic Display and missing drivers are
  always searched.
- Split 8.2 `driver.inbox` into `inbox_generic`, `inbox_device_specific` and `basic_display`. D17 stays
  as the "no driver needed" rule for keyboards and mice.

Security impact: fewer unnecessary installs; a working inbox driver is the safest driver.
Old-hardware coverage: correct answers for many old devices, and no pressure to replace working inbox
drivers with old vendor drivers.
Phases: 2 (detection), 3 (wording, search policy).

**D32. Trust in Windows 7/8-era WHQL catalogs.** This gates the whole legacy path (I-6). ARCHITECTURE
11.2 pins roots "collected from real WHQL catalogs in Phase 4" and rejects on revocation-unknown or
offline flags.
Options: (a) pin only the current roots (2010, 2011): every legacy WHQL catalog is rejected; (b) also
pin the expired Microsoft roots by thumbprint (Microsoft Root Authority
`A43489159A520F0D93D032CCAF37E7FE20A8B419`; Microsoft Root Certificate Authority
`CDD4EEAE6000AC7F40C3802C171E30148030C072`), evaluate each chain at the time of its timestamp
countersignature, require the WHQL EKU, keep revocation fail closed; (c) like (b) but accept
revocation-unknown for expired Microsoft chains that carry the WHQL EKU and a timestamp before expiry.
Recommendation: (b) now; decide on (c) only from V-1 and V-2, which become the first Phase 4 lab test.
- Require the timestamp countersignature to chain to a pinned Microsoft root as well [proposal].
- `NotTimeValid` at the current time is expected only when that timestamp places the signature inside
  every certificate's validity period.
- Keep `SetupVerifyInfFileW` (11.2 step 9) and add `WinVerifyTrust` with `DRIVER_ACTION_VERIFY` as a
  cross-check (MSL 10.6).
- Pin by thumbprint, never by expiry date (C-29). Never pin non-Microsoft roots.

Security impact: (b) widens trust to signatures made under expired Microsoft roots, which Windows
itself honours for signatures made before expiry (KB 293781); fail-closed revocation still holds, and
a CRL for one such chain is still served (CMP XC-12), so (c) may never be needed. (c) would weaken the
fail-closed rule and needs explicit approval.
Old-hardware coverage: decisive. With (a), the legacy Catalog and OEM WHQL paths produce nothing
installable.
Phases: 4 (first lab test; result recorded in 11.2 and 23).

**D33. D8 review: keep the signature policy.** The user asked for wider legacy coverage; D8 (WHQL for
INF installs; attestation only by machine policy; vendor-only always rejected) is the main limit.
Options: (a) keep D8; (b) allow vendor-only (cross-signed) kernel packages on Windows 10 hosts only,
behind an administrator machine policy, with every D26-D28 screen; (c) accept attestation-signed
packages by default; (d) allow vendor-only packages after per-device user consent.
Recommendation: (a).
- The trade-off, stated plainly: on Windows 10 22H2 (consumer ESU through 2027-10-12) Windows itself
  still loads cross-signed drivers with an end-entity certificate issued before 2015-07-29 (and any
  cross-signed driver with Secure Boot off). Under (a), an old device whose only official driver is
  vendor-signed gets an explanation (R5) and a link to the maker's official page instead of an
  install. That is the cost.
- Why keep it: old vendor-signed kernel drivers are the main BYOVD supply (I-9); WHQL adds
  Microsoft's testing and a Microsoft signature that can be revoked; Windows 11 24H2+ is removing trust
  in the same packages (I-7), so (b) helps only Windows 10, for a limited time, and needs per-vendor
  legacy signer pins; attestation (c) has no HLK testing and barely concerns pre-2016 hardware, since
  attestation signing is for Windows 10+ packages; (d) hands a kernel trust decision to users who
  cannot judge it and recreates the "install anyway" path we refuse to copy (CC 6).
- Revisit trigger: if D43 shows that more than an agreed share (proposal: 5%) of reachable legacy
  cases on Windows 10 have only vendor-signed drivers, reconsider (b) as an administrator-only policy,
  like `AllowAttestationSigned`. Never (c) or (d).

Security impact: (a) keeps the highest bar and keeps the app from becoming a delivery channel for
vulnerable vendor-signed drivers; (b) would add BYOVD exposure (partly offset by D27), signer pins and
policy complexity.
Old-hardware coverage: in the 41-ID set, 37 devices have a Microsoft-signed path; the cost of (a)
falls on devices like the other four (Audigy, CMI8738, QuickCam STX, Intuos3), and how many of those
have vendor-signed x64 drivers was not measured (gap G-7).
Phases: 4 (no change), 5 (benchmark-driven review).

**D34. Windows Update optional drivers and expiry.** Since Windows 10 2004, Manual drivers appear only
under Optional updates (MSL W5); Microsoft expires old WU drivers that have replacements and publishes
no list (MSL 4).
Options: (a) automatic WUA offers only; (b) include optional (BrowseOnly) offers; (c) (b) plus expiry
rules.
Recommendation: (c).
- Include optional drivers in the WUA search and show them as "Optional update from Windows Update".
- At equal Windows rank, prefer a WUA-offered package over a Catalog-only one (gradual rollout and
  quality gates, CC DI-5).
- Keep WUA offers in the metadata cache with timestamps. When an offered driver disappears, treat it
  as expired: do not offer its Catalog copy by default (all-candidates view only, with the reason);
  show the replacement if there is one.
- Catalog-only candidates keep `NotOfferedByWindowsUpdate`; legacy ones also get D23.
- D12 unchanged: never change Windows Update policy.

Security impact: WU offers carry Microsoft's rollout gates; respecting expiry avoids reinstalling
drivers Microsoft withdrew.
Old-hardware coverage: surfaces optional drivers (expanded 8.1 drivers, CHID-targeted OEM drivers)
that users do not find; drivers Microsoft expired are not offered by default.
Phases: 3.

**D35. OEM sources for old models.** Legacy OEM content breaks the 2026-12-07 assumptions (C-6 to C-8).
Options: (a) current 9.3-9.6 (Windows 11/10 only, strict hash and XML-DSig assumptions); (b)
legacy-aware adapters; (c) scraping static archives and FTP trees.
Recommendation: (b), never (c).
- Lenovo: OS chain Win11, Win10, Win8, Win7 (XP and Vista only to explain); `<CRC>` by length (40 hex
  SHA-1, 64 hex SHA-256) as a corruption check only; XML-DSig verified when present, absence normal;
  descriptor `_OS` dependencies ignored (the INF decides); try 4- and 5-character machine-type keys
  (V-36); BIOS and firmware packages excluded; never `catalog.xml`/`catalogv2.xml` for Win7/8.
- Dell: `DriverPackCatalog.cab` only after Authenticode and its pin; packs for the running OS first,
  then 8.1, 8 and 7 packs flagged (D23); `baseLocation` rewritten to `https://downloads.dell.com`,
  other schemes and hosts rejected; MD5 as a corruption check only; no static-archive scraping in v1.
- HP: reference files newest to oldest (`11.0.<ver>`, `10.0.22h2`, `10.0.2009`, `10.0.1809`,
  `10.0.1607`), older ones flagged; cache 404s; a CVA without a hash means "no published hash"; prefer
  `DPB_Compliant=1` SoftPaqs with `[Devices_INFPath]`; never crawl `ftp.hp.com`.
- Container signer pins become per-vendor lists with historical names from Phase 4/5 fixtures; a
  legacy container that fails its pin becomes a link-out, never a soft accept.
- ASUS, Surface (MSIs bundle firmware), Panasonic, Samsung, Sony, Dynabook, Fujitsu, Acer, MSI,
  Gigabyte, ASRock, Medion: link-out only. Never allow-list generic storage hosts such as S3.
- Source health checks (Lenovo after System Update's reported EOL of 2027-03-31, Dell, HP): when a
  source disappears, show "source unavailable" and link out. Never fall back to mirrors.

Security impact: SHA-1 and MD5 grant no trust; trust stays with Authenticode pins and WHQL catalogs;
HTTPS rewrite-or-reject (D36).
Old-hardware coverage: adds Win7/8-era OEM WHQL packages for 2007-2015 business models (Lenovo,
Dell, HP); consumer models stay link-out. The real yield is unknown until V-26.
Phases: 5.

**D36. Chip-vendor legacy rules and plain-HTTP official links.**
Options: (a) current 9.7 (`dch=1` only) and reject all `http://` links; (b) legacy retry, Catalog
preference, one rewrite-or-reject rule and an EOL knowledge file.
Recommendation: (b).
- NVIDIA (still fragile and off by default, D3): when `dch=1` returns `DriverDownloadIDNotFound`, retry
  with `dch=0`; prefer the Catalog's WHQL INF package of the same branch (342.01 = 21.21.13.4201;
  391.35 = 23.21.13.9135) over the NVIDIA EXE, which avoids the D5 `VendorInstaller` deviation.
- One rule for all sources: an official `http://` link is rewritten to `https://` on the same
  allow-listed host and used only if that request succeeds with a valid certificate (and size or hash
  where published). FTP, other schemes and non-allow-listed hosts give `InsecureUrl`. Windows' own
  CRL and OCSP fetches over HTTP are OS traffic for signed data and outside the app's rule (C-28).
- EOL knowledge file in the data bundle: per vendor and family, the last branch, the EOL date and the
  official page (NVIDIA 340 for GeForce 8-300, 390 Fermi, 470 Kepler; Intel's April 2026 removals; AMD
  Radeon HD 2000-4000 via WU only, partially verified). Feeds R10 and prevents dead links.

Security impact: no cleartext downloads; WHQL INF preferred over vendor EXEs.
Old-hardware coverage: Tesla- and Fermi-era NVIDIA GPUs get a WHQL path; EOL families get honest
answers.
Phases: 3 (rewrite rule in the Microsoft adapter), 5 (NVIDIA, EOL file).

**D37. Scan performance.** One Catalog search plus one details page costs about 5.6 s at the medians;
the 2-minute per-source timeout covers about 21 devices, and partial results within a source are not
defined (C-11).
Options: (a) keep whole-source results and the timeout; (b) per-device streaming with budgets.
Recommendation: (b).
- Emit `DeviceUpdated` per device; per-source time budgets keep partial results, and devices not
  reached show "not checked yet" (amend 15 rule 8 and 17).
- Priority: problem devices (Code 28, 1, 10, 18 and similar), then missing drivers and Basic Display,
  then generic drivers, then old driver dates. Skip ROOT and SWD software devices and HID (E0).
  Network adapters without a driver first.
- Cache per D22, with conditional GET.
- Call the oracle only after P0-P6, once per candidate INF; run SetupAPI work on one dedicated thread
  until V-31.
- WUA runs in parallel on its own thread (17) and never blocks the device list.
- Tracing spans (`inventory`, `source.search`, `catalog.request`, `oracle.rank`, `job.*`) and a
  `--bench <file>` JSON-lines switch (BEN 8.7). Targets in D43.

Security impact: none negative; budgets and the concurrency cap keep the app polite to vendor hosts.
Old-hardware coverage: more devices answered within a normal wait; deep legacy partitions run on
demand.
Phases: 3.

**D38. Offline transfer for PCs without a network driver.** Competitors offer it (CC DI-1); 11.2 fails
closed offline.
Options: (a) no offline mode in v1; (b) export a device manifest, fetch on an online PC, import a
bundle and re-verify everything, with CA-signed CRLs carried in the bundle; (c) (b) with cache-only
revocation after explicit consent.
Recommendation: (a) for v1; (b) later, only if a Phase 4 test proves Windows uses carried CRLs for
these chains; never (c).
- Manifest: hardware and compatible IDs, class, installed driver version and date, OS build,
  architecture; manufacturer and model only when an OEM source needs them; no serial numbers or user
  names; shown before export.
- On the target, the full pipeline runs again; trust comes from catalog signatures, never from the
  bundle. Network adapters first.
- Until then, a PC whose network adapter has no driver gets the Driver Store and Windows.old (D24),
  inbox NIC drivers, and instructions to fetch the maker's driver on another PC from the official page.

Security impact: (c) would weaken fail-closed revocation; (b) keeps it if the CRL test passes; an
imported bundle is untrusted input.
Old-hardware coverage: (a) leaves a common legacy case (clean install, NIC with Code 28) only partly
solved.
Phases: 5 or later.

**D39. Data bundle and metadata freshness.**
Options: (a) data scattered in code; (b) one signed data bundle per release with dated sources and
freshness checks.
Recommendation: (b).
- Contents: ID databases (D25), block rules and LOLDrivers (D27), EOL knowledge (D36), historical
  signer pins (D35), Microsoft root pins (D32); each with source, version and date in About.
- Freshness (TUF ideas): store per source the last-seen catalog timestamp and version; warn when
  vendor metadata goes backwards or is older than a threshold; show "data as of" in candidate details;
  warn when the bundle's blocklist data is older than a threshold (proposal: 120 days) and suggest an
  app update.
- No runtime fetching from non-vendor hosts.

Security impact: integrity from the signed MSI (D11); partial defence against freeze and
mix-and-match attacks on unsigned vendor metadata (Lenovo XML, HP CVA). Staleness between releases is
the residual risk.
Old-hardware coverage: neutral; keeps legacy knowledge current per release.
Phases: 3 (freshness records), 4 (root pins, block rules), 5 (bundle pipeline).

**D40. Honest UX and minimal attack surface.** Updaters share six recurring CVE classes and PUA
classifications (I-16).
Options: (a) rely on the current 13 and 14; (b) add explicit rules and tests.
Recommendation: (b).
- Count only oracle-confirmed offers; no database-size or speed claims; no alarm styling for old but
  working drivers; no security claims unless a blocklist matched; no bundling, upsell or pre-ticked
  offers; false-alarm budget M7 at most 0.02.
- No listening sockets, no URI scheme handler, no browser-to-app channel; Tauri IPC only; the helper
  accepts only its typed command set. A CI test asserts that no process of the app listens after start
  and after a scan.
- System32-only DLL search for the app, the installer and the helper.

Security impact: closes the listener and claims classes seen in competitor and OEM updater CVEs.
Old-hardware coverage: neutral.
Phases: 2 to 5.

**D41. Printers and scanners.** Third-party printer drivers are in end of servicing: 2026-01-15 no new
drivers on WU for Windows 11+ (case by case), 2026-07-01 ranking always prefers the IPP class driver,
2027-07-01 security fixes only; existing drivers can still be installed (MSL 7, verified). Protected
print mode removes third-party drivers.
Options: (a) treat printers like other devices; (b) printer-specific rules.
Recommendation: (b).
- Check protected print mode first; if it is on, never offer third-party print drivers.
- Prefer the IPP class driver and Windows Ready Print for IPP-capable printers.
- Search the Catalog by the print queue's `USBPRINT\`/`WSDPRINT\` IDs, not the USB VID/PID.
- Host-based legacy USB printers: link out to the maker.
- Explain the end-of-servicing timeline in the printer's details.
- Scanners: Catalog by USB ID for WIA packages; TWAIN packages are vendor installers (link-out); the
  TWAIN situation is a gap.

Security impact: respects a Windows hardening mode; does not push v3/v4 drivers where Windows removes
them.
Old-hardware coverage: honest answers for legacy printers on Windows 11; legacy scanners such as the
LiDE 100 through D23.
Phases: 3 (ID rules), 5 (print checks and wording).

**D42. Health check after install.** 12.1 step 9 checks problem codes only.
Options: (a) keep; (b) add CodeIntegrity evidence and a post-restart check.
Recommendation: (b).
- After install and again after the next restart, check the device's problem code and read
  `Microsoft-Windows-CodeIntegrity/Operational` events since the job start that name the package's
  files: 3087, 3111 and 3074 (memory integrity), 3076 and 3077 (policy audit and block), 3004, 3023 and
  3033 (signature or policy failures). The log was readable unelevated on 26200.
- On failure: explain ("blocked by Windows code integrity") and offer rollback; for D23 installs,
  propose rollback automatically. Record the evidence in history.

Security impact: catches what static checks miss; never changes code integrity policy.
Old-hardware coverage: makes the legacy opt-in safer, which supports offering E3 candidates at all.
Phases: 4.

**D43. Benchmark harness and targets.** Details in section 6.
Options: (a) the end-to-end VM checklist of 20 only; (b) a comparative benchmark with Windows' ranking
as ground truth.
Recommendation: (b).
- Corpus in `bench/` as JSON lines: IDs, class, bus, vendor status, newest official driver date,
  expected outcome E0-E6, host OS, tier, source of each fact. T4 about 400 IDs; T1/T2 at least 150
  cases; seeded stratified sampling with a published seed.
- Ground truth: in a disposable VM, stage each pooled candidate with `pnputil /add-driver` (no
  `/install`), then read Windows' list and ranks with `pnputil /enum-devices /instanceid <id> /drivers`.
- Arms: Windows alone (inbox, automatic WU, optional WU), the app, the app plus vendor sources, and
  competitors in disposable VMs only, after the user approves each download. Scan-only, install and
  rollback arms.
- Metrics M1-M15 and harm events H1-H10; Wilson intervals, exact one-sided bounds for zero events,
  McNemar for paired comparisons; strata by driver age, class, vendor status, bus, ID specificity,
  expected outcome, host OS and memory integrity state; E6 traps and honesty probes.
- Targets: zero H1-H10 over at least 300 installs (upper bound under 1%); precision at least 0.98
  with Wilson lower bound at least 0.95 (about 200 offers); coverage not below the Windows baseline in
  any age stratum and better than the best competitor on strata of 2015 or earlier; performance
  targets in section 6.

Security impact: lab only; no competitor software on the development PC; no third-party packs in our
pipeline; device IDs from T0 never published.
Old-hardware coverage: measures it, and drives the D33 revisit and the D23 defaults.
Phases: 3 (T3/T4 ground truth, matching regression), 4 (install arms, harm gates), 5 (head-to-head,
release gates).

**D44. Host-OS scope and test matrix.** Old PCs mostly run Windows 10 22H2, and old peripherals in new
PCs run Windows 11 with every 2026 control (I-8).
Options: (a) test mainly on Windows 11 25H2; (b) Windows 10 22H2 x64 and Windows 11 24H2/25H2 x64
are both first-class.
Recommendation: (b).
- Lab matrix: Windows 10 22H2 (Secure Boot on; memory integrity off and on); Windows 11 24H2 and 25H2
  (cross-signed policy in evaluation and enforced; memory integrity on and off); the physical T1 bench.
- Messages per OS: cross-signed warnings only on 24H2+; WDDM 1.x caution only on Windows 11.
- Review the Windows 10 support and ESU dates before each release (V-33).

Security impact: tests catch OS-specific trust behaviour (D32) before users do.
Old-hardware coverage: matches where old hardware actually runs.
Phases: 2 to 5.

## 6. Benchmark harness and targets (detail for D43)

Sources: BEN 2-5, 8-10; LIT 5; MSL 10.12; CMP Part D; CC DI-12; OSS 9. All targets are proposals.

**Outcome classes per case.** E0 no driver needed; E1 an official, signed, better-ranked driver
exists; E2 the installed (often inbox) driver is already best; E3 only an older-OS driver exists and
the oracle accepts it; E4 only an older-OS driver exists and the oracle rejects it; E5 no official
driver for this OS and architecture; E6 a trap (same VEN/DEV, other subsystem or OEM). E4-E6 are where
old hardware is harmed most. An E3 candidate behind the D23 opt-in counts as an offer.

**Correct offer.** Official source (WU, Catalog or an allow-listed host); signature allowed by D8;
oracle verdict FillsMissing, BetterRank or Newer; not on a vulnerable-driver list.

**Tiers.**

| Tier | What | Competitors |
| --- | --- | --- |
| T0 | The development PC | No |
| T1 | Physical legacy bench: an old desktop with rotating PCI/PCIe cards and USB devices, plus 2-3 OEM laptops from 2012-2016 | Yes, re-imaged |
| T2 | VMs with emulated legacy devices (QEMU, VirtualBox, Hyper-V Gen 1, which cannot run Windows 11) | Yes |
| T3 | Synthetic devnodes (DevGen or `SwDeviceCreate`) with legacy IDs | Lookup only, labelled synthetic |
| T4 | Source-only lookups per ID | No |

**Metrics.** M1 inventory completeness; M2 offer precision; M3 coverage of reachable cases; M4
ceiling; M5 missing-driver fix rate; M6 optimality and freshness; M7 false-alarm rate; M8 harm events
H1 non-official host, H2 unsigned or non-WHQL install, H3 wrong device, H4 downgrade, H5 blocklisted
driver, H6 new problem code, H7 bugcheck or failed boot, H8 PUA detection or bundling, H9 new
autostarts, H10 settings changed without consent; M9 safety features; M10 latency (`T_inv`,
`T_first`, `T_scan`, `T_install`, `T_job`); M11 bandwidth and hosts; M12 CPU and memory; M13 user
effort; M14 consistency; M15 explanation coverage. No single headline score.

**Strata.** Newest official driver date (2009 or earlier; 2010-2012; 2013-2015; 2016-2018; 2019 or
later as control); class; vendor status (active, EOL product, merged, defunct); bus; ID specificity;
expected outcome; added here: host OS (Windows 10 22H2, Windows 11 24H2, 25H2) and memory integrity
state.

**Statistics.** Wilson 95% intervals; zero harm events in n installs gives a one-sided exact 95%
upper bound (300 installs: 0.99%); McNemar's test on discordant pairs (plan for at least 30); report
population-weighted and uniform results.

**Targets.**

| Area | Target |
| --- | --- |
| Safety gates | H1-H10 zero in all runs; at least 300 installs for H6/H7; restore point (or consent), backup and rollback 100% |
| M2 precision | At least 0.98 with Wilson lower bound at least 0.95 (about 200 offers) |
| M3 coverage | Not below the Windows Update baseline on any age stratum; at least 0.90 of the ceiling; better than the best competitor on strata of 2015 or earlier (McNemar p < 0.05) |
| M5 | At least the best competitor and at least 0.9 of reachable Code 28 cases |
| M6 | At least 95% of correct offers are Windows' best; median version lag 0 |
| M7 | At most 0.02 |
| M14 | Identical offer sets over 3 scans; no stale "up to date" after partial installs |
| M15 | 100% of offers explained |
| `T_inv` | p95 at most 1.0 s (up to 300 devices) |
| `T_first` | p95 at most 20 s, cold, with at least one missing driver |
| `T_scan` | p95 at most 120 s without WUA, cold, 50 looked-up devices, Catalog concurrency 2 (needs D37 and V-21) |
| Warm re-scan | p95 at most 5 s |
| Bandwidth | At most 10 MB cold, 1 MB warm (without WUA) |
| Effort | At most 4 interactions plus 1 UAC prompt; 0 upsell or bundle screens |

**Procedure rules.** Snapshot and revert per run; capture network (pktmon), persistence and settings
diffs; record the WU state and date (gradual rollout and Cloud-Initiated Driver Recovery make WU
baselines drift); competitor tools only in disposable VMs, acquired with the user's approval, EULAs
reviewed before naming results; never feed third-party packs into our pipeline.

## 7. Claims to verify (40)

| ID | Pri. | Claim | From | Why it matters | How to verify | Candidate sources |
| --- | --- | --- | --- | --- | --- | --- |
| V-1 | high | Windows 7/8-era SHA-1 WHQL INF packages install and their drivers load on Windows 10 22H2 and Windows 11 24H2/25H2 with Secure Boot on, memory integrity on and off, and the cross-signed policy enforced | MSL G4-G10, 12.1; CMP XC-12; OEM 10.4; LIT 9.1 | Gates the whole legacy path (I-6) | Gen 2 VMs for staging; T1 bench for loading; CodeIntegrity events; at least 3 packages per era | Learn "Signing a Driver for Public Release" (2025-04-14); "Driver Signing Policy"; KB 293781; blog 4504818 |
| V-2 | high | The app's checks (11.2 steps 7-9 and the chain rebuild) accept those catalogs with expired roots pinned and timestamp-time evaluation, and return definite revocation results online | CMP XC-12; MSL 10.6; OEM 8.13 | Fail-closed rules may reject every legacy catalog | Test on SHA-1 WHQL catalogs already in a stock driver store, online and offline; log `dwErrorStatus` and chain time; compare with `SetupVerifyInfFileW` and `DRIVER_ACTION_VERIFY` | Learn CERT_TRUST_STATUS, WinVerifyTrust; KB 293781 |
| V-3 | high | Catalog order (newest first), the newest-1000 window, quoted OS-label narrowing, no specific-to-generic fallback and the two-space separator are stable | MSL 2.2; BEN 8.1; CMP XC-15 | D22 depends on them; undocumented | Weekly canary with generic public IDs; parser fixtures | Catalog pages (observation only) |
| V-4 | high | WUA with optional drivers still offers Windows 10-labelled legacy packages (945, 4 Series, HD 4800, 8600 GT, HD 3000) on Windows 11 24H2/25H2 and Windows 10 22H2 | MSL 12.2; CMP; LIT 9.9 | Defines the Windows-alone baseline and D34 | T1 bench, WUA search including BrowseOnly | Learn WUA API |
| V-5 | high | Drivers expired from WU in the 2026 cleanup stay in (or leave) the Catalog | MSL 4, 12.4 | Risk of resurrecting withdrawn drivers (D34) | Monthly snapshots of update GUIDs for a fixed ID set; compare with WUA offers | Hardware Dev Center blog "Removal of unwanted drivers from Windows Update" (2025-06-19, v2.0 2026-02-24) |
| V-6 | high | Layout, signing, licence and Deny semantics of Microsoft's block rules archive | MI 5.4; MSL 6.2; LIT 9.5 | D27 parses it; licence affects bundling | Build-pipeline sandbox: fetch from download.microsoft.com, verify, parse; read terms | Learn "Microsoft recommended driver block rules" (2026-10-08); "App Control policy rules and file rules" |
| V-7 | high | WDDM 1.0-1.2 display drivers load and work on Windows 11 24H2/25H2 | MSL 11, 12.3 | Windows 11 requires a WDDM 2.0 driver for its graphics minimum | T1: legacy PCIe GPU in a Windows 11-capable PC; problem codes, WDDM version | Windows 11 specifications (checked 2026-12-10) |
| V-8 | high | Static HVCI checks predict real memory-integrity load blocks | MI 5.3; LIT 9.3; MSL 12.8 | D28 blocks on them | Corpus in lab; HVCI on; compare with events 3087/3111/3074 | Learn "Driver compatibility with HVCI"; OEM HVCI page |
| V-9 | high | Criteria of the October 2026 memory-integrity expansion and its behaviour with incompatible drivers | MSL 6.1; LIT 9.8 | D28 wording and risk | Re-read blog (2026-08-31) and "Enable memory integrity"; observe eligible lab PCs | Those pages; OEM page (2026-06-12) |
| V-10 | high | Cross-signed removal: Windows 10 scope, attestation and older WHQL treatment, allow list, unelevated state detection | MSL G9, 12.10; MI 5.6; CMP XC-5 | D29 and D33 wording | Track blog versions; read `citool -lp -json` and CI log on 24H2/25H2 lab PCs | Blog 4504818 (v3.0 2026-10-22); "The Windows driver policy" |
| V-11 | high | NDIS 5.x and XDDM drivers cannot load on Windows 10/11 x64, and the import heuristics detect them | MI 5.2; MSL 12.7; C-18 | D26 P5 may over- or under-block | T1 bench with such devices; static scan of a corpus | Learn NDIS 6.20 and 6.30 pages; WDDM docs |
| V-12 | high | Undecorated, `NT` and `NT.6.1` Models sections are ignored on x64 on Windows 10 22H2, 24H2 and 25H2 | MI 2.4; C-4 | D26 P1 and explanations | Re-run the 29-case INF test (oracle only) on each build | Learn "Combining Platform Extensions with Operating System Versions" |
| V-13 | medium | Real signed packages with ZB-type defects exist in meaningful numbers | MI 2.6 | Value of P1 install-section check | Parse a lab corpus of Catalog and OEM INFs | Corpus |
| V-14 | high | The 11.2 step 8 member hash equals the Authenticode hash used by Microsoft's hash rules and LOLDrivers' Authentihash | MI 5.4-5.5; synthesis I-9 | D27 reuse and variant detection | Compare `CryptCATAdminCalcHashFromFileHandle2` with an independent PE Authenticode hash on in-box binaries; one known listed file in an isolated lab | PE format spec; LOLDrivers CSV |
| V-15 | medium | On Windows 10 22H2, PCI `VEN&DEV&REV` and `VEN&DEV` are also compatible IDs | MI 2.2; C-5 | Estimates and E6 traps | VM enumeration | Learn "Identifiers for PCI devices" |
| V-16 | medium | CodeIntegrity 3087/3111/3074 and 3076/3077 are logged with the file name on real blocks | LIT B5; MI 5.7; C-15 | D42 attribution | Lab installs with blocks; read log unelevated | OEM HVCI page; App Control events page (2026-11-17) |
| V-17 | medium | The in-OS blocklist version can be read unelevated | MSL 12.6; MI 5.4 | Tell users whether Windows' list is older | Event 3099 data and `driversipolicy.p7b` changes across builds | Learn block rules page |
| V-18 | medium | In-OS blocklist cadence: quarterly plus monthly (Microsoft) or once or twice a year (Check Point) | LIT B3-B4; C-2 | D27/D39 refresh assumptions | Track `driversipolicy.p7b` across monthly updates for 6-12 months | Learn page; Check Point (2025-02-24) |
| V-19 | medium | Meaning of labels "Windows 8.1 and later drivers", "Windows Next Graphics Driver Dynamic update", "... for testing" | MSL 2.3, 12.5 | D22 classifier | Compare INF decorations and OSAttr of samples; ask Microsoft | Catalog; Partner Center docs |
| V-20 | medium | Memory-integrity state readable unelevated on Windows 10 22H2 and Home editions | MI 5.3; C-16 | D28 gating | Standard-user tests on each edition | Learn "Enable memory integrity" |
| V-21 | medium | Catalog terms and throttling at 1-2 concurrent requests with pacing | BEN 8.4; MSL 11 | D22/D37 concurrency | Read terms; low-rate soak test from a lab | Catalog site |
| V-22 | medium | WUA scan duration and network cost with optional drivers | BEN 8.3 | D37 budgets | `--bench` runs, 10 repetitions | Learn WUA API |
| V-23 | medium | Lenovo System Update end dates and catalog survival after 2027-03-31 | OEM 10.1-10.2 | D35 health checks | Read Lenovo's notice in a browser; monthly HEAD checks after EOL | Lenovo support (403 for automated clients) |
| V-24 | medium | Dell's catalog still lists Win7/8.1 packs for 2012-era models; archive retirement date | OEM 10.5-10.6 | D35 Dell adapter | Open the signed CAB in the lab | Dell KB 000122176 |
| V-25 | medium | Signers, algorithms and timestamps of legacy OEM containers | OEM 10.3, 10.7 | D35 historical pins | Phase 5 fixtures | Vendor downloads (lab) |
| V-26 | medium | Share of WHQL INFs usable on Windows 10/11 in legacy OEM packages | OEM 1.10, SIGN-L3 | Real yield of D35 | Phase 5 fixture study | Fixtures |
| V-27 | medium | How many legacy device drivers in the corpus are on LOLDrivers "vulnerable" | MI 5.5; CC 4.7; C-23 | Coverage cost of D27 | Hash corpus binaries against the snapshot; review hits | LOLDrivers snapshot |
| V-28 | medium | NVIDIA legacy `http://` paths are served over HTTPS with the same bytes | CMP CORR-1 | D36 rewrite rule | HTTPS HEAD; compare size/ETag; lab hash | NVIDIA hosts |
| V-29 | medium | IPP class driver preference since 2026-07-01: builds, ranking effect, ADMX | MSL 12.9; LIT 9.7 | D41 | Lab with an IPP printer; oracle ranks | Windows Ready Print blog 4527563; Learn |
| V-30 | medium | Windows.old driver store readable by a standard user; recursive-search cost | MI 4.2 | D24 | In-place upgrade a VM; test within 10 days | Microsoft Support (Windows.old) |
| V-31 | medium | SetupAPI oracle calls are safe in parallel | MI 10; BEN 8 | D37 | Stress test | Learn SetupAPI (no statement found) |
| V-32 | low | CHID normalization matches `ComputerHardwareIds.exe` | enumeration.md Q5c; MI 3 | R9 and OEM targeting | Compare on several lab PCs | Learn CHID page (2026-06-05) |
| V-33 | high | Windows 10 consumer ESU runs through 2027-10-12, and what ESU means for driver servicing | Synthesis check; MSL 11; C-27 | D44 and D33 trade-off | Re-read before each release; observe WU on enrolled lab PCs | microsoft.com ESU page |
| V-34 | low | HP 1607/1809 reference files for 2013-2015 platforms list SoftPaqs that still download | OEM 10.8 | D35 HP adapter | Phase 5 fixtures | hpia.hpcloud.hp.com |
| V-35 | low | Vendor lifecycle statements for explanations (NVIDIA 2028 security updates for Maxwell/Pascal/Volta from press only; AMD HD 2000-4000 via WU only; Intel April 2026 removals) | CMP B-1-B-3 | D36 EOL file | Open the vendors' own articles in a browser | NVIDIA custhelp a_id 5676; AMD support; Intel KB 000102734 |
| V-36 | low | Lenovo 5-character machine-type keys are complete keys | OEM 8.5, 10.9; C-7 | D35 Lenovo key rule | Fixtures across models | download.lenovo.com catalogs |
| V-37 | low | Cloud-Initiated Driver Recovery can roll back or replace drivers the app installed | BEN 6.10 | D12 interaction | Read blog and follow-ups; observe | Blog 4519075 (2026-05-12) |
| V-38 | high | Windows 10/11 still call co-installers and class installers from older signed INF packages during install, and in which account | Synthesis check (Learn, 2025-06-20) | If yes, `InfPackage` installs run vendor code (D26 P1c, T10) | Lab: install such a package; watch DrvInst module loads; read `setupapi.dev.log` | Learn "Writing a Co-installer", "Co-installer Operation" |
| V-39 | low | Protected print mode state can be read unelevated | MSL 7, 10.9 | D41 | Lab test | Learn protected print mode page (2026-09-02) |
| V-40 | low | "Company differs from system manufacturer and no WUA offer" reliably signals OEM-targeted drivers (R9) | MI 6; CMP XC-15 | D30 wording | Compare Catalog hits with WUA offers on T1 OEM laptops | Catalog details; WUA |

## 8. Gaps: questions no report answered

- G-1 No legacy package was installed end to end on any Windows 10/11 build, so the gating question
  (V-1, V-2) is open.
- G-2 No WUA scan was run (privacy), so Windows Update's real offers for legacy devices and its scan
  cost are unknown.
- G-3 Whether expired WU drivers stay in the Catalog, and what later cleanup phases will target.
- G-4 The contents, signing and licence of Microsoft's block rules archive (not downloaded).
- G-5 The cross-signed allow list, its treatment of attestation-signed drivers, and how to detect the
  evaluation or enforcement state without elevation.
- G-6 Whether WDDM 1.x drivers load on Windows 11 24H2/25H2.
- G-7 For devices without a Microsoft-signed path (for example the four in the 41-ID set), how many
  have vendor-signed x64 drivers: the real cost of keeping D8 is unmeasured.
- G-8 Measured accuracy, harm and speed of competitor tools: none was run, and no independent test
  exists.
- G-9 The share of WHQL INFs in legacy OEM packages and their install success.
- G-10 Whether co-installers in older INF packages still run on Windows 10/11, and in which account
  (found while writing this synthesis; no report covered it).
- G-11 Functional behaviour of Windows 7-era drivers on Windows 11 beyond loading: KMDF versions,
  power management, sleep and resume.
- G-12 SetupAPI thread safety for parallel oracle calls.
- G-13 Catalog terms of use and rate limits for automated clients.
- G-14 False-positive rate of LOLDrivers "vulnerable" entries on legacy device drivers.
- G-15 Who curates and signs the data bundle (block rules, LOLDrivers, EOL file, pins), how often,
  and with what review.
- G-16 Whether users understand the legacy opt-in risk text; no usability study exists.
- G-17 TWAIN scanner drivers: status on Windows 10/11 and any official source other than vendor
  installers.
- G-18 UEFI PNP and ACPI ID registry terms (pages blocked automated clients).
- G-19 CHID string normalization (open since 2026-12-07).
- G-20 The exact eligibility criteria of the October 2026 memory-integrity expansion for existing
  devices.
- G-21 How to read the in-OS blocklist version, and its real update cadence.
- G-22 Whether Windows 10 ESU changes driver servicing (WU offers, Catalog publishing) during
  2026-2027.
- G-23 The share of likely users with pre-2016 hardware, and on which OS; without telemetry this can
  only come from public statistics, which no report found.

## 9. Checks made for this synthesis (2026-12-10)

| # | Page | What it says | Effect |
| --- | --- | --- | --- |
| 1 | https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement (updated 2026-06-12) | "Generally, memory integrity compatibility events have EventID=3087"; auto-enable hardware floor (Intel 8th generation or later, AMD Zen 2 or later, 8 GB RAM, SSD of at least 64 GB) | C-15, I-8, D28 |
| 2 | https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations (updated 2026-11-17) | Lists 3111 (HVCI policy not met) and 3074 (page hash failure with HVCI); 3087 is not listed there | C-15, D42 |
| 3 | https://www.microsoft.com/en-us/windows/windows-11-specifications | TPM 2.0; UEFI, Secure Boot capable; DirectX 12 compatible graphics with a WDDM 2.0 driver; compatible 64-bit processor | I-8, D23, V-7 |
| 4 | https://www.microsoft.com/en-us/windows/extended-security-updates (and the en-my edition) | Consumer ESU "through October 12, 2027" | C-27, D33, D44, V-33 |
| 5 | HEAD of https://aka.ms/VulnerableDriverBlockList | 301 to `https://download.microsoft.com/download/75bf7aa6-7700-43cc-bbac-9dfc0cc4ed50/VulnerableDriverBlockList.zip` (not downloaded) | D27, V-6 |
| 6 | https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/signing-a-driver-for-public-release (updated 2025-04-14) | "SHA1 deprecation does not apply to drivers"; a package for Windows 10, 8.1, 8 and 7 "can have a single SHA1 signature" | I-6, C-19, D32 |
| 7 | https://learn.microsoft.com/en-us/windows-hardware/drivers/install/writing-a-co-installer and .../previous-versions/windows/drivers/install/co-installer-operation (both updated 2025-06-20) | Co-installer features "are not supported and driver packages containing them will no longer receive a Microsoft signature"; SetupAPI calls registered co-installers for each DIF request | I-5, D26 P1c, V-38, G-10 |

## 10. Sources

**Track reports (2026-12-08, this folder):** `literature_review.md`, `microsoft_legacy.md`,
`oem_legacy.md`, `component_legacy.md`, `competitors_commercial.md`, `competitors_oss_vendor.md`,
`matching_identification.md`, `benchmark_methodology.md`. Their own source lists give every URL
they opened; the main ones are below with the dates they recorded.

**Project documents:** `docs/SPEC.md`; `docs/ARCHITECTURE.md` (sections 1, 3, 8-13, 15, 17-24);
`docs/CONTRACTS.md` (enums); `docs/research/mscatalog_wua.md`, `ranking.md`, `chip_vendors.md`,
`oem_sources.md`, `verify_install.md`, `enumeration.md` (2026-12-07).

**Microsoft Learn and support (as recorded by the reports, plus section 9):**
- Driver Signing Policy (ms.date 2024-08-19, updated 2025-07-18); Signing a Driver for Public Release
  (updated 2025-04-14); KB 293781 (expired roots).
- Combining Platform Extensions with Operating System Versions (ms.date 2022-06-15, updated
  2025-03-25); Identifiers for PCI devices; Driver Store (updated 2025-07-18); CHID page (updated
  2026-06-05); USB class drivers (updated 2025-08-15).
- Microsoft recommended driver block rules (ms.date 2026-05-01, updated 2026-10-08); App Control
  policy rules and file rules (ms.date 2026-10-28); Understanding App Control event IDs (ms.date
  2026-11-12, updated 2026-11-17).
- Enable memory integrity (ms.date 2026-10-21); OEM HVCI enablement (updated 2026-06-12); Driver
  compatibility with HVCI (ms.date 2023-03-23).
- Gradual rollout (updated 2025-07-18); printer end-of-servicing plan (ms.date 2025-05-09, updated
  2025-07-18); Windows Ready Print (2026-06-18); protected print mode (updated 2026-09-02);
  push-button reset overview (updated 2024-08-23); co-installer pages (updated 2025-06-20).
- Microsoft Support: "The Windows driver policy"; Windows.old removal after ten days (undated).
- microsoft.com: Windows 11 specifications; Extended Security Updates (checked 2026-12-10).

**Microsoft blogs:** Windows IT Pro blog, removing trust for the cross-signed driver program
(https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818,
2026-03-26, v3.0 2026-10-22); Hardware Dev Center "Removal of unwanted drivers from Windows Update"
(2025-06-19, v2.0 2026-02-24); Cloud-Initiated Driver Recovery
(https://techcommunity.microsoft.com/blog/hardware-dev-center/introducing-cloud-initiated-driver-recovery-for-windows-update/4519075,
2026-05-12); Windows Ready Print blog 4527563 (2026-06-12, v2.0 2026-10-19); the 2026-08-31 memory
integrity expansion post (cited by MSL and LIT).

**Live observations (2026-12-08):** Microsoft Update Catalog search and details pages
(`Search.aspx`, `ScopedViewInline.aspx`) for the public IDs in MSL 2.1 and CMP XC-14; NVIDIA driver
lookup (`gfwsl.geforce.com ... DriverManualLookup`, `dch=0` and `dch=1`); Lenovo
`download.lenovo.com/catalog/<MT>_<OS>.xml`; Dell `downloads.dell.com/published/pages/` and KB
000122176; HP `hpia.hpcloud.hp.com` reference files; ASUS support pages; local driver store, root
store and CodeIntegrity log on build 26200.

**Data sets:** pci.ids v2026.12.08 (https://pci-ids.ucw.cz/v2.2/pci.ids); usb.ids v2026.11.25
(https://usb-ids.gowdy.us/usb.ids); hwdata pnp.ids; LOLDrivers (https://www.loldrivers.io/api/drivers.csv,
Apache-2.0, snapshot 2026-12-08).

**Vendors:** Intel KB 000102734 (last reviewed 2026-04-13); NVIDIA UNIX legacy GPU page; vendor
pages listed in OEM 12 and CMP sources.

**Vulnerability records:** NVD CVE-2021-21551 and CVE-2025-59374 (both in CISA KEV); CVE-2025-3462,
CVE-2025-3463, CVE-2026-1880, CVE-2022-24140, CVE-2026-40677 (NVD published 2026-06-12) and the others
in OSS 11.

**Literature (via LIT):** Eclypsium on vulnerable signed drivers; POPKORN (38 bugs in 27 of 212
drivers); Carbon Black (34 drivers, 237 hashes); Check Point on Truesight variants (2025-02-24);
Duo Labs "Out-of-Box Exploitation" (2016, https://duo.com/assets/pdf/out-of-box-exploitation_oem-updaters.pdf);
heise 2024 test of driver updaters; Hoefler and Belli on benchmarking; Raasveldt et al. on fair
benchmarking; Gonzalez-Barahona et al. 2017 and Zerouali et al. 2019 on technical lag; The Update
Framework (freeze and mix-and-match attacks); Microsoft's unwanted-software criteria (updated
2026-12-05).
