# verify_3: adversarial fact-check of V-20, V-8, V-14, V-6, V-27, V-7

Checked 2026-12-10. Method: every claim treated as suspect; accepted only when a primary source opened in this
session settles it. Web pages, JSON, CSV, XML and source-code text only. Nothing executable, no archive, no
catalog, no driver package was downloaded or run. The blocklist ZIP and the hvciscan tool were checked with
HTTP HEAD or their HTML details pages only. No hardware IDs or user data were sent anywhere.

Verdict scale: confirmed / corrected / refuted / unverifiable. Finding status: verified (primary source opened),
partially_verified, unverified, contradicted.

## Summary table

| ID | Claim (short) | Verdict | Confidence | One-line reason |
|---|---|---|---|---|
| V-20 | Memory-integrity state readable unelevated on Win10 22H2 and Home | unverifiable | high | Learn says query Win32_DeviceGuard "from an elevated" session; no page covers unelevated access or Home |
| V-8 | Static HVCI checks predict load blocks with few misses | unverifiable | high | Checks match Microsoft's image-level criteria, but no source measures accuracy; Microsoft says static tools miss runtime violations |
| V-14 | CryptCATAdmin member hash = Microsoft Authenticode hash = LOLDrivers Authentihash (SHA-256 and SHA-1) | corrected | medium | Same algorithm by design for well-formed PE files, undocumented for the API; App Control documents a flat-hash fallback; implementations differ on edge cases |
| V-6 | Layout, signing, terms and Deny semantics of the block-rules archive | corrected | medium | Deny semantics and part of the layout confirmed; signing and exact file list undocumented; no redistribution grant found |
| V-27 | Coverage cost of hard-blocking LOLDrivers "vulnerable" entries in the corpus | unverifiable | high | Needs the corpus hashes; LOLDrivers data shows a small but non-zero set of real device drivers (card readers, webcam, serial, NIC helpers) |
| V-7 | WDDM 1.0-1.2 drivers (GMA 945, 4 Series) load and work on Windows 11 24H2/25H2 | unverifiable | high | No Microsoft statement either way; Windows 11's stated minimum is a WDDM 2.0 driver; the two examples exist only on Core 2/Atom-era platforms |

---

## V-20. Memory-integrity state readable unelevated (Win32_DeviceGuard and registry) on Windows 10 22H2 and Home

Verdict: **unverifiable** (confidence high). Status of sub-findings below.

Findings
1. [verified] Learn "Enable memory integrity" (updated 2026-11-17): Win32_DeviceGuard exists on Windows 10,
   Windows 11 and Server 2016+, and "can be queried from an elevated Windows PowerShell session". The same page
   says to run msinfo32 "from an elevated PowerShell session". It does not say that an unelevated query fails;
   it simply never describes one. No edition restriction is stated for the class.
   https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
2. [verified] The registry values on that page (`...\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity`
   `Enabled`, `Locked`, `WasEnabledBy`) are configuration values (the page uses them to turn the feature on);
   they do not say whether it is running.
3. [verified] Learn "Memory integrity enablement" (OEM page, updated 2026-06-12) documents a volatile running-state
   value: `HKLM\System\CurrentControlSet\Control\CI\State`, value `HVCIEnabled`. ACLs not documented.
   https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement
4. [verified] Learn NtQuerySystemInformation (updated 2025-08-27): `SystemCodeIntegrityInformation` returns
   `CodeIntegrityOptions`; `0x400 CODEINTEGRITY_OPTION_HVCI_KMCI_ENABLED`; also 0x800 audit mode, 0x1000 strict.
   No privilege requirement is stated; the page warns the function "may be altered or unavailable". The HLK HVCI
   page (updated 2023-04-03) points to this flag for checking memory integrity programmatically.
   https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation
5. [verified] Learn "Windows security features licensing and edition requirements" (updated 2026-10-08) lists HVCI,
   VBS and the vulnerable driver blocklist for Pro, Enterprise, Pro Education and Education. There is no Home
   column, so Microsoft documents nothing about Home here. The Support "Core isolation" page (undated) names no
   editions.
6. [unverified] Secondary sources (forum/blog search results) say the WMI query works from a standard user
   prompt. Not primary; not used.
7. Not tested: no local experiment was run (the brief limits this pass to reading). The MI-22 observation (works
   unelevated on build 26200 of the research PC) stands as a single-build, single-edition observation.

Design effect (D28): implement a tri-state reading (running / not running / unknown) from several documented
sources in this order: Win32_DeviceGuard `SecurityServicesRunning` contains 2; `CI\State\HVCIEnabled`;
`NtQuerySystemInformation` flag 0x400 through run-time linking. Do not use the `Scenarios` key as "running".
Treat "unknown" as "possibly on": run the static HVCI checks and show the warning. Keep the helper's own elevated
re-read. Keep the lab test on Windows 10 22H2 Home and Pro and Windows 11 Home.

---

## V-8. Static HVCI checks predict real memory-integrity load blocks with few misses

Verdict: **unverifiable** (confidence high).

Findings
1. [verified] The three checks match Microsoft's documented image-level incompatibilities (Learn "Driver
   Compatibility with HVCI", updated 2023-04-03): "Execute-Write Section"; "Section Alignment Failures" (must be a
   multiple of 0x1000); "IAT in Executable Section". The INIT exception matches the FAQ: on Windows 10 the W bit of
   an RWX INIT section from old WDKs is stripped automatically. "Unsupported Relocs" applies only to 1507-1607.
   https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard
2. [verified] The same page lists runtime-only categories (executable pool type, executable page protection,
   executable MDL mapping) and says the HLK test is "a basic test"; Microsoft "strongly" recommends functional
   testing with memory integrity on. Learn "Virtualization-based Security (VBS)" (updated 2025-09-04) says static
   code analysis tools "simply aren't capable of detecting all memory integrity violations possible at runtime".
   These runtime faults are failures or crashes rather than load blocks, so they do not refute the claim, but no
   source states that load blocks are decided only by the three image properties.
   https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-vbs
3. [verified] Other load-time blocks under memory integrity that the static checks cannot predict: the vulnerable
   driver blocklist is enforced whenever HVCI is on (driver block rules page, 2026-10-08), and event 3074 is a
   "Page hash failure while hypervisor-protected code integrity was enabled" (event IDs page, updated
   2026-11-17). 3111 = file did not meet the HVCI policy. The OEM page (2026-06-12) says memory integrity
   compatibility events are "Generally" EventID 3087 (3087 is not on the event-ID page).
4. [verified] Auto-enabled memory integrity is silently turned off when a boot-critical driver is incompatible
   (HLK page). Some incompatibilities therefore show up as memory integrity off, not as a blocked driver.
5. [verified, new] Microsoft ships a readiness scanner: "Memory integrity system readiness scan tool",
   `hvciscan_amd64.exe` / `hvciscan_arm64.exe`, version 10.0.25884.1000, Download Center published 2024-07-15
   (https://www.microsoft.com/en-us/download/details.aspx?id=105437, details page read, nothing downloaded);
   MSRC ADV230004 (2023-08-08) re-released it with a resource section. It "notifies you if the device has any
   known compatibility issues"; what it checks is not documented. MI 5.3 said no such tool was found: outdated.
6. [verified, new] LOLDrivers' "LoadsDespiteHVCI" flag is not a memory-integrity compatibility result. MagicSword
   (blog 2025-07-01) says it comes from Trail of Bits' HVCI-loldrivers-check script, whose README (repo created
   2023-08-10) says it checks which drivers "are not blocked by the current HVCI blocklist". The flag was applied
   by `bin/hvcitag.py` (commit 2023-12-22). It must not be used as ground truth for V-8.
7. [unverified, inference] Two implementation risks for the checker: (a) whether the INIT exemption is by name
   or by section characteristics is not documented; (b) when the IAT data directory is empty, the IAT thunks
   named by the import descriptors' FirstThunk can still sit in an executable section.

Design effect (D28): keep the three checks, but label them "known image-level incompatibility", not "will load".
Use hvciscan, events 3087/3111/3074 and real loads in the lab as the reference; count misses separately for
blocklist hits and page-hash failures. Do not use LOLDrivers' HVCI flag for this evaluation.

---

## V-14. CryptCATAdminCalcHashFromFileHandle2 member hash = Microsoft hash rules = LOLDrivers Authentihash

Verdict: **corrected** (confidence medium).

Findings
1. [verified] Learn CryptCATAdminCalcHashFromFileHandle2 (updated 2024-02-22) only says it "calculates the hash
   for a file by using the specified algorithm". It does not say which hash (flat or PE image) is computed.
2. [verified] Learn MakeCat (updated 2025-03-12): catalog members are hashed with the default SIP for the file
   type; "If no default installed SIP is found, the Flat SIP will be used." Learn PE format (updated 2026-09-10,
   Appendix A): "The PE image hash for a specific file can be included in a separate catalog file."
3. [verified] Learn "App Control policy rules and file rules" (updated 2026-11-02): Hash rules use the
   "Authenticode/PE image hash" (SHA-1 and SHA-256), plus SHA-1/SHA-256 hashes "of first page" (these are the
   "Hash Page" rules, not full page-hash tables). Exception: "There are some rare cases where a file's format
   doesn't conform to the Authenticode spec and so App Control falls back to use the flat file hash"; rules
   for such files carry the flat hash.
4. [verified] LOLDrivers computes Authentihash MD5/SHA-1/SHA-256 with LIEF `pe.authentihash(...)`
   (`bin/metadata-extractor.py`). Commit 1704c923 (2026-03-13) moved 84 hashes copied from Microsoft's SiPolicy
   that had been stored as file hashes into the Authentihash fields, in 58 YAML files; it says the SiPolicy deny
   hashes "are actually authenticode hashes". So part of LOLDrivers' Authentihash data is Microsoft's own value
   and part is LIEF's, and the file-hash columns were polluted until March 2026 (others may remain).
5. [verified] Implementations differ on edge cases: LIEF 0.11.1 (blog 2021-02-22) fixed Authentihash bugs
   (full 8-byte section names, last data-directory entry, overlay holding the signature). An open
   google/authenticode-rs PR #273 (opened 2026-10-10, not merged, third-party evidence) reports that SignTool pads
   unsigned files whose size is not a multiple of 8 before hashing and that the library did not.
6. [contradicted between Microsoft documents] Learn PE format Appendix A says the area past the last section "is
   not hashed", while the Authenticode spec linked from the App Control page (Authenticode_PE.docx, not opened:
   docx is a ZIP container) is described by third-party implementations as hashing trailing data before the
   certificate table. An "independent" implementation built from the Learn appendix would disagree with Windows
   on files with overlay data.
7. Data point [verified from LOLDrivers JSON, Last-Modified 2026-12-07]: 2,235 unique file SHA-256 but 1,913 unique
   Authentihash SHA-256; 131 Authentihash SHA-256 values are shared by two or more different files (up to 30),
   i.e. re-signed variants that only the Authenticode hash catches.

Corrected claim: for well-formed PE files all three are meant to be the Authenticode PE image hash (catalog
members use the file type's SIP; App Control hash rules use the Authenticode/PE image hash; LOLDrivers computes
it with LIEF or copies Microsoft's SiPolicy value), so parity is expected but undocumented for
CryptCATAdminCalcHashFromFileHandle2 and still needs the parity test. It is not universal: App Control falls back
to the flat file hash for files that do not conform to the Authenticode spec, implementations have differed on
unsigned files whose size is not a multiple of 8 and on trailing data, and LOLDrivers' file-hash columns held 84
misclassified Authenticode hashes until 2026-03-13.

Design effect (D27): reuse the step 8 hashes only after the parity test, and still compute the flat SHA-1/SHA-256
of every kernel binary; compare both hash kinds against Microsoft's Hash deny rules and against both LOLDrivers
columns; ignore "Hash Page" rules (first-page hashes) unless a first-page hash is computed. Parity test corpus
must include unsigned (catalog-only) .sys files with sizes not a multiple of 8 and files with overlay data.

---

## V-6. Layout, signing, redistribution terms and Deny-rule semantics of the block-rules archive

Verdict: **corrected** (confidence medium).

Findings
1. [verified] Endpoint: HEAD https://aka.ms/VulnerableDriverBlockList (2026-12-10) -> 301 to
   https://download.microsoft.com/download/75bf7aa6-7700-43cc-bbac-9dfc0cc4ed50/VulnerableDriverBlockList.zip.
   HEAD of that URL (headers only): 200, `application/octet-stream`, 333,655 bytes, Last-Modified
   2026-05-14 10:50:42 GMT. Not downloaded.
2. [verified, new] Download Center details page https://www.microsoft.com/en-us/download/details.aspx?id=108667:
   "Microsoft Vulnerable Driver Blocklist", version 10.0.29545.0, published 2026-05-14, 325.8 KB, described as
   the "May 2026 Update", supported OS Windows 11. No file list, no licence text.
3. [verified] Layout per Learn "Microsoft recommended driver block rules" (updated 2026-10-08): the download holds
   the binaries, of which you pick "either the audit only version or the enforced version" and rename to
   SiPolicy.p7b; the XML policy file is downloadable from the same link; "This policy contains Allow All
   rules" (remove them before merging into an allowlist policy); Download Center versions for Windows Server 2016
   are included. The page no longer carries the XML inline, although its text still refers to "the blocklist
   included in this article". Exact file names, and whether both an audit and an enforced XML exist, are not
   documented. Third-party parsers (LOLDrivers `bin/blocklist_analysis.py`, Cyb3r-Monk repo) read a file named
   `SiPolicy_Enforced.xml` [partially_verified, third-party]. A Microsoft Q&A reply naming `SiPolicy_Audit.p7b`
   and `SiPolicy_Enforced.p7b` is labelled "AI answer"; not used.
4. [unverified] Signing: no Microsoft page says whether the binaries in the ZIP are signed. A ZIP cannot carry an
   Authenticode signature; the only integrity anchor documented is the HTTPS download from download.microsoft.com.
5. [verified] Terms: neither the Learn page nor the Download Center page publishes a licence or redistribution
   grant. Microsoft's Terms of Use (last updated 2022-02-07) say downloadable software is for end users under its
   licence agreement and other reproduction or redistribution is prohibited, and site documents are for
   informational, non-commercial or personal use. Whether a licence file sits inside the ZIP is unknown. Shipping
   the XML/P7B, or data derived from them, in the app bundle is therefore not cleared (legal question).
6. [verified] Deny semantics, Learn "App Control policy rules and file rules" (updated 2026-11-02): both bounds:
   closed range for Allow and Deny; only MinimumFileVersion on a Deny rule: versions "less than or equal" are
   blocked; only MaximumFileVersion on a Deny rule: versions "greater than or equal" are blocked. FileName rules
   use OriginalFileName from the version resource by default. Hash = Authenticode SHA-1/SHA-256 plus first-page
   hashes; flat-hash fallback for non-conforming files. MI 5.4's wording is confirmed.
7. [verified, new] A widely used consumer disagrees: LOLDrivers `bin/blocklist_analysis.py` (commits 2026-04-10 to
   2026-10-27) treats a Deny FileName rule's MinimumFileVersion as a lower bound and MaximumFileVersion as an upper
   bound, the opposite of Learn for single-bound Deny rules. Its MS-overlap metrics may be off; our parser must
   follow Learn and be tested against Windows' own audit events.
8. [verified, new] Cadence: Learn says the blocklist "is updated quarterly", but the newest download is the May
   2026 update (published 2026-05-14) on 2026-12-10, while the in-OS `driversipolicy.p7b` on the research PC was
   modified 2026-11-15 (244,922 bytes; re-listed 2026-12-10). The claim that the download is usually more complete
   than the in-OS list cannot be checked without comparing versions (event 3099 reports the loaded policy).

Corrected claim: the download behind aka.ms/VulnerableDriverBlockList (download.microsoft.com ZIP; Download Center
v10.0.29545.0, "May 2026 Update", 2026-05-14) contains audit-only and enforced binary policies, the policy XML
(with Allow All rules) and Server 2016 versions (Learn 2026-10-08); exact file names, whether both an audit and
an enforced XML exist, and whether the binaries are signed are undocumented; no licence or redistribution grant is
published, and Microsoft's Terms of Use restrict redistribution; Deny semantics are as documented on Learn
(2026-11-02): both bounds = closed range, Minimum only = versions <= blocked, Maximum only = versions >= blocked.

Design effect (D27, D39): do not bundle Microsoft's files or derived rules until the terms are cleared; the
spec-compliant alternative is a runtime (or update-time) fetch from the allow-listed download.microsoft.com with
the HTTPS origin as the trust anchor and a dated hash recorded in the log. Parse the XML with Learn's semantics
(not LOLDrivers'), test against audit-mode events in the lab, record the policy version (10.0.29545.0) and show
its date; do not claim the download is newer than the in-OS list.

---

## V-27. How many legacy device drivers in the corpus are LOLDrivers "vulnerable" entries

Verdict: **unverifiable** (confidence high). It is a measurement on a corpus that has not been hashed; no source
can settle it.

Findings
1. [verified] Snapshot still current: drivers.csv and drivers.json Last-Modified 2026-12-07 22:26:36 GMT (HEAD and
   GET 2026-12-10); repository pushed 2026-12-07T22:26:31Z, licence Apache-2.0 (GitHub API). 719 entries: 594
   "vulnerable driver", 125 "malicious" (CSV and homepage). Samples: 2,415 in JSON (homepage says 2,421).
   Sample-level counts match MI 5.5 (2,324 with file SHA-256, 2,369 with Authentihash SHA-256, 2,374 with
   Authentihash SHA-1; 15 entries without Authentihash SHA-256); unique values are lower (2,235 file SHA-256,
   1,913 Authentihash SHA-256).
2. [partially_verified, heuristic on JSON ResearchEvidence] Most vulnerable entries are utility, overclocking,
   anti-cheat or security drivers. A small number are real device drivers or ship inside device packages:
   Realtek `rtsper.sys` ("RTS PCIE READER Driver"), Realsil `rtsuer.sys` ("RTS USB READER Driver"), Logitech
   `lv561av.sys` ("Logitech Video Driver", imports ks.sys and usbd.sys), SUNIX `snxpsamd.sys` ("SUNIX Serial
   Driver"), Realtek `rtsupx.sys`/`cmupx.sys`/`rtstpx.sys` (USB and Type-C device drivers), Intel `iqvw64e.sys`/
   `iqvw64.sys` ("Network Adapter Diagnostic Driver", shipped with Intel NIC packages), Rivet `KfeCoDrv.sys`.
   Each card-reader, webcam and serial entry lists one sample hash. The corpus includes USB and serial
   peripherals and imaging devices (benchmark_methodology), so hits are possible.
3. [verified] LOLDrivers' own IndicatorSemantics: exact file and Authenticode hashes only for blocking; tags are
   hunting names. A block therefore removes only the exact listed binaries, not later fixed versions.
4. [verified] Microsoft also holds some blocks back to avoid breaking devices (block rules page, 2026-10-08), which
   is why a LOLDrivers hit may name a driver that Windows still loads.

Design effect (D27): keep V-27 as a build-time measurement: hash every kernel binary of each corpus candidate
(Authenticode and flat, SHA-1 and SHA-256) against both LOLDrivers columns and Microsoft's rules, review each hit,
and report the count by device class. Expect a small, non-zero cost concentrated in card readers, webcams, serial
cards and NIC packages that bundle diagnostic drivers; when the hit is a bundled helper (for example iqvw64e.sys)
rather than the function driver, the screen should block the package but explain which file caused it.

---

## V-7. WDDM 1.0-1.2 display drivers (GMA 945 8.15.10.2697, 4 Series 8.15.10.2702) load and work on Windows 11 24H2/25H2

Verdict: **unverifiable** (confidence high).

Findings
1. [verified] Windows 11 specifications (undated page, checked 2026-12-10): graphics card "Compatible with
   DirectX 12 or later with WDDM 2.0 driver"; PC Health Check "does not check for graphics card or display".
   This is a stated system minimum, not a statement that WDDM 1.x drivers are refused at load.
   https://www.microsoft.com/en-us/windows/windows-11-specifications
2. [verified] Learn WDDM overview (updated 2025-11-20) lists WDDM 1.0 (Vista) to 3.2 (Windows 11 24H2) but says
   nothing about which older versions Windows 11 still loads; "What's new for Windows 11 display drivers"
   (updated 2025-11-07) is silent too. No Microsoft statement either way was found.
3. [verified] Catalog (searched 2026-12-10): "Mobile Intel(R) 945 Express Chipset Family (Microsoft Corporation -
   WDDM 1.0)", product "Windows 10 and later upgrade & servicing drivers", last updated 2012-09-30; "Mobile
   Intel(R) 4 Series Express Chipset Family (Microsoft Corporation - WDDM 1.1)", same product, 2013-03-10. The
   list pages show version "n/a"; the versions cited come from MI's details-page reads (not re-read here). A
   search by version number returns KB2836964 (Windows 8.1 Preview dynamic update) rows instead.
4. [verified] Intel article 000005654 (last reviewed 2025-02-07): driver prefix 8 = Windows 7 / WDDM 1.1; Intel
   says Windows 11 is "limited to WDDM 3.0 and newer" in the sense that the OS caps the WDDM version used.
5. [unverified, secondary sources only] Windows 11 24H2 requires POPCNT/SSE4.2 and does not boot without them.
   GMA 945 and 4 Series are chipset-integrated GPUs of Core 2, Pentium and Atom platforms, which lack SSE4.2, so
   these two examples probably cannot be tested on 24H2/25H2 at all. No Microsoft page stating the POPCNT
   requirement was found.

Design effect (D23): keep display packages below WDDM 2.0 out of the default offer on Windows 11 (the device is
below Windows 11's stated graphics minimum) or offer them only with the "may not work on Windows 11" flag and the
D42 health check (problem code and adapter not on Basic Display). Run V-7 with discrete PCIe WDDM 1.0-1.2 cards
in a Windows 11-capable PC. GMA 945 and 4 Series exist only on platforms below Windows 11's processor requirement
(unsupported installs only) that probably cannot boot 24H2 (finding 5, unverified), so keep them in the Windows 10
test plan rather than the Windows 11 one.

---

## New findings (verified unless marked)

1. Microsoft's "Memory integrity system readiness scan tool" (hvciscan_amd64/arm64, v10.0.25884.1000,
   Download Center 2024-07-15; MSRC ADV230004, 2023-08-08) exists. MI 5.3's "not found" is outdated. Lab oracle
   only; never run on user PCs.
2. Running-state sources besides WMI: volatile `HKLM\System\CurrentControlSet\Control\CI\State\HVCIEnabled` (OEM
   page 2026-06-12) and `NtQuerySystemInformation(SystemCodeIntegrityInformation)` flag 0x400 (Learn 2025-08-27).
   The `Scenarios\HypervisorEnforcedCodeIntegrity` values are configuration, not state.
3. Newest downloadable blocklist is v10.0.29545.0, "May 2026 Update" (2026-05-14), despite Learn's "updated
   quarterly"; the in-OS policy file on the research PC is newer (2026-11-15).
4. App Control "Hash Page" rules are hashes of the first page only, and App Control uses the flat file hash for
   files that do not conform to the Authenticode spec (Learn 2026-11-02).
5. LOLDrivers commit 1704c923 (2026-03-13): 84 Authenticode hashes from Microsoft's SiPolicy had been stored as
   file hashes in 58 entries; LOLDrivers' Authentihash is computed with LIEF.
6. LOLDrivers' `blocklist_analysis.py` applies Allow-style version bounds to Deny FileName rules, contrary to
   Learn; its Microsoft-overlap numbers should not be reused.
7. LOLDrivers' LoadsDespiteHVCI is a blocklist check (Trail of Bits script, 2023), not a memory-integrity
   compatibility result.
8. Learn PE format Appendix A (2026-09-10) says data after the last section is not hashed; the Authenticode spec
   as implemented by third parties hashes it. Microsoft's documents disagree; follow Windows' behaviour and test.
9. Learn OEM page (2026-06-12) still says auto-enablement "pertains only to clean installs", while "Enable memory
   integrity" (2026-11-17) says Microsoft is expanding enablement to eligible existing Windows 11 devices: the OEM
   page is outdated on this point.
10. Learn's edition table (2026-10-08) documents HVCI, VBS and the driver blocklist only for Pro, Enterprise,
    Pro Education and Education; Home behaviour is undocumented.

## Sources opened (dates as shown by the source)

- Learn, Enable memory integrity, updated 2026-11-17
- Learn, Memory integrity enablement (OEM), updated 2026-06-12
- Learn, Driver Compatibility with HVCI (HLK), updated 2023-04-03
- Learn, HyperVisor Code Integrity Readiness Test, updated 2023-04-03
- Learn, Virtualization-based Security (VBS) (OEM), updated 2025-09-04
- Learn, NtQuerySystemInformation, updated 2025-08-27
- Learn, Windows security features licensing and edition requirements, updated 2026-10-08
- Learn, Understanding App Control event IDs, updated 2026-11-17
- Learn, CryptCATAdminCalcHashFromFileHandle2, updated 2024-02-22
- Learn, MakeCat, updated 2025-03-12
- Learn, PE Format, updated 2026-09-10 (Appendix A)
- Learn, Understand App Control policy rules and file rules, updated 2026-11-02
- Learn, Microsoft recommended driver block rules, updated 2026-10-08
- Learn, WDDM Overview, updated 2025-11-20; What's new for Windows 11 display drivers, updated 2025-11-07
- Microsoft Download Center id=105437 (hvciscan, 2024-07-15) and id=108667 (blocklist, 2026-05-14), HTML only
- MSRC ADV230004 (API JSON), 2023-08-08
- HEAD aka.ms/VulnerableDriverBlockList and the download.microsoft.com ZIP URL, 2026-12-10 (headers only)
- Microsoft Terms of Use, last updated 2022-02-07
- Microsoft Support, Core isolation (undated)
- Windows 11 specifications (undated, checked 2026-12-10)
- Microsoft Update Catalog searches (2026-12-10): 945 WDDM 1.0, 4 Series WDDM 1.1, version strings
- Intel article 000005654, last reviewed 2025-02-07
- LOLDrivers: https://www.loldrivers.io/ (homepage), api/drivers.csv and api/drivers.json (Last-Modified
  2026-12-07), GitHub API repo metadata, bin/metadata-extractor.py, bin/fix_authenticode_hashes.py (commit
  1704c923, 2026-03-13), bin/blocklist_analysis.py (2026-04-10..2026-10-27), bin/hvcitag.py (2023-12-22)
- MagicSword blog "LOLDrivers and HVCI" (2025-07-01); Trail of Bits HVCI-loldrivers-check README (2023-08)
- LIEF 0.11.1 release post (2021-02-22); google/authenticode-rs PR #273 (opened 2026-10-10, open)

Working files (text only): %USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\v3\
(LOLDrivers CSV/JSON exports and script text), analysis scripts v3_analyze_lol.py, v3_analyze_lol2.py,
v3_names.py in the research2 folder.
