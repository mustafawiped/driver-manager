# competitors_commercial: commercial and freeware Windows driver updaters

Researched 2026-12-08 for Driver Manager (Tauri 2 + Rust + React, Windows 10/11 x64).
Builds on `docs/research/*.md` (2026-12-07) and `docs/ARCHITECTURE.md` (D1-D21, sections 9-12). None of the
2026-12-07 notes covered competing products, so everything here is new; section 8 lists where the current
design is missing something that this survey exposes.

Status tags: **verified** = confirmed in a primary source I opened (vendor page or document, Microsoft Learn or
blog, NVD record, AV vendor encyclopedia, regulator); **partially_verified** = part of the claim confirmed, or it
rests on an inference from a primary page, or only on a reputable secondary source; **unverified** = not
confirmed; **contradicted** = sources disagree (both named). Every figure a vendor states about itself
(database size, speed, "official sources", WHQL) is a **vendor claim**: it is verified only in the sense that
the vendor says so on the page cited, not that it is true.

## 0. Method and limits

- Read only HTML, JSON and text pages, plus one vendor PDF (the Avast Driver Updater Reviewer's Guide 2022
  from Gen Digital's press server), converted to text locally. No executables, archives, installers or
  driver packages were downloaded, installed or run. No hardware IDs of this machine were sent anywhere.
- CVE coverage: NVD CVE API 2.0 keyword and exact-phrase queries (`services.nvd.nist.gov/rest/json/cves/2.0`)
  for each product or vendor name, then the full record of each hit.
- **Search budget:** the shared WebSearch budget for this run ran out after about 14 searches, early in the
  work. After that I used only direct fetches of official URLs I already had, and links found inside pages I
  had opened; I did not work around the limit. This mostly limited the search for **independent tests**
  (section 4.4): a follow-up session with search access should repeat that part.
- Sites that refused the fetcher (HTTP 403): `www.avast.com`, `www.avg.com`, `us.norton.com`,
  `www.ccleaner.com` (all Gen Digital), `driverpack.io` (and `drp.su`, which redirects there), `betanews.com`,
  `www.softpedia.com`. Gen Digital products were covered through their support sites, the 2022 reviewer's
  guide and TechRadar reviews instead. AppEsteem's certification checklist and Deceptor list are
  JavaScript-rendered and returned no content.

## 1. Summary

1. **No commercial updater documents an official-domains-only download path.** Every product sells access to
   its own driver database (vendor-claimed sizes from 0.4 million to 60 million drivers). Driver Easy says it
   collects drivers from about 100 manufacturer websites, and its help pages name its own download host;
   DriverMax says its catalogue holds versions that never appeared on manufacturer download pages; Avast
   offers *alternative* drivers from other developers when the device's own vendor has not published one for
   a while. None of the pages I opened shows the user the original vendor URL or a published hash. Our spec's
   rule (official domains only, never mirrors) is therefore a real differentiator, but it also costs coverage
   for legacy hardware, because that coverage is exactly what the mirrors provide.
2. **Legacy-hardware coverage is claimed but never measured.** Only Auslogics (older hardware works even with
   the free edition) and Driver Easy (older hardware is often not Microsoft-certified, so it installs WHQL
   drivers on Windows 7/8/Vista only when available) say anything specific. No vendor publishes coverage by
   device age, and the database-size figures contradict each other even within one vendor (IObit: 1 million,
   19 million and 23 million on different pages; Systweak: thousands, 7 million and 14 million).
3. **Matching is mostly undocumented.** The best-documented competitor is DriverMax: hardware and compatible
   IDs first, then driver date, declared OS and how the driver behaved on other users' machines, and it says
   it rejects versions that Windows would refuse. IObit 14 (September 2026) adds a choice between *Latest* and
   *Most Stable*. Our design's SetupAPI ranking oracle (D1, 10.3) is stricter than anything a competitor
   documents.
4. **Verification claims are weak and vary.** IObit, Systweak and Driver Easy (Windows 10/11 only) claim
   WHQL-only installs; Auslogics accepts WHQL or attestation-signed; DriverMax checks signatures but says only
   *most* of its packages are manufacturer-signed; Avast scans packages with its antivirus engine. Driver Easy
   added a *Force install* function in October 2026 for updates that fail or are blocked. None documents
   catalog-membership checks or hash pinning.
5. **They do several things our design does not:** an offline workflow for PCs without a working network
   driver (IObit, Driver Easy, DriverMax, Driver Talent, Driver Genius); crowd feedback that marks bad drivers
   (Auslogics, DriverMax, IObit); labels for drivers with known vulnerabilities (Avast); per-device ignore or
   skip lists; a choice among several versions; restore points on by default; and one-click backup of all
   drivers.
6. **Security record:** IObit Driver Booster has three CVEs, including CVE-2022-24140 (Driver Booster 9 and
   other IObit apps fetched update configuration over HTTP, so a man-in-the-middle could get code run with
   admin rights). Avanquest's PC HelpSoft Driver Updater has a 2026 local privilege-escalation CVE through its
   service. IObit's forum was hacked in January 2021 to spread ransomware inside signed IObit packages.
7. **AV status:** Microsoft Defender has PUA detections named `PUA:Win32/DriverPack` (2016) and
   `PUA:Win32/DriverUpdate` (2023, product not named). Trend Micro lists Driver Easy (Kaspersky alias
   `Hoax.Win32.DeceptPCClean`) and DriverPack (Kaspersky `HEUR:Downloader.Win32.DriverPack.gen`) as PUAs.
   Microsoft's current criteria (updated 2026-12-05) class exaggerated or alarming claims about device health,
   and installs without consent, as unwanted software.
8. **Independent tests:** I found no magazine, lab or academic test that measured the accuracy of driver
   updaters (wrong, older or unneeded drivers) in this session; the reviews found describe no method, and the
   magazine coverage Driver Easy lists is covermount promotion. The one peer-reviewed measurement study found
   (Kotzias et al., USENIX Security 2016) shows two of these vendors (Systweak, IObit) among the top
   pay-per-install advertisers of potentially unwanted programs. This gap is the reason our own comparison
   needs a reproducible protocol (section 7, DI-12).

## 2. Comparison tables

### 2.1 Sources, legacy coverage, matching, verification (vendor claims unless marked)

| Product (vendor) | Driver source | Official domains only? | Legacy coverage claim | Matching | Verification |
| --- | --- | --- | --- | --- | --- |
| Driver Booster 14 (IObit) | Own online database; IObit lists hardware makers, PC brands and the Microsoft Update Catalog as sources; 1,200+ brands (product page) or 2,600+ providers (blog) | No: served from IObit's database | Product page: Windows 7 to 11; its own FAQ says down to XP (contradicted); no device-age claim | Undocumented; v14 shows *Latest* and *Most Stable* versions | Claims WHQL plus IObit security scan, and that non-WHQL drivers are excluded; a third-party claim that the WHQL filter can be switched off is unverified |
| Driver Easy 7.3 (Easeware) | Drivers collected from about 100 manufacturer websites, tested, and served from Driver Easy's own download host (inferred from its help pages) | No | Says older hardware is often not Microsoft-certified; tests on Windows 7 | Undocumented; lists all versions; NVIDIA Game Ready or Studio preference | Windows 10/11: only Certified for Windows; Windows 7/8/Vista: WHQL if available; filters drivers antivirus tools would flag; *Force install* added Oct 2026 |
| DriverMax 18 (Innovative Solutions) | Own catalogue of 2.3 million+ devices; includes versions not on manufacturer download pages | No | Windows 7 and 8.x install methods; no device-age claim | Hardware and compatible IDs, then date, declared OS and behaviour on other users' machines; rejects versions Windows would refuse | Threat scan plus signature check; signed status shown; says *most* packages are manufacturer-signed |
| Avast Driver Updater (Gen Digital) | Avast database: 35 million drivers (2022 guide); *alternative* drivers from other developers when the vendor has not updated for a while (default 6 months per TechRadar) | No | Alternative drivers are its legacy answer; no metric | Compatibility check; drivers approved for the Windows version | Packages scanned against Avast's malware database; *Vulnerable* labels |
| AVG Driver Updater (Gen Digital) | 50 million drivers from 1,300+ brands (TechRadar 2024) | No | None stated | Undocumented | Not stated (TechRadar calls it almost identical to Avast's) |
| Norton Driver Updater (Gen Digital) | Not stated in the support article opened | Unknown | None stated | Undocumented | *Issue detected* label; nothing else documented |
| Outbyte Driver Updater (Outbyte Computing) | Official drivers only, from official sources | Claimed; hosting not stated | None stated | Recommended updates by system configuration | Not stated |
| Auslogics Driver Updater 2.1 | Own database: 60 million+ drivers, 20 TB, 20,880 vendors | No | Says it brings older hardware back to life, even in the free edition | Picks the right version per device; throughput claim of 837,000 matches per hour | Each driver WHQL **or attestation-signed**; crowd reports mark faulty drivers |
| Ashampoo Driver Updater | 400,000+ drivers, 150,000+ devices; verified drivers from official manufacturers | Claimed; hosting not stated | None stated | Compares against its database | Enhanced verification and recovery routines (undefined) |
| Driver Reviver (ReviverSoft, Corel) | Original manufacturer drivers; contrasts itself with tools that gather drivers from the internet | Claimed; hosting not stated | None stated | Accurate detection (no method) | AppEsteem-certified app; no driver-level check stated |
| Driver Talent (OSToto) | Not stated | Unknown | Not stated | Suggested updates per device | Not stated |
| Driver Genius 26 (Driver Information Technology) | Not stated (expanded database) | Unknown | Not stated; adds Windows 11 26H2 support | Undocumented | Not stated |
| DriverPack (driverpack.io) | Site refused the fetcher | Unknown | Not verified this session | Not verified | Not verified |
| Advanced Driver Updater (Systweak) | Drivers downloaded from Systweak's cloud | No | None stated | Undocumented | Only digitally signed packages that passed WHQL testing; database monitored for malware |
| Smart Driver Care | Not found on Systweak's site | Unknown | Unknown | Unknown | Unknown |
| Driver Support ONE (Asurvio LP) | Not stated | Unknown | None stated | Undocumented | AppEsteem-certified app |
| Bit Driver Updater (Bit Guardian) | Vendor product URL now redirects to a domain marketplace | Unknown | Unknown | Unknown | Unknown |
| PC HelpSoft Driver Updater (Avanquest) | Over 1 million drivers, most manufacturers | Unknown | None stated (Windows 10 and later) | Undocumented | Not stated |
| *Driver Manager (this design)* | WUA search; Microsoft Update Catalog by HWID; Dell, HP, Lenovo catalogs; link-outs | **Yes**, allow-list on every hop (9.10) | Catalog keeps old entries; WU offers 8.1-era drivers forward (see component_legacy XC-1 to XC-3) | SetupAPI ranking oracle: Windows' own rank, date, version (D1, 10.3) | WHQL catalog chain, EKU, membership of every INF file, published hash, revocation, oracle (11.2) |

### 2.2 Safety, offline, price, newest release, AV status and incidents

| Product | Backup / restore point / rollback | Offline | Free tier and price | Newest release confirmed | PUA / CVE / incidents |
| --- | --- | --- | --- | --- | --- |
| Driver Booster | Automatic restore points (keeps 3); backup; one-click reinstall | Yes, Offline Driver Updater since v8: export `.dbd` device file, download on a second PC, install the `.dbop` package | Free edition; Pro price not on product page; listed in Microsoft Store as Driver Booster Free | v14 announced 2026-09-16; product page shows 14.1.0 (undated) | CVE-2022-24140, CVE-2024-7325, CVE-2024-25253; IObit forum hack 2021; IObit among top PPI advertisers (Kotzias 2016) |
| Driver Easy | Pro: automatic restore point; backup and restore; roll back; Driver Recovery (7.2) | Yes, Offline Scan (free and Pro), aimed at the network driver | No free version since May 2024; 7-day Pro trial; 1-year licence with auto-renew | 7.3.0.6732, 2026-11-05 | Trend Micro PUA.MSIL.DriverEasy.A (Kaspersky Hoax.Win32.DeceptPCClean.vj, Panda PUP/DriverEasy), 2019; no CVE found |
| DriverMax | Restore point ticked by default, and it says so when Windows refuses; archive copy of the current driver; backup of all drivers in free edition | Offline scan file (Pro login needed) | Free: 2 installs a day, 10 a month, unlimited scans; paid from 1 month to lifetime | v18 (undated) | No CVE found |
| Avast Driver Updater | Automatic backup (folder cap 2 GB); restore point per update; reverts only drivers it installed; Ignored and skipped list | No: internet required | Trial (15 days in 2022 guide); subscription, auto-renews (TechRadar) | Not confirmed (support docs modified 2026-09-03) | FTC order against Avast, 2024-02-22 (Jumpshot browsing data, not this product); no CVE found |
| AVG Driver Updater | Backup and restore; restore point per update (forum, unverified) | Not stated | $40/year, auto-renews at full price; 15-day trial (TechRadar 2024) | Not confirmed | Same corporate group as Avast |
| Norton Driver Updater | Backup before update; restore only its own updates; backup folder minimum 2 GB | Not stated | Not stated | Not confirmed (support article 2026-08-19) | None found |
| Outbyte Driver Updater | Backup and restore | Not stated | 2-day trial; $14.98 first 3 months, then $29.95 per 3 months | Not confirmed | CVE-2022-36271 is in Outbyte **PC Repair**'s installer, not this product |
| Auslogics Driver Updater | Backup before updates; restore from backups | Not stated | Free: one driver at a time; Pro yearly with scheduler | 2.1.0.0, 2025-12-08 | No CVE found; cross-promotes BoostSpeed and a VPN |
| Ashampoo Driver Updater | Full driver backup and restore point at first scan (its FAQ says backup is optional: contradicted) | Not stated | $18 first year (list $30) for 3 PCs | Major 2026 update (undated) | No relevant CVE found |
| Driver Reviver | Automatic backups, restore wizard, exclusions, scheduler | Not stated | Not stated (80% off promotion) | Not confirmed | No CVE found |
| Driver Talent | Pro: automatic backup | Driver Talent for Network Card: prepare on a connected PC, transfer | Free scan and downloads; Pro for one-click install and backup | Not confirmed (page shows 8.0.8.18 as an earlier interface) | No CVE found |
| Driver Genius | Back up and restore drivers; silent command-line install | Offline driver update in its toolkit | Not stated | 26.0.0.169, 2026-11-25 | No CVE found |
| DriverPack | Not verified | Not verified this session | Free (not verified) | Not confirmed | Microsoft `PUA:Win32/DriverPack` (2016); Trend Micro PUA.Win32.DriverPack.UT (Kaspersky HEUR:Downloader.Win32.DriverPack.gen), 2020 |
| Advanced Driver Updater (Systweak) | Backup and restore; restore last working driver | Not stated | Trial updates one driver at a time | Not confirmed | Systweak among top PPI advertisers (Kotzias 2016); no CVE found |
| Driver Support ONE | Not stated | Not stated | Subscription required for updates; bundles ad blocking and optimizer features | Not confirmed | None found |
| PC HelpSoft Driver Updater | Zip backups; restore points; scheduled scans | Not stated | From $3/month | Not confirmed | CVE-2025-60865: local privilege escalation through its service (9.1.57803.1174) |
| *Driver Manager (design)* | Restore point when Windows allows, else per-job consent (D6); `pnputil /export-driver` of the previous driver whatever installed it; history with rollback (12) | **No** | Free, no telemetry (D14) | Phase 2 | Not applicable |

## 3. Per-product findings

Each block gives the facts, the status and the sources opened on 2026-12-08.

### P1 IObit Driver Booster [verified as vendor claims; some claims contradicted]
- Product page: database of 19 million+ drivers; manufacturer-certified drivers from 1,200+ brands; each driver
  checked with WHQL and an IObit security scan; automatic restore points before updates, keeping 3 previous;
  Offline Driver Update listed as a feature; version 14.1.0; Windows 7 to 11 and ARM64. Its FAQ says Windows
  11 down to XP, which contradicts the Windows 7 floor on the same page.
- Press release (dated 2026-09-16): Driver Booster 14 expands the database to 23 million+ drivers, rebuilds the
  scan engine to show both *Latest* and *Most Stable* versions, adds SOCKS5 proxy support.
- IObit blog post (dated 2026-09-08): says drivers that have not passed Microsoft certification are excluded;
  lists hardware makers, PC brands, peripheral brands and the Microsoft Update Catalog as sources; 2,600+
  providers; internal testing includes antivirus scans, manual review and feedback monitoring; concedes that
  testing does not remove all risk. An older, undated IObit feature page says 1 million+ drivers and HTTPS
  downloads.
- Offline Driver Updater knowledge-base page (undated, images from 2020): on the offline PC, export device
  information to `DriverBooster_OfflineInfo.dbd`; on a second, online PC with Driver Booster 8+, choose OS
  version, system type and driver type and download; carry the resulting `DriverBooster_OfflineInfo.dbop`
  back and install. Main use: a PC with no network driver.
- Privacy policy (updated 2026-07-30) covers Driver Booster by name: collects IP addresses and in-product
  clickstream data; uses Google Analytics and Firebase; support uploads can include hardware and system
  details, dumps and logs.
- Microsoft Store: a listing titled Driver Booster Free exists (only the title was readable)
  [partially_verified].
- Contradictions: database size 1M, 19M or 23M; OS floor Windows 7 or XP. A 2019 BetaNews review, seen only
  as a search snippet, said the WHQL filter is on by default but can be skipped in settings; the page refused
  the fetcher [unverified].
- Sources: https://www.iobit.com/en/driver-booster.php ;
  https://www.iobit.com/en/pressroom-driver-booster-14-launches-with-new-game-dll-fixer-and-expanded-23m+-driver-database-785.php ;
  https://www.iobit.com/en-blog/driver-booster-certified.php ; https://www.iobit.com/en/features-best-driver-updater-37.php ;
  https://www.iobit.com/en/knowledge-offline-driver-updater-instructions-293.php ; https://www.iobit.com/en/privacy.php ;
  https://apps.microsoft.com/detail/xpfg20v78lrmwg?hl=en-US

### P2 Driver Easy (Easeware) [verified as vendor claims; ARM64 claim contradicted]
- FAQ: genuine drivers from hardware manufacturers, tested on hundreds of computers; most are Microsoft
  certified, if the maker submitted them; 30 million+ drivers; no free version since May 2024, a 7-day Pro
  trial, 1-year licence; Pro creates a restore point, backs up and restores, rolls back; offers an Offline Scan
  tool. The FAQ also says x64 only, no ARM, which the 7.3.0 release (native ARM64 app, core update functions
  still in testing) contradicts.
- Certification page: the team downloads new drivers from nearly 100 manufacturer websites, filters out faulty
  ones and ones antivirus tools are likely to flag, tests on modern Windows versions and many PCs. On Windows
  10 and 11 it installs only Certified for Windows drivers; on Windows 7, 8 and Vista it installs WHQL drivers
  by default when available. It says older hardware often has no Microsoft-certified driver.
- Own download host [partially_verified, inference]: the help pages list an error for failing to resolve
  `dow2.drivereasy.com` under download errors. Together with the certification page, this indicates that
  Driver Easy redistributes the packages it collected rather than sending users to vendor sites.
- Help pages: Force install this driver (a fallback when a standard update fails or is blocked; the page does
  not say which checks it bypasses), View all available driver versions, Hide driver update, Restore Points,
  Driver Backup and Restore, scheduled scans, Offline Scan (free and Pro: save a scan file on the offline PC,
  download on another PC, install `.exe` packages directly or `.zip` packages through Device Manager).
- Release notes: 7.3.0.6732 (2026-11-05: ARM64 app, NVIDIA Game Ready or Studio preference, AI support in
  early access); 7.2.2.6490 (2026-10-13: Force install, early access to app updates); 7.2.0.6141
  (2026-09-07: Driver Recovery); 7.1.5 (2026-07-24); 7.1.3 (2026-06-08).
- Privacy policy (updated 2025-06-09): may collect hardware details about devices and drivers, and specific
  driver packages; collects the network card's MAC address and maker when Pro is activated; feedback logs can
  include computer names and user identifiers; usage data can be turned off in the app.
- Media coverage page: German and Polish magazine mentions are covermount issues (full versions on magazine
  DVDs), not tests.
- Sources: https://www.drivereasy.com/faq/ ; https://www.drivereasy.com/driver-easy-certified/ ;
  https://www.drivereasy.com/help55/force-install-this-driver/ ; https://www.drivereasy.com/help55/offline-scan/ ;
  https://www.drivereasy.com/category/software-updates/ ;
  https://www.drivereasy.com/driver-easy-7-2-2-is-here-say-hello-to-force-install-early-access/ ;
  https://www.drivereasy.com/driver-easy-7-3-0-arm64-support-nvidia-preferences-and-ai-support/ ;
  https://www.drivereasy.com/help/the-remote-name-could-not-be-resolved-dow2-drivereasy-com/ ;
  https://www.drivereasy.com/privacy-policy/ ; https://www.drivereasy.com/media-coverage/

### P3 DriverMax (Innovative Solutions) [verified as vendor claims]
- Home page (DriverMax 18): catalogue of 2.3 million+ devices; picks the version that fits the hardware, not
  simply the newest; packages scanned for threats and signature checked, signed status shown on each driver;
  restore point on by default, and it tells the user when Windows refuses to create one; the current driver is
  copied out of the driver store into a local archive before replacement; one-click backup of every driver in
  the free edition; scan takes a few seconds; free edition limited to 2 installs a day and 10 a month; Windows
  7 to 11, 32 and 64-bit, plus Server.
- FAQ: matching uses the device's hardware and compatible IDs, then weighs the driver's date, its declared OS
  and how it behaved on other machines; a higher version that Windows would refuse, or that failed for other
  users, is not offered. It explains versions missing from manufacturer sites by saying manufacturers release
  drivers more often than they update download pages, and says most of these are manufacturer-signed (so some
  are not). The contact form sends the app log and Windows details, which the user can review.
- Offline page: create an offline scan file from the Backup tab; needs a Pro login. Terms page: no statement on
  what data the app collects or where the catalogue comes from.
- Sources: https://www.drivermax.com/ ; https://www.drivermax.com/faq/index.htm ;
  https://www.drivermax.com/driver/offline/ ; https://www.drivermax.com/terms_and_conditions.htm

### P4 Avast Driver Updater (Gen Digital) [verified through support docs and the 2022 guide]
- Support, Getting Started (modified 2026-09-03): scans for broken and outdated drivers; can look for
  *alternative* updates when the original developer has not released one for a while, with a user-set wait,
  and can be turned off; backs up drivers automatically before updating (folder cap 2048 MB by default);
  reverts only drivers it updated itself; a reverted driver goes on an Ignored and skipped list; internet
  required.
- Support, Troubleshooting (modified 2026-09-03): creates a Windows restore point before updating.
- Reviewer's Guide 2022 (Gen Digital press PDF): 35 million drivers; all drivers checked against Avast's
  malware database; *Vulnerable* labels on drivers with known vulnerabilities; pre-installation checks that a
  driver is approved for the Windows version; installs one driver at a time; regular automatic scans with
  notifications; 15-day trial with unlimited updates; Windows 7 SP1 and later.
- TechRadar (updated 2024-04-22): alternative drivers are on by default, wait 6 months after the vendor's last
  update (maximum 1 year), and can cause problems; backups deleted after 3 months by default; compares against
  300,000+ devices and components; subscription renews annually [partially_verified, secondary].
- Corporate privacy context: FTC order of 2024-02-22 against Avast ($16.5 million; browsing data from Avast
  browser extensions and antivirus sold through Jumpshot). It does not concern Driver Updater.
- Sources: https://support.avast.com/en-us/article/4510 ; https://support.avast.com/en-us/article/179/ ;
  https://filecache.mediaroom.com/mr5mr_nortonlifelock/178653/Avast-Driver-Updater-Reviewers-Guide-2022.pdf ;
  https://www.techradar.com/reviews/avast-driver-updater ;
  https://www.ftc.gov/news-events/news/press-releases/2024/02/ftc-order-will-ban-avast-selling-browsing-data-advertising-purposes-require-it-pay-165-million-over

### P5 AVG Driver Updater (Gen Digital) [partially_verified: secondary source only]
- TechRadar (updated 2024-09-17): 50 million+ drivers from 1,300+ brands; backup and restore; real-time and
  scheduled scans; $40 per year, auto-renewing at full price, with a reminder before renewal; a 15-day trial
  and a month-limited free version (the review contradicts itself); almost identical to Avast's product
  except for the name. `www.avg.com` refused the fetcher.
- Source: https://www.techradar.com/reviews/avg-driver-updater

### P6 Norton Driver Updater (Gen Digital) [verified, support article]
- Support article (modified 2026-08-19): backs up the current driver before updating; restores only versions
  it updated itself; flags problem drivers with an Issue detected label; backup folder minimum 2 GB. The
  same 2 GB backup cap, revert-only-own-updates rule and ignore list as Avast suggest a shared Gen Digital code
  base [unverified inference].
- Source: https://support.norton.com/sp/en/au/home/current/solutions/v20230522171518649

### P7 Outbyte Driver Updater [verified as vendor claims]
- Product page: updates only from official sources, drivers made for each device; backup and restore;
  scans 100+ devices in a couple of minutes; 2-day free trial without a card; $14.98 for the first 3 months,
  then $29.95 per 3 months; Windows 7 to 11; Outbyte Computing Ltd., with 1D3 DIGITECH OÜ named as authorized
  global distributor. AppEsteem certification and version 4.x appeared only in search snippets [unverified].
- NVD: CVE-2022-36271 (DLL hijacking in the Outbyte **PC Repair** installer 1.7.112.7856; CVSS 7.8). It is a
  sibling product, not Driver Updater.
- Sources: https://outbyte.com/software/driver-updater/ ;
  https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Outbyte

### P8 Auslogics Driver Updater [verified as vendor claims]
- Product page: 60 million+ drivers, a 20 TB database, 20,880 vendors; each driver WHQL-certified or
  attestation-signed; installs only official, manufacturer-recommended updates; collects reports of failed
  updates and marks those drivers faulty in its database; says older hardware works again even with the free
  edition; claims 837,000 driver matches per hour; backs up before updating; the free edition updates one
  driver at a time, Pro updates all at once and schedules scans; version 2.1.0.0, released 2025-12-08;
  Windows 7 to 11, not XP or Vista. The page also cross-promotes BoostSpeed and a VPN partner.
- Source: https://www.auslogics.com/en/software/driver-updater/

### P9 Ashampoo Driver Updater [verified as vendor claims; backup contradicted]
- Product page: 400,000+ drivers, 150,000+ devices; verified drivers from official manufacturers; creates a
  full driver backup and a restore point at the first scan, but its FAQ calls backup optional (contradicted);
  revert at any time; $18 for the first year (list $30) for 3 devices; Windows 8.1 to 11; a major 2026 update.
- Source: https://www.ashampoo.com/en-us/driver-updater

### P10 Driver Reviver (ReviverSoft, Corel) [verified as vendor claims]
- Product page: updates with original manufacturer drivers and contrasts itself with tools that gather
  drivers from various internet sources; AppEsteem-certified; automatic backups, restore wizard, exclusions,
  scheduler; no version or date; copyright Corel Corporation 2026.
- Source: https://www.reviversoft.com/driver-reviver/

### P11 Driver Talent (OSToto) [partially_verified]
- Page published by OSToto Co., Ltd.: free scan and downloads; Pro adds one-click install and automatic
  backup; Driver Talent for Network Card prepares packages on a connected device for transfer to an offline
  PC. The page hedges its own claims (brand names are examples, coverage may refer to earlier versions, not
  partnerships or certifications), says its facts were checked on 10 November 2026, and shows 8.0.8.18 only as
  an earlier interface. Current version, database and verification are not stated. `www.osotogo.com` did not
  resolve.
- Source: https://www.drivethelife.com/

### P12 Driver Genius (Driver Information Technology Co., Ltd.) [verified as vendor claims]
- Home page: version 26.0.0.169 dated 2026-11-25; expanded database; support for Windows 11 26H2; backs up and
  restores drivers; supports silent installation from the command line; toolkit includes an offline driver
  update.
- Source: https://www.driver-soft.com/

### P13 DriverPack (DriverPack Solution) [partially_verified]
- `driverpack.io` refused the fetcher (HTTP 403), and `drp.su` redirects there, so no vendor claim was read.
- Microsoft Security Intelligence has `PUA:Win32/DriverPack` (published 2016-11-02, no technical details).
  Trend Micro's PUA.Win32.DriverPack.UT lists Kaspersky `HEUR:Downloader.Win32.DriverPack.gen` and Sunbelt
  `Trojan.Win32.Generic!BT` (first samples 2020-01-08). NVD has no DriverPack CVE.
- Sources: https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA:Win32/DriverPack&ThreatID=234392 ;
  https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/pua.win32.driverpack.ut ;
  https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=DriverPack

### P14 Systweak: Smart Driver Care and Advanced Driver Updater [partially_verified]
- Smart Driver Care: Systweak's home page (2026-12-08) does not list it, and `/smart-driver-care` returns 404.
  That it was a Systweak product is from memory [unverified]; its current status is unknown.
- Advanced Driver Updater, Systweak's current product: installs only digitally signed packages that passed WHQL
  testing; database monitored for malware; drivers downloaded from Systweak's cloud; 7 million+, 14 million+
  or thousands of drivers, all on the same page (contradicted); the trial updates one driver at a time;
  AppEsteem badge; Windows 7 to 11.
- Kotzias et al. 2016 (table 7): the Systweak cluster is the 6th-largest PUP advertiser by installation base
  (320,000 hosts, affiliate program, main product RegClean Pro).
- Sources: https://www.systweak.com/ ; https://www.systweak.com/advanced-driver-updater/ ;
  https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias

### P15 Driver Support ONE (Asurvio LP) [verified as vendor claims]
- Home page: updates require a subscription; bundles PageBoost ad blocking and app tuning; in business since
  1996; claims AppEsteem certification; Asurvio LP, Temple, Texas. No database, source or verification claims.
- Source: https://www.driversupport.com/

### P16 Bit Driver Updater (Bit Guardian GmbH) [unverified status]
- `https://www.bitguardian.com/bit-driver-updater` answered 301 to a domain-marketplace landing page
  (observed 2026-12-08; not followed). The vendor's product page is gone; whether the product still exists
  elsewhere is unknown.

### P17 PC HelpSoft Driver Updater (Avanquest) [verified]
- Product page: over 1 million drivers; free updates from most manufacturers; zip backups; restore points;
  weekly or monthly scheduled scans; from $3 per month; Windows 10 and later; Avanquest Software.
- NVD CVE-2025-60865 (published 2026-02-03): insecure permissions on the Driver Updater service in
  9.1.57803.1174 let a local user gain elevated privileges (CVSS 3.1 base score 7.8).
- Sources: https://www.pchelpsoft.com/products/driver-updater/ ;
  https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Driver%20Updater&keywordExactMatch

Not covered as separate products: Snappy Driver Installer Origin and vendor tools (Intel DSA, AMD, NVIDIA,
OEM updaters, ASUS DriverHub) belong to the competitors_oss_vendor topic. CCleaner's Driver Updater
(Gen Digital) could not be opened (403) and is not described here.

## 4. Cross-cutting findings

### 4.1 Microsoft's criteria for unwanted software and PUA [verified]
- How Microsoft identifies malware and PUA (updated 2026-12-05): under *Unwanted software, lack of choice*,
  software must not show exaggerated claims about device health, make misleading claims about files or
  registry items, or show alarming health claims that require payment or action; must not install, reinstall
  or remove software without consent; and must give notice and get consent before storing or transmitting
  the user's data. PUA categories are advertising, torrent (enterprise), cryptomining (enterprise),
  bundling, marketing, evasion and poor industry reputation (detected by other trusted security vendors).
  It also defines a *vulnerable drivers* category.
- Microsoft Security blog (2018-01-30): from 2018-03-01, programs with coercive messaging (exaggerated errors,
  deadlines, pay-to-fix, claims that nothing else will fix it) are detected and removed as unwanted software.
  It names cleaners and optimizers, not driver updaters. It recalls a February 2016 rule that such tools must
  give detailed information about what they claim to fix.
- PUA protection in Defender (updated 2026-12-05): with security intelligence 1.329.495.0 or later, PUA
  protection defaults to audit mode on devices not onboarded to Defender for Endpoint, and to block mode on
  onboarded Windows 10 2004+ devices (audit where Smart App Control is available); Edge PUA blocking is off by
  default.
- Sources: https://learn.microsoft.com/en-us/defender-xdr/criteria ;
  https://www.microsoft.com/en-us/security/blog/2018/01/30/protecting-customers-from-being-intimidated-into-making-an-unnecessary-purchase/ ;
  https://learn.microsoft.com/en-us/defender-endpoint/detect-block-potentially-unwanted-apps-microsoft-defender-antivirus

### 4.2 AV classifications [verified where stated]
- Microsoft: `PUA:Win32/DriverPack` (published 2016-11-02) and `PUA:Win32/DriverUpdate` (published
  2023-08-21; the entry names no product). No Microsoft entry for Driver Booster, Driver Easy or DriverMax
  turned up in the searches made before the budget ran out (not exhaustive).
- Trend Micro: PUA.MSIL.DriverEasy.A (aliases Kaspersky `Hoax.Win32.DeceptPCClean.vj`, Panda `PUP/DriverEasy`;
  first samples 2019-01-15); PUA.Win32.DriverPack.UT (2020).
- Malwarebytes Labs (2015-06-30): revised its PUP criteria to cover driver updaters with aggressive traits;
  says such tools always find drivers to update even on healthy systems, that affiliate builds add opt-out
  offers, silent installs and inflated update counts, and that Windows Update already delivers many drivers.
  Its current PUP page lists deceptive distribution and opt-out bundling, with no mention of driver updaters.
- AppEsteem: Driver Reviver, Driver Support and Systweak's Advanced Driver Updater display AppEsteem
  certification; its requirements and Deceptor list could not be read (JavaScript-only pages).
- Sources: https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA%3AWin32%2FDriverUpdate&threatId=404005 ;
  https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/PUA.MSIL.DriverEasy.A ;
  https://www.malwarebytes.com/blog/news/2015/06/driver-updaters-digital-snake-oil-part-2 ;
  https://www.malwarebytes.com/pup ; https://www.appesteem.com/

### 4.3 CVEs and security incidents [verified]

| ID | Product | Flaw | Published | Lesson for us |
| --- | --- | --- | --- | --- |
| CVE-2022-24140 | IObit Driver Booster 9, Advanced SystemCare 15, iTop apps | The update procedure downloads a config file over HTTP; a man-in-the-middle can point it at malicious updates that install with admin rights (CWE-494, CVSS 6.6) | 2022-07-06 | Our own app update and every metadata fetch: HTTPS only, signed payloads, pinned signer |
| CVE-2024-7325 | Driver Booster 11.0.0.0 | Uncontrolled search path when loading `VCL120.BPL` (CWE-426/427; local; fixed in 12.4) | 2024-07-31 | Safe DLL loading in app and helper; helper only from Program Files (D10) |
| CVE-2024-25253 | Driver Booster 10.6 | Buffer overflow through the Host field of the proxy settings (CNA score 7.5) | 2024-11-11 | Parse settings defensively; Rust helps |
| CVE-2025-60865 | PC HelpSoft Driver Updater 9.1.57803.1174 (Avanquest) | Insecure permissions on its Windows service allow local privilege escalation (CVSS 7.8) | 2026-02-03 | No always-running elevated service; our helper is per job with admin-only ACL (D10) |
| CVE-2022-36271 | Outbyte PC Repair installer 1.7.112.7856 | DLL hijacking (missing `iertutil.dll`) | 2022-09-07 | Installer hygiene (MSI, D10) |
| Forum hack, 2021-01-18 | IObit | Attackers used IObit's forum and site to send a fake free-licence offer; the zip held signed IObit files plus an unsigned malicious DLL that installed DeroHE ransomware | 2021 | A valid signature on the EXE is not enough: verify every file that gets loaded |
| Cross-reference (vendor tools) | ASUS DriverHub CVE-2025-3462, CVE-2025-3463, CVE-2026-1880; Intel Driver Update Utility CVE-2016-1493 | Local HTTP service with weak origin and certificate checks; update TOCTOU; cleartext update download | 2025-2026; 2016 | No local web server; IPC only through Tauri; verify the staged copy (11.2) |

No NVD records were found for DriverPack, DriverMax, Driver Easy, Driver Talent, Auslogics, Systweak, Driver
Reviver or Avast Driver Updater (keyword or exact-phrase queries, 2026-12-08). Ashampoo's only CVE concerns a
2011 CAD product. Sources: the NVD API URLs listed in section 11; https://github.com/tomerpeled92/CVE/tree/main/CVE-2022-24140 ;
https://www.bleepingcomputer.com/news/security/iobit-forums-hacked-to-spread-ransomware-to-its-members/

### 4.4 Independent tests, comparisons and studies [partially_verified: gap]
- **No independent accuracy test found.** None of the sources reachable in this session measured wrong, older
  or unneeded drivers. TechRadar's Avast (2024-04-22) and AVG (2024-09-17) reviews describe no method and
  count no drivers; Guiding Tech's Driver Booster 14 review (updated 2026-10-30) runs no test and discloses
  affiliate links; Driver Easy's media page lists covermount promotions in Computer Bild, CHIP, PC Magazin,
  PCgo and PC Format (2015-2019), not tests. BetaNews and Softpedia reviews refused the fetcher.
- **Expert analysis:** Malwarebytes Labs (2015) argues updaters report outdated drivers on healthy systems and
  can install wrong drivers that disable components; it describes no test.
- **Peer-reviewed measurement:** Kotzias, Bilge, Caballero, *Measuring PUP Prevalence and PUP Distribution
  through Pay-Per-Install Services*, USENIX Security 2016. Table 7 ranks advertiser clusters by installation
  base: Systweak 6th (320K hosts, affiliate program, RegClean Pro), IObit 26th (73K hosts, Advanced
  SystemCare). The paper groups such performance tools as rogueware; it does not test driver updaters.
- **Conclusion:** vendor database sizes and speed claims are the only numbers in circulation, and they are
  inconsistent. A credible comparison has to be run by us (design implication DI-12); the benchmark-method
  topic covers the statistics.
- Sources: https://www.techradar.com/reviews/avast-driver-updater ; https://www.techradar.com/reviews/avg-driver-updater ;
  https://www.guidingtech.com/driver-booster-14-review-is-it-still-the-best-way-to-keep-your-pc-running-smoothly ;
  https://www.drivereasy.com/media-coverage/ ;
  https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias

### 4.5 How competitors cover older hardware, and which of those methods we may use [partially_verified]

| Method used by competitors | Evidence | Allowed for us? |
| --- | --- | --- |
| Self-hosted copies of vendor packages, kept after vendors delete them | Driver Easy (collects from about 100 maker sites, own download host); Auslogics (20 TB database); DriverMax (versions not on maker pages); Systweak (own cloud) | **No**: spec forbids mirrors. Legitimate substitute: the Microsoft Update Catalog keeps very old entries (component_legacy XC-3), and IObit itself lists the Catalog as a source |
| Packages harvested from users' PCs | Driver Easy's privacy policy says it may collect specific driver packages; DriverMax's explanation of versions missing from maker pages fits this, but it does not say so [inference] | **No**: unknown provenance, and a privacy problem (D14) |
| Alternative drivers from another developer after a waiting period | Avast (default 6 months, per TechRadar) | **No**: conflicts with D1 (Windows' rank decides) and OEM rules; at most a link-out with explanation |
| Forced install over a failed or blocked update | Driver Easy Force install (Oct 2026); SDIO forced installs (competitors_oss_vendor) | **No**: nothing offers install anyway (section 0, item 4) |
| Windows 7/8-era drivers that are only vendor-signed | Driver Easy installs WHQL drivers on old Windows only when available; DriverMax says most packages are signed | **No** under D8; Windows 11 24H2+ is also removing trust from the legacy cross-signed program (chip_vendors.md xc-cross-signed-trust-removal, from earlier research) |
| Offline transfer for PCs with no network driver | IObit, Driver Easy, DriverMax, Driver Talent, Driver Genius | **Yes**, with our verification (DI-1) |
| Windows Update offering old drivers forward | not used visibly by any competitor | **Yes**, already in D2 (component_legacy XC-1) |

### 4.6 Quality feedback loops [verified as vendor claims]
- Auslogics marks drivers faulty from user reports; DriverMax weighs how a driver behaved on other machines;
  IObit lists feedback monitoring in its testing. All three need telemetry, which D14 rules out.
- Windows Update already applies such a loop to drivers it publishes: gradual rollout over about 30 days with
  risk-based throttling, automatic pauses when Microsoft quality checks fail, and Microsoft-initiated
  expiration (Microsoft Learn, updated 2025-07-18). So a WUA offer for this PC carries Microsoft's telemetry
  gate, which a Catalog-only find lacks. The design already marks the latter `NotOfferedByWindowsUpdate`.
- Source: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout

### 4.7 Vulnerable-driver labels [verified]
- Avast labels installed drivers with known vulnerabilities (2022 guide). Microsoft publishes an official
  vulnerable driver blocklist: on by default since the Windows 11 2022 update, updated quarterly and through
  monthly servicing, with a downloadable XML policy (Microsoft Learn, updated 2026-10-08). Our design does not
  use it yet (chip_vendors.md records the facts only).
- Source: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules

## 5. What these tools do better than our current design

1. **Offline workflow** for a PC whose network adapter has no driver (Code 28 on the NIC), a typical case
   on old hardware after a clean Windows 10/11 install: export a device list, fetch on another PC, import and
   install (IObit, Driver Easy, DriverMax, Driver Talent, Driver Genius). Our design has none, and revocation
   checks fail closed without network (11.2), so an offline mode needs a decision (DI-1).
2. **Legacy coverage**, by mirroring old vendor packages. We cannot copy the method, but we can close part of
   the gap with official sources (DI-3) and must be honest where we cannot (DI-4).
3. **Quality signals** from crowd feedback. Substitute: prefer WUA offers, plus a signed, curated known-bad
   list shipped with the app (DI-5).
4. **Choice among versions:** IObit *Latest* or *Most Stable*; Driver Easy's all-versions list and NVIDIA
   Game Ready or Studio preference. For legacy devices the last version that supported the device is often
   the one users want (DI-6).
5. **Vulnerable-driver labels** (Avast), done better with Microsoft's own blocklist (DI-7).
6. **Ignore or skip lists** per device or version (Avast, Driver Easy, Driver Reviver), which also break the
   loop where Windows Update replaces our driver and we offer it again (D12) (DI-8).
7. **Backup of all drivers** in one step (DriverMax free edition, Ashampoo at first scan), and restore points
   on by default with an explicit message when Windows refuses (DriverMax; matches D6) (DI-9).
8. **Fast first answer:** competitors query one database and claim results in seconds; we fan out to WUA,
   Catalog and OEM catalogs (DI-10).

Already better in our design: Windows' own ranking oracle instead of date or version heuristics (D1);
catalog-membership and hash checks (11.2); rollback of any previous driver through `pnputil /export-driver`,
where Avast, AVG and Norton restore only drivers they installed; also-affected devices shown before install
(D7); a second confirmation in the elevated helper (D21); no telemetry (D14).

## 6. What we must not copy

- Database-size marketing and outdated-driver counts based on date alone: Microsoft classes exaggerated
  device-health claims as unwanted software (4.1); Malwarebytes flags updaters that always find updates (4.2).
- Self-hosted mirrors, harvested user packages and alternative drivers from other developers (4.5).
- Force install, or any install-anyway path; silent command-line installs (Driver Genius); background auto
  updates.
- Accepting attestation-signed packages by default (Auslogics) or vendor-only signatures (old-Windows drivers
  at Driver Easy and DriverMax): D8 stays.
- Restore that covers only the tool's own installs (Gen Digital products).
- Insecure self-update over HTTP (CVE-2022-24140), DLL search-path loading (CVE-2024-7325), an elevated
  always-on service with weak ACLs (CVE-2025-60865), a local HTTP server (ASUS DriverHub).
- Bundled or cross-promoted software, subscription traps (auto-renew at full price; trials limited to one
  driver at a time), and data collection without consent (driver packages, MAC address at activation).

## 7. Design implications

- **DI-1 Offline transfer mode (new, needs a decision).** Export a device manifest: hardware and compatible
  IDs, class, installed driver version and date, OS build, architecture, and manufacturer and model only when
  an OEM source needs them; no serial numbers or user names. Shown to the user before export. On an online
  PC, run the Catalog and OEM searches for those IDs (WUA cannot search for another PC) and write a bundle
  with the packages, source URLs and published hashes. On the target, run the full pipeline again (11.2 steps
  2-10, including the ranking oracle), so trust comes from the catalog signature, not from the bundle.
  Revocation needs a decision: either the online PC also exports the CRLs it fetched, or the target accepts
  cache-only revocation (verify_install.md suggested `WTD_CACHE_ONLY_URL_RETRIEVAL` for an explicit offline
  mode) with a separate, explicit consent. Until then an offline install fails closed (11.2).
- **DI-2 Legacy-first network drivers.** In offline mode and in Missing-driver state, put network adapters
  first, as every competitor does.
- **DI-3 Official legacy sources ahead of nothing.** Catalog search by every hardware ID, then compatible IDs,
  for missing-driver devices, including entries labelled only for Windows 7/8/8.1, with the risk flag
  "built for an older Windows" (component_legacy) and the oracle deciding. Add OEM catalogs for old models
  (Dell, HP, Lenovo already planned) and curated link-outs to vendor end-of-life pages.
- **DI-4 Honest no-result state.** For each device without a candidate, list which sources were searched and
  why none applied (for example "only a vendor-signed Windows 7 driver exists"). Competitors never say this.
- **DI-5 Quality signal without telemetry.** Rank WUA-offered packages above Catalog-only ones on equal
  Windows rank (they passed Microsoft's gradual rollout), and ship a signed known-bad list (hash or
  provider, version, HWID) curated from vendor advisories, updated with the app.
- **DI-6 Show every verified candidate.** Default to Windows' choice, but list other offered candidates of the
  same rank, with dates and sources. The rule "never offer a lower rank" stays.
- **DI-7 Vulnerable-driver check.** Read Microsoft's recommended driver block rules XML (official download) as a
  source of data: flag installed drivers it lists, and reject candidates it lists. Explain in the UI that
  Windows may block such drivers anyway. Version and update cadence to be checked in Phase 5.
- **DI-8 Ignore and skip list** per device, per candidate, or per version; persists across scans; also used
  when D12 detects that Windows Update replaced our driver.
- **DI-9 Back up all drivers** as an optional action through the helper (`pnputil /export-driver * <dir>`, a
  form documented in verify_install.md), and keep restore points on by default with D6's explicit message.
- **DI-10 Progressive search.** Show the device list at once, then fill in results per source as they
  arrive, with cached Catalog and OEM metadata (11.1 conditional GET), and report time per source in the log.
- **DI-11 Never claim database size or scan speed in the UI.** Report per-device evidence instead.
- **DI-12 Our own comparison protocol.** Because no independent accuracy test exists, run one: VMs with
  emulated legacy devices plus real legacy PCs; for each tool record coverage (devices with an offer),
  accuracy (offers Windows' oracle would choose, device works afterwards), wrong-driver rate (no HWID match,
  other OEM, lower rank than installed), older-than-installed offers, unsigned or non-WHQL installs,
  official-domain share of downloads, restore and rollback success, and time to result. Competitor tools run
  only in disposable VMs, and only after the user approves downloading them (they are PUAs for some AV
  vendors). The benchmark-method topic covers repetitions and statistics.
- **DI-13 Keep D8, and say why.** Competitors reach legacy devices partly through vendor-only drivers;
  Microsoft is removing trust from the cross-signed program on Windows 11 24H2+ (earlier research), so those
  installs will increasingly fail to load anyway.

## 8. Where the current design or earlier research is incomplete or outdated (for this topic)

- No earlier note compared competing products; ARCHITECTURE has no competitor section. This note adds it.
- ARCHITECTURE 11.2 and 24 leave offline revocation fail-closed and unverified; with competitors' offline
  workflows as the reference, that limitation now blocks a feature users of older PCs expect (DI-1).
- verify_install.md raised a cache-only revocation option for an explicit offline mode; ARCHITECTURE did not
  adopt or reject it. It needs a decision.
- chip_vendors.md records the vulnerable driver blocklist, but no design section uses it (DI-7).
- The UI (section 19) has no ignore list and no way to see all offered candidates (DI-6, DI-8).
- D14 (no telemetry) is right, but the design has no replacement quality signal (DI-5).

## 9. Risks and unknowns

- Most vendor pages carry no date; claims may change without notice. Version dates are confirmed only for
  Driver Easy, Driver Genius, Auslogics and the Driver Booster 14 announcement.
- Whether each tool actually downloads from vendor domains or from its own hosts was not observed: no tool
  was run. Driver Easy's own host is inferred from its help pages.
- Gen Digital sites, DriverPack and two review sites refused automated access, so Avast, AVG, Norton and
  DriverPack rest on support pages, a 2022 guide and secondary reviews.
- Independent accuracy tests may exist in German or other magazines (c't, Computer Bild) that I could not
  search for after the budget ran out.
- AV classifications change often; a hit in one AV encyclopedia does not show how other engines treat
  current versions.
- An offline mode adds attack surface (imported bundles) and needs its own threat-model entry.
- Microsoft's blocklist XML format and size, and how to parse it safely, are unverified.

## 10. Claims to verify next

1. Driver Booster: whether non-WHQL drivers can be enabled in settings (BetaNews 2019 snippet only).
2. Driver Easy: which checks Force install bypasses (signature, rank, OS); whether downloads come from
   `dow2.drivereasy.com` or vendor hosts.
3. DriverMax: whether the catalogue includes packages uploaded from users' PCs.
4. Avast: current database size (a search snippet said 70 million; the 2022 guide says 35 million) and the
   current default for alternative drivers.
5. Smart Driver Care and Bit Driver Updater: whether they are discontinued.
6. DriverPack: offline pack contents and size, bundling and current version.
7. Microsoft Defender detections for Driver Booster, Driver Easy and DriverMax (current definitions).
8. Independent magazine tests (c't, Computer Bild, PC Welt, PCMag) and any academic study of updater
   accuracy.
9. Whether `pnputil /export-driver *` needs elevation (DI-9).
10. The Microsoft blocklist XML schema and whether it lists drivers by hash, signer or file name only (DI-7).

## 11. Sources (opened 2026-12-08; publication or update dates where shown)

Vendors:
- IObit: https://www.iobit.com/en/driver-booster.php (undated, v14.1.0);
  https://www.iobit.com/en/pressroom-driver-booster-14-launches-with-new-game-dll-fixer-and-expanded-23m+-driver-database-785.php (2026-09-16);
  https://www.iobit.com/en-blog/driver-booster-certified.php (2026-09-08);
  https://www.iobit.com/en/features-best-driver-updater-37.php (undated);
  https://www.iobit.com/en/knowledge-offline-driver-updater-instructions-293.php (undated, about 2020);
  https://www.iobit.com/en/privacy.php (updated 2026-07-30);
  https://apps.microsoft.com/detail/xpfg20v78lrmwg?hl=en-US (title only)
- Driver Easy: https://www.drivereasy.com/faq/ ; https://www.drivereasy.com/driver-easy-certified/ ;
  https://www.drivereasy.com/help55/force-install-this-driver/ ; https://www.drivereasy.com/help55/offline-scan/ ;
  https://www.drivereasy.com/category/software-updates/ (7.3.0 on 2026-11-05) ;
  https://www.drivereasy.com/driver-easy-7-2-2-is-here-say-hello-to-force-install-early-access/ ;
  https://www.drivereasy.com/driver-easy-7-3-0-arm64-support-nvidia-preferences-and-ai-support/ ;
  https://www.drivereasy.com/help/the-remote-name-could-not-be-resolved-dow2-drivereasy-com/ ;
  https://www.drivereasy.com/privacy-policy/ (2025-06-09) ; https://www.drivereasy.com/media-coverage/
- DriverMax: https://www.drivermax.com/ ; https://www.drivermax.com/faq/index.htm ;
  https://www.drivermax.com/driver/offline/ ; https://www.drivermax.com/terms_and_conditions.htm
- Gen Digital: https://support.avast.com/en-us/article/4510 (2026-09-03) ; https://support.avast.com/en-us/article/179/ (2026-09-03) ;
  https://filecache.mediaroom.com/mr5mr_nortonlifelock/178653/Avast-Driver-Updater-Reviewers-Guide-2022.pdf (2022) ;
  https://support.norton.com/sp/en/au/home/current/solutions/v20230522171518649 (2026-08-19)
- Others: https://outbyte.com/software/driver-updater/ ; https://www.auslogics.com/en/software/driver-updater/ (v2.1.0.0, 2025-12-08) ;
  https://www.ashampoo.com/en-us/driver-updater ; https://www.reviversoft.com/driver-reviver/ ; https://www.drivethelife.com/ ;
  https://www.driver-soft.com/ (v26.0.0.169, 2026-11-25) ; https://www.systweak.com/ ; https://www.systweak.com/advanced-driver-updater/ ;
  https://www.driversupport.com/ ; https://www.pchelpsoft.com/products/driver-updater/ ;
  https://www.bitguardian.com/bit-driver-updater (301 to a domain marketplace)

Microsoft:
- https://learn.microsoft.com/en-us/defender-xdr/criteria (2026-12-05)
- https://learn.microsoft.com/en-us/defender-endpoint/detect-block-potentially-unwanted-apps-microsoft-defender-antivirus (2026-12-05)
- https://www.microsoft.com/en-us/security/blog/2018/01/30/protecting-customers-from-being-intimidated-into-making-an-unnecessary-purchase/ (2018-01-30)
- https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA:Win32/DriverPack&ThreatID=234392 (2016-11-02)
- https://www.microsoft.com/en-us/wdsi/threats/malware-encyclopedia-description?Name=PUA%3AWin32%2FDriverUpdate&threatId=404005 (2023-08-21)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/gradual-rollout (2025-07-18)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules (2026-10-08)

CVE records (NVD API 2.0):
- https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Driver%20Booster
- https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2022-24140
- https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2024-7325
- https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Driver%20Updater&keywordExactMatch (CVE-2025-60865)
- https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=Outbyte (CVE-2022-36271)
- https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=DriverHub (CVE-2025-3462, CVE-2025-3463, CVE-2026-1880)
- https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=driver%20update%20utility&keywordExactMatch (CVE-2016-1493)
- Zero-hit queries: DriverPack, DriverMax, Driver Easy (exact), Driver Talent (exact), Auslogics, Systweak,
  Driver Reviver (exact), Avast Driver (exact); Ashampoo (one unrelated 2011 CVE)
- https://github.com/tomerpeled92/CVE/tree/main/CVE-2022-24140

AV vendors, regulators, news, studies, reviews:
- https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/PUA.MSIL.DriverEasy.A
- https://www.trendmicro.com/vinfo/us/threat-encyclopedia/malware/pua.win32.driverpack.ut
- https://www.malwarebytes.com/blog/news/2015/06/driver-updaters-digital-snake-oil-part-2 (2015-06-30) ; https://www.malwarebytes.com/pup
- https://www.appesteem.com/ (Deceptor list and checklist not readable)
- https://www.ftc.gov/news-events/news/press-releases/2024/02/ftc-order-will-ban-avast-selling-browsing-data-advertising-purposes-require-it-pay-165-million-over (2024-02-22)
- https://www.bleepingcomputer.com/news/security/iobit-forums-hacked-to-spread-ransomware-to-its-members/ (2021-01-18)
- https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/kotzias (USENIX Security 2016, pp. 739-756)
- https://www.techradar.com/reviews/avast-driver-updater (2024-04-22) ; https://www.techradar.com/reviews/avg-driver-updater (2024-09-17)
- https://www.guidingtech.com/driver-booster-14-review-is-it-still-the-best-way-to-keep-your-pc-running-smoothly (2026-10-30)
