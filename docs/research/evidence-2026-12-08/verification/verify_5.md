# verify_5: adversarial fact-check of claims V-29, V-1, V-10, V-26, V-23, V-25

Checked on 2026-12-10 (fetches 2026-12-10, roughly 07:00 to 07:40 UTC). Batch: `verify_5`.
Scope: the six claims handed to this batch, from `synthesis.md` section 7 and the reports `microsoft_legacy.md`, `literature_review.md`, `component_legacy.md`, `matching_identification.md` and `oem_legacy.md`.

## 0. Method and limits

- Every claim was treated as suspect. A claim is **confirmed** only if a primary source I opened myself states it. It is **unverifiable** if nothing primary settles it.
- Primary sources opened: Microsoft Learn, Microsoft Support and KB release notes, Microsoft Tech Community posts, the Microsoft Security Advisories, Lenovo's CDRT documentation and download host, and HP's PowerShell module source on the PowerShell Gallery.
- No executables, archives, CAB or driver packages were downloaded.
  - The only non-HTML fetches were four Lenovo catalog XML URLs, read with HEAD requests only.
  - One Lenovo readme `.txt` was read.
  - Lenovo's Commercial Vantage deployment guide (a PDF) was converted to text locally with `pdftotext`.
- **Local observations.** These were read-only, unelevated PowerShell reads on the research PC: Windows 11 26H2, build 26300.10248, the same build as KB5135566 of 2026-12-08.
  - What was read: the Code Integrity policy folder, CodeIntegrity/Operational events 3099/3076/3077, `C:\Windows\PolicyDefinitions\Printing.admx` and its ADML, and the signatures of running kernel drivers.
  - Nothing was sent to any web service.
  - This is one machine. These observations are labelled "local" and are never treated as primary sources.
- Blocked or unreadable: `support.lenovo.com`, `smartsupport.lenovo.com` (HTTP 403) and `forums.lenovo.com` (script-rendered, no content). Two Tech Community comment pages showed only part of the thread (12 of 26 comments).
- The time-sensitive dates of every source are recorded in section 9.

## 1. Verdict summary

| # | Claim (short) | Verdict | Confidence | One-line reason |
| --- | --- | --- | --- | --- |
| V-29 | IPP class driver ranked above vendor INFs since 2026-07-01; builds; Ready Print default; ADMX | **corrected** | high | Shipped as "Windows Ready Print driver ranking" in KB5095093 (2026-06-23) for 24H2/25H2. It covers new installs over IPP-capable connections only. It is on by default and the ADMX is in-box. |
| V-1 | Win7/8-era SHA-1 WHQL INF packages install and load on Win10 22H2, Win11 24H2/25H2 (Secure Boot, HVCI on/off, cross-signed policy enforced) | **unverifiable** | high | No primary source settles it. The sources point the same way, but none covers Windows 11 or HVCI. The lab gate stays. |
| V-10 | Cross-signed trust removal: Windows 10 scope, attestation/older WHQL, allow list, unelevated state | **corrected** | medium | Windows 10 is not in scope in any source. Attestation and older WHQL are still unaddressed. The allow list is embedded in a serviced inbox policy. State is documented as elevated `citool` plus event 3099; unelevated reads worked locally. Microsoft pages disagree (100 h vs 250 h). |
| V-26 | Share of WHQL INFs usable on Win10/11 in legacy OEM packages; install success | **unverifiable** | high | No vendor, Microsoft or academic source publishes it. Only the planned fixture study can measure it. |
| V-23 | Lenovo System Update maintenance end 2026-10-31, EOL 2027-03-31; catalogs keep serving after EOL | **corrected** | high (dates), n/a (future) | Dates confirmed in Lenovo's own CDRT guide, which is readable by automated clients. Catalog survival after 2027-03-31 cannot be known now; the catalogs were still served and rebuilt daily on 2026-12-10. |
| V-25 | Signers, hash algorithms, timestamps of legacy Lenovo/HP/Dell containers | **unverifiable** | high | Needs the binaries, which this batch may not download. No vendor publishes historical signer data. |

---

## 2. V-29: IPP class driver preference since 2026-07-01, builds, Windows Ready Print default, ADMX

**Claim (unchanged).** V-29: Since 2026-07-01 Windows ranks the IPP class driver above vendor printer INFs for IPP/Mopria printers; on which builds; Windows Ready Print default and ADMX availability.

**Verdict: corrected** (high confidence).

### Evidence

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| P1 | The plan row: "July 1, 2026 \| Printer driver ranking order modified to always prefer Windows IPP inbox class driver." The plan applies to "Windows 11+ and Windows Server 2025+". Since Windows 10 21H2, Mopria printers are supported inbox through the IPP class driver. | verified (plan only) | Learn, End of servicing plan for third-party printer drivers (updated 2025-07-18) |
| P2 | The blog says: "Starting in July 2026, new printer installations will default to Windows Ready Print where supported." It covers new installations only; existing devices are unaffected. Controls: a Settings toggle and the GPO "Configure Windows Ready Print driver ranking". With protected print mode on, unsupported printers "cannot be installed" and the toggle cannot be disabled. The blog names no OS versions or KBs. Reader comments say the setting is missing from their PolicyDefinitions; Microsoft has not replied. | verified | Tech Community blog 4527563 (published 2026-06-12, v2.0 updated 2026-10-19) |
| P3 | Windows Insider Beta 26220.8544 (25H2-based, released 2026-05-29) says: "Last month, we introduced a change where new printer installations use IPP by default when supported". It adds the toggle "Default install printers using Windows Ready Print". | verified | Learn, Insider release notes (2026-05-29) |
| P4 | Production release: KB5095093 (2026-06-23, optional preview; builds 26200.8737 and 26100.8737, Windows 11 25H2 and 24H2). Its text: "New printer installations use Internet Printing Protocol (IPP) by default when supported", with the same toggle. The page does not show whether the item was a gradual or normal rollout. | verified | Support KB5095093 (2026-06-23) |
| P5 | The 2026-07-14 security update KB5101650 "includes new features and quality improvements" of KB5095093. That page lists the preview's builds as 26200.8736 and 26100.8736 (sic). Its own heading also disagrees with its title (26200.8875 vs 26200.8870). | verified | Support KB5101650 (2026-07-14) |
| P6 | Windows 11 26H1: KB5101681 (2026-07-28 preview, build 28000.2608) carries the same IPP-by-default text. | verified | Support KB5101681 (2026-07-28) |
| P7 | Policy CSP `ConfigureWindowsReadyPrintDriverRanking`. Applicable OS: "Windows 11, version 24H2 with KB5095093 [10.0.26100.8737] and later" and 25H2 [10.0.26200.8737]. Description: "When enabled, Windows will prefer the Microsoft IPP Class Driver for printers that support" IPP. Default Value 1 (Enabled). GP mapping path "Printing > AT > Printers". No Windows 10 or Server entry. | verified | Learn, Printers Policy CSP (updated 2026-12-07) |
| P8 | The Windows 11 26H2 security baseline adds the setting under Administrative Templates\Printers and recommends Enabled. Quote: "driver ranking applies when printers are installed via a connection method that supports IPP, such as USB or network multicast discovery". Also: "if the printer supports IPP, Windows will install using the class driver even if a vendor V3/V4 driver is available". And: "If the printer doesn't support IPP, or is installed directly as a TCP/IP printer, there's no change in behavior." | verified | Tech Community, Windows 11 26H2 security baseline (2026-09-29, updated 2026-10-27) |
| P9 | The Learn Windows Ready Print page names no versions and no July default. It says Ready Print is "designed to work with Mopria certified printers". | verified | Learn, Windows Ready Print and Windows Protected Print Mode (updated 2026-06-18) |
| P10 | **Local:** the in-box `C:\Windows\PolicyDefinitions\Printing.admx` (file date 2026-09-01) on 26300.10248 holds policy `ConfigureWindowsReadyPrintDriverRanking`. Key `Software\Policies\Microsoft\Windows NT\Printers\DriverRanking`, value `UseWindowsReadyPrintDriverRankingGroupPolicy` (1 enabled, 0 disabled), `supportedOn` `SUPPORTED_Windows_11_0_24H2`. The ADML help text (tr-TR), translated, says four things: it covers network IPP printers and USB printers that support IPP over USB; Group Policy overrides the local administrator setting; if neither is set, ranking is enabled by default; it affects only automatic driver selection during the first installation, and existing installs change only after a full remove and reinstall. | verified locally (one machine) | local read |

### What is wrong or imprecise in the original claim

1. **"Since 2026-07-01" is the plan date.**
   - Insiders got the change in April 2026.
   - Production got it with KB5095093 (2026-06-23 preview), then the 2026-07-14 security update.
2. **"Ranks above vendor INFs" overstates it.** This is a preference during *automatic driver selection when a printer is first installed*, and only through an IPP-capable connection: network multicast discovery, or USB in IPP-over-USB mode. Three cases are unchanged:
   - existing printer installs;
   - non-IPP printers;
   - printers added directly as TCP/IP printers.

   No source says whether this appears in PnP/SetupAPI rank values, so the app's ranking oracle may not show it.
3. **Builds.**
   - Windows 11 24H2 from 26100.8737 and 25H2 from 26200.8737 (KB5095093).
   - Windows 11 26H1 from 28000.2608 (KB5101681).
   - Windows 11 26H2: the local ADMX has it.
   - Windows 10: no source covers it, and the plan is for Windows 11+ and Server 2025+. Windows Server 2025 is not listed in the CSP.
4. **ADMX availability.**
   - The setting ships in the in-box `Printing.admx`. It is CSP-backed, with default 1.
   - Reader reports of a missing ADMX most likely describe out-of-date PolicyDefinitions central stores. That explanation is my inference and is unverified.

**Corrected claim.** Microsoft's plan dated the change 2026-07-01. It shipped as "Windows Ready Print driver ranking":

- **Releases:** KB5095093 (2026-06-23 preview, then the 2026-07-14 update) for Windows 11 24H2 (26100.8737+) and 25H2 (26200.8737+); KB5101681 (2026-07-28) for 26H1; also present in 26H2.
- **Effect:** for *new* installations of IPP-capable printers through an IPP-capable connection (network multicast discovery, or USB in IPP-over-USB mode), Windows uses the Microsoft IPP Class Driver even when a vendor v3/v4 driver exists.
- **Unchanged:** existing installs, non-IPP printers and direct TCP/IP printers.
- **Default and controls:** on by default (CSP default 1). Controlled by the Settings toggle "Default install printers using Windows Ready Print" and the policy `ConfigureWindowsReadyPrintDriverRanking` (Administrative Templates\Printers, Printing.admx, in-box). Group Policy overrides the local setting. The 26H2 security baseline recommends Enabled.
- **Not covered:** no source covers Windows 10 or Windows Server.

**Design effect (D41).**

- Do not model this as a PnP rank fact or expect the ranking oracle to show it.
- Read the policy value (and treat the local toggle as unknown unless documented). Then apply it only to new installs of IPP-capable printers on Windows 11 24H2+ builds with the KB.
- For such printers, do not offer vendor v3/v4 packages for a new install while ranking is on. Explain that Windows will use its IPP class driver. Show existing vendor-driver installs as unchanged.
- Legacy non-IPP printers, which are most pre-2016 USB models, and Windows 10 PCs are unaffected. They keep the `USBPRINT\` Catalog search and link-out rules.
- Protected print mode still overrides everything.
- The lab test should record both the oracle ranks and the actual driver chosen during a first install.

---

## 3. V-1: Windows 7/8-era SHA-1 WHQL INF packages on Windows 10 22H2 and Windows 11 24H2/25H2

**Claim (unchanged).** V-1: Windows 7/8-era SHA-1 WHQL INF packages install and their drivers load on Windows 10 22H2 and Windows 11 24H2/25H2 with Secure Boot on, memory integrity on and off, and the cross-signed policy enforced.

**Verdict: unverifiable** (high confidence that no primary source settles it).

### Evidence

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| S1 | "To install on Windows 10, 8.1, 8, and 7, your driver package can have a single SHA1 signature." Also: "SHA1 deprecation does not apply to drivers." The page is a WDK 8-era text (VeriSign, Windows Kits 8.0) and says nothing about Windows 11. | verified (old text) | Learn, Signing a Driver for Public Release (updated 2025-04-14) |
| S2 | The KMCS table gives "Signature algorithm: SHA2" in **every** column, including "Windows Vista, Windows 7". Certificates for 1607+ with Secure Boot: Microsoft Root Authority 2010, Microsoft Root Certificate Authority, Microsoft Root Authority. There is no Windows 11 column; the last is "1803+". | verified | Learn, Driver Signing Policy (updated 2025-07-18) |
| S3 | Windows 7/2008 R2 needed an update (KB3033929, 2015) to add SHA-2 signing and verification, including RFC3161 timestamps in kernel Code Integrity. The update "is not available for ... Windows Vista". So the "SHA2" row in S2 cannot be a rule for what Code Integrity accepts on Vista/7. It describes current signing practice. That last step is my inference. | verified (inference marked) | Security Advisory 3033929 (2015-03-10) |
| S4 | "Starting in Windows 10 version 1507, all drivers signed by the Hardware Dev Center are SHA2 signed." Kernel binaries "embed-signed with dual (SHA1 and SHA2) certificates from a non-Microsoft certificate vendor" might not load or might crash Windows 10 without KB3081436 (2015). | verified | Learn, Driver Signing With Digital Signatures (updated 2025-07-18) |
| S5 | "As long as expired certificates aren't revoked, they can be used to validate anything that was signed before their expiration." Microsoft Root Authority (exp. 2020-12-31) and Microsoft Root Certificate Authority (exp. 2021-05-09) are listed as necessary on Windows 10 and later. | verified | Learn, Required trusted root certificates, KB 293781 (updated 2026-02-18) |
| S6 | Microsoft's SHA-1 enforcement plan: "Code Signing Certificates: Unaffected"; "Code Signature File Hashes: Unaffected". But also: "Long-term, Microsoft intends to distrust SHA-1 throughout Windows in all contexts." | verified (archived page) | Learn archive, TechNet wiki 32288 "Windows Enforcement of SHA1 Certificates" (archive updated 2024-01-17); Advisory 2880823 v2.0 (2016-05-18) links to it |
| S7 | KB5003341 says users "may encounter warnings or errors" with "applications or drivers that are only SHA-1 signed" after the SHA-1 root expired. It names no Windows versions and has no date. | verified (vague) | Support KB5003341 (undated) |
| S8 | Under the 2026 kernel trust policy, "only kernel drivers that the Windows Hardware Compatibility Program (WHCP) have passed and been signed" are trusted by default. SHA-1-era WHQL is not mentioned. | verified | Blog 4504818 v3.0 (2026-10-22) |
| S9 | **Local:** none of the 203 running kernel drivers on 26300.10248 is signed with a legacy SHA-1 WHQL chain (issuer Microsoft Windows Hardware Compatibility PCA, sha1RSA). All Microsoft chains end at Microsoft Root Certificate Authority 2010. So there is no local evidence either way. | verified locally | local read |

**Why it stays unverifiable.**
- No Microsoft page says whether a Windows 7/8-era SHA-1 WHQL catalog installs and its driver loads on Windows 11 24H2/25H2.
- S1, S3, S5, S6 and S8 point to "accepted unless revoked or HVCI-incompatible". None covers Windows 11, memory integrity, or the app's own fail-closed revocation check.
- HVCI compatibility is per driver.
- S6 records Microsoft's stated long-term intent to distrust SHA-1 everywhere.

**Corrected reading of contradiction C-19.** The KMCS "SHA2" row is almost certainly signing guidance, not an acceptance rule: its Vista/7 column cannot be an acceptance rule (S3). This weakens the argument that SHA-1 WHQL is rejected. It does not prove acceptance.

**Design effect (D32, Phase 4).**
- Keep V-1/V-2 as the first Phase 4 lab gate, and keep option (b): pin expired Microsoft roots by thumbprint, evaluate at the timestamp, revocation fail-closed.
- Do not enable legacy Catalog or OEM installs until the gate passes on 22H2, 24H2 and 25H2 with HVCI on.
- Add a kill switch for SHA-1 WHQL acceptance, because of S6.
- Pin roots, never intermediates. Microsoft's WHQL third-party intermediate on this PC, "Microsoft Windows Third Party Component CA 2012", expires 2027-04-19 (local, section 8).

---

## 4. V-10: Scope of the 2026 cross-signed trust removal

**Claim (unchanged).** V-10: Scope of the 2026 cross-signed trust removal: whether Windows 10 22H2 is ever included, how attestation-signed and older WHQL drivers are treated, whether the allow list is published, and how to read evaluation vs enforcement state unelevated.

**Verdict: corrected** (medium confidence). Some parts are now settled, two stay unverifiable, and one earlier statement was wrong.

### Evidence

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| X1 | The blog is still **v3.0, updated 2026-10-22** (no newer version on 2026-12-10). Scope: "Windows 11 24H2, Windows 11 25H2, Windows 11 26H1, and Windows Server 2025". Also: "All future versions of Windows 11 and Windows Server will enforce the new kernel trust policy." Windows 10, attestation, older WHQL and inbox drivers are not mentioned. | verified | Blog 4504818 (2026-03-26; v3.0 2026-10-22) |
| X2 | Blog comments: 12 of 26 visible. An attestation question (EithenBridges, 2026-12-07) has no Microsoft answer. Users report blocked legacy devices on 25H2: an M-Audio Fast Track, Line 6 and other USB audio interfaces, and an X-Rite device (2026-06-17 to 06-28). | verified as posted; device claims anecdotal | Blog 4504818 comments |
| X3 | Allowed: "Drivers properly signed through the Microsoft WHCP certification process", plus drivers on the allow list. "An allow list of specific drivers and publishers is included in the policy." "There is currently no way to bypass the policy for individual drivers." Status check: run `citool -lp -json` "as an admin" and compare IsEnforced/IsAuthorized of the audit `{784C4414-…}` and enforce `{8F9CB695-…}` policies. Events 3076 (audit) and 3077 (block). Removal: `CiTool --remove-policy` from the July 2026 update; Secure Boot off plus deletion of `.cip` files before it. 250 h and 3 reboots (2 on Server). Windows 10 and attestation are not mentioned. | verified | Support, The Windows Driver Policy (two URLs, same text; undated) |
| X4 | Official policy names. `{8F9CB695-5D48-48D6-A329-7202B44607E3}` is "Microsoft Windows Cross Certificates for Code Integrity Exceptions Policy" (kernel-only base policy). `{784C4414-79F4-4C32-A6A5-F0FB42A51D0D}` is "...Exceptions Audit Policy", "the evaluation/audit variant". **"Microsoft Windows Driver Policy" `{d2bda982-ccf6-4344-ac5b-0b44427b6816}` is the vulnerable driver blocklist.** The Support article "The Windows Driver Policy" uses that same friendly name for a different policy. On devices without CiTool, "check the CodeIntegrity - Operational event log for event 3099 to identify policy activation". | verified | Learn, Inbox App Control policies (updated 2026-11-17) |
| X5 | CiTool "is included in the Windows images starting with Windows 11, version 22H2, and Windows Server 2025", so Windows 10 has no CiTool. The page does not say that `-lp` needs elevation. With `-json`, `IsSystemPolicy` marks Windows-managed policies. | verified | Learn, CiTool commands (updated 2026-11-17) |
| X6 | **Contradiction on evaluation length.** The blog's editor's note (June 2026) and the Support page say 250 hours, effective with the June 9 (6B) release. KB5083631 (2026-04-30, builds 26200.8328/26100.8328) and Learn "What's new in Windows 11, version 26H2" (updated 2026-09-29) both still say "at least 100 hours and three restarts". KB5083631 predates the change; the 26H2 page is stale. KB5083631 also says: "After enforcement, a small number of cross-signed drivers might be blocked." | contradicted (Microsoft vs Microsoft) | Blog 4504818; Support page; KB5083631 (2026-04-30); Learn 26H2 what's new (2026-09-29) |
| X7 | Custom kernel signers, the only per-organization override, is available on "AMD64 systems running Windows 11, version 24H2 or later, with the April 2026 non-security update". It is on all editions except Home and needs a clean install and a PK/KEK-signed policy. | verified | Learn, Custom kernel signers (updated 2026-11-17); App Control feature availability (updated 2026-04-28) |
| X8 | Attestation signing is now framed as: "For testing purposes only, you can submit your drivers for attestation signing". "When a driver receives attestation signing, it's not Windows Certified." "An attestation signature from Microsoft indicates that Windows trusts the driver." | verified | Learn, Driver Signing Options (updated 2026-04-14); Attestation Sign Windows Drivers (updated 2026-04-14) |
| X9 | Retail Windows Update publication of attestation-signed drivers ended 2023-02-01. The change "does not change the existing behavior of attestation signed drivers once they are loaded". | verified | HDC blog 3754825 (2023-03-01, v3.0 2023-11-15) |
| X10 | Microsoft pages disagree on attestation. The Certificate Deprecation page still says: "Starting in Windows 10, use either Windows Hardware Compatibility Program (WHCP) or attestation signing." | contradicted (positioning, not policy) | Learn, Certificate Deprecation (updated 2026-03-31) vs X8 |
| X11 | **Local, unelevated, 26H2 build 26300.10248:**<br>- `C:\Windows\System32\CodeIntegrity\CiPolicies\Active` could be listed. `{784C4414-…}.cip` was present (196,506 bytes, dated 2026-09-01) and `{8F9CB695-…}.cip` was absent, i.e. evaluation.<br>- 322 events 3099 could be read. They name the audit GUID with policy versions 10.27766, 10.29480, 10.29505, 10.29600 and 10.29611, so the allow-list policy is serviced through updates.<br>- The older versions (10.27766, 10.29480) were logged under the name "...Exceptions **Policy**" with the **audit** GUID, and the newer ones under "...Exceptions Audit Policy". Friendly names are therefore not reliable.<br>- No 3076/3077 events. | verified locally (one machine) | local read |

### Answers to the claim's four questions

1. **Windows 10 22H2.**
   - No Microsoft source includes it. The scope lists Windows 11 24H2/25H2/26H1 (and later, including 26H2) and Server 2025.
   - The KB that introduced the policy is for 24H2/25H2.
   - Windows 10 has no CiTool.
   - "Ever" is a future question and cannot be verified.
2. **Attestation-signed and older WHQL.**
   - Still not stated in any policy document, so **unverifiable**.
   - The policy's official name targets the *cross-certificate exception*, and the WHCP link in the Custom kernel signers page points to the WHQL release-signature page. Both suggest Microsoft-rooted signatures are outside its scope. That is an inference.
   - Microsoft itself now calls attestation "testing purposes only" and "not Windows Certified" (X8), against the literal allowed set "WHCP certification process" (X3).
   - Lab test needed.
3. **Allow list.** Not published. It is embedded in the Windows-managed inbox policy and serviced with updates (X3, X11).
4. **Evaluation vs enforcement.**
   - Microsoft documents only the elevated `citool -lp -json` check (X3) and, for devices without CiTool, event 3099 (X4).
   - MI 5.6's statement "How to read the evaluation state was not documented" is **wrong**.
   - Unelevated reads of 3099 events and of the Active policy folder worked on one 26H2 PC, but Microsoft does not document them for this purpose.

**Corrected claim.**
- **Scope:** Windows 11 24H2, 25H2, 26H1 and later releases, including 26H2, and Windows Server 2025. No source includes Windows 10 22H2, and Windows 10 has no CiTool.
- **Attestation and older WHQL:** no Microsoft document says how they are treated. Lab test needed.
- **Allow list:** not published. It is embedded in the inbox policy "Microsoft Windows Cross Certificates for Code Integrity Exceptions (Audit) Policy" (`{8F9CB695-…}` enforce, `{784C4414-…}` audit) and updated through servicing.
- **State:** documented by elevated `citool -lp -json` (IsEnforced/IsAuthorized per GUID) and by CodeIntegrity event 3099 for policy activation. Reading 3099 events and the Active policy folder without elevation worked on one 26H2 PC, but this is undocumented.
- **Evaluation length:** Microsoft's own pages disagree (250 h in the blog and Support page; 100 h in KB5083631 and the 26H2 what's-new page).

**Design effect (D29, D33, D8).**
- **D29 detection order:** first, Active-folder file presence and the latest 3099 events per boot, **by GUID only**. Never match the friendly name, because "Microsoft Windows Driver Policy" is the blocklist. Fallback: "state unknown". If the user elevates for an install anyway, the helper may use `citool -lp -json`.
- **D29 wording:** keep "Windows 11 24H2 and later"; no Windows 10 warning; quote 250 hours.
- **D33:** unchanged.
- **D8:** keep attestation off by default. X8 strengthens the case for labelling attestation-signed packages "test-scope signature, not Windows Certified" even under the administrator policy.
- **Lab:** add an attestation-signed and a Windows 7-era WHQL kernel driver to the 24H2/25H2 test with the enforce policy active.

---

## 5. V-26: Share of WHQL INFs usable on Windows 10/11 in legacy OEM packages, and install success

**Claim (unchanged).** V-26: Share of WHQL-signed INFs usable on Windows 10/11 inside legacy OEM packages, and their install success.

**Verdict: unverifiable** (high confidence).

### Evidence

- Searched for any measurement, by Microsoft, a vendor or an academic source, of the share of WHQL-signed, INF-installable packages in OEM driver bundles, or of Windows 7-to-10 install success. Nothing was found.
- The only figures in the reports are indicators, not shares:
  - Dell, HP and Lenovo deployment packs are INF-based;
  - ASUS labels 3 of 5 Windows 10 packages for a 2012 board as non-WHQL;
  - HP `DPB_Compliant` was set in 2 of 5 sampled CVAs (`oem_legacy.md` SIGN-L3).
- Related primary facts checked here:
  - Lenovo's successor tooling, `Lenovo.Client.Update` `Get-LnvUpdatesRepo`, accepts only `Target OS: "10" or "11"`, and machine types are "4-character" (Lenovo CDRT docs, retrieved 2026-12-10). So Lenovo's documented post-System-Update path covers Windows 10/11 catalogs only.
  - HP's own CMSL checks a downloaded SoftPaq only for Authenticode `Status -eq "Valid"`; no signer pin or WHQL check is in the default path (HP.Private 1.6.3 source). HP tooling gives no WHQL-share data.

**Design effect (D35).**
- The real yield stays unknown, so do not promise legacy OEM coverage.
- Keep the Phase 5 fixture study (Lenovo 2325/20BS/2537/10A6, Dell E6430, HP Z230/840 G2/8470p, ASUS P8Z77-V, Surface Pro 3, CF-19 mk7) as the only source of this number.
- Measure, per model: candidates, the reject step, the install result per OS and HVCI state, and comparison with WU and the Catalog.
- Report the result in the benchmark (D43) before advertising legacy OEM coverage.

---

## 6. V-23: Lenovo System Update end dates and catalog survival

**Claim (unchanged).** V-23: Lenovo System Update maintenance ended 2026-10-31 and its EOL is 2027-03-31, and the per-machine-type catalogs keep serving after the EOL.

**Verdict: corrected** (dates: high confidence; post-EOL catalog behaviour: unverifiable until after 2027-03-31).

### Evidence

| # | Finding | Status | Source (date) |
| --- | --- | --- | --- |
| L1 | Verbatim (HTTP 200 HTML, readable by automated clients): "Lenovo System Update maintenance will end on October 31, 2026, and the product will reach End of Life (EOL) on March 31, 2027. After this date, Lenovo System Update will no longer be supported or available for download." Lenovo recommends migrating to Lenovo Commercial Vantage before 2027-03-31. The page carries "Online Edition (November 2021)" and a © 2026 footer, so the notice was added later. | verified | https://docs.lenovocdrt.com/guides/sus/su_dg/ (Lenovo CDRT, "Deployment Guide: Lenovo System Update Suite"; retrieved 2026-12-10) |
| L2 | `support.lenovo.com/us/en/downloads/ds012808` and `smartsupport.lenovo.com/.../DS012808` return 403. Lenovo forum threads are script-rendered and unreadable. Search snippets of ds012808 carry the same wording as L1. | observed | fetch attempts 2026-12-10 |
| L3 | The System Update 5.08.03.59 readme (latest entry 2024-07-15) lists Windows 7, 10 and 11 and has no EOL text. | verified | https://download.lenovo.com/pccbbs/thinkvantage_en/system_update_5.08.03.59.txt |
| L4 | The Commercial Vantage Deployment Guide says the System Update feature "searches the Lenovo repository of updates" by default, or an Update Retriever repository. It has a "Lite (System Update only)" mode (2026-05-21) and a ThinInstaller mode. It does not mention the System Update EOL or the catalog URLs. | verified | download.lenovo.com `lenovo_commercial_vantage.pdf` ("Updated: August 11, 2026") |
| L5 | Lenovo CDRT blog: "Thin Installer is scheduled to be sunset in 2027." It calls the `Lenovo.Client.Update` (LCU) module "the current, supported way". | verified | blog.lenovocdrt.com (2023-10-10, updated 2025-02-28) |
| L6 | LCU `Get-LnvUpdatesRepo` reads "Lenovo's public catalogs". Its OS parameter: `Target OS: "10" or "11"`. | verified | docs.lenovocdrt.com/guides/lcu/functions/get-lnvupdatesrepo/ (retrieved 2026-12-10) |
| L7 | HEAD checks on 2026-12-10 07:26 UTC. `2325_Win7.xml`, `20BS_Win10.xml`, `2537_Win7.xml` and `10A6_Win8.xml` all returned 200 `text/xml`, with Last-Modified 2026-12-10 between 04:05 and 04:51 GMT. They are still rebuilt daily after the maintenance end. | verified (observation) | https://download.lenovo.com/catalog/ (HEAD only) |

**Corrected claim.**
- Lenovo's own CDRT deployment guide confirms the dates. System Update maintenance ended 2026-10-31. EOL is 2027-03-31, after which the tool is "no longer supported or available for download".
- The guide is readable by automated clients; only `support.lenovo.com` returns 403.
- Whether the per-machine-type catalogs keep serving after 2027-03-31 cannot be known before that date. On 2026-12-10 all four sampled catalogs, including Win7 and Win8 keys, were still served and rebuilt daily.
- Lenovo's documented successors (Commercial Vantage, `Lenovo.Client.Update`) target Windows 10/11. No documented successor uses the Win7/Win8 catalogs.

**Design effect (D35, health checks).**
- Keep the Lenovo adapter. Treat the Win7/Win8 catalogs as the most likely to disappear.
- Add automated monitoring of the docs.lenovocdrt.com notice. It is reachable, so a person is not needed.
- Run monthly HEAD checks of a fixed sample of catalogs from 2027-04 on. Record Last-Modified.
- On a 404, or on staleness beyond 30 days, show "source unavailable" and link out. Never fall back to mirrors.

---

## 7. V-25: Signers, hash algorithms and timestamps of legacy OEM containers

**Claim (unchanged).** V-25: Signer subjects, hash algorithms and timestamps of legacy OEM containers (Lenovo 2012-2015 EXEs, HP pre-2016 SoftPaqs, Dell pre-2016 packages).

**Verdict: unverifiable** (high confidence). Settling this needs the container binaries, which this batch may not download.

### Evidence

- No vendor publishes historical signer subjects, algorithms or timestamps for old packages.
  - **HP:** the CMSL signature check (`Get-HPPrivateCheckSignature`, HP.Private 1.6.3 source on the PowerShell Gallery) requires only `Get-AuthenticodeSignature` Status "Valid". A `signedBy` subject check exists, but the default SoftPaq download call does not use it. The code comments show `-signedBy "HP Inc."` for a modern SoftPaq. If a CVA is given, the function checks SHA-256 when 64 characters are present, otherwise MD5, and returns false when the CVA has no checksum.
  - **Dell:** Dell's Dell Update security guide names "Dell Inc." as the signer of the current Dell Update installer. It says nothing about older packages.
- **Secondary only, unverified:** news reports from October 2014 (Krebs on Security, 2014-10-09, and others) say HP had VeriSign revoke a code-signing certificate used for software shipped around 2010, effective 2014-10-21. HP re-signed affected packages. I found no HP primary statement.

**Design effect (D35, 11.2 step 4).**
- Keep "legacy container that fails its pin becomes a link-out".
- Build per-vendor historical signer pins only from Phase 5 fixtures, verified in a lab VM.
- Expect some legacy HP containers to show *revoked* signatures if the 2014 report is right. Fail-closed revocation correctly rejects them.
- Never weaken revocation for containers.
- Do not copy HP's own looser check (Status Valid only).

---

## 8. New findings (not in the claims)

1. **Name clash, use GUIDs** (verified, Learn Inbox App Control policies, 2026-11-17).
   - "Microsoft Windows Driver Policy" `{d2bda982-…}` is the vulnerable driver blocklist.
   - The cross-signed removal policies are "Microsoft Windows Cross Certificates for Code Integrity Exceptions (Audit) Policy", `{8F9CB695-…}` and `{784C4414-…}`.
   - Microsoft Support titles its article "The Windows Driver Policy".
   - Locally, the audit GUID was logged under the non-audit friendly name in older policy versions.
   - Any detection (D27/D29) must key on GUIDs.
2. **Microsoft contradicts itself on evaluation length.**
   - 250 h: blog editor's note and Support page.
   - "At least 100 hours": KB5083631 (2026-04-30) and the Learn 26H2 what's-new page (updated 2026-09-29).
   - Use 250 h and cite the blog.
3. **Attestation is "for testing purposes only" and "not Windows Certified"** (Learn Driver Signing Options, updated 2026-04-14).
   - Retail WU publication ended 2023-02-01; loading behaviour is unchanged (HDC blog, 2023-11-15).
   - The Certificate Deprecation page (2026-03-31) still offers attestation as a Windows 10+ route.
   - This supports D8 keeping attestation off by default.
4. **Windows Ready Print ranking details** (verified). These settle the D41 rules: new installs only, IPP-capable connections only, direct TCP/IP unchanged, in-box Printing.admx, CSP default 1, 26H2 baseline Enabled.
5. **Custom kernel signers** is the only supported per-organization override: AMD64 Windows 11 24H2+ with the April 2026 update, not on Home, clean install required. Consumers have no per-driver bypass (Learn, 2026-11-17).
6. **Local, one machine:** the cross-signed policy state was readable unelevated through the Active policy folder and 3099 events on 26H2 build 26300.10248. The audit policy was present and the enforce policy absent. Policy versions increment through servicing.
7. **Local, one machine:** running Microsoft-signed drivers chain to Microsoft Root Certificate Authority 2010 (thumbprint `3B1EFD3A66EA28B16697394703A72CA340A05BD5`) through new intermediates: "Windows Production PCA 2023" (sha384RSA) and "Microsoft Windows Production PCA 2026 RSA2048-SHA256". The third-party WHQL intermediate "Microsoft Windows Third Party Component CA 2012" has NotAfter 2027-04-19. Pin roots, not intermediates (D32).
8. **Lenovo:**
   - The System Update EOL notice is reachable at docs.lenovocdrt.com.
   - The Thin Installer sunset is "scheduled" for 2027 (CDRT blog).
   - LCU supports only Windows 10/11 and documents 4-character machine types, which bears on V-36 (5-character keys).
9. **SHA-1 long-term risk:** Microsoft states the intent "to distrust SHA-1 throughout Windows in all contexts" (archived TechNet page). It names no date. Add a kill switch for legacy SHA-1 WHQL acceptance.
10. **Anecdotal, not verified:** user comments on blog 4504818 report legacy USB audio interfaces (M-Audio Fast Track, Line 6) and an X-Rite device blocked on 25H2 after enforcement. Old pro-audio devices are a likely D29 flag population.

## 9. Sources opened (dates as shown on the page)

**Printing (V-29)**
- https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows (updated 2025-07-18)
- https://techcommunity.microsoft.com/blog/windows-itpro-blog/introducing-windows-ready-print-and-modernized-driver-selection/4527563 (2026-06-12; v2.0 2026-10-19)
- https://learn.microsoft.com/en-us/windows/modern-print/windows-ready-print (updated 2026-06-18)
- https://learn.microsoft.com/en-us/windows-insider/release-notes/beta/preview-build-26220-8544 (released 2026-05-29)
- https://support.microsoft.com/en-us/servicing/os/windows-11/2026/06/june-23-2026-kb5095093-os-builds-26200-8737-and-26100-8737-preview (2026-06-23)
- https://support.microsoft.com/en-us/servicing/os/windows-11/2026/07/july-14-2026-kb5101650-os-builds-26200-8875-and-26100-8875 (2026-07-14)
- https://support.microsoft.com/en-us/servicing/os/windows-11/2026/07/july-28-2026-kb5101681-preview (2026-07-28)
- https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-printers (updated 2026-12-07)
- https://techcommunity.microsoft.com/blog/microsoft-security-baselines/windows-11-version-26h2-security-baseline/4560382 (2026-09-29; updated 2026-10-27)

**Signing (V-1)**
- https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/signing-a-driver-for-public-release (updated 2025-04-14)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later- (updated 2025-07-18)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-signing (updated 2025-07-18)
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/certificates-and-public-key-infrastructure-pki/trusted-root-certificates-are-required (KB 293781; updated 2026-02-18)
- https://learn.microsoft.com/en-us/security-updates/securityadvisories/2015/3033929 (2015-03-10)
- https://learn.microsoft.com/en-us/security-updates/SecurityAdvisories/2016/2880823 (2013-11-12; v2.0 2016-05-18)
- https://learn.microsoft.com/en-us/archive/technet-wiki/32288.windows-enforcement-of-sha1-certificates (archive updated 2024-01-17; reached via aka.ms/sha1)
- https://support.microsoft.com/topic/kb5003341-issues-you-might-encounter-when-sha-1-trusted-root-certificate-authority-expires-529ae5de-5419-4ae8-a7fc-6dedef110e6b (undated)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install/deprecation-of-software-publisher-certificates-and-commercial-release-certificates (updated 2026-03-31)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/limit-driver-distribution (updated 2026-05-23)

**Kernel trust policy (V-10)**
- https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818 (2026-03-26; v3.0 2026-10-22), including its comments and reply 4506421
- https://support.microsoft.com/en-us/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443 and https://support.microsoft.com/en-us/windows/hardware/drivers/the-windows-driver-policy (undated; same text)
- https://support.microsoft.com/en-us/servicing/os/windows-11/2026/04/april-30-2026-kb5083631-os-builds-26200-8328-and-26100-8328-preview (2026-04-30)
- https://learn.microsoft.com/en-us/windows/whats-new/whats-new-windows-11-version-26h2 (updated 2026-09-29)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/custom-kernel-signers (updated 2026-11-17)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/inbox-appcontrol-policies (updated 2026-11-17)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/operations/citool-commands (updated 2026-11-17)
- https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/feature-availability (updated 2026-04-28)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings (updated 2026-04-14)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation (updated 2026-04-14)
- https://techcommunity.microsoft.com/blog/hardware-dev-center/updated-attestation-signed-driver-publication-requirements---december-2023-remin/3754825 (2023-03-01; v3.0 2023-11-15)

**Lenovo (V-23, V-26)**
- https://docs.lenovocdrt.com/guides/sus/su_dg/ (HTTP 200, retrieved 2026-12-10)
- https://docs.lenovocdrt.com/guides/lcu/functions/get-lnvupdatesrepo/ (retrieved 2026-12-10)
- https://blog.lenovocdrt.com/autopilot--thin-installer--current-driversbiosfirmware/ (2023-10-10; updated 2025-02-28)
- https://download.lenovo.com/pccbbs/thinkvantage_en/system_update_5.08.03.59.txt (readme, 2024-07-15)
- https://download.lenovo.com/pccbbs/thinkvantage_en/lenovo_commercial_vantage.pdf ("Updated: August 11, 2026")
- https://download.lenovo.com/catalog/2325_Win7.xml, `20BS_Win10.xml`, `2537_Win7.xml`, `10A6_Win8.xml` (HEAD only, 2026-12-10)
- 403 or unreadable: https://support.lenovo.com/us/en/downloads/ds012808 ; https://smartsupport.lenovo.com/ee/fi/downloads/DS012808 ; forums.lenovo.com threads 5175980 and 10051856

**HP and Dell (V-25)**
- https://www.powershellgallery.com/packages/HP.Private/1.6.3/Content/HP.Private.psm1 and https://www.powershellgallery.com/packages/HP.Softpaq/1.6.3/Content/HP.Softpaq.psm1 (module source pages, version 1.6.3; the 1.6.8 page returned HTTP 413)
- https://www.dell.com/support/manuals/en-ca/dell-update/du_au_scg/authenticity-and-integrity-verification?guid=guid-4e27c7ce-b9ab-4cef-9c41-ddb86a8fdd60&lang=en-us (no date; © 2026)
- Secondary, not relied on: Krebs on Security, "Signed Malware Is Expensive; Oops for HP" (2014-10-09), seen in search results only

**Local evidence (read-only, unelevated; Windows 11 26H2 build 26300.10248)**
- `C:\Windows\System32\CodeIntegrity\CiPolicies\Active` listing
- CodeIntegrity/Operational events 3099 (322 read) and 3076/3077 (none)
- `C:\Windows\PolicyDefinitions\Printing.admx` and `tr-TR\Printing.adml`
- Signatures and chains of the 203 running kernel drivers
- Working files are in `research2/verify5_work/`
