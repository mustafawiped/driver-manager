# verify_1: adversarial fact-check of V-22, V-21, V-28, V-2, V-18, V-16

Date of checks: 2026-12-10 (second pass). Role: try to refute or correct each claim; accept only what a primary source opened in this pass settles. This log supersedes the earlier same-day pass. Its evidence stays in `verify_1_work\`; everything decisive below was re-opened in this pass and saved in `verify_1_work\r2\`.

## 0. Method and rule compliance

- **Pages read:** HTML, JSON and JavaScript-as-text only. Learn and Support pages were saved with curl and searched with a text extractor (`%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\verify_1_scripts\ctx.py`, `kbscan2.py`), run with `py -3 -I` from a separate scripts folder.
- **HEAD requests only (no body):**
  - NVIDIA host roots and NVIDIA release-note PDFs on the legacy `/Windows/342.00/` and `/Windows/391.35/` paths.
  - Three Microsoft CRL URLs. Two came from the CRL distribution points of certificates already on this PC; one is listed on Microsoft's PKI repository page.
  - No request was sent to any `.exe` URL. No CRL, catalog, CAB, archive, installer or driver package was downloaded.
- **Privacy:** no hardware ID, serial number or user detail of this PC was sent anywhere.
  - NVIDIA lookups used the public device IDs `1080` (GTX 580) and `05E3` (GTX 285).
  - The one Catalog search used the public ID `PCI\VEN_10EC&DEV_8139`.
- **Local read-only checks (no network):**
  - the CodeIntegrity/Operational channel configuration (`wevtutil gl`);
  - event counts and EventData field names (`Get-WinEvent`, unelevated);
  - CRL distribution points of the legacy Microsoft CA certificates in the local stores and of the signer of one in-box legacy catalog (`Get-AuthenticodeSignature`).
  - Names of local binaries are redacted.
- **Wayback Machine:** used only to read Microsoft's own earlier text of the driver block rules page (captures listed in section 4).

## 1. Verdict table

| Claim | Verdict | Confidence | Reason in one line |
| --- | --- | --- | --- |
| V-22 WUA scan duration and network cost, cold and warm, optional drivers included | unverifiable | high | No Microsoft source gives scan times or bytes. Learn documents only the mechanics: synchronous `Search` versus async `BeginSearch` with `RequestAbort`, full versus delta and online versus offline scans, `BrowseOnly`/`IsAssigned`. |
| V-21 The Catalog's terms and throttling tolerate 1-2 concurrent requests with 2-3 s pacing | unverifiable | high | No Catalog page or Microsoft document states any rate, concurrency or automation rule. The FAQ's "Terms of Use" link lands on the copyright page. The general Terms of Use (2022-02-07) forbid only "overburden"-ing servers. A search response carries no rate-limit headers. |
| V-28 NVIDIA legacy `http://` paths are served over HTTPS on the same host with the same bytes | corrected | high | Both download hosts answer HTTP with a 301 to the identical `https://` URL, and NVIDIA's own page rewrites `http:` to `https:`. HTTP serves no bytes, so the planned HTTP-versus-HTTPS size and ETag comparison cannot be made. The `.exe` objects were not requested. |
| V-2 Expired roots pinned, timestamp-time chains: acceptance and definite revocation results online | unverifiable | high | This is a lab outcome. Learn: `pTime` "does not affect trust list, revocation, or root store checking", and the CRL "must be valid at the current time". New header evidence: the root's CRL was republished 2026-02-18, but the PCA's CRL was last published 2020-06-01. Its validity window decides the result. |
| V-18 Blocklist cadence: Microsoft quarterly plus monthly; Check Point observed once or twice a year | corrected | high | Microsoft's own page said "typically 1-2 times per year" until a May 2026 revision introduced "quarterly". Check Point's sentence echoes that older text and is not a described observation. Microsoft's KB notes show announced in-OS changes quarterly in 2024, then 2025-01, 2025-04 (Windows 10 only) and 2026-04 only. |
| V-16 Events 3087/3111/3074 and 3076/3077 are logged, naming the driver file, on legacy-driver blocks | corrected | medium | Microsoft documents that only 3076/3077 name the driver. 3087 is "generally" the memory-integrity event, with no fields documented, and it is absent from the App Control event list. 3074 is a page-hash failure, not a compatibility block. Real-block logging stays a lab item. The log is readable unelevated on build 26300. |

## 2. Per-claim details

### V-22: WUA scan duration and network cost, cold and warm, with optional drivers included

**Verdict: unverifiable** (high confidence that no primary source gives the figures).

**Searched for, not found:** Microsoft figures for scan time or bytes. Searched:
- Learn `IUpdateSearcher` pages;
- "How Windows Update works";
- the WSUS and Configuration Manager bandwidth results;
- the Search remarks.

The only traffic figures that turned up are WSUS/Configuration Manager estimates from 2012-era archived blogs. They do not describe an online Windows Update driver scan and are not used.

**Verified mechanics:**
- `IUpdateSearcher::Search` (ms.date 2018-12-05, updated 2024-02-22): "Performs a synchronous search for updates."
  - `IsAssigned=1`: "At most, one assigned Windows-based driver update is returned for each local device".
  - `BrowseOnly=1`: "finds updates that are considered optional". No per-device limit is stated for BrowseOnly.
- `BeginSearch`: "Begins execution of an asynchronous search for updates".
- `ISearchJob::RequestAbort`: "Makes a request to cancel the asynchronous search".
- `IUpdateSearcher::Online`: "whether the UpdateSearcher goes online to search for updates".
- All four pages: updated 2024-02-22.
- "How Windows Update works" (ms.date 2026-03-28, updated 2026-03-30):
  - "Full scan: Scan with empty datastore" (cold).
  - "Delta scan: Scan with updates from previous scan already cached in datastore" (warm).
  - "Offline scan ... Only useful if online scan has been performed before".
  - "Driver sync ... This sync is optional and runs after the software sync".
  - The Update Orchestrator scans "at random intervals" so that "the Windows Update server isn't overloaded".

**Design effect (D37):**
- WUA stays off the critical path, with a measured budget rather than the unexplained 5-minute timeout of ARCHITECTURE 17.
- Use `BeginSearch` plus `RequestAbort`, so cancellation and budgets work, instead of a blocking `Search` thread that can only be abandoned.
- In `--bench`, record full (empty datastore) and delta scans separately.
- Measure `IsAssigned=1` and `BrowseOnly=1` separately, because the one-per-device limit applies only to IsAssigned.
- An `Online=false` datastore search could show warm results early. Whether it returns drivers is untested, so it is a lab item.
- Never schedule app-initiated scans at fixed wall-clock times: Microsoft randomizes scan times on purpose.

### V-21: The Catalog's terms of use and throttling tolerate 1-2 concurrent requests with 2-3 s pacing from one client

**Verdict: unverifiable** (high confidence). Nothing primary states a tolerance. Nothing primary forbids low-rate automated reading either.

**Evidence (all fetched 2026-12-10):**
- **Catalog FAQ** (`https://www.catalog.update.microsoft.com/Faq.aspx`):
  - "Your use of the Microsoft Update Catalog is subject to the Terms of Use." The in-text link and the footer "terms of use" link are both `https://go.microsoft.com/fwlink/?linkid=9482`. It returns 302 to `https://www.microsoft.com/en-us/legal/intellectualproperty/copyright/default.aspx`, the copyright page, which has no usage limits.
  - The FAQ also says the Catalog "provides updates, including drivers, that are for distribution across a corporate network. For non-corporate scenarios, we recommend you use automatic updating or the Microsoft Update website."
  - The FAQ, `Support.aspx` and the home page say nothing about automation, limits or concurrency. `robots.txt` returns 404.
- **Microsoft Terms of Use** (`https://www.microsoft.com/en-us/legal/terms-of-use`, "Last Updated: February 7, 2022"):
  - "You may not use the Services in any manner that could damage, disable, overburden, or impair any Microsoft server".
  - The only scraping ban covers "the AI services".
- **One live search** (`Search.aspx?q=PCI%5CVEN_10EC%26DEV_8139`): HTTP 200 in 1.3 s, 130,273 bytes, "1 - 25 of 1000".
  - No `Retry-After` or rate-limit headers were returned.
  - One request; this is not evidence about limits.
- **Microsoft's only documented Catalog automation** is "WSUS and the Catalog Site" (ms.date 2025-07-01, updated 2025-12-01). There, search happens "in a browser" and an admin script imports copied UpdateIDs. No search API and no pacing guidance exist.
- **Search** (`site:microsoft.com`, for Catalog throttling, rate limit, "too many requests", 8DDD0010): only community Q&A threads. No official statement.
- **Incident evidence** [partially_verified, mirror]: MC1444442 (published 2026-08-03), "Catalog search functionality might be unavailable or return incomplete results". Resolution efforts were "completed during the weekend of August 1, 2026". Read on the mc.merill.net mirror; the original Message Center needs a tenant sign-in.

**Design effect (D22, D37):**
- 1-2 concurrent requests with 2-3 s pacing is a self-imposed politeness rule, not a documented allowance.
- Default concurrency to 1 (opt-in 2). Honour `Retry-After` if it ever appears. Back off on 408, 429, 5xx and 8DDD0010. Cache parsed results.
- Treat empty or short result pages during incidents as Unknown, not "no driver".
- Keep `T_scan` (which assumes concurrency 2) provisional until a lab soak test.
- Record the FAQ's corporate-network positioning as a residual risk.

### V-28: NVIDIA legacy download paths returned as http:// are served over HTTPS on the same host with the same bytes

**Verdict: corrected** (high confidence in the corrected statement).

**Evidence (2026-12-10):**
1. **The lookup still returns `http://`.**
   - `gfwsl.geforce.com` `DriverManualLookup`, `deviceID=1080&osID=57&dch=0`: 391.35, 391.24 and 391.01, each with a `DownloadURL` of the form `http://us.download.nvidia.com/Windows/<ver>/<ver>-desktop-win10-64bit-international-whql.exe`.
   - `deviceID=05E3`: 342.01 with an `https://` URL, and 342.00 with an `http://` URL.
   - `DetailsURL` and the release-note links are also `http://`.
   - `DownloadURLFileSize` is rounded ("467.03 MB").
   - The response is served as `text/html` JSON.
2. **NVIDIA's own site rewrites the scheme.**
   - `https://www.nvidia.com/services/com.nvidia.services/AEMDriversContent/getDownloadDetails?{"ddID":"132845"}` returns `"DownloadURL": "http://us.download.nvidia.com/Windows/391.35/..."`.
   - The details page script (`clientlib-driverflownvdetails.min.0f4e5775...js`) sets the Download button with `DownloadURL.replace("http:","https:")`. Same host and path; only the scheme changes.
3. **Both download hosts force HTTPS** (HEAD requests):
   - `http://us.download.nvidia.com/`: 301, `Location: https://us.download.nvidia.com/` (AkamaiGHost).
   - `http://us.download.nvidia.com/Windows/391.35/391.35-win10-win8-win7-desktop-release-notes.pdf`: 301 to the identical `https://` URL. Over HTTPS: 200, `Content-Length` 2533300, `Last-Modified` 2018-03-26 (AkamaiNetStorage).
   - The same pattern holds for `/Windows/342.00/342.00-win10-win8-win7-winvista-desktop-release-notes.pdf` (HTTPS 200, 547861 bytes).
   - The same pattern holds on `international.download.nvidia.com` (301 to HTTPS; 200, same length and Last-Modified).
   - The two hosts' ETags share the part before the colon and differ after it, so ETags cannot be compared across hosts.
4. **The details link is different.** `http://www.nvidia.com/Download/driverResults.aspx/132845/en-us` returns a 301 to an `http://` URL (with a trailing slash), and only that one redirects to `https://www.nvidia.com/en-us/drivers/details/132845/`. Following an `http://` DetailsURL therefore makes two plaintext hops.
5. **Not checked:** the `.exe` objects. Per the rules, no request went to an `.exe` URL. NVIDIA publishes no hash and no exact size.

**Corrected claim:** the same text as `corrected_claim` in the structured result.

**Design effect (D36, 11.2 steps 1-3):**
- Rewrite-to-HTTPS is what NVIDIA's own site does, so the D36 rule is sound for NVIDIA.
- Rewrite before connecting. Never follow an `http://` hop, because `www.nvidia.com` keeps one plaintext hop.
- Drop the HTTP-versus-HTTPS size and ETag comparison. Require HTTPS 200/206 on an allow-listed host at every hop, then Authenticode with the NVIDIA signer pin.
- Treat `DownloadURLFileSize` as "size not published" (step 2 skipped). Never compare ETags across hosts.
- Keep preferring the Catalog's WHQL INF equivalents for legacy GPUs (D36).

### V-2: With expired Microsoft roots pinned and chains evaluated at timestamp time, the app's checks accept those catalogs and return definite revocation results online

**Verdict: unverifiable** (high confidence that no primary source settles the outcome). It stays the first Phase 4 lab gate.

**Documented constraints on the mechanism (all re-opened 2026-12-10):**
- **`CertGetCertificateChain`** (ms.date 2024-07-19, updated 2024-08-14):
  - `pTime`: "Note that the time does not affect trust list, revocation, or root store checking."
  - "Trust in a particular certificate being a trusted root is based on the current state of the root store".
  - "For revocation, a certificate revocation list (CRL), itself, must be valid at the current time." `pTime` "is used to determine whether a certificate listed in a CRL has been revoked".
  - So timestamp-time evaluation fixes time validity and the "revoked as of" comparison. It does not make revocation information available. Definite results need CRLs that are valid now for the leaf-to-PCA and PCA-to-root links. The root is excluded by `..._CHAIN_EXCLUDE_ROOT`.
- **`CERT_REVOCATION_PARA`** (updated 2024-02-22): with `pftTimeToUse` the handler must "if possible" use that time; otherwise status "can be determined independent of time or relative to current time".
- **`CERT_TRUST_STATUS`** (updated 2024-02-22): `CERT_TRUST_REVOCATION_STATUS_UNKNOWN` 0x00000040; `CERT_TRUST_IS_OFFLINE_REVOCATION` 0x01000000, "either offline or stale".
- **`WINTRUST_DATA`** (updated 2024-11-20):
  - `WTD_LIFETIME_SIGNING_FLAG`: "If this flag is not set, all time stamped signatures are considered valid forever".
  - `WTD_USE_DEFAULT_OSVER_CHECK`: OS-version checking "only used for verifying catalog-signed files".
  - `WTD_CACHE_ONLY_URL_RETRIEVAL`: "Use only the local cache for revocation checks".
- **`WinVerifyTrust`** (updated 2025-08-15): `DRIVER_ACTION_VERIFY` will "Verify the authenticity of a Windows Hardware Quality Labs (WHQL) signed driver".
- **`SetupVerifyInfFileW`** (updated 2024-11-20): "verifies the digital signature of the specified INF file by using its corresponding catalog".
- **KB 293781** (ms.date 2026-02-12, updated 2026-02-18):
  - Lists Microsoft Root Authority (12/31/2020) and Microsoft Root Certificate Authority (5/9/2021) as necessary and trusted.
  - "As long as expired certificates aren't revoked, they can be used to validate anything that was signed before their expiration."
- **Lifecycle announcement** "SHA-1 signed content retired" (ms.date 2021-04-28): "On May 9, 2021, Microsoft will allow the SHA-1 Trusted Root Certification Authority to expire". Its expiry "will impact SHA-1 certificates chained to" that root.
- **SHA-1 policy is inconsistent across Microsoft documents** (see N-6):
  - "Time Stamping Authenticode Signatures" (ms.date 2026-07-16): SHA-1 "distrusted by modern Windows versions for code signing", and "existing SHA-1 timestamps dated before 2016 may still be honored for specific scenarios".
  - The page it points to (the archived "Windows Enforcement of SHA1 Certificates", updated 2024-01-17) lists Code Signing Certificates as "Unaffected" and describes no 2016 rule.
  - Code Integrity VerificationError 20: "SHA1 cert hash's timestamp is missing or after valid cutoff as defined by Weak Crypto Policy" (event tags page, updated 2025-02-24).

**New evidence on CRL availability** (HEAD only, 2026-12-10). The URLs come from the CRL distribution points of certificates on this PC:
- **Root's CRL, covering the PCA:** `http://crl.microsoft.com/pki/crl/products/microsoftrootcert.crl` returns 200, `application/pkix-crl`, 767 bytes, `Last-Modified: Wed, 18 Feb 2026`. Microsoft still republishes it.
- **PCA's CRL, covering the leaf "Microsoft Windows Hardware Compatibility Publisher":** `http://www.microsoft.com/pki/CRL/products/Microsoft%20Windows%20Hardware%20Compatibility%20PCA(1).crl` returns 200, 528 bytes, `Last-Modified: Mon, 01 Jun 2020`. That is four days before the PCA expired (2020-06-05), and it has not been republished since.
  - Its nextUpdate was not read, because the CRL was not downloaded.
  - If it is past, the leaf's status becomes unknown or offline under the documented rule.
  - The earlier XC-12 result (all elements OK online on 2026-12-08, .NET `X509Chain`) suggests a long-lived final CRL. That is unverified.
- **Microsoft PKI repository:** lists Microsoft Root Certificate Authority 2010 and 2011 and newer CAs only. The 2001 root, Microsoft Root Authority and the Windows Hardware Compatibility PCA are not listed. For comparison, the 2010 root's CRL `MicRooCerAut_2010-06-23.crl` shows Last-Modified 2026-11-18.

**Design effect (D32):**
- Write into 11.2 that `pTime` controls time validity and the revoked-as-of comparison only. Roots come from today's store, and CRLs must be valid now.
- In the lab, log `dwErrorStatus` and `dwInfoStatus` per element, plus each CRL's URL, thisUpdate and nextUpdate. Start with the PCA's 2020 CRL.
- Add a release-time canary that fails the build when any pinned legacy chain's CRL is no longer currently valid. Otherwise every Windows 7/8-era WHQL catalog flips to REVOCATION_STATUS_UNKNOWN or OFFLINE and is rejected under fail-closed rules.
- If that happens, D32 needs the narrow exception that microsoft_legacy 10.6 proposed, applied only to pinned expired Microsoft WHQL chains: WHQL EKU, plus `SetupVerifyInfFileW`, plus `DRIVER_ACTION_VERIFY`. Never a general relaxation.
- Never set `WTD_LIFETIME_SIGNING_FLAG`.
- Add to the lab matrix: SHA-1 distrust (VerificationError 20), and `WTD_USE_DEFAULT_OSVER_CHECK` on Windows 7-only OSAttr catalogs.

### V-18: In-OS blocklist cadence: Microsoft says quarterly plus monthly servicing; Check Point (2025-02-24) observed changes once or twice a year

**Verdict: corrected** (high confidence).

**What each source says (opened 2026-12-10):**
- **Microsoft Learn, current** (ms.date 2026-05-01, updated 2026-10-08):
  - "The blocklist is updated quarterly. In addition, blocklist updates are delivered through the monthly Windows updates as part of the standard servicing process".
  - The published list "usually contains a more complete set of known vulnerable drivers than the version in the OS and delivered by Windows Update".
- **Microsoft Learn, earlier text** (Wayback captures of Microsoft's own page):
  - 2022-10-16 (ms.date 10/07/2022): "The blocklist is updated with each new major release of Windows. We plan to update the current blocklist for non-Windows 11 customers in an upcoming servicing release and will occasionally publish future updates through regular Windows servicing."
  - 2023-06-27 (ms.date 06/06/2023), 2024-06-09 (ms.date 01/24/2024) and 2024-11-02 (ms.date 09/11/2024): "updated with each new major release of Windows, typically 1-2 times per year, including most recently with the Windows 11 2022 update released in September 2022."
  - 2025-06-06 (ms.date 2024-09-11), 2025-09-01, 2025-12-04, 2026-02-27 and 2026-05-01 12:10 UTC (ms.date 2025-08-10): "updated with each new major release of Windows, typically 1-2 times per year."
  - 2026-05-30 (ms.date 2026-05-01, updated_at 2026-05-04): the "updated quarterly" text first appears.
- **Check Point Research, "Silent Killers"** (datePublished 2025-02-24): "We recommend manually applying the latest version of the Microsoft Vulnerable Driver Blocklist, as it is usually auto-updated only once or twice a year."
  - It is one unsourced sentence in the mitigation section, not a described measurement.
  - It matches Microsoft's own wording at that time (the 2024-11-02 and 2025-06-06 captures).
  - The same report says the blocklist update for its driver was "available since December 17, 2024".
- **KB5020779** (ms.date 08/03/2024, updated 2026-10-29): the October 2022 preview "addresses an issue that only updates the blocklist for full Windows OS releases".

**Microsoft's own record of announced in-OS changes.** These are KB release-note entries naming DriverSiPolicy.p7b or "Vulnerable driver blocklist".
- **Coverage:** 69 Windows 11 24H2/25H2/26H2 pages (June 2024 to 2026-12-08) and 68 Windows 10 21H2/22H2 pages (January 2024 to 2026-12-08), plus four re-fetches of pages that had been blocked.
- **Re-scan:** in this pass, with a broader pattern (`block ?list|BYOVD|DriverSiPolicy|vulnerable driver|driver block rules`).
- **Spot-checked live in this pass:** KB5034203, KB5055612, KB5082200, KB5083769, KB5132057, KB5132061, KB5135566, KB5134642 and KB5136493.

| Month | Windows 10 22H2 | Windows 11 24H2/25H2 |
| --- | --- | --- |
| 2024-01 | KB5034203 (preview, 01-23): "This update includes quarterly changes to the Windows Kernel Vulnerable Driver Blocklist file, DriverSiPolicy.p7b" | n/a (24H2 not released) |
| 2024-04 | KB5036979 (preview, 04-23) | n/a |
| 2024-07 | KB5040525 (preview, 07-23) | KB5040529 (preview, 07-30) |
| 2024-10/11 | KB5046613 (11-12) | KB5044384 (preview, 10-24) |
| 2025-01 | KB5049981 (01-14), KB5050081 (preview, 01-28) | KB5050009 (01-14), KB5050094 (preview, 01-28) |
| 2025-04 | KB5055612 (preview, 04-22): "[OS Security] Updates to the Windows Kernel Vulnerable Driver Blocklist (DriverSiPolicy.p7b)" | none |
| 2025-05 to 2026-03 | none | none |
| 2026-04 | KB5082200 (04-14): "[Vulnerable driver blocklist] ... adds known vulnerable kernel drivers" | KB5083769 (04-14); the change log says "May 1, 2026 Improvement added: [Vulnerable driver blocklist]" |
| 2026-05 to 2026-12-08 | none (latest KB5134642, KB5136493) | none (latest KB5135566, 2026-12-08) |

- **Downloadable list:** Download Center id=108667 shows "Version: 10.0.29545.0", "Date Published: 5/14/2026", "May 2026 Update". There has been no newer upload for about 7 months.
- **Caveats:**
  - KB notes can be edited after release (KB5083769 gained its entry on 2026-05-01).
  - Microsoft says updates also flow through monthly servicing, so missing notes do not prove the list did not change.
  - Hash tracking of `driversipolicy.p7b` (the V-18 "how") stays the ground truth.

**Corrected claim:** the same text as `corrected_claim` in the structured result.

**Design effect (D27, D39):**
- Assume no cadence. Ship our own snapshot (D27).
- Base D39's blocklist freshness warning on "a newer upstream version exists" (Download Center version and date), not on absolute age. A 120-day threshold would fire even on a fresh build today, because upstream itself has been unchanged since 2026-05-14.
- Optionally parse KB notes for DriverSiPolicy entries as a cheap second signal.
- Keep the 6-12-month hash tracking.
- Prepare user messaging for blocklist-induced breakage: the April 2026 notes warn that backup apps may fail with VSS errors.

### V-16: CodeIntegrity events 3087, 3111 and 3074 (memory integrity) and 3076/3077 (policy) are actually logged, naming the driver file, when a legacy driver is blocked

**Verdict: corrected** (medium confidence; real-block behaviour still needs the lab).

**Evidence (opened 2026-12-10):**
- **Support, "The Windows driver policy"** (ms.date 08/04/2026, updated 2026-09-28):
  - "Event ID 3076 — A driver was audited"; "Event ID 3077 — A driver was blocked from loading because it violated the enforcement policy"; "look for the Policy ID field".
  - Policy GUIDs: audit `{784C4414-79F4-4C32-A6A5-F0FB42A51D0D}`, enforce `{8F9CB695-5D48-48D6-A329-7202B44607E3}`.
  - "The event details will include the name of the driver that was audited or blocked and the name of the process that tried to load the driver".
  - Its PowerShell reads EventData `File Name`, `ProductName` and `Process Name`.
- **Learn, "Understanding App Control event IDs"** (ms.date 2026-11-12, updated 2026-11-17):
  - 3076: "the main App Control block event for audit mode policies".
  - 3077: "the main App Control block event for enforced policies".
  - 3111: "The file under validation didn't meet the hypervisor-protected code integrity (HVCI) policy."
  - 3074: "Page hash failure while hypervisor-protected code integrity was enabled."
  - The string "3087" does not occur on the page.
  - 3004 appears twice with different meanings: "kernel driver tried to load with an invalid signature" and "couldn't verify the file as the page hash couldn't be found".
  - 3089 signature events "are correlated with 3004, 3033, 3034, 3076 and 3077 events" via the Correlation ActivityID.
- **Learn, "Memory integrity and VBS enablement"** (OEM; ms.date 2023-03-17, updated 2026-06-12): "Generally, memory integrity compatibility events have EventID=3087". No fields are documented.
- **Learn, "Code Integrity Event Log Messages"** (ms.date 2024-05-21, updated 2025-03-25): message templates with "<file name>" for hash-not-found and unsigned-driver events. No IDs, and no HVCI events.
- **Support, "A driver can't load on this device"** (ms.date 07/28/2026, updated 2026-11-26):
  - Memory Integrity "is preventing a driver from loading".
  - "The driver name and company name that appear in the notification are the only reliable pieces of information". That is a toast, not an event field.
- **Searched for, not found:** any Microsoft page giving the 3087 or 3111 message or fields. A Microsoft Q&A answer is community content and was not used.
- **Local, verified on one machine (Windows build 26300, unelevated shell):**
  - `wevtutil gl` shows `channelAccess ... (A;;0x1;;;IU) ... (A;;0x1;;;S-1-5-32-573)`: Interactive Users and Event Log Readers can read.
  - `maxSize: 1052672` with `retention: false` means a circular log of about 1 MiB. 1,222 events reached back to 2025-11-27.
  - Only 3004 (x24) and 3033 (x120) of the relevant IDs were present.
  - Their EventData fields are `FileNameLength, FileNameBuffer, ..., ProcessNameBuffer`. These names differ from the `File Name` that Microsoft's 3076/3077 script reads.

**Corrected claim:** the same text as `corrected_claim` in the structured result.

**Design effect (D42):**
- Attribute 3076/3077 by Policy ID and EventData `File Name` (documented).
- Parse field names per event ID: 3004/3033 use `FileNameBuffer`.
- Treat 3087/3111 as candidate memory-integrity evidence whose fields must be learned in the lab. Correlate them by time window, device problem code and the 3089 ActivityID, not by file name alone.
- Label 3074 "page-hash failure".
- Read the log right after install and after restart, and copy the evidence into history: at about 1 MiB the log can roll over.
- Unelevated reading works on 26300. Confirm it on 22H2, 24H2 and 25H2.

## 3. New findings (verified in this pass unless marked)

- **N-1 [verified, Microsoft's own archived pages]** The C-2 "contradiction" is a wording change.
  - Microsoft's block rules page said the blocklist "is updated with each new major release of Windows, typically 1-2 times per year" from at least 2023-06 until the 2026-05-01 capture.
  - "The blocklist is updated quarterly" first appears in the revision with ms.date 2026-05-01 and updated_at 2026-05-04 (capture of 2026-05-30).
  - In 2024 the KB notes already spoke of "quarterly changes" while the Learn page said 1-2 times per year.
- **N-2 [verified]** Announced in-OS blocklist changes: quarterly in 2024, then 2025-01, 2025-04 (Windows 10 only) and 2026-04. Nothing has been announced since, through 2026-12-08. The downloadable list has been 10.0.29545.0 since 2026-05-14.
- **N-3 [verified]** The April 2026 additions (KB5082200, KB5083769) warn: "Backup applications that rely on blocked drivers might experience failures when attempting to mount or manage disk images" (VSS errors). KB notes are edited after release.
- **N-4 [verified headers; validity window unknown]** Legacy WHQL chain CRLs:
  - `microsoftrootcert.crl` (2001 root): Last-Modified 2026-02-18.
  - `Microsoft Windows Hardware Compatibility PCA(1).crl`: Last-Modified 2020-06-01.
  - Microsoft's PKI repository does not list either legacy CA.
- **N-5 [verified]** `CertGetCertificateChain` `pTime` does not affect revocation or root-store checking, and the CRL must be valid now. `CERT_REVOCATION_PARA` falls back to "independent of time or relative to current time".
- **N-6 [contradicted]** SHA-1 code-signing trust.
  - "Time Stamping Authenticode Signatures" (2026-07-16): SHA-1 is "distrusted by modern Windows versions for code signing", and pre-2016 SHA-1 timestamps "may still be honored for specific scenarios; see Windows Enforcement of SHA1 Certificates".
  - That archived page (updated 2024-01-17) says Code Signing Certificates are "Unaffected" and has no 2016 rule.
  - Code Integrity has a SHA-1 timestamp cutoff (VerificationError 20) whose date is undocumented.
- **N-7 [verified]** The Microsoft SHA-1 Trusted Root CA expired 2021-05-09 (Lifecycle, ms.date 2021-04-28). Its expiry "will impact SHA-1 certificates chained to" it.
- **N-8 [verified]** NVIDIA hosts:
  - `us.download.nvidia.com` and `international.download.nvidia.com` force HTTPS with a 301 on the same path.
  - `www.nvidia.com` DetailsURLs go http, then http, then https (two plaintext hops).
  - NVIDIA's own details page rewrites `http:` to `https:`.
  - Sizes are rounded and there are no hashes.
- **N-9 [verified]** Catalog terms:
  - The "Terms of Use" link is fwlink 9482, which goes to the copyright page.
  - The FAQ recommends Windows Update for non-corporate use.
  - The Microsoft Terms of Use (2022-02-07) forbid overburdening servers.
  - There are no rate-limit headers, and robots.txt returns 404.
- **N-10 [partially_verified, mirror]** MC1444442 (2026-08-03): Catalog search was unavailable or returned incomplete results, resolved over the 2026-08-01 weekend.
- **N-11 [verified locally, build 26300]** CodeIntegrity/Operational:
  - Interactive Users can read it unelevated.
  - It is a circular log of about 1 MiB.
  - EventData field names differ by event (3004/3033 `FileNameBuffer`; 3076/3077 `File Name` per Microsoft).
- **N-12 [verified]** Microsoft's App Control event list has two different 3004 entries, and 3087 is absent from it. 3089 correlates with 3076/3077 through the ActivityID.
- **N-13 [verified]** WUA:
  - `BeginSearch` and `RequestAbort` give a cancellable search.
  - `Online=false` searches the local datastore.
  - The Update Orchestrator scans "at random intervals" to avoid overloading the server.

## 4. Sources opened in this pass (2026-12-10)

Microsoft Learn and Support:
- https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search (ms.date 2018-12-05, updated 2024-02-22)
- https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-beginsearch ; .../nf-wuapi-isearchjob-requestabort ; .../nf-wuapi-iupdatesearcher-get_online (all updated 2024-02-22)
- https://learn.microsoft.com/en-us/windows/deployment/update/how-windows-update-works (ms.date 2026-03-28, updated 2026-03-30)
- https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site (ms.date 2025-07-01, updated 2025-12-01)
- https://support.microsoft.com/help/5121986 (WSUS sync timeouts; ms.date 07/21/2026; not about the public Catalog)
- https://learn.microsoft.com/en-us/windows/win32/api/wincrypt/nf-wincrypt-certgetcertificatechain (ms.date 2024-07-19, updated 2024-08-14)
- https://learn.microsoft.com/en-us/windows/win32/api/wincrypt/ns-wincrypt-cert_trust_status (updated 2024-02-22)
- https://learn.microsoft.com/en-us/windows/win32/api/wincrypt/ns-wincrypt-cert_revocation_para (updated 2024-02-22)
- https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust (updated 2025-08-15)
- https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data (updated 2024-11-20)
- https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew (updated 2024-11-20)
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/certificates-and-public-key-infrastructure-pki/trusted-root-certificates-are-required (KB 293781; ms.date 2026-02-12, updated 2026-02-18)
- https://learn.microsoft.com/en-us/windows/win32/seccrypto/time-stamping-authenticode-signatures (ms.date 2026-07-16)
- https://learn.microsoft.com/en-us/archive/technet-wiki/32288.windows-enforcement-of-sha1-certificates (archive, updated 2024-01-17)
- https://learn.microsoft.com/en-us/lifecycle/announcements/sha-1-signed-content-retired (ms.date 2021-04-28)
- https://www.microsoft.com/pkiops/docs/repository.htm (Microsoft PKI repository)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules (ms.date 2026-05-01, updated 2026-10-08)
- Wayback captures of Microsoft's own earlier versions of that page:
  - web.archive.org/web/20221016192033/ and /20230627064432/ (threat-protection URL);
  - /20240609162438/ (windows-defender-application-control URL);
  - /20241102114250/, /20250606011431/, /20250901033654/, /20251204210214/, /20260227042114/, /20260501121045/ and /20260530214618/ (app-control-for-business URL).
- https://www.microsoft.com/en-us/download/details.aspx?id=108667 (Version 10.0.29545.0, Date Published 5/14/2026; page only)
- https://support.microsoft.com/en-us/kb/5020779 (ms.date 08/03/2024, updated 2026-10-29)
- KB notes:
  - KB5034203: https://support.microsoft.com/en-us/servicing/os/windows-10/2024/01/january-23-2024-kb5034203-os-build-19045-3996-preview
  - KB5055612: https://support.microsoft.com/en-us/help/5055612
  - KB5082200: https://support.microsoft.com/en-us/servicing/os/windows-10/2026/04/april-14-2026-kb5082200-os-builds-19045-7184-and-19044-7184
  - KB5083769: https://support.microsoft.com/en-us/servicing/os/windows-11/2026/04/april-14-2026-kb5083769-os-builds-26200-8246-and-26100-8246
  - KB5135566: https://support.microsoft.com/en-us/servicing/os/windows-11/2026/12/kb5135566-windows-11-24h2-25h2-26h2-security-update
  - KB5132061: https://support.microsoft.com/en-us/servicing/os/windows-11/2026/11/kb5132061-windows-11-24h2-25h2-26h2-security-update
  - KB5132057: https://support.microsoft.com/en-us/servicing/os/windows-11/2026/11/kb5132057-windows-11-25h2-26h2-update
  - KB5134642: https://support.microsoft.com/en-us/servicing/os/windows-10/2026/12/kb5134642-windows-10-21h2-22h2-security-update
  - KB5136493: https://support.microsoft.com/en-us/servicing/os/windows-10/2026/11/kb5136493-windows-10-21h2-22h2-update
  - https://support.microsoft.com/en-us/servicing/os/windows-11/2024/09/windows-11-version-24h2-update-history
  - Re-scanned saved copies of all pages listed in `verify_1_work\kb_w11_urls_lf.txt` and `kb_w10_urls_clean.txt`.
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-id-explanations (ms.date 2026-11-12, updated 2026-11-17)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/event-tag-explanations (ms.date 2024-09-11, updated 2025-02-24)
- https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-hvci-enablement (ms.date 2023-03-17, updated 2026-06-12)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/code-integrity-event-log-messages (ms.date 2024-05-21, updated 2025-03-25)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/code-integrity-diagnostic-system-log-events (ms.date 2017-04-20; no relevant IDs)
- https://learn.microsoft.com/en-us/windows-hardware/test/hlk/testref/driver-compatibility-with-device-guard (ms.date 2023-03-23; no event IDs)
- https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity (ms.date 2026-10-21, updated 2026-11-17; no event IDs)
- https://support.microsoft.com/en-us/windows/hardware/drivers/the-windows-driver-policy (ms.date 08/04/2026, updated 2026-09-28)
- https://support.microsoft.com/en-us/windows/hardware/drivers/a-driver-can-t-load-on-this-device (ms.date 07/28/2026, updated 2026-11-26)

Catalog and terms:
- https://www.catalog.update.microsoft.com/ ; /Faq.aspx ; /Support.aspx ; /robots.txt (404)
- One search: /Search.aspx?q=PCI%5CVEN_10EC%26DEV_8139
- https://go.microsoft.com/fwlink/?linkid=9482 (302 to https://www.microsoft.com/en-us/legal/intellectualproperty/copyright/default.aspx)
- https://www.microsoft.com/en-us/legal/terms-of-use (Last Updated February 7, 2022)
- https://mc.merill.net/message/MC1444442 (mirror of Microsoft 365 Message Center, published 2026-08-03)
- https://learn.microsoft.com/en-us/windows/release-health/windows-message-center (no Catalog-search item)

NVIDIA:
- Lookups:
  - https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&deviceID=1080&osID=57&dch=0&numberOfResults=3&languageCode=1033
  - https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&deviceID=05E3&osID=57&dch=0&numberOfResults=2&languageCode=1033
- Details page and its script:
  - https://www.nvidia.com/en-us/drivers/details/132845/
  - https://www.nvidia.com/etc.clientlibs/nvidiaweb/clientlibs/clientlib-driverflownvdetails.min.0f4e57758664bb3e419efbc732843cd2.js (read as text)
- https://www.nvidia.com/services/com.nvidia.services/AEMDriversContent/getDownloadDetails?{"ddID":"132845"}
- HEAD only:
  - http(s)://us.download.nvidia.com/
  - http(s)://us.download.nvidia.com/Windows/391.35/391.35-win10-win8-win7-desktop-release-notes.pdf
  - http(s)://us.download.nvidia.com/Windows/342.00/342.00-win10-win8-win7-winvista-desktop-release-notes.pdf
  - http(s)://international.download.nvidia.com/Windows/391.35/391.35-win10-win8-win7-desktop-release-notes.pdf
  - http(s)://www.nvidia.com/Download/driverResults.aspx/132845/en-us(/)

Microsoft CRLs (HEAD only):
- http://crl.microsoft.com/pki/crl/products/microsoftrootcert.crl (CDP of the local Windows Hardware Compatibility PCA certificate)
- http://www.microsoft.com/pki/CRL/products/Microsoft%20Windows%20Hardware%20Compatibility%20PCA(1).crl (CDP of the signer of the in-box `prnSendToOneNote.cat`)
- http://crl.microsoft.com/pki/crl/products/MicRooCerAut_2010-06-23.crl (listed on the PKI repository page)

Third-party (context only):
- https://research.checkpoint.com/2025/large-scale-exploitation-of-legacy-driver/ (datePublished 2025-02-24)
