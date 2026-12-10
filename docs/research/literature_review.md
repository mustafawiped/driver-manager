# literature_review: Literature review on finding, vetting and evaluating drivers for older hardware — checked 2026-12-10

This review answers the user's request of 2026-12-08: research how to find drivers for older hardware, review the literature, and compare the app with other tools. It condenses the evidence report `evidence-2026-12-08/literature_review.md` (50 core sources in 7 themes) and applies the critic's synthesis (insights I-n, contradictions C-n, gaps G-n, proposed decisions D22-D44) and the fact-check of 2026-12-10 (claims V-n). Where the fact-check corrected a claim, this file uses the corrected wording. It proposes no decision of its own: every design implication points to a proposed decision that the user has not yet approved.

## 1. Questions this review answers

- RQ1. Is finding drivers for old hardware mainly a search problem (the drivers exist in official archives) or a driver-writing problem (no driver exists)? How should the app search and rank?
- RQ2. Can research on driver reuse, driver synthesis and driver wrappers give old devices a driver? Does any of it fit the spec?
- RQ3. Are old signed drivers safe to install? What does the record of bring-your-own-vulnerable-driver (BYOVD) attacks mean for the verification pipeline?
- RQ4. What is the security and honesty record of driver updaters and OEM updaters? Which threat checklist applies to this app?
- RQ5. How should the app be compared with other tools, so that a claim of "better" can be checked by others?
- RQ6. Which parts of the evidence are weak or missing, and what would settle them?

## 2. Method

How sources were found:
- The evidence report searched seven themes: driver reliability ("newer is not always better"); legacy hardware with no current driver; device identification and matching; software update security; vulnerable signed drivers; driver updaters as potentially unwanted programs (PUP); and evaluation method. This file regroups them into the five themes in section 3.
- Searches ran on the web, on Crossref, and on conference, lab and vendor sites. Leads from opened pages were followed.

How sources were checked:
- Every one of the 50 core sources was opened on 2026-12-08. The ACM Digital Library refused automated reads (HTTP 403). For ACM papers the DOI was checked in Crossref and the content was read from an author, lab or conference copy.
- Vendor and Microsoft pages were read with their ms.date or update date, which this file repeats where it matters.
- The critic cross-checked the eight reports and listed contradictions. On 2026-12-10 a fact-check pass re-opened primary sources for 33 high- and medium-priority claims: 2 confirmed, 15 corrected, 16 unverifiable, 0 refuted. Section 3 applies the verdicts that touch this review (V-1, V-2, V-3, V-4, V-6, V-8, V-9, V-11, V-12, V-13, V-14, V-15, V-16, V-18, V-20, V-27, V-29, V-38).
- No executable, archive, catalog or CAB file was downloaded. No hardware ID of this PC was sent to any service. The one Catalog query in the evidence used a generic, well-known ID (`PCI\VEN_168C&DEV_002B`, Atheros AR9285, 2009).

What was excluded:
- Driver mirrors, forums, file-sharing sites and "driver download" aggregators, as sources of drivers or of facts about drivers.
- Sources that could not be opened. Four are listed in the evidence report as unreachable on 2026-12-08: Microsoft's 2018 blog post on coercive messaging (404), Security Advisory 2880823 (404), an NVIDIA support article (403) and the Stanford IR book site (connection refused). Four papers were seen only as Crossref metadata; this file makes no claim from them.
- Linux-only studies are used only as analogies, and each such use is marked as a transfer.

Limits:
- The shared web-search budget ran out part-way through the literature search. After that, only known URLs and links from opened pages were fetched. The gaps this left:
  - no independent accuracy test of any driver updater was found (LIT-26, G-8);
  - no consumer-protection action against a driver-updater or optimizer seller was verified (LIT-22);
  - no academic work on driver recommendation or compatibility prediction for Windows was found (LIT-8);
  - no public statistics on how many likely users have pre-2016 hardware (G-23);
  - no usability study of risk wording for old drivers (G-16).
- Many facts are single snapshots (for example Catalog result counts on 2026-12-08 and 2026-12-10). The fact-check found that the Catalog's capped result window drifts between days, so counts are examples, not constants.
- The most important legacy question is still open: no Windows 7/8-era SHA-1 WHQL package was installed end to end on Windows 10 or 11 (G-1, V-1, V-2).

Status tags follow the house rule: [verified] means a primary source was opened and supports the claim at the stated strength; [partially_verified] means part of the claim is supported or the claim is an inference from verified facts; [unverified] means no primary source settled it; [contradicted] means primary sources disagree.

## 3.1 Theme: old hardware as a search-and-rank problem

Answers RQ1. The evidence says that, for most old devices, an official signed driver still exists somewhere, or Windows already has a fitting class driver. The hard parts are finding the package, judging whether it applies, and ranking it the way Windows would.

## LIT-1 [verified]
Q: Do official archives still hold drivers for pre-2016 hardware?
A: Yes. The Catalog is the deepest official archive, and for many old devices it is the only one left. On 2026-12-08 a search for `PCI\VEN_168C&DEV_002B` (Atheros AR9285, 2009) returned 826 entries. They ran from a "Windows 7" entry last updated 4/7/2009 to Qualcomm Atheros drivers 10.0.3.456 (2017) labelled for Windows 10 servicing. Across the research team's legacy test set, 37 of 41 public legacy IDs had a Microsoft-signed path: a Windows 10+ Catalog package, an inbox driver or a class driver (I-1). At the scale of Windows Error Reporting (WER) the driver population is large and changes daily: Glerum et al. (SOSP 2009) report more than 2 million unique PnP IDs and, for 2005, 25 new and 100 revised drivers per day.
Notes: Counts are snapshots. The fact-check (V-3, corrected) found that the Catalog's 1000-row cap is not the newest 1000 rows and that its membership drifts: on 2026-12-10 the capped RTL8139 list reached 2002 but left out 16 of 35 rows dated 2009-07-22, and the last page changed 11 of 25 rows within two days. Those rows still appear in narrower quoted queries. A capped result list is therefore an incomplete, unstable sample. The 37-of-41 figure comes from the component_legacy report and the synthesis, not from the literature.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_168C%26DEV_002B ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_168C%26DEV_002B&p=33 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10EC%26DEV_8139&p=39 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10EC%26DEV_8139%20%22Windows%208.1%22 ; https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/

## LIT-2 [verified]
Q: Can a driver package built for Windows 7 or 8.1 apply on Windows 10 or 11?
A: Yes, by INF rules. Windows picks the Models section with the highest OS version that is not above the running OS. An `NTamd64` section, or a down-level one such as `NTamd64.6.1`, applies forward to Windows 10 and 11 unless the INF also has a newer section or an empty newer section that excludes later versions. BuildNumber decorations exist only from build 14310 (Windows 10 1607) and act as numeric minimums. A section without an architecture decoration (undecorated, `NT`, `NT.6.1`) is x86-only. The INF decides applicability; Catalog OS labels, the catalog's OSAttr and the INF's DriverVer date do not (I-4).
Notes: The fact-check (V-12, corrected) found three normative Learn pages that treat undecorated sections as x86 (INF Manufacturer Section, "Creating INF Files for Multiple Platforms" and InfVerif warning 2010). Only the examples on "Combining Platform Extensions" disagree; this is an inconsistency inside Learn. A local test of 29 synthetic INFs on build 26200, re-run on build 26300, matched the normative rule. Windows 10 22H2 and Windows 11 24H2 were only emulated, not tested. OSAttr is not a gate: 397 of 403 local catalogs contain 2:10.0 and the other six work (matching_identification report). DriverVer dates are not ages: in-box INFs carry 2006 dates and Intel chipset INFs carry 1968.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/creating-inf-files-for-multiple-platforms-and-operating-systems ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/combining-platform-extensions-with-operating-system-versions ; https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/inf-validation-errors-and-warnings

## LIT-3 [verified]
Q: Do old INFs match a device as strongly on Windows 10/11 as they did on Windows 7?
A: Often not. Microsoft's PCI identifiers page says that in Windows 10 some IDs that were in the Hardware IDs list now appear in the Compatible IDs list. The compatible-ID list starts with `PCI\VEN_v(4)&DEV_d(4)&REV_r(2)` and `PCI\VEN_v(4)&DEV_d(4)`. An old INF that names only `VEN&DEV` therefore ranks as a compatible-ID match (identifier score 0x2001), and a newer OEM INF that matches on `SUBSYS` outranks it even when it is older by date.
Notes: Confirmed by the fact-check (V-15). The note on the Learn page was added 2018-12-19. The same page's hardware-ID template also lists both IDs, which is an inconsistency in the page, not a contradiction between sources. No capture from Windows 10 22H2 itself was found. The page also lists PCIe-only class IDs (`PCI\CC_*&DT_*`), which a search ladder must never query.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifier-score--windows-vista-and-later-

## LIT-4 [partially_verified]
Q: Does one driver package usually serve many chips, so that an old device's driver may hide in a family package?
A: For Linux, yes. Kadav & Swift (ASPLOS 2012) studied about 5 million lines of Linux driver code. 28% of drivers support more than one chipset, and those drivers cover 83% of devices. Generic drivers reach far: usb-serial covers more than 500 chipsets, usb-storage and usb-audio more than 200 each. For Windows the same pattern is an inference: an old device's ID may sit in a sibling or family package, so searching by a ladder of less specific IDs finds more candidates, and only the INF's own ID list (judged by the oracle) proves support.
Notes: The Linux finding is verified; its transfer to Windows packages is not measured. Marketing names are not evidence of support.
Sources: https://pages.cs.wisc.edu/~swift/papers/asplos12_drivers.pdf

## LIT-5 [verified]
Q: Is the newest driver the best driver, and is an old driver a safe default?
A: Neither. Code hardens with age: Chou et al. (SOSP 2001) found that the newest quartile of Linux and OpenBSD files had up to twice the error rate of the oldest, and that driver code had error rates up to 3-7 times the rest of the kernel. By Linux 2.6 (2003-2011) the drivers directory had a lower fault rate than other directories such as arch (Palix et al., TOCS 2014), so tooling and maturity matter more than age. WER data show kernel-driver crash rates falling each year from 2004 to 2006, except anti-virus and storage (Glerum et al.). Microsoft flights new drivers to Insider rings and then runs a gradual rollout from 1% to 100% with a 30-day monitoring period, which it can pause (throttle 0%) or cancel ("expiration") on quality signals.
Notes: The Windows Update offer carries rollout evidence that a Catalog-only or vendor-site candidate lacks. Date and version alone are weak quality signals.
Sources: https://www.cs.columbia.edu/~junfeng/papers/metrics/ ; https://arxiv.org/abs/1407.4346 ; https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-flighting

## LIT-6 [partially_verified]
Q: Is Windows' own rank (the oracle, D1) enough to judge an old package?
A: It is necessary but not sufficient (I-5). In a local test the oracle returned a driver node for an INF whose amd64 Models section pointed to an install section that resolves only for x86 (case ZB). The oracle also cannot see the PE machine type, removed driver models (XDDM display drivers, NDIS 5.x miniports), memory-integrity incompatibility or blocklisting. Older signed packages can also register co-installer DLLs, which Windows 10/11 still call during installation (LIT-17).
Notes: Case ZB and the screening rules are verified locally. The import heuristics for removed driver models were corrected by the fact-check (V-11) and remain partially_verified. How common case-ZB defects are in real signed packages is unverifiable so far (V-13). InfVerif error 1261 targets this defect class.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/inf-validation-errors-and-warnings ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-ddinstall-coinstallers-section ; https://learn.microsoft.com/en-us/previous-versions/windows/drivers/install/co-installer-operation

## LIT-7 [verified]
Q: Is a vendor driver always the right answer for an old device?
A: No. Windows ships class drivers for the USB-IF classes (audio, CDC serial, HID, imaging, printer, mass storage and UASP, video, Bluetooth, RNDIS, NCM, MBIM). They install automatically and are updated through Windows Update. Microsoft tells developers to write a driver only when no Microsoft-provided driver meets the device's needs. For printers, Microsoft's end-of-servicing plan says: since Windows 10 21H2 Mopria printers work with the inbox IPP class driver; from 2026-01-15 no new third-party printer drivers are published to Windows Update for Windows 11 and Server 2025+ (with case-by-case exceptions); from 2026-07-01 ranking prefers the IPP class driver; from 2027-07-01 third-party printer driver updates are security fixes only; existing drivers stay installable.
Notes: The fact-check (V-29, corrected) narrowed the printer point. "Windows Ready Print" driver ranking is a policy for new installs of IPP-capable printers on Windows 11 24H2/25H2 with KB5095093 (builds 26100/26200.8737 and later), controlled by the ConfigureWindowsReadyPrintDriverRanking policy (default on). It also reached Windows 11 26H1 (KB5101681) and is present in 26H2. It is on by default (CSP default 1). Direct TCP/IP and non-IPP printers are unchanged, and existing installs are not switched. No source covers Windows 10 or says whether SetupAPI rank values (the oracle) reflect this policy. Separately, the fact-check found that a 2026 cumulative update (KB5074109) removed some in-box modem drivers, so in-box coverage of old devices can also shrink.
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes ; https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows ; https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-printers ; https://support.microsoft.com/en-us/servicing/os/windows-11/2026/06/june-23-2026-kb5095093-os-builds-26200-8737-and-26100-8737-preview ; https://techcommunity.microsoft.com/blog/microsoft-security-baselines/windows-11-version-26h2-security-baseline/4560382

## LIT-8 [unverified]
Q: Is there academic work on driver recommendation or compatibility prediction for Windows?
A: None was found. The search budget ran out before a full search. The closest verified work is Microsoft's operational telemetry (LIT-9) and Linux driver studies (LIT-4, LIT-5).
Notes: An absence finding, not a proven one. A targeted search of systems and software-engineering venues (SOSP, OSDI, EuroSys, ASPLOS, USENIX ATC, ICSE, FSE, ESEM) for "driver" plus "recommendation", "compatibility" or "update" would settle it.
Sources: none (no source found)

## LIT-9 [partially_verified]
Q: Is there public evidence of "this driver works on this hardware"?
A: Not for Windows. Linux has hw-probe and the Linux Hardware Database, which record a per-device status (works, limited, fixed, detected, failed, malfunc) for 357,968 computers and anonymize MACs and serials with a salted SHA-512 prefix. Microsoft's equivalent evidence drives WER, the gradual rollout of drivers (throttled per HWID and CHID cluster) and safeguard holds on feature updates, but none of it is exposed as an API. The strongest available "works here" signal is therefore that Windows Update offers the driver to this PC.
Notes: That no public Windows equivalent exists is an absence finding. The microsoft_legacy report (W7, verified) also found that a driver can be published to Windows Update with "Limit Public Disclosure", which hides it from the public Catalog lists, so a Windows Update offer can exist with no Catalog row.
Sources: https://github.com/linuxhw/hw-probe ; https://linux-hardware.org/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout ; https://learn.microsoft.com/en-us/windows/deployment/update/safeguard-holds ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update

## LIT-10 [verified]
Q: How can the app name devices from vendors that no longer exist?
A: With the community ID repositories. The PCI ID Repository and the USB ID Repository are volunteer-maintained, published as snapshots, and dual-licensed (GPL-2.0-or-later or BSD-3-Clause). Microsoft's PCI identifiers page links to the PCI ID Repository. Bundled copies name 1990s-2000s devices without sending any ID to a third party (I-20: all nine spot checks were present).
Notes: On 2026-12-08 `https://www.linux-usb.org/usb-ids.html` failed the TLS host-name check; usb-ids.gowdy.us served correctly. These databases are for display names only, never for matching or trust.
Sources: https://pci-ids.ucw.cz/ ; https://usb-ids.gowdy.us/ ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices

## 3.1 Assessment

Strength of evidence: strong for the mechanics. The INF rules, ID lists, class-driver lists and rollout process come from Microsoft documentation and were re-checked, and the Catalog depth was observed directly. Weak for coverage numbers: they are snapshots of a drifting, capped search, and the 37-of-41 figure comes from a hand-picked public ID set, not a random sample of old PCs. The transfer of Linux driver studies to Windows is an inference. No study measures how often a down-level package that applies by INF rules also loads and works on Windows 11 (G-1, G-6, G-11).

What it means for this app:
- Searching for old drivers is mostly about where and how to search the Catalog, not about new sources. Use the device's real ID lists, a ladder from specific to less specific IDs, and OS-label partitions for capped lists (D22).
- Do not exclude a candidate by its Catalog OS label before download; let the INF and the oracle decide after download, and label the candidate as built for older Windows (D22, D23).
- Run cheap package pre-screens before the oracle, because the oracle misses some defects (D26).
- Treat inbox and class drivers as a full answer, and print policy as a separate rule (D31, D41).
- Prefer a Windows Update offer over a Catalog-only copy at equal rank (D34).
- Name devices offline from bundled ID databases (D25).

## 3.2 Theme: driver reuse, synthesis and wrappers (out of scope)

Answers RQ2. Systems research has several ways to give a device a driver when no current one exists. They work in the lab. None fits this app.

## LIT-11 [verified]
Q: What does the research on driver reuse and synthesis show?
A: Four lines of work revive or regenerate drivers:
- VM reuse (LeVasseur et al., OSDI 2004): unmodified drivers run with their original OS inside a VM. Network performance stayed within 3-8% of native, at about 0.12% CPU per extra VM.
- Reverse engineering (RevNIC, Chipounov & Candea, EuroSys 2010): the hardware protocol of a closed binary driver is recovered and new driver code is generated. Four proprietary Windows NIC drivers were ported to four other operating systems with nearly identical performance.
- Synthesis (Termite, Ryzhyk et al., SOSP 2009): drivers are generated from formal device and OS interface specifications; one specification produced both Linux and FreeBSD drivers.
- Language migration (Decaf, Renzelmann & Swift, USENIX ATC 2009): more than 75% of driver functions moved to user-mode Java in four of five Linux drivers, within about 1% of native performance.
Notes: All four are peer-reviewed. None targets Windows 10/11 end users.
Sources: https://www.usenix.org/conference/osdi-04/unmodified-device-driver-reuse-and-improved-system-dependability-virtual-machines ; https://llvm.org/pubs/2010-04-EUROSYS-RevNIC.html ; https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKSH_09.abstract ; https://www.usenix.org/conference/usenix-09/decaf-moving-device-drivers-modern-language

## LIT-12 [verified]
Q: Can any of these techniques be used by a security-focused driver manager on Windows?
A: No, except as guidance. Every technique needs kernel code of our own, or produces unsigned or modified drivers, or runs the driver on another OS. All three are spec non-goals. NDISwrapper, which loads Windows network drivers inside Linux by implementing the Windows kernel and NDIS APIs, is a Beta project last updated 2020-05-03; on Windows a wrapper would be kernel code of our own. The only user-level form on Windows is passthrough to a Linux VM: WSL 2 with the open-source usbipd-win attaches a USB device to Linux. It needs a third-party installer, admin rights to bind, and the device is unavailable to Windows while attached.
Notes: That passthrough helps a given old USB device depends on Linux still having its driver; this was not tested.
Sources: https://sourceforge.net/projects/ndiswrapper/ ; https://learn.microsoft.com/en-us/windows/wsl/connect-usb

## 3.2 Assessment

Strength of evidence: strong that the techniques work in research settings (peer-reviewed, with measured performance). Strong that they conflict with the spec, because the conflict follows from what each technique needs, not from a measurement.

What it means for this app:
- Driver reuse, synthesis and wrappers stay out of scope. The app never generates, modifies or wraps a driver.
- For a device with no Microsoft-signed path, the honest answer is an explanation ("no official x64 driver exists", "vendor archive gone", "no official source") and, where it helps, a link to official guidance such as the WSL USB page (D30). The app never installs usbipd-win or any other third-party software.

## 3.3 Theme: old signed drivers and bring-your-own-vulnerable-driver attacks

Answers RQ3. The literature is clear that a valid Microsoft signature does not make an old driver safe. It also shows that Windows' own defences against vulnerable drivers are incomplete, and that 2026 platform changes make some old drivers fail to load.

## LIT-13 [verified]
Q: Are old signed drivers a real attack supply?
A: Yes. They are the main supply for bring-your-own-vulnerable-driver (BYOVD) attacks, in which an attacker with admin rights loads a legitimately signed but vulnerable driver to gain kernel access.
- Eclypsium "Screwed Drivers" (DEF CON 27, 2019; updated 2023-06-09): more than 40 Microsoft-certified drivers from at least 20 vendors exposed physical memory, MSRs, control and debug registers, and I/O space.
- POPKORN (Gupta et al., ACSAC 2022): 38 high-impact bugs in 27 of 212 signed Windows drivers, with no false positives on manual check; 31 were previously unknown. The authors note that Microsoft does not thoroughly verify driver code before certifying it.
- Carbon Black TAU (2023-10-31): 34 unique vulnerable drivers (237 hashes); 15 had expired certificates and 12 revoked ones; only two vendors shipped fixes.
- Sophos (2020-02-06): RobbinHood ransomware used GDRV.SYS from a discontinued Gigabyte package (CVE-2018-19320; signature expired 2013-10-17) to kill security software.
- Dell dbutil_2_3.sys (CVE-2021-21551) is in CISA's Known Exploited Vulnerabilities catalog.
Notes: The pattern "vulnerable drivers are mostly utility drivers, not device function drivers" is an inference [partially_verified]. A heuristic pass over the LOLDrivers JSON in the fact-check (V-27) agreed that most vulnerable entries are utility, overclocking, anti-cheat or security drivers, but found a few real device drivers or files shipped in device packages: Realtek rtsper.sys (PCIe card reader), Realsil rtsuer.sys (USB card reader), Logitech lv561av.sys (webcam), SUNIX snxpsamd.sys (serial), Realtek rtsupx/cmupx/rtstpx, Intel iqvw64e/iqvw64 (a NIC diagnostic driver in Intel NIC packages) and Rivet KfeCoDrv.sys. The coverage cost of blocking them is unmeasured. The Eclypsium page says "at least 20 vendors" but its list names 16.
Sources: https://eclypsium.com/research/screwed-drivers-signed-sealed-delivered/ ; https://gts3.org/assets/papers/2022/gupta:popkorn.pdf ; https://blogs.vmware.com/security/2023/10/hunting-vulnerable-kernel-drivers.html ; https://www.sophos.com/en-us/blog/living-off-another-land-ransomware-borrows-vulnerable-driver-to-remove-security-software/ ; https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2021-21551 ; https://www.loldrivers.io/api/drivers.json

## LIT-14 [verified]
Q: Does Windows' built-in vulnerable-driver blocklist protect users from a driver the app installs?
A: Not fully. Microsoft's page (updated 2026-10-08) says the blocklist has been on by default since the Windows 11 2022 update and is enforced under memory integrity, Smart App Control or S mode. It also says the downloadable list usually contains more drivers than the in-OS list, because some blocks are held back to avoid breaking devices, and that blocking can cause malfunction or, rarely, a blue screen. Check Point (2025-02-24) showed how attackers get around such lists: they used legacy Truesight.sys 2.0.2, which loaded under the pre-2015-07-29 signing exception and was in neither the blocklist nor LOLDrivers, and made more than 2,500 validly signed variants by editing 8 bytes that the Authenticode hash excludes. Microsoft's blocklist covered all variants from 2024-12-17. Matching on the Authenticode hash catches such variants; matching on the file hash misses them. In the LOLDrivers data, 131 Authenticode SHA-256 values each cover two or more different file hashes, up to 30.
Notes: The earlier contradiction on update cadence (C-2) is resolved by the fact-check (V-18, corrected) as a change in Microsoft's wording, not a measured disagreement. Microsoft's page said the list is updated "with each new major release of Windows, typically 1-2 times per year" in every archived capture from 2023-06-27 to 2026-05-01. Check Point's "once or twice a year" matches that wording; it is an unsourced recommendation, not a measurement. "Updated quarterly" first appears in the revision dated 2026-05-01. KB release notes announced in-OS blocklist changes several times in 2024-2025 and in April 2026, and none from May to December 2026. The downloadable list has been version 10.0.29545.0 since 2026-05-14. No licence or redistribution grant is published for the download (V-6, corrected). Whether the hash that ARCHITECTURE 11.2 step 8 computes equals the Authenticode hash used by Microsoft's rules and by LOLDrivers is not yet tested (V-14, corrected); App Control falls back to the flat file hash for files that do not conform to the Authenticode spec. LOLDrivers (719 entries: 594 vulnerable, 125 malicious; Apache-2.0) is community data, not an official vendor domain.
Sources: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules ; https://web.archive.org/web/20260501121045/https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules ; https://research.checkpoint.com/2025/large-scale-exploitation-of-legacy-driver/ ; https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/select-types-of-rules-to-create ; https://www.microsoft.com/en-us/download/details.aspx?id=108667 ; https://www.loldrivers.io/

## LIT-15 [verified]
Q: Is a valid vendor signature evidence that a package is safe or honest?
A: No. Kotzias et al. ("Certified PUP", CCS 2015) found that 88-95% of 356K signed samples (2006-2015) were potentially unwanted programs, that only 15% of PUP certificates and 17% of malware certificates were revoked, and that timestamped signatures still validate after revocation. Kim et al. ("Certified Malware", CCS 2017) found 72 likely compromised certificates and estimate that 80% of abusive certificates stay a threat for more than 5.6 years; copying a signature onto malware fooled 34 anti-virus products. Kaspersky ("Operation ShadowHammer", 2019-03-25) found trojanized ASUS Live Update builds, signed with ASUS certificates and hosted on ASUS servers, installed by about 57,000 Kaspersky users.
Notes: The WHQL catalog anchors trust in Microsoft's certification, not in the vendor's key, which is why the existing design (D8, D20) uses it.
Sources: https://software.imdea.org/~juanca/papers/malsign_ccs15.pdf ; https://users.umiacs.umd.edu/~tudor/papers/CCS-2017.pdf ; https://securelist.com/operation-shadowhammer/89992/

## LIT-16 [verified]
Q: Does memory integrity (HVCI) change whether an old driver works?
A: Yes. HVCI compatibility has been a driver requirement only since Windows 10 1607. Memory integrity blocks drivers that allocate executable pool, have sections that are both writable and executable, have sections not aligned to 0x1000, or place the import address table (IAT) in an executable section. Memory integrity that Windows turned on automatically is silently turned off when it blocks a boot-critical driver. From October 2026, Windows quality updates expand memory integrity to eligible existing Windows 11 devices, and existing explicit settings are respected. An old driver that the app installs may therefore fail to load, or may stop memory integrity from being turned on.
Notes: The fact-check corrected or bounded four details.
- Eligibility (V-9, corrected): Learn says protection "depends on device eligibility, driver compatibility, policy, rollout assignment, and restart". The exact criteria are not published. The OEM enablement page (updated 2026-06-12) still says auto-enablement applies only to clean installs; KB5127936 (2026-10-28, Windows 11 25H2/26H2) and Learn "Enable memory integrity" (updated 2026-11-17) make that outdated (C-3). Windows skips devices where users or admins turned memory integrity off and devices under enterprise policy. Enablement waits for compatibility checks, so PCs with known incompatible drivers are skipped; if a boot-critical driver later proves incompatible, auto-enabled memory integrity is silently turned off, and other incompatible drivers are blocked with a notification. KB5127936 lists a known issue with PxHlpa64.sys 3.1.16 or earlier.
- Static checks (V-8, unverifiable): the three image checks match Microsoft's documented categories, but no source measures how well they predict real load blocks, and Microsoft says static tools cannot detect all violations. A failure means "known image-level incompatibility", not "will not load".
- Reading the state (V-20, unverifiable): Learn shows Win32_DeviceGuard queried from an elevated session. No Microsoft statement covers unelevated reads. Learn's security edition table lists memory integrity, VBS and the vulnerable-driver blocklist for Pro, Enterprise, Pro Education and Education and has no Home column, so behaviour on Home editions is undocumented. The state must be read as running, not running or unknown.
- Event IDs (V-16, corrected; C-15): the OEM page says memory-integrity compatibility events "generally" have ID 3087; the App Control event list names 3111 (did not meet the HVCI policy) and 3074 (page-hash failure) but not 3087. Only 3076/3077 are documented to name the driver file.
Sources: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard ; https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement ; https://techcommunity.microsoft.com/blog/windows-itpro-blog/expanding-memory-integrity-protection-across-windows-devices/4551984 ; https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity ; https://support.microsoft.com/en-us/servicing/os/windows-11/2026/10/kb5127936-windows-11-25h2-26h2-update ; https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations

## LIT-17 [verified]
Q: Can installing an old signed INF package run vendor code, even when the app installs only the INF?
A: Yes. Older signed packages can register co-installer DLLs and class installers. Windows 10/11 still call them during installation, and they run in a privileged account (V-38, confirmed). Learn says the device-installation host runs as LocalSystem. Synaptics' advisory for CVE-2025-11772 (2025-12-01) says a fingerprint driver's co-installer ran a utility with elevated privileges. Reversec (2025-12-15) reports that previously signed drivers that use co-installers still exist on modern Windows and can be triggered by connecting the right USB device. The Plug and Pwn research (DEF CON 34, August 2026) reports code running as SYSTEM on a fully updated Windows 11 this way. Learn's co-installer pages (previous-versions) (updated 2025-06-20) say the feature is not supported and that such packages will no longer receive a Microsoft signature, but older signed packages remain.
Notes: Local SetupAPI logs on Windows 11 26H2 show co-installer calls inside installs run by the Plug and Play service, which runs as LocalSystem. This code runs outside the elevated helper's process, so the helper's job object and timeout cannot contain it. Class co-installers persist and run for every later install in that class. Finish-install actions run later in an administrator's session. A kernel-driver blocklist does not cover vulnerable co-installers. Third-party class installers were not observed directly.
Sources: https://www.synaptics.com/sites/default/files/2025-12/fingerprint-driver-co-installer-security-brief-2025-12-01.pdf ; https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-11772 ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/debugging-device-installations--windows-vista-and-later- ; https://learn.microsoft.com/en-us/previous-versions/windows/drivers/install/co-installer-operation ; https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/removing-coinstallers ; https://reversec.com/labs/posts/2025/12/local-privilege-escalation-via-vulnerable-usb-co-installers ; https://plugandpwn.com/

## LIT-18 [verified]
Q: Does the reliability literature support rollback and a check after install?
A: Yes. Drivers fail in the field in ways that show up only at scale. In one WER investigation, 96% of the computers reporting a crash ran one third-party device driver (Glerum et al.). Ball et al. (EuroSys 2006) report that drivers caused 85% of Windows XP crashes. Nooks (SOSP 2003) and shadow drivers exist because drivers were the principal failing component. Dingo (EuroSys 2009) found that 39% of studied Linux driver defects came from poorly defined device-OS protocols and concurrency, which appear only on specific hardware. Microsoft itself pauses driver rollouts and holds feature updates on known driver issues.
Notes: The app cannot add kernel isolation (a non-goal), so the remaining defences are verification before install, a check after install, and rollback.
Sources: https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/ ; https://www.microsoft.com/en-us/research/publication/thorough-static-analysis-of-device-drivers/ ; https://nooks.cs.washington.edu ; https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKH_09.abstract ; https://learn.microsoft.com/en-us/windows/deployment/update/safeguard-holds

## 3.3 Assessment

Strength of evidence: strong. The BYOVD record rests on a peer-reviewed study (POPKORN), several independent industry reports, CVE records and a CISA catalog entry, and they agree. The memory-integrity rules and the co-installer behaviour come from Microsoft documentation and were re-checked on 2026-12-10. Weak points: how well static HVCI checks predict load blocks (V-8), whether the app's hash equals the Authenticode hash used by the lists (V-14), how many legitimate old device drivers a hard block would hit (V-27), and the exact eligibility for the October 2026 memory-integrity expansion (V-9, G-20).

What it means for this app:
- WHQL stays the trust anchor, but it is not proof of safety. Add a vulnerable-driver screen on every kernel binary of a candidate, matched on Authenticode and flat hashes, and run it again in the helper on its staged copy (D27).
- Add a memory-integrity screen with three-state reading and static image checks, worded as "known incompatibility", not as a prediction (D28).
- Detect co-installers, class installers and AddSoftware directives in old packages and treat them as vendor code that needs consent (D26).
- Warn about risks in drivers already installed, without removing anything (D29).
- Check health after install and after the next restart, and keep rollback central (D42).
- Old Windows 7/8-era WHQL catalogs may fail current revocation checks; this is a lab gate, not an assumption (D32).

## 3.4 Theme: the security record of updaters and the potentially-unwanted-program economy

Answers RQ4. Updaters run with high privilege and fetch code from the network, so they are attractive targets. Driver updaters also sit in a market with a long record of exaggerated claims. Both records set a low bar, and both give concrete rules for what this app must not do.

## LIT-19 [verified]
Q: What is the security record of software updaters, and of driver and OEM updaters in particular?
A: Poor. Bellissimo et al. (HotSec 2006) found many deployed updaters open to weak man-in-the-middle attacks. Cappos et al. (CCS 2008) found all 10 package managers they studied exploitable by a man-in-the-middle or a malicious mirror; false credentials won official-mirror status in all 5 distributions tried; and replay or freeze of signed metadata let attackers serve old vulnerable packages. Duo Labs (2016) reported twelve vulnerabilities in the preinstalled updaters of Acer, ASUS, Dell, HP and Lenovo: every vendor's updater had at least one remote code execution as SYSTEM, all except Dell fetched manifests over HTTP, and almost none validated manifest integrity. Later cases repeat the pattern. ASUS DriverHub CVE-2025-3462 and CVE-2025-3463 (published 2025-05-09; CVSS 4.0 8.4 and 9.4) let crafted HTTP requests from untrusted origins drive a local service. Dell SupportAssist CVE-2019-3719 allowed remote code execution from the same network segment.
Notes: The critic grouped the updater CVEs across all reports into six recurring classes: spoofable transport, trusting any vendor-signed file, local web servers and listeners, privileged work on user-writable paths, DLL search-order hijacking, and vulnerable vendor kernel drivers (I-16). The competitor reports add CVE-2025-59374 (ShadowHammer, in CISA KEV), ASUS DriverHub CVE-2026-1880, IObit CVE-2022-24140 (update configuration over HTTP) and AMD CVE-2026-40677 (insecure HTTP in optional tools); see evidence-2026-12-08/competitors_oss_vendor.md and competitors_commercial.md. The Duo study was contested between two reports (C-14); this file accepts it because the literature report names the exact PDF it read.
Sources: https://www.usenix.org/conference/hotsec-06/secure-software-updates-disappointments-and-new-challenges ; https://ssl.engineering.nyu.edu/papers/cappos_mirror_ccs_08.pdf ; https://duo.com/assets/pdf/out-of-box-exploitation_oem-updaters.pdf ; https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-3463 ; https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-3462 ; https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2019-3719

## LIT-20 [partially_verified]
Q: Is there a ready-made threat checklist for an update system, and does the current design meet it?
A: Yes, The Update Framework (TUF). Its specification (v1.0.37, last modified 2026-10-08) lists the attacks an update system must resist: arbitrary installation, endless data, extraneous dependencies, fast-forward, indefinite freeze, malicious mirrors, mix-and-match, rollback, key compromise and wrong software. Uptane (escar Europe 2016) adapts TUF to systems with many components updated from one decision point, which resembles one PC with many devices. Mapped to the current design: endless data is covered by size caps; wrong and arbitrary software by the WHQL catalog and membership checks; rollback of an installed driver by D1. Indefinite freeze and mix-and-match of source metadata are not covered, because some sources publish unsigned metadata (Lenovo XML, HP CVA) and the Catalog is HTML. Compromise of a vendor's signing key is covered only through the WHQL anchor.
Notes: The TUF attack list is verified. The mapping to this design is the literature report's analysis, so it is partially_verified.
Sources: https://theupdateframework.github.io/specification/latest/ ; https://ssl.engineering.nyu.edu/papers/samuel_tuf_ccs_2010.pdf ; https://ssl.engineering.nyu.edu/papers/kuppusamy_escar_16.pdf

## LIT-21 [partially_verified]
Q: Do driver updaters belong to the potentially-unwanted-program economy, and what rules define honest behaviour?
A: The category does. Thomas et al. (USENIX Security 2016) found that cleanup and "system optimizer" utilities are among the most common buyers of pay-per-install (PPI) distribution, at $0.10-$1.50 per install, with more than 60 million download attempts per week. Kotzias et al. (USENIX Security 2016) found PUP on 54% of 3.9 million hosts; top advertisers included performance rogueware (Regclean Pro, Optimizer Pro, SpeedUpMyPC). Abu Rajab et al. (LEET 2010) found that fake anti-virus, which used fake scans reporting infections, was 15% of the web malware Google detected. Microsoft's criteria (updated 2026-12-05) class as unwanted software anything that exaggerates device health, makes misleading claims about files or registry entries, or presents alarming claims and requires payment to fix them. Microsoft Defender has a PUA detection named `PUA:Win32/DriverPack` (published 2016-11-02).
Notes: Each study and Microsoft's criteria are verified. The PPI and PUP studies do not name driver updaters as a category; they name optimizers and cleaners. Placing driver updaters in this economy is therefore partially_verified, which sets the status of this item. The competitor report also records a Defender detection `PUA:Win32/DriverUpdate` (2023, product not named) and IObit among the top PPI advertisers in Kotzias 2016.
Sources: https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/thomas ; https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias ; https://www.usenix.org/conference/leet-10/nocebo-effect-web-analysis-fake-anti-virus-distribution ; https://learn.microsoft.com/en-us/defender-xdr/criteria ; https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA:Win32/DriverPack&ThreatID=234392

## LIT-22 [unverified]
Q: Have consumer-protection authorities acted against driver-updater or optimizer sellers?
A: Not established. The search budget ran out. The one FTC case URL tried returned HTTP 404 on 2026-12-08, so no FTC action is cited.
Notes: A search of the FTC's case database and of EU and UK consumer authorities' decisions, by product name, would settle it. It does not change the design: Microsoft's criteria (LIT-21) already define the rules.
Sources: none (no source found)

## 3.4 Assessment

Strength of evidence: strong for the security record (peer-reviewed studies, CVE records, a CISA catalog entry, and an industry study whose PDF was read). Strong for the PUP economy in general (three peer-reviewed measurement studies) and for Microsoft's criteria. Weaker for driver updaters specifically: the measurement studies name optimizers, not driver updaters, and no consumer-protection action was verified.

What it means for this app:
- Expose no local web server, listening socket, URI scheme or browser-to-app channel; use Tauri IPC only, and prove it with a CI test that asserts no listener (D40).
- Keep HTTPS with the exact-host allow-list. Rewrite an official http:// link to https:// on the same allow-listed host only if that request succeeds with a valid certificate (D36).
- Track metadata freshness per source and sign the app's own data bundle, to cover the TUF freeze and mix-and-match attacks (D39).
- Follow Microsoft's unwanted-software criteria as hard UX rules: count only oracle-confirmed offers, no alarm styling for old but working drivers, no security claims unless a blocklist matched, no bundling or upsell, and a false-alarm budget (D40).

## 3.5 Theme: how to evaluate driver tools

Answers RQ5. The user asked to compare the app with other tools. The literature on evaluation says what a fair comparison needs. The review also found that nobody has published such a comparison for driver tools.

## LIT-23 [verified]
Q: Which metrics fit a tool whose correct answer is usually "no update needed"?
A: Precision first, with precision-recall analysis instead of ROC or plain accuracy. Saito & Rehmsmeier (PLOS ONE, 2015) show that on imbalanced data the precision-recall plot is more informative than the ROC plot, because it shows what fraction of positive predictions are correct. Most devices on a maintained PC need no driver update, so "update available" is the rare positive class.
Notes: The benchmark report turns this into proposals: Wilson intervals for proportions, exact bounds when no event is observed, and McNemar's paired test for tool-to-tool comparisons on the same cases (I-18). It estimates that about 200 offers are needed to show a Wilson 95% lower bound of at least 0.95 when observed precision is 0.98. Recomputed, 196/200 gives a lower bound of 0.9497, just short of 0.95, so about 250 offers are needed (245/250 gives 0.954; benchmark_plan.md 5.2). These are design targets, not findings.
Sources: https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0118432

## LIT-24 [verified]
Q: Can one tool's output serve as ground truth for another?
A: No. Imtiaz et al. (ESEM 2021) ran nine software-composition-analysis tools on one project. They reported between 17 and 332 vulnerable Maven dependencies (and 32-239 for npm), and the accuracy of each tool's database was the main differentiator. Herlocker et al. (TOIS 2004) advise defining the user task before choosing metrics, and found that many accuracy metrics fall into a few strongly correlated groups, so a few non-redundant metrics are enough. For driver tools this supports pooling every candidate any tool proposes, judging each against an independent reference, and adjudicating disagreements by hand.
Notes: Both studies are from neighbouring fields (dependency scanning, recommender systems). Their transfer to driver tools is an inference.
Sources: https://arxiv.org/abs/2108.12078 ; https://grouplens.org/site-content/uploads/evaluating-TOIS-20041.pdf

## LIT-25 [verified]
Q: What does research on automated update tools say about noise and trust?
A: He et al. (IEEE TSE 2023) studied GitHub Dependabot. It reduced technical lag, but its compatibility scores were too scarce to reduce developers' suspicion of updates. Projects tuned it to cut noise (notification fatigue), and 11.3% abandoned it.
Notes: Transfer to end-user driver updates is an inference. It supports showing compatibility evidence per offer and keeping false alarms low.
Sources: https://arxiv.org/abs/2206.07230

## LIT-26 [unverified]
Q: Has anyone independently measured the accuracy or harm of driver updaters?
A: No such test was found. Of the magazine comparisons the benchmark report opened, PCWorld 2011, Computerworld 2013 and heise 2024 count how many "outdated drivers" each tool reports, on one to three machines, which measures recall without a correctness reference; heise 2021 describes no test method. One data point shows why that matters: in heise's 2024 test of Norton Driver Updater, five drivers were checked by hand; after two were installed, the tool reported the PC as up to date and kept doing so on re-scans, and it missed Intel and NVIDIA GPU drivers despite a claimed 50M+ driver database (I-14).
Notes: The absence is unproven because the search budget ran out (G-8). A search of independent test labs (AV-TEST, AV-Comparatives, SE Labs) and of academic venues for driver-updater evaluations would settle it. The heise 2024 article is a single-machine hand check, not a measurement of precision.
Sources: https://www.heise.de/download/specials/Norton-Driver-Updater-im-Test-9660125 ; https://www.heise.de/download/specials/Treiber-Updater-im-Vergleich-Lohnen-sich-die-Update-Helfer-6026639 ; https://www.pcworld.com/article/472628/driver_update_utilities.html ; https://www.computerworld.com/article/1596055/6-software-and-driver-update-utilities-compared.html

## LIT-27 [partially_verified]
Q: What independent reference can judge whether a tool's offer is correct?
A: Windows' own ranking (the oracle). In a disposable VM, candidates can be staged with `pnputil /add-driver <inf>` without `/install`, and Windows' match list and ranks read with `pnputil /enum-devices /instanceid <id> /drivers` (I-18). The PnPUtil page says to run it from an elevated prompt; it also ran unelevated on build 26200, which is undocumented. A pooled candidate is then "correct" when Windows ranks it better than the installed driver, it installs, and the device works afterwards.
Notes: The pnputil method is verified; the targets and harm gates built on it are proposals. The fact-check found that `/enum-devices` needs Windows 10 1903 and `/drivers` needs Windows 10 2004, so older hosts need SetupAPI or CfgMgr32 instead. Windows Ready Print ranking for new printer installs may not show in the oracle (LIT-7).
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-ranks-driver-packages

## 3.5 Assessment

Strength of evidence: the method sources are peer-reviewed and well established, but they come from neighbouring fields, so their transfer to driver tools is reasoned, not measured. The gap is large: no independent accuracy or harm measurement of any driver tool exists in what the review found. That gap is the opportunity. Competitors gain legacy coverage with methods the spec forbids (self-hosted mirrors, user-harvested packages, forced installs, vendor-only signatures), and none of them publishes precision or harm figures (I-14).

What it means for this app:
- Build a benchmark harness with a published, stratified corpus, pooled candidates, Windows' ranking as the reference, functional checks after install, precision-first metrics with intervals, and zero-harm gates (D43).
- Always include a "Windows alone" arm (inbox drivers, automatic Windows Update, optional Windows Update), because beating Windows' own result is the real bar (D43, D34).
- Report results per device class, per driver age and per host OS (D43, D44).
- Measure false alarms and consistency across repeated scans, including after partial installs (the heise 2024 lesson) (D40, D43).
- Treat scan time as a metric with budgets and streaming results, not as a marketing claim (D37).

## 4. Annotated bibliography

The 50 core sources keep the numbers of the evidence report, so its full summaries can be looked up there. Further sources used in this file follow as A1-A9. Type is one of: peer-reviewed; vendor documentation; industry report; standard. Community data sets and projects are listed as "industry report (community)", and CVE records as "industry report (CVE record)". Status is the status of what this file uses the source for. "Supports" names the LIT items that rest on the source.

| # | Source | Year | Type | What it supports | Status |
| --- | --- | --- | --- | --- | --- |
| 1 | Chou et al., "An Empirical Study of Operating Systems Errors", SOSP. https://www.cs.columbia.edu/~junfeng/papers/metrics/ | 2001 | peer-reviewed | Code hardens with age; drivers had the highest error rates (LIT-5) | verified |
| 2 | Glerum et al., "Debugging in the (Very) Large", SOSP. https://www.microsoft.com/en-us/research/publication/debugging-in-the-very-large-ten-years-of-implementation-and-experience/ | 2009 | peer-reviewed | Scale and churn of drivers; one driver behind 96% of a crash cluster; crash rates fall after release (LIT-1, LIT-5, LIT-18) | verified |
| 3 | Ball et al., "Thorough Static Analysis of Device Drivers", EuroSys. https://www.microsoft.com/en-us/research/publication/thorough-static-analysis-of-device-drivers/ | 2006 | peer-reviewed | Drivers caused 85% of Windows XP crashes (LIT-18) | verified |
| 4 | Swift et al., "Improving the Reliability of Commodity Operating Systems" (Nooks), SOSP. https://nooks.cs.washington.edu | 2003 | peer-reviewed | Drivers as the principal failing component; isolation needs kernel code (LIT-18) | verified |
| 5 | Ryzhyk et al., "Dingo: Taming Device Drivers", EuroSys. https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKH_09.abstract | 2009 | peer-reviewed | 39% of studied driver defects were protocol and concurrency faults (LIT-18) | verified |
| 6 | Kadav & Swift, "Understanding Modern Device Drivers", ASPLOS. https://pages.cs.wisc.edu/~swift/papers/asplos12_drivers.pdf | 2012 | peer-reviewed | One driver serves many chipsets (LIT-4); Linux only | verified (transfer to Windows partially_verified) |
| 7 | Palix et al., "Faults in Linux 2.6", ACM TOCS. https://arxiv.org/abs/1407.4346 | 2014 | peer-reviewed | Driver fault rates fell below other directories (LIT-5) | verified |
| 8 | Microsoft, "Gradual rollout" (and "Driver flighting"). https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout | 2025 (updated) | vendor documentation | 30-day monitored rollout, pause and cancel (LIT-5, LIT-9) | verified |
| 9 | Microsoft, "Safeguard holds for Windows". https://learn.microsoft.com/en-us/windows/deployment/update/safeguard-holds | 2025 (updated) | vendor documentation | Telemetry-based holds; not exposed as an API (LIT-9, LIT-18) | verified |
| 10 | LeVasseur et al., "Unmodified Device Driver Reuse ... via Virtual Machines", OSDI. https://www.usenix.org/conference/osdi-04/unmodified-device-driver-reuse-and-improved-system-dependability-virtual-machines | 2004 | peer-reviewed | VM driver reuse works (LIT-11) | verified |
| 11 | Chipounov & Candea, "Reverse Engineering of Binary Device Drivers with RevNIC", EuroSys. https://llvm.org/pubs/2010-04-EUROSYS-RevNIC.html | 2010 | peer-reviewed | Closed Windows NIC drivers regenerated for other OSes (LIT-11) | verified |
| 12 | Ryzhyk et al., "Automatic Device Driver Synthesis with Termite", SOSP. https://trustworthy.systems/publications/nictaabstracts/Ryzhyk_CKSH_09.abstract | 2009 | peer-reviewed | Driver synthesis from specifications (LIT-11) | verified |
| 13 | Renzelmann & Swift, "Decaf", USENIX ATC. https://www.usenix.org/conference/usenix-09/decaf-moving-device-drivers-modern-language | 2009 | peer-reviewed | Drivers moved to user-mode Java (LIT-11) | verified |
| 14 | NDISwrapper project. https://sourceforge.net/projects/ndiswrapper/ | 2020 (last update) | industry report (community) | Wrapper approach targets Linux; Beta (LIT-12) | verified |
| 15 | Microsoft, "Connect USB devices" (WSL 2, usbipd-win). https://learn.microsoft.com/en-us/windows/wsl/connect-usb | 2026 (updated) | vendor documentation | The only user-level passthrough path; needs third-party software (LIT-12) | verified |
| 16 | Microsoft, "USB Device Class Drivers Included in Windows". https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes | 2025 (updated) | vendor documentation | In-box class drivers as an answer for old devices (LIT-7) | verified |
| 17 | Microsoft, "End of Servicing Plan for Third-Party Printer Drivers on Windows". https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows | 2025 | vendor documentation | Printer driver timeline; IPP class driver preferred (LIT-7) | verified (ranking scope corrected by V-29) |
| 18 | Microsoft, "INF Manufacturer Section". https://learn.microsoft.com/en-us/windows-hardware/drivers/install/inf-manufacturer-section | 2025 | vendor documentation | Down-level Models sections apply forward; undecorated sections are x86 (LIT-2) | verified |
| 19 | Mareš & Pool (maintainers), The PCI ID Repository. https://pci-ids.ucw.cz/ | 2026 (snapshot) | industry report (community) | Offline device naming (LIT-10) | verified |
| 20 | Gowdy (site maintainer), The USB ID Repository. https://usb-ids.gowdy.us/ | 2026 (snapshot) | industry report (community) | Offline device naming (LIT-10) | verified |
| 21 | Linux Hardware Project, hw-probe and the Linux Hardware Database. https://github.com/linuxhw/hw-probe | 2026 (checked) | industry report (community) | Crowd "works here" evidence exists for Linux only (LIT-9) | verified (Windows absence partially_verified) |
| 22 | Microsoft, "Identifiers for PCI Devices". https://learn.microsoft.com/en-us/windows-hardware/drivers/install/identifiers-for-pci-devices | 2024 | vendor documentation | ID ladder; Windows 10 moved IDs to the compatible list (LIT-3) | verified (V-15 confirmed) |
| 23 | Costin et al., "A Large-Scale Analysis of the Security of Embedded Firmwares", USENIX Security. https://www.usenix.org/conference/usenixsecurity14/technical-sessions/presentation/costin | 2014 | peer-reviewed | Shared components spread bugs across products; by analogy, one blocklisted file should be caught in every package that bundles it (section 5, D27) | verified (transfer partially_verified) |
| 24 | Cappos et al., "A Look in the Mirror: Attacks on Package Managers", CCS. https://ssl.engineering.nyu.edu/papers/cappos_mirror_ccs_08.pdf | 2008 | peer-reviewed | Mirror, replay and freeze attacks (LIT-19) | verified |
| 25 | Samuel et al., "Survivable Key Compromise in Software Update Systems" (TUF), CCS; spec v1.0.37. https://ssl.engineering.nyu.edu/papers/samuel_tuf_ccs_2010.pdf ; https://theupdateframework.github.io/specification/latest/ | 2010 (spec 2026) | peer-reviewed; standard | Update-system threat checklist (LIT-20) | verified |
| 26 | Bellissimo et al., "Secure Software Updates: Disappointments and New Challenges", HotSec. https://www.usenix.org/conference/hotsec-06/secure-software-updates-disappointments-and-new-challenges | 2006 | peer-reviewed | Updaters open to man-in-the-middle attacks (LIT-19) | verified |
| 27 | Kuppusamy et al., "Uptane", escar Europe. https://ssl.engineering.nyu.edu/papers/kuppusamy_escar_16.pdf | 2016 | peer-reviewed | TUF for many-component systems (LIT-20) | verified |
| 28 | Kemp et al. (Duo Labs), "Out-of-Box Exploitation: A Security Analysis of OEM Updaters". https://duo.com/assets/pdf/out-of-box-exploitation_oem-updaters.pdf | 2016 | industry report | OEM updaters had RCE as SYSTEM; HTTP manifests (LIT-19) | verified (contested between reports, C-14; accepted) |
| 29 | Kaspersky GReAT and AMR, "Operation ShadowHammer". https://securelist.com/operation-shadowhammer/89992/ | 2019 | industry report | Validly signed trojanized vendor updates (LIT-15) | verified |
| 30 | NVD, CVE-2025-3462 and CVE-2025-3463 (ASUS DriverHub). https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-3463 | 2025 | industry report (CVE record) | Local HTTP control surface in a 2025 driver updater (LIT-19) | verified |
| 31 | Eclypsium, "Screwed Drivers - Signed, Sealed, Delivered". https://eclypsium.com/research/screwed-drivers-signed-sealed-delivered/ | 2019 (updated 2023) | industry report | Microsoft-certified drivers with dangerous primitives (LIT-13) | verified (vendor count: 20 stated, 16 listed) |
| 32 | Gupta et al., "POPKORN: Popping Windows Kernel Drivers At Scale", ACSAC. https://gts3.org/assets/papers/2022/gupta:popkorn.pdf | 2022 | peer-reviewed | 38 bugs in 27 of 212 signed drivers (LIT-13) | verified |
| 33 | Haruyama (Carbon Black TAU), "Hunting Vulnerable Kernel Drivers". https://blogs.vmware.com/security/2023/10/hunting-vulnerable-kernel-drivers.html | 2023 | industry report | Vulnerable drivers often old, expired or revoked, rarely fixed (LIT-13) | verified |
| 34 | Brandt & Loman (Sophos), "Living off another land". https://www.sophos.com/en-us/blog/living-off-another-land-ransomware-borrows-vulnerable-driver-to-remove-security-software/ | 2020 | industry report | Ransomware used a driver from a discontinued vendor package (LIT-13) | verified |
| 35 | Check Point Research, "Silent Killers: Unmasking a Large-Scale Legacy Driver Exploitation Campaign". https://research.checkpoint.com/2025/large-scale-exploitation-of-legacy-driver/ | 2025 | industry report | Legacy signing exception; 2,500+ hash variants; blocklist lag (LIT-14) | verified |
| 36 | NVD, CVE-2021-21551 (Dell dbutil_2_3.sys). https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2021-21551 | 2021 | industry report (CVE record) | OEM utility driver in CISA KEV (LIT-13) | verified |
| 37 | MagicSword and community, LOLDrivers. https://www.loldrivers.io/ | 2026 (checked) | industry report (community) | Vulnerable and malicious driver list with Authenticode hashes (LIT-13, LIT-14) | verified (coverage cost on device drivers unverifiable, V-27) |
| 38 | Microsoft, "Microsoft recommended driver block rules". https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules | 2026 (updated) | vendor documentation | In-OS list is less complete than the download; cadence wording changed in 2026 (LIT-14) | verified (cadence corrected by V-18; terms unclear, V-6) |
| 39 | Microsoft, "Driver Compatibility with Hypervisor-Protected Code Integrity (HVCI)". https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard | 2023 | vendor documentation | HVCI incompatibility categories; silent turn-off (LIT-16) | verified (predictive value unverifiable, V-8) |
| 40 | Waxman (Microsoft), "Expanding memory integrity protection across Windows devices". https://techcommunity.microsoft.com/blog/windows-itpro-blog/expanding-memory-integrity-protection-across-windows-devices/4551984 | 2026 | vendor documentation | Memory integrity expands to existing devices from October 2026 (LIT-16) | verified (eligibility corrected by V-9) |
| 41 | Kim et al., "Certified Malware", CCS. https://users.umiacs.umd.edu/~tudor/papers/CCS-2017.pdf | 2017 | peer-reviewed | Compromised certificates; long-lived abuse (LIT-15) | verified |
| 42 | Kotzias et al., "Certified PUP: Abuse in Authenticode Code Signing", CCS. https://software.imdea.org/~juanca/papers/malsign_ccs15.pdf | 2015 | peer-reviewed | Most signed samples were PUP; little revocation (LIT-15) | verified |
| 43 | Thomas et al., "Investigating Commercial Pay-Per-Install ...", USENIX Security. https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/thomas | 2016 | peer-reviewed | Optimizers among top PPI buyers (LIT-21) | verified (driver updaters not named) |
| 44 | Kotzias et al., "Measuring PUP Prevalence and PUP Distribution through Pay-Per-Install Services", USENIX Security. https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias | 2016 | peer-reviewed | PUP on 54% of hosts; performance rogueware (LIT-21) | verified |
| 45 | Abu Rajab et al., "The Nocebo Effect on the Web", LEET. https://www.usenix.org/conference/leet-10/nocebo-effect-web-analysis-fake-anti-virus-distribution | 2010 | peer-reviewed | Fake scans as a scareware vector (LIT-21) | verified |
| 46 | Microsoft, "How Microsoft identifies malware and potentially unwanted applications". https://learn.microsoft.com/en-us/defender-xdr/criteria | 2026 (updated) | vendor documentation | Exaggerated device-health claims are unwanted software (LIT-21) | verified |
| 47 | Herlocker et al., "Evaluating Collaborative Filtering Recommender Systems", ACM TOIS. https://grouplens.org/site-content/uploads/evaluating-TOIS-20041.pdf | 2004 | peer-reviewed | Define the user task first; few non-redundant metrics (LIT-24) | verified |
| 48 | Saito & Rehmsmeier, "The Precision-Recall Plot Is More Informative than the ROC Plot ...", PLOS ONE. https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0118432 | 2015 | peer-reviewed | Precision-recall for rare positives (LIT-23) | verified |
| 49 | Imtiaz et al., "A Comparative Study of Vulnerability Reporting by Software Composition Analysis Tools", ESEM. https://arxiv.org/abs/2108.12078 | 2021 | peer-reviewed | Tools disagree by an order of magnitude; pool and adjudicate (LIT-24) | verified (transfer partially_verified) |
| 50 | He et al., "Automating Dependency Updates in Practice: An Exploratory Study on GitHub Dependabot", IEEE TSE. https://arxiv.org/abs/2206.07230 | 2023 | peer-reviewed | Noise and scarce compatibility evidence reduce trust (LIT-25) | verified (transfer partially_verified) |
| A1 | Microsoft, "Enable memory integrity". https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity | 2026 (updated) | vendor documentation | Expansion to existing devices; elevated query example (LIT-16) | verified |
| A2 | Microsoft, "Memory integrity enablement" (OEM). https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement | 2026 (updated) | vendor documentation | Event 3087 "generally"; outdated on clean installs only (LIT-16) | verified (partly outdated, C-3) |
| A3 | Microsoft, "Understanding App Control event IDs". https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations | 2026 (updated) | vendor documentation | Events 3111, 3074, 3076, 3077 (LIT-16) | verified |
| A4 | Synaptics, fingerprint driver co-installer security brief (CVE-2025-11772). https://www.synaptics.com/sites/default/files/2025-12/fingerprint-driver-co-installer-security-brief-2025-12-01.pdf | 2025 | vendor documentation | Co-installer ran a utility with elevated privileges (LIT-17) | verified |
| A5 | Reversec, "Local privilege escalation via vulnerable USB co-installers". https://reversec.com/labs/posts/2025/12/local-privilege-escalation-via-vulnerable-usb-co-installers | 2025 | industry report | Old signed co-installers still triggerable on modern Windows (LIT-17) | verified |
| A6 | Plug and Pwn (DEF CON 34). https://plugandpwn.com/ | 2026 | industry report | Code as SYSTEM via signed vendor packages on updated Windows 11 (LIT-17) | verified (no CVE or Microsoft response found) |
| A7 | Microsoft, "Debugging Device Installations". https://learn.microsoft.com/en-us/windows-hardware/drivers/install/debugging-device-installations--windows-vista-and-later- | 2025 (updated) | vendor documentation | Device installation runs as LocalSystem (LIT-17) | verified |
| A8 | heise Download, "Norton Driver Updater im Test". https://www.heise.de/download/specials/Norton-Driver-Updater-im-Test-9660125 | 2024 | industry report | False "up to date" after partial installs; no precision measurement exists (LIT-26) | verified (single-machine check) |
| A9 | Microsoft, "PnPUtil Command Syntax". https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax | 2025 (updated) | vendor documentation | Oracle staging for evaluation; command availability by Windows version (LIT-27) | verified |

## 5. Implications for the design

Each implication below links to the proposed decision in the synthesis that carries it. D22-D44 are proposals: none is approved, and Phase 3 must not start until the user approves them. The table records what the literature adds to each decision, not the full decision.

| ID | Implication | Evidence | Proposed decision |
| --- | --- | --- | --- |
| IMP-1 | Search the Catalog with the device's real ID lists, from specific to less specific (full hardware ID, then without REV, then VEN&DEV or VID&PID), never by class-only, vendor-only or PCIe class IDs. Treat a capped result list as an unstable sample and partition it by quoted OS label. | LIT-1, LIT-3, LIT-4 | D22 |
| IMP-2 | Do not exclude a candidate by Catalog OS label, OSAttr or DriverVer date before download. Decide applicability from the INF after download, and mark packages built for Windows 7/8/8.1 with one risk flag, never preselected. | LIT-2, LIT-5 | D22, D23 |
| IMP-3 | Run package pre-screens before the oracle, in the app and again in the helper: amd64 install section resolvable, PE machine type, removed driver models, co-installers and other vendor-code directives. | LIT-6, LIT-17 | D26 |
| IMP-4 | Treat any non-Microsoft co-installer, class installer or AddSoftware directive as vendor code that needs `RunsVendorCode` consent and is never batched. Consider refusing class co-installers in v1. | LIT-17 | D26, D40 |
| IMP-5 | Screen every kernel binary of every candidate against Microsoft's recommended block rules and a reviewed LOLDrivers snapshot, matching on Authenticode and flat hashes (SHA-1 and SHA-256), and repeat the screen in the helper on its staged copy. Reuse the step 8 hashes only after the parity test (V-14). Block the whole package when a bundled helper file matches, and name the file. | LIT-13, LIT-14 | D27 |
| IMP-6 | Do not rely on Windows' in-OS blocklist to protect users from a driver the app installs. Do not bundle Microsoft's list until its terms are cleared (V-6); fetching it from download.microsoft.com at update time is the spec-compliant alternative. Base freshness warnings on "a newer upstream version exists", not on age. | LIT-14 | D27, D39 |
| IMP-7 | Read memory integrity as running, not running or unknown, at every scan. Run the three static image checks and word a failure as "known image-level incompatibility". Block when memory integrity runs; warn with per-device acknowledgement when it is off or unknown. Never toggle memory integrity. | LIT-16 | D28, D44 |
| IMP-8 | Report risks in drivers already installed (blocklist match, memory-integrity incompatibility, 2026 driver policy) without removing or disabling anything. | LIT-13, LIT-14, LIT-16 | D29 |
| IMP-9 | When no driver can be offered, say why, with evidence (inbox is best, no x64 package, driver model removed, signature not accepted, blocked as vulnerable, blocked by memory integrity, vendor archive gone, no official source). Mention driver reuse only as link-out guidance. | LIT-11, LIT-12, LIT-26 | D30 |
| IMP-10 | Treat inbox and class drivers as a full answer, separate generic class drivers from device-specific inbox drivers, and generalize D17 beyond keyboards and mice. | LIT-7 | D31 |
| IMP-11 | Keep the WHQL catalog as the trust anchor and do not widen D8 to vendor-only signatures; old vendor-signed kernel drivers are where the BYOVD record lies. | LIT-13, LIT-15 | D33 |
| IMP-12 | Make acceptance of Windows 7/8-era SHA-1 WHQL catalogs the first Phase 4 lab gate, including revocation with stale CRLs, and add a kill switch for SHA-1 acceptance. | LIT-15, LIT-16 | D32 |
| IMP-13 | Prefer packages that Windows Update offers to this PC over Catalog-only copies at equal rank, include optional drivers, and do not offer by default a driver that Windows Update stopped offering. | LIT-5, LIT-9 | D34 |
| IMP-14 | Rewrite an official http:// link to https:// only on the same allow-listed host and only if the request succeeds with a valid certificate. | LIT-19 | D36 |
| IMP-15 | Record per source the last-seen metadata timestamp and version, warn when metadata goes backwards or is stale, sign the app's own data bundle, and show "data as of" dates. Verify vendor metadata signatures where they exist. | LIT-20 | D39, D35 |
| IMP-16 | No listening socket, URI scheme or browser-to-app channel; a CI test asserts it. Follow Microsoft's unwanted-software criteria as hard UX rules and set a false-alarm budget. | LIT-19, LIT-21, LIT-25 | D40 |
| IMP-17 | For printers, honour Windows Ready Print for new installs of IPP-capable printers, search by print-queue IDs, and explain the end-of-servicing timeline. | LIT-7 | D41 |
| IMP-18 | After install and after the next restart, check the device's problem code and CodeIntegrity events (3076/3077 by documented fields; 3087, 3111 and 3074 as candidate memory-integrity evidence), copy the evidence into history, and offer rollback. | LIT-16, LIT-18 | D42 |
| IMP-19 | Build a benchmark with a published stratified corpus, pooled candidates, Windows' ranking as the reference, functional checks, precision-first metrics with intervals, zero-harm gates, a "Windows alone" arm, and repeated-scan consistency. | LIT-23, LIT-24, LIT-25, LIT-26, LIT-27 | D43 |
| IMP-20 | Test on every host OS and memory-integrity state the user may have; the fact-check found the synthesis' matrix (22H2, 24H2, 25H2) already outdated, because Windows 11 24H2 Home/Pro servicing ended 2026-10-13 and 26H2 shipped 2026-09-29, so review the matrix before each release. | LIT-16 | D44 |
| IMP-21 | Use bundled ID databases for display names only, never for matching or trust, and never look IDs up online. | LIT-10 | D25 |
| IMP-22 | Let streaming results and per-source budgets carry scan speed; do not make speed or database-size claims. | LIT-26 | D37, D40 |

Decisions D24 (sources already on the PC), D35 (OEM sources, beyond metadata signatures) and D38 (offline transfer) rest on other reports, not on the literature.

Conflicts with the current ARCHITECTURE.md that this review supports (the fixes are the proposed decisions above, so they need the user's approval):
- 10.2 item 2 marks a candidate `NotApplicable` when its architecture or OS range does not fit, before download. LIT-2 shows that Windows 7/8-era `NTamd64` sections apply forward and that labels are not applicability (C-10).
- 11.2 has no vulnerable-driver, memory-integrity, co-installer or driver-model step. LIT-6, LIT-13, LIT-14, LIT-16 and LIT-17 show these are needed once old packages are in scope (C-13).
- 11.2 and section 12 ask for `RunsVendorCode` consent only for vendor installers. LIT-17 shows that an INF package install can also run vendor code, as LocalSystem, outside the helper's process.
- 11.2 notes say flat hashes are compared only with published hashes and catalog member hashes only with catalogs. A vulnerable-driver screen (IMP-5) needs both kinds compared against blocklists, which is a new use of each.
- 11.2 rejects `CERT_TRUST_REVOCATION_STATUS_UNKNOWN` and `CERT_TRUST_IS_OFFLINE_REVOCATION`. The fact-check found that the CRL covering the legacy WHQL publisher chain was last published 2020-06-01; if Windows treats that CRL as not currently valid, every Windows 7/8-era WHQL catalog would be rejected (V-2, unverifiable until the lab test).
- D17 limits "no driver needed" to keyboards and mice. LIT-7 shows Windows class drivers cover many more device classes.

## 6. Open questions

Each question says what would settle it. Lab tests run in disposable VMs or on the physical legacy bench, never on a user's PC.

1. Do Windows 7/8-era SHA-1 WHQL packages pass the app's checks, install and load on Windows 10 22H2 and Windows 11 (24H2, 25H2, 26H2) with Secure Boot on, memory integrity on and off, and the cross-signed policy enforced? What do revocation checks return for the legacy publisher chain? Settle with the first Phase 4 lab test, at least three packages per era (V-1, V-2, G-1; D32).
2. Do Windows 7-era drivers work beyond loading on Windows 11 (power management, sleep and resume, KMDF versions), and do WDDM 1.0-1.2 display drivers load? Settle on the physical bench (G-6, G-11, V-7).
3. How well do the three static image checks predict real memory-integrity load blocks? Settle by comparing them with real loads, events 3087, 3111 and 3074, and Microsoft's readiness tool in the lab (V-8).
4. Can memory-integrity state be read unelevated on Windows 10 22H2 and on Home editions, and is memory integrity even available on Home? Settle by a lab test on those editions (V-20).
5. What are the exact eligibility rules of the October 2026 memory-integrity expansion, and does its compatibility check catch old drivers that the app installs after enablement? Microsoft documents that incompatible PCs are skipped and that a boot-critical incompatibility silently turns it off, but publishes no detailed criteria. Settle from Microsoft documentation if published, otherwise by observing lab VMs over several update cycles (V-9, G-20).
6. Does the hash from ARCHITECTURE 11.2 step 8 equal the Authenticode hash used by Microsoft's rules and LOLDrivers? Settle with a parity test over a corpus that includes unsigned catalog-only files and files with overlay data (V-14).
7. How many legitimate old device drivers would the vulnerable-driver screen block? Settle by hashing every kernel binary in the benchmark corpus and reviewing each hit by hand (V-27, G-14).
8. Under what terms may Microsoft's recommended block rules be redistributed, and in what format and signing? Settle by legal review; until then fetch at update time (V-6, G-4).
9. How common are co-installers, class installers and AddSoftware directives in old signed packages, and in which account does AddSoftware run? Settle by scanning the benchmark corpus INFs and by lab installs that watch image loads (V-38 follow-up, G-10).
10. Does Windows Update still offer Windows 7/8.1-labelled or Windows 10-labelled legacy packages to Windows 11 PCs? Settle with a WUA scan in a lab VM with the legacy device attached, never on this PC (V-4, G-2).
11. How accurate and how safe are competing driver tools? No independent measurement exists. Settle with the D43 benchmark, running competitor tools only in disposable VMs (LIT-26, G-8).
12. Is there academic work on Windows driver recommendation or compatibility prediction, and have consumer-protection authorities acted against driver-updater sellers? Settle with a targeted literature and case-database search when web budget is available (LIT-8, LIT-22).
13. How many likely users have pre-2016 hardware, and which Windows do they run? Settle from public hardware statistics if any exist; the app collects no telemetry (G-23).
14. Do users understand the risk wording for packages built for older Windows? Settle with a small usability test before release (G-16).
