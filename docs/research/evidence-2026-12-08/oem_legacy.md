# oem_legacy: OEM and motherboard-vendor driver sources for older PC models

Checked 2026-12-08. Scope: PCs that shipped with Windows 7, 8 or 8.1 (roughly 2009 to 2016) and now run Windows 10 or 11 x64.

This report builds on `docs/research/oem_sources.md` (2026-12-07), which covered mostly current models. It does not repeat that file. Section 2 lists where it is wrong or outdated for old models. Peer reports from the same round cover other ground:

- Microsoft channels and signing policy: `microsoft_legacy.md`
- Chip and peripheral vendors: `component_legacy.md`
- Third-party tools: `competitors_*.md`

## 0. Method, evidence types and limits

Evidence labels used below:

- **(P)** An official page or document that I opened and read.
- **(O)** Direct observation of an official server: HTTP status and headers, plus XML, HTML or text bodies only.
- **(S)** A search-engine snippet that names an official page I could not open. Findings that rest on (S) are never marked verified.
- **(C)** The project's own earlier research or a peer report.

Limits:

- **No binaries.** No .exe, .cab, .zip or .msi was downloaded. File existence and size come from HEAD requests only. So I did not inspect the Authenticode signer, WHQL catalog or INF content of any legacy package. Everything about package signing below comes from vendor text, not from looking at a package.
- **Public examples only.** I used generic, public model identifiers: Lenovo machine types such as 2325, Dell Latitude E6430, and HP platform IDs taken from HP's own CVA files. Nothing about this computer was sent to any service.
- **Blocked sites.** These blocked or failed automated access:
  - Lenovo support sites: 403.
  - Acer: timeouts.
  - MSI and Gigabyte: 403.
  - ASRock: bot protection.
  - Sony US and EU: 403.
  - The legacy Toshiba support site: unreachable.
  - Dynabook EMEA: TLS error.
  - Fujitsu: a client-side app shell. The local sandbox refused one direct probe, and I did not retry it.
- **Search budget.** The WebSearch budget ran out part-way through. Section 11 lists the gaps that remain. A follow-up message can continue the search.

Raw evidence (XML catalogs, HTML pages, CVA text, probe output) is in `%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\raw\`, with scripts in the parent folder.

## 1. Key conclusions

1. **Lenovo is the deepest official machine-readable source for old PCs.**
   - Per-machine-type catalogs exist at `https://download.lenovo.com/catalog/<MT>_<OS>.xml` with OS keys WinXP, WinVista, Win7, Win8, Win10 and Win11. The Win81 key returns 404.
   - The catalogs appear to be regenerated daily: every one whose headers I saved (MTs 2325 and 20BS) had Last-Modified 2026-12-08, the day of the check.
   - ThinkPads from 2007 to 2010 have 90 to 140 packages per XP or Vista catalog and 42 to 55 per Win7 catalog. Several 2012 to 2015 ThinkPads and ThinkCentres also have Win10 packages. Older consumer (IdeaPad-class) machine types have almost nothing.
   - Legacy descriptors differ from the current ones in `oem_sources.md`: most use a 40-hex SHA-1 `<CRC>` and carry no XML-DSig.
   - Lenovo's System Update tool is being retired: maintenance ended 2026-10-31 and end of life is 2027-03-31 [partially verified]. Whether the catalogs outlive the tool is unknown.
2. **Dell still serves a static legacy archive, but it is marked for retirement.**
   - `https://downloads.dell.com/published/pages/` has per-model pages that still link Win7, Win8, Win8.1 and XP driver-pack CABs, WinPE CABs and DUPs over HTTPS, including superseded revisions. The index page says it will be retired, with no date.
   - Dell's current KB pages list only Win10 and Win11 packs. Their oldest Latitudes are 2015 to 2016 models (E7470, E5470 and others).
   - The Driver Pack Catalog KB still describes packs for XP through 8.1, but with three limits: only the latest pack per model and OS, MD5 only, and HTTP or FTP base locations allowed.
3. **HP dropped legacy tooling, but most old SoftPaqs are still online.**
   - SoftPaq Download Manager was retired on 2019-07-31.
   - The x64 driver-pack matrix has no Win7 or Win8.1 columns. The x86 matrix (frozen 2023-10-04) lists only Win7 32-bit packs.
   - HPIA reference files for Win10 (1607 and 1809, a few up to 22H2) exist for 36 of 82 older business platform IDs. None exist for the 2011 to 2012 notebooks or for consumer Spectre and ENVY models.
   - Old SoftPaqs remain on `ftp.hp.com` over HTTPS. Pre-2016 CVA files carry no hashes unless HP regenerated them; many were regenerated on 2019-12-21 with MD5 and SHA-256.
4. **ASUS legacy pages have no hashes and include non-WHQL drivers.** They still list Win7, 8 and 8.1 downloads (plus Win10 for Z77-era boards) with files on `dlcdnets.asus.com`. The embedded `sha256` and `Sign` fields are empty for 14 of 14 sampled entries. ASUS itself labels 3 of the 5 Win10 packages for the P8Z77-V board as not digitally signed and not WHQL-tested.
5. **Microsoft Surface has a dated lifecycle and keeps archives online.**
   - Devices released before 2021 get at least 4 years of driver and firmware servicing, and the policy publishes end-of-servicing dates.
   - Old Download Center pages are still online with build-specific MSIs or ZIPs, including Windows 8.x build 9600.
   - Microsoft's documented rule is to pick the MSI for the closest lower build.
   - The MSIs bundle firmware, which conflicts with the project's no-firmware non-goal.
6. **Panasonic Toughbook has official Win7 packs.** The "Driver Pack for Enterprise" (CAB) and One-Click Bundle listings still include Win7 32 and 64-bit for CF-19 mk7, CF-31 mk3/mk4 and FZ-G1 mk1 to mk4. The files come through `na.panasonic.com`, which redirects to an Amazon S3 bucket. No hashes are published.
7. **Samsung (one model checked).** The UK page of a 2012 notebook still lists 51 downloads for XP, Win7 and Win8, with OS metadata in embedded JSON. Files are served over HTTPS. No hashes.
8. **Sony VAIO (Japan only).** Sony ended VAIO update programs in stages from 2023-03-31 and shut four VAIO support servers on 2026-06-30. Sony US and EU were unreachable. VAIO Corporation supports only its own models.
9. **No usable evidence; these stay link-out.** Acer group, MSI, Gigabyte, ASRock, Fujitsu, legacy Toshiba. Medion is only partly checked.
10. **How often old OEM packages contain WHQL INFs usable on Windows 10/11 is unknown.** No vendor, Microsoft or academic source I found gives a number. The indicators are mixed:
    - Deployment packs are INF-based by design: Dell CABs, HP driver packs, Lenovo SCCM packs, Panasonic Enterprise CABs.
    - Consumer and motherboard downloads are mostly setup EXEs or ZIPs.
    - ASUS openly ships non-WHQL Windows 10 drivers for 2012 boards.

    This has to be measured in a lab fixture study (design implication 20).
11. **Factory driver folders are undocumented and writable.** No vendor source I could open documents C:\Drivers, C:\SWSetup, C:\Dell\Drivers or C:\eSupport. Windows documents only the generic DevicePath mechanism. The default ACL on C:\ lets any authenticated user modify subfolders created under it. Treat these folders as untrusted input: verify like a download and never run anything from them. Ignore recovery partitions.

## 2. Corrections to `oem_sources.md` (2026-12-07) and to ARCHITECTURE assumptions

| Prior item | Prior statement (paraphrased) | Finding for old models (2026-12-08) | Verdict |
| --- | --- | --- | --- |
| LEN-1; ARCHITECTURE 9.5 | Catalogs are `<MT>_Win10/Win11.xml`; the adapter falls back from Win11 to Win10 | Keys WinXP, WinVista, Win7 and Win8 also exist (Win81 is 404). Win8 catalogs hold the 8.1 packages (descriptor names carry `w81`, `win81`, `8164`) | Incomplete |
| LEN-2; ARCHITECTURE 9.5 | Descriptor `<CRC>` is a 64-hex SHA-256, checked on the package EXE | In the X230 (MT 2325) Win7 catalog, 66 of 81 `<CRC>` values are 40-hex and matched SHA-1 (7 of 7 unchanged readmes). Only 15 are 64-hex SHA-256 (2 of 2 matched) | Contradicted for legacy descriptors |
| LEN-3 | All 12 sampled descriptors carry XML-DSig | 32 of 41 X230 Win7 descriptors have no signature. The 9 signed ones use rsa-sha1 (republished 2017 to 2018) | Contradicted for legacy descriptors |
| LEN-4 | catalogv2.xml is Win10/11; catalog.xml unchanged since 2021-07-28 | Confirmed. catalog.xml still lists win7 and win81 packs, but only as links to support.lenovo.com HTML pages (some `http://`), which return 403 to non-browser clients | Extended |
| ARCHITECTURE 9.5, key rule | MT = first 4 characters of the system product name | The 5-character key `20344` returns a valid catalog (Win7 count 1, others 0). Truncating to 4 characters may break older consumer models | New risk |
| HP-1 | `OsVer` runs from 1809 to 25H2 (CMSL docs) | The server also holds `10.0.1607` reference files for many 2013 to 2015 platforms. No 6.1 or 6.3 files were found | Extended |
| HP-3 | CVA 2.1A6 carries MD5, SHA-256 and SHA-512 | Pre-2016 CVAs (`CVA Version=1` or `2`) carry no hash fields. Many were regenerated as 2.1A6 with MD5 and SHA-256 only; SHA-512 appears only on recent ones | Outdated for legacy |
| HP-5 | Driver packs are INF-based; x86 and x64 matrices exist | x64 matrix: Win10 1703+ and Win11 only, packs from 2015 on. x86 matrix: frozen 2023-10-04, only Win7 32-bit packs | Extended |
| DELL-1 to DELL-3 | Catalog set; MD5 or SHA fields per the XSD | The Driver Pack Catalog KB states XP to 8.1 packs, latest only, MD5 only, HTTP and FTP base locations. The static legacy archive (not in the prior research) still serves superseded packs | Extended; contradicts the KB's removal claim at file level |
| ASUS-1 | Support pages list a SHA-256 for each file | Legacy pages: `sha256` is empty for 14 of 14 entries, and `Sign` is empty too | Contradicted for legacy |
| ACER-1, MSI-1 | Unverified | Still unverified. eMachines redirects to Acer's legacy-products page; `download.msi.com` redirects to `download-2.msi.com` | Unchanged |
| MS-1 | Surface: per-model MSIs, no catalog | Old models have end-of-servicing dates, archives stay online, the closest-lower-build rule applies, and Surface Pro 2 ships ZIPs | Extended |
| ALLOW-1; ARCHITECTURE 9.10 | `dlcdnets.asus.com` partly verified | HTTPS 200 for 2013 to 2016 legacy paths (Amazon S3) | Host verified; still not needed |
| ARCHITECTURE 11.3 | v1 extracts CABs only | Legacy Surface Pro 2, ASUS and Samsung packages are ZIPs | Gap: these stay link-out |

## 3. Findings by vendor

Each finding has an ID, a status and its sources. Section 12 lists the full URLs.

### 3.1 Lenovo (ThinkPad, ThinkCentre, IdeaPad)

**LEN-L1 [verified] Per-machine-type catalogs exist for every Windows generation from XP to 11.**

URL pattern: `https://download.lenovo.com/catalog/<MT>_<OS>.xml`, with OS keys WinXP, WinVista, Win7, Win8, Win10 and Win11 (HTTPS, text/xml).

- **No Win81 key.** `<MT>_Win81.xml` returned 404 for both MTs tried (2325, 20BS). The Win8 catalogs carry the 8.1 packages instead: their descriptor names include `gmio10ww_w81`, `n1qvub3w_win81`, `grra07ww_w81`, `nz1w303w_8164` and `n11h107w_81`.
- **Freshness.** Every catalog whose headers I saved (2325 and 20BS, all OS keys) had Last-Modified 2026-12-08, the day of the check. This matches the daily rebuild seen in prior research (LEN-1).
- **Missing catalogs.** Some MT and OS pairs returned no catalog at all, for example 3626_Win10, 0831_Win10 and the XP and Vista keys of 80E5 and 80JH. The response had no `count` attribute; most likely a 404, but not checked one by one.

Package counts on 2026-12-08 (models in brackets are well known but were not re-checked on a Lenovo page):

| MT | XP | Vista | 7 | 8 | 10 | 11 |
| --- | --- | --- | --- | --- | --- | --- |
| 7735 (R61) | 124 | 140 | 49 | 5 | 0 | 0 |
| 6457 | 114 | 127 | 42 | 4 | 0 | 0 |
| 2537 and 2516 (T410 family; identical catalogs) | 95 | 106 | 55 | 18 | 0 | 0 |
| 3626 (X201) | 90 | 103 | 45 | 16 | none | 0 |
| 0831 | 97 | 105 | 51 | 15 | none | 0 |
| 4236 | 42 | 50 | 61 | 26 | 6 | 1 |
| 2325 (X230) | n/a | n/a | 41 | 52 | 25 | n/a |
| 20AN | 2 | 1 | 50 | 63 | 46 | 2 |
| 20BS | n/a | n/a | 31 | 30 | 31 | 3 |
| 20BV | 1 | 1 | 47 | 40 | 42 | 2 |
| 10A6 (ThinkCentre M93/M93p family) | 8 | 6 | 54 | 60 | 21 | 0 |
| 3227 (ThinkCentre M92/M92p family) | 18 | 7 | 32 | 56 | 5 | 0 |
| 80E5 (consumer) | none | none | 2 | 1 | 8 | 0 |
| 80JH (consumer) | none | none | 2 | 2 | 5 | 0 |
| 20344 (consumer, 5-character key) | 0 | 0 | 1 | 0 | 0 | 0 |

"n/a" means not requested; "none" means no catalog came back.

Sources: (O) the catalog URLs above, e.g. `https://download.lenovo.com/catalog/2325_Win7.xml`, `.../20BS_Win10.xml`, `.../2325_Win81.xml` (404).

Implication: for ThinkPad and ThinkCentre models the official data reaches back to the factory OS. Consumer lines are effectively not covered.

**LEN-L2 [verified] Legacy descriptor hashes and file layout.**

- **Hosts.** All 41 `<location>` URLs in 2325_Win7.xml are HTTPS on download.lenovo.com, under `/ibmdl/pub/pc/pccbbs/mobiles/`, `/pccbbs/mobiles/`, `/pccbbs/thinkvantage_en/` and `/mobilesjp/`.
- **Catalog checksum.** The catalog's `<checksum type="sha256">` equalled the descriptor's SHA-256 (3 of 3 checked).
- **Descriptor `<CRC>`.** Its meaning depends on the publishing era: 40 hex characters is SHA-1, 64 is SHA-256 (see section 2).
- **Size.** The installer `<Size>` equalled the HTTP Content-Length (2 of 2).
- **Old installers still served.** Installers from 2013 still return 200, for example `g1rw12ww_64.exe` and `gga109ww.exe` (HEAD only).
- **Descriptor contents.** Legacy descriptors declare:
  - `_OS` dependencies such as `WIN7-ENT.*` and `WIN7-HOMEBASIC.*`;
  - `_PnPID` or `HardwareID` dependencies (32 in the Intel HD 4000 graphics descriptor);
  - an Inno-style `<ExtractCommand>` (`<file>.exe /VERYSILENT /DIR=%PACKAGEPATH% /EXTRACT="YES"`);
  - a vendor setup command line such as `SetupBD.exe /s` or `setup.exe /s`.
- **Firmware entries.** The X230 Win7 catalog also lists two "BIOS UEFI" category packages.

Sources: (O) `2325_Win7.xml`; descriptors `g1d557ww_2_.xml`, `gga109ww_w78_2_.xml`, `g1rw12ww_64_2_.xml`; readmes `g1rw12ww.txt`, `gga109ww.txt`, `g1d557ww.txt`, `n1qvub3w.txt`; HEAD of two EXEs.

**LEN-L3 [verified] Most legacy descriptors carry no XML signature.**

Of the 41 X230 Win7 descriptors, 32 have no XML-DSig. The other 9 are signed with rsa-sha1; they were republished in 2017 and 2018 and mostly carry 64-hex SHA-256 CRCs. Source: (O) the same descriptors, scanned with `lenscan.py`.

Implication: ARCHITECTURE 9.5 already makes XML-DSig optional. It must treat a missing signature as "absent", not as a failure.

**LEN-L4 [verified] Driver-pack catalogs do not cover Win7 or 8.x in usable form.**

- `catalogv2.xml` (Last-Modified 2026-12-01) lists 511 models with `win10`, `win11` and Win11 IoT SCCM packs only. The oldest packs are 2015 Win10 packs. There is no Win7 or 8.x entry.
- The older `catalog.xml` (frozen 2021-07-28, XML-DSig rsa-sha1) lists win764 (57), win732 (25), win81 (48) and win10 (823) entries. These point to `support.lenovo.com/downloads/ds…` HTML pages, some over `http://`, and those pages return 403 to non-browser clients.

Sources: (O) `https://download.lenovo.com/cdrt/td/catalogv2.xml` and `https://download.lenovo.com/cdrt/td/catalog.xml`.

**LEN-L5 [verified] Lenovo's own tools are documented for the legacy OS range.**

The System Update Solution Deployment Guide (7th edition, July 2017) says:

- System Update 5.x supports Windows 7, 8, 8.1 and 10. Update Retriever adds Windows Server 2008 and 2012.
- Its repository examples use OS, machine type and language triplets, such as Windows XP with MT 2373.
- Thin Installer returns an error when the CRC check of an update's executable fails.
- The setting that ignores CRC and size checks on readme and license files is on by default.

The Commercial Vantage Deployment Guide (updated 2026-08-11) describes:

- a Windows 10 Store app;
- a "Lite" mode that contains only System Update;
- a configurable System Update repository that can point to one built with Update Retriever.

Sources: (P) `tvsu5_mst_en.pdf` and `lenovo_commercial_vantage.pdf`. The docs.lenovocdrt.com SU chapter names no OS versions and no end-of-service information.

**LEN-L6 [partially_verified] Lenovo end-of-support notices.**

Search snippets attribute the following to Lenovo support pages that returned 403 to me:

- **End of Development Support** notices on old products: no further software updates; support resources provided as-is; warranty repair continues.
- **System Update retirement:** maintenance ended 2026-10-31; end of life on 2027-03-31, after which it is no longer downloadable; customers should move to Commercial Vantage.
- A search-result title shows the System Update download page still naming Windows 7.

One search summary instead sourced the dates to a third-party site. No Lenovo EOSL policy page could be opened.

Sources: (S) search results naming `pcsupport.lenovo.com`, `lenovomobilesupport.lenovo.com/.../ds012808` and `.../ds013489`; (O) 403 responses from `https://support.lenovo.com/us/en/solutions/ht074984`, `https://pcsupport.lenovo.com/us/en/solutions/ht074984` and `https://lenovomobilesupport.lenovo.com/hn/en/downloads/ds012808`.

### 3.2 Dell

**DELL-L1 [verified] The Driver Pack Catalog KB (000122176, version 11, modified 2026-11-09) says:**

- Packs are built for client operating systems such as XP, Vista, 7, 8 and 8.1, for x86 and x64, plus WinPE packs. It does not mention Windows 10 or 11.
- The catalog contains only the latest pack for each model and OS, and earlier versions are removed from the site with every update.
- The only hash is `hashMD5`. SHA-256 is not mentioned.
- HTTP and FTP are allowed for the base location by default.
- The catalog XML is delivered as a digitally signed CAB.

Source: (P).

Implication: the app must force HTTPS on `downloads.dell.com` and treat MD5 as a corruption check only.

**DELL-L2 [verified] Static legacy archive.**

- **Index.** `https://downloads.dell.com/published/pages/index.html` (Last-Modified 2020-09-11) says the page will be retired and points to Dell Support, with no date given. It has a "Retired Models" section and 5,054 unique product-page links.
- **Latitude E6430 page.** `latitude-e6430.html` has 815 unique download links, relative paths on downloads.dell.com:
  - 54 CABs: E6430 Win7 A10 to A13, Win8 A05 to A06, Win8.1 A02 to A03, Win10 A00 to A01, an XP CAB, and WinPE 3.0, 4.0, 5.0 and 10.0 CABs in several revisions;
  - 529 EXEs (DUPs, WN32 and WN64 names);
  - 59 ZIPs, 20 MSIs, release notes and other files.
- **Downloads still work.** 12 of 12 sampled files returned HEAD 200 over HTTPS, including the superseded Win7 A12 CAB (2015) next to A13 (2016).
- **Insecure links.** The page's product-support links use `http://www.dell.com`.

Sources: (O) both pages and the HEAD samples.

Implication: at file level, superseded packs are still downloadable, which contradicts the KB's removal statement. The archive is HTML only, so any use of it would be scraping.

**DELL-L3 [verified] Current Dell pages are Windows 10/11 only.**

- The Latitude driver-pack family page (000109893, version 240, 2026-11-13) has only Windows 10 and 11 columns. Its oldest models are E7470, E7270, E5570, E5470, E5450/5450 and E5270, each with a Win10 pack and Win11 "Not Applicable". E6430, E6440 and E7450 are absent.
- KB 000124139 (version 30, 2026-11-02) says pack delivery is moving from .cab to DUP format, while older packs keep .cab.

Sources: (P).

**DELL-L4 [verified] The Dell Command | Deploy FAQ (000177999, version 6, 2026-06-01) notes these Windows 7 caveats:**

- KMDF 1.9 is inbox, which matters for drivers with newer co-installers.
- SHA-2-signed drivers need KB3033929 on Win7 x64.
- The Win7 USB stack supports USB 2.0 only.
- Drivers that cannot be installed through INF are left out of the driver cabs.

Source: (P). Implication: Dell's packs are INF-based. Win7 packs are tuned to Win7 limits, not to Win10/11.

**DELL-L5 [verified] Dell tooling and catalog availability.**

- The Dell Command | Update 3.1 User's Guide (May 2020) lists Windows 7, 8, 8.1 and 10 as supported, 32 and 64-bit.
- The DUP User's Guide (June 2020) says a missing Digital Signatures tab means the package is not signed. So unsigned DUPs are a documented possibility.
- On downloads.dell.com, `CatalogPC.cab` (Last-Modified 2026-06-23) and `DriverPackCatalog.cab` (2026-11-24) are served. The plain XML names (`DriverPackCatalog.xml`, `CatalogPC.xml`, `Catalog.xml`, `CatalogIndexPC.xml`) return 404.

Sources: (P) both guides; (O) HEAD.

Not verified: whether today's DriverPackCatalog still lists Win7 or 8.1 packs for E6430-era models (the CAB was not opened), and whether such old models appear in the CatalogIndexPC per-platform catalogs.

**DELL-L6 [unverified]** Dell articles reported in search snippets: no Windows 7 drivers for 7th-generation and later CPUs (SLN304217), and a Windows 7 end-of-support article (000132067). Not opened.

### 3.3 HP

**HP-L1 [verified] SoftPaq Download Manager retirement.** HP retired SDM on 2019-07-31. HP said SDM would keep working and keep access to SoftPaqs for products launched before that date. SDM's own catalog location is unknown: `ftp.hp.com/pub/caps-softpaq/ProductCatalog/ProductCatalog.{zip,cab,xml}` returned 404. Sources: (P) `SDM_EOL.pdf`; (O) 404s.

**HP-L2 [verified] Driver-pack matrices.**

- **x64 matrix** (Last Updated 2026-12-04, source catalog 1.0.7.435):
  - Columns: Windows 10 64-bit from 1703 to 22H2, Windows 11 from 21H2 to 26H2, and the IoT LTSB/LTSC editions. No Win7 or Win8.1 column.
  - Pack release dates run from 2015 to 2026.
  - It still covers some 2013 desktops and workstations with 2015 to 2017 Win10 packs. For example, the Z230 maps to sp72465 (2015) across many Win10 releases. The EliteDesk, ProDesk and ProOne G1 families and the Z440 are also listed.
  - None of these strings appear: 8470p, 8570p, EliteBook 840 G1/G2/G3, ProBook 450 G1/G2, ZBook 15 G1/G2, Z420.
- **x86 matrix** (Last Updated 2023-10-04, catalog 1.0.6.305): columns Win10 32-bit 1607 to 1803, Win8.1 32-bit and Win7 32-bit. All 14 listed packs sit only in the Win7 32-bit column; they were released 2012 to 2019 (for example sp58948, sp61535, sp66436).
- **Format.** The Driver Packs page says the packs contain drivers in INF-based installation format.

Sources: (O) both matrices; (P) the driver-packs page.

**HP-L3 [verified] HPIA reference files for old platforms.**

I took 82 platform IDs from the `SysId` entries of old CVA files and sent HEAD requests for `https://hpia.hpcloud.hp.com/ref/<pid>/<pid>_64_<v>.cab` with v = 10.0.1607, 10.0.1809, 10.0.2009, 10.0.22h2 and 11.0.22h2. Results:

- **36 platforms have at least one Win10 file; 46 have none.**
- **2011 to 2012 EliteBook and ProBook notebooks:** none. Examples are 8460p, 8560p, 8470p, 8570p, 2570p and the 4x30s to 4x45s ProBooks; the one exception is the 8770w, with 1607 only.
- **2013 to 2015 business models:** 1607 and usually 1809. This covers the EliteDesk, ProDesk and EliteOne G1 families, ProBook 440/450/470 G0 (1607 only) and EliteBook 740/840 G2 (1607 and 1809).
- **Workstations reach further:** the Z230 up to 2009, and the Z440, Z640 and Z840 up to 22H2.
- **Consumer Spectre x360 and ENVY IDs:** none.
- **11.0.22h2:** none of the 82.

Separately, no 6.1 or 6.3 reference files were found. The CMSL docs list `-Os win10|win11` only.

Sources: (O) HEAD results; (C) context7 mirror of HP CMSL docs.

**HP-L4 [verified] The SoftPaq archive and CVA formats.**

- **Still online.** SoftPaqs from 2008 to 2016 remain at `https://ftp.hp.com/pub/softpaq/sp<lo>-<hi>/sp<N>.{exe,cva,html}`. Roughly half of randomly chosen SoftPaq numbers returned 404, but HP numbering is sparse, so this says nothing about deletions.
- **CVA formats** in a 24-number sample (9 returned 404):
  - `CVA Version=1` (an XP audio driver, sp45678) and `CVA Version=2` (a Win7/8 Synaptics driver, sp58647) have no hash fields, no `DPB_Compliant` flag and no `[Devices_INFPath]`.
  - Many 2012 to 2017 SoftPaqs have CVAs regenerated in `CVASyntaxVersion=2.1A6` with `SoftPaqMD5` and `SoftPaqSHA256` but no SHA-512 (for example sp64332, sp69349, sp70001, sp71089). These were regenerated on 2019-12-21, and their EXEs show Last-Modified December 2019 to January 2020; why the EXEs changed is unverified.
- **OS keys** in CVAs: `W732`, `W764`, `W832`, `W864`, `W8.164` and `WT64_1607` onward.
- **Flags and device IDs.** `DPB_Compliant=1` with `[Devices_INFPath]` appeared in 2 of the 5 regenerated driver CVAs sampled. `[Devices]` PnP-ID lists were present in all driver CVAs sampled. A Synaptics CVA states a WHQL-certified driver. Driver-pack SoftPaqs (sp72465, sp92706) have `SilentInstall="na"`.

Sources: (O) the CVA files.

**HP-L5 [unverified]** A forum post said HP retires consumer models from support after about 10 years and leaves the files on ftp.hp.com. Search snippet only. No HP retention policy was found.

### 3.4 ASUS (notebooks and motherboards)

**ASUS-L1 [verified] Legacy files are still listed and served, without hashes.**

- **Pages checked.** Support pages for the P8Z77-V and P8P67 boards and the N56VZ and K53SV notebooks still list Win7, Win8 and Win8.1 downloads, and Win10 for the boards. The data sits in embedded page JSON with fields `DownloadUrl`, `sha256` and `Sign`.
- **No hash, no signing info.** All 14 entries read had `sha256=""` and `Sign=""`.
- **Still served.** The files are on `https://dlcdnets.asus.com/pub/ASUS/...`, served from Amazon S3, and return 200 for items dated 2013 to 2016.

Sources: (O) `https://www.asus.com/supportonly/<model>/helpdesk_download/` for the four models, plus HEAD.

**ASUS-L2 [verified] ASUS labels some Windows 10 drivers for 2012 boards as unsigned.** For the P8Z77-V:

- 3 of 5 Win10 entries (Intel MEI, Intel chipset, Intel VGA, all 2015-09-23) carry an ASUS note that the Windows 10 driver is not digitally signed and was not WHQL-tested.
- One audio package is labelled WHQL.

The K53SV also has a USB 3.0 package named as beta. Source: (O).

Implication: under D8 these would be rejected anyway. Keeping ASUS as link-out (9.6) is right.

### 3.5 Acer, Gateway, Packard Bell, eMachines

**ACER-L1 [partially_verified]**

- `https://www.emachines.com/` redirects (301) to `https://www.acer.com/support/legacy-products`. The redirect is verified; the content is not (acer.com timed out).
- `https://www.packardbell.com/` now serves a lifestyle-products brand site. Its HTML had no PC support links.
- `https://www.gateway.com/` timed out.
- `https://global-download.acer.com/` returned 200; only its title was readable.

Acer's legacy driver coverage, hashes and retention are unverified.

### 3.6 MSI, Gigabyte, ASRock (motherboards and MSI notebooks)

**MB-L1 [unverified]**

- **MSI:** `www.msi.com` returns 403; `download.msi.com` redirects to `download-2.msi.com`.
- **Gigabyte:** the GA-Z77X-UD3H support page returns 403; the `download.gigabyte.com` root returns 404.
- **ASRock:** the Z77 Extreme4 page is behind bot protection; `download.asrock.com` returns 403.

Legacy OS listings, hashes and signing are unknown for all three. ASUS boards are covered in ASUS-L1 and ASUS-L2.

### 3.7 Toshiba and Dynabook

**TOSH-L1 [partially_verified]**

- `https://support.dynabook.com/drivers` serves only the Americas (excluding Brazil), Australia and New Zealand. It lists current lines: Portégé, Tecra, Satellite Pro and E-series.
- The only lifetime statement found is that BIOS updates are available for at least five years after end of production. Nothing covers drivers. No Windows 7 or 8.1 content was found.
- `support.toshiba.com` was unreachable, and `emea.dynabook.com` failed TLS.

Sources: (P) `support.dynabook.com/drivers` and `sscontent?contentId=4005607`. Coverage of Win7-era Toshiba models is unverified.

### 3.8 Fujitsu

**FUJ-L1 [unverified]** `support.ts.fujitsu.com`, its `/DeskUpdate/` path and `download.ts.fujitsu.com` all return the same client-side app shell, titled "FSAS Technologies, Product support". `ftp.ts.fujitsu.com` shows a login page. The content could not be read, and one direct probe was refused by the local sandbox. Legacy coverage and the DeskUpdate catalog format are unknown.

### 3.9 Samsung notebooks

**SAM-L1 [verified for one model]**

- **Page.** `https://www.samsung.com/uk/support/model/NP900X3C-A01UK/` (a 2012 Series 9) lists 51 downloads. Its embedded JSON has `osList` codes: Win XP (20 files), Windows 7 32/64-bit (20), Win7 SP1, Win7 32-bit, Win7 64-bit, and "Windows 7 / Windows 8".
- **Downloads.** Links point to `https://org.downloadcenter.samsung.com/downloadfile/ContentsFile.aspx?...&VPath=...`, which redirects to `https://downloadcenter.samsung.com/content/...`. A 2012 touchpad ZIP returned 200, and HTTP is redirected to HTTPS.
- No hashes are published.

Source: (O).

### 3.10 Sony VAIO and VAIO Corporation

**SONY-L1 [verified, Japan only]** Two notices on www.sony.jp:

- **2022-08-25:** following Microsoft's end of Windows 8.1 support on 2023-01-10, Sony would end VAIO update programs in stages from 2023-03-31.
- **2026-04-28:** the servers `search.vaio.sony.co.jp`, `vcl.vaio.sony.co.jp`, `qa.support.sony.jp` and `qa-search.support.sony.jp` ended operation on 2026-06-30. Links to them from installed VAIO software and e-manuals may now break. Support information continues at `https://www.sony.jp/support/vaio/index.html`.

Sources: (P) `https://www.sony.jp/support/vaio/info2/20220825.html` and `https://www.sony.jp/support/vaio/info2/20260428.html`.

**SONY-L2 [partially_verified]** Sony US and EU support returned 403, so their VAIO driver availability is unknown. `support.vaio.com` (VAIO Corporation) covers only VAIO Corporation's own models.

### 3.11 Panasonic Toughbook

**PANA-L1 [verified] Official Win7 driver packs.**

- **Portal.** `https://global-pc-support.connect.panasonic.com/` has a driver section and "Development Support Tools (Driver Pack)", which offers "Driver Pack for Enterprise" (CAB) and "One-Click Bundle" items.
- **Win7 packs** (32 and 64-bit) are listed for CF-19 mk7, CF-31 mk3 and mk4, and FZ-G1 mk1 to mk4. No Win8.1 packs were seen.
- **Win10 bundles** are tied to specific releases, for example CF-54 mk3 for Windows 10 1607, released 2017-07-19.
- **Downloads.** They go through `https://na.panasonic.com/computer/cab/PDP_...cab`, which redirects (301) to `pna-b2b-storage-mkt.s3.amazonaws.com`. The Win7 PDP CABs are about 2 GB, Last-Modified 2021-05-22.
- No hashes are published. The menu also offers a Recovery Image Download Service, which is out of scope (OS images).

Sources: (P) portal pages; (O) HEAD and redirect.

### 3.12 Microsoft Surface (older models)

**SURF-L1 [verified] Lifecycle policy** (Learn page, updated 2026-11-18):

- Devices released before 2021-01-01 get driver and firmware updates for at least 4 years; devices released later get at least 6. Any extension is announced.
- End-of-servicing dates for older models:

| Date | Models |
| --- | --- |
| 2017-04-11 | Surface RT, Surface Pro |
| 2018-04-10 | Surface 2, Surface Pro 2 |
| 2021-11-13 | Surface Pro 3, Surface 3, Surface Book, Surface Pro 4, Book with Performance Base, Studio (1st gen), Laptop (1st gen) |
| 2022-08-02 | Surface Go |
| 2022-11-20 | Surface Go LTE |
| 2023-06-30 | Surface Book 2 |
| 2024-01-15 | Surface Pro (5th gen) |
| 2024-10-02 | Surface Studio 2 |
| 2024-12-30 | Surface Go 2 |
| 2025-04-01 | Surface Book 3 |

- After that date, a device gets no drivers or firmware newer than those listed in Surface update history.

Source: (P).

**SURF-L2 [verified] Archived downloads stay online.**

- **Surface Pro 3** (`details.aspx?id=38826`): shows an end-of-servicing notice. The MSIs are tied to Windows builds: `SurfacePro3_Win10_14393_…`, `_15063_…`, `_16299_…`, `_17134_…`, `_18362_…` and `SurfacePro3_Win8x_9600_…`.
- **Surface Pro 2** (`id=49042`): ships ZIPs, `SurfacePro2_Win10_160501_2.zip` and `SurfacePro2_Win8x_160501_2.zip`.
- **Other IDs.** The support page lists 49038 (Surface Pro), 49498 (Pro 4), 55484 (Pro 5th gen), 56278 (Pro LTE) and 57514 (Pro 6).
- **Build rule.** Microsoft's instruction: if no MSI matches the installed build, pick the closest lower build.
- **Files.** They are served over HTTPS from download.microsoft.com (HEAD 200, Last-Modified 2025-02-17 on a sample). No hashes are shown.

Sources: (P) the two Download Center pages and the Surface Pro driver page; (O) HEAD.

Implication: these MSIs bundle firmware, and the project's non-goals exclude firmware flashing. Pro 2 packages are ZIPs. Keep Surface as link-out.

### 3.13 Medion

**MED-L1 [partially_verified]** `https://service.medion.com/en/downloads` looks products up by MSN, an 8-digit article number starting with 1, 3 or 5, or by model number. The host `download2.medion.com` responds. Legacy coverage, hashes and retention were not checked.

### 3.14 Signing of old OEM packages

**SIGN-L1 [verified] Driver Signing Policy roots** (ms.date 2024-08-19):

- On Windows 10 1607 and later with Secure Boot, kernel drivers must chain to Microsoft Root Authority 2010, Microsoft Root Certificate Authority or Microsoft Root Authority.
- Drivers for Windows 7, 8 and 8.1 were signed through the HCK.
- Cross-signed drivers are still allowed in a few cases: after an upgrade, with Secure Boot off, or with an end-entity certificate issued before 2015-07-29.
- In the root store of a stock Windows 11 (build 26200) machine, Microsoft Root Authority expired on 2020-12-31 (thumbprint A43489159A520F0D93D032CCAF37E7FE20A8B419). Microsoft Root Certificate Authority expired on 2021-05-09/10, depending on time zone (CDD4EEAE6000AC7F40C3802C171E30148030C072). The current roots, Microsoft Root Certificate Authority 2010 and 2011, are valid until 2035 and 2036.

Sources: (P) the Driver Signing Policy page; (O) local root store.

See peer `microsoft_legacy.md` section 5 (items G4, G5, G8, G9) for:

- the SHA-1 retirement;
- expired-root validation rules;
- the 2026 removal of trust for cross-signed drivers on Windows 11 24H2 and later;
- the open lab question about revocation checks on these chains.

**SIGN-L2 [verified] Signature Score and PnP signing requirements.** Both pages were opened. A WHQL signature for an older OS still ranks as WHQL for system classes whose LowerLogoVersion is low. A PnP catalog must be WHQL-signed or release-signed. Details are in peer `microsoft_legacy.md` G1 to G3; they are not repeated here.

**SIGN-L3 [partially_verified] Share of WHQL INFs in old OEM packages.** No primary source gives a number. Indicators:

- Dell, HP and Lenovo deployment packs are INF-based by design (DELL-L4, HP-L2, LEN-L4). Dell leaves out drivers that cannot be installed through INF.
- The HP CVA flag `DPB_Compliant` marks SoftPaqs that can be installed through INF; it was set in 2 of 5 regenerated CVAs sampled.
- Lenovo legacy packages are vendor setup EXEs with an extract mode (LEN-L2).
- ASUS says 3 of 5 Win10 packages for a 2012 board are not WHQL (ASUS-L2).

A fixture study is needed (design implication 20).

### 3.15 Local official sources

**LOCAL-L1 [verified] Windows search order and DevicePath.**

- Windows 10 first installs the best match from the driver store.
- It then searches Windows Update and the folders listed in `DevicePath` for a better match. Since 1703, if the store already has a match, Windows Update waits for the daily scan.
- `DevicePath` is a REG_EXPAND_SZ under `HKLM\Software\Microsoft\Windows\CurrentVersion`. It defaults to `%SystemRoot%\INF`, and administrators can append local or network folders to it.
- Packages found there are staged into the driver store before install.

Sources: (P, via context7) the MicrosoftDocs pages `how-windows-selects-a-driver-for-a-device.md`, `preloading-driver-packages.md` and `step-2--a-driver-for-the-device-is-selected.md`.

**LOCAL-L2 [verified] Push-button reset on Windows 10/11.** It is image-less: a separate recovery image on a local partition or media is no longer required or supported. Reset restores the OS and INF-based drivers to an updated state. Source: (P) the push-button reset overview (updated 2024-08-23).

Implication: a Win7- or Win8-era factory recovery partition is not part of Windows 10/11 recovery, and its contents are vendor-specific (undocumented in what I opened).

**LOCAL-L3 [verified observation] Default ACL on C:\.** On stock Windows 11 build 26200, Authenticated Users get Modify inherited by subfolders and files ((OI)(CI)(IO)(M)) and may create folders at the root (AD).

Implication: folders such as C:\Drivers or C:\SWSetup can be changed by any local user unless their creator set an explicit ACL. Factory ACLs were not checked.

**LOCAL-L4 [unverified]** None of the vendor documents I opened describe the factory folder names C:\SWSetup (HP), C:\Dell\Drivers (Dell), C:\eSupport (ASUS) or C:\Drivers. The Lenovo SU guide mentions only `C:\SWTOOLS\TOOLS\Admin` for policy templates. I could not search further.

## 4. Summary table

| vendor | legacy coverage | official host(s) | machine-readable? | hashes/signing | retention policy | evidence status |
| --- | --- | --- | --- | --- | --- | --- |
| Lenovo ThinkPad / ThinkCentre | Per-MT catalogs for XP, Vista, 7, 8.x, 10, 11. 2007 to 2010 ThinkPads: 90 to 140 packages (XP/Vista), 42 to 55 (Win7). Several 2012 to 2015 models also have Win10 packages | download.lenovo.com (HTTPS) | Yes: `catalog/<MT>_<OS>.xml` (undocumented, rebuilt daily) plus pcdDescriptor 0230 XML; catalog.xml and catalogv2.xml are no use for Win7/8 | Catalog SHA-256 of each descriptor; descriptor CRC is SHA-1 (legacy) or SHA-256; most legacy descriptors unsigned (9 of 41 rsa-sha1); EXE signer not inspected | End of Development Support notices; System Update maintenance ended 2026-10-31, EOL 2027-03-31 [partial]; no file-retention policy found | verified (catalogs, hashes); partially verified (EOL) |
| Lenovo IdeaPad / consumer | Nearly empty catalogs (0 to 8 packages); 5-character MT keys exist | download.lenovo.com | Same catalogs | Same | Same | verified (3 MTs) |
| Dell | KB: packs for XP to 8.1. Static archive: per-model Win7/8/8.1/XP CABs, WinPE 3.0 to 10.0, DUPs, superseded revisions still served | downloads.dell.com (HTTPS); archive product links use http://www.dell.com | DriverPackCatalog.cab and CatalogPC.cab (signed CABs with XML); archive is HTML only | Driver packs: MD5 only; catalog CABs signed; DUP guide allows for unsigned DUPs | KB: latest pack only, earlier removed (contradicted at file level); archive to be retired, no date | verified (KB, archive); unverified (legacy entries in today's catalogs) |
| HP | SoftPaqs from 2008 on; Win10 1607/1809 references for many 2013 to 2015 business platforms; none for 2011 to 2012 notebooks or consumer; x86 matrix has Win7 32-bit only | ftp.hp.com, hpia.hpcloud.hp.com (HTTPS) | Per-SoftPaq CVA (INI); HPIA reference CABs for Win10/11 only; matrices HTML; SDM catalog gone | Old CVAs: no hash. Regenerated: MD5 and SHA-256. Old EXE signer not inspected | SDM retired 2019-07-31; x86 matrix frozen 2023-10-04; no SoftPaq retention policy found | verified; consumer retention unverified |
| ASUS (notebooks and boards) | Win7/8/8.1 still listed (boards also Win10) | www.asus.com (pages), dlcdnets.asus.com (HTTPS, S3) | Undocumented JSON embedded in support pages | `sha256` and `Sign` empty; some Win10 drivers labelled not signed or not WHQL; a USB3 "beta" package | None found | verified (4 models) |
| Acer, Gateway, Packard Bell, eMachines | Unknown; eMachines redirects to Acer's legacy-products page | www.acer.com (timeouts), global-download.acer.com | Unknown | Unknown | Unknown | unverified |
| MSI (boards and notebooks) | Unknown | www.msi.com (403); download.msi.com redirects to download-2.msi.com | Unknown | Unknown | Unknown | unverified |
| Gigabyte (boards) | Unknown | www.gigabyte.com (403), download.gigabyte.com | Unknown | Unknown | Unknown | unverified |
| ASRock (boards) | Unknown | www.asrock.com (bot protection), download.asrock.com (403) | Unknown | Unknown | Unknown | unverified |
| Toshiba / Dynabook | Current lines only (Americas excluding Brazil, AU, NZ); legacy Toshiba site unreachable | support.dynabook.com | No (web UI) | None seen | BIOS for at least 5 years after end of production; nothing for drivers | partially verified |
| Fujitsu | Unknown | support.ts.fujitsu.com, download.ts.fujitsu.com (client app shell) | DeskUpdate exists; format unknown | Unknown | Unknown | unverified |
| Samsung notebooks | A 2012 model still has 51 XP/7/8 files | www.samsung.com; org.downloadcenter.samsung.com redirects to downloadcenter.samsung.com (HTTPS) | JSON (osList) embedded in page | None | None found | verified (1 model) |
| Sony VAIO (Sony-made) | Japan: update programs ended in stages from 2023-03-31; 4 servers shut 2026-06-30; US/EU unknown | www.sony.jp | No | n/a | Dated notices | verified (JP); unverified (other regions) |
| VAIO Corporation | Own models only | support.vaio.com | No | Unknown | Unknown | partially verified |
| Panasonic Toughbook | Win7 32/64-bit packs for CF-19 mk7, CF-31 mk3/4, FZ-G1 mk1 to mk4; Win10 bundles per release | global-pc-support.connect.panasonic.com; na.panasonic.com redirects to an S3 bucket | No (HTML pages) | None | None found | verified |
| Microsoft Surface (older) | End-of-servicing dates from 2017-04-11 to 2025-04-01; archived MSIs/ZIPs per build, including Win8.x 9600 | www.microsoft.com/download, download.microsoft.com (HTTPS) | No (HTML); file names encode the build | None published; MSI signer not inspected | At least 4 years (pre-2021) or 6 years (2021 on); archives kept after end of servicing | verified |
| Medion | Lookup by MSN; legacy coverage unknown | service.medion.com, download2.medion.com | No | Unknown | Unknown | partially verified |
| Local factory folders / recovery | Factory images of the original OS; undocumented | Local disk | n/a | None; user-writable by default ACL | n/a | partially verified |

## 5. Packaging and Windows 10/11 usability of old packages

What each vendor ships for its Win7/8.x-era models (from the vendor text and metadata cited above):

| Vendor | Package form | Driver content | What has to run to get to the INFs |
| --- | --- | --- | --- |
| Dell | Driver-pack CABs (Win7, Win8, Win8.1, WinPE); DUP EXEs | INF trees (per Dell's FAQ; not inspected) | Nothing for CABs (plain extraction); DUP `/drivers=` extraction |
| HP | Win7 32-bit packs only; SoftPaq EXEs | Packs: INF-based. SoftPaqs: INF folder named when the CVA sets `DPB_Compliant=1` | SoftPaq extraction (vendor code) |
| Lenovo | Setup EXEs with an extract mode; Win10/11 SCCM packs only in catalogv2 | Inside the EXE | The extract command (vendor code) |
| Panasonic | Enterprise CABs, One-Click Bundles | Not inspected | Unknown |
| ASUS, Samsung | ZIP or EXE | Not inspected | Unknown |
| Surface | MSI or ZIP bundles | Drivers plus firmware | Unknown |

Whether a Win7/8 INF installs on Windows 10/11 depends on three things none of these vendors publishes:

1. The INF decoration. NTamd64 without an OS version is accepted on any x64 Windows.
2. The catalog. It must be WHQL-signed and chain to a Microsoft root.
3. Driver-model limits, covered in peer `microsoft_legacy.md` section 7.

Vendor statements show the risk is real: ASUS ships unsigned Win10 drivers for 2012 boards, and Dell's FAQ ties its Win7 packs to Win7-specific frameworks.

The project's D8 rule (INF installs need a WHQL/WHCP catalog; vendor-only signatures are rejected) filters all of this automatically. What remains unknown is how much coverage is left after the filter.

## 6. Local official sources

| Source | Documented? | Safe to use? | Recommendation |
| --- | --- | --- | --- |
| C:\Drivers, C:\SWSetup, C:\Dell\Drivers, C:\eSupport | Not in any vendor document I could open | No by default: the default C:\ ACL lets authenticated users modify such folders; content is the factory OS's drivers | Never auto-scan hard-coded names. Optional later feature: the user picks a folder explicitly; the app copies it into its admin-only staging, then runs verification steps 5 to 10 there; only WHQL INFs; never run EXE, MSI or BAT found there |
| `DevicePath` entries (HKLM) | Yes (Microsoft) | Admin-set, but the folders themselves may be writable | May be listed as candidate local folders under the same rules; reading the registry value is harmless |
| Driver store (already staged packages) | Yes (Microsoft) | Admin-only store; packages were signature-checked at staging | Already covered by Windows' own matching (peer research) |
| Recovery partitions and media (Win7/8 era) | Vendor-specific, not documented in sources opened; Windows 10/11 PBR no longer uses a recovery image | No: proprietary formats, old OS, mounting needs privileges | Ignore |
| OEM recovery-image download services (e.g. Panasonic) | Vendor portal | OS images, out of scope | Ignore |

## 7. Official vendor tools for old models (comparison)

| Tool | Legacy OS support (documented) | Legacy model data | Verification | Status |
| --- | --- | --- | --- | --- |
| Lenovo System Update 5.x, Thin Installer, Update Retriever | SU: Win7, 8, 8.1, 10; UR also Server 2008/2012 (guide, July 2017); repository triplets include Windows XP | Per-MT catalogs (observed XP to 11) | Thin Installer fails on an executable CRC mismatch; readme/license CRC mismatches are ignored by default | Maintenance ended 2026-10-31; EOL 2027-03-31 [partially verified] |
| Lenovo Commercial Vantage | Windows 10 Store app (guide 2026-08-11); Lite mode = System Update only | Lenovo repository or an Update Retriever repository | Not documented in the guide sections read | Current |
| Dell Command Update 3.1 | Win7, 8, 8.1, 10 (32/64) (May 2020 guide) | Dell catalogs | Signature validation and a restore point before install (oem_sources.md DELL-5) | Current release's OS list not checked |
| Dell Command Deploy driver packs | KB: XP to 8.1; current pages: Win10/11 only | DriverPackCatalog plus the static archive | Signed catalog CAB; MD5 per pack | Pages for old models gone; files remain |
| HP SoftPaq Download Manager | Old Windows (EOL notice) | Former SDM catalog (location unknown) | Unknown | Retired 2019-07-31 |
| HP Image Assistant and CMSL | Win10/11 references (CMSL documents 1809 to 25H2; 1607 files observed) | 2013 to 2015 business platforms only | SoftPaq signature check (HPIA `/VerifySoftPaq`, oem_sources.md HP-7) | Current |
| Surface Download Center | Build-specific MSIs, including Win8.x 9600 | Archived per model | None published | Archives kept after end of servicing |

Third-party tools are compared in the peer `competitors_*.md` reports.

On legacy coverage the app can do better than these vendor tools in three ways:

- **Keep using vendor data the tools no longer read.** That means Lenovo's Win7 and Win8 catalogs, HP's 1607 and 1809 references, and Dell's catalog CABs. Each candidate is labelled as built for an older OS and is ranked below Microsoft or Win10/11 candidates.
- **Verify more strictly than the vendor tools:** WHQL catalogs required, SHA-1 and MD5 only as corruption checks.
- **Never run vendor installers silently.**

## 8. Design implications

These refer to ARCHITECTURE sections 9 to 11 and decisions D4, D5 and D8.

1. **Lenovo OS fallback chain.** Extend 9.5 from "Win11 then Win10" to "Win11, Win10, Win8, Win7", stopping at Win7.
   - XP and Vista catalogs are used only to explain in the UI that Lenovo published drivers for those systems only; they produce link-outs, never installs.
   - Candidates from the Win8 or Win7 catalog carry a new risk flag, proposed as `OlderOsPackage` (needs a CONTRACTS change and approval).
   - The ranking oracle (10.3) ranks them below any Win10/11 or Microsoft Update Catalog candidate for the same device.
2. **Lenovo `<CRC>`.** Accept 40 hex characters as SHA-1 and 64 as SHA-256, choosing by length. Both remain corruption checks only (11.2 step 3). Trust comes from three things:
   - the catalog's SHA-256 of the descriptor, fetched over HTTPS from the allow-listed host;
   - the container's Authenticode (step 4);
   - the extracted INFs' WHQL catalogs (steps 7 and 8).

   Fix the 9.5 text that says `<CRC>` is always SHA-256.
3. **Lenovo XML-DSig.** A missing XML-DSig on a descriptor is normal for legacy content and must not reject the package. Verify it only when present (rsa-sha1, expired certificates accepted, as 9.5 already says).
4. **Lenovo dependencies.** For fallback candidates, keep `_PnPID`/`HardwareID` matching but do not evaluate the descriptor's `_OS` dependency (it names WIN7 editions). The INF's own decorations and the WHQL check decide applicability. Keep the BIOS/firmware exclusion: legacy catalogs contain "BIOS UEFI" packages.
5. **Lenovo machine-type key.** Do not truncate blindly to 4 characters. If the product name begins with a 5-digit key (e.g. `20344`), try that key too. Verify the rule in Phase 2/5 fixtures.
6. **Lenovo driver-pack catalogs.** Do not use `catalog.xml` or `catalogv2.xml` for Win7/8. The first links only HTML pages that return 403; the second has no Win7/8 entries.
7. **Dell driver packs.** Use only `DriverPackCatalog.cab` after its Authenticode passes and is pinned.
   - Packs for the running OS come first. Win8.1, Win8 and Win7 packs are fallbacks with the older-OS flag.
   - Legacy packs are CABs. Dell's FAQ describes them as INF-based; I did not inspect any. If that holds, they extract under the 11.3 rules and no vendor code runs.
   - Rewrite `baseLocation` to `https://downloads.dell.com` and reject any other scheme or host.
   - MD5 is a corruption check only.
8. **Dell static archive.** Do not build on it in v1: it is HTML scraping, it is marked for retirement, and its product links are http. If it is ever used, it gets `TrustTier::FragileScrape` and stays on `downloads.dell.com`.
9. **HP reference files.** For a platform ID, try reference files from newest to oldest (`11.0.<ver>`, `10.0.22h2`, `10.0.2009`, `10.0.1809`, `10.0.1607`) and use the newest that exists. Candidates found through an older Win10 release, or through Win10 on Win11, get the older-OS flag. Cache 404 results so HP's servers are not probed repeatedly.
10. **HP CVA hashes.** A CVA with no hash (formats 1 and 2) means no published hash; this is not an error. Prefer SoftPaqs with `DPB_Compliant=1` and `[Devices_INFPath]`, which can be installed through INF after extraction (D5).
11. **HP models with no data.** For 2011 to 2012 notebooks and consumer models there is no machine-readable index, so offer a link-out to HP support. Never crawl `ftp.hp.com` number ranges.
12. **Container signer pins.** The pins in 11.2 step 4 must be per-vendor lists that include historical signer names, collected from real legacy fixtures in Phase 4/5 (unverified: for example, pre-2015 HP and pre-2016 Dell names). Until then, a legacy container that fails the pin becomes a link-out, never a soft accept.
13. **Microsoft root pins.** Build the Phase 4 Microsoft root pin set from Win7/8-era WHQL catalogs as well; Microsoft Root Authority and Microsoft Root Certificate Authority are expired. Test the fail-closed revocation logic on those chains (peer `microsoft_legacy.md` gap). Otherwise every legacy OEM INF will be rejected and the legacy work is wasted.
14. **ASUS.** Keep ASUS link-out only (9.6) and keep `dlcdnets.asus.com` off the allow-list. Legacy entries have no hashes or signing information and include ASUS-labelled non-WHQL drivers.
15. **Surface.** Keep Surface link-out only. The MSIs bundle firmware (a non-goal), Pro 2 packages are ZIPs, and there are no hashes. The link-out text should repeat Microsoft's closest-lower-build rule and the end-of-servicing date.
16. **Other link-out OEMs.** Panasonic, Samsung, Sony (JP notice pages), Dynabook, Fujitsu, Acer, MSI, Gigabyte, ASRock and Medion are link-out only. Confirm each page in a browser in Phase 5. Never allow-list generic storage hosts such as `*.s3.amazonaws.com`; Panasonic's redirect would then fail the 9.10 per-hop check, which is the intended behaviour.
17. **ZIP extraction.** Legacy Surface, ASUS and Samsung packages are ZIPs, and 11.3 has no ZIP extraction in v1. That is another reason they stay link-out.
18. **Size limits.** Panasonic's Win7 packs are about 2 GB and Dell's multi-OS archives are large. Download timeouts and progress UI must cope. The extraction caps (2 GiB per file, 8 GiB total) fit, but only if this is confirmed when the caps are tested.
19. **Local folders.** Never auto-scan vendor folder names. A possible later, opt-in feature: a user-chosen folder or the `DevicePath` entries, copied to staging, verified with steps 5 to 10, WHQL INFs only, never executing anything. Ignore recovery partitions.
20. **Legacy fixture benchmark (Phase 5).** Build a fixture set, for example:
    - Lenovo 2325, 20BS, 2537 and 10A6;
    - Dell E6430;
    - HP Z230, EliteBook 840 G2 and 8470p;
    - ASUS P8Z77-V; Surface Pro 3; Toughbook CF-19 mk7.

    Download packages in a lab VM, never on the research machine. Measure, per model:
    - the share of hardware IDs with an acceptable WHQL candidate;
    - the share rejected at each verification step;
    - install success on Windows 10 22H2 and Windows 11 24H2/25H2;
    - comparison with Windows Update, the Microsoft Update Catalog, the vendor tools and third-party tools (peer `benchmark_methodology.md`).

    This replaces the unknown "WHQL share" with data.
21. **Source health checks.** Add checks in Phase 5 for Lenovo's per-MT catalogs (System Update EOL 2027-03-31), Dell's archive and catalogs, and HP references. If a source disappears, show "source unavailable" and drop to link-out. Never fall back to mirrors.
22. **UI wording.** When the only vendor package targets an older Windows, say so plainly, for example: "Lenovo published this for Windows 7; Windows 11 may not support it". Always prefer the inbox driver or a Microsoft-signed newer driver.

## 9. Risks and unknowns

- **Lenovo catalog lifetime.** The per-MT catalogs are undocumented. They may change or disappear around System Update's EOL (2027-03-31), and the EOL itself is only partially verified.
- **Dell.** The static archive has no retirement date and could vanish at any time. Whether today's DriverPackCatalog and CatalogIndexPC data still list Win7/8.1 packs for 2012-era models was not checked (CAB not opened).
- **Legacy signers.** Signer subjects and hash algorithms of legacy EXE containers (Lenovo 2012 to 2015, HP pre-2016, Dell pre-2016) are unknown. So are the reasons HP republished some SoftPaq EXEs in December 2019. Pins built from current packages may reject them.
- **Expired Microsoft roots.** Legacy WHQL catalogs chain to expired roots. The app's fail-closed revocation rules may reject all of them (peer `microsoft_legacy.md` gap).
- **Cross-signed drivers.** Windows 11 24H2 and later remove trust for cross-signed drivers (peer research). D8 already rejects these, but some legacy devices will then have no installable vendor driver.
- **Install is not the same as working.** Win7-era drivers may install but misbehave on Windows 11 (KMDF version, power management). The Dell FAQ shows Win7 packs are tuned to Win7.
- **Blocked vendors.** Acer, MSI, Gigabyte, ASRock, Fujitsu and legacy Toshiba gave no evidence, so their link-out pages are unverified and may also be bot-blocked for users' browsers in some regions.
- **Model identity is many-to-many.** Two HP platform IDs can serve one model (e.g. 1618 and 1619 for the 8560p), Lenovo has several MTs per model, and Dell systemIDs for old models are not mapped.
- **Rate limiting.** Vendors block automated clients (Lenovo support 403, dl.dell.com 403 in prior research). Even allowed hosts may start blocking. The app must back off and fail gracefully.
- **Local folders** are an easy place to plant files. The design must never trust them without full verification.

## 10. Claims to verify

1. **Lenovo System Update end dates.** Maintenance ended 2026-10-31 and EOL is 2027-03-31 with download removal. The Lenovo page returned 403; the dates come from search snippets only.
2. **Lenovo catalogs after EOL.** Whether the `download.lenovo.com/catalog/<MT>_<OS>.xml` files keep serving after the System Update EOL.
3. **Lenovo EXE signatures.** Whether 2012 to 2015 Lenovo package EXEs carry valid Authenticode (signer, algorithm, timestamp). No binary was inspected.
4. **Legacy WHQL catalogs pass the app's checks.** Whether Win7/8-era WHQL catalogs (SHA-1, expired roots) pass the app's `WinVerifyTrust` and revocation rules on Windows 10 22H2 and Windows 11 24H2/25H2. This decides whether the legacy work produces any installable candidate.
5. **Dell catalog coverage.** Whether `DriverPackCatalog.xml` (inside the signed CAB) still lists Win7/8.1 packs for the Latitude E6430. Whether CatalogIndexPC has per-platform catalogs for 2012-era models.
6. **Dell archive retirement date.** The index says retirement but gives no date.
7. **HP signers.** The Authenticode signer subjects of pre-2015 SoftPaqs, and whether the December 2019 republication re-signed them with SHA-256. This affects the HP container pin.
8. **HP reference contents.** Whether 1607/1809 reference files for 2013 to 2015 platforms list SoftPaqs that still download. The reference CAB contents were not opened.
9. **Lenovo 5-character keys.** Whether these are the full machine-type key for older consumer models. Only one key (20344) was observed.
10. **Factory folders.** Whether OEMs document C:\SWSetup, C:\Dell\Drivers, C:\eSupport or C:\Drivers, and the ACLs they set. No documentation was found, and search was exhausted.
11. **WHQL share.** The share of WHQL-signed INFs in legacy OEM packages, and their install success on Windows 11 24H2/25H2. No published data exists; the Phase 5 fixture study must measure it.
12. **Blocked vendors.** Legacy OS listings, hashes and retention for Acer, MSI, Gigabyte, ASRock, Fujitsu, Toshiba and Medion. All bot-blocked or unreadable.

## 11. Gaps left by the exhausted search budget

The WebSearch budget for this run ran out. A follow-up message can continue the search on:

- HP's SoftPaq and consumer-model retention policy;
- Lenovo's EOS/EOSL policy page;
- Acer, MSI, Gigabyte, ASRock and Fujitsu legacy download pages and any hash publication;
- vendor documentation of factory driver folders;
- whether SHA-1 Authenticode containers are still accepted for driver packages on Windows 11 24H2;
- Toshiba/Dynabook legacy driver policy;
- Medion retention;
- Samsung PC support status outside the UK.

## 12. Sources (accessed 2026-12-08 unless noted)

Lenovo:
- (O) https://download.lenovo.com/catalog/<MT>_<OS>.xml for MT 2325, 20BS, 2537, 2516, 6457, 7735, 4236, 3626, 0831, 10A6, 3227, 20AN, 20BV, 80E5, 80JH, 20344 and OS WinXP, WinVista, Win7, Win8, Win81, Win10, Win11. Examples: https://download.lenovo.com/catalog/2325_Win7.xml ; https://download.lenovo.com/catalog/20BS_Win10.xml ; https://download.lenovo.com/catalog/2325_Win81.xml (404)
- (O) https://download.lenovo.com/pccbbs/mobiles/g1d557ww_2_.xml ; https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/gga109ww_w78_2_.xml ; https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/g1rw12ww_64_2_.xml ; https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/g1rw12ww.txt ; https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/gga109ww.txt ; https://download.lenovo.com/pccbbs/mobiles/g1d557ww.txt ; https://download.lenovo.com/pccbbs/mobiles/n1qvub3w.txt ; HEAD only: https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/g1rw12ww_64.exe and https://download.lenovo.com/ibmdl/pub/pc/pccbbs/mobiles/gga109ww.exe
- (O) https://download.lenovo.com/cdrt/td/catalogv2.xml ; https://download.lenovo.com/cdrt/td/catalog.xml
- (P) https://download.lenovo.com/pccbbs/mobiles_pdf/tvsu5_mst_en.pdf (7th edition, July 2017) ; https://download.lenovo.com/pccbbs/thinkvantage_en/lenovo_commercial_vantage.pdf (updated 2026-08-11) ; https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch1/
- (O, 403) https://support.lenovo.com/us/en/solutions/ht074984 ; https://pcsupport.lenovo.com/us/en/solutions/ht074984 ; https://lenovomobilesupport.lenovo.com/hn/en/downloads/ds012808
- (S) search snippets about End of Development Support and System Update EOL, naming pcsupport.lenovo.com pages

Dell:
- (P) https://www.dell.com/support/kbdoc/en-us/000122176/driver-pack-catalog (version 11, 2026-11-09)
- (P) https://www.dell.com/support/kbdoc/en-us/000124139/dell-command-deploy-driver-packs-for-enterprise-client-os-deployment (version 30, 2026-11-02)
- (P) https://www.dell.com/support/kbdoc/en-us/000109893/dell-command-deploy-driver-packs-for-latitude-models (version 240, 2026-11-13)
- (P) https://www.dell.com/support/kbdoc/en-us/000177999/dell-command-deploy-faq (version 6, 2026-06-01)
- (O) https://downloads.dell.com/published/pages/index.html ; https://downloads.dell.com/published/pages/latitude-e6430.html, plus HEAD of 12 linked files
- (O) https://downloads.dell.com/catalog/DriverPackCatalog.cab and https://downloads.dell.com/catalog/CatalogPC.cab (HEAD) ; https://downloads.dell.com/catalog/DriverPackCatalog.xml, CatalogPC.xml, Catalog.xml, CatalogIndexPC.xml (404)
- (P) https://downloads.dell.com/topicspdf/command-update_Users-Guide4_en-us.pdf (DCU 3.1, May 2020) ; https://downloads.dell.com/topicspdf/dell-update-packages_users-guide_en-us.pdf (June 2020)

HP:
- (P) https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/SDM_EOL.pdf
- (P) https://www.hp.com/us-en/solutions/client-management-solutions/drivers-pack.html
- (O) https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HP_Driverpack_Matrix_x64.html ; https://hpia.hpcloud.hp.com/downloads/driverpackcatalog/HP_Driverpack_Matrix_x86.html
- (O, HEAD) https://hpia.hpcloud.hp.com/ref/<pid>/<pid>_64_<10.0.1607|10.0.1809|10.0.2009|10.0.22h2|11.0.22h2>.cab for 82 platform IDs
- (O) https://ftp.hp.com/pub/softpaq/sp<lo>-<hi>/sp<N>.cva and .html, 24 sampled numbers ; https://ftp.hp.com/pub/caps-softpaq/ProductCatalog/ProductCatalog.zip, .cab, .xml (404)
- (P) https://ftp.hp.com/pub/caps-softpaq/cmit/whitepapers/HPIAUserGuide2.pdf
- (C) context7 /websites/developers_hp_hp-client-management_doc (Get-HPSoftpaqList `-Os`)

ASUS:
- (O) https://www.asus.com/supportonly/<model>/helpdesk_download/ for p8z77-v, p8p67, n56vz, k53sv ; HEAD of https://dlcdnets.asus.com/pub/ASUS/... files

Acer group, MSI, Gigabyte, ASRock:
- (O) https://www.emachines.com/ (301 to https://www.acer.com/support/legacy-products) ; https://www.acer.com/support/legacy-products (timeout) ; https://www.packardbell.com/ ; https://www.gateway.com/ (timeout) ; https://global-download.acer.com/
- (O) https://www.msi.com/ (403) ; https://download.msi.com/ (redirect)
- (O) https://www.gigabyte.com/Motherboard/GA-Z77X-UD3H-rev-10/support (403) ; https://download.gigabyte.com/ (404)
- (O) https://www.asrock.com/mb/Intel/Z77%20Extreme4/index.asp (bot protection) ; https://download.asrock.com/ (403)

Toshiba/Dynabook, Fujitsu, Samsung, Sony, Panasonic, Medion:
- (P) https://support.dynabook.com/drivers ; https://support.dynabook.com/sscontent?contentId=4005607 ; (O) https://support.toshiba.com/ (unreachable) ; https://emea.dynabook.com/ (TLS error)
- (O) https://support.ts.fujitsu.com/ ; https://support.ts.fujitsu.com/DeskUpdate/ ; https://download.ts.fujitsu.com/ ; https://ftp.ts.fujitsu.com/
- (O) https://www.samsung.com/uk/support/model/NP900X3C-A01UK/ ; https://downloadcenter.samsung.com/content/DR/201212/20121211100541089/Touchpad_11.7.5.5.ZIP (HEAD)
- (P) https://www.sony.jp/support/vaio/ ; https://www.sony.jp/support/vaio/info2/20220825.html ; https://www.sony.jp/support/vaio/info2/20260428.html ; https://support.vaio.com/
- (P) https://global-pc-support.connect.panasonic.com/ ; https://global-pc-support.connect.panasonic.com/driver ; https://global-pc-support.connect.panasonic.com/driver/deployment-support-tools/driver-pack ; https://global-pc-support.connect.panasonic.com/dldocs/069483 ; (O) https://na.panasonic.com/computer/cab/PDP_W764_V1.15.cab (HEAD, 301 to S3)
- (P) https://service.medion.com/en ; https://service.medion.com/en/downloads ; (O) https://download2.medion.com/

Microsoft:
- (P) https://learn.microsoft.com/en-us/surface/surface-driver-firmware-lifecycle-support (updated 2026-11-18)
- (P) https://support.microsoft.com/en-us/surface/drivers-firmware/download-drivers-and-firmware-for-surface-pro ; https://support.microsoft.com/en-us/surface/download-drivers-and-firmware-for-surface-09bb2e09-2a4b-cb69-0951-078a7739e120
- (P) https://www.microsoft.com/download/details.aspx?id=38826 ; https://www.microsoft.com/download/details.aspx?id=49042
- (O, HEAD) https://download.microsoft.com/download/a/d/f/adf87383-7e81-4157-a1c3-d2cce3446d7b/SurfacePro2_Win10_160501_2.zip ; https://download.microsoft.com/download/2/0/7/2073C22F-2F31-4F4A-8059-E54C91C564A9/SurfacePro3_Win10_15063_1802002_0.msi
- (P) https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later- (ms.date 2024-08-19)
- (P) https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later-
- (P) https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-
- (P) https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/push-button-reset-overview (updated 2024-08-23)
- (P, via context7 /microsoftdocs/windows-driver-docs) https://github.com/microsoftdocs/windows-driver-docs/blob/staging/windows-driver-docs-pr/install/how-windows-selects-a-driver-for-a-device.md ; https://github.com/microsoftdocs/windows-driver-docs/blob/staging/windows-driver-docs-pr/install/preloading-driver-packages.md ; https://github.com/microsoftdocs/windows-driver-docs/blob/staging/windows-driver-docs-pr/install/step-2--a-driver-for-the-device-is-selected.md
- (O) local root certificate store and `icacls C:\` on a stock Windows 11 build 26200 machine

Project and peer documents:
- (C) `docs/research/oem_sources.md` (2026-12-07); `docs/ARCHITECTURE.md` sections 9.3 to 9.6, 9.10 and 11.2 to 11.4; `docs/CONTRACTS.md` (TrustTier, RiskFlag, InstallMethod)
- (C) peer reports in the same folder: `microsoft_legacy.md` (section 5, G1 to G9), `component_legacy.md`, `competitors_commercial.md`, `competitors_oss_vendor.md`, `benchmark_methodology.md`
