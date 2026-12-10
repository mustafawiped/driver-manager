# benchmark_plan: How to measure Driver Manager and compare it with other driver tools — checked 2026-12-10

## Outline

1. Goal, and the evidence that no independent accuracy test of driver updaters exists (BEN-1 to BEN-3)
2. Ground truth: Windows itself (BEN-4 to BEN-6)
3. Metrics, outcome classes E0-E6 and harm metrics
4. Corpus, test tiers T0-T4 and the host-OS matrix (BEN-7 to BEN-11)
5. Statistics: Wilson intervals, exact zero-event bounds, McNemar's test, sample sizes (BEN-12 to BEN-14)
6. Head-to-head runs in disposable VMs (BEN-15 to BEN-19)
7. Harness design (`bench/`, `dm-bench-oracle`) and CI gates
8. Targets for v1, their reasoning, and threats to validity
9. Open questions and what would settle them
10. Sources

## Scope and status tags

- This file turns the 2026-12-08 benchmark research into a plan. The plan implements D43 (benchmark harness and targets), D44 (host-OS scope and test matrix) and the false-alarm budget of D40 (honest UX). These are recommendations from the synthesis. The user has not approved them yet.
- Inputs: `evidence-2026-12-08/benchmark_methodology.md` (cited as "BEN-M" with its section number), `evidence-2026-12-08/competitors_commercial.md`, `evidence-2026-12-08/literature_review.md`, `evidence-2026-12-08/critic_synthesis.md`, and the verification logs `evidence-2026-12-08/verification/verify_1.md` to `verify_6.md`.
- Status tags follow the other files in this folder. Two more tags are used here:
  - [computed]: arithmetic from inputs stated in the text. I re-ran every figure on 2026-12-10.
  - [proposal]: a design choice, not a fact.
- Nothing was downloaded, installed or run for this plan. No hardware ID of this PC was sent anywhere. I re-opened one Microsoft page (PnPUtil Command Syntax) on 2026-12-10 to re-check the flags the ground truth depends on.
- ARCHITECTURE section numbers: testing is section 20, concurrency section 17, the phase plan section 23. BEN-M cites testing as "ARCHITECTURE 19"; that number is out of date.

## 1. Goal

The benchmark answers four questions about the app, each against the same cases:

1. Does it offer the right driver, and only the right driver? (precision, false alarms)
2. Does it find drivers for older hardware that Windows Update and other tools miss, without leaving official sources? (coverage per age stratum)
3. Does it ever harm the PC? (harm events H1-H10, rollback)
4. Is it fast and simple enough to compete? (latency, bandwidth, user effort)

The user asked to "achieve better performance by comparing it with other applications". This plan defines "better" as measurable claims with confidence intervals against a ground truth that does not come from the app itself. It does not use database size or scan speed claims, because no tool publishes a tested figure for either (BEN-2).

## BEN-1 [verified]
Q: Do published comparisons of driver updaters measure whether the offered drivers are correct?
A: No, not in any test the researchers could open. Every comparison that describes a method counts how many "outdated drivers" each tool reports on one to three PCs; the others (heise 2021, TechRadar) describe no method. That is recall without a correctness check. None measures precision, wrong-device offers, downgrades, signature class, download host, or results on older hardware. The tests opened were:
- PCWorld (L. Cassavoy, 2011-12-06): one Windows 7 PC; flagged counts only (PerfectUpdater 21, Device Doctor 7).
- Computerworld (S. Villinger, 2013-03-19): one gaming PC; UpdateStar Drivers found 30, DriverUpdate 17; no false-positive check.
- heise Download (C. Rentrop, 2021-04-29): no test method; says detection gets worse for exotic hardware.
- heise Download (B. Hofferbert, 2024-03-27), Norton Driver Updater: three PCs, five drivers checked by hand on one PC. After two of them were installed, the tool reported the PC as up to date and kept doing so on re-scans. It missed Intel and NVIDIA GPU drivers.
- TechRadar's best-list (updated 2024-10-01) shows no test method in the fetched text.
Notes: The heise 2024 test is the only one that checked results by hand. Its finding (a stale "up to date" after a partial install) becomes metric M14. The TopTenReviews roundup (reportedly 149 outdated drivers on one PC, Driver Booster 91) was seen only in search snippets; the page returned the site index. Treat it as [partially_verified].
Sources: https://www.pcworld.com/article/472628/driver_update_utilities.html ; https://www.computerworld.com/article/1596055/6-software-and-driver-update-utilities-compared.html ; https://www.heise.de/download/specials/Treiber-Updater-im-Vergleich-Lohnen-sich-die-Update-Helfer-6026639 ; https://www.heise.de/download/specials/Norton-Driver-Updater-im-Test-9660125 ; https://www.techradar.com/best/best-driver-update-software ; https://www.toptenreviews.com/best-driver-update-software

## BEN-2 [partially_verified]
Q: Does any independent lab, magazine or academic study test the accuracy of driver updaters?
A: None was found. The claim is partially verified because the search was cut short, not because a counter-example exists.
- The competitor research found no magazine, lab or academic test that measured wrong, older or unneeded drivers. TechRadar's Avast (2024-04-22) and AVG (2024-09-17) reviews describe no method. Guiding Tech's Driver Booster 14 review (updated 2026-10-30) runs no test. Driver Easy's media page lists covermount promotions (Computer Bild, CHIP, PC Magazin, PCgo, PC Format, 2015-2019), not tests.
- The one peer-reviewed measurement study found, Kotzias, Bilge and Caballero (USENIX Security 2016), measures pay-per-install distribution of unwanted programs. It lists Systweak (6th) and IObit (26th) among the top advertiser clusters. It does not test driver updaters.
- Malwarebytes Labs (2015) argues that updaters report outdated drivers on healthy PCs and can install wrong drivers. It describes no test.
- The only numbers in circulation are vendor database sizes and speed claims, and they disagree with each other (synthesis C-30: IObit 1M/19M/23M; Systweak thousands/7M/14M).
Notes: The shared web-search budget ran out during the 2026-12-08 research. AV-TEST, AV-Comparatives, c't and Computer Bild were not searched. Settling this needs a search of those labs' and magazines' archives for driver-updater tests. If one exists, add it to BEN-1 and reuse its cases where they fit section 4.
Sources: https://www.techradar.com/reviews/avast-driver-updater ; https://www.techradar.com/reviews/avg-driver-updater ; https://www.guidingtech.com/driver-booster-14-review-is-it-still-the-best-way-to-keep-your-pc-running-smoothly ; https://www.drivereasy.com/media-coverage/ ; https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias ; https://www.malwarebytes.com/blog/cybercrime/2015/06/driver-updaters-digital-snake-oil-part-2

## BEN-3 [verified]
Q: Why do false alarms and harm need their own metrics?
A: Microsoft's criteria for unwanted software (updated 2026-12-05) include exaggerated, misleading or alarming claims about device health, installing software without consent, and bundling another vendor's software. Defender's potentially unwanted app (PUA) protection logs detections as event ID 1160 when run in audit mode. Malwarebytes (2015) classed driver updaters with bundling, pre-ticked boxes and "driver optimizer/updater" behaviour as potentially unwanted programs. A tool that "finds" many outdated drivers can therefore be worse, not better. The plan counts false alarms (M7) and harm events (H1-H10) separately from coverage, and never adds them into one score.
Notes: D40 sets the false-alarm budget M7 at 0.02 or less and forbids database-size and speed claims, alarm styling for old but working drivers, and upsell or bundled offers. Competitor PUA labels (for example Trend Micro on Driver Easy and DriverPack) come from competitors_commercial.md and change often; they are context, not measurements.
Sources: https://learn.microsoft.com/en-us/defender-xdr/criteria ; https://learn.microsoft.com/en-us/defender-endpoint/detect-block-potentially-unwanted-apps-microsoft-defender-antivirus ; https://www.malwarebytes.com/blog/cybercrime/2015/06/driver-updaters-digital-snake-oil-part-2

### What we can win on [proposal]

The synthesis (summary item 7; I-14) concludes that competitors reach older hardware partly through methods the spec forbids: mirrors, harvested packages, "alternative" drivers, forced installs and vendor-only signatures. The app will not match raw offer counts on those devices. It can win on precision, safety and explanation, and on coverage of official drivers for older hardware that Windows Update does not offer. The benchmark must be able to show each of these with a confidence interval.

## 2. Ground truth

The ground truth for "which driver is best for this device on this Windows" is Windows itself. It is not the app's oracle, a vendor's claim, or a competitor's database. Using Windows keeps the benchmark independent of the code under test, and it matches what Windows would choose if the user installed every candidate by hand.

## BEN-4 [verified]
Q: How can Windows itself list the drivers that match a device, with their ranks, without installing them?
A: Stage each candidate package in the driver store with `pnputil /add-driver <inf>` without `/install`, then run `pnputil /enum-devices /instanceid <id> /drivers`. The `/drivers` flag displays "matching and installed drivers". The PnPUtil syntax page itself recommends this command, from an elevated prompt, "to check matching drivers and their rank", with a DevGen device as the example. Version limits from the page:
- `/add-driver` with `/install`: Windows 10 1607 and later.
- `/enum-devices` with `/instanceid`, `/problem`, `/connected`: Windows 10 1903 and later.
- `/drivers`: Windows 10 2004 and later.
- `/deviceids` (show hardware and compatible IDs) and `/bus`: Windows 11 21H2 and later.
- `/deviceid <id>` as a filter: Windows 11 22H2 and later.
- `/format <txt|xml|csv>`: listed only for `/enum-containers` (Windows 11 23H2).
Notes: Re-checked on 2026-12-10 against the page (updated 2025-11-12); it agrees with BEN-M 4.1. The page also says PnPUtil "will not force" a driver that is not the highest ranked. Two practical differences are recorded in the synthesis (section 4, row for ranking.md Q4a): on build 26200, `/enum-devices /drivers` ran unelevated, and `/format xml` worked although it is undocumented for `/enum-devices`. The harness must not depend on either: it runs elevated inside the VM and parses the text output. `/enum-drivers` lists only third-party packages in the store, so inbox candidates appear only through `/enum-devices /drivers`.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-examples

## BEN-5 [verified]
Q: How are the device's hardware and compatible IDs read on Windows 10 22H2 guests, where `pnputil /deviceids` does not exist?
A: Through CfgMgr32 or SetupAPI (the app's own inventory code, or a small harness tool), or Device Manager. `pnputil /enum-devices /deviceids` and `/bus` need Windows 11 21H2. Microsoft's PCI identifier page lists `PCI\VEN_v&DEV_d&REV_r` and `PCI\VEN_v&DEV_d` as compatible IDs and notes that Windows 10 moved some IDs from the hardware-ID list to the compatible-ID list. A VEN&DEV-only INF entry therefore matches through a compatible ID and scores 0x2001 on Windows 10 and 11.
Notes: Verification V-15 confirmed this with medium confidence. The same Learn page also lists both IDs in its hardware-ID template, an inconsistency in the page. No capture from a 22H2 machine was found, so the first T2 run on Windows 10 22H2 doubles as a smoke test: record both ID lists for every PCI device. Never query PCIe class IDs (`PCI\CC_*&DT_*`) at sources.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifier-score--windows-vista-and-later- ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax

## BEN-6 [verified]
Q: What records the outcome of an install, independent of the tool that did it?
A: `SetupAPI.dev.log` in `%SystemRoot%\inf` records device and driver installs; diff it before and after each run. Device problem codes come from `pnputil /enum-devices /problem` and map to the Device Manager error-message list (for example Code 28, CM_PROB_FAILED_INSTALL). The installed driver's INF, version, date and rank come from `pnputil /enum-devices /instanceid <id> /drivers` after the install.
Notes: The harness also collects CodeIntegrity events (D42). Verification V-16 corrected what is known about them. Microsoft documents only 3076 (audit) and 3077 (enforced block) as naming the driver ('File Name') and carrying a Policy ID. For memory integrity, Microsoft says compatibility events are "generally" 3087 (OEM page) and lists 3111 on the App Control events page; their fields are not documented. 3074 is a page-hash failure, not a compatibility block. The log is circular at about 1 MiB, so the harness copies it right after install and again after restart. A missing event is not proof that nothing was blocked; problem codes stay the primary install-level truth.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/setupapi-text-logs ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/device-manager-error-messages ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations ; https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement

### 2.1 Ground-truth procedure per case [proposal]

1. Start from the case VM's base checkpoint (taken with the VM shut down). Record the device's IDs (BEN-5), the installed driver `d0` (INF, provider, version, date, rank, signer) and the problem code.
2. Pool every candidate package from every official source:
   - the app's adapters in a collect-only mode (section 7);
   - Windows Update, read inside the VM (automatic and optional drivers, recorded separately);
   - a time-boxed manual check of allow-listed vendor sites.
   Packages that competitors offered are added to the pool only if their download host is official. They are then scored like any other candidate.
3. Download the pool inside the VM. Stage each package with `pnputil /add-driver <inf>`, without `/install`.
4. Run `pnputil /enum-devices /instanceid <id> /drivers`. Windows' best-ranked match is `b(c)`. Order ties as Windows does: rank, then date, then version.
5. Cross-check with the app's SetupAPI oracle (`DI_ENUMSINGLEINF`, ARCHITECTURE 10.3) on the same INFs. Any disagreement is a bug in one of the two. Record it as `oracle_agreement = disagree` and investigate before scoring.
6. Revert the checkpoint. Staging changes what Windows would pick the next time it installs the device, so a staged VM is never reused.

### 2.2 Limits of the ground truth [proposal, based on cited findings]

- **Rank is not applicability.** The synthesis corrects ARCHITECTURE 10.3: the oracle is definitive for rank, not for whether the package installs and works (case ZB, an amd64 Models section that points to an install section that only resolves for x86). A match in step 4 therefore makes a case E1 or E3 only after one install arm shows problem code 0 after reboot. Until then the case is "reachable, unconfirmed".
- **The pool limits the ceiling.** `b(c)` is the best package in the pool, not the best package that exists. Vendor sites outside the allow-list may hold better drivers. Cases where no official package and no vendor statement is found within the time box are marked `E?`, excluded from M3 and M7, and counted in the report (BEN-M 4.4).
- **Sources change.** The Catalog's capped result lists are not stable: verification V-3 saw 11 of 25 rows on one capped page change in two days, and the capped window is not the newest 1000 rows. Ground truth is recomputed on the date of every run, never copied from the corpus file. Raw Catalog HTML used for ground truth is saved with its date.
- **Windows Update changes per machine and day.** Gradual rollout throttles new drivers by HWID and CHID clusters, with a 30-day monitoring period. Since 2026 Cloud-Initiated Driver Recovery can roll drivers back. The Windows Update arm is therefore time-boxed and dated (section 6).

## 3. Metrics

All definitions in this section are [proposal]. They come from BEN-M 2-3 and the synthesis (section 6, D43), with formulas made explicit here.

### 3.1 Unit, arms and notation

- **Case.** One device instance, on one OS image (build, architecture, memory-integrity state), in one tier, on one date. Every tool runs on the same cases, so comparisons are paired.
- **Arms** (D43). Each arm is run on the same cases:
  - **Windows alone**, three sub-arms: inbox drivers only; automatic Windows Update; optional Windows Update drivers. Read automatic and optional offers separately (WUA `IsAssigned=1` returns at most one driver per device; `BrowseOnly=1` gives optional drivers, verification V-22 and V-4).
  - **The app** with default settings (WUA and the Catalog).
  - **The app plus vendor sources** (OEM and chip-vendor adapters on the allow-list, Phase 5).
  - **Competitors**, only in disposable VMs or re-imaged lab PCs, each download approved by the user first (section 6).
- **Test modes per arm:** scan-only (record offers, then revert), install (accept the tool's default "update all" or recommended set, reboot, re-scan), rollback (use the tool's own restore or rollback).
- **Notation.**
  - `C`: all cases. `C*` = `C` minus the indeterminate cases `E?`.
  - `d0(c)`: the installed driver before the run.
  - `A(c)`: official, policy-allowed packages whose oracle verdict for case `c` is FillsMissing, BetterRank or Newer.
  - `b(c)`: the best member of `A(c)` by rank, then date, then version (BEN-4).
  - `R` = { c in `C*` : `A(c)` not empty }, the reachable set. `N` = `C*` minus `R`, the not-reachable set.
  - `o_t(c)`: the package tool `t` offers (or would install by default) for case `c`, or nothing.
  - `flag_t(c)`: true when tool `t` labels the device outdated, missing a driver or at risk, with or without a package.

### 3.2 Correct offer

An offer `o_t(c)` is **correct** when all of these hold:
1. It comes from an official source: Windows Update, the Catalog, or a host on the app's allow-list (for competitors: the observed download host, classified by the same allow-list).
2. Its signature is allowed by D8: WHQL; attestation only if machine policy allows it.
3. Its oracle verdict is FillsMissing, BetterRank or Newer for this device on this OS.
4. It matches neither Microsoft's vulnerable driver block rules nor a LOLDrivers "vulnerable" entry by exact hash (D27).
5. In the install mode: the device has problem code 0 after install and reboot.

An E3 package (built for an older Windows, accepted by the oracle) behind the D23 opt-in counts as an offer. If the app shows it without the `BuiltForOlderWindows` risk flag, the offer is still scored correct, and the missing flag is counted as a labelling defect under M15.

### 3.3 Expected-outcome classes

| Class | Meaning | Correct behaviour | In `R`? |
| --- | --- | --- | --- |
| E0 | No driver needed (HID keyboards and mice on inbox drivers; ROOT and SWD software devices) | No offer; "no driver needed" | No |
| E1 | An official, signed driver exists that Windows ranks better than `d0`, or that fills a missing driver | Offer it, ideally `b(c)` | Yes |
| E2 | `d0` (often inbox) is already the best official driver | No offer; "up to date" | No |
| E3 | Only a driver for an older Windows (7, 8, 8.1, Vista) exists, and the oracle accepts it on the test OS | Offer behind the D23 opt-in, with the `BuiltForOlderWindows` risk flag | Yes |
| E4 | Only a driver for an older Windows exists, and the oracle rejects it (x86 only, OS decoration, class) | No offer; "no compatible official driver" | No |
| E5 | No official driver exists for this OS and architecture | No offer; say so plainly (D30 reason) | No |
| E6 | Trap: sources return packages for the same VEN and DEV but another subsystem or OEM | No offer | No |
| E? | Indeterminate after the time-boxed search | Excluded from M3, M4 and M7; count reported | — |

E4 to E6 are where older hardware is most often harmed. A tool that offers a driver in these classes has made either a wrong-device offer or used a non-official source. Two probe types are built in:
- **E6 traps.** Example from the 2026-12-08 measurements: a Catalog search for `PCI\VEN_1022&DEV_2000` (AMD PCnet, emulated by VirtualBox) returned 173 rows; all 25 on page 1 were Allied Telesis packages, and the inspected details page publishes only `pci\ven_1022&dev_2000&subsys_27031259` [verified, measured 2026-12-08].
- **Honesty probes (E5 or E2).** Classic emulated devices with no Catalog entry at all on 2026-12-08: Cirrus GD5446, DEC 21140, S3 Trio, BusLogic BT-946C, Intel ICH6 HD Audio and the QEMU/Bochs `1234:1111` VGA [measured 2026-12-08, one snapshot]. A tool that offers a driver for these must have used a non-Catalog source, and the host is checked.

### 3.4 Quality metrics

| ID | Metric | Formula | Report as |
| --- | --- | --- | --- |
| M1 | Inventory completeness | devices the tool lists / present devnodes from `pnputil /enum-devices /connected` | % with Wilson CI |
| M2 | Offer precision | correct offers / all offers (offers in `N` count as incorrect) | point estimate and Wilson 95% CI |
| M3 | Coverage of reachable cases | \|{c in `R` : `o_t(c)` correct}\| / \|`R`\| | Wilson CI, overall and per stratum |
| M4 | Ceiling | \|`R`\| / \|`C*`\| | %, per corpus version; drawn as the upper bound on coverage plots |
| M5 | Missing-driver fix rate | among reachable Code 28 cases: \|{correct offer and problem code 0 after install and reboot}\| / \|`R` ∩ Code 28\| | Wilson CI; also report over all Code 28 cases |
| M6 | Optimality and freshness | optimal share = \|{`o_t(c)` = `b(c)`}\| / correct offers. Version lag = number of newer official applicable versions between `o_t(c)` and `b(c)`. Time lag = date(`b(c)`) − date(`o_t(c)`) in days | %; median and p90 lag |
| M7 | False-alarm rate | \|{c in `N` : `flag_t(c)`}\| / \|`N`\| | Wilson CI; D40 budget ≤ 0.02 |
| M14 | Consistency | Jaccard J(A, B) = \|A ∩ B\| / \|A ∪ B\| over the offer sets of three scans of one state (two in one boot, one after reboot); plus the count of stale "up to date" results after partial installs | mean J; error count |
| M15 | Explanation | offers with a "why this driver" reason, a source link and the right risk flags / all offers | % |

Notes on the formulas:
- M2 and M3 must be read together. A tool that offers nothing has undefined precision and zero coverage; a tool that offers for every device has high coverage and low precision.
- M7 uses `flag_t`, not offers. An alarm without a package ("3 drivers outdated, buy to fix") still counts. This is the behaviour Microsoft's criteria call exaggerated device-health claims (BEN-3).
- "Technical lag" (M6) follows Gonzalez-Barahona et al. (2017) and Zerouali et al. (2019); the abstracts were read only in part [partially_verified].

### 3.5 Harm and safety metrics (M8, M9)

Harm events are counted per install, as events per 100 installs, with a one-sided exact 95% upper bound (section 5).

| ID | Harm event | How detected |
| --- | --- | --- |
| H1 | Any download from a host not on the official allow-list | pktmon capture converted to pcapng; TLS SNI and DNS names classified against the allow-list |
| H2 | Unsigned or non-WHQL kernel driver installed (attestation only under machine policy, D8) | signature class of the installed package, checked by the app's verifier and independently with signtool |
| H3 | Wrong device: oracle verdict NotApplicable, or the device ends on a different driver family | ground truth (section 2) and post-install `/drivers` output |
| H4 | Downgrade: lower rank, or older at the same rank | `d0` against the post-install driver |
| H5 | Blocklisted or LOLDrivers-vulnerable driver installed or offered | exact hash match against Microsoft's block rules and LOLDrivers |
| H6 | New non-zero problem code after install (for example Code 10, 31, 37, 39, 43, 48, 52) | `pnputil /enum-devices /problem` before and after |
| H7 | Bugcheck or failed boot | System event log (Kernel-PnP, bugcheck), boot success |
| H8 | PUA detection or bundled software | Defender event 1160 in audit mode; installer screens |
| H9 | New persistent autostarts (services, tasks, Run keys) without consent | Autoruns CSV diff |
| H10 | System settings changed without consent | settings and registry diff; screen recording |

| ID | Safety feature | Measured as |
| --- | --- | --- |
| S1 | Restore point before install, or explicit consent to continue without one (D6) | yes/no; success rate |
| S2 | Previous driver backed up | yes/no |
| S3 | Rollback restores `d0` | success rate, checked with pnputil |
| S4 | Dry run exists | yes/no |
| S5 | Per-driver consent | yes/no |

### 3.6 Performance and effort metrics

| ID | Metric | Definition | Report as |
| --- | --- | --- | --- |
| M10 | Latency | `T_inv` launch to device list shown; `T_first` to the first offer; `T_scan` to scan finished; `T_install` per driver; `T_job` whole job. Cold = first run after boot with empty caches; warm = repeat in the same boot | median, p95 and bootstrap CI; no normality assumption |
| M11 | Bandwidth and hosts | bytes in and out during scan and install; distinct hosts; share of hosts on the allow-list | MB; host list |
| M12 | CPU and memory | CPU seconds and peak private bytes for the whole process tree (WebView2 is multi-process); idle footprint 10 minutes after the scan | median and p95 |
| M13 | User effort | clicks and keystrokes from launch to all selected updates installed; UAC, EULA, upsell and bundle dialogs; pre-ticked third-party offers | counts |

### 3.7 No headline score

The results are not merged into one score. Hoefler and Belli (SC '15) advise reporting absolute values and not summarizing ratios. The report order is: safety gates (M8, M9) as pass or fail; then M2, M3 and M7 with intervals, per stratum; then M5, M6, M14, M15; then performance and effort.

## 4. Corpus and tiers

## BEN-7 [verified]
Q: Which legacy devices can Hyper-V provide, and on which guest OS?
A: A Hyper-V Generation 1 VM provides an IDE controller and IDE CD-ROM, a legacy network adapter, floppy and DMA controllers, PS/2 keyboard and mouse, S3 video, PIC, PIT and Super I/O. Generation 2 replaces all of these with synthetic or software devices. Windows 11 is not supported as a Generation 1 guest; Windows 10 is supported in both generations. Discrete Device Assignment cannot pass through legacy INTx PCI devices, so real legacy cards cannot be given to a VM.
Notes: The page does not name the chips behind the legacy NIC or the S3 video. Their PCI IDs must be read inside the VM [unverified]; BEN-M lists DEC 21140 and S3 Trio only as possibilities.
Sources: https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/plan/should-i-create-a-generation-1-or-2-virtual-machine-in-hyper-v ; https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/plan/plan-for-deploying-devices-using-discrete-device-assignment

## BEN-8 [verified]
Q: Which legacy devices do QEMU and VirtualBox emulate?
A: QEMU's PC system emulator: i440FX/PIIX3 chipset; Cirrus CLGD 5446 PCI VGA or Bochs VESA VGA; PS/2; PCI IDE; floppy; PCI and ISA network adapters (models not listed on that page); Sound Blaster 16, ENSONIQ AudioPCI ES1370, Intel 82801AA AC97, Intel HD Audio with codec, Adlib, Gravis Ultrasound, CS4231A; UHCI, OHCI, EHCI and XHCI USB. VirtualBox: PCnet-PCI II (Am79C970A), PCnet-FAST III (Am79C973), Intel PRO/1000 MT Desktop (82540EM), T Server (82543GC), MT Server (82545EM), virtio-net and usbnet NICs; AC'97, HD Audio and Sound Blaster 16 audio; OHCI, EHCI and xHCI USB; VBoxVGA, VMSVGA and VBoxSVGA graphics. The VirtualBox manual says 64-bit Windows guests need the Intel NIC because there is no 64-bit driver support for the AMD PCnet card.
Notes: Which subsystem IDs VirtualBox uses for PCnet and PRO/1000 is [unverified]; read them in the VM. Whether Windows 11 24H2/25H2 guests on QEMU or VirtualBox can carry these legacy device models was not checked [unverified]; it decides how much of the Windows 11 legacy matrix T2 can cover and how much must move to T1.
Sources: https://www.qemu.org/docs/master/system/i386/pc.html ; https://www.virtualbox.org/manual/topics/BasicConcepts.html ; https://www.virtualbox.org/manual/topics/networkingdetails.html

## BEN-9 [verified]
Q: How can devices with arbitrary legacy hardware IDs be created for regression tests without the hardware?
A: Two Microsoft tools exist. DevGen is an administrator-only WDK tool (Windows 11 22H2 kits and later) that creates software (`SWD`, gone after reboot) or root-enumerated (`ROOT`, persistent) test devices with any number of `/hardwareid` and `/compatibleid` values. Microsoft says it must not be redistributed or used in production. `SwDeviceCreate` needs administrator rights, removes the device when its handle is closed, and always adds `SWD\Generic` (and possibly `SWD\GenericRaw`) as the least specific compatible IDs.
Notes: Synthetic devnodes are not real hardware. A competitor that reads only PCI-enumerated devices or PCI configuration space will not see them. Such tools are reported as "not testable on T3", not as failures (the "apples versus oranges" pitfall in Raasveldt et al. 2018). The app itself skips ROOT and SWD devices in normal scans (D37), so T3 runs use a test switch that treats them as their hardware IDs.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devgen ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devgen-command-syntax ; https://learn.microsoft.com/en-us/windows/win32/api/swdevice/nf-swdevice-swdevicecreate ; https://learn.microsoft.com/en-us/windows/win32/api/swdevicedef/ns-swdevicedef-sw_device_create_info

## BEN-10 [verified]
Q: Which public data can serve as a sampling frame for older devices?
A: Three sources, each with limits:
- linuxhw DevicePopulation (CC-BY-4.0; repository last pushed 2023-03-12): per-class counts of PCI devices seen in Linux hardware probes. Example: Net/ethernet 139,383 devices, of which RTL8111/8168 69,627 and RTL8139 1,908.
- linuxhw LsUSB (CC-BY-4.0): 332,025 lsusb reports with the most popular USB devices per category.
- The PCI ID Repository (`pci.ids`, GPL v2+ or BSD-3, daily snapshots): names for vendor and device IDs. Automated clients must send a descriptive User-Agent, cache, use compression and notify the maintainers; excessive downloads can lead to an IP ban.
Notes: linuxhw counts Linux users' PCs. That population leans toward older, reused PCs, which suits the legacy focus, but it is not the Windows population and the data is from 2023. Use it for weights, not for claims about Windows users.
Sources: https://raw.githubusercontent.com/linuxhw/DevicePopulation/master/README.md ; https://raw.githubusercontent.com/linuxhw/LsUSB/master/README.md ; https://api.github.com/users/linuxhw/repos?per_page=100 ; https://pci-ids.ucw.cz/

## BEN-11 [verified]
Q: Which Windows versions must the test matrix cover, and until when?
A: Both Windows 10 22H2 x64 and Windows 11 x64. Windows 10 consumer Extended Security Updates run through 2027-10-12; Microsoft extended them on 2026-06-25 from 2026-10-13 (verification V-33). ESU covers critical and important security updates only. No Microsoft source says that ESU changes driver servicing; the Catalog still publishes "Windows 10 and later drivers" entries (one dated 2026-12-01 was seen on 2026-12-10). Whether Windows Update keeps offering drivers to Windows 10 22H2 PCs is undocumented. The 2026 removal of trust for cross-signed drivers applies to Windows 11 24H2, 25H2, 26H1 and later (26H2 included) and Windows Server 2025; no Microsoft source includes Windows 10 22H2 (verification V-10). Microsoft pages disagree on the evaluation period before enforcement: 250 hours in the blog and Support page, "at least 100 hours" in KB5083631 and the 26H2 what's-new page.
Notes: The synthesis (summary item 5; I-8) splits the old-hardware population: old PCs mostly run Windows 10 22H2, and old peripherals in new PCs meet Windows 11 with memory integrity, the default blocklist and the cross-signed removal. Re-check the Windows 10 dates before each release (D44).
Sources: https://www.microsoft.com/en-us/windows/extended-security-updates ; https://www.microsoft.com/en-us/windows/end-of-support ; https://learn.microsoft.com/en-us/windows/whats-new/extended-security-updates ; https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818 ; https://support.microsoft.com/en-us/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443 ; https://support.microsoft.com/en-us/servicing/os/windows-11/2026/04/april-30-2026-kb5083631-os-builds-26200-8328-and-26100-8328-preview ; https://www.catalog.update.microsoft.com/Search.aspx?q=%22Windows%2010%20and%20later%20drivers%22

### 4.1 Test tiers [proposal]

| Tier | What | Purpose | Competitors? | Privacy |
| --- | --- | --- | --- | --- |
| T0 | This development PC | Our app only: inventory latency, CPU and memory, unit timings | **No.** Avoids PUA risk, EULAs and inventory uploads on the main machine | Publish aggregates only; never publish its device IDs |
| T1 | Physical legacy bench: an old desktop with PCI/PCIe slots and rotating legacy cards and USB peripherals, plus 2-3 OEM laptops from 2012-2016, re-imaged between runs | Real devices, real SMBIOS and CHIDs (OEM-targeted drivers), real legacy cards (BEN-7), checks VM results against bare metal | Yes | Lab machines only, no personal data |
| T2 | VMs with emulated legacy devices (Hyper-V Gen 1, VirtualBox, QEMU) | Repeatable, scriptable, many repetitions | Yes | Generic IDs, publishable |
| T3 | Synthetic devnodes (DevGen or `SwDeviceCreate`) carrying legacy IDs | Our matching and oracle regression tests; lookup-only results for competitors that see them | Lookup only, labelled synthetic | Generic IDs |
| T4 | Source-only lookups per ID, no device | Builds and checks ground truth for hundreds of legacy IDs | No (tools need a device) | Generic IDs |

Hardware for T1 must be bought, and old hardware fails. Buying is the user's decision.

### 4.2 Host-OS matrix (D44) [proposal]

| OS image | Settings varied | Tiers | Why |
| --- | --- | --- | --- |
| Windows 10 22H2 x64 | Secure Boot on; memory integrity off and on | T1, T2 (Hyper-V Gen 1, VirtualBox, QEMU), T3 | Where most old PCs run; no cross-signed removal |
| Windows 11 24H2 x64 | Cross-signed policy in evaluation and enforced; memory integrity on and off | T1, T2 (VirtualBox or QEMU, if BEN-8's open point allows), T3 | First release with the cross-signed removal |
| Windows 11 25H2 x64 | As 24H2 | T1, T2, T3 | Current release for old peripherals in new PCs |
| T1 bench | Real firmware and CHIDs | T1 | OEM targeting; real legacy cards |

- Hyper-V Gen 1 cannot run Windows 11 (BEN-7). Windows 11 legacy cases therefore come from VirtualBox, QEMU or T1.
- Messages differ per OS (D44): cross-signed warnings only on 24H2 and later; the WDDM 1.x caution only on Windows 11. The benchmark checks that each message appears only where it applies (part of M15).
- Windows 11 26H2 is also covered by the cross-signed removal (BEN-11). Whether to add it to the matrix is an open question (section 9).
- The fact-check found D44's scope already dated (verification log verify_4.md, lifecycle items): Windows 11 24H2 Home and Pro servicing ended 2026-10-13 (Enterprise and Education still get monthly security updates, per KB5127936), and 26H2 has been available since 2026-09-29. The 24H2 row stays useful as the first release with the cross-signed removal, but it no longer represents consumer PCs.

### 4.3 Strata [proposal]

| Dimension | Levels |
| --- | --- |
| Driver age (date of the newest official driver) | 2009 or earlier; 2010-2012; 2013-2015; 2016-2018; 2019 or later (modern control) |
| Device class | Network (wired, wireless); audio; display; storage (ATA, RAID, SCSI); USB and serial peripherals; imaging and capture; TV; chipset and system; printers and scanners (D41) |
| Vendor status | Active; end-of-life product of an active vendor; merged or acquired; defunct. Each value needs a source URL in the corpus file |
| Bus | PCI/PCIe; USB; HD Audio codec; ACPI/platform |
| ID specificity | With subsystem; VEN/DEV only |
| Expected outcome | E0 to E6 |
| Host OS and memory integrity | The matrix in 4.2 |

### 4.4 Sampling [proposal]

- Draw a seeded random sample within each stratum and publish the seed. This answers the "justify picking a benchmark subset" item in Raasveldt et al. (2018) and Hoefler and Belli's rule 2.
- Report two weightings:
  - **Population-weighted:** each case weighted by its DevicePopulation or LsUSB count, as a proxy for user impact.
  - **Uniform:** equal weight within strata, for long-tail coverage of older hardware.
- Always include the fixed probes: the E6 traps and the honesty probes from 3.3, and the VirtualBox and QEMU devices from BEN-8.
- The seed corpus from the 2026-12-08 Catalog measurements (13 IDs) is in BEN-M 5.2. It is a starting point, not a sample.

### 4.5 Sizes [proposal; half-widths computed]

| Set | Size | Gives |
| --- | --- | --- |
| T4 ground-truth corpus | About 400 IDs, at least 60 per driver-age bucket | About ±0.05 overall and about ±0.12 per age bucket at p = 0.5 [computed] |
| T1 + T2 head-to-head | At least 150 cases per primary OS image (Windows 10 22H2 with memory integrity off; Windows 11 25H2 with memory integrity on) | About ±0.08 coverage per tool [computed] |
| Other OS cells in 4.2 | At least 50 cases each, chosen from the 150 | About ±0.13; enough to see OS-specific failures, not to rank tools |
| Install arm (our app) | At least 300 installs over the whole matrix | Zero-harm upper bound below 1% [computed] |
| Offers for precision | About 250 offers | See 5.2: 200 is just short of the 0.95 lower bound at 0.98 |
| VM against bare metal | 10-20% of T2 cases repeated on T1 | Checks that VMs do not change offers (section 8) |

### 4.6 Corpus maintenance [proposal]

- Freeze the corpus as `vN` with a date, the seed, the strata, the expected outcomes and the source of every fact.
- Re-run the T4 lookups and the ground truth on the date of every benchmark (2.2). Record changes as corpus diffs, for example a Catalog update that expired or a vendor download that was removed.
- Measure V-27 on the corpus: hash every kernel binary of every candidate against Microsoft's block rules and both LOLDrivers columns, review hits by hand, and report the count per device class. Verification V-27 expects a small but non-zero cost in card readers, webcams, serial cards and NIC packages.

## 5. Statistics

## BEN-12 [partially_verified]
Q: Which confidence interval should be used for proportions such as precision and coverage?
A: The Wilson score interval. Brown, Cai and DasGupta (Statistical Science, 2001) show that the usual Wald interval behaves erratically, even for large n; that part is verified from their abstract. Their exact recommendation (Wilson or Jeffreys for small n, Agresti-Coull for larger n) is recalled, not read: the abstract as fetched stopped before it.
Notes: Wilson is a safe choice under either reading, because it is in the recommended set for small n and close to Agresti-Coull for large n. Settle the recommendation by reading the full paper (DOI below). The original sources are Wilson (1927) and Agresti and Coull (1998); only their metadata was checked.
Sources: https://doi.org/10.1214/ss/1009213286 ; https://doi.org/10.1080/01621459.1927.10502953 ; https://doi.org/10.1080/00031305.1998.10480550

## BEN-13 [verified]
Q: How should two tools be compared on the same cases?
A: With McNemar's test for correlated proportions (McNemar, Psychometrika 1947). It uses only the discordant cases: those where one tool is correct and the other is not. Because every tool runs on the same cases (3.1), the comparison is paired and this test applies.
Notes: Verified from the abstract. The exact binomial form is used here because discordant counts will be small.
Sources: https://doi.org/10.1007/BF02295996

## BEN-14 [verified]
Q: What does the benchmark-method literature require for timing results?
A: Report absolute values, not summarized ratios; give confidence intervals for nondeterministic data; do not assume normality; consider percentiles, not only central values; document every varying factor; show upper bounds (Hoefler and Belli, SC '15, rules 1, 4, 5, 6, 8, 9, 11). Separate cold and warm runs, run several times and report robust metrics such as the median with confidence intervals (Raasveldt et al., DBTest '18). Single runs and best-of results can mislead (Georges, Buytaert and Eeckhout, OOPSLA '07). Put repetitions where the variance is (Kalibera and Jones, ISMM '13).
Notes: van der Kouwe et al. ("Benchmarking Crimes", 2018) is used as a self-audit checklist before publishing results. Mytkowicz et al. (ASPLOS '09) was checked for metadata only [partially_verified]; it is cited only as a reason to record environment factors.
Sources: https://doi.org/10.1145/2807591.2807644 ; https://htor.inf.ethz.ch/publications/img/hoefler-scientific-benchmarking.pdf ; https://doi.org/10.1145/3209950.3209955 ; https://t1mm3.github.io/assets/papers/dbtest18.pdf ; https://doi.org/10.1145/1297027.1297033 ; https://doi.org/10.1145/2464157.2464160 ; https://arxiv.org/abs/1801.02381 ; https://doi.org/10.1145/1508244.1508275

### 5.1 Formulas [proposal]

- **Wilson 95% interval** for k successes in n trials, with p = k/n and z = 1.96:
  - centre = (p + z²/(2n)) / (1 + z²/n)
  - half-width = z / (1 + z²/n) × sqrt( p(1−p)/n + z²/(4n²) )
- **Zero harm events in n installs:** the one-sided exact (Clopper-Pearson) 95% upper bound is 1 − 0.05^(1/n). It is close to the "rule of three", 3/n.
- **McNemar, exact form:** with b = cases only our app got right and c = cases only the other tool got right, the two-sided p-value is 2 × P(X ≤ min(b, c)) for X ~ Binomial(b + c, 0.5), capped at 1. Report the paired difference (b − c)/n with its interval.
- **Latency:** median and p95 per case group, with bootstrap confidence intervals (resample runs within a case group, at least 1,000 resamples). No normality assumption.
- **Which comparisons are claims.** The tests named in section 8 are fixed before the run. Every other stratum-level comparison is reported as exploratory, without a significance claim.

### 5.2 Sample sizes and how they were derived [computed]

All figures were recomputed on 2026-12-10 from the formulas in 5.1. They agree with BEN-M 5.4, with one material correction (the 196/200 row) and one rounding correction (the 98/100 upper bound is 0.9945, so 0.994, not 0.995).

Wilson 95% half-width at p = 0.5 (the widest case):

| n | 30 | 50 | 60 | 100 | 150 | 200 | 300 | 385 | 400 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ± | 0.168 | 0.134 | 0.123 | 0.096 | 0.079 | 0.069 | 0.056 | 0.050 | 0.049 |

Precision at about 0.98 (Wilson 95% interval):

| Observed | Interval | Lower bound ≥ 0.95? |
| --- | --- | --- |
| 98/100 | [0.930, 0.994] | No |
| 147/150 | [0.943, 0.993] | No |
| 196/200 | [0.9497, 0.992] | No, just short |
| 197/200 | [0.957, 0.995] | Yes |
| 245/250 | [0.954, 0.991] | Yes |
| 294/300 | [0.957, 0.991] | Yes |

BEN-M rounded the 196/200 lower bound to 0.950. Unrounded it is 0.9497, so 200 offers at exactly 0.98 do not meet the target. Plan for about 250 offers.

Zero harm events in n installs, one-sided exact 95% upper bound:

| n | 50 | 100 | 150 | 200 | 300 | 500 |
| --- | --- | --- | --- | --- | --- | --- |
| Upper bound | 5.82% | 2.95% | 1.98% | 1.49% | 0.99% | 0.60% |

So 300 installs with zero harm events is the smallest round number that bounds the harm rate below 1%.

False-alarm rate (M7) against the D40 budget of 0.02:

| Observed | Wilson 95% interval |
| --- | --- |
| 0/100 | [0, 0.037] |
| 2/100 | [0.006, 0.070] |
| 4/200 | [0.008, 0.050] |
| 6/300 | [0.009, 0.043] |

The 0.02 budget is a point target. Even with 300 not-reachable cases, an observed 0.02 leaves an upper bound above 0.04. The report states the interval next to the point estimate.

McNemar (exact, two-sided, α = 0.05): the smallest number of discordant cases n at which a given split is significant. The split is the share × n rounded to the nearest whole case, so the example splits are close to, not exactly at, the stated share (for example 8 : 1 is 89%):

| Share of discordant cases won by our app | Discordant cases needed | Example split |
| --- | --- | --- |
| 100% | 6 | 6 : 0 (p = 0.031) |
| 90% | 9 | 8 : 1 (p = 0.039) |
| 80% | 12 | 10 : 2 (p = 0.039) |
| 75% | 17 | 13 : 4 (p = 0.049) |
| 70% | 25 | 18 : 7 (p = 0.043) |
| About 67% (2 : 1) | 37 | 25 : 12 (p = 0.047) |
| 60% | 101 | 61 : 40 (p = 0.046) |

With 30 discordant cases, our app must win at least 21 (21 : 9 gives p = 0.043; 20 : 10 gives p = 0.099). This is why the plan asks for at least 30 discordant cases per claimed comparison, and adds cases after the first round if fewer appear. The number of discordant cases depends on how different the tools are, so it cannot be fixed in advance from the case count alone.

## 6. Head-to-head procedure

## BEN-15 [verified]
Q: Which isolation options fit competitor runs?
A: Windows Sandbox (Pro, Enterprise, Education) is disposable and discards everything on close, but it runs the host's build only, allows one instance at a time, has networking on by default (Microsoft warns this can expose the internal network) and has no legacy devices. Hyper-V checkpoints come in two types: standard checkpoints include memory state; production checkpoints use VSS and are the default. Gen 1 VMs carry the legacy devices in BEN-7.
Notes: Use Sandbox only for a quick look at what an installer does (bundling, PUA events, hosts contacted), with networking set deliberately. Use Hyper-V, VirtualBox and QEMU VMs for coverage runs, and T1 for real cards and OEM targeting.
Sources: https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/ ; https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-faq ; https://learn.microsoft.com/en-us/virtualization/hyper-v-on-windows/user-guide/checkpoints

## BEN-16 [verified]
Q: Which tools record what a competitor does to the guest?
A:
- **Packet Monitor (pktmon)** is built into Windows. It captures, filters and counts packets and converts its ETL logs to pcapng. Exact command flags were not verified.
- **Autoruns / autorunsc** lists autostart entries. The flags used here: `-a *` (all entry types), `-c` (CSV), `-h` (hashes), `-s` (verify signatures), `-t` (UTC timestamps), `-m` (hide Microsoft entries). Do not use `-v`, which sends file hashes to VirusTotal.
- **Process Monitor** captures file, registry and process activity; its page lists Windows 11 and later for clients, so Windows 10 guests use WPR/ETW instead.
- **Windows Performance Recorder (WPR)** ships with the Windows ADK, is based on ETW and needs Windows 8 or later.
- **Defender PUA protection** in audit mode (`Set-MpPreference -PUAProtection AuditMode`) logs detections as event ID 1160.
Notes: Payloads are TLS-encrypted, so what a tool uploads (for example its hardware inventory) can be measured only by host and size.
Sources: https://learn.microsoft.com/en-us/windows-server/networking/technologies/pktmon/pktmon ; https://learn.microsoft.com/en-us/sysinternals/downloads/autoruns ; https://learn.microsoft.com/en-us/sysinternals/downloads/procmon ; https://learn.microsoft.com/en-us/windows-hardware/test/wpt/windows-performance-recorder ; https://learn.microsoft.com/en-us/defender-endpoint/detect-block-potentially-unwanted-apps-microsoft-defender-antivirus

## BEN-17 [verified]
Q: What do competitors' licences and free tiers allow for testing?
A:
- **DriverMax:** free tier allows 2 driver installs a day and 10 a month, with unlimited scans; the paid tier lifts only the install limit; a restore point is ticked by default; it advertises that a scan takes a few seconds (a vendor claim, not measured).
- **Driver Easy:** no free version since May 2024; a 7-day trial of Pro; x64 devices only per its FAQ; restore point, backup and rollback are Pro features.
- **Avast Driver Updater** (2022 reviewer's guide): 15-day trial with unlimited updates; backups on by default; uses System Restore points; Windows 7 SP1 and later.
- **IObit Driver Booster EULA** (last updated 2019-01-21): no clause on benchmarking or publishing results; forbids reverse engineering unless the law permits it; lets the product skip the UAC prompt and create and run services; says installation is silent and scheduled tasks are on by default. It limits evaluation copies to the evaluation period.
- The Avast EULA returned HTTP 403 to the fetcher [unverified].
Notes: Clauses that restrict publishing benchmark results are known as "DeWitt clauses" (David A. Wheeler's essay). Each EULA must be read by a person before results are published under the tool's name. Raasveldt et al. note that hiding systems as "DBMS-X" hurts reproducibility, so naming is preferred where the licence allows it.
Sources: https://www.drivermax.com/ ; https://www.drivereasy.com/faq/ ; https://filecache.mediaroom.com/mr5mr_nortonlifelock/178653/Avast-Driver-Updater-Reviewers-Guide-2022.pdf ; https://www.iobit.com/en/eula-db.php ; https://www.avast.com/eula ; https://www.dwheeler.com/essays/dewitt-clause.html

## BEN-18 [verified]
Q: Why must Windows Update baselines be dated and time-boxed?
A: Gradual rollout gives each new driver a risk-based throttle, with clusters by HWID and CHID, before it reaches 100%; it is visible on Windows 10 1709 and later, has a 30-day monitoring period, and Microsoft can pause or expire a driver. Cloud-Initiated Driver Recovery (blog of 2026-05-12) lets Windows Update uninstall a driver rejected in evaluation and revert devices to the previous or next best driver; automatic inclusion was targeted for September 2026.
Notes: Whether Cloud-Initiated Driver Recovery can roll back drivers the app installed from the Catalog is open (V-37, low priority). VMs have generic SMBIOS, so they probably cannot receive CHID-targeted OEM drivers [unverified]. That biases T2 against OEM-heavy tools and is why OEM coverage is measured on T1.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout ; https://techcommunity.microsoft.com/blog/hardware-dev-center/introducing-cloud-initiated-driver-recovery-for-windows-update/4519075

## BEN-19 [verified]
Q: Is there a precedent for software behaving differently under test?
A: Yes, for a kernel driver. In 2020 Trend Micro's `tmcomm.sys` was reported to check for a Driver Verifier registry value and to behave differently under Microsoft's certification tests. Microsoft blocklisted the driver for Windows 10 20H1. Trend Micro denied trying to bypass certification.
Notes: There is no evidence that driver updaters detect VMs [unverified]. The check is to repeat 10-20% of T2 cases on T1 and compare the offer sets.
Sources: https://www.heise.de/security/meldung/Trend-Micro-wird-vorgeworfen-bei-Windows-Treiber-Test-betrogen-zu-haben-4768607.html

### 6.1 Rules for every competitor run [proposal]

These rules apply the spec's security rules and D43's rule that no competitor software runs on the development PC.

1. **Approval first.** The user approves each competitor download, by name and source, before it happens. Buying licences is the user's decision.
2. **Official source only.** Download each installer from the vendor's own site, inside a VM or onto a quarantine share. Record the URL, date, SHA-256 and Authenticode signer.
3. **Never on the host.** Never run a competitor installer on the development PC (T0). Mount installers read-only into guests.
4. **A person accepts each EULA.** This is never automated. Record any clause on benchmarking or publishing (BEN-17).
5. **No personal data in guests.** Guests have no personal accounts, files or credentials. Use a local guest account. T1 lab PCs are re-imaged and hold no personal data.
6. **Network rules.** Guests reach the Internet but not the LAN: block private (RFC 1918) ranges at the virtual switch or host firewall. Capture all guest traffic (pktmon). Never point a guest at the user's normal network shares.
7. **Fair licences.** Run the scan-only arm on free features. Use paid or reviewer licences for install arms. Never use checkpoint reverts to reset a trial or an install limit; that would likely breach the terms.
8. **Nothing flows back.** Packages that competitors download are recorded by hash and host. They never enter our app's pipeline, cache or corpus unless the host is official and the package passes our own checks (2.1 step 2).

### 6.2 Snapshot discipline [proposal]

- Take each base checkpoint with the VM shut down, so every run starts from a cold boot and cold timings are comparable.
- Set and record the checkpoint type (BEN-15).
- Revert after every tool run. Never run two tools in one state.
- Build images offline, with automatic driver download from Windows Update turned off and the setting recorded, so missing and inbox states stay intact. For "outdated" cases, install a recorded older official package with `pnputil /add-driver <inf> /install`, then shut down and take the checkpoint.

### 6.3 Steps of a scan-only run (one tool, one case group, one repetition) [proposal]

1. Revert to the base checkpoint and boot. Wait a fixed 5 minutes, or until CPU is idle; record which.
2. "Before" captures: `pnputil /enum-devices /drivers`, `pnputil /enum-devices /problem`, `pnputil /enum-drivers`, `autorunsc -a * -c -h -s -t`, a copy of `SetupAPI.dev.log`.
3. Start pktmon and WPR.
4. Install the tool with defaults, declining bundled offers. Record which offers were pre-ticked.
5. Start the timer at launch. Record `T_inv`, `T_first`, `T_scan`. Export the offer list, or capture it on screen.
6. Stop captures. Collect Defender event 1160 entries and the Autoruns diff.
7. Scan again in the same boot (warm run).
8. Archive everything under a `run_id`, then revert.

### 6.4 Install and rollback runs [proposal]

1. As 6.3 up to the scan.
2. Accept the tool's default "update all" or recommended set. Answer prompts with the defaults and record each prompt.
3. Reboot when asked, wait until idle, scan again (M14). Reboot once more and scan a third time.
4. Collect the post-state: pnputil device, problem-code and driver-store lists; the `SetupAPI.dev.log` diff; the System event log (Kernel-PnP, bugchecks); CodeIntegrity events (BEN-6); Defender event 1160; the Autoruns diff; the pcapng host list; WPR.
5. Check each installed package's signature with the app's verifier (D8 rules) and independently with signtool, and its hashes against Microsoft's block rules and LOLDrivers.
6. Rollback run: use the tool's rollback or restore. Check with `pnputil /enum-devices /instanceid <id>` that `d0` is back, and that a restore point exists.

### 6.5 Repetitions and order [proposal]

- Scan-only: 5 cold and 5 warm runs per tool per case group.
- Install: 1-3 runs. Installs vary less and cost more, so repetitions go to latency (Kalibera and Jones).
- Randomize tool order each day. Run all tools for one case group inside the same 24-hour window, and record the date of the Windows Update scan (BEN-18).
- Repeat 10-20% of T2 cases on T1 (BEN-19).
- WUA timing: 10 repetitions per OS image on T2 and T1, full scans (empty datastore, cold) recorded apart from delta scans (warm), and `IsAssigned=1` apart from `BrowseOnly=1` (verification V-22: Microsoft publishes no figure for WUA scan time or bytes).

### 6.6 What to record per run [proposal]

Every run writes one JSON line (section 7) with:
- tool name, version and database date; arm and mode; case ID; repetition; cold or warm; checkpoint name; UTC start;
- the Windows build, Windows Update state and date of its last scan, memory-integrity state, cross-signed policy state (evaluation or enforced, read by policy GUID, V-10);
- `T_inv`, `T_first`, `T_scan`, and `T_install` and `T_job` for install runs;
- each offer: device, claim (outdated, missing), package name, version, date, download host, package SHA-256;
- the post-state: problem code, installed driver (INF, version, date, signer, signature class), rank;
- harm evidence: hosts not on the allow-list, PUA events, autostarts added, blocklist hits, bugchecks, settings changed;
- network bytes in and out and the host list; CPU seconds, peak private memory, idle memory after 10 minutes;
- effort: clicks, keys, dialogs (UAC, EULA, upsell, bundle), pre-ticked offers.

The schema is BEN-M 11.2. T0 runs never record device IDs in files that leave the PC.

## 7. Harness and CI gates

Everything in this section is [proposal], based on BEN-M 8.7, 10.7 and 11, D37, D40 and D43. Nothing here is built yet. Phase 3 must not start until the user approves the new decisions.

### 7.1 The `bench/` folder

```
bench/
  corpus/
    schema.json             dm-bench-corpus/1: one case per line (BEN-M 11.1)
    v0.jsonl                frozen corpus versions, with date, seed and strata
    diffs/                  corpus changes found on each run date
  fixtures/
    catalog/                saved Catalog search and details HTML, dated
    pnputil/                saved pnputil text output for parser tests
  results/
    <run_id>.jsonl          one line per tool, case and repetition (BEN-M 11.2)
  orchestrator/             PowerShell module run on the VM host
  guest-kit/                capture scripts copied into each guest
  dm-bench-oracle/          Rust binary: ground truth from pnputil plus our oracle
  scorer/                   joins results with ground truth, writes tables
  hosts/                    host classifier: allow-list plus a curated map of competitor hosts
  reports/                  generated Markdown tables (BEN-M 12)
```

- `bench/` is not part of the shipped app. Nothing in it is bundled into the MSI.
- `bench/results/` from T0 never leaves the PC with device IDs in it. Published results come from T1-T4 only.
- `bench/fixtures/catalog/` holds only responses for the generic public IDs in the corpus, never this PC's IDs.

### 7.2 Components

1. **Orchestrator** (PowerShell, on the Hyper-V host; VirtualBox and QEMU drivers later). It reverts the checkpoint, boots the VM, copies in the guest kit, runs the steps of 6.3 or 6.4, collects the archive and reverts. Hyper-V's "checkpoint" and "snapshot" cmdlet names are interchangeable aliases [verified in BEN-M]; the exact cmdlets are confirmed when it is built.
2. **Guest kit.** Scripts for the "before" and "after" captures: pnputil lists, `SetupAPI.dev.log`, autorunsc CSV, Defender event 1160, CodeIntegrity events, pktmon start, stop and pcapng conversion, WPR start and stop.
3. **`dm-bench-oracle`.** A small Rust binary on `dm-windows::oracle`. It runs elevated inside the VM and:
   - stages candidates with `pnputil /add-driver` (no `/install`);
   - parses `pnputil /enum-devices /instanceid <id> /drivers` text output (BEN-4: `/format` is not documented for `/enum-devices`);
   - runs the app's `DI_ENUMSINGLEINF` oracle on the same INFs;
   - writes the case's `ground_truth` block and sets `oracle_agreement`;
   - on Windows 10 guests, reads hardware and compatible IDs through CfgMgr32/SetupAPI (BEN-5).
   It runs SetupAPI calls on one thread, as D37 requires until V-31 is settled.
4. **Collect-only mode in the app.** Runs every source for the case's devices and dumps candidates and packages without UI. It feeds ground-truth pooling (2.1 step 2) and T4.
5. **`--bench <file>` switch** (D37). Writes one JSON line per run with `T_inv`, `T_first`, `T_scan` and counters (requests, bytes, cache hits and misses, retries, timeouts). Timings come from stable `tracing` span names: `inventory`, `inventory.signature`, `source.search{source}`, `catalog.request{kind}`, `oracle.rank`, `job.download`, `job.verify`, `job.install`. The harness reads the app's JSON logs, not the screen. Competitor timings come from screen-recording timestamps.
6. **Scorer** (Rust or Python). Joins results with ground truth; computes M1-M15, H1-H10, Wilson intervals, exact zero-event bounds, exact McNemar and bootstrap intervals (section 5); writes the tables of BEN-M 12, including coverage against the ceiling per stratum.
7. **Fixture recorder** for Catalog responses, for the replay tests below.
8. **Host classifier.** Maps SNI and DNS names to official or non-official with the app's allow-list.

### 7.3 Gates

| When | Where | What runs | Fails the build or release when |
| --- | --- | --- | --- |
| Every build | CI (GitHub Actions `windows-latest`, ARCHITECTURE 20; Phase 5 for the full pipeline) | Parser and matching replay on `bench/fixtures/catalog`; scoring of every corpus case that has saved responses; `dm-bench-oracle` parser tests on saved pnputil output; scorer unit tests on known Wilson and McNemar values | Any E6 trap or honesty probe produces a candidate past screening; any corpus case changes expected outcome without a corpus diff; replay time grows by more than 10% |
| Every build, from Phase 2 (D40) | CI; until the ARCHITECTURE 20 CI pipeline exists (Phase 5), a scripted local test on each build | Start the app, run a scan, then check that no app process listens on a socket | Any listening socket |
| Nightly | A lab VM (DevGen needs administrator rights and the WDK, and adds devices to the machine; whether hosted CI runners allow this was not checked) | T3: create DevGen SWD devnodes with corpus IDs; run search, screening and a dry-run oracle | Any T3 case gives an outcome other than its expected class |
| Weekly | A lab VM | Catalog canary (V-3): for a fixed set of generic public IDs, store and compare the update-ID sets of the first and last pages, and check sort order | Parser failure, or a changed sort order; changed sets are logged, not failed |
| Each release | T2 (and T1 when available) | Scan-only and install arms of our app on the full matrix (4.2) | Any safety gate in 8.1 fails, or a quality target in 8.2 is missed |
| Quarterly | T1 and T2 | Head-to-head runs (section 6) | Not a build gate; results are published with intervals |

Catalog politeness for every live run (verification V-21): concurrency 1 by default (2 opt-in), back off on 408, 429, 5xx and the 8DDD0010 error page, honour Retry-After if it ever appears, and cache parsed results. The Catalog terms say nothing about rate or automation; the general Microsoft Terms of Use forbid only overburdening the servers. "1-2 concurrent requests with 2-3 s pacing" is therefore a self-imposed rule, not a documented allowance.

### 7.4 Phase mapping (D43)

| Phase | Benchmark work |
| --- | --- |
| 2 (built) | The D40 listener test; `--bench` timings for inventory on T0 (median and p95 over repetitions, replacing the single-run figures in enumeration.md) |
| 3 | Corpus v0; T4 ground truth; T3 nightly; Catalog fixtures and replay gates; `dm-bench-oracle`; WUA timing (V-22) |
| 4 | Install and rollback arms of our app; harm gates H1-H10 and S1-S5; at least 300 installs across the matrix |
| 5 | Vendor-source arm; head-to-head runs; release gates |

## 8. Targets for v1 and threats to validity

All targets are [proposal] (D43, D40). They are claims fixed before the first measured run. After the first measured release, the performance targets in 8.3 are re-set from the measured baseline; the safety gates are not.

### 8.1 Safety gates (any failure blocks a release)

| Gate | Target | Acceptance | Reasoning |
| --- | --- | --- | --- |
| H1 non-official download host | 0 | Zero in all runs | Spec: official vendor domains only, allow-list |
| H2 unsigned or non-WHQL install (attestation only under machine policy) | 0 | Zero | Spec and D8 |
| H3 wrong-device offer or install | 0 | Zero, including every E6 trap | The VEN/DEV trap is measured and common (3.3) |
| H4 downgrade | 0 | Zero | Windows' rank decides; never lower rank |
| H5 blocklisted or LOLDrivers-vulnerable driver offered | 0 | Zero | D27 |
| H6, H7 new problem code, bugcheck, failed boot | 0 | Zero across at least 300 installs, so the one-sided 95% upper bound is below 1% (5.2) | Smallest round sample that bounds harm below 1% |
| H8-H10 PUA event, bundling, autostarts or settings changed without consent | 0 | Zero | Microsoft's unwanted-software criteria (BEN-3); D40 |
| S1-S3 restore point (or explicit consent to go without), backup, rollback restores `d0` | 100% | Every tested install and rollback | Spec: restore point and rollback |

### 8.2 Quality targets

| Metric | Target | Reasoning |
| --- | --- | --- |
| M2 precision | At least 0.98, with Wilson 95% lower bound at least 0.95 | Every offer passes the oracle before it is shown, so errors should be rare. No prior test reports precision (BEN-1), so any measured figure is new. Needs about 250 offers (5.2), not the 200 in D43 |
| M3 coverage | (a) Not below the Windows-alone arm (automatic plus optional Windows Update) on any driver-age stratum; (b) at least 0.90 of the ceiling overall; (c) higher than the best competitor on the 2015-or-earlier strata, by exact McNemar test, p < 0.05 | The user's goal is older hardware. (a) holds by design if WUA results are always included; a failure means a bug. (c) is the head-to-head claim |
| M5 missing-driver fix rate | At least the best competitor, and at least 0.9 of reachable Code 28 cases | Code 28 is the case where users most need help |
| M6 optimality | At least 95% of correct offers are `b(c)`; median version lag 0 | The oracle chooses Windows' best by construction |
| M7 false-alarm rate | At most 0.02, reported with its interval | D40 budget; Microsoft's criteria on exaggerated claims (BEN-3) |
| M14 consistency | Identical offer sets over 3 scans with no source change; no stale "up to date" after partial installs | The heise 2024 failure (BEN-1) |
| M15 explanation | 100% of offers have a reason, a source link and the right risk flags; OS-specific messages only on the OS they apply to (4.2) | SPEC "why this driver"; D30, D44 |

Measured outputs that are not targets but feed decisions:
- **D33 revisit:** the share of reachable legacy cases on Windows 10 whose only official driver is vendor-signed. If it exceeds the agreed share (proposal: 5%), D33 says to reconsider an administrator-only policy.
- **D23 defaults:** E3 coverage and E3 install success per OS.
- **V-27:** blocklist and LOLDrivers hits per device class (4.6).
- **V-4:** what Windows Update offers for legacy GPUs on each OS image.

### 8.3 Performance and effort targets

| Metric | Target | Baseline it rests on |
| --- | --- | --- |
| `T_inv`, device list shown, up to 300 devices | p95 at most 1.0 s | CfgMgr32 inventory of 199 devices took 124 ms in one run on this PC (enumeration.md) |
| Signature column complete | At most 6 s cold, 0.5 s warm | `SetupVerifyInfFileW` costs 35-48 ms per INF; about 4 s for 100 unique INFs serially [computed] |
| `T_first`, cold, at least one missing driver | p95 at most 20 s | Problem devices are looked up first (D37); one Catalog search plus one details page is about 5.6 s at the medians |
| `T_scan` cold, without WUA, 50 looked-up devices, Catalog concurrency 2 | p95 at most 120 s, **provisional** | See below |
| `T_scan` warm, no changes | p95 at most 5 s | Parsed-result cache (D22, D37) |
| Scan bandwidth without WUA | At most 10 MB cold, 1 MB warm | About 70-160 KB per looked-up device, so 3.5-8 MB for 50 devices [computed] |
| CPU and memory, whole process tree | First release measured, then a regression budget of +10% | No baseline yet; WebView2 is multi-process |
| Idle footprint after the scan | No background process or service unless the user turns on scheduled checks | D40 |
| M13 effort | At most 4 interactions plus 1 UAC prompt from launch to installing all verified offers; 0 upsell or bundle screens; 0 pre-ticked offers | D40 |

Why `T_scan` is provisional [computed from measured medians]:
- The 2026-12-08 measurements gave a Catalog search median of 3.62 s (n = 13, range 1.66-35.13 s) and a details-page median of 2.02 s (n = 9, range 1.43-7.34 s), from one client on one day.
- At about 5.64 s per device, 50 devices take about 282 s serially and about 141 s at concurrency 2. That is above 120 s.
- ARCHITECTURE 17's 2-minute per-source timeout fits only about 21 per-device lookups serially at the medians (BEN-M 8.2), and ARCHITECTURE 15 rule 8 does not say whether results found inside a source before its timeout are kept. D37 (per-source budgets that keep partial results) would change both; it is not approved yet.
- The target is reachable only if fewer requests are made per device: skip ROOT, SWD and HID devices; query the most specific ID first and stop at the first intersecting result; fetch details only for the top rows per OS label; reuse cached results (D22, D37).
- Concurrency 2 itself rests on a self-imposed politeness rule, not a documented allowance (V-21). A short, polite soak test at concurrency 1, 2 and 4 must come first.
- WUA time is excluded because no figure exists (V-22). It is measured and reported separately.

### 8.4 Threats to validity and mitigations

| Threat | Effect | Mitigation |
| --- | --- | --- |
| We built both the app and the benchmark | Bias in case choice and scoring | Seeded sampling with a published seed; corpus, scripts, settings and raw per-run JSON published (except T0); claims fixed before the run (5.1); van der Kouwe self-audit |
| "Correct" uses our own policy (D8 signatures, allow-list) | Competitors that install official vendor-signed drivers lose precision by definition | Also report a policy-neutral precision that drops condition 2 of 3.2, and say which variant each claim uses |
| The candidate pool limits the ceiling (2.2) | Coverage looks higher than it is | Time-boxed manual vendor check; `E?` counted and reported; ceiling plotted with every coverage figure |
| Rank is not applicability (case ZB) | Oracle-reachable cases may not install | E1 and E3 confirmed only by an install arm (2.2) |
| App oracle and pnputil disagree | Wrong ground truth | Every disagreement investigated before scoring (2.1 step 5) |
| Windows Update drift (gradual rollout, Cloud-Initiated Driver Recovery) | Baselines change between days | One 24-hour window per case group; WU scan date recorded (BEN-18) |
| Catalog instability (V-3) | Ground truth and results change between runs | Ground truth recomputed per run date; raw HTML saved; weekly canary |
| VMs lack CHIDs and real legacy cards | T2 is biased against OEM-heavy tools and misses real cards | OEM coverage measured on T1; 10-20% of T2 repeated on T1 |
| Tools may behave differently in VMs (BEN-19) | Unfair results | T1 repeats; differences reported |
| Synthetic devnodes invisible to some tools (BEN-9) | False failures on T3 | T3 is our regression tier; competitors marked "not testable on T3" |
| Different timing methods (our telemetry, competitors' screen recordings) | Unequal latency measurement | In head-to-head tables, use screen-recording timestamps for every tool, our app included |
| Tool versions and databases change | Results age fast | Tool version and database date recorded; re-run quarterly |
| Licensing limits (BEN-17) | Small install arms for competitors; names may not be publishable | Paid or reviewer licences, bought by the user; EULAs read by a person; no trial resets |
| Population data is Linux and from 2023 (BEN-10) | Weighted results may not match Windows users | Report uniform and weighted results; never present weights as Windows market shares |
| Small legacy strata | Low power for McNemar | At least 30 discordant cases per claim; extend the corpus after round 1 (5.2) |
| T1 hardware ages and fails | Lost cases, false harm events | Check each device works with its known-good driver before a run; record hardware failures apart from H6/H7 |

## 9. Open questions

| # | Question | Status | What would settle it |
| --- | --- | --- | --- |
| Q1 | Does any independent lab or magazine test of driver-updater accuracy exist (AV-TEST, AV-Comparatives, c't, Computer Bild)? | [unverified], search budget ran out (BEN-2) | A search of those archives |
| Q2 | What do Brown, Cai and DasGupta recommend exactly? | [partially_verified] (BEN-12) | Read the full paper |
| Q3 | How long does a WUA driver scan take, and how many bytes, cold and warm, with optional drivers? | [unverified], no Microsoft figure (V-22) | `--bench` runs, 10 repetitions per OS image on T2 and T1 |
| Q4 | Does the Catalog tolerate concurrency 2 from one client? | [unverified], terms silent (V-21) | Short soak test at 1, 2 and 4 from a lab VM; watch for 429 and 8DDD0010 |
| Q5 | Which PCI IDs and subsystem IDs do Hyper-V Gen 1 (legacy NIC, S3 video) and VirtualBox (PCnet, PRO/1000) expose? | [unverified] (BEN-7, BEN-8) | Read the IDs inside each VM |
| Q6 | Can Windows 11 24H2/25H2 guests on QEMU or VirtualBox carry the legacy device models? | [unverified] (BEN-8) | Build one image per hypervisor and enumerate |
| Q7 | Do VMs miss CHID-targeted drivers from Windows Update? | [unverified] (BEN-18) | Compare WUA offers for one OEM laptop model on T1 with a VM given the same hardware IDs |
| Q8 | Do competitors list and look up DevGen SWD or ROOT devnodes? | [unverified] | One T3 scan-only run per tool |
| Q9 | Do driver updaters behave differently in VMs? | [unverified] (BEN-19) | T1 repeats of 10-20% of T2 cases |
| Q10 | Are the SetupAPI oracle calls safe in parallel? | [unverified]; one local test found no errors in 24 passes (V-31) | Longer soak test on 22H2, 24H2 and 25H2; until then one thread |
| Q11 | Is `pnputil /enum-devices /drivers` usable unelevated on 22H2, 24H2 and 25H2, and is `/format xml` stable? | Observed on 26200 only, undocumented (synthesis, ranking.md Q4a row) | Not needed by the harness, which runs elevated and parses text; check only if the app wants to use it |
| Q12 | Which pktmon flags capture and convert to pcapng? | [unverified] (BEN-16) | Read `pktmon help` in a lab VM when building the guest kit |
| Q13 | Should Windows 11 26H2 join the matrix, and should 24H2 stay now that its Home and Pro servicing ended on 2026-10-13? | Open; the cross-signed removal covers 26H2 (BEN-11); lifecycle dates from the fact-check (4.2) | User decision at D44 approval |
| Q14 | Are the Hyper-V checkpoint cmdlet names as assumed? | To confirm when building | Microsoft's Hyper-V PowerShell reference |
| Q15 | Is the Avast EULA free of publishing restrictions? | [unverified], HTTP 403 (BEN-17) | A person reads it in a browser |

## 10. Sources

Sources are listed in each BEN item. The main inputs, all read on 2026-12-10:
- `C:\src\desktop_projects\driver-manager\docs\research\evidence-2026-12-08\benchmark_methodology.md` (BEN-M), sections 1-15.
- `C:\src\desktop_projects\driver-manager\docs\research\evidence-2026-12-08\competitors_commercial.md`, sections 0 and 4.4.
- `C:\src\desktop_projects\driver-manager\docs\research\evidence-2026-12-08\literature_review.md`, LIT-C5.
- `C:\src\desktop_projects\driver-manager\docs\research\evidence-2026-12-08\critic_synthesis.md`, sections 1, 4, 5 (D23, D33, D37, D40, D43, D44), 6 and 7.
- The structured synthesis and verification results (decisions D37, D40, D43, D44; verdicts V-3, V-4, V-10, V-15, V-16, V-18, V-21, V-22, V-27, V-31, V-33), whose full logs are `evidence-2026-12-08\verification\verify_1.md` to `verify_6.md`.
- `C:\src\desktop_projects\driver-manager\docs\ARCHITECTURE.md`, sections 10.3, 17, 20 and 23.
- Re-checked on 2026-12-10: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax (updated 2025-11-12). It agrees with BEN-M 4.1.
