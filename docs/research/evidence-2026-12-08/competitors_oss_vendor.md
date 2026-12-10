# competitors_oss_vendor: open-source tools, Microsoft channels and OEM/chip-vendor updaters

How each one finds drivers (including for older hardware), how it matches, verifies and installs them, what went wrong, and what Driver Manager should adopt or avoid. Checked 2026-12-08.

This builds on `docs/research/*.md` (2026-12-07) and the teammate file `component_legacy.md` (XC-1 to XC-11). It does not repeat them; it cites them where they already answer something.

Status tags:

- **[verified]**: read this session in a primary source (vendor or Microsoft page, NVD record by CVE ID, or the project's own source file).
- **[partially_verified]**: part of the claim is confirmed.
- **[unverified]**: not confirmed.
- **[contradicted]**: primary sources disagree.
- **[inference]**: my own reasoning from verified facts. No source states it.

## 0. Method and limits

- **SDIO internals.** Read from its public SVN trunk, Revision 894: https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/. I read every `.cpp`/`.c` file under `source/`, plus `docs/changelog.txt`, `docs/SDIO Reference Manual.pdf` (text extracted) and the `scripts/` batch files. Code citations below use the form `source/<file>:<line>`. I did not download or run any SDIO binary, torrent, magnet or driver pack.
- **RAPR (Driver Store Explorer).** Read from GitHub `lostindark/DriverStoreExplorer` master. Release and star data come from the GitHub API.
- **Microsoft and vendor pages.** Fetched as HTML. Each page's `updated_at` date is recorded where it has one. CVE facts come from NVD API records (`services.nvd.nist.gov/rest/json/cves/2.0?cveId=...`).
- **Unreachable this session:**
  - boozet.org (Double Driver): ECONNRESET, then HTTP 503.
  - csr.msi.com: 403.
  - support.lenovo.com: 403.
  - The Duo Labs OEM-updater study: duo.com now redirects to decipher.sc, and the PDF URL returned an unrelated 2014 file.
  - The ASUS security-advisory page: no entries rendered.
  - The ASUS ShadowHammer press page: redirects to press.asus.com root.
  - AMD-SB-9027: timed out. The earlier `chip_vendors.md` had opened it.
  - PowerShell Gallery HTML: 502. I used the Gallery OData API instead.
- **Search budget.** The WebSearch budget ran out mid-task. After that I only fetched known primary URLs and NVD records by ID. The 2025–2026 incident list may therefore be incomplete.

## 1. Key takeaways

1. **SDIO's edge on old hardware comes from its archive, not its matcher.**
   - The archive is tens of GB of repacked driver packs: SamLab packs plus SDIO's own community packs. The magnet link carries about 79 GB.
   - The matcher imitates Windows ranking but is weaker:
     - Any INF with a `CatalogFile` line counts as "signed".
     - Freshness is judged by DriverVer date alone, with no version tie-break.
     - The installed driver's rank is rebuilt from the registry, with a "TODO: check signature" comment.
   - The installer forces installs (`INSTALLFLAG_FORCE`) and auto-clicks the "continue" button of Windows driver-installation warning dialogs.
   - No `.c`/`.cpp` file in trunk r894 calls WinVerifyTrust or any catalog API.
2. **Our official-only answer to SDIO's breadth:**
   - Windows Update forward-offering and the Microsoft Update Catalog's legacy entries (XC-1, XC-3).
   - OEM catalogs and driver packs (`oem_sources.md`); HPIA's "generic reference file" fallback for platforms with no supported OS.
   - The PC's own driver store, which holds previous versions.

   Devices whose only drivers lived on defunct vendor sites stay uncovered. The UI must say so plainly and must not fall back to mirrors.
3. **Microsoft's enterprise tooling supports our "Windows is the oracle" design (ARCHITECTURE 10.3):**
   - ConfigMgr's Auto Apply Drivers can stage all compatible drivers and leave the final choice to Windows Setup. Microsoft says Windows may pick a better one that way.
   - Autopatch defines a "recommended" driver as the newest update that the publisher marked as required.
   - Windows Update delivers "Manual"-label drivers only through Optional updates (Windows 10 2004 and later).
4. **Every OEM updater family has had serious CVEs, in six recurring classes:**
   - transport that can be spoofed;
   - signature checks that trust any vendor-signed file;
   - local web servers that browsers can reach;
   - privileged work on user-writable paths (TOCTOU, junctions);
   - DLL search-order hijacking;
   - vulnerable vendor kernel drivers.

   Two are in CISA's Known Exploited Vulnerabilities (KEV) list: Dell dbutil (CVE-2021-21551) and ASUS Live Update/ShadowHammer (CVE-2025-59374). Two are from 2026: ASUS DriverHub CVE-2026-1880 and AMD CVE-2026-40677.
5. **Rollback is weak across the field.**
   - Microsoft says pausing an Autopatch offer is not an uninstall or rollback.
   - SDIO relies on one restore point.
   - AMD's Factory Reset makes rollback impossible (`chip_vendors.md`).

   Keeping the previous package and offering a tested rollback per device is a real differentiator.
6. **Vendor support for old PCs keeps shrinking:**
   - ASUS Live Update reached end of support in October 2021.
   - HPIA removed Windows 8.1 support (5.1.6).
   - MDT is retired and supports nothing newer than Windows 10 1809.
   - DCU describes itself as a tool for Dell commercial client computers.
   - Intel DSA offers only a subset of Intel's Download Center.

## 2. Updates and corrections to earlier research

| # | Earlier statement (where) | What I found (2026-12-08) | Status |
|---|---|---|---|
| U1 | The Windows Update for Business deployment service is the programmatic driver channel. Implied by `ARCHITECTURE.md` citing `waas-configure-wufb`; no page in our docs names the new home. | The old URL `learn.microsoft.com/.../update/deployment-service-drivers` now resolves to "Programmatic controls for drivers and firmware updates – Windows Autopatch" (updated 2026-11-21). The Graph endpoints are still `/beta/admin/windows/updates/...`, and Microsoft does not support beta APIs in production. Intune driver update policies (page updated 2026-04-09) now require Intune Plan 1 plus a Windows license that includes the Autopatch entitlement. | verified |
| U2 | My own earlier note said the MDT documentation root (updated 2026-11-02) has no retirement notice. | The MDT release notes (updated 2026-08-31) carry a caution: MDT is retired and no longer supported, both standalone and integrated with ConfigMgr. Build 8456 supports Windows 10 up to 1809 and Server 2019, and no later Windows versions. | verified (corrects my earlier note) |
| U3 | `oem_sources.md`: HPIA 5.3.7 released 2026-09-08. | HPIA.html shows "09/08/2026" for 5.3.7 and "Last Updated 04/10/2026". Read as MM/DD, the "last updated" date comes before the release; read as DD/MM (9 Aug 2026 and 4 Oct 2026), the two agree. The release date may be 9 August 2026. | contradicted (date format ambiguous) |
| U4 | `chip_vendors.md`: Intel DSA uses `dsadata.intel.com`, `downloadmirror.intel.com` and localhost ports 28385-28389. | Confirmed in KB 000023000 (last reviewed 07/07/2025). New detail: the same KB lists Windows 7, 8/8.1, 10 and 11 (32- and 64-bit), and says DSA offers only a subset of Download Center content. The OS list may be stale. The local-port design is the same class as ASUS DriverHub's local server, and DSA had CVE-2023-27515 (XSS leading to elevation of privilege). | verified (staleness unverified) |
| U5 | `chip_vendors.md`: AMD-SB-9027 / CVE-2026-40677. | NVD record (published 2026-06-12, CVSS 4.0 score 7.7) confirms that AMD "optional tools" used insecure HTTP transport, allowing man-in-the-middle code execution. Per `chip_vendors.md` the affected tools are Management Console, Ryzen Master and µProf, not the Adrenalin Auto-Detect installer. | verified (NVD); bulletin not re-opened |
| U6 | `enumeration.md`: Lenovo System Update creates a temporary admin account when a standard user runs it. | Not mentioned in the Lenovo deployment guide chapter 1 I opened. Neither confirmed nor contradicted. | unverified |
| U7 | `ARCHITECTURE.md` D3: AMD's installer and Intel DSA use undocumented back ends. | Still true. Add: both DSA (localhost 28385-28389) and ASUS DriverHub (127.0.0.1:53000) run local HTTP services. That pattern produced CVE-2023-27515, CVE-2025-3462 and CVE-2025-3463. | verified |

## 3. Snappy Driver Installer Origin (SDIO) and the original SDI: deep dive

### SDIO-1 Project, lineage and license [verified]; original SDI status [contradicted]

- **Release and authors.**
  - SDIO trunk is SVN Revision 894. The changelog's newest entry is "Version 2.0.9.894, 08 December 2026"; 2.0.0.875 (11 Aug 2026) was a full rewrite of the toolchain and the update code.
  - The manual names the developers BadPointer and Glenn Delahoy, and credits SamLab for additional driver packs.
  - The Chocolatey package `sdio` 2.0.9.894 (updated 08 Dec 2026) says SDIO is a fork of Snappy Driver Installer starting at r541.
- **License.** SourceForge lists both "Creative Commons Attribution License" and GPLv3 for SDIO (project registered 2017-03-10) and for SDI. snappy-driver-installer.org and glenn.delahoy.com call it free and open source without naming a license.
- **Original SDI.**
  - The SourceForge project "snappy-driver-installer" was registered 2015-03-13 and last updated 2017-03-27. Its last release is R539, "brought to you by samlab-ws", with homepage sdi-tool.org.
  - sdi-tool.org (undated) says the tool is GPL v3, has no adware, automatically creates a restore point, supports Windows 2000 through 11, and shows a "25GB" figure next to "Drivers".
- **Contradiction about SDI.** Two sources say the old project is out of its original developers' hands, no longer open source and unsafe: the Chocolatey description (written from the SDIO side) and an RMPrepUSB blog post (30 May 2017), which adds that the old site "apparently" contained adware. sdi-tool.org claims the opposite. I could not resolve this.
- **Sources:** SVN trunk; `docs/changelog.txt`; `docs/SDIO Reference Manual.pdf`; https://sourceforge.net/projects/snappy-driver-installer-origin/ ; https://sourceforge.net/projects/snappy-driver-installer/ ; https://community.chocolatey.org/packages/sdio ; https://sdi-tool.org/ ; https://rmprepusb.blogspot.com/2017/05/snappy-driver-installer-is-dead-long.html ; https://www.glenn.delahoy.com/snappy-driver-installer-origin/ ; https://www.snappy-driver-installer.org/
- **Implication:** the SDI/SDIO split is a governance warning. A driver tool whose trust rests on one maintainer can change hands. Our trust must rest on Microsoft and vendor signatures, not on our own reputation (D8).

### SDIO-2 Where the driver packs come from, and their provenance [partially_verified]

- **Two pack families.** The changelog names "Samlab/Sam Driver Packs" (for example Samlab 26.00.0 in 1.17.6.827, 1 Feb 2026) and "SDIO Driver Packs" (26.01.x in early 2026; 26.02.2 in 2.0.0.875, 11 Aug 2026). Release 1.17.0.819 (24 Nov 2025) restarted SDIO's own pack.
- **Community submissions** (forum thread starting 20/11/2025):
  - Users attach 7z/zip files to forum posts, with a 10 MB forum limit, or upload through a Mega file request.
  - The maintainer re-uploads test packs to Mega and asks for test installs.
  - He asks for original distribution packages when files are missing, but accepted incomplete material: the pack processor skips INFs with missing files.
  - No signature, WHQL or provenance requirement is stated anywhere in the thread.
  - On 16/01/2026 the maintainer introduced an export tool for submissions ("SDIO Backup Drivers"). The SDIO page says it checks installed drivers for valid certificate chains and exports them.
- **Malware screening.** In the "Trojan in" thread (opened 1 Sep 2025), a user reported that Microsoft Defender flagged `wnBios64.sys` (a Wincor BIOS driver inside `DP_Misc_25062.7z`, present in both SDI and SDIO packs) as `Trojan:Win64/VulnDrv!MSR`. The maintainer confirmed it had been removed from the latest packs. He said every release runs a full malware scan over about 45 GB of packs, and that debatable hits get a second scanner or are removed.
- **How SamLab builds its packs:** no primary source found [unverified].
- **Pack licensing:** no source discusses whether vendors allow redistribution [unverified; legal risk is an inference].
- **Sources:** `docs/changelog.txt`; https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/attempting-to-submit-drivers-to-the-new-sdio-made-driver-pack/ ; https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/trojan-in/ ; https://www.glenn.delahoy.com/snappy-driver-installer-origin/
- **Implication:** these packs are exactly the "third-party mirror" the SPEC forbids. The VulnDrv incident shows the specific risk: aggregated packs carry signed but vulnerable kernel drivers (BYOVD). Antivirus scanning is the only gate, and it is a weak one.

### SDIO-3 Distribution and update channel [verified]; on-path tampering risk [inference]

- **Hard-coded plain-HTTP torrent URLs.** The torrent list in `source/update.cpp:205-219` has `http://www.snappy-driver-installer.org/downloads/SDIO_Update.torrent` and `.../Drivers.torrent`. They are fetched with `URLDownloadToFileA` plus a `?cb=<datetime>` cache-buster (`update.cpp:3011-3014`).
- **Peer discovery.** libtorrent runs with Local Service Discovery, NAT-PMP and DHT on (`update.cpp:2904-2907`). DHT bootstrap nodes became configurable in 2.0.9.
- **Firewall changes.** `SetFirewall()` (`update.cpp:2834-2855`) runs `netsh advfirewall firewall delete rule` and then `add rule ... dir=in action=allow program=<SDIO path>`. The changelog records this in 2.0.7.890 and 2.0.8.891 (Nov 2026).
- **Self-update.** The update torrent carries the application executables. `scripts/process_update.bat` renames `SDIO_R*.exe` to `SDIO.exe` and keeps a `.bak`.
- **No signature verification of anything downloaded.** I searched every `.cpp`/`.c` file in `source/` for WinVerifyTrust, CryptCATAdmin, CertGetCertificateChain and wintrust, and found none.
- **Integrity therefore rests on BitTorrent piece hashes, anchored in a `.torrent` fetched over HTTP.** An on-path attacker who swaps the `.torrent` controls the content [inference].
- **Size.** The download page's magnet link carries `xl=79091990528` bytes, about 79 GB (read from the link; the page states no size) [partially_verified]. The manual says a full USB build is "over 40GB" and network packs alone "under 2GB"; the forum says 45 GB (Sept 2025).
- **Other modes.**
  - "SDIO-XP" builds have no torrent code, for XP/Vista and for "sensitive" corporate networks.
  - In online mode SDIO downloads only the indexes, then fetches packs as needed during install.
  - "Download Network Drivers" exists to get a freshly installed PC online.
- **Sources:** `source/update.cpp`; `scripts/process_update.bat`; `docs/changelog.txt`; manual sections "Versions", "Updates / Torrent" and "Online/Offline"; https://www.glenn.delahoy.com/snappy-driver-installer-origin/
- **Implication:** avoid P2P and plain-HTTP bootstrap entirely. The "network drivers first" workflow is worth copying, using our official sources and HTTPS.

### SDIO-4 Index format [verified]

- **Container.** A binary index per pack: magic `"SDW"` plus `VER_INDEX` (`#define VER_INDEX 0x205`; 0x204 is also accepted) in `source/main.h:34-36` and `indexing.cpp:1796/1822/1884`. LZMA compression is optional (`indexing.cpp:1767-1833`).
- **Tables** (`indexing.h`):
  - `data_inffile_t`: per-INF catalog offsets per decoration `cats[NUM_VER_NAMES]` and DriverVer;
  - `data_manufacturer_t`;
  - `data_desc_t`: carries the `feature` score;
  - `data_HWID_t`;
  - a `Hashtable indexes` for HWID lookup;
  - a text pool.

  The version-name enum tracks `CatalogFile`, `CatalogFile_nt`, `_ntx86`, `_ntia64`, `_ntamd64` and `DriverVer`.
- **Indexing reads only `.inf`/`.cat`** (and `.infdrp`) entries from 7z packs (`indexing.cpp:1196-1231`), so matching needs no extraction.
- **Catalog OS attributes are found by a raw byte scan** for the UTF-16 string `OSAtt` (`findosattr`, `indexing.cpp:150-154, 2121`). There is no ASN.1 parsing and no signature check.
- **Duplicate detection** uses `infcrc`, an additive byte sum of INF content (`indexing.cpp:1341-1407, 1977`). Release 1.17.6.827 (1 Feb 2026) changed the hash algorithm "to try to avoid collisions across indexes".
- **Fragile paths.** Indexes embed paths, so the manual says to build them in the same scenario (local or network share) where they will be used.
- **Implication:** pre-computing a compact HWID-to-candidate index from INF metadata is the right way to make matching fast and offline. Build it only from official sources. Use a cryptographic hash (SHA-256) for identity, and never treat OSAttr bytes as trust.

### SDIO-5 Matching and ranking compared with Windows [verified from source]

How SDIO does it, compared with what Windows does (per `ranking.md`, 2026-12-07):

**Signature score**
- *SDIO:* 0 if the INF has a `CatalogFile`, `.nt`, `.ntamd64` or `.ntia64` directive (on x64). Otherwise `0x8000` (`.nt` section) or `0xC000`, shifted left 16 bits (`source/enum.cpp:424-438`). This matches the sizes of `SIGNERSCORE_UNSIGNED` (0x80000000) and `W9X_SUSPECT` (0xC0000000). Nobody checks that the catalog exists, is valid, covers the files or is WHQL-signed.
- *Windows:* the signer score comes from verifying the catalog: WHQL 0x0D000005, inbox 0x0D000003, Authenticode 0x0F000000, unsigned 0x80000000. Under AllSigningEqual, trusted signers show SS=0x00.

**Feature score and identifier score**
- *SDIO:* `(feature<<16) + identifier rank` on Vista and later (`enum.cpp:440-448`). The identifier score is 0x0000/0x1000/0x2000/0x3000 plus position terms (`enum.cpp:496+`).
- *Windows:* the same 0xSSGGTHHH layout.

**Installed driver's rank**
- *SDIO:* `Driver::calc_score_h` rebuilds it from the registry values under `...\Control\Class\<key>`, with the comment `// TODO: check signature` (`enum.cpp:450-455`).
- *Windows:* `DEVPKEY_Device_DriverRank` is the actual rank and can be read without elevation.

**Ordering of candidates** (`Hwidmatch::cmp`, `matcher.cpp:1421-1460`)
- *SDIO:*
  1. `altsectscore`, higher first: 2 if the catalog's OSAttr lists the current OS, 1 otherwise or for "tweak" packs, 0 if invalid;
  2. score, lower first;
  3. DriverVer date, newer first;
  4. decoration score;
  5. marker score;
  6. status.
- *Windows:* lowest rank, then newest DriverVer date, then highest DriverVer version.

**Version tie-break**
- *SDIO:* none. `cmpversion` (`common.cpp:122`) is used only for a UI tooltip (`manager.cpp:420`).
- *Windows:* the version is the third key.

**Catalog OSAttr**
- *SDIO:* a validity tier placed ahead of rank.
- *Windows:* not part of the documented rank. Whether Windows uses OSAttr anywhere in selection is [unverified].

**"Better/worse" and "newer/older" status** (`calc_status`, `matcher.cpp:1225-1255`)
- *SDIO:* BETTER/WORSE/SAME compares the rebuilt installed score with the candidate score. For `feature_` packs it masks with `0xFF00FFFF`. NEW/OLD/CURRENT uses DriverVer date only (`cmpdate`: year, month, day).
- *Windows:* not applicable; this is UI logic.

**Default filters**
- *SDIO:* "Not installed" plus "Better Match". "Show Newer" has been off by default since 1.16.0.818 (10 Nov 2025), and off on Windows 10 since 1.4.4.686 (2018). The manual warns that newer is not always better. Expert filters include Worse Match, Duplicates and Invalid ("incompatible with system").
- *Windows:* not applicable.

**Implication:**
- Copy the filter semantics: default to "missing" plus "better rank", and keep date-only "newer" behind an explicit expert view.
- Do not copy the score code. Use the oracle (DI_ENUMSINGLEINF) and DEVPKEY_Device_DriverRank as ARCHITECTURE 10.3 already plans, with the full tie-break tuple.

### SDIO-6 INF decorations, OS emulation and the Windows 11 problem [verified]

- **`calc_decorscore`** (`matcher.cpp:652-680`):
  - maps Windows 11 to 10 for decoration matching;
  - rejects a section whose decorated OS version is above the running OS, or whose architecture differs;
  - for 10.0 decorations with BuildNumber ≥ 14310 and the same major.minor, treats BuildNumber as a minimum. It cites Microsoft's INF Manufacturer-section page.
- **Down-level decorations are accepted.** For example, an `NTamd64.6.1` (Windows 7) section stays valid on Windows 10/11 with a lower decoration score.
- **`calc_altsectscore`** (`matcher.cpp:1146-1223`) marks a section invalid when a better-decorated section exists in the same manufacturer list. This approximates Windows' "most specific TargetOSVersion wins". It also applies heuristics:
  - a notebook check: packs under `_nb\` or `Touchpad_Mouse\` must match machine brand markers;
  - Intel USB 3 hub PID checks for the `intel_2nd`/`intel_4th` packs;
  - "matchver" and Realtek version checks;
  - a hard blacklist for `VEN_168C&DEV_002B&SUBSYS_30A117AA` with "Realtek";
  - "matchmarker" packs.
- **OS emulation.** `-v:<version>` emulates another Windows version and `-a:32`/`-a:64` another architecture (manual, command line).
- **Windows 11 churn, from the changelog:**
  - 1.16.0.818 (10 Nov 2025): search Windows 10 drivers when Windows 11 is detected.
  - 1.17.0.819 (24 Nov 2025): "No longer looking for Win 10 drivers when Win 11 is detected".
  - 1.17.4.825 (13 Jan 2026): correct INF build-number handling from 10.0.14310, and a fix for "an introduced bug with catalog target os comparisons".
  - 1.17.6.827: fixed "not finding 10.0.1 type section names".
- **Implication:**
  - Re-implementing Windows' applicability rules is error-prone: SDIO needed four fixes in three months.
  - Use our own decoration parser only to pre-screen and explain, and let Windows decide.
  - Machine-class heuristics (notebook, OEM markers) are a useful precedent for our "prefer the OEM driver on OEM laptops" rule from the SPEC.

### SDIO-7 Install path: forced install, auto-clicking warnings, helper planted in temp [verified]; planting risk [inference]

- **Forced install.** `source/install.cpp:157` calls `UpdateDriverForPlugAndPlayDevices(hwnd, hwid, inf, INSTALLFLAG_FORCE, needrb)`. The WOW64 helper `install64.c` uses `INSTALLFLAG_FORCE` too. Microsoft's API page (updated 2025-07-01) says this flag installs the driver even when better drivers already exist, can put an older driver over a newer one, and should be used only with extreme caution.
- **Helper written into temp.** `install.cpp:133-148` writes `install64.exe` from an embedded resource into `extractdir` only if a file of that name does not already exist there. `install.cpp:162-172` then executes it. `extractdir` defaults to `%TEMP%\SDIO` (manual, `-extractdir`). If another process can write that path before SDIO runs, the elevated SDIO runs whatever file is there [inference: binary-planting risk].
- **Auto-clicker.** `#define AUTOCLICKER_CONFIRM` is set (`install.cpp:49-50`). During every install a thread enumerates all windows every 100 ms (`install.cpp:846-856`). For dialogs matching hard-coded geometries for Windows XP and Windows 7/8.1 (`clicktbl`, `install.cpp:656+`), it moves the cursor and sends `BM_CLICK` to the button the table labels "continue" rather than "stop" (`install.cpp:770-830`). The code does not name the dialog; from the geometries and labels, these are the driver-signing warning dialogs [inference].
- **Extraction and cleanup.** Packs are extracted with the 7-Zip SDK into `extractdir`, which is removed afterwards with `cmd /c rd /s /q` unless "keep temp files" is set (`install.cpp:595-599`).
- **Sources:** `source/install.cpp`, `source/install64.c`; https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-updatedriverforplugandplaydevicesw
- **Implication:**
  - Never use `INSTALLFLAG_FORCE`.
  - Never automate any consent or signature dialog.
  - Stage packages only in a directory owned and ACL'd by the elevated helper, and never execute anything from a user-writable path.

### SDIO-8 Restore points and logging [verified]

- **Restore point.** Before installing, SDIO reads `SystemRestorePointCreationFrequency`, sets it to 0 (an HKLM write, `system.cpp:920-939`), calls `SRSetRestorePointW` with `BEGIN_SYSTEM_CHANGE` and `DEVICE_DRIVER_INSTALL` ("SDIO Installed drivers"), then restores the old value (`install.cpp:303-363`).
- **No end call.** There is no `END_SYSTEM_CHANGE` call anywhere in the source. Whether that matters is listed under claims to verify.
- **Abort on failure.** If the user asked for a restore point and it failed, the install aborts unless `-nostop` is set (`install.cpp:372`). Release 2.0.5.888 (16 Oct 2026) added a one-time prompt to create a restore point. `-norestorepnt` and a dry-run-like `-disableinstall` exist; the latter skips both the install and the restore point.
- **SetupAPI log.** SDIO deletes `%windir%\INF\SetupAPI.dev.log` before installing (`install.cpp:368-369`) and copies the new log into its own log folder afterwards (`install.cpp:580-583`). That deletes the system's driver-install history.
- **Context:** `verify_install.md` found that the 24-hour restore-point throttle applies to `SRSetRestorePointW` and silently returns the earlier point. D6 forbids changing the frequency value.
- **Implication:**
  - Adopt "abort if the restore point fails, unless the user explicitly overrides".
  - Avoid changing the frequency value and deleting system logs. Read `SetupAPI.dev.log` from a recorded offset or timestamp instead.

### SDIO-9 Signature and hash checks [verified: absent]

- **Downloads:** no signature, hash or catalog verification of downloaded packs or executables (see SDIO-3).
- **"Signed" status:** derived from INF text, not crypto (see SDIO-5).
- **Install-time protection:** whatever Windows PnP enforces, and SDIO's auto-clicker accepts the legacy warning dialogs (SDIO-7).
- **Related helper:** the separate "SDIO Backup Drivers" tool checks certificate chains of installed drivers (SDIO page).
- **Implication:** we already exceed SDIO here (ARCHITECTURE 11.2). The rest of this report's lessons are about not regressing.

### SDIO-10 Old-hardware coverage [partially_verified]

- **Supported Windows versions.** SDIO supports XP through 11 (snappy-driver-installer.org); SDI claims 2000 through 11 (sdi-tool.org).
- **Examples of legacy content in packs:**
  - a Wincor BIOS driver in `DP_Misc` (Trojan thread);
  - a Beholder TV-tuner pack, `DP_TV_Beholder_14020.7z`, used as a manual example.
- **Breadth comes from aggregation.** The matcher only accepts down-level decorations, which Windows also does (SDIO-6). Nothing in the code adds coverage for old devices beyond what the packs contain [inference from code].
- **Modern Windows blocks many old non-WHQL kernel drivers anyway:**
  - Windows 10 1607 and later require Microsoft-signed new kernel drivers, with cross-sign exceptions (XC-6).
  - From the April 2026 update, Windows 11 24H2/25H2/26H1 begins removing trust for cross-signed drivers: enforcement follows an evaluation period, with an allow list (XC-5; `chip_vendors.md`).

  So many old, non-WHQL drivers in such packs will not load on current Windows 11 in enforcement mode [inference].
- **No measured statistics.** I found no published per-device coverage figures for SDIO [unverified].
- **Implication:** our WHQL-only policy (D8) gives up little real coverage on current Windows 11, because Windows itself is withdrawing trust from the excluded drivers. Where we have nothing, show "no signed driver available; Windows inbox/class driver in use" (XC-7 to XC-11), not a dead end.

### SDIO-11 Known problems and user reports [partially_verified]

- **VulnDrv-flagged driver in packs** (SDIO-2), 2025.
- **Index hash collisions** across indexes (1.17.6.827).
- **Repeated Windows 11 detection and decoration bugs** (SDIO-6).
- **Restore-point detection on Windows 11.** The changelog notes uncertainty about detecting the System Protection state on Windows 11.
- **User review.** A SourceForge review (2025-12-04) reports hardware damage after an automated update of "CPU and fan drivers". It is anecdotal and unverified.
- **Chocolatey scan results.** The page summary says no detections, but the per-file VirusTotal counts are masked behind login.
- **Manual's own advice:** do not install too many drivers at once; update the USB 3 trio together; do not update USB or network drivers while running SDIO from that USB drive or network share.
- **Implication:**
  - Batch installs need per-device checkpoints.
  - "Do not update the device you are running from" is a good guard to copy: our app's own disk or network adapter.

## 4. Other open-source and freeware tools

### OSS-1 Driver Store Explorer (RAPR) [verified]

- **Project.** GitHub `lostindark/DriverStoreExplorer`. Release v1.0.75 published 2026-11-06; last push 2026-11-24; GPL-2.0; about 12,300 stars (GitHub API, 2026-12-08).
- **Three back ends:**
  - the undocumented `drvstore.dll` exports via P/Invoke: `DriverStoreOpenW`, `DriverStoreEnumW`, `DriverStoreDeleteW`, `DriverStoreOfflineAddDriverPackageW`, `DriverStoreCopyW` and others (`NativeDriverStore.cs:928-1170`);
  - the DISM API (`DismUtil.cs`: `DismApi.GetDrivers`, `RemoveDriver`, online or offline image sessions);
  - `pnputil.exe` (`PNPUtil.cs`: `/e`, `/d`, `/f /d`, plus add and install).
- **Install and removal.** Install uses `DiInstallDriver(IntPtr.Zero, inf, 0, ...)` with no force flag. Removal uses `DiUninstallDriver`, or `SetupUninstallOEMInf` with `SUOI_FORCEDELETE` when the user forces it (`SetupAPI.cs:44-90`).
- **"Select Old Driver(s)":**
  - groups packages by (class, ExtensionId, provider, INF name), excluding `ntprint.inf`;
  - orders the groups by version, then date;
  - marks a package as old when it is not in the newest group and no device in its group is associated (`DriverInsights.cs:43-97`);
  - skips boot-critical drivers unless an option is on;
  - disables automatic selection for offline images.

  The README warns that "unused" means no associated device, not safe to delete, and that improper use can stop Windows from booting.
- **Other features.** Export or backup of selected packages; signer name taken from DISM signature status.
- **Implication:**
  - Adopt export-before-change, the boot-critical guard, offline-image awareness and the version-then-date grouping for our rollback store view.
  - Avoid undocumented `drvstore.dll` in production; use `pnputil` and documented SetupAPI/DIFx calls (ARCHITECTURE 11).
  - Warn users that store-cleaning tools (RAPR's old-driver cleanup and similar) delete the packages our rollback depends on [inference].

### OSS-2 NirSoft DriverView, InstalledDriversList, DevManView [verified]

- **DriverView 1.51.** Lists loaded drivers with version, company and product. Its Digital Signature column shows the signer name only when the "Read Digital Signatures" option is on, which it is not by default. It can hide Microsoft drivers and mark non-Microsoft ones. Its only online feature is a Google search of the file name. It must run as Administrator.
- **InstalledDriversList 1.06** (Windows 11 24H2 fix). Lists kernel drivers and services with start type, file version, size and times. It mentions no signature check and no update feature.
- **DevManView 1.81:**
  - a flat device table;
  - remote computers (with full admin rights; it may start Remote Registry);
  - an "External Windows Directory" mode that reads, and can write, another installation's SYSTEM hive;
  - enable, disable and uninstall;
  - since 1.80 it no longer asks for admin at start, and elevation is requested only for actions.
- **Sources:** https://www.nirsoft.net/utils/driverview.html ; https://www.nirsoft.net/utils/installed_drivers_list.html ; https://www.nirsoft.net/utils/device_manager_view.html (no release dates on the pages)
- **Implication:**
  - These are inventory tools with no driver sourcing.
  - DevManView's "unprivileged by default, elevate per action" matches our SPEC.
  - An offline-image inventory could later support repairing PCs that will not boot (out of scope for v1).

### OSS-3 Double Driver [unverified]

The official page http://www.boozet.org/dd.htm did not respond on 2026-12-08 (ECONNRESET, then HTTP 503). I made no claims about its version, maintenance or behaviour.

### OSS-4 WuMgr and other Windows Update front ends [verified]

- **WuMgr** (`DavidXanatos/wumgr`, GPL-3.0, about 1,600 stars):
  - uses the Windows Update Agent API to find, download and install updates, giving Windows 10 users the control that Windows 7 and 8.1 had;
  - latest release v1.1 (2019-12-11), last push 2021-05-30: effectively unmaintained;
  - its README names the closed-source Windows Update MiniTool (WUMT) as its inspiration.
- **PSWindowsUpdate** (MIT, owner Michal Gajda):
  - latest version 2.2.1.5, published 2024-07-20 (Gallery API); GitHub last push 2025-06-16;
  - described as cmdlets to manage the Windows Update Client;
  - the README shows registering the Microsoft Update service, offline scanning via `wsusscn2.cab` (`Add-WUServiceManager -ScanFileLocation`), and `Get-WUOfflineMSU` to download MSU packages from the Microsoft Update Catalog;
  - driver-specific filtering was not checked [unverified].
- **Implication:**
  - Third-party UIs over WUA are established and accepted, which supports D1.
  - None adds verification, ranking explanation or rollback. Our value-add is the explanation ("why") and the rollback.

## 5. Microsoft channels

### MS-1 Windows Update delivery labels and Optional updates [verified]

- **Delivery options** ("Publish a driver to Windows Update", updated 2025-08-05):
  - Automatic (the default): delivered on upgrades and to every applicable system.
  - Automatic during upgrades only: a "Dynamic" driver, delivered only during OS upgrades.
  - Manual: on Windows 10 1909 and earlier, delivered only when the device has no driver or only a generic one. From Windows 10 2004, never delivered automatically; the user must open Settings, View optional updates, Driver updates.
- **Targeting.** Publishers can narrow targeting with Computer Hardware IDs (CHIDs).
- **Limited disclosure.** Publishers can tick "Limit Public Disclosure of this Shipping Label information" to restrict what is shown in the Windows Update Catalog and the WSUS catalog.
- **Implication:**
  - A WUA search (D1) sees what WU would offer for this PC, including optional drivers.
  - Catalog text search can be missing labels, by publisher choice [inference: the limited-disclosure flag reduces Catalog visibility].
  - Show WU optional drivers with a label like "optional (publisher did not mark it for automatic delivery)".
  - Legacy forward-offering of Windows 8.1 drivers to Windows 10 is in XC-1.

### MS-2 Intune Windows driver update policies [verified]

- **Prerequisites** (Learn page, updated 2026-04-09):
  - licenses: Intune Plan 1 and a Windows license with the Autopatch entitlement;
  - editions: Pro, Pro Education, Enterprise, Education; LTSC is not supported;
  - devices: Intune-managed and Entra-joined or hybrid-joined;
  - telemetry at least "Required"; the Microsoft Account Sign-In Assistant service (`wlidsvc`) running.
- **Approvals.** Recommended drivers can be deployed automatically or after admin approval.
- **Applicability stays with Windows Update.** Intune sends approvals and pause commands to Autopatch. Windows Update decides which drivers apply and installs only approved ones during normal scans.
- **Implication:** an enterprise-only channel whose content is the WU driver feed. Its value to us is its policy vocabulary, not its content.

### MS-3 Windows Autopatch driver and firmware management [verified]

- **Modes** ("Manage driver and firmware updates", updated 2025-06-04):
  - Automatic (default) and Manual modes per ring or group.
  - Switching modes loses earlier approvals and declines.
  - Automatic rings have a driver deferral of 0–30 days.
- **Recommended drivers.** The best match for the "required" updates WU can identify: the OEM or publisher must mark the update as required, and it must be the newest required version. When a newer one appears, the older one moves to "Other" if it still applies.
- **"Other" drivers:**
  - updates newer than the version installed on at least one device;
  - superseded recommended updates;
  - firmware;
  - optional drivers the OEM does not intend for all devices.
- **Exceptions:**
  - Extension INFs are not managed.
  - When a device has no driver, Windows installs the latest one automatically; after that it needs approval.
- **Implication:**
  - Use the same three-way split in our UI: Recommended, Optional or other, Firmware.
  - Firmware stays shown-but-excluded, per non-goals.
  - Handle extension INFs separately, as `ranking.md` already notes.

### MS-4 Programmatic controls (formerly the WUfB deployment service) [verified]

- **Graph beta endpoints** (Learn page, updated 2026-11-21):
  - `POST /beta/admin/windows/updates/policies` and `/rings`;
  - `GET .../policies/{id}/applicableCatalogs` and `.../devices`;
  - `POST .../approvals`;
  - `GET /beta/admin/windows/updates/data/drivers` (catalog entries carry `manufacturer`, `releaseDateTime` and `driverClass`).
- **Requirements and support.** Needs `WindowsUpdates.ReadWrite.All`. Microsoft does not support beta APIs in production.
- **No rollback.** Microsoft states that pausing an offer is not an uninstall or rollback. The reporting APIs are read-only.
- **Implication:**
  - Not usable for a consumer desktop app (it needs a tenant).
  - It confirms that even Microsoft's managed channel has no driver rollback. Our per-device rollback is a differentiator.

### MS-5 Configuration Manager (SCCM/MECM) drivers [verified]

- **Driver catalog** ("Manage drivers", updated 2026-08-31):
  - imports INF drivers from a UNC path into a catalog, with categories;
  - has a "Hide drivers that are not digitally signed" view filter; Microsoft recommends only signed drivers;
  - when adding to boot images or packages, ConfigMgr only *warns* about improperly signed drivers and lets the admin continue.
- **Auto Apply Drivers** (task-sequence steps page, updated 2026-08-31):
  1. The task sequence collects PnP IDs.
  2. The management point returns compatible catalog drivers.
  3. Then one of two options:
     - "Install only the best matched compatible drivers", where the task sequence picks; or
     - "Install all compatible drivers", where Windows Setup chooses the best and may choose better.
- **Options and limits.** An option allows unattended unsigned drivers where the OS permits it. Stand-alone media cannot use Auto Apply.
- **Apply Driver Package** pushes a whole package through DISM, with optional `/recurse`. It is meant for devices PnP does not detect, or for offline media.
- **Implication:**
  - "Give Windows all compatible candidates and let it choose" is Microsoft's own recommendation for best results. That is our oracle approach (ARCHITECTURE 10.3).
  - Our D8 is stricter than ConfigMgr on signing (reject, not warn), which is right for a consumer tool.

### MS-6 Microsoft Deployment Toolkit (MDT) [verified]

- **Retired.** The release notes (updated 2026-08-31) say MDT is retired and no longer supported, standalone or integrated with ConfigMgr. Customers should remove MDT steps; Autopilot or ConfigMgr OSD are the suggested replacements.
- **Coverage ends at Windows 10 1809.** The last build, 8456, supports Windows 10 up to 1809 and Server 2019. It supports no Windows 10 ARM64 devices and no later Windows versions.
- **Implication:**
  - MDT "out-of-box drivers" folders, the classic technician way to load old drivers, are no longer a supported path.
  - OEM driver-pack catalogs (Dell `DriverPackCatalog.cab`, HP and Lenovo SCCM packs; see `oem_sources.md`) remain the official bulk route.

## 6. OEM and chip-vendor updaters

### OEM-1 Dell: Command | Update, SupportAssist [verified]

- **Dell Command | Update.**
  - DCU 5.7.2 (Intel/AMD, September 2026) needs .NET Desktop Runtime 10.0.8 or later; DCU 5.7.1 for Arm shipped August 2026 (Dell KB 000177325).
  - Dell describes DCU as a standalone app for commercial client computers that installs BIOS, firmware, driver and application updates "based on the computer identity".
  - Its catalogs (CatalogIndexPC.cab, platform catalogs and the legacy quarterly CatalogPC.cab) are in `oem_sources.md` DELL-1.
- **Old PCs.** The KB says nothing about old models; coverage of older models is [unverified].
- **Incidents (NVD):**
  - SupportAssist Client below 3.2.0.90: CVE-2019-3718 (improper origin validation, CSRF; 8.8) and CVE-2019-3719 (an adjacent attacker can make the client download and run arbitrary executables; 8.0).
  - `dbutil_2_3.sys`: CVE-2021-21551 (insufficient access control in a Dell kernel driver; 8.8; in CISA KEV since 2022-03-31).
  - BIOSConnect HTTPS stack: CVE-2021-21571 (improper certificate validation, payload tampering; firmware).
  - Dell Command | Update, Dell Update and Alienware Update 4.9.0 A01 and earlier: CVE-2023-28071 (insecure operation on a junction or mount point leading to arbitrary folder creation and DoS; 6.3).
- **PC-Doctor Toolbox** before 7.3: CVE-2019-12280 (uncontrolled search path). Reports often tie it to Dell SupportAssist; that link is [unverified] here.

### OEM-2 HP: Image Assistant (HPIA), Client Management Script Library (CMSL), Support Assistant [verified]

- **HPIA 5.3.7** (09/08/2026; SoftPaq sp174326):
  - Windows 10/11; desktops, notebooks and workstations.
  - 5.1.6 added `/ReferenceFile` and removed Windows 8.1 support.
  - 5.1.11 falls back to a "generic" reference file when a platform has no supported OS, and requires TLS 1.2 or later.
  - 5.2.0 error messages show SoftPaq verification: "not signed by HP" and "WinVerifyTrust returned an error".
  - 5.3.3 fixed an unnamed vulnerability.
- **CMSL** 1.9.1 (2026-11-13): see `oem_sources.md`.
- **HP Support Assistant (NVD):**
  - CVE-2019-6328 and CVE-2019-6329 (8.7.50 and earlier: a user can gain SYSTEM and modify files and directories; 7.8 each);
  - CVE-2022-38395 (DLL hijacking when Fusion launches HP Performance Tune-up; 7.8).
- **Implication:** HPIA's "generic reference file" fallback is the official route for HP models whose OS is no longer listed. It is a legitimate legacy path for our HP source, flagged "down-level".

### OEM-3 Lenovo: System Update, Thin Installer, Update Retriever, Vantage [verified CVEs; partially_verified coverage]

- **The three tools** (Lenovo deployment guide, chapter 1; footer © 2026, undated):
  - System Update detects machine type, model and other system information, and finds applicable packages on Lenovo's CDN.
  - Update Retriever downloads updates into a local or network repository.
  - Thin Installer is a lighter System Update: no installation, no registry keys, no services.
- **Per-machine-type catalogs and `Test-LnvSignature`:** see `oem_sources.md` and `enumeration.md`.
- **Incidents (NVD):**
  - System Update before 5.06.0034 (all published 2015-05-12):
    - CVE-2015-2219: predictable security tokens on the `SUService` named pipe, leading to local privilege escalation; 7.2.
    - CVE-2015-2233: CA chain not validated during signature validation, so a man-in-the-middle can upload and execute files; 8.3.
    - CVE-2015-2234: world-writable update directory, so a file can be swapped after its signature is validated; 6.9.
  - Lenovo Accelerator Application: CVE-2016-3944 (spoofed update response from `susapi.lenovomm.com`; 7.5). NVD cites the Duo Labs study and LEN-6718.
  - Lenovo Vantage (all published 2025-07-17):
    - CVE-2025-6230: SQL injection into its local SQLite database; 4.8.
    - CVE-2025-6231: a modified configuration file leads to elevated code execution; 8.5.
    - CVE-2025-6232: modified registry locations lead to elevated code execution; 8.5.

### OEM-4 ASUS: Live Update (ShadowHammer), DriverHub, Armoury Crate [verified]

- **ShadowHammer** (Kaspersky Securelist, 25 Mar 2019):
  - Trojanized ASUS Live Update builds were served from ASUS's own update servers between June and November 2018.
  - They carried valid signatures from ASUSTeK certificates.
  - Over 57,000 Kaspersky users installed them, and the targeting list held more than 600 MAC addresses.
- **CVE-2025-59374** (NVD published 2025-12-17; CVSS 4.0 score 9.3; added to CISA KEV the same day) records this supply-chain compromise. It notes that Live Update reached end of support in October 2021.
- **DriverHub** (researcher write-up at mrbruh.com, undated; timeline in the post):
  - a background service answering on `127.0.0.1:53000` for `driverhub.asus.com`;
  - the origin check matched by prefix or substring, so `driverhub.asus.com.<attacker>` passed;
  - the `UpdateApp` endpoint accepted any URL containing `.asus.com`;
  - it executed any ASUS-signed executable with admin rights;
  - the exploit chain used a signed `AsusSetup.exe -s` with an INI `SilentInstallRun` command.
  - Timeline: reported 08/04/2025; ASUS confirmed the fix live 18/04/2025.
  - CVE-2025-3462 (8.4) and CVE-2025-3463 (9.4) were published 2025-05-09. ASUS says only motherboards are affected; the researcher disputes this.
  - CVE-2026-1880 (published 2026-04-16; 5.4): incorrect permissions on resources during DriverHub's update validation let a local user alter a file that then passes the checks and runs elevated.
- **Armoury Crate:**
  - CVE-2025-1533: stack overflow in the `AsIO3.sys` kernel driver; 8.2.
  - CVE-2025-3464: TOCTOU race leading to authentication bypass; 8.4.
- **MyASUS** was not examined [unverified].
- **Implication:** this is the strongest evidence in the set for four rules:
  1. A valid vendor signature is not proof of safety.
  2. Never expose a local HTTP or RPC endpoint.
  3. Never run arbitrary vendor-signed executables with attacker-controlled arguments or side files.
  4. Never validate URLs by substring.

### OEM-5 MSI Center (Live Update functions) [verified via NVD; advisory page 403]

- **CVE-2024-37726:** insecure permissions in MSI Center 2.0.36.0 allow local privilege escalation through the Export System Info function in `MSI.CentralServer.exe`; 6.8.
- **CVE-2025-27812:** TOCTOU local privilege escalation; 8.1.
- **CVE-2025-27813:** missing PE signature validation; 8.1.
- Both 2025 CVEs affect MSI Center before 2.0.52.0 (NVD published 2025-04-10).

### OEM-6 Gigabyte App Center and the firmware updater [verified]

- **The mechanism** (Eclypsium, published 31 May 2023, updated 23 May 2024):
  - A UEFI module drops `GigabyteUpdateService.exe` through the Windows Platform Binary Table (WPBT).
  - That service downloads and runs payloads from `http://mb.download.gigabyte.com/FileList/Swhttp/LiveUpdate4`, from an HTTPS URL with incorrect certificate validation, or from a bare-hostname `https://software-nas/...` URL.
  - The firmware does no cryptographic signature verification.
  - Affected models rose from 271 to 406.
- **Mitigations.** Gigabyte advisory at gigabyte.com/Press/News/2091. Eclypsium recommends disabling "APP Center Download & Install".
- **Implication:** an update channel that is "signed" but fetched over HTTP or with broken TLS is a backdoor. Even legitimate vendor tooling can be the attack surface.

### OEM-7 Acer Care Center [verified via NVD]

- **CVE-2021-45975:** DLL hijacking in `ListCheck.exe` in Acer Care Center 4.x before 4.00.3038 allows local code execution with administrator privileges; 7.8.
- **Acer's driver catalog** remains [unverified] (`oem_sources.md` ACER-1).

### OEM-8 Intel Driver & Support Assistant (DSA) and the old Driver Update Utility [verified]

- **What DSA covers** (KB 000023000, last reviewed 07/07/2025):
  - only "a subset" of Download Center content, so some Intel products are unsupported;
  - Windows 7, 8/8.1, 10 and 11, 32- and 64-bit; no multi-session OS;
  - it scans system and device information;
  - it uses localhost ports 28385-28389 and HTTPS to `www.intel.com`, `dsadata.intel.com` and `downloadmirror.intel.com`.
- **CVE-2023-27515** (DSA before 23.1.9): XSS allowing an unauthenticated network attacker to escalate privilege; 8.1; INTEL-SA-00878.
- **CVE-2016-1493:** Intel Driver Update Utility before 2.4 fetched updates over cleartext, enabling man-in-the-middle code execution; 7.5; INTEL-SA-00048.
- **The DSA FAQ page** lists questions only; it gives no coverage answers for EOL products.

### OEM-9 AMD Software Auto-Detect and Install [partially_verified]

- **Installer and feed** (`chip_vendors.md`): a 46 MB Auto-Detect web installer and full Adrenalin packages, fed by an undocumented JSON version feed on `drivers.amd.com`. Factory Reset pauses Windows Update and makes rollback to earlier drivers impossible.
- **CVE-2026-40677** (NVD published 2026-06-12; 7.7): AMD optional tools used insecure HTTP. Per AMD-SB-9027 as summarised in `chip_vendors.md`, the fixed tools are Management Console 14.0.0, Ryzen Master 2.14.3 and µProf 5.3.
- **Legacy (pre-RDNA) GPU coverage** was not examined in this topic [unverified].

### OEM-10 NVIDIA App [partially_verified]

- **Product page (undated):** promises the latest Game Ready and Studio drivers. It gives no system requirements and mentions no legacy GPU generations or legacy driver branches.
- **CVE-2025-23358** (published 2025-11-04; 8.2): search-path issue in the NVIDIA App installer leading to code execution and privilege escalation; NVIDIA answer 5717.
- **NVIDIA's lookup endpoint:** see ARCHITECTURE D3 and `chip_vendors.md`.

### OEM-11 Duo Labs "Out-of-Box Exploitation" (2016) [unverified]

- **Not readable.** NVD's CVE-2016-3944 record cites `duo.com/blog/out-of-box-exploitation-a-security-analysis-of-oem-updaters`. That URL now redirects to decipher.sc, and the PDF URL I tried returned an unrelated one-page 2014 file.
- **No figures used.** I could not read the study, so its per-vendor findings and summary table are not used here.

## 7. Incident table (updaters and driver tools)

All rows are verified on NVD by CVE ID unless the row says otherwise. Scores use NVD's first listed metric: v4.0, then v3.1, v3.0, v2.

| Product | ID | Published | Score | KEV | Class | Lesson for us |
|---|---|---|---|---|---|---|
| Lenovo System Update < 5.06.0034 | CVE-2015-2219 | 2015-05-12 | 7.2 (v2) | no | Weak authentication of the privileged service's named pipe | Authenticate the IPC between UI and elevated helper; no long-running privileged service |
| Lenovo System Update < 5.06.0034 | CVE-2015-2233 | 2015-05-12 | 8.3 (v2) | no | CA chain not validated, so MITM | Full chain validation plus a pinned signer per source |
| Lenovo System Update < 5.06.0034 | CVE-2015-2234 | 2015-05-12 | 6.9 (v2) | no | World-writable update dir; swap after signature check | Admin-only staging; verify, then use the same handle |
| Intel Driver Update Utility < 2.4 | CVE-2016-1493 | 2016-01-29 | 7.5 | no | Cleartext transport, so MITM | HTTPS only (already in SPEC) |
| Lenovo Accelerator | CVE-2016-3944 | 2016-06-03 | 7.5 | no | Spoofed update response | Signed manifests; never trust transport alone |
| ASUS Live Update (ShadowHammer, 2018 campaign) | CVE-2025-59374 | 2025-12-17 (Securelist 2019-03-25) | 9.3 | 2025-12-17 | Supply-chain compromise with a valid vendor signature | A signature is necessary but not sufficient: require WHQL catalog plus hash plus allow-listed signer |
| Dell SupportAssist < 3.2.0.90 | CVE-2019-3718 | 2019-04-18 | 8.8 | no | Origin validation, so CSRF on a local service | No local web server; Tauri IPC only |
| Dell SupportAssist < 3.2.0.90 | CVE-2019-3719 | 2019-04-18 | 8.0 | no | Adjacent attacker gets arbitrary EXE run | Never execute downloaded executables (INF-only path) |
| PC-Doctor Toolbox < 7.3 | CVE-2019-12280 | 2019-06-25 | 7.8 | no | DLL search path | Safe DLL search order |
| HP Support Assistant ≤ 8.7.50 | CVE-2019-6328, CVE-2019-6329 | 2019-06-25 | 7.8 | no | Local user to SYSTEM; file/dir modification | Minimal privileged surface; ACLs |
| Dell `dbutil_2_3.sys` | CVE-2021-21551 | 2021-05-04 | 8.8 | 2022-03-31 | Vulnerable vendor kernel driver | No own kernel code (non-goal); flag known-vulnerable drivers |
| Dell BIOSConnect (firmware) | CVE-2021-21571 | 2021-06-24 | 5.9 | no | Certificate validation | Same TLS lesson (firmware is out of scope) |
| Acer Care Center < 4.00.3038 | CVE-2021-45975 | 2022-01-26 | 7.8 | no | DLL hijack, leading to admin code execution | Safe DLL search order |
| HP Support Assistant | CVE-2022-38395 | 2022-12-12 | 7.8 | no | DLL hijack through a launched tool | Do not launch helper tools from writable dirs |
| Gigabyte App Center / WPBT updater | (Eclypsium) | 2023-05-31, upd. 2024-05-23 | n/a | n/a | HTTP or broken TLS; no signature check | HTTPS, chain validation, signature verification |
| Dell Command/Dell Update/Alienware Update ≤ 4.9.0 A01 | CVE-2023-28071 | 2023-06-23 | 6.3 | no | Junction/mount-point abuse | Refuse reparse points in staging paths |
| Intel DSA < 23.1.9 | CVE-2023-27515 | 2023-08-11 | 8.1 | no | XSS in a local web UI, leading to privilege escalation | No browser-reachable local UI |
| MSI Center 2.0.36.0 | CVE-2024-37726 | 2024-07-03 | 6.8 | no | Insecure permissions | ACL review of everything the helper touches |
| MSI Center < 2.0.52.0 | CVE-2025-27812 | 2025-04-10 | 8.1 | no | TOCTOU | Verify-then-use on locked or owned files |
| MSI Center < 2.0.52.0 | CVE-2025-27813 | 2025-04-10 | 8.1 | no | Missing PE signature validation | Verify every artifact |
| ASUS DriverHub | CVE-2025-3462 | 2025-05-09 | 8.4 | no | Origin validation on local HTTP | No local HTTP |
| ASUS DriverHub | CVE-2025-3463 | 2025-05-09 | 9.4 | no | Untrusted input affects system (RCE chain) | No URL substring checks; no executing signed binaries with outside arguments |
| ASUS Armoury Crate `AsIO3.sys` | CVE-2025-1533 | 2025-05-12 | 8.2 | no | Kernel driver overflow | No own kernel code |
| ASUS Armoury Crate | CVE-2025-3464 | 2025-06-16 | 8.4 | no | TOCTOU, leading to authentication bypass | Handle-based checks |
| Lenovo Vantage | CVE-2025-6230, CVE-2025-6231, CVE-2025-6232 | 2025-07-17 | 4.8, 8.5, 8.5 | no | Local DB, config and registry abuse, leading to elevation | Protect our config, DB and registry with admin-only ACLs; the helper never trusts user-writable config |
| SDIO driver packs (`DP_Misc_25062.7z`, `wnBios64.sys`) | (forum, 2025-09-01) | n/a | n/a | n/a | Vulnerable-driver detection in an aggregated pack | No third-party packs; screen against vulnerable-driver lists (see claims to verify) |
| NVIDIA App installer | CVE-2025-23358 | 2025-11-04 | 8.2 | no | Installer search path | Harden our own MSI/installer |
| ASUS DriverHub | CVE-2026-1880 | 2026-04-16 | 5.4 | no | Permissions on update resources during validation | Admin-only staging for our own self-update |
| AMD optional tools | CVE-2026-40677 | 2026-06-12 | 7.7 | no | Insecure HTTP transport | HTTPS only |

## 8. Comparison table

| Product | Kind | Driver sources | Official only? | Old-hardware coverage | Matching | Verification before install | Restore / rollback |
|---|---|---|---|---|---|---|---|
| **SDIO 2.0.9** | OSS (GPLv3) offline pack installer | SamLab plus SDIO community packs over BitTorrent; indexes | No (repacks, user submissions) | Broadest in this set (XP–11; ~40–79 GB) | Own re-implementation of the rank; date-only "newer"; no version tie-break | None cryptographic; `CatalogFile` line counts as signed; auto-clicks warnings | Restore point (changes frequency); no package rollback |
| **SDI (sdi-tool.org)** | Original tool, disputed status | Driverpacks | No | Claims 2000–11 | Not examined | Not examined | Site claims restore point |
| **Driver Store Explorer (RAPR) 1.0.75** | OSS (GPL-2.0) store manager | Local driver store, or a folder chosen by the user | n/a | n/a (no sourcing) | Old = not newest by version, then date | Signer shown via DISM | Export/backup; deletion |
| **NirSoft DriverView / InstalledDriversList / DevManView** | Freeware inventory | None | n/a | n/a | None | Optional signer column (DriverView) | None (DevManView: enable/disable/uninstall) |
| **Double Driver** | Freeware backup | unverified | n/a | unverified | n/a | unverified | unverified |
| **WuMgr 1.1 / PSWindowsUpdate 2.2.1.5** | OSS front ends for WUA | Windows Update / Microsoft Update (WUA) | Yes | As WU (XC-1, XC-3) | WU's own | WU's own | None beyond Windows |
| **Windows Update (Optional updates)** | OS built-in | WU driver feed (shipping labels, CHIDs) | Yes | WU forward-offers older-OS drivers (XC-1) | Windows PnP rank | WHQL/attestation as WU requires | Device Manager "Roll Back Driver" |
| **Intune driver policies / Autopatch (+ Graph beta)** | Enterprise cloud | WU driver feed | Yes | As WU | WU applicability; "recommended" = required plus latest | As WU | Pause only; Microsoft: not a rollback |
| **ConfigMgr (Auto Apply Drivers)** | Enterprise on-prem | Admin-imported INF catalog (OEM packs) | Admin's choice | Whatever the admin imports | PnP IDs, then best match or "all compatible, Windows Setup chooses" | Warns on unsigned; can allow unsigned | OS redeploy |
| **MDT (retired)** | Enterprise deployment | Out-of-box driver folders | Admin's choice | Up to Win10 1809 only | Windows Setup | n/a | n/a |
| **Dell Command Update 5.7.2 / SupportAssist** | OEM updater | Dell catalogs (CatalogIndexPC, platform catalogs) | Yes | Commercial models; old-model coverage unverified | Computer identity (system ID) | Not stated on the KB | Not stated |
| **HP Image Assistant 5.3.7 / CMSL / HPSA** | OEM updater | HP reference files and SoftPaqs | Yes | Win10/11; generic reference file for unsupported OS; no Win8.1 | Platform ID plus OS reference file | HP signature via WinVerifyTrust | Not stated |
| **Lenovo System Update / Thin Installer / Update Retriever / Vantage** | OEM updater | Lenovo CDN catalogs per machine type | Yes | Per-MT catalogs (consumer MTs too, per `oem_sources.md`) | Machine type, model and system info | `Test-LnvSignature` (LCU) | Not stated |
| **ASUS Live Update (EOS 2021) / DriverHub / Armoury Crate** | OEM updater | ASUS servers | Yes (yet compromised in 2018) | Live Update EOS Oct 2021 | Not documented | Signed-EXE checks proved insufficient | Not stated |
| **MSI Center** | OEM updater | MSI servers | Yes | unverified | unverified | Missing PE signature validation before 2.0.52.0 | unverified |
| **Gigabyte App Center / WPBT updater** | OEM updater | Gigabyte servers (HTTP/HTTPS) | Yes | 406 models affected (2023) | unverified | None in firmware; broken TLS | n/a |
| **Acer Care Center** | OEM assistant | unverified | Yes | unverified | unverified | unverified | unverified |
| **Intel DSA** | Chip-vendor updater | Intel Download Center subset | Yes | Win7–11 per KB (2025); subset of products | Local scan plus Intel back end | Not documented | Not documented |
| **AMD Auto-Detect / Adrenalin** | Chip-vendor installer | AMD JSON feed (undocumented) | Yes | Legacy GPUs unverified | Auto-detect | Not documented | Factory Reset prevents rollback |
| **NVIDIA App** | Chip-vendor updater | NVIDIA driver service | Yes | Not stated | GPU detection | Not documented | Not stated |

## 9. Lessons for Driver Manager

### Adopt

- **A1 Offline metadata index (ARCHITECTURE 10.2 screening).**
  - Build a compact index from official candidates only. Fields: HWID/CompatID, TargetOSVersion decorations including BuildNumber, FeatureScore, per-arch CatalogFile, DriverVer date and version, provider, class, ExtensionId and SHA-256.
  - Use it to pre-screen before downloading, as SDIO does with `.inf`/`.cat`-only indexing.
  - Final applicability stays with the Windows oracle (10.3).
- **A2 Default filters.** Show "Missing" and "Better rank" by default. Hide date-only "Newer". Keep Worse, Duplicate and Invalid in an expert view, with the reason (SDIO-5).
- **A3 Decoration rules for explanation.** Reject higher-OS and wrong-arch sections; BuildNumber is a minimum for 10.0 decorations ≥ 14310; the most specific decoration wins. Use these to write the "why" text and to pre-screen, never to override Windows (SDIO-6).
- **A4 Per-device ignore list** that persists, plus a guard that blocks updating the network adapter or storage controller the app or its data depends on during that session (SDIO-11).
- **A5 Network drivers first** for freshly installed PCs. Offer a small official set (WU/Catalog or OEM NIC packages) as the first step (SDIO-3).
- **A6 OEM laptop caution.** Where the system is an OEM notebook, prefer OEM catalog entries, and label chip-vendor generic drivers as such (SDIO-6 notebook markers; SPEC).
- **A7 Verbose candidate log.** For each device, log every candidate with its decoded rank parts, date, version, source and verdict. SDIO writes a similar table, and this directly serves the SPEC's "why this driver" rule.
- **A8 Restore-point discipline.** Abort when a requested restore point fails, unless the user explicitly overrides. Ask once. Never change the 24-hour throttle (SDIO-8; D6).
- **A9 Export and keep previous packages.** Export the current driver package before replacing it (RAPR, SDIO Backup Drivers). Warn that driver-store cleaners remove rollback targets.
- **A10 Recommended / Optional / Firmware split**, with Microsoft's definitions (MS-1, MS-3). Firmware is shown but excluded (non-goal).
- **A11 Let Windows choose among all compatible candidates** (ConfigMgr MS-5) when several official packages apply.
- **A12 Down-level official fallback.** Like HPIA's generic reference file, when an OEM catalog has no entry for the running OS, consider the nearest older OS entries from the same OEM catalog. Label them "made for Windows X", and require the oracle plus a WHQL catalog.
- **A13 Unprivileged inventory, elevation per action** (DevManView 1.80; SPEC).

### Avoid

- **V1** `INSTALLFLAG_FORCE` or any forced install over a better-ranked driver (SDIO-7). It contradicts the SPEC's "never offer a newer driver that ranks lower".
- **V2** Automating any consent, signature or UAC dialog (SDIO auto-clicker). Treat a signature prompt as a verification failure (D8).
- **V3** Inferring "signed" from INF text or scanning catalog bytes for OSAttr. Verify with WinVerifyTrust and catalog APIs, and read the signer score from SetupAPI (`ranking.md`).
- **V4** Date-only freshness and a missing version tie-break. Use rank, then date, then version.
- **V5** Rebuilding the installed driver's rank. Read `DEVPKEY_Device_DriverRank`.
- **V6** Unauthenticated update and bootstrap channels, P2P distribution and firewall-rule changes: SDIO's HTTP `.torrent` plus `netsh`; Intel DUU, Lenovo Accelerator, Gigabyte and AMD tools. HTTPS only, with full chain validation, signed manifests and pinned signers.
- **V7** Treating any vendor-signed file as trusted. ShadowHammer had valid ASUS signatures; DriverHub ran any ASUS-signed EXE with attacker-supplied INI files.
  - Require a WHQL catalog that covers every file.
  - Allow-list signer names per source.
  - Check the published hash.
  - Use the INF install path only; vendor installers need explicit consent per SPEC.
- **V8** Any listening socket, local web server or browser protocol handler (DriverHub, SupportAssist CSRF, Intel DSA local ports and XSS). Use Tauri IPC only. The elevated helper accepts only a narrow, typed command set from our signed UI process.
- **V9** Privileged operations on user-writable paths:
  - SDIO's `install64.exe` in `%TEMP%\SDIO` is executed if one is already there;
  - LSU's world-writable dir; MSI Center TOCTOU; DCU junctions; DriverHub CVE-2026-1880; HP Support Assistant LPE.

  The helper stages into an admin-only ACL'd directory, refuses reparse points, re-hashes after the copy and installs from the verified copy.
- **V10** DLL search-order hijacking (PC-Doctor, Acer, HP Support Assistant 2022, NVIDIA App installer). Harden our installer and helper: system32-only DLL search, and no loading from download or staging dirs.
- **V11** Shipping or installing vendor utility kernel drivers (`dbutil`, `AsIO3`, the `wnBios64` pack incident). Keep the non-goal. Consider flagging candidates that appear on Microsoft's vulnerable-driver lists [to verify].
- **V12** Changing system settings or deleting system logs as a side effect: restore-point frequency, firewall rules, `SetupAPI.dev.log` (SDIO-3, SDIO-8).
- **V13** Community or unofficial packs with no provenance, even as an "advanced" option (SDIO-2). Keep the allow-list.
- **V14** Bulk silent installs. Install in batches with per-device checkpoints and stop at the first failure. Do not update the device the app depends on (SDIO-11).

### Measuring "better than the competitors"

This is a proposal, not something done in this pass. Track these per test machine or VM, including old-hardware images:

1. Coverage: share of devices with Code 28 or a generic driver that get an official signed candidate.
2. Correctness: zero offers that Windows would rank worse, checked against the oracle.
3. Safety: zero unsigned or non-WHQL installs, and every package verified.
4. Bytes downloaded per resolved device.
5. Time to first result.
6. Rollback success rate.

A fair comparison with SDIO's "Better Match" list would run SDIO only inside a disposable, isolated VM, handled by a person under a policy decision. It must never feed SDIO packs into our pipeline.

## 10. Risks and unknowns

- **The 2025–2026 incident list may be incomplete.** The search budget ran out; I used only CVE-ID lookups after that. Vendor advisory pages for MSI, Lenovo and ASUS were blocked or empty.
- **The SDI/SDIO safety dispute** (SDIO-1) cannot be settled from primary sources.
- **SamLab's pack-building process and pack licensing** are unknown.
- **Catalog OSAttr in Windows driver selection.** Whether, and how, Windows uses OSAttr is not established. SDIO ranks on it.
- **The SDIO auto-clicker's target dialogs** are inferred from geometry and labels, not named in code.
- **Coverage of old models** by Dell DCU, Lenovo System Update and Intel DSA is undocumented on the pages opened. The Intel DSA OS list (Windows 7/8.1) may be stale.
- **HPIA dates** may be DD/MM (U3).
- **Duo Labs 2016 study** contents unavailable.
- **Double Driver, MyASUS, MSI Center** live-update internals and the Acer driver catalog are unverified.
- **The 2026 cross-signed trust removal** may reduce real coverage of old drivers on Windows 11 enforcement-mode PCs; its effect on PnP install offers is not yet measured (XC-5).

## 11. Sources (all opened 2026-12-08 unless noted)

**SDIO and SDI**
- SDIO SVN trunk r894 (source/*.cpp, *.c, *.h; docs/changelog.txt; docs/SDIO Reference Manual.pdf; scripts/process_update.bat): https://svn.code.sf.net/p/snappy-driver-installer-origin/code/trunk/
- SDIO download page: https://www.glenn.delahoy.com/snappy-driver-installer-origin/
- SDIO home page: https://www.snappy-driver-installer.org/
- SDIO forum, "Trojan in" thread: https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/trojan-in/
- SDIO forum, driver-pack submission thread: https://www.glenn.delahoy.com/community/snappy-driver-installer-origin/attempting-to-submit-drivers-to-the-new-sdio-made-driver-pack/
- SourceForge projects: https://sourceforge.net/projects/snappy-driver-installer-origin/ ; https://sourceforge.net/projects/snappy-driver-installer/
- Chocolatey package: https://community.chocolatey.org/packages/sdio
- Original SDI site: https://sdi-tool.org/
- RMPrepUSB blog post (2017-05-30): https://rmprepusb.blogspot.com/2017/05/snappy-driver-installer-is-dead-long.html

**Other tools**
- RAPR: https://github.com/lostindark/DriverStoreExplorer (README, NativeDriverStore.cs, DismUtil.cs, PNPUtil.cs, SetupAPI.cs, DriverInsights.cs); GitHub API for release, push date and stars
- NirSoft: https://www.nirsoft.net/utils/driverview.html ; https://www.nirsoft.net/utils/installed_drivers_list.html ; https://www.nirsoft.net/utils/device_manager_view.html
- WuMgr: https://github.com/DavidXanatos/wumgr (README; GitHub API)
- PSWindowsUpdate: https://www.powershellgallery.com/api/v2/FindPackagesById()?id='PSWindowsUpdate' ; https://github.com/mgajda83/PSWindowsUpdate (README; GitHub API)

**Microsoft**
- UpdateDriverForPlugAndPlayDevicesW (2025-07-01): https://learn.microsoft.com/en-us/windows/win32/api/newdev/nf-newdev-updatedriverforplugandplaydevicesw
- Publish a driver to Windows Update (2025-08-05): https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update
- Intune driver update policies (2026-04-09): https://learn.microsoft.com/en-us/intune/device-updates/windows/manage-driver-updates
- Autopatch, manage driver and firmware updates (2025-06-04): https://learn.microsoft.com/en-us/windows/deployment/windows-autopatch/manage/windows-autopatch-manage-driver-and-firmware-updates
- Autopatch programmatic controls (2026-11-21; reached via the old deployment-service-drivers URL): https://learn.microsoft.com/en-us/windows/deployment/windows-autopatch/manage/windows-autopatch-driver-and-firmware-update-programmatic-controls
- ConfigMgr, manage drivers (2026-08-31): https://learn.microsoft.com/en-us/intune/configmgr/osd/get-started/manage-drivers
- ConfigMgr task-sequence steps (2026-08-31): https://learn.microsoft.com/en-us/intune/configmgr/osd/understand/task-sequence-steps
- MDT release notes (2026-08-31): https://learn.microsoft.com/en-us/intune/configmgr/mdt/release-notes
- MDT documentation root (2026-11-02): https://learn.microsoft.com/en-us/intune/configmgr/mdt/

**OEM and chip vendors**
- Dell Command | Update KB 000177325: https://www.dell.com/support/kbdoc/en-us/000177325/dell-command-update
- HP Image Assistant: https://ftp.hp.com/pub/caps-softpaq/cmit/HPIA.html
- Lenovo deployment guide, chapter 1: https://docs.lenovocdrt.com/guides/sus/su_dg/su_dg_ch1/
- Intel DSA KB 000023000 (reviewed 07/07/2025): https://www.intel.com/content/www/us/en/support/articles/000023000/software/software-applications.html
- Intel DSA FAQ: https://www.intel.com/content/www/us/en/support/topics/idsa-faq.html
- NVIDIA App: https://www.nvidia.com/en-us/software/nvidia-app/
- Kaspersky Securelist, Operation ShadowHammer (2019-03-25): https://securelist.com/operation-shadowhammer/89992/
- Eclypsium, Gigabyte App Center backdoor (2023-05-31, updated 2024-05-23): https://eclypsium.com/blog/supply-chain-risk-from-gigabyte-app-center-backdoor/
- ASUS DriverHub researcher write-up (undated): https://mrbruh.com/asusdriverhub/

**NVD records** (https://nvd.nist.gov/vuln/detail/<ID>): CVE-2015-2219, CVE-2015-2233, CVE-2015-2234, CVE-2016-1493, CVE-2016-3944, CVE-2019-3718, CVE-2019-3719, CVE-2019-12280, CVE-2019-6328, CVE-2019-6329, CVE-2021-21551, CVE-2021-21571, CVE-2021-45975, CVE-2022-38395, CVE-2023-28071, CVE-2023-27515, CVE-2024-37726, CVE-2025-27812, CVE-2025-27813, CVE-2025-3462, CVE-2025-3463, CVE-2025-1533, CVE-2025-3464, CVE-2025-6230, CVE-2025-6231, CVE-2025-6232, CVE-2025-23358, CVE-2025-59374, CVE-2026-1880, CVE-2026-40677.

**Earlier project research used for context:** `docs/research/ranking.md`, `verify_install.md`, `oem_sources.md`, `chip_vendors.md`, `enumeration.md` (2026-12-07); teammate `component_legacy.md` (XC-1 to XC-11).
