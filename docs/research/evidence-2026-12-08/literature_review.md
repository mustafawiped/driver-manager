# literature_review: Finding, vetting and evaluating drivers for older hardware (checked 2026-12-08)

Topic owner: research team member "literature_review". Project: Driver Manager
(Tauri 2 + Rust + React, Windows 10/11 x64). Builds on docs/research/*.md
(2026-12-07); does not repeat them. Corrections to that research are in
section 6.

## 1. Scope and method

- Seven themes from the brief: (1) driver reliability and "newer is not always
  better"; (2) legacy hardware when no current driver exists (reuse, synthesis,
  wrappers, passthrough, class drivers); (3) device identification and matching;
  (4) software update security; (5) vulnerable signed drivers (BYOVD);
  (6) driver updaters as PUP/scareware; (7) evaluation methodology.
- Every bibliography entry below was opened in this session. For ACM papers the
  ACM Digital Library returned HTTP 403 to automated reads, so DOIs were checked
  in the Crossref registry (api.crossref.org/works/<DOI>) and the content was
  read from an author, lab, conference or institutional copy. PDFs were read
  with pdftotext from the copy WebFetch saved; no executables or archives were
  downloaded.
- Limitation: the shared web-search budget ran out part-way through. After that,
  only URLs known in advance or linked from opened pages were fetched. Gaps that
  this caused are listed in section 8 (independent accuracy tests of driver
  updaters, consumer-protection actions, academic work on Windows driver
  recommendation).
- No hardware IDs of this computer were sent anywhere. The one Catalog query used
  a generic, well-known ID (`PCI\VEN_168C&DEV_002B`, an Atheros AR9285 Wi-Fi chip
  from 2009).
- Status tags: verified (primary source opened), partially_verified, unverified,
  contradicted (sources disagree; both named).

## 2. Summary

1. **Old hardware is mostly a search-and-rank problem, not a driver-writing
   problem.** Microsoft's Update Catalog is a deep archive: a 2009 Wi-Fi chip has
   826 Catalog entries, from a Windows 7 entry last updated 4/7/2009 to Windows 10
   servicing drivers whose titles carry the date 9/20/2017. Windows' INF rules let Windows 7-era
   `NTamd64` and `NTamd64.6.1` models sections apply on Windows 10/11, so the
   existing ranking oracle (D1) can judge legacy packages without a special path.
   Many old devices need no vendor driver at all: Windows ships class drivers for
   USB audio, video, HID, storage, printers, CDC serial and Bluetooth, and since
   2026-07-01 Windows ranks its IPP class driver first for printers.
2. **Driver reuse and synthesis research (VM reuse, RevNIC, Termite, Decaf,
   NDISwrapper) works, but every technique needs kernel code of our own or
   modified or unsigned drivers.** Those are spec non-goals. The only spec-compatible
   form is to tell users about user-level passthrough (for example WSL 2 with
   usbipd-win for USB devices), as link-out guidance only.
3. **"Newer" is a weak signal and "older" is a real risk.** Static-analysis and
   crash-report studies show code hardens with age, but churn adds bugs. Microsoft
   gates new drivers with flighting and a 30-day gradual rollout that it can
   pause or cancel. Old signed drivers are the main BYOVD supply: Microsoft-certified
   drivers with memory and MSR primitives (Eclypsium: more than 40 drivers from at
   least 20 vendors; POPKORN: 38 bugs in 27 of 212 signed drivers; Carbon Black: 34
   vulnerable drivers, 27 with expired or revoked certificates). Windows' own
   blocklist is deliberately incomplete and can lag, and attackers defeat
   hash-only blocking by changing bytes that Authenticode does not cover.
4. **Memory integrity (HVCI) changes what "works" means for old drivers.** HVCI
   compatibility has been a signing requirement only since Windows 10 1607. From
   October 2026 Windows quality updates turn memory integrity on for eligible
   existing devices, so a pre-1607 driver may now fail to load.
5. **Driver and OEM updaters have a poor security and honesty record.** Duo Labs
   (2016) found remote code execution as SYSTEM in every preinstalled OEM updater
   it examined. ASUS Live Update shipped signed backdoors (2018-2019). ASUS
   DriverHub had a CVSS 4.0 9.4 flaw (2025). "System optimizer" software is a
   major pay-per-install buyer, and Microsoft classifies exaggerated
   device-health claims as unwanted software.
6. **To beat existing tools, measure precision first.** Updates are a rare
   positive class, so precision-recall analysis applies. No single tool can serve
   as ground truth (nine SCA tools disagreed by an order of magnitude on one
   project), so use pooled candidates, Windows' own rank as the oracle, and
   functional checks. Add safety metrics: blocklisted, non-WHQL or
   HVCI-incompatible offers, and rollback success.

## 3. Findings

### (a) Finding drivers for older hardware

**LIT-A1. The Microsoft Update Catalog is a deep, official archive of legacy WHQL drivers. [verified]**
- Observation, 2026-12-08: a search for `PCI\VEN_168C&DEV_002B` (Atheros AR9285,
  2009) returned 826 entries. Page 1 held Qualcomm Atheros "Net" drivers 10.0.3.456
  (dated 9/20/2017) labelled "Windows 10 Creators/Fall Creators Update and Later
  Servicing Drivers". The last page held "Microsoft driver update for Atheros
  AR9285", product "Windows 7", last updated 4/7/2009.
- At WER's scale, the driver population is large and changes constantly. Glerum et
  al. (SOSP 2009) report more than 2 million unique PnP IDs seen by WER, and 25 new
  plus 100 revised drivers released per day (2005 data).
- Implication: for old devices, search the Catalog across all OS labels (Windows
  7, 8, 8.1, 10), not only "Windows 11" labels. Expect many duplicates per package:
  dedupe by SHA-256 (ARCHITECTURE 10.4) and let the oracle pick. Earlier research
  noted a 1000-result cap; for broad IDs, older entries may fall past it, so query
  the most specific IDs first.
- Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_168C%26DEV_002B ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_168C%26DEV_002B&p=33 ; https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/

**LIT-A2. Windows 7/8.1-era INF packages are applicable on Windows 10/11 by INF rules, so the oracle can rank them unchanged. [verified]**
- Windows picks the Models section with the highest OS version that is not above
  the running OS.
- Undecorated-version sections such as `NTamd64` apply to all later x64 versions.
  An `NTamd64.6.1` (Windows 7) section therefore applies on 10.0 unless the INF
  also has a 10.0 section, or an empty section that excludes later versions.
- BuildNumber decorations exist only from Windows 10 1607 (build 14310 and later).
- Source: INF Manufacturer Section (ms.date 2025-05-21),
  https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section

**LIT-A3. Windows 10 reclassified some PCI IDs, so legacy INFs often match more weakly than they did on Windows 7. [verified doc; consequence partially_verified]**
- Microsoft notes that in Windows 10 some IDs that were in the Hardware IDs list
  now appear in the Compatible IDs list.
- PCI hardware IDs run from `VEN&DEV&SUBSYS&REV` down to `VEN&DEV&CC`. Compatible
  IDs run down to `PCI\CC_ccss`.
- Consequence: an old INF that names only `VEN&DEV` can rank as a compatible-ID
  match. A newer OEM INF with a `SUBSYS` match then outranks it, even if it is
  older by date. The oracle captures this. The "why not offered" text must
  explain it, and the pre-download estimate (ARCHITECTURE 10.2) must read the
  device's own ID lists and never assume the Windows 7 ordering.
- Source (ms.date 2024-05-02; the page itself links to the PCI ID Repository):
  https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices

**LIT-A4. One driver package usually covers many chipsets, so search by ID ladder and trust the INF's ID list, not product names. [verified for Linux; transfer to Windows partially_verified]**
- Kadav & Swift (ASPLOS 2012) studied about 5 million lines of Linux driver code:
  - 28% of drivers support more than one chipset, and those drivers cover 83% of
    devices.
  - Generic drivers reach very wide: usb-serial covers more than 500 chipsets,
    usb-storage and usb-audio more than 200 each, and the Radeon DRM driver more
    than 400.
  - 44% of drivers contain code outside their class definition.
- Implication: for an old device, a sibling-chipset or family package may contain
  its ID. Search the Catalog in this order:
  1. full hardware IDs;
  2. `VEN&DEV` (and `VID&PID` for USB) without `SUBSYS`/`REV`;
  3. compatible IDs, last.
  Let the oracle decide. Never infer support from marketing names.
- Source: https://pages.cs.wisc.edu/~swift/papers/asplos12_drivers.pdf (DOI 10.1145/2150976.2150987)

**LIT-A5. For many device classes the right answer for old hardware is Windows' in-box class driver. [verified]**
- Windows ships class drivers that install automatically for USB-IF classes and
  are updated through Windows Update. Microsoft tells developers to check first
  whether a Microsoft-provided driver meets the device's needs, and to write a
  driver only when necessary. The classes include:
  - Audio: usbaudio.sys
  - CDC serial: usbser.sys
  - HID: hidclass/hidusb
  - Image and scanners: usbscan.sys
  - Printer: usbprint.sys
  - Mass storage: usbstor/uaspstor
  - Video: usbvideo.sys
  - Bluetooth: bthusb.sys
  - RNDIS, NCM and MBIM
  Page updated 2025-08-15.
- Printers, per Microsoft's end-of-servicing plan (ms.date 2025-05-09):
  - Since Windows 10 21H2, Mopria printers work with the inbox IPP class driver.
  - From 2026-01-15, no new printer drivers are published to Windows Update for
    Windows 11 and Server 2025+, except case by case.
  - From 2026-07-01, driver ranking always prefers the IPP inbox class driver.
  - From 2027-07-01, third-party printer driver updates are security fixes only.
  - Existing drivers stay installable. Submissions with a ceiling of Windows 10 or
    lower are still signed.
- Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes ; https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows

**LIT-A6. Driver reuse and synthesis research shows old drivers can be revived, but none of it fits this app's non-goals. [verified]**
- LeVasseur et al. (OSDI 2004) ran unmodified drivers in their original OS inside
  a VM. Network performance was within 3-8% of native, at about 0.12% CPU per
  extra VM.
- RevNIC (EuroSys 2010) reverse-engineered four closed Windows NIC drivers and
  ported them to four different operating systems (PC and embedded), with
  nearly identical performance.
- Termite (SOSP 2009) synthesized drivers from formal device specifications and
  reused one specification for both Linux and FreeBSD.
- Decaf (USENIX ATC 2009) moved more than 75% of functions to user-mode Java in
  four of five drivers, staying within about 1% of native performance.
- NDISwrapper implements the Windows kernel and NDIS APIs inside Linux. It is a
  Beta project; its SourceForge page was last updated 2020-05-03.
- Every one of these needs kernel code of our own, or unsigned or modified
  drivers (spec non-goals), or runs on another OS.
- The user-level form available on Windows is passthrough to a Linux VM: WSL 2
  with usbipd-win (Learn, ms.date 2024-04-16, updated 2026-06-02). It needs a
  third-party MSI and admin rights to bind, and the device is unavailable to
  Windows while attached. Implication: link-out guidance only, never automated.
- Sources: see bibliography entries 10-15.

**LIT-A7. Naming devices from defunct or merged vendors needs the community ID repositories; bundle them rather than fetching at runtime. [verified]**
- The PCI ID Repository and the USB ID Repository are volunteer-maintained,
  published as daily snapshots, and dual-licensed (GPL-2.0-or-later or BSD-3).
  Maintainers: Albert Pool and Martin Mareš (PCI); site by Stephen J. Gowdy (USB).
- Microsoft's PCI identifiers page itself points to pci-ids.ucw.cz.
- Observation, 2026-12-08: `https://www.linux-usb.org/usb-ids.html` failed the TLS
  host-name check (the certificate is for sf.net). usb-ids.gowdy.us served
  correctly.
- Implication: ship reviewed snapshots in the build (the app is HTTPS-only with an
  exact-host allow-list) and use them for display names only, never for
  matching.
- Sources: https://pci-ids.ucw.cz/ ; https://usb-ids.gowdy.us/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices

**LIT-A8. Crowd and telemetry evidence of "does this driver work on this hardware" exists, but not as a public Windows dataset. [partially_verified]**
- Linux has hw-probe and the Linux Hardware Database, which lists 357,968
  computers and 611,168 parts. Per-device statuses: works, limited, fixed,
  detected, failed, malfunc. It suggests a kernel version or third-party driver
  when a driver is missing, and anonymizes MACs and serials with a salted
  SHA-512 prefix.
- Microsoft's telemetry drives:
  - WER: it catalogs PnP IDs in kernel crash reports and tags out-of-date drivers;
  - gradual rollout of drivers, throttled per HWID and CHID cluster, with pause
    and cancel;
  - safeguard holds that block feature updates on devices with known issues.
  None of these is exposed as an API.
- Implication: the strongest available "works here" signal is that Windows Update
  offers the driver to this PC. Catalog-only and vendor-site candidates lack it,
  which supports `NotOfferedByWindowsUpdate`.
- That no public Windows equivalent of hw-probe exists is an absence finding: it
  is not proven.
- Sources: https://github.com/linuxhw/hw-probe ; https://linux-hardware.org/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout ; https://learn.microsoft.com/en-us/windows/deployment/update/safeguard-holds

**LIT-A9. No academic work on driver recommendation or compatibility prediction for Windows was found. [unverified]**
- The search budget ran out before a full search. The closest verified work is
  Microsoft's operational systems (LIT-A8) and Linux driver studies (LIT-A4).
- Treat as an open question.

### (b) Safety of old drivers

**LIT-B1. Neither "newest" nor "oldest" is safe by default; the literature supports Windows' rank plus staged-rollout evidence, plus rollback. [verified]**
- Code hardens with age. Chou et al. (SOSP 2001), studying Linux and OpenBSD,
  found:
  - device drivers had error rates up to 3-7 times higher than the rest of the
    kernel;
  - the newest quartile of files had up to twice the error rate of the oldest;
  - bugs stayed in the Linux kernel about 1.8 years on average before a fix.
- By Linux 2.6 (2003-2011), the drivers directory's fault rate had dropped below
  that of other directories such as arch (Palix et al., TOCS 2014). This
  supersedes the 2001 driver ratio.
- WER (Glerum et al.): crash frequency per kernel-driver class fell each year from
  2004 to 2006, except anti-virus and storage. The authors attribute the
  anti-virus exception to feature churn and say typical device drivers improve
  after release.
- Microsoft flights drivers to Insider rings and runs a 30-day monitored gradual
  rollout. It can pause a rollout (throttle shown as 0%) or cancel it
  ("expiration") on quality signals.
- Implication: keep D1 (never offer what Windows ranks lower). Keep the
  `NotOfferedByWindowsUpdate` flag for Catalog-only and vendor finds. Treat rollback
  as a core feature, not an extra.
- Sources: https://www.cs.columbia.edu/~junfeng/papers/metrics/ ; https://arxiv.org/abs/1407.4346 ; https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-flighting

**LIT-B2. Microsoft certification is not a safety guarantee: old signed drivers are the main BYOVD supply. [verified]**
- Eclypsium "Screwed Drivers" (DEF CON 27, 2019-08-10, updated 2023-06-09): more
  than 40 drivers from at least 20 vendors, all certified by Microsoft, exposed
  physical memory, MSRs, control and debug registers, and I/O space.
- POPKORN (ACSAC 2022): 38 high-impact bugs in 27 of 212 signed drivers, with no
  false positives on manual verification; 31 were previously unknown.
- Carbon Black TAU (2023-10-31): 34 unique vulnerable drivers (237 hashes); 15 had
  expired certificates and 12 revoked ones; only two vendors shipped fixes.
- Sophos (2020-02-06): RobbinHood ransomware used GDRV.SYS from a discontinued
  Gigabyte package (CVE-2018-19320, signature expired 2013-10-17).
- Dell dbutil_2_3.sys (CVE-2021-21551) is in CISA's Known Exploited
  Vulnerabilities catalog.
- Pattern (our inference from these cases, not a measured result): the
  vulnerable drivers are mostly OEM and utility drivers (BIOS and firmware tools,
  overclocking, monitoring, anti-rootkit), not PnP function drivers for a device.
- Sources: bibliography entries 31-36.

**LIT-B3. Windows' built-in blocklist protection is incomplete and lagging, and hash-only blocking is evadable. [verified; update cadence contradicted]**
- Microsoft says:
  - the blocklist has been on by default since the Windows 11 2022 update, and is
    enforced under HVCI, Smart App Control or S mode;
  - it is updated quarterly, plus through monthly updates;
  - the published list is usually more complete than the copy in the OS and on
    Windows Update, because some blocks are held back to avoid breaking devices;
  - blocking can cause malfunction or, rarely, a blue screen.
  (ms.date 2026-05-01, updated 2026-10-08.)
- Check Point (2025-02-24) found the opposite cadence: the auto-updated list
  changes only once or twice a year. Its case also shows the other weaknesses:
  - attackers used legacy Truesight.sys 2.0.2, loadable under the pre-2015-07-29
    certificate exception and absent from the blocklist;
  - they made more than 2,500 validly signed variants by editing 8 bytes that
    Authenticode excludes (PE checksum and WIN_CERTIFICATE padding);
  - Microsoft's blocklist update covering all variants has been available since
    2024-12-17.
- LOLDrivers (MagicSword, community) lists 719 entries (594 vulnerable, 125
  malicious, 2,421 samples), with JSON and CSV exports.
- Sources: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules ; https://research.checkpoint.com/2025/large-scale-exploitation-of-legacy-driver/ ; https://www.loldrivers.io/

**LIT-B4. The code-signing PKI fails in ways that matter to an updater. [verified]**
- Certified PUP (CCS 2015):
  - 88-95% of 356K signed samples (2006-2015) were PUP;
  - only 15% of PUP certificates and 17% of malware certificates were revoked;
  - timestamped signed malware still validates after its certificate is revoked.
- Certified Malware (CCS 2017):
  - 72 likely compromised certificates;
  - an estimated 80% of abusive certificates stay a threat for more than 5.6 years;
  - copying a signature onto malware (an invalid signature) fooled 34 anti-virus
    products.
- ShadowHammer (Kaspersky, 2019-03-25): trojanized ASUS Live Update builds were
  validly signed by ASUS and hosted on ASUS servers (June-November 2018); about
  57,000 Kaspersky users installed one.
- Implication: keep the WHQL catalog as the trust anchor (D8, D20), keep vendor
  Authenticode as necessary but not sufficient, and keep fail-closed revocation
  checks (ARCHITECTURE 11.2).
- Sources: bibliography entries 37, 41, 27.

**LIT-B5. Memory integrity (HVCI) compatibility is the new failure mode for old drivers. [verified]**
- HVCI compatibility has been a driver requirement only since Windows 10 1607.
  Incompatible drivers can malfunction or, rarely, cause a blue screen. HVCI
  blocks drivers that:
  - allocate executable pool;
  - have writable-and-executable sections;
  - have sections not aligned to 0x1000;
  - place the IAT in an executable section.
- Testing: Driver Verifier flag 0x02000000, and the HLK HVCI Readiness Test
  (required for Microsoft signing).
- Load failures are logged in CodeIntegrity/Operational, typically event 3087.
- Auto-enabled HVCI is silently turned off when it blocks a boot-critical driver.
- New: from October 2026, Windows quality updates enable memory integrity on
  eligible existing devices. Existing explicit settings are respected. The blog
  is dated 2026-08-31 and the "Enable memory integrity" page has ms.date
  2026-10-21.
- Implication: an old driver the app installs may fail to load, or may stop
  memory integrity from being turned on.
- Sources: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard ; https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement ; https://techcommunity.microsoft.com/blog/windows-itpro-blog/expanding-memory-integrity-protection-across-windows-devices/4551984 ; https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity

**LIT-B6. Rollback and post-install health checks are supported by every reliability source. [verified]**
- Drivers fail in the field in ways that only show up at scale: in one WER
  investigation, 96% of the computers reporting a crash in Windows event tracing
  were running one third-party device driver.
- Fault-tolerance research (Nooks, shadow drivers) exists because drivers were
  the principal failing component:
  - Ball et al. report that drivers cause 85% of Windows XP crashes;
  - the Nooks page cites 85% of recently reported XP failures.
- Microsoft itself pauses or cancels driver rollouts on quality signals and holds
  OS updates (safeguard holds) on driver issues.
- Implication: keep the exported-package backup (ARCHITECTURE 12). Add a health
  check after install: problem code, CodeIntegrity events 3076, 3077 and 3087
  (3076 audit and 3077 block per the earlier ranking.md research; 3087 per
  Microsoft's memory integrity enablement page), and the user's confirmation
  that the device works. Offer one-click rollback.

### (c) How to evaluate and beat existing tools

**LIT-C1. Updaters are high-value targets with a poor record; the baseline to beat is low. [verified]**
- Duo Labs (2016) reported twelve vulnerabilities in the preinstalled updaters of
  Acer, ASUS, Dell, HP and Lenovo:
  - every vendor's updater had at least one remote code execution as SYSTEM;
  - all except Dell fetched manifests over HTTP;
  - almost none validated manifest integrity.
- Bellissimo et al. (HotSec 2006): many update systems were open to weak
  man-in-the-middle attacks.
- Cappos et al. (CCS 2008):
  - all 10 package managers studied were vulnerable;
  - false credentials obtained official-mirror status in all 5 distributions
    tried;
  - signed-but-old packages can be replayed (replay and freeze attacks).
- Recent cases:
  - ASUS DriverHub CVE-2025-3462 (CVSS 4.0 8.4, CWE-346) and CVE-2025-3463 (9.4,
    CWE-295), published 2025-05-09: crafted HTTP requests from untrusted origins;
  - Dell SupportAssist CVE-2019-3719: remote code execution from the same network
    segment.
- Implication: no local web server, no URI handlers, no browser-driven install
  path. Keep Tauri IPC deny-by-default and HTTPS plus the exact-host allow-list.
- Sources: bibliography entries 26-30.

**LIT-C2. TUF and Uptane give a ready-made threat checklist; the current design covers transport and signatures but not metadata freshness. [verified for TUF; gap analysis partially_verified]**
- TUF spec v1.0.37 (last modified 2026-10-08) protects against: arbitrary
  installation, endless data, extraneous dependencies, fast-forward, indefinite
  freeze, malicious mirrors, mix-and-match, rollback, key compromise and wrong
  software.
- Uptane (escar Europe 2016) adapts TUF to devices whose many components are
  updated from a central decision.
- Mapping to Driver Manager:
  - endless data: covered (size caps, 11.1);
  - wrong and arbitrary software: covered (WHQL catalog plus membership, 11.2);
  - rollback of the installed driver: covered (D1, "never older");
  - indefinite freeze and mix-and-match of source metadata (Lenovo XML and HP CVA
    are unsigned; the Catalog is HTML): not covered;
  - key compromise of vendor Authenticode keys: partly covered, via the WHQL
    anchor.
- Sources: https://theupdateframework.github.io/specification/latest/ ; https://ssl.engineering.nyu.edu/papers/samuel_tuf_ccs_2010.pdf ; https://ssl.engineering.nyu.edu/papers/kuppusamy_escar_16.pdf

**LIT-C3. "System optimizer" software sits in the PUP and scareware economy; Microsoft's criteria define what an honest updater must not do. [verified; driver updaters not named in the studies opened, so partially_verified for that category]**
- Pay-per-install (Thomas et al., USENIX Security 2016):
  - "cleanup" and system optimizer utilities are among the most common buyers of
    installs;
  - an install costs $0.10-$1.50;
  - PPI networks drive more than 60 million download attempts per week.
- PUP prevalence (Kotzias et al., USENIX Security 2016): 54% of 3.9M hosts had
  PUP. The top advertisers included rogueware claiming to improve performance
  (Regclean Pro, Optimizer Pro, SpeedUpMyPC).
- Fake anti-virus (Rajab et al., LEET 2010) was 15% of web malware Google
  detected; it used fake scans.
- Microsoft's criteria (updated 2026-12-05) class as unwanted software anything
  that:
  - exaggerates device health;
  - makes misleading claims about files or registry entries;
  - presents alarming claims and requires payment to fix them.
- Microsoft's 2018 blog post on coercive messaging returned HTTP 404 on
  2026-12-08; the criteria page carries the rule.
- Sources: bibliography entries 42-46.

**LIT-C4. Evaluation must be precision-first, pooled and functional. [verified]**
- Updates are a minority class, and on imbalanced data precision-recall plots
  are more informative than ROC (Saito & Rehmsmeier 2015).
- Tools disagree: nine SCA tools reported 17-332 vulnerable dependencies on one
  project, and database accuracy was the differentiator (Imtiaz et al., ESEM
  2021). So never take one tool's output as ground truth; pool and adjudicate.
- Evaluate the user task, not only accuracy metrics; many accuracy metrics are
  strongly correlated (Herlocker et al., TOIS 2004).
- Noisy update bots cause notification fatigue, and scarce compatibility evidence
  leaves users suspicious of updates (He et al., TSE 2023, Dependabot).
- Sources: bibliography entries 47-50.

**LIT-C5. Independent accuracy tests of driver updaters, and consumer-protection actions against optimizer or driver-updater sellers, were not verified in this pass. [unverified]**
- Search budget exhausted. The one FTC case-page URL tried
  (ftc.gov .../cases-proceedings/restoro-reimage) returned HTTP 404 on
  2026-12-08, so no FTC action is cited.
- The competitor-analysis teammate should fill this gap.

## 4. Design implications

The detailed list is in the structured result; this is the reasoning.

1. **Legacy search ladder (ARCHITECTURE 9.2, 10.2).**
   - Query the Catalog per device in this order: each full hardware ID, then
     `VEN&DEV` (or `VID&PID`) without `SUBSYS`/`REV`, then compatible IDs, across
     all OS labels.
   - Dedupe by SHA-256 and let the oracle rank. Only the oracle may turn a legacy
     find into an offer.
   - Mark any candidate whose INF has no 10.0 models section, or whose catalog
     predates Windows 10 1607, as "Legacy driver (built for Windows 7/8/8.1)".
     Add a new `RiskFlag::LegacyDriver`.
2. **HVCI screen.**
   - Before offering a legacy candidate, read the memory integrity state.
     Whether it is readable unelevated is unverified.
   - Statically check every `.sys` the INF installs: reject writable-and-executable
     sections, section alignment other than 0x1000, and an IAT in an executable
     section.
   - With HVCI on, a failing package becomes `NotApplicable` ("would be blocked by
     memory integrity"). With it off, warn that the driver may stop memory
     integrity from being enabled; Windows starts enabling it automatically from
     October 2026.
   - After install, read CodeIntegrity events 3087, 3076 and 3077.
3. **Vulnerable-driver screen (new verification step).**
   - Compute file SHA-256 and Authenticode page hashes ("Authentihash") of every
     `.sys` in a candidate and in installed driver packages.
   - Compare against Microsoft's full recommended block rules, and against a
     reviewed LOLDrivers snapshot shipped in the build. Signer-plus-version rules
     defeat the hash-variant trick.
   - Reject matches with a new `KnownVulnerableDriver` reason. Flag installed
     matches.
   - LOLDrivers is not an official vendor domain, so do not fetch it at runtime
     (spec allow-list).
4. **Exclude OEM utility drivers.** Reject packages that install kernel services
   not bound to the target device's IDs: root-enumerated or service-only INFs,
   bundled tool drivers. This is where BYOVD drivers come from.
5. **Metadata freshness (TUF).** Persist per source the last-seen catalog
   timestamp and version per device. Warn when metadata goes backwards or is
   older than a threshold. Prefer signed metadata (Dell index CAB) over unsigned
   (Lenovo XML, HP CVA), and show the tier.
6. **Generalize D17.** Show "Using Windows' built-in class driver" for working
   devices on in-box class drivers (USB audio, video, HID, storage, printer, CDC,
   Bluetooth; IPP printers). Do not search vendor drivers for them unless there is
   a problem code or the user asks.
7. **Honest UX.**
   - Count only oracle-confirmed offers.
   - No alarm styling for old but working drivers.
   - No security claims unless the blocklist matched.
   - No bundling and no upsell.
   - "Up to date" is the expected common state.
8. **Attack surface.** No listening sockets, no URI scheme, no browser-to-app
   channel. Add a CI test that asserts no listener.
9. **Evaluation harness.** See section 5.

## 5. Proposed evaluation protocol for comparing Driver Manager with other tools

This protocol is derived from the literature above. It is a design proposal,
not a finding.

- **Testbeds:**
  - VM snapshots of Windows 10 22H2 and Windows 11 24H2/25H2, with and without
    memory integrity;
  - a small set of physical legacy machines or devices (released before 2016,
    drivers last published for Windows 7/8.1);
  - one machine per OEM catalog source (Dell, HP, Lenovo).
  Record hardware IDs locally only.
- **Tools compared:**
  - Windows Update and Device Manager (the baseline);
  - OEM tools for the matching model;
  - chip-vendor tools;
  - two or three third-party driver updaters chosen by the competitor study.
  Run third-party tools only inside disposable VMs. Capture network traffic to
  record hosts, TLS use and the identifiers sent.
- **Ground truth:**
  - pool every candidate any tool proposes, per device;
  - label each with Windows' own rank verdict (the oracle), WHQL/attestation/
    vendor-only status, blocklist and LOLDrivers status, and HVCI static-check
    result;
  - for offered drivers, install in the VM and check problem code 0, no
    CodeIntegrity blocks, and a class-specific smoke test;
  - adjudicate disagreements manually (pooling, as in IR evaluation).
- **Metrics:**

  | Metric | Definition |
  | --- | --- |
  | Precision of "update available" | offers that Windows ranks better, that install, and that work |
  | Recall | against the pooled set of verified-better drivers |
  | False-alarm rate | offers on fully updated machines |
  | Legacy coverage | Code 28/1/18 devices resolved, divided by such devices |
  | Safety violations | offers that are blocklisted, vendor-only signed, HVCI-incompatible, or ranked lower by Windows |
  | Rollback success | rollbacks that complete and leave the device working |
  | Honesty | count of unverifiable claims shown in the UI |
  | Privacy | hosts contacted, IDs sent |
  | Effort | time to result |

  Report precision-recall per device class, not ROC.

## 6. Where earlier research is wrong, outdated or incomplete

1. **chip_vendors.md `xc-vulnerable-driver-blocklist` (and ranking.md Q6b) is
   incomplete, and its cadence is contradicted.**
   - It says the list is updated quarterly and through monthly updates. Microsoft
     still says so (page updated 2026-10-08).
   - But Microsoft also says the in-OS list is less complete than the published
     one, and Check Point (2025-02-24) observed that the auto-updated list changes
     only once or twice a year.
   - The app must not rely on Windows' in-OS blocklist to protect users from a
     driver the app itself installs.
2. **ranking.md Q6b and chip_vendors.md say HVCI is on by default on most new
   devices; that is now outdated.** From October 2026, Windows quality updates
   also enable memory integrity on eligible existing devices (blog 2026-08-31;
   Learn page ms.date 2026-10-21). The design has no HVCI compatibility check.
3. **ARCHITECTURE 11.2 has no vulnerable-driver step and no HVCI step.** Both are
   needed once legacy packages are in scope (LIT-B2, LIT-B3, LIT-B5).
4. **ARCHITECTURE D17 limits "no driver needed" to keyboards and mice.** Microsoft
   documents class drivers for many more USB classes, and printer ranking now
   prefers the IPP class driver (LIT-A5).
5. **ARCHITECTURE 10.2's estimated match type can be wrong for legacy INFs**,
   because Windows 10 moved some IDs between the hardware and compatible lists
   (LIT-A3). The oracle remains authoritative; only the estimate needs a caveat.
6. **No corrections found to the ranking, enumeration, OEM or Tauri research.**
   The literature supports D1 (Windows' ranking instead of "newest wins") and the
   `NotOfferedByWindowsUpdate` flag.

## 7. Bibliography

Format: citation. Venue and year. DOI if any. URL opened. Status. Summary.
Implication.

### Theme 1. Driver reliability and quality

**1. Chou, A., Yang, J., Chelf, B., Hallem, S., Engler, D. "An Empirical Study of Operating Systems Errors."**
- Venue: SOSP 2001, pp. 73-88. DOI 10.1145/502034.502042 (Crossref checked).
- URL opened: https://www.cs.columbia.edu/~junfeng/papers/metrics/ [verified]
- Summary: Static analysis of Linux and OpenBSD kernels. Device drivers had error
  rates up to 3-7 times higher than the rest of the kernel. The newest quartile
  of files had up to twice the error rate of the oldest ("code hardens"). Bugs
  stayed in Linux about 1.8 years on average before being fixed.
- Implication: newer code is not automatically better, and driver bugs persist.
  Rank by Windows' rule, not by date, and keep rollback.

**2. Glerum, K., Kinshumann, K., Greenberg, S., Aul, G., Orgovan, V., Nichols, G., Grant, D., Loihle, G., Hunt, G. "Debugging in the (Very) Large: Ten Years of Implementation and Experience."**
- Venue: SOSP 2009, pp. 103-116. DOI 10.1145/1629575.1629586.
- URL opened: https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/ [verified]
- Summary:
  - Windows Error Reporting buckets crash reports from about a billion machines.
  - Kernel dumps are tagged for out-of-date drivers and for drivers known to
    corrupt the heap.
  - In one investigation, 96% of the faulting computers ran one third-party
    device driver.
  - Kernel-driver crash rates fell yearly from 2004 to 2006, except anti-virus and
    storage.
  - 25 new and 100 revised drivers appeared per day (2005); more than 2M PnP IDs.
- Implication: Microsoft's telemetry, not version numbers, decides driver
  quality. Windows Update's offer for this PC is the best available quality
  signal. Expect churn.

**3. Ball, T., Bounimova, E., Cook, B., Levin, V., Lichtenberg, J., McGarvey, C., Ondrusek, B., Rajamani, S. K., Ustuner, A. "Thorough Static Analysis of Device Drivers."**
- Venue: EuroSys 2006, pp. 73-85. DOI 10.1145/1217935.1217943.
- URL opened: https://www.microsoft.com/en-us/research/publication/thorough-static-analysis-of-device-drivers/ [verified]
- Summary: Driver bugs caused 85% of Windows XP crashes. The Static Driver
  Verifier checks more than 60 kernel API usage rules, and was run on more than
  100 drivers.
- Implication: driver code is the riskiest code on the system. Only Microsoft-
  certified (WHQL) packages carry evidence of this kind of testing, which supports
  D8.

**4. Swift, M. M., Bershad, B. N., Levy, H. M. "Improving the Reliability of Commodity Operating Systems" (Nooks).**
- Venue: SOSP 2003, pp. 207-222. DOI 10.1145/945445.945466 (Crossref checked).
- URL opened: https://nooks.cs.washington.edu [verified]
- Summary: Isolates drivers in lightweight kernel protection domains to stop
  driver failures crashing the OS. The page cites drivers as 85% of recently
  reported Windows XP failures. The follow-up OSDI 2004 paper, "Recovering
  Device Drivers", uses shadow drivers to recover failed drivers.
- Implication: drivers fail in the field. The app cannot add isolation (no kernel
  code), so it must rely on rollback and post-install checks.

**5. Ryzhyk, L., Chubb, P., Kuz, I., Heiser, G. "Dingo: Taming Device Drivers."**
- Venue: EuroSys 2009, pp. 275-288.
- URL opened: https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKH_09.abstract [verified]
- Summary: In real Linux driver defects, 39% came from poorly defined device-OS
  protocols and the multithreaded model (concurrency faults).
- Implication: many driver bugs are timing and protocol bugs that appear only on
  specific hardware. A driver that works on one PC is no proof for another, so
  per-device verification and rollback are needed.

**6. Kadav, A., Swift, M. M. "Understanding Modern Device Drivers."**
- Venue: ASPLOS 2012, pp. 87-98. DOI 10.1145/2150976.2150987.
- URL opened: https://pages.cs.wisc.edu/~swift/papers/asplos12_drivers.pdf [verified]
- Summary:
  - Studied all Linux drivers (more than 5M lines of code).
  - 44% have code outside their class definition.
  - 28% support more than one chipset and cover 83% of devices.
  - usb-serial covers more than 500 chipsets; 8% of driver code is near-duplicate.
- Implication: drivers for old devices often hide in family packages. Search by
  `VEN&DEV` and compatible IDs, and let the INF's ID list (the oracle) decide.

**7. Palix, N., Thomas, G., Saha, S., Calvès, C., Muller, G., Lawall, J. "Faults in Linux 2.6."**
- Venue: ACM TOCS 32(2), 2014. Extends "Faults in Linux: Ten Years Later", ASPLOS
  2011, DOI 10.1145/1950365.1950401 (Crossref checked).
- URL opened: https://arxiv.org/abs/1407.4346 [verified]
- Summary: Re-ran Chou's analysis on all Linux 2.6 releases (2003-2011). Faults
  per line fell. The drivers directory, which in Chou's data had up to 7 times
  more of certain kinds of faults, now has a lower fault rate than other
  directories such as arch.
- Implication: driver quality improves with tooling and maturity. Old mainstream
  drivers are not inherently worse; the risk is unmaintained ones.

**8. Microsoft. "Gradual rollout" (Partner Center driver publishing).**
- Updated 2025-07-18. Companion page: "Driver flighting", https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-flighting
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout [verified]
- Summary:
  - Drivers are throttled from 1% to 100%, with clusters by HWID plus CHID.
  - Each is monitored for 30 days.
  - Microsoft can pause a driver (throttle 0%) or cancel it ("expiration") when it
    fails quality checks, and Driver Shiproom can pause on other telemetry.
- Implication: Windows Update offers carry evidence that Catalog-only and vendor
  finds do not. Keep `NotOfferedByWindowsUpdate`. Never present Catalog age or
  version alone as quality.

**9. Microsoft. "Safeguard holds for Windows."**
- Updated 2025-10-02.
- URL opened: https://learn.microsoft.com/en-us/windows/deployment/update/safeguard-holds [verified]
- Summary: Safeguard holds stop a device with a known issue from being offered a
  new Windows version until a fix is found and verified (the page's example
  hold, ID 52796844, concerns a fingerprint sensor). The state is in the
  registry (GStatus, GatedBlockId).
- Implication: telemetry-based compatibility prediction is Microsoft's, not
  public. The app could show, read-only, that a feature update is held, but cannot
  map hold IDs to devices.

### Theme 2. Supporting legacy hardware when no current driver exists

**10. LeVasseur, J., Uhlig, V., Stoess, J., Götz, S. "Unmodified Device Driver Reuse and Improved System Dependability via Virtual Machines."**
- Venue: OSDI 2004.
- URL opened: https://www.usenix.org/conference/osdi-04/unmodified-device-driver-reuse-and-improved-system-dependability-virtual-machines [verified]
- Summary: Runs unmodified drivers with their original OS in a VM. Network
  performance was within 3-8% of native, at about 0.12% CPU per extra VM.
- Implication: VM reuse needs a hypervisor and a driver-domain OS, which are
  outside this app. User-level equivalent: passthrough guidance (entry 15).

**11. Chipounov, V., Candea, G. "Reverse Engineering of Binary Device Drivers with RevNIC."**
- Venue: EuroSys 2010, pp. 167-180. DOI 10.1145/1755913.1755932 (Crossref checked).
- URL opened: https://llvm.org/pubs/2010-04-EUROSYS-RevNIC.html [verified]
- Summary: Recovers a closed binary driver's hardware protocol and generates new
  driver code without source or documentation. Ported four proprietary Windows
  NIC drivers to four different OSes (PC and embedded) with nearly identical
  performance.
- Implication: technically shows old Windows drivers can be regenerated, but the
  result is unsigned new kernel code, a spec non-goal. Not applicable.

**12. Ryzhyk, L., Chubb, P., Kuz, I., Le Sueur, E., Heiser, G. "Automatic Device Driver Synthesis with Termite."**
- Venue: SOSP 2009, pp. 73-86. DOI 10.1145/1629575.1629583 (Crossref checked).
- URL opened: https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKSH_09.abstract [verified]
- Summary: Generates drivers from formal device and OS interface specifications,
  with performance on par with hand-written drivers. One specification produced
  both Linux and FreeBSD drivers.
- Implication: synthesis needs device specifications that defunct vendors never
  published, and produces unsigned code. Not applicable.

**13. Renzelmann, M. J., Swift, M. M. "Decaf: Moving Device Drivers to a Modern Language."**
- Venue: USENIX ATC 2009.
- URL opened: https://www.usenix.org/conference/usenix-09/decaf-moving-device-drivers-modern-language (full paper: https://www.usenix.org/legacy/event/usenix09/tech/full_papers/renzelmann/renzelmann_html/index.html) [verified]
- Summary: Converted five Linux drivers (8139too, E1000, ens1371, uhci-hcd,
  psmouse) to partly user-mode Java. More than 75% of functions moved in four of
  five, within about 1% of native performance. Found 28 mishandled error codes in
  E1000.
- Implication: porting old drivers is a developer activity, not an updater
  activity. Not applicable.

**14. NDISwrapper project (SourceForge).**
- Last update 2020-05-03. Also opened: https://sourceforge.net/p/ndiswrapper/ndiswrapper/Main_Page/
- URL opened: https://sourceforge.net/projects/ndiswrapper/ [verified]
- Summary: Implements the Windows kernel and NDIS APIs inside Linux so Windows
  wireless (and some Ethernet) drivers load without binary emulation. Status Beta.
- Implication: the wrapper approach targets Linux. On Windows a wrapper would be
  kernel code of our own. Not applicable.

**15. Microsoft. "Connect USB devices" (WSL 2 with usbipd-win).**
- ms.date 2024-04-16, updated 2026-06-02.
- URL opened: https://learn.microsoft.com/en-us/windows/wsl/connect-usb [verified]
- Summary:
  - Attaches USB devices to WSL 2 through the open-source usbipd-win.
  - Needs Windows 11 build 22000+ (Windows 10 possible), the WSL kernel
    5.10.60.1+, and admin rights to bind.
  - The device is unavailable to Windows while attached.
- Implication: the only spec-compatible "driver reuse" path for old USB devices
  (Linux keeps many legacy drivers). Offer it as link-out guidance for devices
  with no signed Windows driver. Never install it: it is third-party software
  with its own driver.

**16. Microsoft. "USB Device Class Drivers Included in Windows."**
- Updated 2025-08-15.
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes [verified]
- Summary: Lists in-box class drivers (audio, CDC serial, HID, imaging, printer,
  mass storage, UASP, video, Bluetooth, RNDIS, NCM, MBIM). They install
  automatically and are updated through Windows Update. Developers should write
  a driver only when no Microsoft-provided driver meets the device's needs.
- Implication: generalize D17. A working device on a class driver is "no vendor
  driver needed". Search vendor drivers only on a problem code or a user request.

**17. Microsoft. "End of Servicing Plan for Third-Party Printer Drivers on Windows."**
- ms.date 2025-05-09.
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows [verified]
- Summary: No new printer drivers on Windows Update for Windows 11 and Server 2025+
  from 2026-01-15. Ranking prefers the IPP inbox class driver from 2026-07-01.
  Security fixes only from 2027-07-01. Existing drivers stay installable.
- Implication: for old printers the oracle will prefer the IPP class driver where
  it applies. Explain this as Windows policy. Old non-Mopria printers still need
  their existing vendor packages, which remain installable.

**18. Microsoft. "INF Manufacturer Section."**
- ms.date 2025-05-21.
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section [verified]
- Summary: Windows chooses the Models section with the highest OS version not
  above the running OS. Undecorated or older-version sections apply to later
  versions. Empty sections exclude versions. BuildNumber decorations exist from
  build 14310.
- Implication: Windows 7/8.1 INFs are evaluated as-is on Windows 10/11, so the
  oracle can rank legacy packages. Use the decorations to label a candidate
  "Legacy (built for Windows 7/8.x)".

### Theme 3. Device identification and driver matching

**19. Mareš, M., Pool, A. (maintainers). "The PCI ID Repository."**
- Daily snapshots.
- URL opened: https://pci-ids.ucw.cz/ [verified]
- Summary: Volunteer-maintained `pci.ids` mapping vendor, device, subsystem and
  class IDs to names. Edits through a web interface or a mail robot. GPL-2.0+ or
  BSD-3. Microsoft's PCI ID page links to it.
- Implication: bundle a reviewed snapshot to name devices from defunct or merged
  vendors. Display only; never use it for matching or trust.

**20. Gowdy, S. J. (site maintainer). "The USB ID Repository."**
- Daily snapshots.
- URL opened: https://usb-ids.gowdy.us/ [verified]
- Summary: Volunteer-maintained `usb.ids` (vendors, devices, classes). GPL-2.0+ or
  BSD-3. On 2026-12-08 `https://www.linux-usb.org/usb-ids.html` failed the TLS
  host-name check.
- Implication: bundle at build time; do not fetch at runtime (HTTPS-only rule).

**21. Linux Hardware Project. "hw-probe" and the Linux Hardware Database.**
- Also opened: https://linux-hardware.org/
- URL opened: https://github.com/linuxhw/hw-probe [verified]
- Summary:
  - Uploads anonymized hardware probes (salted SHA-512 prefixes for MACs and
    serials).
  - Records per-device status: works, limited, fixed, detected, failed, malfunc.
  - Suggests kernel versions or third-party drivers.
  - Database: 357,968 computers, 611,168 parts. Linux and BSD only.
- Implication: a model for crowd evidence that Windows lacks publicly. The app
  sends no telemetry (D14), so the substitute is Windows Update's offer plus local
  post-install checks.

**22. Microsoft. "Identifiers for PCI Devices."**
- ms.date 2024-05-02.
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices [verified]
- Summary: Hardware IDs from `VEN&DEV&SUBSYS&REV` to `VEN&DEV&CC`; compatible IDs
  down to `PCI\CC_ccss`. Windows 10 moved some former hardware IDs into the
  compatible-ID list.
- Implication: use this ladder for Catalog search back-off. Read ID lists from the
  device; do not assume Windows 7 ordering when estimating match type.

**23. Costin, A., Zaddach, J., Francillon, A., Balzarotti, D. "A Large-Scale Analysis of the Security of Embedded Firmwares."**
- Venue: USENIX Security 2014, pp. 95-110.
- URL opened: https://www.usenix.org/conference/usenixsecurity14/technical-sessions/presentation/costin [verified]
- Summary: Unpacked 32K firmware images (1.7M files). Found 38 new
  vulnerabilities in 693 images. Correlating shared files extended some to 123
  products and at least 140K Internet-facing devices.
- Implication: mining vendor archives at scale works, and shared components spread
  bugs across products. Correlate driver packages by file hash across vendors, so
  one blocklisted `.sys` is caught in every OEM package that bundles it.

### Theme 4. Software update security

**24. Cappos, J., Samuel, J., Baker, S., Hartman, J. H. "A Look in the Mirror: Attacks on Package Managers."**
- Venue: CCS 2008, pp. 565-574. DOI 10.1145/1455770.1455841 (Crossref checked).
- URL opened: https://ssl.engineering.nyu.edu/papers/cappos_mirror_ccs_08.pdf [verified]
- Summary: All 10 package managers studied were exploitable by a man-in-the-middle
  or a malicious mirror. False credentials won official-mirror status in all 5
  distributions tried. Replay and freeze of signed metadata let attackers serve
  old vulnerable packages. Recommends root-metadata signatures plus package
  signatures.
- Implication: per-package signatures (WHQL catalog) do not stop a source from
  replaying an old signed vulnerable driver. Keep "never older than installed",
  add the blocklist screen, and track metadata freshness.

**25. Samuel, J., Mathewson, N., Cappos, J., Dingledine, R. "Survivable Key Compromise in Software Update Systems" (TUF).**
- Venue: CCS 2010, pp. 61-72. DOI 10.1145/1866307.1866315 (Crossref checked). The
  current specification is v1.0.37, last modified 2026-10-08: https://theupdateframework.github.io/specification/latest/
- URL opened: https://ssl.engineering.nyu.edu/papers/samuel_tuf_ccs_2010.pdf [verified]
- Summary: Existing update systems had little defence against key compromise and
  weak trust revocation. Introduces TUF (roles, thresholds, delegation). The spec
  lists the attacks: arbitrary installation, endless data, extraneous
  dependencies, fast-forward, indefinite freeze, malicious mirrors,
  mix-and-match, rollback, key compromise and wrong software.
- Implication: use the TUF attack list as the security checklist when comparing
  driver tools and when reviewing this design (LIT-C2).

**26. Bellissimo, A., Burgess, J., Fu, K. "Secure Software Updates: Disappointments and New Challenges."**
- Venue: HotSec 2006.
- URL opened: https://www.usenix.org/conference/hotsec-06/secure-software-updates-disappointments-and-new-challenges [verified]
- Summary: Many deployed updaters relied on "trusted networks" and were open to
  weak man-in-the-middle attacks.
- Implication: the HTTPS-only exact-host allow-list (ARCHITECTURE 9.10) is
  necessary. Since Windows Update content travels over HTTP, trust must come from
  hashes and catalogs, as designed.

**27. Kuppusamy, T. K., Brown, A., Awwad, S., McCoy, D., Bielawski, R., Mott, C., Lauzon, S., Weimerskirch, A., Cappos, J. "Uptane: Securing Software Updates for Automobiles."**
- Venue: escar Europe 2016.
- URL opened: https://ssl.engineering.nyu.edu/papers/kuppusamy_escar_16.pdf (project site: https://uptane.org/) [verified]
- Summary: Extends TUF for systems with many updatable components. Resilient to
  repository compromise, freeze attacks and supplier compromise.
- Implication: the analogy is one PC with many devices and per-device decisions.
  Separate "what exists" (sources) from "what this PC should install" (oracle plus
  policy), and keep that decision local and auditable.

**28. Kemp, D., Czub, C., Davidov, M. "Out-of-Box Exploitation: A Security Analysis of OEM Updaters."**
- Venue: Duo Labs, 2016.
- URL opened: https://duo.com/assets/pdf/out-of-box-exploitation_oem-updaters.pdf [verified]
- Summary: Twelve vulnerabilities across Acer, ASUS, Dell, HP and Lenovo
  updaters. Every vendor's updater had at least one remote code execution as
  SYSTEM. All but Dell fetched manifests over HTTP. Almost none validated
  manifests. ASUS LiveUpdate CVE-2016-3966 had no fix offered.
- Implication: sets the baseline to beat. Requirements: TLS everywhere, signed or
  hash-pinned metadata, Authenticode checks, no silent installs.

**29. Kaspersky GReAT and AMR. "Operation ShadowHammer."**
- Venue: Securelist, 2019-03-25.
- URL opened: https://securelist.com/operation-shadowhammer/89992/ [verified]
- Summary: Trojanized ASUS Live Update builds (June-November 2018) were signed with
  ASUS certificates and hosted on ASUS servers. About 57,000 Kaspersky users
  installed one. More than 600 MAC addresses were targeted.
- Implication: a valid vendor signature does not prove an update is safe. Keep the
  WHQL catalog anchor, and log signer and hash per install for later forensics.

**30. NVD. CVE-2025-3462 and CVE-2025-3463 (ASUS DriverHub).**
- Published 2025-05-09.
- URL opened: https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-3463 (and ?cveId=CVE-2025-3462) [verified]
- Summary: DriverHub accepted crafted HTTP requests from untrusted origins. CVSS
  4.0 9.4 (CWE-295) and 8.4 (CWE-346). Limited to motherboards. Vendor advisory
  at asus.com.
- Implication: a 2025 driver updater still shipped a local HTTP control surface.
  Driver Manager must expose none (Tauri IPC only), with a CI test that asserts no
  listening sockets.

### Theme 5. Vulnerable signed drivers (BYOVD)

**31. Eclypsium (Michael, J., Shkatov, M.). "Screwed Drivers - Signed, Sealed, Delivered."**
- Published 2019-08-10, updated 2023-06-09. Companion to the DEF CON 27 talk "Get
  off the kernel if you can't drive"; repository https://github.com/eclypsium/Screwed-Drivers
- URL opened: https://eclypsium.com/research/screwed-drivers-signed-sealed-delivered/ [verified]
- Summary: More than 40 Microsoft-certified drivers from at least 20 vendors (the
  page's vendor list names 16) exposed MSRs, control and debug registers, physical
  and kernel memory, and I/O, enabling escalation from Ring 3 to Ring 0.
- Implication: WHQL certification does not mean safe. Screen every candidate and
  installed `.sys` against blocklists. Exclude OEM utility drivers.

**32. Gupta, R., Dresel, L. P., Spahn, N., Vigna, G., Kruegel, C., Kim, T. "POPKORN: Popping Windows Kernel Drivers At Scale."**
- Venue: ACSAC 2022, pp. 854-868. DOI 10.1145/3564625.3564631 (Crossref checked).
  Artifact: https://github.com/ucsb-seclab/popkorn-artifact
- URL opened: https://gts3.org/assets/papers/2022/gupta:popkorn.pdf [verified]
- Summary: Taint analysis plus targeted symbolic execution on 212 signed drivers.
  38 high-impact bugs in 27 drivers, no false positives on manual check; 31 were
  previously unknown privilege escalations; 2 CVEs. Notes that Microsoft does not
  thoroughly verify driver code before certifying it.
- Implication: automated vulnerable-driver detection is feasible offline. The
  team could run such analysis on candidate legacy packages in CI research (not
  in the app).

**33. Haruyama, T. (VMware Carbon Black TAU). "Hunting Vulnerable Kernel Drivers."**
- Published 2023-10-31.
- URL opened: https://blogs.vmware.com/security/2023/10/hunting-vulnerable-kernel-drivers.html [verified]
- Summary: About 18K samples, about 350 after de-duplication. 34 unique vulnerable
  WDM and WDF drivers (237 hashes): 7 validly signed, 15 expired, 12 revoked.
  Only two vendors fixed theirs (Phoenix CVE-2023-35841, AMD CVE-2023-20598).
- Implication: vulnerable drivers are often old (expired or revoked
  certificates), and vendors rarely fix them. The "legacy driver" label must
  trigger the blocklist and HVCI screens.

**34. Brandt, A., Loman, M. (Sophos). "Living off another land: Ransomware borrows vulnerable driver to remove security software."**
- Published 2020-02-06.
- URL opened: https://www.sophos.com/en-us/blog/living-off-another-land-ransomware-borrows-vulnerable-driver-to-remove-security-software/ [verified]
- Summary: RobbinHood used GDRV.SYS from a discontinued Gigabyte package
  (CVE-2018-19320; signature expired 2013-10-17) to disable signature enforcement
  and kill security software.
- Implication: discontinued vendor packages, exactly the legacy case, carry
  exploitable drivers. Never stage non-device utility drivers from old packages.

**35. Check Point Research. "Silent Killers: Unmasking a Large-Scale Legacy Driver Exploitation Campaign."**
- Published 2025-02-24.
- URL opened: https://research.checkpoint.com/2025/large-scale-exploitation-of-legacy-driver/ [verified]
- Summary:
  - Legacy Truesight.sys 2.0.2 loaded on Windows 11 under the pre-2015-07-29
    signing exception, and was absent from the blocklist and LOLDrivers.
  - Attackers made more than 2,500 validly signed variants by editing 8 bytes
    outside the Authenticode hash.
  - Microsoft's blocklist covered it from 2024-12-17.
  - Says the auto-updated list changes once or twice a year.
- Implication: match by Authenticode page hash and by signer-plus-version rules,
  not file hash alone. Treat pre-2015 legacy-exception drivers as high risk.

**36. NVD. CVE-2021-21551 (Dell dbutil_2_3.sys).**
- Published 2021-05-04.
- URL opened: https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2021-21551 [verified]
- Summary: Insufficient access control in Dell's dbutil_2_3.sys driver may lead
  to privilege escalation, denial of service or information disclosure; local
  authenticated access is required. CVSS 3.1 7.8 (NVD) and 8.8 (Dell). Listed in
  CISA Known Exploited Vulnerabilities.
- Implication: OEM utility drivers that are not bound to a device's hardware IDs
  must never be installed by the app. Flag them if present.

**37. MagicSword and community. "LOLDrivers (Living Off The Land Drivers)."**
- Checked 2026-12-08.
- URL opened: https://www.loldrivers.io/ [verified]
- Summary: 719 entries (594 vulnerable, 125 malicious; 2,421 samples), with HVCI
  load status. Exports: api/drivers.json and api/drivers.csv. Detections for
  Sigma, YARA, Sysmon and WDAC.
- Implication: ship a reviewed snapshot as build-time data, since it is not an
  official vendor domain. Match candidates and installed drivers against it.

**38. Microsoft. "Microsoft recommended driver block rules."**
- ms.date 2026-05-01, updated 2026-10-08.
- URL opened: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules [verified]
- Summary:
  - On by default since the Windows 11 2022 update; enforced under HVCI, Smart App
    Control or S mode.
  - Updated quarterly, plus through monthly updates.
  - The published list is more complete than the in-OS list (some blocks held
    back).
  - Blocking may break devices.
- Implication: use the full published list as the primary vulnerable-driver data.
  The in-OS list is not enough protection for drivers the app installs.

**39. Microsoft. "Driver Compatibility with Hypervisor-Protected Code Integrity (HVCI)."**
- ms.date 2023-03-23.
- URL opened: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard [verified]
- Summary: HVCI compatibility has been required since Windows 10 1607.
  Incompatibilities: executable pool, writable-and-executable sections,
  misaligned sections, IAT in an executable section. Test with Driver Verifier
  flag 0x02000000 and the HLK readiness test. Old WDK builds' RWX INIT section is
  auto-stripped on Windows 10.
- Implication: run static PE checks on legacy `.sys` files before offering them.
  Pre-1607 drivers are HVCI-unknown.

**40. Waxman, P. (Microsoft). "Expanding memory integrity protection across Windows devices."**
- Venue: Windows IT Pro Blog, 2026-08-31 (header 2026-09-01).
- URL opened: https://techcommunity.microsoft.com/blog/windows-itpro-blog/expanding-memory-integrity-protection-across-windows-devices/4551984 [verified]
- Summary: From October 2026, Windows quality updates enable memory integrity on
  eligible devices after readiness checks. Existing explicit settings and policies
  are respected.
- Implication: more PCs will refuse HVCI-incompatible legacy drivers. The app must
  check HVCI state and compatibility. This makes earlier research's "new devices
  only" statement outdated.

**41. Kim, D., Kwon, B. J., Dumitraș, T. "Certified Malware: Measuring Breaches of Trust in the Windows Code-Signing PKI."**
- Venue: CCS 2017, pp. 1435-1448. DOI 10.1145/3133956.3133958 (Crossref checked).
- URL opened: https://users.umiacs.umd.edu/~tudor/papers/CCS-2017.pdf [verified]
- Summary: Dataset of 1,053,114 signed malicious files. 72 likely compromised
  certificates. 80% of abusive certificates stay a threat for more than 5.6
  years. Copied invalid signatures fooled 34 anti-virus products.
- Implication: verify signatures fully (WinVerifyTrust plus chain plus
  revocation), never by presence. Pin signers per source. Keep the WHQL catalog
  as the anchor for INF packages.

### Theme 6. Driver updaters as potentially unwanted programs

**42. Kotzias, P., Matic, S., Rivera, R., Caballero, J. "Certified PUP: Abuse in Authenticode Code Signing."**
- Venue: CCS 2015, pp. 465-478. DOI 10.1145/2810103.2813665 (Crossref checked).
- URL opened: https://software.imdea.org/~juanca/papers/malsign_ccs15.pdf [verified]
- Summary: 356K samples (2006-2015): 88-95% of signed samples were PUP. 99.8% of
  signed PUP used CA-issued certificates. Only 15% of PUP and 17% of malware
  certificates were revoked. Timestamped signatures validate after revocation;
  proposes "hard revocation".
- Implication: a signed installer says nothing about honesty. Driver Manager's
  own distribution must stay clean: no bundling, signed per-machine MSI (D10,
  D11). Revocation handling must be fail-closed.

**43. Thomas, K., Elices Crespo, J. A., Rasti, R., Picod, J.-M., Phillips, C., Decoste, M.-A., Sharp, C., Tirelo, F., Tofigh, A., Courteau, M.-A., Ballard, L., Shield, R., Jagpal, N., Abu Rajab, M., Mavrommatis, P., Provos, N., Bursztein, E., McCoy, D. "Investigating Commercial Pay-Per-Install and the Distribution of Unwanted Software."**
- Venue: USENIX Security 2016, pp. 721-739.
- URL opened: https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/thomas [verified]
- Summary: Four large PPI networks. Cleanup and system optimizer utilities are
  among the most common buyers. Installs cost $0.10-$1.50. More than 60M download
  attempts per week. Evidence of anti-virus evasion.
- Implication: the category this app competes in is associated with PPI
  distribution. Differentiate by verifiable claims, no bundling, and published
  evaluation results.

**44. Kotzias, P., Bilge, L., Caballero, J. "Measuring PUP Prevalence and PUP Distribution through Pay-Per-Install Services."**
- Venue: USENIX Security 2016, pp. 739-756.
- URL opened: https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias [verified]
- Summary: 8B events on 3.9M hosts over 19 months; 54% had PUP. 65% of PUP
  downloads came from other PUP. 24 PPI services distributed more than a quarter
  of PUP. Advertisers included performance rogueware (Regclean Pro, Optimizer
  Pro, SpeedUpMyPC, PC Speed Maximizer).
- Implication: users and anti-virus products are primed to distrust "PC fixer"
  tools. Avoid any rogueware-like UX: scans with scary counts, paywalled fixes.

**45. Abu Rajab, M., Ballard, L., Mavrommatis, P., Provos, N., Zhao, X. "The Nocebo Effect on the Web: An Analysis of Fake Anti-Virus Distribution."**
- Venue: LEET 2010.
- URL opened: https://www.usenix.org/conference/leet-10/nocebo-effect-web-analysis-fake-anti-virus-distribution (PDF: https://www.usenix.org/legacy/event/leet10/tech/full_papers/Rajab.pdf) [verified]
- Summary: 240M pages over 13 months; more than 11,000 fake-AV domains. Fake AV was
  15% of web malware and 50% of malware delivered via ads. It used fake scans
  reporting infections.
- Implication: "scan results" UI is a known scareware vector. Present only
  verified, explained results.

**46. Microsoft. "How Microsoft identifies malware and potentially unwanted applications."**
- Updated 2026-12-05.
- URL opened: https://learn.microsoft.com/en-us/defender-xdr/criteria [verified]
- Summary: Unwanted software includes software that exaggerates device health,
  makes misleading claims about files or registry, or presents alarming claims
  and requires payment to fix them. PUA categories cover bundling and
  advertising. "Vulnerable drivers" are a vulnerable-software category.
- Implication: hard UX rules for Driver Manager. Test the UI against this list
  before release (also a Defender-classification risk).

### Theme 7. Evaluation methodology

**47. Herlocker, J. L., Konstan, J. A., Terveen, L. G., Riedl, J. T. "Evaluating Collaborative Filtering Recommender Systems."**
- Venue: ACM TOIS 22(1):5-53, 2004. DOI 10.1145/963770.963772 (Crossref checked).
- URL opened: https://grouplens.org/site-content/uploads/evaluating-TOIS-20041.pdf [verified]
- Summary: Reviews evaluation decisions: user task, analysis type and datasets,
  prediction quality, attributes beyond quality, and user-based evaluation. The
  accuracy metrics tested collapsed into three strongly correlated classes.
- Implication: define the user task ("find a driver Windows would select that
  works") before metrics, and report a few non-redundant metrics.

**48. Saito, T., Rehmsmeier, M. "The Precision-Recall Plot Is More Informative than the ROC Plot When Evaluating Binary Classifiers on Imbalanced Datasets."**
- Venue: PLOS ONE, 2015-03-04. DOI 10.1371/journal.pone.0118432.
- URL opened: https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0118432 [verified]
- Summary: On imbalanced data, ROC can mislead. Precision-recall shows the
  fraction of positive predictions that are correct.
- Implication: most devices need no update. Report precision-recall per device
  class and precision of offers, not ROC or accuracy.

**49. Imtiaz, N., Thorne, S., Williams, L. "A Comparative Study of Vulnerability Reporting by Software Composition Analysis Tools."**
- Venue: ESEM 2021.
- URL opened: https://arxiv.org/abs/2108.12078 [verified]
- Summary: Nine SCA tools on one project (OpenMRS) reported 17-332 (Maven) and
  32-239 (npm) vulnerable dependencies. Database accuracy was the key
  differentiator. Do not rely on one tool.
- Implication: comparing driver tools needs pooled candidates and manual
  adjudication; no competitor's output is ground truth. Source-database accuracy
  (which archives are searched) will dominate results.

**50. He, R., He, H., Zhang, Y., Zhou, M. "Automating Dependency Updates in Practice: An Exploratory Study on GitHub Dependabot."**
- Venue: IEEE TSE, 2023 (arXiv v3 2023-05-25).
- URL opened: https://arxiv.org/abs/2206.07230 [verified]
- Summary: Dependabot reduces technical lag, but compatibility scores were too
  scarce to reduce suspicion of updates. Projects configure it to cut noise
  (notification fatigue). 11.3% abandoned it.
- Implication: show compatibility evidence per offer (oracle verdict, Windows
  Update offered, HVCI and blocklist status), keep noise low, and make defaults
  conservative.

### Further sources opened (not in the core 50)

- Ganapathi, Ganapathi, Patterson. "Windows XP Kernel Crash Analysis." LISA 2006.
  Says OS crashes were mostly caused by poorly written driver code.
  https://www.usenix.org/conference/lisa-06/windows-xp-kernel-crash-analysis
- Swift, Annamalai, Bershad, Levy. "Recovering Device Drivers." OSDI 2004.
  https://www.usenix.org/conference/osdi-04/recovering-device-drivers
- Machiry et al. "DR. CHECKER." USENIX Security 2017: 158 zero-day bugs in drivers
  from nine production Linux kernels, at 78% precision.
  https://www.usenix.org/conference/usenixsecurity17/technical-sessions/presentation/machiry
- Microsoft MORSE and Threat Intelligence. Vulnerable and Malicious Driver
  Reporting Center blog, 2021-12-08.
  https://www.microsoft.com/security/blog/2021/12/08/improve-kernel-security-with-the-new-microsoft-vulnerable-and-malicious-driver-reporting-center/
- Poslušný (ESET). "Signed kernel drivers - Unguarded gateway to Windows' core,"
  2022-01-11. Notes that revocation rarely happens and that blocklisting is
  reactive.
  https://www.eset.com/blog/en/research/signed-kernel-drivers-unguarded-gateway-windows-core
- Malwarebytes PUP criteria (exaggerated findings used as scare tactics).
  https://www.malwarebytes.com/pup
- NVD CVE-2019-3719 (Dell SupportAssist Client before 3.2.0.90, remote code
  execution).
  https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2019-3719
- FIRMADYNE (NDSS 2016): scraper for more than 42 vendors; 23,035 images.
  https://github.com/firmadyne/firmadyne
- Microsoft. "Memory integrity enablement" (OEM): CodeIntegrity event 3087;
  auto-disable on boot-critical blocks.
  https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement
- Microsoft. "Enable memory integrity" (ms.date 2026-10-21).
  https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
- Crossref metadata only (content not opened, so no summary claims):
  - Ball, Levin, Rajamani, CACM 54(7) 2011 (10.1145/1965724.1965743)
  - Dumitraș and Narasimhan, Middleware 2009 (10.1007/978-3-642-10445-9_18)
  - Barr, Harman, McMinn, Shahbaz, Yoo, IEEE TSE 41(5) 2015 (10.1109/tse.2014.2372785)
  - Park, Kim, Shin, "SysDiver", ASIA CCS 2026 (10.1145/3779208.3785384)
- Not reachable on 2026-12-08:
  - Microsoft Security blog 2018-01-26 on coercive messaging (404);
  - Microsoft Security Advisory 2880823 page (404);
  - NVIDIA support article nvidia.custhelp.com a_id 5202, requested because it
    was expected to cover Kepler-series driver support (HTTP 403; content not
    seen, so its subject is unconfirmed);
  - the Stanford IR book site (connection refused).

## 8. Risks and unknowns

- **Search budget.** Exhausted mid-task. Independent accuracy tests of driver
  updaters, consumer-protection actions (for example FTC cases), and academic work
  on Windows driver recommendation remain unverified gaps.
- **SHA-1 legacy catalogs.** Whether Windows 7-era WHQL catalogs (often
  SHA-1-signed, possibly chaining to older Microsoft roots) pass the planned
  verification (pinned roots, WHQL EKU, revocation) is unverified. This decides
  how much legacy coverage the app can have.
- **HVCI checks.** Static PE checks catch only some HVCI incompatibilities
  (runtime allocations are missed). Whether HVCI state is readable unelevated is
  unverified.
- **Microsoft's full blocklist.** Distributed as a ZIP through an aka.ms
  redirect; the final download host is not verified for the allow-list. The
  in-OS copy lags, and its cadence is disputed (Microsoft vs Check Point).
- **LOLDrivers.** Community data, not an official vendor domain. It must be a
  reviewed build-time snapshot, and it goes stale between releases.
- **Catalog depth.** For broad IDs older entries may fall past the 1000-result
  cap; the ordering of results is unverified.
- **Driver reuse.** VM reuse and passthrough need third-party software (usbipd-win)
  or a hypervisor. Guidance only.
- **Transfer of Linux findings.** Kadav & Swift and Palix et al. are about Linux;
  transferring them to Windows drivers is an inference.
- **Eclypsium counts.** The page says at least 20 vendors but lists 16.

## 9. Claims to verify in later phases

1. A Windows 7 x64 WHQL INF package (NTamd64 or NTamd64.6.1 only) passes the
   verification pipeline and the oracle, installs with DiInstallDriverW, and loads
   on Windows 11 24H2/25H2 with HVCI on and off. Test in a VM with two or three
   such packages from the Catalog.
2. Which Microsoft roots and hash algorithms old WHQL catalogs use, and whether
   WinVerifyTrust plus the planned EKU pin accept them.
3. Static PE checks (writable-and-executable sections, alignment, IAT placement)
   predict CodeIntegrity 3087 blocks. Compare against real legacy drivers.
4. The fields in loldrivers.io/api/drivers.json (Authentihash, signer, versions)
   are enough for signer-plus-version matching.
5. The final download host behind aka.ms/VulnerableDriverBlockList, and how to
   parse the policy XML.
6. Catalog search result ordering, and whether queries above 1000 results drop the
   oldest entries.
7. Since 2026-07-01, the oracle ranks the IPP class driver above vendor printer
   INFs for a Mopria printer.
8. Whether the October 2026 memory integrity rollout skips devices with
   incompatible drivers or turns HVCI on anyway.
9. Whether Windows Update still offers Windows 7/8.1-labelled driver packages to
   Windows 11 PCs.
