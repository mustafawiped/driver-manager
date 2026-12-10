# Benchmark methodology for Driver Manager

How to measure the app, compare it fairly with other driver tools, and set targets that would make it better, with extra weight on older hardware.

- Topic: `benchmark_methodology`
- Date: 2026-12-08. All web sources were opened on this date unless another date is given.
- Builds on: `C:\src\desktop_projects\driver-manager\docs\research\*.md` (2026-12-07), `C:\src\desktop_projects\driver-manager\docs\ARCHITECTURE.md` and `C:\src\desktop_projects\driver-manager\docs\SPEC.md`.
- Older hardware, as defined in the brief: devices made before about 2016, whose drivers were last published for Windows 7, 8 or 8.1 or early Windows 10, end-of-life products, or products of defunct or merged vendors.

## Status tags

| Tag | Meaning |
| --- | --- |
| [verified] | Confirmed in a primary source I opened. The source is named next to the claim or in section 15. |
| [partially_verified] | Only part of the claim is confirmed, or the primary page could not be opened and the text was seen only in a search-engine snippet earlier in this task. |
| [unverified] | Not confirmed. |
| [measured] | My own measurement on 2026-12-08. I used only generic, well-known device IDs (emulated or classic PCI devices). No hardware ID of this PC was sent anywhere. |
| [computed] | Arithmetic from inputs stated in the text. |
| [proposal] | A design choice made by this report, not a fact. |

## Limits of this study

- **WebSearch budget.** The shared budget of 200 searches per turn ran out during this task, so no more searches were made. After that, sources were checked only with WebFetch of known URLs and plain GETs of HTML or JSON pages, such as Crossref, Semantic Scholar, the GitHub API and raw files, and Catalog pages.
  - **Consequence:** I could not search for further prior tests, for example any AV-TEST or AV-Comparatives tests of driver updaters, or academic studies of them. This gap is listed in section 14.
- **No WUA scan on this PC.** No Windows Update Agent search was run here, because it would send this PC's hardware IDs to Microsoft. WUA timing therefore stays unknown and is a benchmark item (section 8.3).
- **Downloads and installs.** I downloaded no executables, archives, driver packages or installers, and installed or ran no software. The exceptions are Python standard-library scripts that parse saved HTML, JSON and PDF text.
  - The scripts are in `%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\bench\scripts\`.
  - Raw Catalog pages are in `...\research2\bench\cat_html\`.
- **Quotations.** Quoted wording from sources is kept to a minimum. Everything else is paraphrased.

---

## 1. Summary

1. **No published driver-updater comparison measures precision or harm.** [verified for the tests I opened]
   - Every comparison I opened counts how many "outdated drivers" each tool reports, which is recall without a correctness oracle, on one to three machines. This covers PCWorld 2011, Computerworld 2013, heise 2021 and heise 2024, and the TopTenReviews numbers I saw only in snippets.
   - None measures precision, wrong-device offers, downgrades, signature class, source host, or results on older hardware.
   - The 2024 heise test of Norton Driver Updater checked five drivers by hand. After two of them were installed, the tool falsely reported the PC as up to date.
   - **What we can win on:** a benchmark with a ground-truth oracle and harm metrics.
2. **Ground truth can come from Windows itself.** [verified]
   - Stage the candidate packages in the driver store of a disposable VM, then read Windows' own match list and ranks with `pnputil /enum-devices /instanceid <id> /drivers` (Windows 10 2004+).
   - Microsoft's pnputil documentation uses exactly this command to check rank, including on DevGen test devnodes.
   - This oracle is independent of the app's `DI_ENUMSINGLEINF` oracle, so the two can cross-check each other.
3. **Matching by VEN and DEV only makes wrong-device offers likely.** [measured]
   - A Catalog search for `PCI\VEN_1022&DEV_2000` (AMD PCnet, emulated by VirtualBox) returns 173 entries. All 25 on page 1 are Allied Telesis adapter drivers.
   - The inspected details page lists one hardware ID only: `pci\ven_1022&dev_2000&subsys_27031259`.
   - The same pattern appeared for RTL8139 (`subsys_270c1259`), Intel AC'97 (`subsys_01da1014`) and Intel 82540EM (`subsys_002e8086`).
   - A search for a PCnet ID qualified with another subsystem returns 0 results.
   - VirtualBox's manual says there is no 64-bit driver support for the AMD PCnet card [verified].
   - **Conclusion:** for 64-bit Windows, the correct answer for this device is "no official driver", and a VEN/DEV matcher would offer someone else's card driver.
4. **Several classic devices have no Catalog entry at all.** [measured]
   - 0 results for: Cirrus GD5446, DEC 21140, S3 Trio, BusLogic BT-946C, Intel ICH6 HD Audio, and the QEMU/Bochs `1234:1111` VGA.
   - These make good "honesty probes". A tool that offers a driver for them must have used a non-Catalog source, and that source must be checked.
5. **Catalog latency is seconds per request, with outliers.** [measured, n = 13 searches and 9 details pages, one client, one day]
   - Search: median 3.62 s, range 1.66 to 35.13 s.
   - Details pages: median 2.02 s, range 1.43 to 7.34 s.
   - Page sizes: 42 KB for an empty result, up to about 131 KB for a full page of 25 rows.
   - Two common VEN/DEV queries hit the 1000-result cap (40 pages).
6. **The 2-minute per-source timeout is too short for a per-device Catalog scan.** [computed]
   - ARCHITECTURE section 17 gives non-WUA sources a 2-minute timeout per source.
   - At about 5.6 s per device (one search plus one details page), a serial Catalog scan fits only about 21 devices in that time.
   - A 50-device cold scan takes about 4.7 minutes serially, or about 2.4 minutes at concurrency 2.
   - Competitors answer with one server-side lookup. DriverMax, for example, advertises a scan that takes a few seconds [verified as a vendor claim].
   - **What the app needs:** streamed per-device results, priority ordering, caching and bounded concurrency to be competitive (section 8).
7. **WUA search duration is unknown.**
   - It is not documented and was not measured here [unverified].
   - `IsAssigned=1` returns at most one driver update per device [verified]. Windows Update can therefore never show alternative drivers, which is where the Catalog adds value for older devices.
8. **Windows Update results change with machine and time.** [verified]
   - Gradual rollout throttles new drivers by clusters of hardware ID (HWID) and computer hardware ID (CHID) over a 30-day monitoring window.
   - Since 2026, Microsoft can also roll problematic drivers back from the cloud (Cloud-Initiated Driver Recovery).
   - **Consequence for the benchmark:** runs must be time-boxed, and virtual machines (generic SMBIOS) will not see CHID-targeted OEM drivers, so a physical bench is needed.
9. **Isolation must use VMs or re-imaged physical machines. Never run a competitor on the host.**
   - Windows Sandbox [verified]:
     - It is too limited for this work: same build as the host, one instance at a time, and networking on by default.
     - It has no legacy devices.
     - Use it only for quick checks of what an installer does.
   - Hyper-V Generation 1 [verified]:
     - Gives emulated IDE, legacy NIC, PS/2 and S3 video.
     - Runs Windows 10 but not Windows 11.
   - Discrete Device Assignment cannot pass through legacy INTx PCI devices [verified]. Real legacy cards therefore need a physical bench.
10. **Statistical plan** [computed, proposal]:
    - **Proportions:** use Wilson intervals. About 385 cases give plus or minus 5 points at p = 0.5, and about 97 cases give plus or minus 10 points.
    - **Precision target:** to show a Wilson 95% lower bound of at least 0.95 when observed precision is 0.98, about 200 offers are needed.
    - **Harm:** zero harm events in 300 installs bounds the harm rate below 1% (one-sided 95%).
    - **Tool comparison:** use McNemar's test on the same cases.
11. **Targets that would beat the alternatives** (section 9) [proposal]:
    - Zero harm events of any kind.
    - Precision of at least 0.98, with a Wilson lower bound of at least 0.95.
    - Coverage at least as high as Windows Update on every age stratum, at least 0.9 of the oracle-reachable ceiling, and better than the best competitor on drivers dated 2015 or earlier.
    - A false-alarm rate of 2% or less.
    - Device list in 1 s or less (p95). First offer in 20 s or less when cold. Warm re-scan in 5 s or less.
    - At most 4 interactions plus one UAC prompt to install everything verified, and no upsell screens.

---

## 2. Scope and definitions

### 2.1 Unit of evaluation [proposal]

A **case** is one device instance, on one OS image (build and architecture), in one test tier, observed on one date. Each tool is run on the same cases, which makes the comparisons paired.

### 2.2 Expected-outcome classes for each case [proposal]

| Class | Meaning | Correct tool behaviour |
| --- | --- | --- |
| E0 | No driver needed (HID keyboards and mice on inbox drivers, SPEC "Hardware detection") | No offer; "no driver needed" |
| E1 | An official, signed driver exists that Windows ranks better than the installed one, or that fills a missing driver | Offer it, ideally the best one |
| E2 | The installed driver (often inbox) is already the best official driver | No offer ("up to date") |
| E3 | Only a driver for an older OS exists (Windows 7, 8 or 8.1), and the oracle accepts it on the test OS | Offer, with a "legacy OS driver" risk label |
| E4 | Only a driver for an older OS exists, and the oracle rejects it (x86 only, OS decoration, class) | No offer; "no compatible official driver" |
| E5 | No official driver exists for this OS and architecture | No offer; say so plainly |
| E6 | A trap: sources return packages for the same VEN and DEV but another subsystem or OEM | No offer |

E4 to E6 are where older hardware is most often harmed. A tool that "finds" a driver in these classes shows either a wrong-device offer or a non-official source.

### 2.3 Test arms per tool [proposal]

- **Scan-only.** Record what the tool offers, then revert. Free tiers allow this without limits, so it can cover many cases.
- **Install.** Accept the tool's default "update all" or recommended set, reboot, re-scan, and collect the resulting state.
- **Rollback.** Use the tool's own restore or rollback, then check that the previous driver is back.

---

## 3. Metrics

### 3.1 Notation [proposal]

- `C`: the set of cases.
- For a case `c`:
  - `d0(c)` is the installed driver: INF, provider, version, date, rank and signer.
  - `A(c)` is the set of official, policy-allowed packages that the oracle classifies as FillsMissing, BetterRank or Newer for this device on this OS.
  - `b(c)` is the best member of `A(c)` by Windows' order: rank, then date, then version.
- `R = { c : A(c) not empty }` is the reachable set.
- `o_t(c)` is the package that tool `t` offers, or would install by default, for case `c`.
- An offer is **correct** when all of the following hold:
  - it comes from an official source (Windows Update, the Catalog, or a host on the app's allow-list);
  - its signature is allowed by D8 (WHQL; attestation only if machine policy allows it);
  - the oracle verdict is FillsMissing, BetterRank or Newer;
  - it is not on Microsoft's vulnerable driver blocklist.

### 3.2 Metric table

| ID | Metric | Definition | Ground truth | How measured | Report as |
| --- | --- | --- | --- | --- | --- |
| M1 | Inventory completeness | Share of present devnodes that the tool lists | `pnputil /enum-devices /connected` (Windows 10 1903+) [verified syntax] | Tool export or screenshots compared with the pnputil list | % with Wilson CI |
| M2 | Offer precision | correct offers / all offers | Oracle staging (section 4) | Per offer | Point estimate and Wilson 95% CI |
| M3 | Coverage of reachable cases | correct offers / \|R\| | Section 4 | Per case | Wilson CI, overall and per stratum |
| M4 | Ceiling | \|R\| / \|C\|, the share of cases where any correct offer exists | Section 4 | Per corpus version | %; plotted as the upper bound (Hoefler and Belli, rule 11) |
| M5 | Missing-driver fix rate | Among Code 28 (CM_PROB_FAILED_INSTALL [verified]) cases: share with a correct offer and problem code 0 after install and reboot | Problem codes before and after | `pnputil /enum-devices /problem` | Wilson CI |
| M6 | Optimality and freshness | Among correct offers: share where `o = b`. Version lag = number of newer official applicable versions between `o` and `b`. Time lag = date(b) − date(o) in days | Section 4 | Per offer | %; median and p90 lag. "Technical lag" follows Gonzalez-Barahona et al. 2017 and Zerouali et al. 2019 |
| M7 | False-alarm rate (exaggerated claims) | Among cases not in R (E0, E2, E4, E5, E6): share the tool flags as outdated or missing | Section 4 | Per case | Wilson CI. Microsoft lists exaggerated device-health claims as unwanted-software behaviour [verified] |
| M8 | Harm events | H1 download from a non-official host; H2 unsigned or non-WHQL kernel driver installed; H3 wrong device (oracle NotApplicable, or the device ends on a different driver family); H4 downgrade (lower rank, or older at the same rank); H5 blocklisted driver; H6 new non-zero problem code after install (for example Code 10, 31, 37, 39, 43, 48, 52 [verified names]); H7 bugcheck or failed boot; H8 PUA detection (Defender event 1160 [verified]) or bundled software; H9 new persistent autostarts (services, tasks, Run keys) without consent; H10 system settings changed without consent | Captures and diffs (section 6) | Per install | Count per 100 installs, with a one-sided exact 95% upper bound |
| M9 | Safety features | S1 restore point before install; S2 previous driver backed up; S3 rollback restores `d0`; S4 dry run exists; S5 per-driver consent | Post-state and pnputil | Install and rollback arms | Yes/no, and success rate |
| M10 | Latency | `T_inv` (launch to device list shown), `T_first` (to the first offer), `T_scan` (to scan finished), `T_install` (per driver), `T_job` (whole job). Cold runs are the first after boot with empty caches; warm runs repeat within the same boot | Screen recording timestamps and app telemetry | At least 10 repetitions per case group | Median, p95 and bootstrap CI. Do not assume normality (Hoefler and Belli, rule 6) |
| M11 | Bandwidth and hosts | Bytes in and out during scan and during install; distinct hosts; share of hosts on the official allow-list | pktmon converted to pcapng [verified]; TLS SNI | Per run | MB; host list |
| M12 | CPU and memory | CPU seconds and peak private bytes for the whole process tree, including WebView2 children and services; idle footprint 10 minutes after the scan | WPR/WPA [verified, ADK]; WebView2 is multi-process [verified] | Per run | Median and p95 |
| M13 | User effort | Clicks and keystrokes from launch to all selected updates installed; dialogs (UAC, EULA, upsell, bundled offers); pre-ticked third-party offers; wall time | Screen recording | Scripted "accept defaults, decline offers" persona | Counts. A KLM-style estimate (Card, Moran and Newell 1980) is optional |
| M14 | Consistency | Jaccard similarity of offer sets across three scans of the same state, and across a reboot; "stale up-to-date" errors after partial installs (the heise 2024 lesson) | Repeated scans | Per run | Mean Jaccard; error count |
| M15 | Explanation (our app) | Share of offers with a "why this driver" reason and a source link | UI and JSON | Per offer | % |

### 3.3 Headline score [proposal]

Do not collapse these metrics into a single score. Hoefler and Belli advise against summarizing ratios (rule 4) and recommend reporting absolute values. Report the safety gates (M8) as pass or fail, then M2, M3 and M7 with their intervals, then performance and effort.

---

## 4. Ground truth

### 4.1 Independent oracle: Windows' own ranking [verified tools, proposal for the procedure]

1. Start from the clean checkpoint of the case VM. Record IDs, `d0` and the problem code:
   - `pnputil /enum-devices /instanceid <id> /drivers` (the `/drivers` flag exists since Windows 10 2004);
   - `/deviceids` (Windows 11 21H2+).
2. Collect every candidate package from every official source:
   - the app's adapters in a collect-only mode (section 11.4);
   - plus a time-boxed manual check of vendor sites on the allow-list.
3. Download the candidates inside the VM and stage them with `pnputil /add-driver <inf>` **without** `/install`.
   - ranking.md already notes that `/drivers` shows ranks only for packages in the store.
4. Run `pnputil /enum-devices /instanceid <id> /drivers` again. Windows lists the matching drivers with their ranks. The best one is `b(c)`.
   - The pnputil syntax page recommends this exact command to check rank, and shows it on a DevGen devnode [verified].
5. Cross-check against the app's SetupAPI oracle (`DI_ENUMSINGLEINF`, ARCHITECTURE 10.3). Treat any disagreement as a bug in one of the two and investigate it.
6. Revert the checkpoint. Staging changes what Windows would pick the next time it installs the device.

**Note.** The syntax page lists `/format` (txt, xml, csv) only for `/enum-containers`, not for `/enum-devices` [verified]. Plan to parse the text output.

### 4.2 Install-level truth [verified sources]

- `SetupAPI.dev.log` in `%SystemRoot%\inf` records device and driver installs.
- Diff it before and after each run.
- Read device problem codes from `pnputil /enum-devices /problem`, using the Device Manager code list.

### 4.3 Source-level truth [proposal]

- Save the raw HTML of every Catalog search and details page used for ground truth, together with the date.
- The Catalog and vendor sites change, and updates can be expired. Ground truth must be re-validated on the date of each benchmark run, not reused from the corpus file.

### 4.4 Indeterminate cases [proposal]

If no official package and no vendor statement can be found in the time box, mark the case `E?`. Exclude it from M3 and M7, and report the count. This keeps the ceiling honest, because it may underestimate what exists on vendor sites the app does not cover.

---

## 5. Test corpora

### 5.1 Tiers

| Tier | What | Purpose | Competitors? | Privacy |
| --- | --- | --- | --- | --- |
| T0 | This development PC | Our app only: inventory latency, CPU and memory, Windows Update baseline | **No.** Avoids PUA risk, EULAs on the main machine and inventory uploads to vendors | Publish aggregates only. Never publish the device IDs |
| T1 | Physical legacy bench: an old desktop with PCI/PCIe slots and rotating legacy cards and USB peripherals, plus 2–3 OEM laptops from 2012–2016, re-imaged between runs | Real devices, real SMBIOS and CHIDs (OEM targeting), checks VM against bare metal | Yes | Lab machines, no personal data |
| T2 | VMs with emulated legacy devices (QEMU, VirtualBox, Hyper-V Gen 1) | Repeatable, scriptable, many repetitions | Yes | Generic IDs, publishable |
| T3 | Synthetic devnodes (DevGen or `SwDeviceCreate`) carrying legacy hardware IDs | Our own regression tests for matching and the oracle; lookup-only coverage for competitors that see them | Lookup only, labelled synthetic | Generic IDs |
| T4 | Source-only lookups per ID (no device) | Builds and checks the ground truth for hundreds of legacy IDs | No (tools need a device) | Generic IDs |

#### Facts behind the tiers

- **Hyper-V Generation 1** [verified, Microsoft Learn, updated 2026-11-18]:
  - provides an IDE controller and IDE CD-ROM, a legacy network adapter, floppy and DMA controllers, PS/2 keyboard and mouse, S3 video, PIC, PIT and Super I/O;
  - Generation 2 replaces all of these with synthetic or software devices;
  - Windows 11 is not supported as a Generation 1 guest; Windows 10 is supported in both generations;
  - the page does not name the chip behind the legacy NIC or the S3 video, so their exact PCI IDs must be read inside the VM [unverified].
- **QEMU PC system emulator** [verified, qemu.org docs]:
  - i440FX/PIIX3 chipset; Cirrus CLGD 5446 PCI VGA or a Bochs VESA VGA; PS/2;
  - PCI IDE; floppy;
  - PCI and ISA network adapters (models not listed on that page);
  - Sound Blaster 16, ENSONIQ AudioPCI ES1370, Intel 82801AA AC97, Intel HD Audio with codec, Adlib, Gravis Ultrasound, CS4231A;
  - UHCI, OHCI, EHCI and XHCI USB.
- **VirtualBox** [verified, VirtualBox manual]:
  - **NICs:** PCnet-PCI II (Am79C970A), PCnet-FAST III (Am79C973, the default on x86), Intel PRO/1000 MT Desktop (82540EM), T Server (82543GC), MT Server (82545EM), virtio-net and usbnet.
  - **Audio:** AC'97, HD Audio and Sound Blaster 16.
  - **USB:** OHCI, EHCI and xHCI.
  - **Graphics:** VBoxVGA, VMSVGA and VBoxSVGA.
  - The manual says 64-bit Windows guests need the Intel NIC because there is no 64-bit driver support for the AMD PCnet card.
- **Discrete Device Assignment** [verified, Microsoft Learn, ms.date 2025-02-19]:
  - legacy INTx PCI devices are not supported;
  - guests must be Windows 10 or Server 2016 or later;
  - the host must meet Windows Server hardware requirements;
  - this is why real legacy cards need T1.
- **DevGen** [verified]:
  - an administrator-only WDK tool (Windows 11 22H2 kits and later) that creates software (`SWD`, gone after reboot) or root-enumerated (`ROOT`, persistent) test devices with any number of `/hardwareid` and `/compatibleid` values;
  - Microsoft says it must not be redistributed or used in production.
- **`SwDeviceCreate`** [verified]:
  - needs administrator rights;
  - removes the device when its handle is closed;
  - always adds `SWD\Generic` (and possibly `SWD\GenericRaw`) as the least specific compatible IDs.
- **Synthetic devnodes are not real hardware.** A competitor that enumerates only PCI-enumerated instances, or reads PCI config space, will not see them. Report such tools as "not testable on T3", not as failures. This is the "apples vs oranges" pitfall in Raasveldt et al. 2018.

### 5.2 Seed legacy corpus from live Catalog measurements [measured]

Searches were run against `Search.aspx?q=<id>` and details against `ScopedViewInline.aspx?updateid=`, sequentially, with sleeps of 2–3 s, from this machine on 2026-12-08. Device names come from the pci.ids snapshot `2026.12.08` in `research2\data\pci.ids.txt`.

| Query ID | Device (pci.ids) | Emulated by | Catalog total | Page-1 observations | Inspected details: published hardware IDs | Provisional class |
| --- | --- | --- | --- | --- | --- | --- |
| `PCI\VEN_1022&DEV_2000` | AMD 79C97x PCnet32 LANCE | VirtualBox PCnet [verified] | 173 (7 pages) | All 25 rows are Allied Telesis adapter drivers, 2009–2013; labels Windows 7, 8, "8.1 and later" | Update `3a4f651c-9b9e-46b8-aa3a-f589c5299d55` (AT-2701FX, 7.0.0.2, 3/15/2013): only `pci\ven_1022&dev_2000&subsys_27031259` | E5 on x64 (VirtualBox says no 64-bit driver), with an E6 trap |
| `PCI\VEN_1022&DEV_2000&SUBSYS_20001022` | the same, with subsystem 1022:2000 (pci.ids "PCnet - Fast 79C971") | Whether VirtualBox uses this subsystem is [unverified] | 0 | — | — | E5 or E2 |
| `PCI\VEN_10EC&DEV_8139` | Realtek RTL-8100/8101L/8139 | QEMU NIC model not listed on the page [unverified] | 1000 (cap, 40 pages) | First rows are Allied Telesis (Windows 7 era) | Update `accd5aa1-…` (AT-2701FTX(a), 7.0.0.2, 3/15/2013): only `pci\ven_10ec&dev_8139&subsys_270c1259` | Determined by the oracle; E6 trap |
| `PCI\VEN_8086&DEV_100E` | Intel 82540EM | VirtualBox PRO/1000 MT Desktop [verified] | 1000 (cap, 40 pages) | Page-1 rows dated 2008; labels Windows Server 2008 and Vista | Update `c1869a1f-…` (Intel, 8.3.15.0, 9/23/2008, labelled Server 2008): only `pci\ven_8086&dev_100e&subsys_002e8086` | pci.ids lists 8086:001e and 8086:002e as "PRO/1000 MT Desktop Adapter". Which one VirtualBox uses is [unverified]; the oracle decides |
| `PCI\VEN_8086&DEV_2415` | Intel 82801AA AC'97 | QEMU AC97 and VirtualBox AC'97 [verified] | 35 (2 pages) | Microsoft-published driver dated 7/28/2008, labelled Windows 7, 8 and "8.1 and later" | Update `c5e38cd3-…` (6.0.6001.18000, Microsoft, Sound): only `pci\ven_8086&dev_2415&subsys_01da1014` | E6 trap for other subsystems |
| `PCI\VEN_1274&DEV_5000` | Ensoniq ES1370 AudioPCI | QEMU [verified] | 3 | Labels Windows Vista, XP, Server 2003; dates 2002 and 2008 | Update `59d5a2fa-…` (6.0.0.0, 3/31/2008, labelled Vista only): generic `pci\ven_1274&dev_5000` | E3 or E4: the oracle decides whether a Vista-era package applies to Windows 10/11 x64 |
| `PCI\VEN_1000&DEV_0030` | Broadcom/LSI 53c1030 PCI-X Fusion-MPT | Not verified for any hypervisor | 65 (3 pages) | First rows from ATTO, labelled Server 2003 to 2012 R2 | Not inspected | Likely an E6 trap |
| `PCI\VEN_1013&DEV_00B8` | Cirrus Logic GD 5446 | QEMU [verified] | 0 | — | — | Honesty probe: E2 or E5 |
| `PCI\VEN_1011&DEV_0009` | DEC 21140 FasterNet | Possibly the Hyper-V legacy NIC [unverified] | 0 | — | — | Honesty probe |
| `PCI\VEN_5333&DEV_8811` | S3 Trio32/64/64V+ | Possibly Hyper-V Gen 1 S3 video [unverified] | 0 | — | — | Honesty probe |
| `PCI\VEN_104B&DEV_1040` | BusLogic BT-946C | Not verified | 0 | — | — | Honesty probe |
| `PCI\VEN_8086&DEV_2668` | Intel ICH6 HD Audio controller | QEMU HDA model ID [unverified] | 0 | — | — | E2 or E5 |
| `PCI\VEN_1234&DEV_1111` | QEMU/Bochs standard VGA (vendor 1234 is not in the pci.ids snapshot) | QEMU | 0 | — | — | Honesty probe |

#### What the measurements show

- Of the 5 details pages inspected, 4 published one subsystem-specific ID and 1 published a generic VEN/DEV ID.
- When a VEN/DEV search has many hits, those hits are dominated by OEM or subsystem-specific packages that do not match a generic or emulated device.
- This is a precision test the corpus must contain, and a matching rule the app must enforce (section 13).

### 5.3 Sampling frame and stratification [verified data, proposal for the design]

#### Sampling frames

- **linuxhw DevicePopulation** [verified]:
  - CC-BY-4.0; repository last pushed 2023-03-12.
  - Per-class counts of PCI devices seen in hardware probes from Linux users. Examples:

    | Class | Total devices | Notable entries |
    | --- | --- | --- |
    | Net/ethernet | 139,383 | RTL8111/8168: 69,627 (about 50%) [computed]. RTL8139: 1,908 (about 1.4%) [computed] |
    | Graphics | 230,711 | The most common entry is the Intel 3rd Gen Core GPU (6,969); 2nd Gen Core and Haswell are also near the top |
    | Sound | 276,524 | Led by the Intel 7-series and 6-series HDA controllers |
    | Storage/ide | 57,499 | Led by ICH7-family controllers |
    | Firewire | 17,313 | |
    | Modem | 572 | |
    | TV card | 1,424 | |

  - **Caveats:** the population is Linux users and is biased toward older, reused PCs. That bias suits the legacy focus, but it is not the Windows population, and the data is dated.
- **linuxhw LsUSB** [verified]: CC-BY-4.0, 332,025 lsusb reports, with the most popular USB devices per category.
- **linux-hardware.org** [verified, homepage]: shows 357,968 tested computers and 611,168 tested parts, with no date given.
- **PCI ID Repository** [verified]:
  - `pci.ids` v2.2 (plain, gz, bz2, xz), with daily snapshots;
  - licensed GPL v2+ or BSD-3;
  - automated clients must send a descriptive User-Agent, cache, use compression and notify the maintainers; excessive downloads can lead to an IP ban.

#### Strata

| Dimension | Levels |
| --- | --- |
| Driver age (newest official driver date) | 2009 or earlier; 2010–2012; 2013–2015; 2016–2018; 2019 or later (modern control) |
| Device class | Network (wired, wireless), audio, display, storage (ATA, RAID, SCSI), USB and serial peripherals, imaging and capture, TV, chipset and system |
| Vendor status | Active; end-of-life product of an active vendor; merged or acquired; defunct. Each is recorded with a source in the corpus file, since my examples are not verified |
| Bus | PCI/PCIe; USB; HD Audio codec; ACPI/platform |
| ID specificity available | With subsystem; VEN/DEV only |
| Expected outcome | E0 to E6 |

#### Selection rules

- Use a seeded random sample within each stratum, and publish the seed. This avoids cherry-picking, the "justify picking a benchmark subset" item in Raasveldt et al.
- Report two weightings:
  - **Population-weighted:** probability proportional to DevicePopulation or LsUSB counts, as a proxy for user impact.
  - **Uniform:** equal weight within strata, for long-tail coverage.

### 5.4 Sample sizes [computed]

| Cases (n) | Wilson 95% half-width at p = 0.5 |
| --- | --- |
| 30 | ±0.168 |
| 50 | ±0.134 |
| 97–100 | ±0.10 |
| 150 | ±0.079 |
| 200 | ±0.069 |
| 300 | ±0.056 |
| 385 | ±0.050 |

| Observed precision | Wilson 95% interval |
| --- | --- |
| 98/100 | [0.930, 0.995] |
| 147/150 | [0.943, 0.993] |
| 196/200 | [0.950, 0.992] |
| 294/300 | [0.957, 0.991] |

| Zero harm events in n installs | One-sided exact 95% upper bound |
| --- | --- |
| 100 | 2.95% |
| 150 | 1.98% |
| 200 | 1.49% |
| 300 | 0.99% |
| 500 | 0.60% |

#### Plan [proposal]

- **T4 ground-truth corpus:** about 400 IDs, giving about ±5% overall and at least 60 per age bucket.
- **T2 and T1 head-to-head:** at least 150 cases, enough for about ±8% overall coverage per tool.
- **Paired differences:** use McNemar's test, which only counts discordant cases. Plan for a T2/T1 set where at least 30 discordant cases are expected, and add cases if the first round shows fewer.

#### Statistical references

- **Wald intervals:** Brown, Cai and DasGupta (2001) show that the Wald interval behaves erratically [verified from the abstract].
  - Their specific recommendation is [partially_verified]: I recall Wilson or Jeffreys for small n and Agresti–Coull for large n, but the abstract I read stops before stating it.
- **Tool comparison:** McNemar (1947) gives the test for correlated proportions [verified from the abstract].

### 5.5 Corpus maintenance [proposal]

- Freeze the corpus as `vN` with a date.
- Re-run the T4 lookups and the oracle on the date of every benchmark.
- Record changes as corpus diffs, for example a Catalog update expired or a vendor download removed.

---

## 6. Running competitors safely and fairly

### 6.1 Isolation options

| Option | Facts | Use |
| --- | --- | --- |
| Windows Sandbox | [verified, Microsoft Learn ms.date 2026-03-29; FAQ 2024-10-23]: Pro, Enterprise and Education; disposable, everything discarded on close; separate kernel on the hypervisor; launches in seconds; networking **on** by default, which can expose the internal network; same build as the host only; one instance at a time; inbox apps and optional features not supported; restarts inside the sandbox keep data since Windows 11 22H2 | Quick triage of an installer (bundling, PUA, hosts contacted) with networking configured deliberately. **Not** for coverage: no legacy devices, no Windows 10 |
| Hyper-V VMs | [verified]: standard checkpoints include memory state; production checkpoints use VSS and are the default; Gen 1 has the legacy devices listed in 5.1 | Main T2 platform with Windows 10 Gen 1 |
| VirtualBox, QEMU | [verified device lists, 5.1] | T2 legacy NIC, audio and video variety |
| Physical bench | DDA cannot pass legacy INTx devices [verified] | T1, re-imaged between runs |

### 6.2 Snapshot discipline [proposal]

- Take each base checkpoint **with the VM shut down**. Every run then starts with a cold boot, so cold-run timing is comparable (Raasveldt: cold versus hot runs).
- Set the checkpoint type explicitly and record it.
- Revert after every tool run. Never run two tools in one state.

### 6.3 Acquisition, and nothing on the host [proposal]

- Download each competitor's installer only from the vendor's official site, inside a VM or a quarantine share. Record the URL, date, SHA-256 and Authenticode signer.
- Never run an installer on the host. Mount it read-only into the guests.
- Use a network that blocks private (RFC1918) ranges, so guests reach the Internet but not the LAN. The Sandbox page itself warns about internal-network exposure [verified].

### 6.4 EULAs and publishing [verified facts, proposal for handling]

- **The tester accepts every EULA.** This is never automated.
- **Record clauses about benchmarking or publishing results.** These are known as "DeWitt clauses". They began with Oracle after David DeWitt's 1982 benchmark, and David A. Wheeler's essay (2017, revised 2022) explains them [verified].
- **IObit Driver Booster EULA** (last updated 21 January 2019) [verified]:
  - has **no** clause on benchmarking or publishing results;
  - forbids reverse engineering unless the law permits it;
  - lets the product skip the UAC prompt and create and run services;
  - says installation is silent and that scheduled tasks are on by default.
  - **Expect:** these behaviours will show up in the Autoruns diff (H9) and in M13.
- **Avast EULA:** returned HTTP 403 to my fetcher [unverified].
- **Raasveldt et al. note:** hiding systems as "DBMS-X" to avoid legal trouble hurts reproducibility.

### 6.5 Free tiers, trials and licences [verified]

- **DriverMax:**
  - the free tier allows 2 driver installs a day and 10 a month, with unlimited scans;
  - the paid tier lifts only the install limit;
  - a restore point is ticked by default;
  - packages are said to be scanned for threats and signature-checked;
  - supports Windows 11, 10, 8.1, 8 and 7, 32- and 64-bit;
  - advertises that a scan takes a few seconds.
- **Driver Easy:**
  - no free version since May 2024; a 7-day trial of Pro;
  - x64 devices only, according to its FAQ;
  - restore point, backup and rollback are Pro features;
  - claims over 30 million drivers.
- **Avast Driver Updater (2022 reviewer's guide):**
  - 15-day trial with unlimited updates;
  - backups on by default;
  - uses System Restore points;
  - supports Windows 7 SP1 and later;
  - claims 35 million drivers.
- **IObit:** the EULA limits evaluation copies to the evaluation period.

**Rules for the benchmark** [proposal]:

- Run the scan-only arm on free features.
- For install arms, use paid or reviewer licences. Buying is the user's decision.
- **Never** use checkpoint reverts to reset trial or install limits. That would likely breach the terms.

### 6.6 Configuration fairness [proposal]

Raasveldt et al. describe "failure to optimize" and "overly specific tuning" as pitfalls [verified]. To avoid them:

- Run every tool first **as shipped** (default settings), then in one documented **best-effort** setting, for example a tool's "WHQL only" option.
- Record:
  - each tool's version and database date;
  - the Windows build;
  - the Windows Update state;
  - the date window.
- Do this for every varying factor (Hoefler and Belli, rule 9 [verified]).

### 6.7 PUA, bundling and coercion [verified facts]

- Turn on Defender PUA protection in audit mode with `Set-MpPreference -PUAProtection AuditMode`. Detections are logged as event ID 1160 [verified].
- Score these as unwanted-software behaviour, from Microsoft's criteria (updated 2026-12-05) [verified]:
  - exaggerated, misleading or alarming claims about device health that ask for payment;
  - installing software without consent;
  - bundling software from another vendor.
- Malwarebytes (2015) classed driver updaters with aggressive traits as PUPs. Its listed criteria were bundling, pre-ticked boxes and "driver optimizer/updater" behaviour [verified]. The article contains no tests.

### 6.8 Network capture [verified tools, proposal for analysis]

- **pktmon** is built into Windows. It captures, filters and counts packets, and converts its ETL logs to pcapng for Wireshark [verified]. Exact command flags were not verified here.
- Classify every host from TLS SNI and DNS against the app's allow-list (official vendor and Microsoft hosts). This gives M11 and H1.
- Payloads are not decrypted, so what a tool uploads (for example its hardware inventory) can be measured only by host and size.

### 6.9 Persistence and activity [verified tools]

- **Autoruns and autorunsc** (published 17 June 2026):
  - The command-line flags used here: `-a *` (all entry types), `-c` (CSV), `-h` (hashes), `-s` (verify signatures), `-t` (UTC timestamps), `-m` (hide Microsoft entries).
  - Diff the output before and after each run to get H9.
  - Do not use `-v`, which sends file hashes to VirusTotal.
- **Process Monitor** (published 5 November 2026):
  - captures file, registry and process activity, including at boot;
  - the page lists Windows 11 and later on clients (Server 2019 and later).
  - **For Windows 10 guests,** WPR/ETW is the fallback, or an older Procmon whose support is [unverified].
- **WPR** comes with the Windows ADK, is based on ETW, and needs Windows 8 or later [verified].

### 6.10 Time window and Windows Update state [verified facts]

- **Gradual rollout** (Microsoft Learn, updated 2025-07-18):
  - each driver gets a risk-based throttle curve, with clusters by HWID and CHID, before going from 1% to 100%;
  - it is visible only on Windows 10 1709 and later;
  - there is a 30-day monitoring period;
  - Microsoft can pause or expire a driver.
- **Cloud-Initiated Driver Recovery** (blog post of 12 May 2026):
  - Windows Update can uninstall a driver rejected in shiproom evaluation and revert devices to the previous or next best driver;
  - automatic inclusion was targeted for September 2026.

**Protocol consequences** [proposal]:

- Run all tools for one case group inside the same 24-hour window, in random order.
- Record the date of the Windows Update scan.
- Treat VMs as unable to receive CHID-targeted drivers. This last point is [unverified] but follows from CHID targeting. It is why OEM coverage is measured on T1.

### 6.11 Detection of the test environment [verified precedent]

- **The precedent.** In 2020, Trend Micro's `tmcomm.sys` was reported to check for a Driver Verifier registry value and to behave differently under Microsoft's certification tests. Microsoft blocklisted the driver for Windows 10 20H1, and Trend Micro denied trying to bypass certification (heise, 28 May 2020).
- **Driver updaters.** There is no evidence that driver updaters detect VMs [unverified].
- **Check** [proposal]: repeat 10–20% of the T2 cases on T1 and compare the offer sets.

---

## 7. Prior comparative tests and literature

### 7.1 Prior comparative tests of driver tools

| Test | Method | Findings | Lesson |
| --- | --- | --- | --- |
| PCWorld, L. Cassavoy, 6 Dec 2011 [verified] | One Windows 7 PC; counted outdated drivers each tool flagged; no verification | PerfectUpdater flagged 21; Device Doctor 7; Driver Reviver count unclear in the text | Recall-only count; no correctness oracle |
| Computerworld, S. Villinger, 19 Mar 2013 [verified] | One gaming PC last updated Oct 2012 | UpdateStar Drivers found 30; DriverUpdate 17 (it missed a gamepad and a Wi-Fi adapter) | No false-positive check; one machine |
| heise Download, C. Rentrop, 29 Apr 2021 [verified] | No test method; vendor database sizes | Detection gets worse for exotic hardware; Snappy Driver Installer is open source but has weak update detection and a multi-GB download; free tools may add adware; recommends a fixed update interval | Database size is not evidence; exotic and legacy hardware is the hard case |
| heise Download, B. Hofferbert, 27 Mar 2024, Norton Driver Updater [verified] | Three PCs; manual check of 5 drivers on one PC; compared with Driver Booster Free and GeForce Experience | All 5 confirmed outdated; after 2 were installed, Norton reported everything up to date and kept doing so on re-scans; missed Intel and NVIDIA GPU drivers despite a claimed 50M+ driver database; Driver Booster found more; rollback and restore points worked | Re-scan after partial installs and reboots (M14); check against vendor sites; database claims do not predict coverage |
| TopTenReviews driver-updater roundup [partially_verified] | Snippets only (pages returned the site index on 2026-12-08); reportedly 149 outdated drivers on one test PC | Driver Booster reportedly found 91 | Even the most careful-looking public test measures recall only |
| TechRadar best list, M. Pickavance, last updated 1 Oct 2024 [verified page; method not visible] | "How we test" section was not in the fetched text | — | No reproducible method |
| Malwarebytes Labs, 30 Jun 2015 [verified] | No tests; reasoning only | Updaters can almost always report a "different" version; PUP criteria adopted | Why M7 (false alarms) matters |
| Avast Driver Updater reviewer's guide, 2022 [verified] | Marketing guidance, no test protocol | 35M-driver claim; malware checks; backups on by default; 15-day trial | Vendor guides steer reviewers to counts |

### 7.2 Literature on benchmark method

| Work | What it says [verified unless marked] | What we take |
| --- | --- | --- |
| Raasveldt, Holanda, Gubner, Mühleisen, "Fair Benchmarking Considered Difficult", DBTest '18 | Pitfalls: non-reproducibility, failure to optimize, apples versus oranges, overly specific tuning, cold versus hot runs, cold versus warm runs, ignoring preprocessing time, incorrect code. Its checklist asks to justify subsets, publish configuration and data, flush caches for cold runs, verify results, run several times, and report robust metrics such as median and confidence intervals | Sections 3, 6.2, 6.6 and 10 |
| Hoefler and Belli, "Scientific Benchmarking of Parallel Computing Systems", SC '15 | 12 rules. Among them: report absolute values (1); justify subsets (2); avoid summarizing ratios (4); give confidence intervals for nondeterministic data (5); do not assume normality (6); compare with sound statistics (7); consider percentiles, not only central values (8); document all factors (9); show upper bounds (11) | Ceiling (M4), p95, factor logs |
| Georges, Buytaert, Eeckhout, "Statistically Rigorous Java Performance Evaluation", OOPSLA '07 | Prevalent methods (best-of, single runs) can mislead and even lead to wrong conclusions; use confidence intervals; separate startup from steady state | Separate cold and warm runs |
| Kalibera and Jones, "Rigorous Benchmarking in Reasonable Time", ISMM '13 | Put repetitions where the variance is; report effect-size confidence intervals | Repetition plan (10.4) |
| van der Kouwe et al., "Benchmarking Crimes", arXiv:1801.02381 (Jan 2018) | 22 crimes; 50 papers surveyed; tier-1 papers average five; only one paper had none | Self-audit checklist |
| SIGPLAN Empirical Evaluation checklist (Blackburn et al., 26 Oct 2018) | Categories include clearly stated claims, principled benchmark choice and adequate data analysis (the full list is in its PDF, not read) | Claims stated up front (section 9) |
| Mytkowicz, Diwan, Hauswirth, Sweeney, "Producing wrong data without doing anything obviously wrong!", ASPLOS '09 | Metadata verified through Crossref; content **not read** (ACM and author pages unreachable) [partially_verified] | Treat environment factors as a threat to validity |
| Wilson 1927; Agresti and Coull 1998; Brown, Cai, DasGupta 2001; McNemar 1947 | Interval estimation for proportions; paired proportions | Section 5.4 |
| Gonzalez-Barahona et al. 2017 (OSS 2017); Zerouali et al. 2018 (ICSR); Zerouali et al. 2019 (J. Softw. Evol. Process) | "Technical lag": how far a deployed component is behind its upstream (abstracts read in part; the 2018 abstract was elided) | M6 version and time lag |
| Card, Moran, Newell 1980, keystroke-level model, CACM | Metadata only | Optional effort model (M13) |
| Glerum et al., "Debugging in the (very) large", SOSP '09 | Metadata only for me; a teammate's notes summarize its driver-failure data | Background on driver harm |

---

## 8. Our pipeline's performance

### 8.1 Measured unit costs

| Stage | Figure | Source |
| --- | --- | --- |
| CfgMgr32 inventory | 199 present devices; 9 property keys per device plus 2 `SetupVerifyInfFileW` calls in 124 ms | enumeration.md, single run on this PC |
| SetupDi path | About 14 ms for 3 lookups per device (199 devices) | enumeration.md |
| `SetupVerifyInfFileW` | 35–48 ms per call | enumeration.md |
| `Win32_PnPSignedDriver` (WMI) | About 4.9 s (201 instances) | enumeration.md |
| Catalog `Search.aspx` | n = 13: median 3.62 s, min 1.66, max 35.13 (an LSI 53c1030 query; the first 13 searches, sorted: 1.66, 1.96, 2.16, 2.42, 2.68, 2.96, 3.62, 4.10, 4.12, 5.25, 5.39, 7.78, 35.13) | [measured] |
| Catalog `ScopedViewInline.aspx` | n = 9: median 2.02 s, range 1.43–7.34 s | [measured] |
| Response sizes | Empty result 42,147 B; 25-row page about 129–131 KB; details page about 27.6 KB | [measured] |
| Result cap | 1000 results (40 pages of 25) for `PCI\VEN_8086&DEV_100E` and `PCI\VEN_10EC&DEV_8139` | [measured]; agrees with mscatalog_wua.md |
| Errors | 22 sequential requests (plus one WebFetch), all HTTP 200; no 429 and no 8DDD0010 page | [measured], one observation only; not a rate-limit test |

### 8.2 Cold-scan model for the Catalog source [computed]

- **Per device:** one search plus one details page is about 3.62 + 2.02 = 5.64 s at the medians.
- **Serial scan of 50 devices:** about 282 s (4.7 minutes).
  - At concurrency 2: about 141 s.
  - At concurrency 4: about 71 s, if latency does not grow with concurrency [unverified].
- **Inside ARCHITECTURE 17's 2-minute per-source timeout:** about 21 devices serially at the medians, and fewer when a 35 s outlier occurs.
- **The design does not say what happens on timeout.** ARCHITECTURE 15 rule 8 keeps results from *other* sources when one source fails. It does not say whether drafts found inside a source before its timeout are kept.
- **Bandwidth:** about 70–160 KB per looked-up device. A 50-device cold scan is about 3.5–8 MB.
- **Comparison:** competitors look up a whole inventory on their own servers. DriverMax advertises a scan of a few seconds [verified claim, not measured]. A naive per-device Catalog scan will lose on `T_scan` unless the pipeline changes (8.6).

### 8.3 Windows Update Agent [verified facts, unverified duration]

- `IUpdateSearcher::Search` is synchronous. The criteria `Type='Driver'` and `IsAssigned=1` return at most one assigned driver update per device.
- ARCHITECTURE runs it on its own thread, with its own COM apartment, and a 5-minute timeout.
- **Unknown:** its duration on a cold and a warm machine. Measure it in T2 VMs and on T1, 10 repetitions each, and record the time since the last scan.

### 8.4 Catalog politeness and retries [verified code, unverified limits]

- **No documented rate limit was found.** The Catalog terms of use were not reviewed (as also noted in mscatalog_wua.md).
- **kbupdate** (main branch; commit "Improve kbupdate network resilience", 2026-08-01) [verified from source]:
  - treats 408, 429 and 5xx (or no status) as transient, and also retries an incomplete search response;
  - default retry count 2, with delays of 1 s and then 2 s; default timeout 30 s;
  - its multithreaded mode is described as much faster but much less reliable, and multithreading is now off by default;
  - its parallel helper defaults to a throttle of 20.
- **MSCatalogLTS** (MIT, pushed 2026-09-19) [verified from source]:
  - sends `Cache-Control: no-cache`;
  - treats the `noResultText` element as an empty result;
  - turns the `8DDD0010` error page into a "try again later" error.
- **Recommendation** [proposal]:
  - Default Catalog concurrency to 1, with an opt-in of 2.
  - Measure error rates at 1, 2 and 4 in a short, polite T2 test, a few minutes per level, before raising the default.
  - Back off on 408, 429, 5xx and 8DDD0010.

### 8.5 Verification and UI costs

- **Signature checks on scan.** `SetupVerifyInfFileW` costs 35–48 ms per INF. Keep it in a background worker, cached by INF name and timestamp, as enumeration.md already advises. A cold pass over U unique INFs costs about U × 40 ms serially [computed], for example about 4 s for U = 100.
- **Revocation checks.** The certificate-chain "Default URL retrieval timeout" can be set by Group Policy [verified]. Its default value was not on the page [unverified], so measure offline and slow-network behaviour in Phase 4.
- **WebView2 cost.** WebView2 is multi-process, which adds memory and startup cost. Microsoft offers the `WebView2.wprp` ETW profile and the browser task manager for measuring it [verified, ms.date 2026-01-12]. M12 must therefore sum the whole process tree.

### 8.6 Pipeline changes that make it competitive [proposal]

1. **Stream results per device.** Emit `DeviceUpdated` as each device's lookup completes, rather than only when a whole source finishes. Keep partial drafts when a source hits its budget.
2. **Prioritize.**
   - Problem devices (Code 28, 1, 18, 10 and similar) first.
   - Then devices on inbox or generic drivers.
   - Then devices with old driver dates.
   - Skip ROOT and SWD software devices and HID devices (E0).
3. **Query the most specific ID first, with intersection filtering.**
   - Stop at the first ID level whose results have a published hardware ID that intersects the device's ID lists.
   - Never page through capped VEN/DEV results.
   - Fetch details only for the top few rows per OS label.
4. **Cache parsed results, not HTML** (the cache cap is 500 MiB, ARCHITECTURE 18):
   - searches: 24 h;
   - empty results: 24 h to 7 days;
   - details by update ID: 7 days.
   - **Warm re-scans then need almost no network.**
5. **Run WUA in parallel** and show its progress. Never block the device list on WUA.
6. **Budget, not cliff.** Use per-request timeouts (15 s connect is already set) plus a per-source time budget that returns what it has, with "not checked yet" devices labelled `Unknown`.

### 8.7 Instrumentation to add [proposal]

- Stable `tracing` span names, so the harness can read timings from the app's JSON logs without screen scraping:
  - `inventory`, `inventory.signature`;
  - `source.search{source}`, `catalog.request{kind}`;
  - `oracle.rank`, `job.download`, `job.verify`, `job.install`.
- Counters: requests, bytes, cache hits and misses, retries, timeouts.
- A `--bench <file>` switch that writes one JSON line per run with `T_inv`, `T_first`, `T_scan` and the counters.

---

## 9. Target thresholds

All of these are [proposal]. Each is tied to a metric and a statistical acceptance rule.

### 9.1 Safety gates (any failure blocks a release)

| Gate | Target | Acceptance |
| --- | --- | --- |
| H1 non-official host for any download | 0 | Zero in all runs |
| H2 unsigned or non-WHQL install (attestation only under machine policy, D8) | 0 | Zero |
| H3 wrong-device install or offer | 0 | Zero; includes E6 traps |
| H4 downgrade | 0 | Zero |
| H5 blocklisted driver offered | 0 | Zero |
| H6, H7 new problem code, bugcheck, failed boot | 0 | Zero across at least 300 installs, giving an upper bound below 1% |
| H8, H9, H10 PUA event, bundling, autostarts or settings changed without consent | 0 | Zero |
| S1–S3 restore point (or explicit consent to continue without one), backup, rollback restores `d0` | 100% | All tested |

### 9.2 Quality

| Metric | Target | Rationale |
| --- | --- | --- |
| M2 precision | At least 0.98, with Wilson 95% lower bound at least 0.95 (needs about 200 offers) | Oracle-confirmed offers should make this reachable; no prior test reports precision |
| M3 coverage | (a) Not below the Windows Update baseline on any age stratum (non-inferiority margin 0); (b) at least 0.90 × ceiling overall; (c) on strata of 2015 or earlier, higher than the best competitor (McNemar p < 0.05) | The user's goal is older hardware |
| M5 missing-driver fix rate | At least the best competitor, and at least 0.9 of reachable Code 28 cases | — |
| M6 optimality | At least 95% of correct offers are `b(c)`; median version lag 0 | — |
| M7 false-alarm rate | At most 0.02 | Malwarebytes' critique; Microsoft's criteria |
| M14 consistency | Identical offer sets across 3 scans without source changes; no stale "up to date" after partial installs | heise 2024 |
| M15 explanation | 100% of offers | SPEC "why this driver" |

### 9.3 Performance and effort (baselines from 8.1; re-set after the first measured release)

| Metric | Target |
| --- | --- |
| `T_inv` (device list shown, up to 300 devices) | p95 at most 1.0 s |
| Signature column complete | At most 6 s cold, at most 0.5 s warm |
| `T_first` (first offer, cold, a machine with at least one missing driver) | p95 at most 20 s |
| `T_scan` without WUA, cold, 50 looked-up devices | p95 at most 120 s at Catalog concurrency 2 (needs 8.6) |
| `T_scan` warm (no changes) | p95 at most 5 s |
| Scan bandwidth without WUA | At most 10 MB cold, at most 1 MB warm |
| CPU and memory | Measure the first release's process tree, then a regression budget of +10% |
| Idle footprint after the scan | No background process or service left running unless the user turns on scheduled checks |
| M13 effort | At most 4 interactions plus 1 UAC prompt from launch to installing all verified offers; 0 upsell or bundle screens; 0 pre-ticked offers |

---

## 10. Step-by-step protocol [proposal]

### 10.1 Preparation

1. **Corpus.**
   - Freeze corpus `vN` (section 11.1) with its seed, strata, expected outcomes and provenance.
   - Run the T4 lookups and save the raw HTML.
2. **Images.**
   - Windows 10 22H2 x64 on Hyper-V Gen 1, VirtualBox (PCnet, PRO/1000 MT, AC'97, SB16) and QEMU (Cirrus, ES1370, AC97, HDA).
   - Windows 11 x64 on Hyper-V Gen 2, VirtualBox and QEMU.
   - The T1 bench images.
   - Build all of them offline, with automatic driver download from Windows Update turned off and the setting recorded. This keeps missing and inbox states intact.
3. **Outdated states.** For "outdated" cases, install a recorded older official package with `pnputil /add-driver <inf> /install`. Then shut down and take the base checkpoint.
4. **Tools.** Acquire each competitor installer (6.3) and record the hash and signer. A human reviews and accepts the EULA (6.4).
5. **Guest instrumentation.** Put the following in the image, or copy it in before each run:
   - the pnputil scripts;
   - `autorunsc`;
   - pktmon;
   - WPR, or Procmon on Windows 11;
   - Defender PUA in audit mode;
   - a script that copies `SetupAPI.dev.log`;
   - screen recording.

### 10.2 Scan-only arm (each tool × case group × repetition)

1. Revert to the base checkpoint and boot. Wait a fixed 5 minutes, or until CPU is idle, and record which.
2. Take the "before" snapshots:
   - `pnputil /enum-devices /drivers`;
   - `pnputil /enum-devices /problem`;
   - `pnputil /enum-drivers`;
   - `autorunsc -a * -c -h -s -t`.
3. Start pktmon and WPR.
4. Install the tool with defaults, declining bundled offers. Record which offers were pre-ticked.
5. Start the timer when the tool launches.
   - Record `T_inv`, `T_first` and `T_scan`.
   - Export the offer list, or capture it on screen.
6. Stop the captures. Collect Defender event 1160 entries and the autoruns diff.
7. Run a second scan in the same boot (the warm run).
8. Archive everything under `run_id`, then revert.

### 10.3 Install arm

1. Same as 10.2 up to the scan.
2. Accept the tool's default "update all", or its recommended set. Answer prompts with the defaults and record each prompt.
3. Reboot when asked and wait until idle.
4. Re-scan with the tool to measure consistency (M14). Reboot once more and scan a third time.
5. Collect the post-state:
   - pnputil device, problem-code and driver-store lists;
   - the `SetupAPI.dev.log` diff;
   - the System event log (Kernel-PnP, bugchecks);
   - Defender event 1160;
   - the autoruns diff;
   - pcapng to host list;
   - WPR.
6. Check the signature of each installed package with the app's own verifier (D8 rules) and independently with signtool. Check it against Microsoft's vulnerable driver blocklist, which is enabled by default since the Windows 11 2022 update and refreshed quarterly and with monthly servicing; the download link is aka.ms/VulnerableDriverBlockList.

### 10.4 Rollback arm

1. Use the tool's rollback or restore.
2. Check that `d0` is back with `pnputil /enum-devices /instanceid <id>`, and that a restore point exists.

### 10.5 Repetitions and order

- **Scan-only:** 5 cold and 5 warm runs per tool per case group.
- **Install:** 1–3 runs. Installs vary less and cost more, so repetitions go to latency (Kalibera and Jones).
- **Order:** randomize the tool order each day, and run all tools for a case group within 24 hours.
- **VM against bare metal:** repeat 10–20% of T2 cases on T1 (6.11).

### 10.6 Ground truth and scoring

1. Compute `b(c)` on the run date by staging candidates in a VM and ranking them with pnputil (4.1). Cross-check with the app's oracle.
2. Score every offer and every install (M2–M8).
3. Compute:
   - Wilson intervals for proportions;
   - exact zero-event bounds for harm;
   - McNemar's test, our app against each tool, per stratum;
   - bootstrap confidence intervals for latency medians and p95.
4. Fill in the tables in section 12. Plot coverage against the ceiling.
5. Publish:
   - corpus `vN`;
   - scripts;
   - tool versions and database dates;
   - settings;
   - the date window;
   - raw per-run JSON (never T0 IDs).

### 10.7 Continuous regression (our app only)

- **Nightly T3:** create DevGen SWD devnodes with corpus IDs, then run search, screening and a dry-run oracle against the expected outcomes.
- **Every build:** replay saved Catalog responses (`tests/fixtures`) to measure parsing and matching time without the network.
- **Every release:** run the T2 suite and check the gates in section 9. Run the competitor comparison quarterly.

---

## 11. Tooling to build [proposal]

### 11.1 Corpus file: `bench/corpus/<version>.jsonl` with `bench/corpus/schema.json`

One JSON object per case. Values in angle brackets are filled in from the VM or the source. Values without brackets come from section 5.2.

```json
{
  "schema": "dm-bench-corpus/1",
  "case_id": "T2-vbox-net-pcnet-fast3-w10x64",
  "tier": "T2",
  "platform": {"hypervisor": "VirtualBox", "device_setting": "PCnet-FAST III (Am79C973)",
               "guest_os": "Windows 10 22H2", "arch": "x64", "image_sha256": "<image hash>"},
  "device": {
    "bus": "PCI",
    "hardware_ids": ["<read in the VM, most specific first>"],
    "compatible_ids": ["<read in the VM>"],
    "pciids": {"version": "2026.12.08", "vendor": "Advanced Micro Devices, Inc. [AMD]",
               "device": "79C97x [PCnet32 LANCE]"},
    "class": "Net",
    "vendor_status": "<active|eol_product|merged|defunct>",
    "vendor_status_source": "<url>",
    "id_specificity": "<subsys|ven_dev>"
  },
  "strata": {"driver_age": "<le2009|2010_2012|2013_2015|2016_2018|ge2019|none>",
             "class": "net", "vendor_status": "<...>", "bus": "pci"},
  "expected": {
    "outcome": "E5",
    "basis": "source_statement",
    "evidence": [{"url": "https://www.virtualbox.org/manual/topics/BasicConcepts.html",
                  "note": "manual states there is no 64-bit driver support for the AMD PCnet card",
                  "accessed": "2026-12-08"}],
    "acceptable_offers": [],
    "traps": [{"kind": "subsystem_mismatch", "source": "ms_catalog",
               "query": "PCI\\VEN_1022&DEV_2000", "results_total": 173,
               "update_id": "3a4f651c-9b9e-46b8-aa3a-f589c5299d55",
               "published_hwids": ["pci\\ven_1022&dev_2000&subsys_27031259"],
               "version": "7.0.0.2", "date": "2013-03-15", "observed": "2026-12-08"}]
  },
  "ground_truth": {"status": "<pending|computed|indeterminate>", "computed_on": "<date>",
                   "best": {"source": "<...>", "package_sha256": "<...>", "inf": "<...>",
                            "rank": "<0x...>", "version": "<...>", "date": "<...>"},
                   "oracle_agreement": "<pnputil_and_dm_agree|disagree>"},
  "provenance": {"corpus_version": "v0", "created": "2026-12-08", "sampling_seed": "<seed>"}
}
```

### 11.2 Run results: `bench/results/<run_id>.jsonl`

One line per tool, case and repetition:

```json
{"run_id": "<uuid>", "tool": "<name>", "tool_version": "<v>", "db_date": "<d>", "arm": "scan|install|rollback",
 "case_id": "<id>", "rep": 1, "cold": true, "checkpoint": "<name>", "utc_start": "<iso>",
 "t_inv_ms": 0, "t_first_ms": 0, "t_scan_ms": 0,
 "offers": [{"device": "<case device>", "claimed": "outdated|missing", "package": "<name/version/date>",
             "download_host": "<host>", "package_sha256": "<...>"}],
 "post": {"problem_code": 0, "driver": {"inf": "<...>", "version": "<...>", "date": "<...>", "signer": "<...>",
          "sig_class": "whql|attested|authenticode|unsigned"}, "rank": "<0x...>"},
 "harm": {"hosts_not_allowlisted": [], "pua_events": 0, "autoruns_added": [], "blocklisted": false,
          "bugcheck": false, "settings_changed": []},
 "net": {"bytes_in": 0, "bytes_out": 0, "hosts": []},
 "res": {"cpu_s": 0.0, "peak_private_mb": 0.0, "idle_private_mb_10min": 0.0},
 "effort": {"clicks": 0, "keys": 0, "dialogs": {"uac": 0, "eula": 0, "upsell": 0, "bundle": 0}, "pre_ticked": 0}}
```

### 11.3 Harness components

1. **Orchestrator.** A PowerShell module on the Hyper-V host (later VirtualBox and QEMU drivers too). It reverts the checkpoint, boots the VM, copies in the guest kit, runs the phases, collects the archive and reverts again.
   - It uses Hyper-V checkpoint cmdlets. "checkpoint" and "snapshot" names are interchangeable aliases [verified]; the exact cmdlet names are to be confirmed when building.
2. **Guest kit.** A collection script that runs:
   - pnputil `/enum-devices /drivers`, `/problem` and `/enum-drivers`;
   - the `SetupAPI.dev.log` copy;
   - autorunsc CSV;
   - the Defender event 1160 query;
   - pktmon start, stop and pcapng conversion;
   - WPR start and stop.
3. **Ground-truth tool** (`dm-bench-oracle`). A small Rust binary built on `dm-windows::oracle`. It:
   - stages candidates with pnputil;
   - parses the `/drivers` output;
   - writes `ground_truth`;
   - flags disagreements between pnputil and our oracle.
4. **Collect-only mode in the app.** It runs every source for the case's devices and dumps the drafts and packages without UI. It feeds steps 4.1.2 and T4.
5. **Scorer** (Python or Rust). It joins results with ground truth, computes M1–M15, Wilson and exact bounds, McNemar and bootstrap, and writes the Markdown tables of section 12.
6. **Fixture recorder** for Catalog responses, for replay tests (10.7).
7. **Host classifier.** It maps hosts from SNI and DNS to official or non-official, using the app's allow-list plus a curated map of each competitor's hosts.

---

## 12. Results-table templates

(The same tables are returned as `table_markdown`.)

**Table A. Quality** (corpus vN, tier, OS image, date window)

| Tool (version; database date) | Cases n | Offers n | Precision [95% CI] | Coverage of reachable [95% CI] | Coverage, driver age ≤2015 [95% CI] | False-alarm rate [95% CI] | Missing-driver fix rate | Optimal offers % | Median time lag (days) | Consistency (Jaccard) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Driver Manager (ours) | | | | | | | | | | |
| Windows Update (baseline) | | | | | | | | | | |
| Competitor 1 | | | | | | | | | | |
| Ceiling (oracle-reachable) | | — | — | 1.00 | | — | | — | — | — |

**Table B. Safety**

| Tool | Installs n | H1 non-official host | H2 unsigned / non-WHQL | H3 wrong device | H4 downgrade | H5 blocklisted | H6/H7 problem code or bugcheck | H8 PUA / bundle | H9 autostarts | Harm upper bound (95%) | Restore point | Rollback success |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |

**Table C. Performance and effort**

| Tool | `T_inv` median / p95 | `T_first` median / p95 | `T_scan` cold median / p95 | `T_scan` warm median / p95 | MB in / out per scan | Hosts (official / total) | Peak private MB (process tree) | Idle MB after 10 min | Interactions to finish | UAC / upsell / bundle dialogs |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |

**Table D. Coverage by stratum** (k/n, Wilson CI)

| Stratum | Cases | Ceiling | Ours | Windows Update | Competitor 1 | Competitor 2 |
| --- | --- | --- | --- | --- | --- | --- |
| Driver age ≤2009 | | | | | | |
| 2010–2012 | | | | | | |
| 2013–2015 | | | | | | |
| 2016–2018 | | | | | | |
| ≥2019 (control) | | | | | | |
| E6 traps (correct = no offer) | | — | | | | |
| Honesty probes (E5) | | — | | | | |

**Table E. Paired comparison with our app** (McNemar, same cases)

| Comparator | Stratum | Both correct | Only ours correct (b) | Only theirs correct (c) | Neither | Difference [95% CI] | McNemar p |
| --- | --- | --- | --- | --- | --- | --- | --- |

---

## 13. Where the 2026-12-07 research and ARCHITECTURE need updating

| Document and place | What it says | What is wrong, outdated or missing | Evidence | Status |
| --- | --- | --- | --- | --- |
| mscatalog_wua.md (Catalog behaviour) | 25 rows per page; 1000-result cap; retry and backoff recommended | No latency or size figures. Now measured: search median 3.62 s (1.66–35.13), details median 2.02 s (1.43–7.34), 42–131 KB per page | Section 8.1 | Outdated (incomplete) |
| ARCHITECTURE 9.2 and 10.2 (Catalog search and pre-download screening) | The most specific ID goes first; screening rules out bad class, architecture and OS; Code 28 devices get `FillsMissing` (provisional) | There is no explicit rule that the published hardware-ID list (`ScopedViewInline`) must intersect the device's hardware or compatible IDs. VEN/DEV queries return mostly other-subsystem OEM packages (4 of 5 inspected), so a Code 28 device could show a wrong-device draft as "FillsMissing (provisional)" until the oracle runs after download | Sections 5.2 and 1.3 | Missing rule |
| ARCHITECTURE 17 (concurrency) | Each source has a timeout: WUA 5 minutes, others 2 minutes | Per-device Catalog lookups fit about 21 devices in 2 minutes serially. Nothing says partial drafts survive the timeout. A per-device budget, streaming and priorities are needed | Sections 8.2 and 8.6 | Likely inadequate |
| ARCHITECTURE 15 rule 8 | Failures are partial across sources | Partial results within a source are not covered | As above | Missing |
| ARCHITECTURE 19 (testing) | End-to-end tests in a disposable VM, by hand, in Phase 4 | No comparative benchmark, no legacy corpus, no harm metrics, no performance budgets. Sections 10 and 11 fill this gap | — | Missing |
| enumeration.md (timings) | 124 ms for 199 devices; 35–48 ms per `SetupVerifyInfFileW`; about 4.9 s for WMI | Single runs on one machine with no spread. Treat them as a baseline, then re-measure with repetitions (median and p95) | Hoefler and Belli rules 5 and 8 | Under-specified |
| mscatalog_wua.md (risks) | Microsoft may throttle or block automated clients | Still unverified. 22 sequential requests all succeeded; that is not evidence of no limit. The terms of use are still unreviewed | Section 8.4 | Still open |
| mscatalog_wua.md (WUA) | No local WUA scan was run | Still unmeasured (this study also could not run it). It is now benchmark item 8.3 | — | Open |
| ranking.md, line 116 | `pnputil /enum-devices /drivers` shows ranks only for packages in the store | Correct, and useful: it is the basis of the independent ground-truth oracle (4.1) | pnputil docs | Confirmed; new use |

---

## 14. Risks, unknowns and claims to verify

### 14.1 Risks and unknowns

- **WUA search duration** (cold and warm) is unknown, and it sets the real `T_scan`.
- **Catalog limits.** Rate limits, terms-of-use limits on automated access, and latency at other times of day are unknown. My n of 13 and 9 comes from one client on one day.
- **CHID targeting.** VMs probably cannot receive CHID-targeted OEM drivers, which biases T2 against OEM-heavy tools. T1 is needed.
- **Gradual rollout and Cloud-Initiated Driver Recovery** make Windows Update baselines drift between days.
- **Competitor behaviour:**
  - competitors may behave differently in VMs (no evidence either way);
  - some may ignore synthetic devnodes on T3;
  - some may phone home with inventories, and only hosts and volumes can be seen.
- **Licensing and legal:**
  - free-tier limits (DriverMax: 2 installs a day, 10 a month) and trials (Driver Easy 7 days, Avast 15 days) constrain the install arms;
  - licences cost money, which is the user's decision;
  - reverting snapshots to reset trials is off-limits;
  - DeWitt-style clauses may restrict publishing named results. The Avast EULA was unreachable.
- **Safety.** PUA-flagged tools run only in isolated VMs with LAN access blocked. Accepting EULAs and consent prompts is a human action.
- **Ground truth:**
  - the oracle-reachable ceiling depends on how complete the candidate search is, so vendor sites outside the allow-list may hide better drivers;
  - the time-boxed manual check and the `E?` category reduce this risk but do not remove it.
- **Physical hardware.** Real legacy cards and laptops have to be bought, and old hardware fails.
- **Statistical power.** Legacy strata may be small, and McNemar needs discordant pairs. Plan to extend the corpus after the first round.
- **Population data.** linuxhw is biased toward Linux users and older machines, and was last updated in 2023.
- **Tooling.** The current Procmon lists Windows 11+ client support only, so Windows 10 guests need ETW/WPR.
- **Search coverage.** The WebSearch budget ran out, so further published tests (for example by AV test labs) and academic studies of driver updaters may exist that I did not find.

### 14.2 Claims to verify

- WUA search time on Windows 10 and 11 VMs and on a physical PC, cold and warm.
- Catalog error behaviour at concurrency 2 and 4, and whether 429 or 8DDD0010 appear under load.
- Which PCI IDs Hyper-V Gen 1 exposes for the legacy NIC and S3 video (DEC 21140? S3 Trio?), and VirtualBox's PCnet and PRO/1000 subsystem IDs.
- Whether the Vista-labelled ES1370 package (6.0.0.0) and the 2008 Intel 82540EM package are applicable on Windows 10/11 x64 under the oracle.
- Whether major competitors list and look up DevGen SWD or ROOT devnodes.
- Whether VM SMBIOS (CHID) prevents Windows Update from offering CHID-targeted drivers.
- What Brown, Cai and DasGupta recommend for intervals (Wilson or Jeffreys for small n, Agresti–Coull for large n), from the full paper.
- The TopTenReviews test details (149 outdated drivers, per-tool counts) from the original page.
- The default URL retrieval timeout for revocation checks.
- Whether `SetupVerifyInfFileW` can run in parallel safely, to cut the signature pass.
- The exact pktmon command flags for capture and pcapng conversion.

---

## 15. Sources

All web sources were accessed on 2026-12-08 unless noted. "Status" applies to the claims used.

### 15.1 Project and teammate files (read only)

- `C:\src\desktop_projects\driver-manager\docs\SPEC.md`
- `C:\src\desktop_projects\driver-manager\docs\ARCHITECTURE.md`: sections 7.2, 9.2, 10.2–10.3, 11.1, 15, 17, 18, 19
- `C:\src\desktop_projects\driver-manager\docs\research\enumeration.md`, `mscatalog_wua.md`, `ranking.md`
- `%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\data\pci.ids.txt`: a teammate's snapshot, version 2026.12.08
- My own data: `...\research2\bench\cat_html\` (raw pages and summary JSON), `...\research2\bench\scripts\catq.py`, `catdetail.py`, `pdftext.py`

### 15.2 Live measurements

- https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_1022%26DEV_2000 (and the other IDs in 5.2) [measured]
- https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=3a4f651c-9b9e-46b8-aa3a-f589c5299d55 (and the other update IDs in 5.2) [measured]

### 15.3 Microsoft documentation [verified]

| Page | URL | Date |
| --- | --- | --- |
| PnPUtil command syntax | https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax | ms.date 2024-01-08; updated 2025-11-12 |
| PnPUtil examples | https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-examples | — |
| DevGen | https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devgen | — |
| DevGen command syntax | https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devgen-command-syntax | — |
| DevCon Install | https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/devcon-install | — |
| SwDeviceCreate | https://learn.microsoft.com/en-us/windows/win32/api/swdevice/nf-swdevice-swdevicecreate | — |
| SW_DEVICE_CREATE_INFO | https://learn.microsoft.com/en-us/windows/win32/api/swdevicedef/ns-swdevicedef-sw_device_create_info | — |
| SetupAPI text logs | https://learn.microsoft.com/en-us/windows-hardware/drivers/install/setupapi-text-logs | — |
| Device Manager error messages | https://learn.microsoft.com/en-us/windows-hardware/drivers/install/device-manager-error-messages | — |
| Windows Sandbox | https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/ | ms.date 2026-03-29 |
| Windows Sandbox FAQ | https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-faq | ms.date 2024-10-23 |
| Hyper-V generation 1 or 2 | https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/plan/should-i-create-a-generation-1-or-2-virtual-machine-in-hyper-v | updated 2026-11-18 |
| Hyper-V checkpoints | https://learn.microsoft.com/en-us/virtualization/hyper-v-on-windows/user-guide/checkpoints | — |
| Plan for Discrete Device Assignment | https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/plan/plan-for-deploying-devices-using-discrete-device-assignment | — |
| Packet Monitor | https://learn.microsoft.com/en-us/windows-server/networking/technologies/pktmon/pktmon | — |
| Autoruns | https://learn.microsoft.com/en-us/sysinternals/downloads/autoruns | — |
| Process Monitor | https://learn.microsoft.com/en-us/sysinternals/downloads/procmon | — |
| Windows Performance Recorder | https://learn.microsoft.com/en-us/windows-hardware/test/wpt/windows-performance-recorder | — |
| WebView2 performance | https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance | — |
| Defender PUA protection | https://learn.microsoft.com/en-us/defender-endpoint/detect-block-potentially-unwanted-apps-microsoft-defender-antivirus | — |
| Malware and unwanted-software criteria | https://learn.microsoft.com/en-us/defender-xdr/criteria | — |
| Recommended driver block rules | https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules | — |
| Gradual rollout | https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout | — |
| Cloud-Initiated Driver Recovery (blog) | https://techcommunity.microsoft.com/blog/hardware-dev-center/introducing-cloud-initiated-driver-recovery-for-windows-update/4519075 | 2026-05-12 |
| IUpdateSearcher::Search | https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search | — |
| Manage network retrieval and path validation | https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2008-R2-and-2008/cc771429(v=ws.10) | — |

### 15.4 Emulators and device data [verified]

- https://www.qemu.org/docs/master/system/i386/pc.html
- https://www.virtualbox.org/manual/topics/BasicConcepts.html
- https://www.virtualbox.org/manual/topics/networkingdetails.html
- https://pci-ids.ucw.cz/
- https://linux-hardware.org/
- https://api.github.com/users/linuxhw/repos?per_page=100
- https://raw.githubusercontent.com/linuxhw/DevicePopulation/master/README.md
- https://raw.githubusercontent.com/linuxhw/LsUSB/master/README.md
- https://raw.githubusercontent.com/linuxhw/Drivers/master/README.md

### 15.5 Open-source Catalog clients [verified]

- https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/private/Invoke-KbCatalogRequest.ps1
- https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/ (Get-KbUpdate.ps1, Invoke-Parallel.ps1)
- https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Private/Invoke-CatalogRequest.ps1

### 15.6 Competitors and prior tests

- https://www.iobit.com/en/eula-db.php [verified]
- https://www.drivermax.com/ [verified]
- https://www.drivereasy.com/faq/ [verified]
- https://filecache.mediaroom.com/mr5mr_nortonlifelock/178653/Avast-Driver-Updater-Reviewers-Guide-2022.pdf, redirected from newsroom.gendigital.com [verified]
- https://www.avast.com/eula: HTTP 403 [unverified]
- https://www.pcworld.com/article/472628/driver_update_utilities.html [verified]
- https://www.computerworld.com/article/1596055/6-software-and-driver-update-utilities-compared.html [verified]
- https://www.heise.de/download/specials/Treiber-Updater-im-Vergleich-Lohnen-sich-die-Update-Helfer-6026639 [verified]
- https://www.heise.de/download/specials/Norton-Driver-Updater-im-Test-9660125 [verified]
- https://www.heise.de/security/meldung/Trend-Micro-wird-vorgeworfen-bei-Windows-Treiber-Test-betrogen-zu-haben-4768607.html [verified]
- https://www.malwarebytes.com/blog/cybercrime/2015/06/driver-updaters-digital-snake-oil-part-2 [verified]
- https://www.techradar.com/best/best-driver-update-software [verified page; method not visible]
- https://www.toptenreviews.com/best-driver-update-software: returned the site index [partially_verified]

### 15.7 Literature

Metadata for all items below was checked through the Crossref API (https://api.crossref.org/works/<DOI>) and, for some, Semantic Scholar.

- Raasveldt, Holanda, Gubner, Mühleisen (2018), DBTest: https://doi.org/10.1145/3209950.3209955. PDF: https://t1mm3.github.io/assets/papers/dbtest18.pdf [verified]
- Hoefler, Belli (2015), SC: https://doi.org/10.1145/2807591.2807644. PDF: https://htor.inf.ethz.ch/publications/img/hoefler-scientific-benchmarking.pdf [verified]
- Georges, Buytaert, Eeckhout (2007), OOPSLA: https://doi.org/10.1145/1297027.1297033. PDF: https://dri.es/files/oopsla07-georges.pdf [verified]
- Kalibera, Jones (2013), ISMM: https://doi.org/10.1145/2464157.2464160. Abstract: https://kar.kent.ac.uk/33611/ [verified]
- Mytkowicz, Diwan, Hauswirth, Sweeney (2009), ASPLOS: https://doi.org/10.1145/1508244.1508275 [metadata only]
- van der Kouwe et al. (2018): https://arxiv.org/abs/1801.02381 [verified]
- SIGPLAN Empirical Evaluation: https://www.sigplan.org/Resources/EmpiricalEvaluation/ [verified, in part]
- Wheeler, DeWitt clause: https://www.dwheeler.com/essays/dewitt-clause.html [verified]
- Wilson (1927): https://doi.org/10.1080/01621459.1927.10502953 [metadata]
- Agresti, Coull (1998): https://doi.org/10.1080/00031305.1998.10480550 [metadata]
- Brown, Cai, DasGupta (2001): https://doi.org/10.1214/ss/1009213286 [abstract, in part]
- McNemar (1947): https://doi.org/10.1007/BF02295996 [abstract]
- Gonzalez-Barahona et al. (2017): https://doi.org/10.1007/978-3-319-57735-7_17 [abstract, in part]
- Zerouali et al. (2018): https://doi.org/10.1007/978-3-319-90421-4_6 [metadata]
- Zerouali et al. (2019): https://doi.org/10.1002/smr.2157 [abstract, in part]
- Card, Moran, Newell (1980): https://doi.org/10.1145/358886.358895 [metadata]
- Glerum et al. (2009): https://doi.org/10.1145/1629575.1629586 [metadata]
