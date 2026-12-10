# competitors: Comparison with other driver tools (commercial updaters, open-source tools, OEM and chip-vendor tools, Windows Update) — checked 2026-12-10

Status: research note. It proposes no new decisions. Where a practice is worth adopting, it names the proposed
decision (D22-D44, in legacy_decisions.md) that adopts it. None of D22-D44 is approved yet.

Inputs: evidence-2026-12-08/competitors_commercial.md and competitors_oss_vendor.md (researched 2026-12-08); the
critic's synthesis (insights I-14 to I-17 and I-19, contradictions C-14, C-23 to C-26 and C-30, decisions D22-D44);
the fact-check of 2026-12-10 (verification.json, verify_1.md to verify_6.md); benchmark_methodology.md for the
metric names. ARCHITECTURE.md section 1 (D1-D21) is the approved design this note compares against.

## 1. Tools reviewed and how

No tool was installed or run. Nobody downloaded an installer, a driver pack, a torrent or an archive. No
hardware ID of the research PC was sent to any service. Every statement in this note rests on one of these:

- vendor product pages, FAQs, help pages, release notes, privacy policies and one vendor PDF (the Avast Driver
  Updater Reviewer's Guide 2022);
- vendor and Microsoft documentation (Microsoft Learn, Dell, HP, Lenovo and Intel knowledge-base pages);
- source code: the public SVN trunk of Snappy Driver Installer Origin (SDIO), revision 894, and the GitHub
  repository of Driver Store Explorer (RAPR);
- CVE records on NVD, and CISA's Known Exploited Vulnerabilities (KEV) dates as NVD shows them;
- AV encyclopedia entries (Microsoft, Trend Micro), Microsoft's unwanted-software criteria and blog posts;
- independent reports: one peer-reviewed study (Kotzias et al., USENIX Security 2016), magazine reviews
  (TechRadar, Guiding Tech, heise), security write-ups (Kaspersky Securelist, Eclypsium, a researcher's DriverHub
  post, BleepingComputer) and forum threads of the SDIO project.

Every figure a vendor states about itself (database size, scan speed, "official sources", WHQL-only) is a vendor
claim. This note marks it as a claim. It is verified only in the sense that the vendor says so on the cited page.
Behaviour that would need a test run (which host a tool downloads from, what it installs, how accurate it is) was
not observed.

Tools reviewed (the matrix in section 2 has one row per tool or tool family):

| Group | Tools |
| --- | --- |
| Commercial and freeware updaters | IObit Driver Booster 14; Driver Easy 7.3 (Easeware); DriverMax 18; Avast, AVG and Norton Driver Updater (Gen Digital); Outbyte Driver Updater; Auslogics Driver Updater 2.1; Ashampoo Driver Updater; Driver Reviver (ReviverSoft, Corel); Driver Talent (OSToto); Driver Genius 26; DriverPack; Systweak Advanced Driver Updater; Driver Support ONE (Asurvio); PC HelpSoft Driver Updater (Avanquest) |
| Open-source and freeware tools | Snappy Driver Installer Origin (SDIO) 2.0.9 and the original SDI; Driver Store Explorer (RAPR) 1.0.75; NirSoft DriverView, InstalledDriversList and DevManView; WuMgr 1.1 and PSWindowsUpdate 2.2.1.5; Double Driver (site unreachable) |
| OEM tools | Dell Command Update 5.7.2 and SupportAssist; HP Image Assistant (HPIA) 5.3.7, CMSL and HP Support Assistant; Lenovo System Update, Thin Installer, Update Retriever and Vantage; ASUS Live Update, DriverHub and Armoury Crate (MyASUS not examined); MSI Center; Gigabyte App Center; Acer Care Center |
| Chip-vendor tools | Intel Driver & Support Assistant (DSA) and the old Intel Driver Update Utility; AMD Software Auto-Detect and Install; NVIDIA App |
| Microsoft channels | Windows Update (including Optional updates); Intune driver update policies and Windows Autopatch; Configuration Manager (Auto Apply Drivers); MDT (retired) |

Limits of the review:

- The research run's web-search budget ran out early in both competitor reports. After that only known
  official URLs and NVD records by ID were fetched. The 2025-2026 incident list and the search for independent
  tests may therefore be incomplete.
- These sites refused automated access on 2026-12-08 (HTTP 403): www.avast.com, www.avg.com, us.norton.com,
  www.ccleaner.com, driverpack.io (and drp.su, which redirects there), betanews.com, www.softpedia.com,
  csr.msi.com and support.lenovo.com. boozet.org (Double Driver) reset the connection, then returned 503. Gen Digital products rest on support pages, the 2022 guide and TechRadar.
  DriverPack rests on AV encyclopedia entries only.
- Most vendor pages carry no date. Release dates are confirmed only where section 2 gives one.

## CMP-1 [verified]
Q: Has any independent test measured how accurate driver updaters are (wrong, older or unneeded drivers)?
A: No such test was found. Every comparison the research opened that describes a method (PCWorld 2011,
Computerworld 2013, heise 2024) counts how many "outdated drivers" each tool reports, on one to three PCs. heise
2021 describes no test method. None measures precision, wrong-device offers, downgrades, signature class, download
host or results on older hardware. Only the 2024 heise test of Norton Driver Updater checked results by hand: five
drivers on one PC. After two of them were installed, the tool reported the PC as up to date, and kept doing so on
re-scans. It also missed the
Intel and NVIDIA GPU drivers. TechRadar's Avast (2024-04-22) and AVG (2024-09-17) reviews and Guiding Tech's
Driver Booster 14 review (2026-10-30) describe no method. Driver Easy's media page lists covermount promotions,
not tests.
Notes: The one peer-reviewed study found (Kotzias, Bilge and Caballero, USENIX Security 2016) measures
pay-per-install distribution of potentially unwanted programs. It ranks the Systweak cluster 6th (320,000 hosts)
and the IObit cluster 26th (73,000 hosts) among advertisers by installation base. It does not test driver
updaters. German magazine tests (c't, Computer Bild, PC Welt) could not be searched after the budget ran out
(CMP-31). This gap is why the comparison must be our own benchmark (D43; section 6).
Sources: https://www.pcworld.com/article/472628/driver_update_utilities.html ;
https://www.computerworld.com/article/1596055/6-software-and-driver-update-utilities-compared.html ;
https://www.heise.de/download/specials/Norton-Driver-Updater-im-Test-9660125 ;
https://www.heise.de/download/specials/Treiber-Updater-im-Vergleich-Lohnen-sich-die-Update-Helfer-6026639 ;
https://www.techradar.com/reviews/avast-driver-updater ; https://www.techradar.com/reviews/avg-driver-updater ;
https://www.guidingtech.com/driver-booster-14-review-is-it-still-the-best-way-to-keep-your-pc-running-smoothly ;
https://www.drivereasy.com/media-coverage/ ;
https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias

## 2. Comparison matrix

The matrix has two parts with the same rows, because nine columns do not fit one table. "Claim" marks a vendor's
statement about its own product. "Not stated" means the pages read say nothing about it. "n/a" means the column
does not apply (the tool finds no drivers). Known CVEs are NVD records found by keyword or ID on 2026-12-08; "none
found" is not proof that none exist (search limits in section 1). "Not searched" means the evidence records no NVD
query for that tool. Sources are in the CMP items below and in the two evidence reports.

### 2a. Sources, trust and old hardware

| Tool | Driver sources | Official sources only? | Signature policy | Claims about old hardware |
| --- | --- | --- | --- | --- |
| Driver Booster 14 (IObit) | Own database; claim: makers, PC brands and the Catalog as sources; claim: 19 million (product page) or 23 million (v14 press release) drivers; an older page says 1 million | No: served from IObit's database | Claim: WHQL plus an IObit security scan; non-WHQL excluded. v14 shows *Latest* and *Most Stable* | Claim: Windows 7 to 11 (its FAQ says XP: contradicted); no device-age claim |
| Driver Easy 7.3 | Packages collected from about 100 maker sites, served from its own host (inferred from help pages) | No | Claim: Windows 10/11 Certified for Windows only; on Windows 7/8/Vista WHQL "when available". *Force install* since October 2026 | Claim: older hardware often has no Microsoft-certified driver |
| DriverMax 18 | Own catalogue (claim: 2.3 million+ devices), includes versions not on maker pages | No | Claim: threat scan and signature check; "most" packages maker-signed | Claim: Windows 7 to 11; no device-age claim |
| Avast Driver Updater | Avast database (claim: 35 million, 2022); *alternative* drivers from other developers after a wait | No | Claim: malware scan; *Vulnerable* labels; approved for the Windows version | Alternative drivers are its answer; no figure |
| AVG Driver Updater | 50 million drivers from 1,300+ brands, per TechRadar 2024 (secondary source; avg.com refused access) | No | Not stated | Not stated |
| Norton Driver Updater | Not stated | Unknown | *Issue detected* label only | Not stated |
| Outbyte Driver Updater | Claim: official sources only; host not stated | Claimed, not shown | Not stated | Not stated |
| Auslogics Driver Updater 2.1 | Own database (claim: 60 million+ drivers, 20 TB) | No | Claim: WHQL **or attestation-signed** | Claim: older hardware works again, even in the free edition |
| Ashampoo Driver Updater | Claim: 400,000+ drivers from official makers; host not stated | Claimed, not shown | "Enhanced verification" (undefined) | Not stated |
| Driver Reviver | Claim: original maker drivers; host not stated | Claimed, not shown | No driver-level check stated | Not stated |
| Driver Talent (OSToto) | Not stated | Unknown | Not stated | Not stated |
| Driver Genius 26 | Not stated | Unknown | Not stated | Not stated |
| DriverPack | Not read (site refused access) | Unknown | Not verified | Not verified |
| Advanced Driver Updater (Systweak) | Systweak's cloud | No | Claim: only signed packages that passed WHQL testing | Not stated |
| Driver Support ONE | Not stated | Unknown | Not stated | Not stated |
| PC HelpSoft Driver Updater | Claim: over 1 million drivers | Unknown | Not stated | Not stated (Windows 10 and later) |
| SDIO 2.0.9 | SamLab and SDIO community driver packs (user submissions), over BitTorrent | No | No cryptographic check: an INF with a `CatalogFile` line counts as signed; no WinVerifyTrust call in trunk r894; installs with `INSTALLFLAG_FORCE`; auto-clicks Windows warning dialogs | XP to 11; about 40 to 79 GB of packs; no coverage figures published |
| SDI (original, sdi-tool.org) | Driver packs | No | Not examined | Claim: Windows 2000 to 11 |
| Driver Store Explorer (RAPR) | The PC's driver store or a user-chosen folder | n/a | Signer shown via DISM; installs without a force flag | n/a |
| NirSoft DriverView, DevManView | None (inventory only) | n/a | Optional signer column (DriverView) | n/a |
| WuMgr, PSWindowsUpdate | WUA (Windows Update, Microsoft Update); PSWindowsUpdate can also fetch Catalog MSUs | Yes | Windows Update's own | As Windows Update |
| Windows Update (Optional updates) | Windows Update driver feed (shipping labels, CHID targeting) | Yes | As Windows Update publication requires; gradual rollout with quality checks | Offers drivers forward to later Windows; only Windows 8.1 drivers can be expanded to Windows 10 |
| Intune driver policies, Autopatch | Windows Update driver feed | Yes | As Windows Update | As Windows Update (enterprise only) |
| ConfigMgr (Auto Apply Drivers) | INF catalog imported by the admin | Admin's choice | Warns on unsigned drivers; an option allows them | Whatever the admin imports |
| MDT (retired) | Out-of-box driver folders | Admin's choice | n/a | Supports Windows 10 up to 1809 only |
| Dell Command Update 5.7.2, SupportAssist | Dell catalogs | Yes | Not stated on the KB read | Commercial client computers; old-model coverage not documented |
| HP Image Assistant 5.3.7, HP Support Assistant | HP reference files and SoftPaqs | Yes | HP signature checked with WinVerifyTrust (inferred from 5.2.0 error messages) | Windows 10/11; a "generic" reference file for platforms with no supported OS; Windows 8.1 removed in 5.1.6 |
| Lenovo System Update, Thin Installer, Update Retriever, Vantage | Lenovo CDN catalogs per machine type | Yes | `Test-LnvSignature` in Lenovo's client module (oem_sources.md) | Win7 and Win8 catalog keys still served on 2026-12-10; System Update maintenance ended 2026-10-31, end of life 2027-03-31 |
| ASUS Live Update, DriverHub, Armoury Crate | ASUS servers | Yes, yet compromised in 2018 | Signed-executable checks proved insufficient | Live Update end of support October 2021 |
| MSI Center | MSI servers | Yes | No PE signature validation before 2.0.52.0 | Not verified |
| Gigabyte App Center (WPBT updater) | Gigabyte servers over HTTP, or HTTPS with broken certificate checks | Official host, insecure transport | No signature check in the firmware-dropped updater | Not stated |
| Acer Care Center | Not verified | Not verified | Not verified | Not verified |
| Intel DSA | A subset of Intel's Download Center | Yes | Not documented | Claim: Windows 7 to 11 (KB last reviewed 2025-07-07; list may be stale) |
| AMD Software Auto-Detect | Undocumented AMD JSON feed | Yes | Not documented | Pre-RDNA GPUs not examined |
| NVIDIA App | NVIDIA driver service | Yes | Not documented | Not stated; no legacy branches mentioned |
| *Driver Manager (this design)* | WUA; the Catalog by hardware ID; Dell, HP and Lenovo catalogs; link-outs. Proposed: driver store and Windows.old (D24) | Yes: allow-list on every hop | WHQL catalog chain, EKU, every file in the catalog, published hash, revocation, then the oracle (D8, ARCHITECTURE 11.2) | Catalog legacy entries, WU forward offers and OEM catalogs for old models (proposed D22, D23, D35); an explained "no driver" (proposed D30) |

### 2b. Safety, offline use, business model and CVEs

| Tool | Restore point and rollback | Offline mode | Telemetry and upsell | Known CVEs and incidents | Price model |
| --- | --- | --- | --- | --- | --- |
| Driver Booster 14 | Automatic restore points (keeps 3); backup | Yes: export a device file, download on a second PC, install there | Privacy policy: IP addresses, in-product clickstream, Google Analytics, Firebase | CVE-2022-24140, CVE-2024-7325, CVE-2024-25253; IObit forum hack 2021 | Free edition; Pro price not on the product page |
| Driver Easy 7.3 | Pro: restore point, backup, roll back, Driver Recovery | Yes: Offline Scan (free and Pro) | May collect hardware details and specific driver packages; network card MAC at Pro activation; usage data can be turned off | None found; Trend Micro PUA entry (2019) | No free version since May 2024; 7-day trial; 1-year licence, auto-renew |
| DriverMax 18 | Restore point on by default, with a message when Windows refuses; archive copy of the current driver; backup of all drivers (free) | Yes: offline scan file (Pro login) | Claim: weighs how a driver behaved on other users' machines; terms say nothing on data collected | None found | Free: 2 installs a day, 10 a month; paid from 1 month to lifetime |
| Avast Driver Updater | Backup (2 GB cap); restore point per update; reverts only drivers it installed; ignore list | No: internet required | Not stated for this product (the 2024 FTC order concerns Avast browsing data, not this product) | None found | Trial; subscription, auto-renews |
| AVG Driver Updater | Backup and restore (TechRadar) | Not stated | Not stated | Not searched | $40 a year, auto-renews at full price; 15-day trial (TechRadar 2024) |
| Norton Driver Updater | Backup before update; restores only its own updates | Not stated | Not stated | None found | Not stated |
| Outbyte Driver Updater | Backup and restore | Not stated | Not stated | None for this product (CVE-2022-36271 is in Outbyte PC Repair's installer) | 2-day trial; $14.98 for 3 months, then $29.95 per 3 months |
| Auslogics Driver Updater 2.1 | Backup before updates; restore | Not stated | Crowd reports of failed updates; cross-promotes BoostSpeed and a VPN | None found | Free: one driver at a time; Pro yearly |
| Ashampoo Driver Updater | Claim: backup and restore point at first scan (its FAQ calls backup optional: contradicted) | Not stated | Not stated | None relevant | $18 first year (list $30), 3 PCs |
| Driver Reviver | Backups, restore wizard, exclusions | Not stated | Shows an AppEsteem badge | None found | Not stated |
| Driver Talent | Pro: automatic backup | Yes: a network-card edition prepared on a connected PC | Not stated | None found | Free scan and downloads; Pro for one-click install |
| Driver Genius 26 | Backup and restore; silent command-line install | Yes: offline update in its toolkit | Not stated | None found | Not stated |
| DriverPack | Not verified | Not verified | Microsoft `PUA:Win32/DriverPack` (2016); Trend Micro PUA (2020) | None found | Not verified |
| Advanced Driver Updater (Systweak) | Backup; restore last working driver | Not stated | Systweak among top PUP advertisers (Kotzias 2016) | None found | Trial updates one driver at a time |
| Driver Support ONE | Not stated | Not stated | Bundles ad blocking and app tuning | None found | Subscription required for updates |
| PC HelpSoft Driver Updater | Zip backups; restore points | Not stated | Not stated | CVE-2025-60865 | From $3 a month |
| SDIO 2.0.9 | Restore point (sets the creation-frequency value to 0 for the call); aborts if it fails unless `-nostop`; no package rollback; deletes `SetupAPI.dev.log` before installing | Yes: full offline packs; "Download Network Drivers" | Not stated in the evidence; P2P (DHT, local discovery, NAT-PMP); adds a firewall rule | No CVE in the evidence (no keyword search recorded); a VulnDrv-flagged `wnBios64.sys` was found in a pack (2025) | Free; GPLv3 (SourceForge also lists CC-BY) |
| SDI (original) | Claim: automatic restore point | Packs | Claim: no adware (disputed: CMP-24) | Not searched | Claim: free, GPL v3 |
| Driver Store Explorer (RAPR) | Export and backup of packages | Works on offline Windows images | None stated | Not searched | Free, GPL-2.0 |
| NirSoft tools | None (DevManView: enable, disable, uninstall) | DevManView can read another installation's SYSTEM hive | None stated | Not searched | Freeware |
| WuMgr, PSWindowsUpdate | None beyond Windows | PSWindowsUpdate: offline scan with `wsusscn2.cab` | None stated | Not searched | Free (GPL-3.0; MIT) |
| Windows Update | Device Manager "Roll Back Driver" | Not examined | Built into Windows (not examined here) | Not searched; signed packages can run vendor co-installers as SYSTEM (CMP-16) | Part of Windows |
| Intune, Autopatch | Pause only; Microsoft says pausing is not a rollback | No | Requires diagnostic data at "Required" or higher | None in scope | Intune Plan 1 plus a Windows licence with the Autopatch entitlement |
| ConfigMgr | OS redeploy | Stand-alone media cannot use Auto Apply; Apply Driver Package works offline | n/a | Not reviewed | Not stated in sources read |
| MDT | n/a | Out-of-box driver folders | n/a | Not reviewed | Retired |
| Dell DCU, SupportAssist | Not stated | Not stated | Not stated | SupportAssist: CVE-2019-3718, CVE-2019-3719. Command Update: CVE-2023-28071. Other Dell components: CVE-2021-21551 (`dbutil_2_3.sys`, KEV), CVE-2021-21571 (BIOSConnect firmware) | Not stated |
| HPIA, HP Support Assistant | Not stated | Not stated | Not stated | CVE-2019-6328, CVE-2019-6329, CVE-2022-38395 | Not stated |
| Lenovo tools | Not stated | Update Retriever builds a local or network repository | Not stated | CVE-2015-2219, CVE-2015-2233, CVE-2015-2234, CVE-2016-3944, CVE-2025-6230, CVE-2025-6231, CVE-2025-6232 | Not stated |
| ASUS tools | Not stated | Not stated | DriverHub: background service on `127.0.0.1:53000` | CVE-2025-59374 (KEV), CVE-2025-3462, CVE-2025-3463, CVE-2026-1880, CVE-2025-1533, CVE-2025-3464 | Not stated |
| MSI Center | Not verified | Not verified | Not verified | CVE-2024-37726, CVE-2025-27812, CVE-2025-27813 | Not stated |
| Gigabyte App Center | n/a | n/a | Firmware drops a Windows service through WPBT | Eclypsium 2023 report (no CVE in the evidence) | Not stated |
| Acer Care Center | Not verified | Not verified | Not verified | CVE-2021-45975 | Not stated |
| Intel DSA, Driver Update Utility | Not documented | Not stated | Scans system and device information; local ports 28385-28389 | CVE-2023-27515; CVE-2016-1493 | Not stated |
| AMD Software | Factory Reset makes rollback impossible (chip_vendors.md) | Not examined | Not examined | CVE-2026-40677 (AMD optional tools, not the Auto-Detect installer) | Not stated |
| NVIDIA App | Not stated | Not stated | Not examined | CVE-2025-23358 | Not stated |
| *Driver Manager (this design)* | Restore point when Windows allows, else per-job consent (D6); export of the previous driver whatever installed it; history with rollback; proposed health check with rollback offer (D42) | No offline install in v1 (proposed D38, option a) | No telemetry (D14); proposed: no upsell, bundling or alarm styling (D40) | Not released | Free |

## CMP-2 [verified]
Q: Does any commercial updater document an official-domains-only download path?
A: No. Every commercial product sells access to its own driver database. Driver Easy says it collects drivers
from nearly 100 maker websites, and its help pages name its own download host `dow2.drivereasy.com` (that it
redistributes packages is an inference: partially_verified). DriverMax says its catalogue holds versions that
never appeared on maker download pages. Systweak downloads drivers from its own cloud. Avast offers *alternative*
drivers from other developers when the device's vendor has not published one for a while. Outbyte, Ashampoo and
Driver Reviver claim official sources but do not say where the files are hosted. None of the pages read shows the
user the original vendor URL or a published hash.
Notes: Vendor-claimed database sizes range from 0.4 million to 60 million drivers and contradict each other
within one vendor (IObit: 1, 19 and 23 million; Systweak: thousands, 7 million and 14 million). No decision uses
these figures; proposed D40 forbids such claims in our UI.
Sources: https://www.drivereasy.com/driver-easy-certified/ ;
https://www.iobit.com/en/features-best-driver-updater-37.php ;
https://www.iobit.com/en/pressroom-driver-booster-14-launches-with-new-game-dll-fixer-and-expanded-23m+-driver-database-785.php ;
https://www.drivereasy.com/help/the-remote-name-could-not-be-resolved-dow2-drivereasy-com/ ;
https://www.drivermax.com/faq/index.htm ; https://www.systweak.com/advanced-driver-updater/ ;
https://support.avast.com/en-us/article/4510 ; https://outbyte.com/software/driver-updater/ ;
https://www.ashampoo.com/en-us/driver-updater ; https://www.reviversoft.com/driver-reviver/ ;
https://www.iobit.com/en/driver-booster.php

## CMP-3 [verified]
Q: How do competitors reach older hardware?
A: With methods the SPEC forbids, and nobody measures the result:
1. self-hosted copies of vendor packages, kept after vendors delete them (Driver Easy, Auslogics, DriverMax,
   Systweak);
2. packages taken from users' PCs (Driver Easy's privacy policy says it may collect specific driver packages;
   DriverMax's explanation fits this but does not say so: inference);
3. *alternative* drivers from another developer after a waiting period (Avast; 6 months by default per
   TechRadar, a secondary source);
4. a forced install when a normal update fails or is blocked (Driver Easy *Force install*, October 2026; SDIO's
   `INSTALLFLAG_FORCE`);
5. signatures weaker than WHQL: vendor-only signatures on Windows 7/8-era drivers (Driver Easy installs WHQL
   drivers on old Windows only when available; DriverMax says "most" packages are maker-signed), and attestation
   signing (Auslogics), which Microsoft says is "not Windows Certified" (verify_5 X8);
6. aggregated community driver packs of 40 to 79 GB (SDIO).
Only one method fits the SPEC: an offline transfer for PCs with no network driver (IObit, Driver Easy, DriverMax,
Driver Talent, Driver Genius; SDIO's "Download Network Drivers"). No competitor visibly uses Windows Update's
forward offers or the Catalog's old entries as its legacy path, although IObit lists the Catalog as a source.
Notes: Windows 11 24H2 and later is removing trust from cross-signed (vendor-only) kernel drivers from the April
2026 update, after an evaluation period (legacy_hardware.md and the V-10 correction). Many of the vendor-only
drivers that competitors install will therefore stop loading in enforcement mode, unless they are on Microsoft's
unpublished allow list (inference from verified facts).
Sources: https://www.drivereasy.com/driver-easy-certified/ ; https://www.drivereasy.com/privacy-policy/ ;
https://www.drivermax.com/faq/index.htm ; https://www.techradar.com/reviews/avast-driver-updater ;
https://www.drivereasy.com/help55/force-install-this-driver/ ; https://www.auslogics.com/en/software/driver-updater/ ;
https://www.iobit.com/en/knowledge-offline-driver-updater-instructions-293.php ; https://www.drivereasy.com/help55/offline-scan/ ;
https://www.drivermax.com/driver/offline/ ; https://www.iobit.com/en-blog/driver-booster-certified.php ;
https://www.glenn.delahoy.com/snappy-driver-installer-origin/

## CMP-4 [verified]
Q: How does SDIO match, verify and install drivers, judged from its source code?
A: SDIO imitates Windows' rank but is weaker. It treats any INF with a `CatalogFile` directive as signed and never
checks that the catalog exists, is valid or covers the files. It judges "newer" by DriverVer date alone, with no
version tie-break. It rebuilds the installed driver's rank from the registry, with a `// TODO: check signature`
comment, instead of reading `DEVPKEY_Device_DriverRank`. It ranks on catalog OSAttr bytes found by a raw byte
scan. No `.c` or `.cpp` file in trunk r894 calls WinVerifyTrust, CryptCATAdmin or CertGetCertificateChain. It
installs with `UpdateDriverForPlugAndPlayDevices(..., INSTALLFLAG_FORCE, ...)`; Microsoft's page says this flag can
put an older driver over a newer one and should be used only with extreme caution. During each install a thread
clicks the "continue" button of Windows warning dialogs that match hard-coded XP and 7/8.1 geometries (which
dialogs they are is inferred from geometry). Its default filters ("Not installed" plus "Better Match", with "Show
Newer" off) are sound.
Notes: SDIO needed four fixes to its Windows 11 and INF decoration handling in three months (November 2025 to
February 2026). Re-implementing Windows' applicability rules is error-prone; our design lets Windows decide (D1).
Sources: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/ ;
https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-updatedriverforplugandplaydevicesw

## CMP-5 [verified]
Q: What do Microsoft's enterprise channels say about choosing and rolling back drivers?
A: ConfigMgr's Auto Apply Drivers can stage all compatible drivers and let Windows Setup choose; Microsoft says
Windows may choose a better one that way. Autopatch defines a "recommended" driver as the newest update the
publisher marked as required. Since Windows 10 2004, Windows Update delivers "Manual" drivers only through Optional
updates. Microsoft states that pausing an Autopatch offer is not an uninstall or rollback. The old Windows Update
for Business deployment service page now resolves to Autopatch "Programmatic controls" (Graph beta, not
supported in production). MDT is retired and supports Windows 10 only up to 1809.
Notes: "Give Windows every compatible candidate and let it choose" is the oracle approach of D1. Even Microsoft's
managed channel has no driver rollback, so tested per-device rollback is a real difference.
Sources: https://learn.microsoft.com/en-us/intune/configmgr/osd/understand/task-sequence-steps ;
https://learn.microsoft.com/en-us/windows/deployment/windows-autopatch/manage/windows-autopatch-manage-driver-and-firmware-updates ;
https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update ;
https://learn.microsoft.com/en-us/windows/deployment/windows-autopatch/manage/windows-autopatch-driver-and-firmware-update-programmatic-controls ;
https://learn.microsoft.com/en-us/intune/configmgr/mdt/release-notes

## CMP-6 [verified]
Q: How long will OEM and chip-vendor tools serve older PCs?
A: Their support keeps shrinking. ASUS Live Update reached end of support in October 2021. HPIA removed Windows
8.1 support in 5.1.6, but falls back to a "generic" reference file for platforms with no supported OS (5.1.11).
Lenovo System Update maintenance ended on 2026-10-31 and its end of life is 2027-03-31; Lenovo's documented
successors cover only Windows 10/11. Lenovo's per-machine-type Win7 and Win8 catalogs still returned HTTP 200 on
2026-12-10; whether they survive the end of life cannot be known yet. Dell describes Command Update as a tool for
commercial client computers. Intel DSA offers only a subset of Intel's Download Center.
Notes: The Lenovo dates come from the corrected V-23 verdict. Proposed D35 keeps the Lenovo adapter and treats a
missing catalog as "source unavailable" with a link-out, never a mirror.
Sources: https://nvd.nist.gov/vuln/detail/CVE-2025-59374 ; https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html ;
https://docs.lenovocdrt.com/guides/sus/su_dg/ ; https://download.lenovo.com/catalog/2325_Win7.xml ;
https://download.lenovo.com/catalog/10A6_Win8.xml ;
https://www.dell.com/support/kbdoc/en-us/000177325/dell-command-update ;
https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html

## 3. Security record of updaters and lessons from their CVEs

Driver updaters run with administrator rights, download code and install kernel drivers. That makes them
high-value targets, and their record is poor. The table groups the incidents into seven classes. Six are the
recurring CVE classes the evidence names (I-16). The seventh, forced installs and automated consent, has no CVE; it
comes from SDIO's source code and Driver Easy's help page. Scores are NVD's first listed metric (v4.0, then v3.1,
v3.0, v2). Where NVD lists a CNA score first, that score is given: NVD's own scores are 7.8 for CVE-2021-21551, 9.6
for CVE-2023-27515 and 7.1 for CVE-2023-28071 (NVD API, re-checked 2026-12-10). NVD record pages follow the form
https://nvd.nist.gov/vuln/detail/<CVE-ID>, as the evidence report records them.

### Lessons table

| Class | Incidents | Lesson | Where the design covers it |
| --- | --- | --- | --- |
| Local listeners (HTTP server, browser-reachable UI) | ASUS DriverHub CVE-2025-3462, CVE-2025-3463; Dell SupportAssist CVE-2019-3718; Intel DSA CVE-2023-27515 | No listening socket, no URI handler, no browser-to-app channel | Tauri IPC only (ARCHITECTURE); proposed D40 adds a CI test that no app process listens |
| Privileged work on user-writable paths (TOCTOU, junctions, swapped files) | Lenovo System Update CVE-2015-2234; Dell Command Update CVE-2023-28071; MSI Center CVE-2025-27812; ASUS Armoury Crate CVE-2025-3464; ASUS DriverHub CVE-2026-1880; SDIO's `install64.exe` in `%TEMP%\SDIO` (inference) | Stage in an admin-only folder, refuse reparse points, verify the staged copy and install from it | Helper and staging rules (D10, ARCHITECTURE 11.2); proposed D24 copies local content to staging before verifying |
| DLL search-order hijacking | IObit Driver Booster CVE-2024-7325; PC-Doctor CVE-2019-12280; Acer Care Center CVE-2021-45975; HP Support Assistant CVE-2022-38395; NVIDIA App installer CVE-2025-23358; Outbyte PC Repair installer CVE-2022-36271 | System32-only DLL search for app, installer and helper; never load from download or staging folders | Helper from Program Files only (D10); proposed D40 makes System32-only search a rule |
| Insecure transport and unsigned updates | IObit CVE-2022-24140 (config over HTTP); Intel Driver Update Utility CVE-2016-1493; Lenovo System Update CVE-2015-2233 (CA chain not validated); Lenovo Accelerator CVE-2016-3944; AMD CVE-2026-40677; Gigabyte App Center (Eclypsium 2023); MSI Center CVE-2025-27813 (no PE signature check); SDIO's `.torrent` over plain HTTP | HTTPS only, full chain validation, signed payloads, pinned signer | SPEC (HTTPS only); D11 signed MSI; proposed D36 rewrites official `http://` links to HTTPS or rejects them |
| Trusting any vendor-signed file | ASUS ShadowHammer CVE-2025-59374 (KEV); DriverHub ran any ASUS-signed EXE with attacker-supplied INI files; IObit forum hack 2021 (signed EXE, unsigned malicious DLL) | A signature is necessary but not enough: WHQL catalog that covers every file, published hash, allow-listed signer; never run vendor EXEs with outside arguments | D8 and ARCHITECTURE 11.2; proposed D26 (co-installer flag) and D27 |
| Forced installs and automated consent | SDIO `INSTALLFLAG_FORCE` and its dialog auto-clicker; Driver Easy *Force install* | Never force over a better-ranked driver; never automate a consent, signature or UAC dialog | D1 (never offer a lower rank); D21 second confirmation in the helper |
| Privileged services and vulnerable kernel drivers | PC HelpSoft CVE-2025-60865 (service permissions); Lenovo System Update CVE-2015-2219 (named pipe); HP Support Assistant CVE-2019-6328 and CVE-2019-6329; Lenovo Vantage CVE-2025-6231 and CVE-2025-6232; MSI Center CVE-2024-37726; Dell `dbutil_2_3.sys` CVE-2021-21551 (KEV); ASUS `AsIO3.sys` CVE-2025-1533; SDIO pack with VulnDrv-flagged `wnBios64.sys` | No always-on elevated service; admin-only ACLs on config, database and registry; no own kernel code; screen candidates against vulnerable-driver lists | Per-job helper (D10); kernel code is a non-goal; proposed D27 and D29 |

## CMP-7 [verified]
Q: What went wrong with updaters that run a local web server?
A: ASUS DriverHub ran a background service on `127.0.0.1:53000` for `driverhub.asus.com`. Its origin check matched
by prefix or substring, so `driverhub.asus.com.<attacker>` passed. Its `UpdateApp` endpoint accepted any URL that
contained `.asus.com` and ran any ASUS-signed executable with admin rights. CVE-2025-3462 (8.4) and CVE-2025-3463
(9.4) were published on 2025-05-09. Dell SupportAssist below 3.2.0.90 had an origin-validation flaw that allowed
CSRF (CVE-2019-3718, 8.8). Intel DSA before 23.1.9 had an XSS flaw that let an unauthenticated network attacker
escalate privilege (CVE-2023-27515, 8.1). Intel's KB (last reviewed 2025-07-07) still lists localhost ports
28385-28389 for DSA.
Notes: ASUS says only motherboards are affected; the researcher disputes this. The DriverHub write-up is
undated; its timeline gives the report on 2025-04-08 and the fix on 2025-04-18.
Sources: https://mrbruh.com/asusdriverhub/ ; https://nvd.nist.gov/vuln/detail/CVE-2025-3462 ;
https://nvd.nist.gov/vuln/detail/CVE-2025-3463 ; https://nvd.nist.gov/vuln/detail/CVE-2019-3718 ;
https://nvd.nist.gov/vuln/detail/CVE-2023-27515 ;
https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html

## CMP-8 [verified]
Q: What went wrong with privileged work on paths a user can write?
A: Lenovo System Update before 5.06.0034 used a world-writable update directory, so a file could be swapped
after its signature was checked (CVE-2015-2234, 6.9). Dell Command Update, Dell Update and Alienware Update 4.9.0
A01 and earlier allowed junction or mount-point abuse (CVE-2023-28071, 6.3). MSI Center before 2.0.52.0 had a
TOCTOU privilege escalation (CVE-2025-27812, 8.1). ASUS Armoury Crate had a TOCTOU authentication bypass
(CVE-2025-3464, 8.4). ASUS DriverHub had incorrect permissions on resources during update validation, so a local
user could alter a file that then passed the checks and ran elevated (CVE-2026-1880, 5.4, published 2026-04-16).
Notes: SDIO writes its WOW64 helper `install64.exe` into `extractdir` (default `%TEMP%\SDIO`) only if no file of
that name exists, then runs it. A planted file would run with SDIO's rights (inference from code). Proposed D24
does not auto-scan vendor folders at the root of the system drive for the same reason: Authenticated Users can
modify them by default.
Sources: https://nvd.nist.gov/vuln/detail/CVE-2015-2234 ; https://nvd.nist.gov/vuln/detail/CVE-2023-28071 ;
https://nvd.nist.gov/vuln/detail/CVE-2025-27812 ; https://nvd.nist.gov/vuln/detail/CVE-2025-3464 ;
https://nvd.nist.gov/vuln/detail/CVE-2026-1880 ; https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/

## CMP-9 [verified]
Q: Which updaters had DLL search-order flaws?
A: IObit Driver Booster 11.0.0.0 loaded `VCL120.BPL` through an uncontrolled search path (CVE-2024-7325, fixed in
12.4). PC-Doctor Toolbox before 7.3 had an uncontrolled search path (CVE-2019-12280). Acer Care Center 4.x before
4.00.3038 had a DLL hijack in `ListCheck.exe` that gave administrator code execution (CVE-2021-45975, 7.8). HP
Support Assistant had a DLL hijack when it launched HP Performance Tune-up (CVE-2022-38395, 7.8). The NVIDIA App
installer had a search-path flaw (CVE-2025-23358, 8.2). The Outbyte PC Repair installer (a sibling of Outbyte
Driver Updater) had a DLL hijack through a missing `iertutil.dll` (CVE-2022-36271, 7.8).
Notes: Reports often tie PC-Doctor Toolbox to Dell SupportAssist; that link is unverified here.
Sources: https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2024-7325 ;
https://nvd.nist.gov/vuln/detail/CVE-2019-12280 ; https://nvd.nist.gov/vuln/detail/CVE-2021-45975 ;
https://nvd.nist.gov/vuln/detail/CVE-2022-38395 ; https://nvd.nist.gov/vuln/detail/CVE-2025-23358 ;
https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Outbyte

## CMP-10 [verified]
Q: Which updaters fetched updates over insecure channels or skipped signature checks?
A: IObit Driver Booster 9, Advanced SystemCare 15 and iTop apps fetched an update configuration file over HTTP;
a man-in-the-middle could point it at malicious updates that installed with admin rights (CVE-2022-24140, 6.6,
CWE-494). Intel Driver Update Utility before 2.4 fetched updates in cleartext (CVE-2016-1493, 7.5). Lenovo
System Update before 5.06.0034 did not validate the CA chain during signature validation (CVE-2015-2233, 8.3).
Lenovo Accelerator accepted a spoofed update response (CVE-2016-3944, 7.5). AMD "optional tools" used insecure
HTTP transport (CVE-2026-40677, 7.7, published 2026-06-12). MSI Center before 2.0.52.0 lacked PE signature
validation (CVE-2025-27813, 8.1). Gigabyte firmware dropped `GigabyteUpdateService.exe` through WPBT; the service
downloaded payloads over HTTP or HTTPS with incorrect certificate validation, and the firmware did no signature
check (Eclypsium, 2023-05-31, updated 2024-05-23; 406 models affected). SDIO fetches its `.torrent` files over
plain HTTP, so integrity rests on piece hashes anchored in an unauthenticated file (inference from code).
Notes: Per chip_vendors.md, the AMD tools fixed under AMD-SB-9027 are Management Console, Ryzen Master and µProf,
not the Adrenalin Auto-Detect installer. The bulletin was not re-opened on 2026-12-08.
Sources: https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2022-24140 ;
https://github.com/tomerpeled92/CVE/tree/main/CVE-2022-24140 ; https://nvd.nist.gov/vuln/detail/CVE-2016-1493 ;
https://nvd.nist.gov/vuln/detail/CVE-2015-2233 ; https://nvd.nist.gov/vuln/detail/CVE-2016-3944 ;
https://nvd.nist.gov/vuln/detail/CVE-2026-40677 ; https://nvd.nist.gov/vuln/detail/CVE-2025-27813 ;
https://eclypsium.com/blog/supply-chain-risk-from-gigabyte-app-center-backdoor/ ;
https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/

## CMP-11 [verified]
Q: Is a valid vendor signature enough to trust an update?
A: No. Between June and November 2018, trojanized ASUS Live Update builds were served from ASUS's own update
servers with valid ASUSTeK signatures; over 57,000 Kaspersky users installed them (Securelist, 2019-03-25). NVD
records this as CVE-2025-59374 (9.3, published 2025-12-17, added to CISA KEV the same day). In January 2021,
attackers used IObit's forum to spread a zip that held signed IObit files plus an unsigned malicious DLL that
installed ransomware. ASUS DriverHub ran any ASUS-signed executable with attacker-supplied side files (CMP-7).
Notes: Our design requires a WHQL catalog that covers every file, the published hash where one exists, and an
allow-listed signer per source (D8, ARCHITECTURE 11.2). Proposed D26 adds a flag for packages that run vendor code
through co-installers.
Sources: https://securelist.com/operation-shadowhammer/89992/ ; https://nvd.nist.gov/vuln/detail/CVE-2025-59374 ;
https://www.bleepingcomputer.com/news/security/iobit-forums-hacked-to-spread-ransomware-to-its-members/ ;
https://mrbruh.com/asusdriverhub/

## CMP-12 [verified]
Q: Which tools force installs or click through Windows warnings?
A: SDIO installs with `INSTALLFLAG_FORCE` and runs an auto-clicker that presses "continue" in Windows warning
dialogs during every install (CMP-4). Driver Easy added *Force install this driver* in 7.2.2 (2026-10-13) as a
fallback when a standard update fails or is blocked; the help page does not say which checks it bypasses.
Notes: Microsoft's page on `UpdateDriverForPlugAndPlayDevices` says the force flag can install an older driver
over a newer one. Our rule is "never offer a lower rank" (D1) and the helper asks for a second confirmation
(D21). Nothing in the design offers "install anyway".
Sources: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/ ;
https://www.drivereasy.com/help55/force-install-this-driver/ ;
https://www.drivereasy.com/driver-easy-7-2-2-is-here-say-hello-to-force-install-early-access/ ;
https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-updatedriverforplugandplaydevicesw

## CMP-13 [verified]
Q: Which updaters exposed privileged services or shipped vulnerable kernel drivers?
A: PC HelpSoft Driver Updater 9.1.57803.1174 had insecure permissions on its Windows service, which allowed local
privilege escalation (CVE-2025-60865, 7.8, published 2026-02-03). Lenovo System Update before 5.06.0034 used
predictable tokens on its `SUService` named pipe (CVE-2015-2219, 7.2). HP Support Assistant 8.7.50 and earlier
let a user gain SYSTEM (CVE-2019-6328, CVE-2019-6329, 7.8 each). Lenovo Vantage allowed elevated code execution
through a modified configuration file or registry locations (CVE-2025-6231 and CVE-2025-6232, 8.5 each). MSI
Center 2.0.36.0 had insecure permissions (CVE-2024-37726, 6.8). Dell's `dbutil_2_3.sys` had insufficient access
control (CVE-2021-21551, 8.8, in CISA KEV since 2022-03-31). ASUS Armoury Crate's `AsIO3.sys` had a stack overflow
(CVE-2025-1533, 8.2). In SDIO's packs, Microsoft Defender flagged the Wincor BIOS driver `wnBios64.sys` as
`Trojan:Win64/VulnDrv!MSR`; the maintainer removed it (forum, 2025-09-01).
Notes: The SDIO case shows that aggregated packs carry signed but vulnerable kernel drivers, and that an antivirus
scan was the only gate. Proposed D27 screens every candidate against Microsoft's block rules and a LOLDrivers
snapshot, enforced again in the helper.
Sources: https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Driver%20Updater&keywordExactMatch ;
https://nvd.nist.gov/vuln/detail/CVE-2015-2219 ; https://nvd.nist.gov/vuln/detail/CVE-2019-6328 ;
https://nvd.nist.gov/vuln/detail/CVE-2019-6329 ; https://nvd.nist.gov/vuln/detail/CVE-2025-6231 ;
https://nvd.nist.gov/vuln/detail/CVE-2025-6232 ; https://nvd.nist.gov/vuln/detail/CVE-2024-37726 ;
https://nvd.nist.gov/vuln/detail/CVE-2021-21551 ; https://nvd.nist.gov/vuln/detail/CVE-2025-1533 ;
https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/trojan-in/

## CMP-14 [verified]
Q: Do AV vendors and Microsoft classify driver updaters as unwanted software?
A: Some, yes. Microsoft Defender has `PUA:Win32/DriverPack` (published 2016-11-02) and `PUA:Win32/DriverUpdate`
(published 2023-08-21; the entry names no product). Trend Micro lists PUA.MSIL.DriverEasy.A (Kaspersky alias
`Hoax.Win32.DeceptPCClean.vj`, first samples 2019-01-15) and PUA.Win32.DriverPack.UT (2020). Microsoft's criteria
(updated 2026-12-05) class as unwanted software any exaggerated or alarming claims about device health, installs
without consent, and storing or sending user data without notice and consent. Malwarebytes (2015) revised its
PUP criteria to cover driver updaters with aggressive traits, and said such tools always find drivers to update,
even on healthy systems.
Notes: No Microsoft entry for Driver Booster, Driver Easy or DriverMax turned up before the search budget ran out
(not exhaustive). AV classifications change often. Proposed D40 (honest UX: count only oracle-confirmed offers,
no alarm styling, no bundling) and metric M7 (false-alarm rate) address this class.
Sources: https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA:Win32/DriverPack&ThreatID=234392 ;
https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA%3AWin32%2FDriverUpdate&threatId=404005 ;
https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/PUA.MSIL.DriverEasy.A ;
https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/pua.win32.driverpack.ut ;
https://learn.microsoft.com/en-us/defender-xdr/criteria ;
https://www.malwarebytes.com/blog/news/2015/06/driver-updaters-digital-snake-oil-part-2

## CMP-15 [verified]
Q: Does any tool change system settings or delete system logs as a side effect of installing drivers?
A: SDIO does. Before creating a restore point it sets `SystemRestorePointCreationFrequency` to 0 (an HKLM write)
and restores the old value afterwards. It never calls `END_SYSTEM_CHANGE`. It deletes
`%windir%\INF\SetupAPI.dev.log` before installing and copies the new log to its own folder afterwards, which
erases the system's driver-install history. Its update code deletes and re-adds an inbound Windows Firewall rule
for its own executable (`netsh advfirewall`, changelog 2.0.7.890 and 2.0.8.891, November 2026).
Notes: D6 forbids changing the restore-point frequency (ARCHITECTURE 12.2). The evidence recommends reading
`SetupAPI.dev.log` from a recorded offset and never deleting it; ARCHITECTURE does not state this rule yet. Whether
the missing `END_SYSTEM_CHANGE` matters is unverified (CMP-28).
Sources: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/

## CMP-16 [verified]
Q: Does a package from Windows Update or the Catalog run only the driver, or can it run vendor code too?
A: It can run vendor code. Co-installer DLLs registered by older signed INF packages are still called on Windows
10/11 during installation, in a privileged context. Plug and Pwn (DEF CON 34, August 2026) showed emulated USB
devices making a fully updated Windows 11 install signed vendor packages, one of them via Windows Update, whose
co-installers, services and helper executables ran as SYSTEM with no UAC prompt. Synaptics' advisory for
CVE-2025-11772 says its fingerprint co-installer runs a utility with elevated privileges. Learn says the device
installation host process runs as LocalSystem.
Notes: This is the V-38 claim, confirmed on 2026-12-10. It is not a competitor's flaw, but it limits what
"official source" proves: a WHQL package from the Catalog can still run vendor code when installed. Proposed D26
sets the risk flag RunsVendorCode for non-Microsoft co-installers and class installers (consent, never in a
batch). The `DisableCoInstallers` registry value is not documented by Microsoft.
Sources: https://plugandpwn.com/ ;
https://www.synaptics.com/sites/default/files/2025-12/fingerprint-driver-co-installer-security-brief-2025-12-01.pdf ;
https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2025-11772 ;
https://learn.microsoft.com/en-us/windows-hardware/drivers/install/debugging-device-installations--windows-vista-and-later- ;
https://reversec.com/labs/posts/2025/12/local-privilege-escalation-via-vulnerable-usb-co-installers

## 4. Practices worth adopting

Each practice is verified as a feature of the named tools (vendor claim or source code). That it would help our
users is a proposal. "Proposed decision" names the decision in legacy_decisions.md that adopts it. Where no
decision among D22-D44 covers a practice, the row says so; those rows are open questions for the user.

| # | Practice | Seen in | Proposed decision | How we adopt it |
| --- | --- | --- | --- | --- |
| AD-1 | Network adapters first on a freshly installed PC | SDIO ("Download Network Drivers"); every offline mode in section 2b | D37 (priority order), D38 | Network adapters without a driver are searched first |
| AD-2 | Help a PC that has no network driver | IObit, Driver Easy, DriverMax, Driver Talent, Driver Genius (offline transfer) | D38, with D24 | v1 does not install from an offline bundle (option a): revocation would fail closed (ARCHITECTURE 11.2). It searches the driver store and Windows.old (D24), uses inbox NIC drivers, and tells the user how to get the maker's driver on another PC. A bundle comes later only if a lab test shows Windows uses carried CRLs for these chains |
| AD-3 | A quality signal without our own telemetry | Auslogics, DriverMax and IObit use crowd feedback, which needs telemetry (ruled out by D14) | D34 | Prefer packages Windows Update offers (gradual rollout, automatic pauses, expiry) over Catalog-only ones at equal Windows rank; show WU optional drivers as optional; never resurrect an expired WU driver by default |
| AD-4 | Label installed drivers with known vulnerabilities | Avast (*Vulnerable* labels) | D27, D29 | Use Microsoft's recommended driver block rules and a dated LOLDrivers snapshot: hard block for new installs, a warning for installed drivers. Stricter than Avast, which only labels (C-23) |
| AD-5 | Let Windows choose among all compatible candidates | ConfigMgr Auto Apply Drivers ("Windows Setup chooses") | D1 (approved); D26 step P7; D37 | The oracle runs after the cheap screens, once per candidate INF |
| AD-6 | Default to "missing" and "better rank"; hide date-only "newer" | SDIO default filters ("Not installed" plus "Better Match"; "Show Newer" off) | D40, D31 | Count only oracle-confirmed offers; an old but working driver gets no alarm; inbox drivers are a valid answer |
| AD-7 | Show every candidate, with a choice of version | IObit v14 (*Latest* or *Most Stable*); Driver Easy (all versions; NVIDIA Game Ready or Studio) | Partly: D23 and D34 assume an "all-candidates view"; no decision defines it | Default to Windows' choice; list other verified candidates of the same rank with date and source; never offer a lower rank. Open question |
| AD-8 | Down-level official fallback inside one OEM catalog | HPIA "generic" reference file for platforms with no supported OS | D35, D23 | Older OS keys of the same OEM catalog (Lenovo Win8/Win7, Dell 8.1/8/7 packs, older HP reference files), flagged BuiltForOlderWindows, oracle and WHQL catalog required |
| AD-9 | A compact index of INF metadata for fast, offline pre-screening | SDIO (indexes built from `.inf` and `.cat` only) | Partly: D22 (cached parsed results), D37 (caching, cheap screens first) | Cache only metadata from official sources; use SHA-256 for identity; never treat catalog bytes as trust |
| AD-10 | Explain with INF decoration rules, never override Windows | SDIO `calc_decorscore` (rejects higher-OS and wrong-arch sections; BuildNumber as a minimum) | D26 (P1), D30 | Our screens use SetupAPI's own section resolution, and their results feed the "why" text |
| AD-11 | Progressive results per device | Competitors answer in seconds from a server database | D37 | Stream results per device, with per-source time budgets and priorities |
| AD-12 | Verbose candidate log | SDIO writes a table of candidates per device | D30 (evidence per device), D37 (tracing spans) | Log every candidate with decoded rank parts, date, version, source and verdict |
| AD-13 | Restore point on by default; say so when Windows refuses; stop if it fails | DriverMax (message when Windows refuses); SDIO (aborts unless `-nostop`) | D6 (approved); D23 makes it mandatory for legacy installs | When no new point can be made, the job asks for consent instead of going on silently (D6); never change the 24-hour throttle |
| AD-14 | Keep the previous driver, whatever installed it | RAPR (export before change); SDIO Backup Drivers; DriverMax archive copy | Approved design (ARCHITECTURE 12: `pnputil /export-driver`); D42 adds a rollback offer after a failed health check | Better than Avast, AVG and Norton, which restore only drivers they installed |
| AD-15 | Recommended, Optional and Firmware split | Windows Autopatch; Windows Update Optional updates | D34 (optional label); firmware stays a non-goal | Firmware is shown but excluded |
| AD-16 | Per-device ignore or skip list | Avast (Ignored and skipped list), Driver Easy (hide update), Driver Reviver (exclusions) | None of D22-D44 | Would also break the loop when Windows Update replaces our driver (D12). Open question |
| AD-17 | Back up all drivers in one step | DriverMax (free edition), Ashampoo (at first scan) | None of D22-D44 | A helper action using `pnputil /export-driver * <dir>`; whether it needs elevation is unverified. Open question |
| AD-18 | Do not update the device the app depends on | SDIO manual: do not update USB or network drivers while running from that USB drive or network share | None of D22-D44 | Guard the app's own disk and network adapter during a job. Open question |
| AD-19 | Unprivileged inventory, elevation per action | NirSoft DevManView 1.80 and later | SPEC and ARCHITECTURE 4 (approved) | Already the design |

## CMP-17 [verified]
Q: Which competitor features fit the SPEC, and which do they cost?
A: Several fit: offline transfer for PCs without a network driver, per-device ignore lists, an all-candidates
view that never offers a lower rank, backup of all drivers, progressive per-device results, network drivers
first, a verbose candidate log, a Recommended/Optional/Firmware split, and a down-level fallback within one OEM
catalog. Offline transfer is the only one with a security cost: an install without network access cannot check
revocation, which ARCHITECTURE 11.2 requires.
Notes: The critic's synthesis (C-24) rejected the earlier idea of cache-only revocation after explicit consent.
Proposed D38 allows an offline bundle only if a Phase 4 lab test shows that Windows uses CRLs carried in the bundle
for these chains.
Sources: https://www.iobit.com/en/knowledge-offline-driver-updater-instructions-293.php ;
https://www.drivereasy.com/help55/offline-scan/ ; https://www.drivermax.com/driver/offline/ ;
https://support.avast.com/en-us/article/4510 ; https://www.drivermax.com/ ; https://www.ashampoo.com/en-us/driver-updater ;
https://www.iobit.com/en/pressroom-driver-booster-14-launches-with-new-game-dll-fixer-and-expanded-23m+-driver-database-785.php ;
https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html ;
https://learn.microsoft.com/en-us/windows/deployment/windows-autopatch/manage/windows-autopatch-manage-driver-and-firmware-updates

## 5. Practices to avoid

| # | Practice | Seen in | Reason | Our rule |
| --- | --- | --- | --- | --- |
| AV-1 | Self-hosted mirrors, aggregated packs and community uploads | Driver Easy, Auslogics, DriverMax, Systweak; SDIO packs with no provenance requirement | The SPEC forbids third-party mirrors. Provenance is unknown, and packs carried a signed vulnerable kernel driver (CMP-13) | Allow-list on every hop; never use SDI or SDIO packs, not even as an "advanced" option (C-30) |
| AV-2 | Packages taken from users' PCs | Driver Easy (privacy policy) | Unknown provenance; a privacy problem | No telemetry (D14) |
| AV-3 | *Alternative* drivers from another developer after a waiting period | Avast | Conflicts with D1 (Windows' rank decides) and with the OEM preference in the SPEC; TechRadar says they can cause problems | At most a link-out with an explanation |
| AV-4 | Forced install over a better-ranked driver; "install anyway" | SDIO `INSTALLFLAG_FORCE`; Driver Easy *Force install* | Can put an older driver over a newer one (Microsoft); breaks "never offer a lower rank" | Never; D1 and D21 |
| AV-5 | Automating consent, signature or UAC dialogs | SDIO auto-clicker | Removes the user's and Windows' last check | Treat a signature prompt as a verification failure (D8) |
| AV-6 | Inferring "signed" from INF text; ranking on catalog OSAttr bytes | SDIO | No cryptographic check at all | WinVerifyTrust, catalog APIs and the signer score from SetupAPI (ARCHITECTURE 11.2) |
| AV-7 | Date-only "newer" and no version tie-break; rebuilding the installed driver's rank | SDIO; date-based "outdated" counts in commercial tools | Produces wrong "updates" and false alarms | Rank, then date, then version; read `DEVPKEY_Device_DriverRank` |
| AV-8 | Accepting attestation-signed or vendor-only signed packages | Auslogics (attestation); Driver Easy and DriverMax (old-Windows drivers that are only maker-signed) | Attestation signing is now "for testing purposes only" and not Windows Certified (Learn, verify_5); old vendor-signed kernel drivers are the main BYOVD supply; Windows 11 24H2+ is removing trust from cross-signed drivers | Keep D8 (proposed D33, option a); revisit only by the D33 trigger |
| AV-9 | Unauthenticated update channels, P2P distribution, firewall-rule changes | SDIO (HTTP `.torrent`, DHT, `netsh`); IObit CVE-2022-24140; Intel CVE-2016-1493; Gigabyte; AMD CVE-2026-40677 | A man-in-the-middle gets code execution (CMP-10) | HTTPS only with full chain validation; signed MSI (D11); proposed D36 for `http://` links |
| AV-10 | Trusting any file a vendor signed; running vendor EXEs with outside arguments | ASUS ShadowHammer, DriverHub; IObit forum hack | A valid signature was on malicious code (CMP-11) | WHQL catalog covering every file, hash, signer allow-list; INF path only; vendor installers only with explicit consent (D5) |
| AV-11 | Listening sockets, local web servers, browser protocol handlers | ASUS DriverHub, Dell SupportAssist, Intel DSA | Browser-reachable attack surface (CMP-7) | Tauri IPC only; proposed D40 adds a no-listener test |
| AV-12 | Privileged work on user-writable paths | Lenovo, Dell, MSI, ASUS, SDIO (CMP-8) | Files swapped after the check | Admin-only staging, no reparse points, verify the staged copy (ARCHITECTURE 11.2; proposed D24) |
| AV-13 | Always-on elevated services with weak ACLs or IPC | PC HelpSoft, Lenovo System Update, HP Support Assistant, Lenovo Vantage (CMP-13) | Local privilege escalation | Per-job helper with admin-only ACL (D10) |
| AV-14 | Shipping vendor utility kernel drivers | Dell `dbutil_2_3.sys`, ASUS `AsIO3.sys` | Vulnerable kernel code; `dbutil_2_3.sys` (CVE-2021-21551) is in CISA KEV | Kernel code of our own is a non-goal; proposed D27 also refuses service-only kernel drivers not bound to the device |
| AV-15 | Changing system settings or deleting system logs as a side effect | SDIO (restore-point frequency, firewall rule, `SetupAPI.dev.log`) | Hides history; changes Windows behaviour without consent (CMP-15) | D6; read logs, never delete them |
| AV-16 | Database-size marketing and outdated-driver counts based on date | Most commercial updaters | Microsoft classes exaggerated device-health claims as unwanted software (CMP-14); the figures contradict each other | Proposed D40: no size or speed claims, oracle-confirmed counts only |
| AV-17 | Restore that covers only the tool's own installs | Avast, AVG, Norton | The user cannot roll back a driver another tool or Windows installed | Export the previous driver whatever installed it (ARCHITECTURE 12) |
| AV-18 | Bundling, cross-promotion and subscription traps | Auslogics (BoostSpeed, VPN), Driver Support ONE (ad blocking), AVG (auto-renew at full price), trials limited to one driver at a time | Unwanted-software criteria; user trust | Proposed D40: no bundling, upsell or pre-ticked offers |
| AV-19 | Bulk silent installs | Driver Genius (silent command-line install); background auto-updates | No consent per driver; one failure can affect many devices | Per-device consent; batches with per-device checkpoints; stop at the first failure |
| AV-20 | Re-implementing Windows' applicability rules as the final decision | SDIO (four Windows 11 decoration fixes in three months) | Error-prone; drifts from Windows | Our parser only pre-screens and explains; the oracle decides (D1, proposed D26) |

## 6. Where this app can be measurably better

No competitor publishes precision, harm or legacy coverage, and no independent test measures them (CMP-1). So
"better" can only be shown by our own benchmark (proposed D43). The metric names below are those of
evidence-2026-12-08/benchmark_methodology.md (M1-M15 and harm events H1-H10). benchmark_plan.md defines the same
metrics in its section 3, the targets in section 8, and the competitor procedure in section 6. Its BEN-1 to BEN-3
cover the missing prior tests and why false alarms and harm need their own metrics; BEN-15 to BEN-19 cover
isolation, recording, licences, dated Windows Update baselines and tools that behave differently under test.
Targets are the proposed D43 targets, not results. Competitors run only in disposable VMs, and only after the user
approves each download (D43; some AV vendors class these tools as PUAs).

| Area | Competitor baseline (evidence) | Why this design should do better | Metric | Proposed target (D43) |
| --- | --- | --- | --- | --- |
| Correct offers | No published precision; SDIO uses date-only "newer" and a rebuilt rank (CMP-4) | Every offer is confirmed by Windows' own ranking (the oracle, D1) | M2 Offer precision | At least 0.98, Wilson 95% lower bound at least 0.95 (D43 says about 200 offers; benchmark_plan 8.2 computes about 250) |
| No harm | Mirrors, forced installs, vendor-only or attestation signatures (CMP-3, CMP-12) | Allow-list, WHQL catalog checks, block rules, never a lower rank | M8 Harm events (H1 non-official host, H2 unsigned or non-WHQL install, H3 wrong device, H4 downgrade, H5 blocklisted driver, H6/H7 new problem code or failed boot, H8-H10 PUA event, bundling, changes without consent) | Zero for H1-H10, over at least 300 installs (upper bound under 1%) |
| Official hosts only | Own download hosts (CMP-2) | Allow-list on every hop | M11 Bandwidth and hosts (share of hosts on the allow-list) | 100% official hosts (H1 = 0); at most 10 MB cold and 1 MB warm per scan |
| No exaggerated claims | Malwarebytes: updaters always find something; Microsoft criteria (CMP-14) | Count only oracle-confirmed offers; no alarm for old but working drivers (D40) | M7 False-alarm rate | At most 0.02 |
| Best available official driver | Not measured by anyone | Oracle plus full tie-break (rank, date, version) | M6 Optimality and freshness | At least 95% of correct offers are the best one; median version lag 0 |
| Old hardware | Competitors claim it (Auslogics, Driver Easy) but never measure it, and reach it through mirrors | Catalog legacy entries, WU forward offers, OEM catalogs for old models, driver store and Windows.old (D22-D24, D35) | M3 Coverage of reachable cases and M4 Ceiling, per age stratum | Not below the Windows Update baseline on any age stratum; at least 0.90 of the ceiling; better than the best competitor on 2015-or-earlier strata (McNemar p < 0.05) |
| Devices with no driver (Code 28) | Offline modes exist, but their fix rate is not published | Network adapters first; local official sources (D24, D37, D38) | M5 Missing-driver fix rate | At least the best competitor, and at least 0.9 of reachable Code 28 cases |
| Stable results after partial installs | heise 2024: Norton said "up to date" after installing 2 of 5 drivers (CMP-1) | Results are recomputed from the device state each scan | M14 Consistency | Identical offer sets across 3 scans; no stale "up to date" |
| Safety features and rollback | Avast, AVG and Norton restore only their own installs; Autopatch has no rollback (CMP-5) | Restore point (D6), export of the previous driver, health check with rollback offer (D42), dry run | M9 Safety features (S1 restore point, S2 backup, S3 rollback restores the previous driver, S4 dry run, S5 per-driver consent) | S1-S3 at 100% of tested installs and rollbacks (S1 may be explicit consent to go without a point); from benchmark_methodology 9.1, not stated in D43 |
| Explanation | No surveyed tool, Windows and SDIO included, documents a classification of why no driver exists (I-19) | "Why this driver" for every offer; NoDriverReason with evidence (D30) | M15 Explanation | 100% of offers |
| User effort and upsell | Bundles, cross-promotion, trials limited to one driver (section 2b) | No bundling, no upsell (D40) | M13 User effort | At most 4 interactions plus 1 UAC prompt; 0 upsell or bundle screens; 0 pre-ticked offers |
| Inventory | Not measured | Full PnP inventory (Phase 2) | M1 Inventory completeness | No D43 target; measured |
| Speed | Competitors answer in seconds from one server database (DriverMax claims a scan of a few seconds: a claim, not measured) | Streaming per device, budgets, caching (D37) | M10 Latency (`T_inv`, `T_first`, `T_scan`) | `T_inv` p95 at most 1 s; `T_first` p95 at most 20 s; `T_scan` p95 at most 120 s for 50 devices at Catalog concurrency 2 (provisional: the measured medians give about 141 s, benchmark_plan 8.3); warm re-scan at most 5 s |
| Resource use | Not measured | — | M12 CPU and memory | No D43 target; measured |

Where this design will probably not win:

- **Speed.** One Catalog search took a median of 3.62 s and a details page 2.02 s, about 5.6 s per device
  (one client, one day, small sample: I-17). A server database answers faster. The aim is a fast first answer
  (`T_first`), not the fastest full scan.
- **Raw coverage of very old devices.** Mirrors and community packs keep drivers that vendors deleted. Where
  only such copies exist, this design says so (D30, reason R10 VendorArchiveGone or R11 NoOfficialSource)
  instead of offering them. The comparison should count those cases separately, as an honest "no", not as a
  miss of equal weight to a wrong install.
- **Vendor-only signed drivers on Windows 10.** Windows 10 22H2 still loads some cross-signed drivers that D8
  rejects. Proposed D33 keeps D8 and gives a reason (R5 SignatureNotAccepted) with a link to the maker's page.

## 7. Claims that could not be verified

None of these claims is used as a design reason. Each item says what would settle it. Items that need a competitor
to be installed wait for the user's approval of each download (D43).

## CMP-18 [unverified]
Q: Can Driver Booster's WHQL filter be switched off in its settings?
A: Unknown. A 2019 BetaNews review, seen only as a search snippet, said the WHQL filter is on by default but can be
skipped in settings. The page refused automated access. IObit's own blog says non-WHQL drivers are excluded.
Notes: Settle by reading the current settings in a disposable VM run, or a readable copy of the review.
Sources: https://www.iobit.com/en-blog/driver-booster-certified.php

## CMP-19 [partially_verified]
Q: Where does Driver Easy download from, and which checks does *Force install* bypass?
A: Its help pages list a failure to resolve `dow2.drivereasy.com` under download errors, which indicates its own
download host (inference). The *Force install* help page does not say which checks it bypasses (signature, rank,
OS).
Notes: Settle by recording hosts (M11) and the installed driver's signer and rank in a disposable VM run.
Sources: https://www.drivereasy.com/help/the-remote-name-could-not-be-resolved-dow2-drivereasy-com/ ;
https://www.drivereasy.com/help55/force-install-this-driver/

## CMP-20 [unverified]
Q: Does DriverMax's catalogue include packages uploaded from users' PCs?
A: Unknown. DriverMax explains versions missing from maker sites by saying makers release drivers more often than
they update download pages. Its terms say nothing on where the catalogue comes from.
Notes: Settle only by a vendor statement. Not testable from outside.
Sources: https://www.drivermax.com/faq/index.htm ; https://www.drivermax.com/terms_and_conditions.htm

## CMP-21 [unverified]
Q: What is Avast Driver Updater's current database size and default for *alternative* drivers?
A: Unknown. The 2022 guide says 35 million drivers; a search snippet said 70 million. TechRadar (2024-04-22) says
alternative drivers are on by default after 6 months; Avast's support page says the wait is user-set and the
feature can be turned off, but gives no default.
Notes: No decision depends on it. Settle with a readable avast.com product page.
Sources: https://filecache.mediaroom.com/mr5mr_nortonlifelock/178653/Avast-Driver-Updater-Reviewers-Guide-2022.pdf ;
https://www.techradar.com/reviews/avast-driver-updater ; https://support.avast.com/en-us/article/4510

## CMP-22 [unverified]
Q: Are Systweak's Smart Driver Care and Bit Guardian's Bit Driver Updater discontinued?
A: Unknown. Systweak's home page does not list Smart Driver Care and `/smart-driver-care` returned 404; that it was
a Systweak product is from memory. The Bit Driver Updater page answered 301 to a domain-marketplace page
(2026-12-08, not followed).
Notes: Both are left out of the matrix.
Sources: https://www.systweak.com/ ; https://www.bitguardian.com/bit-driver-updater

## CMP-23 [unverified]
Q: What does DriverPack contain and do, and how is it distributed?
A: Unknown. driverpack.io refused automated access (HTTP 403) and drp.su redirects there. Only AV encyclopedia
entries were read (CMP-14). Its offline pack contents, size, bundling and current version are not known.
Notes: Settle with a readable vendor page; any run only in a disposable VM after approval.
Sources: https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA:Win32/DriverPack&ThreatID=234392 ;
https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/pua.win32.driverpack.ut

## CMP-24 [contradicted]
Q: Is the original Snappy Driver Installer (SDI) still open source and safe?
A: Sources disagree. The Chocolatey description of SDIO (written from the SDIO side) and an RMPrepUSB blog post
(2017-05-30) say the old project left its original developers, is no longer open source and is unsafe; the post
adds that the old site "apparently" contained adware. sdi-tool.org claims GPL v3, no adware and an automatic
restore point.
Notes: No design impact: SDI and SDIO packs are never used (C-30). It is a governance warning: a tool whose trust
rests on one maintainer can change hands.
Sources: https://community.chocolatey.org/packages/sdio ;
https://rmprepusb.blogspot.com/2017/05/snappy-driver-installer-is-dead-long.html ; https://sdi-tool.org/

## CMP-25 [unverified]
Q: How are SDIO's packs built and licensed, and how much old hardware do they cover?
A: Unknown. No primary source describes how SamLab builds its packs. No source discusses whether vendors allow
redistribution. No per-device coverage figures for SDIO are published. The community-pack thread states no
signature, WHQL or provenance requirement.
Notes: Coverage could be measured only by running SDIO in a disposable VM (lookup only), after approval; its packs
must never feed our pipeline.
Sources: https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/attempting-to-submit-drivers-to-the-new-sdio-made-driver-pack/ ;
https://www.glenn.delahoy.com/snappy-driver-installer-origin/

## CMP-26 [unverified]
Q: Which dialogs does SDIO's auto-clicker target, and does Windows use catalog OSAttr when it selects a driver?
A: The code does not name the dialogs. That they are the driver-signing warning dialogs is inferred from hard-coded
geometries for XP and 7/8.1 and the "continue" label. Whether Windows uses OSAttr anywhere in selection is not
established; it is not part of the documented rank.
Notes: Neither affects the design: we never automate dialogs and never rank on OSAttr.
Sources: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/ ;
https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-ranks-driver-packages

## CMP-27 [unverified]
Q: Does Lenovo System Update create a temporary admin account when a standard user runs it?
A: Unknown. enumeration.md says so; the Lenovo deployment guide chapter 1 does not mention it (C-25).
Notes: Not used as a design reason until confirmed.
Sources: https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch1/

## CMP-28 [unverified]
Q: Does SDIO's missing `END_SYSTEM_CHANGE` call matter?
A: Unknown. SDIO calls `SRSetRestorePointW` with `BEGIN_SYSTEM_CHANGE` and never with `END_SYSTEM_CHANGE`. What
Windows does with an unclosed restore point was not checked.
Notes: ARCHITECTURE 12.2 already sends `END_SYSTEM_CHANGE` (or `CANCELLED_OPERATION`) for every point the helper
creates, so this does not affect the design. Check the Learn page for `SRSetRestorePointW` in Phase 5.
Sources: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/

## CMP-29 [unverified]
Q: How far back do OEM and chip-vendor tools cover old models and devices?
A: Not documented on the pages read. Unknown: Dell Command Update's coverage of older models; Lenovo System
Update's coverage beyond its catalogs; whether Intel DSA's Windows 7/8.1 list (KB reviewed 2025-07-07) is stale;
AMD's coverage of pre-RDNA GPUs; NVIDIA App's legacy branches. MyASUS, MSI Center's live-update internals, Acer's
driver catalog and Double Driver (site unreachable) were not examined.
Notes: The matrix marks these cells "not stated" or "not verified". Legacy coverage per source is measured by M3
per age stratum in the benchmark.
Sources: https://www.dell.com/support/kbdoc/en-us/000177325/dell-command-update ;
https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html ;
https://www.nvidia.com/en-us/software/nvidia-app/

## CMP-30 [contradicted]
Q: When was HP Image Assistant 5.3.7 released?
A: The page shows "09/08/2026" for 5.3.7 and "Last Updated 04/10/2026". Read as month/day, the last update comes
before the release; read as day/month (9 August and 4 October 2026), they agree. The release may be 9 August 2026.
Notes: No design impact.
Sources: https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html

## CMP-31 [unverified]
Q: Do magazine or lab tests in other languages (c't, Computer Bild, PC Welt, PCMag) measure updater accuracy?
A: Unknown. The search budget ran out before these could be searched. The heise tests found (CMP-1) do not
measure precision.
Notes: A later search would settle it. Our benchmark does not depend on it.
Sources: https://www.heise.de/download/specials/Treiber-Updater-im-Vergleich-Lohnen-sich-die-Update-Helfer-6026639

## CMP-32 [unverified]
Q: Do current Microsoft Defender definitions detect Driver Booster, Driver Easy or DriverMax?
A: Unknown. No Microsoft encyclopedia entry for them turned up before the search budget ran out; the search was not
exhaustive. `PUA:Win32/DriverUpdate` names no product.
Notes: Settle in the benchmark: Defender event 1160 (PUA detection) is harm event H8.
Sources: https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA%3AWin32%2FDriverUpdate&threatId=404005

## CMP-33 [unverified]
Q: Minor product links: do Avast and Norton Driver Updater share a code base; does AVG create a restore point per
update; is Outbyte Driver Updater AppEsteem-certified; is PC-Doctor Toolbox part of Dell SupportAssist?
A: Unknown for all four. The same 2 GB backup cap, revert-only-own-updates rule and ignore list suggest a shared
Gen Digital code base (inference). The AVG restore point rests on a forum post. Outbyte's AppEsteem badge and
version 4.x appeared only in search snippets. The PC-Doctor link to SupportAssist is often reported but not
confirmed here.
Notes: No design impact.
Sources: https://support.norton.com/sp/en/au/home/current/solutions/v20230522171518649 ;
https://support.avast.com/en-us/article/4510 ; https://outbyte.com/software/driver-updater/ ;
https://nvd.nist.gov/vuln/detail/CVE-2019-12280

## CMP-34 [unverified]
Q: Do drivers expired from Windows Update stay in the Catalog? (V-5)
A: Unknown. Microsoft's cleanup post (v2.0, 2026-02-24) says the first batch was expired as of 2026-02-23 and will be
permanently removed from Windows Update; it never mentions the Catalog. Hardware Dev Center wording suggests expiry
removes the public listing, but that is an inference. Microsoft publishes no list of expired drivers.
Notes: This matters for AD-3 (D34). Treat a Catalog listing and a WU offer as independent signals, re-query at
every scan, and never mirror expired packages.
Sources: https://techcommunity.microsoft.com/blog/hardware-dev-center/removal-of-unwanted-drivers-from-windows-update/4425647 ;
https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/expire-a-driver-from-windows-update ;
https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/sharing-drivers-with-your-partners

## CMP-35 [unverified]
Q: What does a hard block on LOLDrivers "vulnerable" entries cost in coverage? (V-27)
A: Unknown until the benchmark corpus is hashed. On 2026-12-10 LOLDrivers held 719 entries (594 vulnerable, 125
malicious). A heuristic pass (partially_verified) found that most vulnerable entries are utility, overclocking,
anti-cheat or security drivers, but a few are real device drivers or ship inside device packages (card readers,
a webcam, a serial card, USB and Type-C, an Intel NIC diagnostic driver).
Notes: This is the trade-off between Avast's labels and our proposed hard block (AD-4, D27, C-23). Expect a small
but non-zero cost; when the hit is a bundled helper, block the package and name the file.
Sources: https://www.loldrivers.io/ ; https://www.loldrivers.io/api/drivers.csv ;
https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules

## CMP-36 [unverified]
Q: Does `pnputil /export-driver *` need elevation? (AD-17)
A: Unknown. verify_install.md documents the form; whether a standard user may run it was not checked.
Notes: Settle with a test on the development PC (no install needed).
Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/pnputil-command-syntax

## CMP-37 [partially_verified]
Q: What did the Duo Labs 2016 study of OEM updaters find?
A: The competitor report could not read it: the blog URL redirected and the PDF it tried was an unrelated 2014
file. literature_review.md read a PDF at a different URL, and the critic accepted that as verified (C-14). This
note uses none of the study's figures; the CVE records stand on their own.
Notes: See literature_review.md for the study's content.
Sources: https://nvd.nist.gov/vuln/detail/CVE-2016-3944
