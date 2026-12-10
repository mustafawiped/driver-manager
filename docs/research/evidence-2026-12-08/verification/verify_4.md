# verify_4: adversarial fact-check log

- **Batch:** verify_4
- **Date of checks:** 2026-12-10
- **Project:** Driver Manager (Windows 10/11 x64 driver updater, Tauri 2 + Rust + React)
- **Rule applied:** a claim is accepted only when a primary source I opened myself settles it. Anything else is marked unverifiable or unverified.

## 0. Method, scope and constraints

**Web sources.** I read Microsoft primary sources with WebSearch and WebFetch: Learn, Support/KB, Tech Community (Hardware Dev Center and Windows IT Pro blogs), the Lifecycle pages, microsoft.com and the Catalog FAQ.
- The fetch tool cannot reach web.archive.org. I did not try to get around that.
- The GitHub MicrosoftDocs path for the old inline blocklist XML returns 404.
- I did not download the blocklist ZIP behind aka.ms/VulnerableDriverBlockList. A HEAD request only showed that it redirects to a .zip.

**Microsoft Update Catalog requests.** All on 2026-12-10, HTML only:
- 26 `Search.aspx` result pages and 8 `ScopedViewInline.aspx` details pages.
- 3 s between requests; every response was checked to be `text/html`.
- I did not use the download dialog and fetched no CAB, EXE or ZIP.
- The earlier captures from 2026-12-08 (`research2\mslegacy\raw2\`) were used only to measure drift.

**IDs used in queries.** Generic, well-known public example IDs only:
- Realtek RTL8139 `PCI\VEN_10EC&DEV_8139`
- Realtek ALC662 `HDAUDIO\FUNC_01&VEN_10EC&DEV_0662`
- Radeon HD 4870 `PCI\VEN_1002&DEV_9440`
- GeForce 8600 GT `PCI\VEN_10DE&DEV_0402&SUBSYS_043910DE`
- Intel 945GM `PCI\VEN_8086&DEV_27A2`

None of these is this computer's hardware. No user or computer details were sent anywhere.

**Local checks.** Read-only and unelevated (`IsInRole(Administrator)` = False):
- `Get-WinEvent` for event 3099 in `Microsoft-Windows-CodeIntegrity/Operational`;
- `wevtutil gl` for the channel access SDDL;
- `Get-Item` on `C:\Windows\System32\CodeIntegrity\driversipolicy.p7b`.

The computer name in the event XML was deliberately left out.

**Raw evidence and tools:**
- `research2\verify4_raw\`: search pages plus `run_*.json`. Subfolders `b2`–`b5` hold later batches; `details\` holds the six legacy-GPU details pages; `details_*.html` are the two ALC662 entries.
- `research2\verify4_tools\`: `catq.py` (Catalog fetcher), `anal.py`, `cmp39.py`, `win.py`, `win2.py`, `sep.py`, `det.py`, plus `tx*.py` (transcript extraction).

## 1. Verdict summary

| ID | Verdict | Confidence | One line |
|---|---|---|---|
| V-4 | unverifiable | medium | Only a lab test can settle it. The Catalog still lists all six packages, but no Microsoft source says Windows Update offers them to 24H2, 25H2 or 22H2. The claim's OS scope is also outdated. |
| V-17 | corrected | high | Event 3099 is readable unelevated, and its PolicyIdBuffer works as a de facto version, though Microsoft never calls it one. The .p7b metadata contains no version. |
| V-3 | corrected | high | Order, paging, the 1000-row cap, quoted narrowing, the absence of fallback and the two-space pattern were all re-observed. "Newest-1000" is refuted, and the window's membership is not stable. |
| V-19 | unverifiable | medium | Microsoft defines none of these labels. I observed how they are used (section 5). |
| V-5 | unverifiable | medium | The cleanup post is silent about the Catalog. HDC wording implies that expiry removes the item from the catalog listing, but no list of expired drivers exists to test it. |
| V-9 | corrected | medium | No detailed eligibility criteria are published. Both mechanisms are documented: a check before enabling, and a silent turn-off when a boot-critical driver is incompatible. |

---

## 2. V-4

**Claim (unchanged):** "V-4: Windows Update (WUA including optional/BrowseOnly drivers) still offers the Windows 10-labelled legacy packages (Intel 945, 4 Series, HD 3000; Radeon HD 4800; GeForce 8600 GT/8800 GT) to Windows 11 24H2/25H2 and Windows 10 22H2 PCs with that hardware."

**Verdict:** unverifiable. **Confidence:** medium.

**Searched and not found.** I found no Microsoft statement that Windows Update offers these packages, or any Windows 10-targeted driver, to Windows 11 24H2/25H2 or to Windows 10 22H2 after end of support. Places searched:
- Learn/HDC: publishing, rules, limit-distribution, expiry, sharing, gradual rollout;
- Support: driver-update explainer KB5070538;
- WUA API docs;
- WHCP and cleanup blogs.

Only a WUA scan on real hardware can settle this.

### 2.1 Catalog state of the six packages (details pages, fetched 2026-12-10)

| Package (Catalog title) | UpdateID | Version / Version Date | Supported products | Hardware IDs on details page |
|---|---|---|---|---|
| Mobile Intel 945 Express Chipset Family (Microsoft Corporation - WDDM 1.0) | b6edc19f-f3de-4b52-8013-1b7ced686f05 | 8.15.10.2697 / 10/1/2012 | Windows 10 and later upgrade & servicing drivers | pci\ven_8086&dev_27a2, dev_27ae |
| Mobile Intel 4 Series Express Chipset Family (Microsoft Corporation - WDDM 1.1) | 37052336-0dda-48e4-bc37-d9062cde567a | 8.15.10.2702 / 3/11/2013 | Windows 10 and later upgrade & servicing drivers | dev_2a42, dev_2a43 |
| Intel HD Graphics 3000 | 35da9f56-3f31-4b6e-9cd7-7b89c3cfacdc | 9.17.10.4459 / 5/19/2016 | Windows 10 and later upgrade & servicing drivers, Windows 10 and later drivers | dev_0116, 0112, 0126, 0122 |
| AMD "Graphics Adapter WDDM1.1, WDDM1.3, WDDM2.0 - ATI Radeon HD 4800 Series" | b7afcdd1-51e6-4346-95f8-64526b02fe09 | 15.201.1301.0 / 8/19/2015 | Windows 10 and later drivers | ven_1002 dev_9440, 9442, 944c, 9460, 9462 |
| NVIDIA GeForce 8600 GT | 573938a3-83f3-4bd7-86e8-60537a30d6e0 | 21.21.13.4201 / 11/14/2016 | Windows 10 and later drivers | ven_10de dev_0402 **subsys_043910de, subsys_050510de only** |
| NVIDIA GeForce 8800 GT | 752dcdea-807a-46a3-bfe2-731c763da2d9 | 21.21.13.4201 / 11/14/2016 | Windows 10 and later drivers | dev_0602, dev_0611 |

All six are AMD64. All six are still listed in the Catalog, but **a Catalog listing does not mean Windows Update offers the package**:
- HDC "Publish a driver to Windows Update" (updated 2025-08-05) says that with Limit Public Disclosure "Your driver is still published and downloadable from Windows Update but it doesn't show up in either of the public catalog lists". So WU publication and Catalog listing are separate.
- The cleanup post describes expiry as "removing all its audience assignments in Hardware Development Center", which stops WU from offering the driver. The post never mentions the Catalog.
- The GeForce 8600 GT package targets only two SUBSYS-specific IDs. A board with a different subsystem would not match it, even in a lab.

### 2.2 Windows Update semantics (verified)

**WUA search criteria.** Source: `IUpdateSearcher::Search` (Learn, updated 2024-02-22).
- "BrowseOnly=1 finds updates that are considered optional."
- IsAssigned=1: "At most, one assigned Windows-based driver update is returned for each local device on a destination computer."
- The default criteria are `( IsInstalled = 0 and IsHidden = 0 )`.

**Automatic and Manual drivers.** Source: "Understanding Windows Update rules for driver distribution" (Learn, 2025-03-25).
- From Windows 10 version 2004, Windows Update distributes only **Automatic** drivers.
- **Manual** drivers appear under "View optional updates".
- The Catalog does not show which delivery option a package has.

**Offering forward.** Source: "How to limit or expand a driver's distribution" (Learn, 2026-05-23).
- The page says "drivers are always *offered forward*".
- Its examples are Windows 10 releases only (RS1 to RS2/RS3). It says nothing explicit about Windows 11.

**2026 cleanup.** Source: "Removal of unwanted drivers from Windows Update" (HDC blog, 2025-06-19, v2.0 updated 2026-02-24).
- "Microsoft has completed the expiration of the first batch of drivers as of 02/23/2026."
- "The first phase targets legacy drivers that have newer replacements already on Windows Update."
- Later iterations "will expand to cover more categories".
- No list of expired drivers has been published. So whether any of the six packages were expired cannot be determined.

### 2.3 Scope problems in the claim (verified)

**Windows 11 graphics requirement.** "Windows 11 requirements" (Learn, 2026-07-21) requires a graphics card "Compatible with DirectX 12 or later, with a WDDM 2.0 driver".
- The 945 and 4 Series packages call themselves WDDM 1.0 and WDDM 1.1 in their own Catalog titles.
- I did not check the DX12 capability of HD 3000, HD 4800 or GeForce 8 against a primary source.

**Supported processors.** The Windows 11 supported Intel processors list (Learn, 2025-10-30) starts at 8th-generation Core. It lists no 2nd-generation Core, Core 2, Pentium M or Atom N270 series.
- The CPU families that pair with 945, 4 Series and HD 3000 graphics are general knowledge, not re-checked here.
- Therefore Windows 11 on the integrated-graphics PCs in this claim is an unsupported installation.

**Updates on ineligible hardware.** Support article "Installing Windows 11 on devices that don't meet minimum system requirements" (updated 2024-12-12):
- such a PC "will no longer be supported and won't be entitled to receive updates";
- these devices "aren't guaranteed to receive updates".

**Windows 11 lifecycle.** "Windows 11 Home and Pro" (Learn Lifecycle, updated 2026-09-29):
- 24H2 end is shown as 10/14/2026 6:59:59 AM, so servicing ended 2026-10-13 PT.
- 25H2 ends 2027-10-12 PT.
- 26H2 started 2026-09-29.

**24H2 by edition.** KB5127936 (2026-10-28) says "Windows 11, version 24H2 Enterprise and Education editions will continue receiving monthly security updates". Non-security previews are for 25H2 and 26H2 only.

**Windows 10 22H2.**
- Lifecycle (2024-09-17): support ended 2025-10-14.
- Consumer ESU page (microsoft.com, fetched 2026-12-10): coverage runs "through October 12, 2027" and delivers "critical and important security updates". "ESU enrollment does not provide other types of fixes, feature improvements, or product enhancements."
- The page does not mention drivers.

**HDC and Windows 10.** The WHCP Windows 10 deprecation plan (2025-09-26, v2.0 2025-10-07) says: "HDC will continue to accept HLK packages for all Windows 10 versions." It says nothing about WU distribution to Windows 10 after end of support.

### 2.4 Corrected lab framing (for the plan, not a verdict)

**OS matrix:**
- Windows 11 25H2 and 26H2;
- 24H2 only on Enterprise/Education;
- Windows 10 22H2 with and without ESU.

**What to record per device:**
- whether WUA returns the package with BrowseOnly=0 and with BrowseOnly=1, plus UpdateID and RevisionNumber;
- whether the package appears under "View optional updates".

For the 8600 GT, use one of the two listed SUBSYS IDs. Note in the results that Windows 11 on these integrated-graphics systems is unsupported and has no update entitlement.

**Design effect:**
- Do not ship any rule that assumes WU offers these packages.
- At runtime, query WUA (Type='Driver', IsInstalled=0, with BrowseOnly=0 and with BrowseOnly=1) and label Catalog-only candidates "not offered by Windows Update".
- Keep these packages as Catalog fallback subject to the D8 checks.
- On Windows 11 with these GPUs or CPUs, warn that the configuration is unsupported.
- Keep V-4 as a lab item.

---

## 3. V-17

**Claim (unchanged):** "V-17: The version of Windows' in-OS vulnerable-driver blocklist can be read unelevated (event 3099 data or driversipolicy.p7b metadata)."

**Verdict:** corrected. **Confidence:** high.

**Corrected claim:**
- An unelevated process can read a *de facto* version of the in-OS blocklist from event 3099 in `Microsoft-Windows-CodeIntegrity/Operational`; the channel SDDL gives Interactive Users read access.
- For PolicyGUID `{d2bda982-ccf6-4344-ac5b-0b44427b6816}` ("Microsoft Windows Driver Policy"), PolicyIdBuffer (10.0.29545.0 since 2026-11-16) and PolicyHash change with each blocklist update.
- Microsoft documents PolicyIdBuffer only as the PolicyInfo ID from the policy XML, not as a version.
- `driversipolicy.p7b` metadata (size and timestamps) is readable but contains no version, and the signed file's format is undocumented.

### 3.1 Local, unelevated observations (2026-12-10)

Of the 322 events 3099 in the channel, 78 belong to the driver policy GUID.

| PolicyIdBuffer | First seen (local) | Last seen | Events | PolicyHash (first 16 hex) |
|---|---|---|---|---|
| 10.0.27805.0 | 2025-11-26 21:40 | 2026-04-18 16:24 | 35 | B751601D6165D9D5 |
| 10.0.29520.0 | 2026-04-19 11:14 | 2026-11-01 20:13 | 28 | F987874CA747F43C |
| 10.0.29545.0 | 2026-11-16 18:44 | 2026-12-10 08:43 | 15 | 9E1399A555018B71 |

The oldest retained event is from 2025-11-26, so earlier history is not visible.

**Event fields:** PolicyNameLength, PolicyNameBuffer, PolicyIdLength, PolicyIdBuffer, PolicyGUID, Status, Options, PolicyHashSize, PolicyHash, OptionsV2. There is no separate version field.

**Message text:** "Refreshed and activated Code Integrity policy {d2bda982-ccf6-4344-ac5b-0b44427b6816} Microsoft Windows Driver Policy. id 10.0.29545.0. Status 0x0".

**Channel access** (`wevtutil gl`): `O:BAG:SYD:(A;;0xf0007;;;SY)(A;;0x7;;;BA)(A;;0x3;;;BO)(A;;0x5;;;SO)(A;;0x1;;;IU)(A;;0x3;;;SU)(A;;0x1;;;S-1-5-3)(A;;0x2;;;S-1-5-33)(A;;0x1;;;S-1-5-32-573)`. IU (interactive users) have read.

**File:** `C:\Windows\System32\CodeIntegrity\driversipolicy.p7b` is 244,922 bytes, LastWriteTime 2026-11-15 21:37 local. The first 3099 event with the new ID and hash followed on 2026-11-16. The file's metadata carries no version.

### 3.2 Documentation

**"Microsoft recommended driver block rules"** (Learn, updated 2026-10-08):
- "You should find a 3099 event where the PolicyNameBuffer and PolicyIdBuffer match the Name and ID from PolicyInfo settings found in the blocklist App Control Policy XML".
- "The blocklist is updated quarterly. In addition, blocklist updates are delivered through the monthly Windows updates".
- The downloadable list "usually contains a more complete set of known vulnerable drivers than the version in the OS".

**KB5049981** (2025-01-14): lists "Windows Kernel Vulnerable Driver Blocklist file (DriverSiPolicy.p7b)" and "This update adds to the list of drivers that are at risk for Bring Your Own Vulnerable Driver (BYOVD) attacks." This confirms the file name.

**KB5020779** (October 2022) and **"Understanding App Control event IDs"** (Learn, 2026-11-17): neither gives a way to read a blocklist version.

**Not verifiable:** the current downloadable XML's PolicyInfo ID or VersionEx, because the XML is only in a ZIP that I did not download. So I cannot tell whether the in-OS ID is comparable with the published list's ID.

**Design effect:**
- Read the newest event 3099 whose PolicyGUID is `{d2bda982-ccf6-4344-ac5b-0b44427b6816}`. Show PolicyIdBuffer as "blocklist ID (de facto version)" together with PolicyHash and the event time.
- If no such event exists (log rolled over or cleared), report "unknown", not "absent".
- Do not parse the .p7b. Use its size and write time only to detect changes.
- Tell users the in-OS list is a subset of Microsoft's published list.

---

## 4. V-3

**Claim (unchanged):** "V-3: Catalog behaviour is stable: newest-first order, the newest-1000 window (25 rows per page, &p=N), quoted OS-label narrowing, no specific-to-generic ID fallback, and the two-space product separator."

**Verdict:** corrected. **Confidence:** high.

**Corrected claim:**
- Re-observed on 2026-12-10 and unchanged from 2026-12-08:
  - newest-first display order by list date;
  - 25 rows per page with 0-based `&p=N`;
  - a 1000-row cap (40 pages);
  - quoted-phrase narrowing, which Learn documents;
  - no fallback from a specific ID to a generic one;
  - comma plus two spaces inside modern product names, with products separated by comma plus one space.
- Refuted: the capped window is **not the newest 1000 rows**. It reaches back to 2002 while leaving out rows from 2003 to 2009.
- Refuted: the window's **membership is not stable**. 11 of 25 rows on RTL8139's last page changed in two days.
- Only quoted narrowing is documented. Everything else is undocumented and can change.

### 4.1 Re-observation (26 search pages, 2026-12-10)

| Behaviour | Result | Evidence |
|---|---|---|
| Newest-first order | holds | 0 date-order violations across 23 analysed pages |
| 25 rows per page; `&p` 0-based | holds | p=38 shows "951 - 975 of 1000 (page 39 of 40)"; p=39 is page 40; p=40 returns an empty page |
| 1000 cap | holds | "of 1000" for RTL8139, ALC662 and three label-phrase queries |
| Quoted narrowing | holds | ALC662 "Windows 7" 96, "Windows 8.1 and later drivers" 17, "26H1" 1; RTL8139 "Windows 8.1" 35, "Windows 2000" 18; 27A2 "Windows 10" 2. Learn "WSUS and the Microsoft Update Catalog" (2025-12-01): "To search a specific string, use double quotes." |
| No specific-to-generic fallback | holds | `PCI\VEN_1002&DEV_9440&SUBSYS_00000000` returned no results (54.95 s), while `DEV_9440` returns 316 and `DEV_0402&SUBSYS_043910DE` returns 21 |
| Two-space pattern | holds as a pattern inside names | In 369 raw Products cells: 396 occurrences of comma plus two spaces (inside names such as "Windows 11 Client,  version 26H1 and later,  Servicing Drivers") and 479 of comma plus one space (between products). 2 cells have a newline before the separating comma. |
| Newest-1000 window | **refuted** | section 4.2 |
| Stability | **refuted** for window membership | section 4.3 |

### 4.2 The window is not "the newest 1000 rows"

**RTL8139, top of the window.** Pages p0–p1 cover 2013-03-14 down to 2009-03-08.
- The quoted "Windows 8.1" partition returns 35 rows, all dated 7/22/2009, labelled "Windows 7, Windows 8, Windows 8.1 and later drivers".
- **16 of those 35 rows are missing** from p0–p1. Because the list is sorted, any 2009-07-22 row in the window would have to appear there.

**RTL8139, bottom of the window.** The last page (p39) covers 2006-12-11 down to **2002-03-25**.
- In the quoted "Windows 2000" partition (18 rows), **10 of the 11 rows dated 2003-11-11 to 2004-07-15 are missing** from p37–p39, which together cover 2007-01-25 to 2002-03-25.
- 4 of 5 rows dated 2002-03-25 are also missing. That date is the window's boundary, so those 4 prove nothing.

**Conclusion.** The capped window keeps 2002 rows but leaves out newer rows that still exist, as the narrowed queries show. The cap is therefore some non-recency selection of 1000 rows, displayed newest-first.

### 4.3 Membership drift

| Query, last page (`p=39`) | 2026-12-08 vs 2026-12-10 |
|---|---|
| RTL8139 | 14 rows in common, 11 replaced. New rows include 10/3/2002 and 12/4/2003 entries. |
| ALC662 | 24 rows in common. 18a07e29 (Realtek HD Audio 6.0.1.7465, AMD64, "Windows 10 and later drivers") left the window; its details page still loads and it is not on p38. 41497588 (6.0.1.7503, AMD64) entered. |
| RTL8139 repeated three times on 2026-12-10 | identical set and order |

**Misreport found:** MSL S2 ("ALC662 page 40: 2014-09-29 to 2015-05-04") and synthesis I-2 ("ALC662 page 40 ends in 2014") are wrong. The page spans 2015-05-04 down to 2010-09-06 in both captures.

**Documentation:**
- The Catalog FAQ (© 2026) documents only narrowing by extra terms. It says nothing about ordering, counts, paging or limits.
- Learn (2025-12-01) adds the double-quotes rule.

**Design effect:**
- D22 must partition every capped query, using quoted OS labels or other narrowing terms, whatever the device's age.
- Treat a capped list as an incomplete, unstable sample.
- The weekly canary must store and compare GUID sets of the first and last pages and check sort order, not only counts and first/last dates.
- Mark coverage as partial whenever a partition is still capped.
- To split Products cells: normalise whitespace and newlines first, then split on a comma followed by exactly one space.

---

## 5. V-19

**Claim (unchanged):** "V-19: Meaning of the Catalog labels 'Windows 8.1 and later drivers' vs 'Windows 8.1 Drivers', 'Windows Next Graphics Driver Dynamic update' and '... for testing'."

**Verdict:** unverifiable. **Confidence:** medium.

**Searched and not found.** Learn, the Catalog FAQ, the WSUS docs and the WSUS archive blog posts define none of these product labels.

### 5.1 Closest primary or semi-primary sources

**Microsoft Q&A, AllenLiu-MSFT ("Microsoft External Staff", 2021-01-01).**
- "Servicing Drivers" are "offered to all builds of Windows 10 all the time, excluding upgrade scenarios".
- "Upgrade & Servicing Drivers" are "offered in all Win10 scenarios (i.e., via Orchestrator, DSM, Device Manager, or during DU)".
- This is about different labels and is a staff Q&A answer, not documentation.

**HDC "Publish a driver to Windows Update"** (2025-08-05): a driver delivered only "during Windows Upgrades" is "defined as a Dynamic Driver and is delivered only during OS upgrades".

**Japan Microsoft ConfigMgr/WSUS support team blog** (2016-09-23): "Windows 10 and later drivers" and "Windows 10 and later upgrade & servicing drivers" both hold Windows 10 driver updates, and the hardware maker decides which one is used. It does not cover the labels in this claim.

### 5.2 Observed usage (Catalog, 2026-12-10, first 25 rows of each quoted query; each query is capped at 1000)

**"for testing"** (25 rows, dated 2020-07-21 to 2026-04-05; Logitech, DisplayLink and others):
- Every row carries "Windows 10 S Version 1709 and Later Servicing Drivers for testing" and "... Upgrade & Servicing Drivers for testing".
- Every row *also* carries the normal "Windows 10 Fall Creators Update and Later [Upgrade &] Servicing Drivers".
- So "for testing" is a Windows 10 S test product, co-listed with normal products on ordinary packages.

**"Windows Next Graphics Driver Dynamic update"** (25 rows, 2016-10-20 to 2020-11-19, NVIDIA and Intel display drivers):
- Every row also carries "Windows 7" and "Windows 8.1 Drivers", and most carry "Windows 8".
- The versions are Windows 10-era numbers, for example NVIDIA 27.21.14.5749 and Intel 20.19.15.5063.
- My inference, not verified: these are upgrade-time (Dynamic Update) packages labelled with the OS being upgraded from.

**"Windows 8.1 Drivers"** (25 rows, 2026-09-14 to 2026-12-07): the label is still used on new uploads, together with "Windows 8", and sometimes "Windows 7" and Server 2008 R2/2012/2012 R2 labels.

**"Windows 8.1 and later drivers"** (see V-3): appears on 2009–2015 packages together with "Windows 7" and "Windows 8", and sometimes with "Windows 10 Creators Update and Later Servicing Drivers".

**Design effect:**
- Do not derive OS applicability from label text alone.
- Map both 8.1 labels to legacy81 and apply the D8 checks. "Windows 8.1 Drivers" can sit on a Windows 10-era upgrade package.
- Treat "... Dynamic update" products as upgrade-time publications and do not offer them in place.
- Ignore a "... for testing" product, but do not drop a package that also carries a normal product.
- Confirm OS applicability from the INF decorations at install time.
- Keep label mappings as data, not code.

---

## 6. V-5

**Claim (unchanged):** "V-5: Drivers expired from Windows Update in the 2026 cleanup remain in (or are removed from) the Microsoft Update Catalog."

**Verdict:** unverifiable. **Confidence:** medium.

**Evidence: what the cleanup post says.** "Removal of unwanted drivers from Windows Update" (HDC blog, published 2025-06-19, updated 2026-02-24, v2.0) never mentions the Microsoft Update Catalog or WSUS.
- Expiry is "removing all its audience assignments in Hardware Development Center", and drivers "will be permanently removed from windows update".
- Two readers asked whether the Catalog is affected (2025-06-23) and one asked for a list (2026-07-20). Microsoft has not replied.

**Evidence: HDC wording.**
- "Share a driver with a partner" (Learn, 2026-05-19): revoking a hardware ID "does not remove their existing item from the Windows Update Catalog. It remains published until that partner expires it."
- In "Publish a driver to Windows Update" (2025-08-05), HDC uses "Windows Update Catalog" for one of the "public catalog lists". So expiry *probably* removes the public catalog listing. This is an inference from wording only.
- Limit Public Disclosure shows that WU publication and Catalog listing can differ in both directions.

**Not testable:**
- No list of expired drivers exists, so no expired package could be checked against the Catalog.
- The "Expire a driver from Windows Update" page (Learn, 2025-03-25) gives steps only.
- Gradual rollout (2025-07-18) and Cloud-Initiated Driver Recovery (2026-05-12) say nothing about the Catalog.
- I saw one row leave the capped window (ALC662 18a07e29), but its details page still loads, so it was not deleted.

**Design effect:**
- Treat a Catalog listing and a WU offer as independent signals.
- Catalog presence does not prove a package is still approved. Catalog absence does not prove expiry.
- Re-query at every scan and never install from cached candidates.
- Do not mirror or re-host expired packages.

---

## 7. V-9

**Claim (unchanged):** "V-9: Eligibility criteria of the October 2026 memory-integrity expansion to existing Windows 11 devices, and whether it skips PCs with incompatible drivers or enables memory integrity and later silently turns it off."

**Verdict:** corrected. **Confidence:** medium.

**Corrected claim:**
- Microsoft has published no detailed eligibility criteria. The expansion ships in KB5127936 (2026-10-28 preview, Windows 11 25H2 and 26H2) as a staged rollout on "supported PCs".
- Windows first evaluates readiness: hardware capabilities, compatibility and performance. It leaves alone devices that users or admins have disabled, and devices under enterprise policy. It enables only after rollout assignment, eligibility and compatibility checks, and a restart.
- The only published hardware floor is on the OEM page, which still says auto-enablement covers clean installs only, so that page is outdated.
- Both mechanisms in the claim are documented:
  - compatibility checks gate enablement, so incompatible PCs are skipped;
  - if a boot-critical driver proves incompatible, auto-enabled memory integrity is silently turned off. The boot-crash safeguard is active while BootId < EnabledBootId + 3.
- Other incompatible drivers are blocked from loading, and the user sees a notification.

### 7.1 Sources

**Eligibility and rollout:**
- Windows IT Pro blog "Expanding memory integrity protection across Windows devices" (published 2026-08-31, v1.0, Peter_Waxman):
  - "Windows automatically evaluates readiness before enabling memory integrity."
  - "Readiness signals include hardware capabilities, compatibility, and performance considerations."
  - "devices where memory integrity has already been disabled won't be automatically changed by this rollout."
  - "If not already enabled, these updates will also enable VBS".
  - Author reply (2026-09-16): enabled "after it receives the applicable Windows update and is staged rollout assignment, passes the required eligibility and compatibility checks, and restarts"; "Enterprise policy takes precedence over the automatic enablement."
- Learn "Enable memory integrity" (2026-11-17):
  - "Microsoft is also expanding enablement to eligible existing Windows 11 devices."
  - "Actual protection depends on device eligibility, driver compatibility, policy, rollout assignment, and restart."
- KB5127936 (2026-10-28):
  - "This update expands memory integrity protection across eligible devices."
  - "Supported PCs may now have memory integrity (HVCI) enabled during updates".

**Outdated floor.** Learn "Memory integrity enablement" (OEM, 2026-06-12):
- hardware floor: Intel 8th generation or later (22H2+), AMD Zen 2+, Qualcomm 8180+; 8 GB RAM on x64; 64 GB SSD; compatible drivers; virtualization enabled;
- "Auto-enablement pertains only to clean installs, not upgrades of existing devices." This statement is outdated.

**Silent turn-off.**
- HLK "Driver Compatibility with HVCI" (2023-04-03): "if an incompatibility exists for a boot-critical driver, memory integrity protection will be silently turned off if it had been auto-enabled."
- Earlier reports attributed this sentence to Support pages; that was wrong.
- The OEM page documents the WasEnabledBy/EnabledBootId safeguard: memory integrity is turned off automatically "if the system crashes during boot", but "only ... while BootId is less than EnabledBootId + 3".

**Blocked drivers.**
- Support "A driver can't load on this device": memory integrity is "preventing a driver from loading", and a notification names the driver.
- Support "Why do incompatible drivers prevent using memory integrity": "Turning on the Memory integrity setting would block these incompatible drivers from loading."

**Known issue in the same update.** KB5127936 lists devices with PxHlpa64.sys version 3.1.16 or earlier.
- "When virtualization-based security (VBS) is enabled, Windows cannot load the affected driver during startup". Devices "might restart repeatedly, stop responding at the Windows logo".
- It is resolved in the December 2026 security update KB5135566, and devices can be recovered with KB5143112.
- The KB does not say whether the rollout itself enabled VBS on those devices.

**Design effect:**
- Read the memory-integrity state at every scan, through Win32_DeviceGuard and the HVCI registry state. Assume it can change between scans because of the rollout or a silent turn-off.
- Before installing, check for known memory-integrity-incompatible drivers, such as PxHlpa64.sys ≤3.1.16, and warn.
- Never toggle memory integrity.
- Revisit D28 ("most old PCs are below the auto-enable floor"), which rests on the outdated OEM page.

---

## 8. New findings (verified, not covered by the claims)

1. **The cap is not "newest 1000", and its membership drifts.** Evidence in sections 4.2 and 4.3. D22 and the canary need to change.
2. **Misreported date range.** MSL S2 and synthesis I-2 misreport ALC662 page 40. It spans 2015-05-04 to 2010-09-06.
3. **List dates run one day early.** The list's "Last Updated" date is one day earlier than the details page's "Last Modified"/"Version Date" and the date embedded in the title. This held for 39 of 39 rows with an embedded date; for example, 41497588 shows 5/4/2015 in the list and 5/5/2015 on its details page. Use details-page dates, or allow ±1 day, when comparing with INF DriverVer.
4. **Products-cell format.** Products are separated by comma plus one space. Modern product names contain comma plus two spaces. 2 of 369 cells have a newline before the separating comma.
5. **"for testing" labels.** These are Windows 10 S test products, co-listed with normal products on current packages.
6. **Dynamic update labels.** "Windows Next Graphics Driver Dynamic update" packages (2016–2020) also carry Windows 7, Windows 8 and "Windows 8.1 Drivers" labels, yet have Windows 10-era version numbers.
7. **"Windows 8.1 Drivers" is still in use.** Packages dated as late as 2026-12-07 carry it.
8. **Blocklist file name confirmed.** KB5049981 confirms the in-OS file name "Windows Kernel Vulnerable Driver Blocklist file (DriverSiPolicy.p7b)".
9. **Blocklist ID history.** On this machine, the event 3099 PolicyIdBuffer went 10.0.27805.0, then 10.0.29520.0 (2026-04-19), then 10.0.29545.0 (2026-11-16). PolicyHash changed with each step. The event has no version field.
10. **Blocklist update cadence.** Learn (2026-10-08) says the in-OS blocklist is updated quarterly and also serviced through the monthly updates, and that the downloadable list usually contains more entries than the in-OS one.
11. **Outdated OEM page.** It still says memory-integrity auto-enablement covers clean installs only. Synthesis D28 relies on this.
12. **PxHlpa64.sys boot failures.** KB5127936 lists boot failures with PxHlpa64.sys ≤3.1.16 when VBS is enabled. It is fixed for further devices in KB5135566 (December 2026), with recovery through KB5143112.
13. **Lifecycle (updated 2026-09-29):**
    - Windows 11 24H2 Home/Pro ended 2026-10-13 PT.
    - 25H2 ends 2027-10-12.
    - 26H2 runs 2026-09-29 to 2028-10-09.
    - 26H1 runs 2026-02-10 to 2028-03-14.
    - Synthesis D44's host-OS scope (22H2, 24H2, 25H2) is outdated.
14. **Consumer ESU end date.** Consumer Windows 10 ESU runs through 2027-10-12 and is security-only. This confirms the date in synthesis D33.
15. **Modem drivers removed.** KB5074109 (2026-01-13, Windows 11 24H2 and 25H2) removed the in-box modem drivers agrsm64.sys, agrsm.sys, smserl64.sys and smserial.sys: "Modem hardware dependent on these specific drivers will no longer work in Windows."
16. **Unsupported Windows 11 gets no update entitlement.** Windows 11 on ineligible hardware "won't be entitled to receive updates" (Support, updated 2024-12-12).

## 9. Still unverified (do not report as verified)

- **CVE-2025-24990 / ltmdm64.sys removal.** The NVD and MSRC pages returned no content to the fetch tool, and KB5074109 does not mention ltmdm64.sys.
- **POPCNT/SSE4.2 requirement for 24H2.** I found it only in secondary sources (Tom's Hardware and others). The Learn processor-requirements page (2026-10-27) contains no instruction-set statement, and the Windows 11 minimum-hardware PDF (2021) could not be parsed.
- **DX12/WDDM 2.0 capability** of HD 3000, Radeon HD 4800 and GeForce 8600/8800 GT: not checked against primary sources. The AMD package bundles WDDM 1.1, 1.3 and 2.0 adapters.
- **Downloadable blocklist XML** PolicyInfo ID and VersionEx, as of 2026: only inside a ZIP, which I did not download.
- **Whether any of the six legacy packages were expired** in the 2026 cleanup: no list exists.
