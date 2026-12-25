# Driver Manager: architecture

Phase 1 deliverable, for review. Companion documents:

- [CONTRACTS.md](CONTRACTS.md): every data model, trait and error type, and the
  Tauri command API, as Rust and TypeScript code.
- [SPEC.md](SPEC.md): the requirements baseline, verbatim.
- [research/](research/): the evidence behind the facts below, collected
  2026-12-07 from official documentation, vendor pages and tests on this
  machine (Windows 11 build 26200).

> **Status (2026-12-11): Phase 2 built; Phase 3 in progress.** Hardware detection is
> implemented, compiled and tested (README.md). The decisions D1-D21 in section 1 were
> accepted as recommended on 2026-12-08. On 2026-12-10 the user accepted Phase 2,
> its four design changes, and the decisions D22-D44 (research/legacy_decisions.md)
> as recommended. This document now describes the Phase 3 parts of D22-D44
> (docs/PHASE3_PLAN.md section 2), and section 3 records the Phase 3 prototype
> results of 2026-12-10. Phase 3 stage 1 (contracts in `dm-core`, CONTRACTS.md) is
> built; stage 2 builds the sources and the search against them.

Evidence tags used throughout:

| Tag | Meaning |
| --- | --- |
| [verified] | Confirmed in official vendor documentation, or observed directly on this machine, and recorded in a research note. |
| [de facto] | Works today and other tools rely on it, but the vendor does not document it. It can change without notice. |
| [unverified] | Not confirmed. The phase that first depends on it must check it. Until then the design fails closed. |

## Contents

0. [Summary](#0-summary)
1. [Decisions needed before Phase 2](#1-decisions-needed-before-phase-2)
2. [Spec deviations and interpretations](#2-spec-deviations-and-interpretations)
3. [Facts the design rests on](#3-facts-the-design-rests-on)
4. [Process model and privilege boundary](#4-process-model-and-privilege-boundary)
5. [Module diagram and crates](#5-module-diagram-and-crates)
6. [Repository layout and workspace manifest](#6-repository-layout-and-workspace-manifest)
7. [Sequence flows](#7-sequence-flows)
8. [Hardware detection](#8-hardware-detection)
9. [Driver sources and the allow-list](#9-driver-sources-and-the-allow-list)
10. [Matching engine](#10-matching-engine)
11. [Download, verification and extraction](#11-download-verification-and-extraction)
12. [Install, restore point and rollback](#12-install-restore-point-and-rollback)
13. [Security](#13-security)
14. [Tauri: IPC, capabilities, CSP and state](#14-tauri-ipc-capabilities-csp-and-state)
15. [Error handling](#15-error-handling)
16. [Logging and audit](#16-logging-and-audit)
17. [Concurrency and cancellation](#17-concurrency-and-cancellation)
18. [Persistence](#18-persistence)
19. [User interface](#19-user-interface)
20. [Testing](#20-testing)
21. [Linux later](#21-linux-later)
22. [Prerequisites and commands](#22-prerequisites-and-commands)
23. [Phase plan](#23-phase-plan)
24. [Known limitations](#24-known-limitations)
- [Appendix A. Research notes](#appendix-a-research-notes)

## 0. Summary

Driver Manager is a desktop app for Windows 10 and 11 on x64, built with
Tauri 2, Rust and React. It lists every Plug and Play device with its installed
driver, looks for better drivers at trusted sources, and installs a driver only
after the user confirms a plan that says exactly what will change.

Five choices shape the rest of the design:

1. **Windows decides what "better" means.** The app never computes a driver
   rank itself. It asks SetupAPI, without elevation, how Windows would rank a
   candidate INF for each device. It offers a driver only when Windows would
   select it over the installed one (section 10). The device list has
   checkboxes on offered updates that the app can download and install. A
   candidate whose rank is not yet known is shown as "to be confirmed", never
   offered; when a dry run can confirm it, its Check button runs that dry
   run, which asks Windows.
2. **Two processes, one privilege boundary.** The app runs unelevated. It
   detects hardware, searches, downloads, verifies and plans. A small helper,
   started with one UAC prompt per job, copies the package into an
   admin-only directory, verifies it again, shows its own confirmation of
   the exact changes (D21), creates the restore point, backs up the old
   driver, installs and records history (section 4).
3. **Microsoft first, through an official API.** Phase 3 searches with the
   Windows Update Agent API, which is official, and gets download URLs and
   hashes from the Microsoft Update Catalog, which is not (it is isolated as a
   fragile scraper). OEM catalogs come in Phase 5. Most chip-vendor sources are
   link-out only, because the vendors put downloads behind license pages or a
   CAPTCHA (section 9).
4. **Fail closed.** A package installs only if every network hop used HTTPS to
   an allow-listed host, the published hash matches, the driver catalog is
   WHQL-signed by Microsoft (or attestation-signed, when an administrator
   allows that by machine policy, D8), every file the INF references is in that
   catalog, and Windows ranks the driver better. Nothing offers "install
   anyway". Vendor installers are the one exception to the catalog check, and
   they stay disabled until you sign off that deviation (section 2, D5).
5. **Auditable and reversible where Windows allows it.** Dry run, structured
   logs, an append-only history, an exported copy of the previous driver, and a
   restore point whenever Windows lets the app create one.

## 1. Decisions needed before Phase 2

Each decision has a recommendation. This document and CONTRACTS.md already
follow the recommendations. The user accepted all of them as recommended on
2026-12-08.

| ID | Decision | Recommendation | Affects |
| --- | --- | --- | --- |
| D1 | Ranking order | Mirror Windows exactly through SetupAPI | 10 |
| D2 | Scope of "start with the Microsoft Update Catalog" | Windows Update Agent search plus a fragile Catalog adapter; Catalog on by default | 9, 23 |
| D3 | Chip-vendor sources | NVIDIA fragile and off by default; AMD, Intel, Realtek link-out only | 9 |
| D4 | OEMs without a documented machine-readable catalog | ASUS, Acer, MSI, Surface link-out only; Lenovo's undocumented catalog as a fragile source, on by default | 9 |
| D5 | OEM packages that are EXEs | Extract-only mode with consent; a visible vendor installer, started by the helper, as the alternative, disabled until you sign off its section 2 deviation | 2, 4, 11, 12, 13 |
| D6 | Restore points | Never turn System Protection on; per-job consent when no new point can be made | 12, 19 |
| D7 | Installs hit every matching device | Show "also affected" devices and require acknowledgement | 10, 12 |
| D8 | Attestation-signed and vendor-only signatures | Attestation only when an administrator sets a machine policy value; vendor-only always rejected | 8, 11, 19 |
| D9 | Managed PCs | Report-only, no override in v1; the helper enforces it too | 8, 12, 19 |
| D10 | Install location | Per-machine MSI only; release builds check the helper location | 4, 22 |
| D11 | Code-signing certificate | Needed before Phase 5 | 22, 23 |
| D12 | Windows Update replacing our drivers | Detect and report; never change Windows Update policy | 12 |
| D13 | Toolchain install on this machine | winget install of Rust and VS Build Tools, with your permission | 22 |
| D14 | Privacy | First-run notice per source; no telemetry | 9, 19 |
| D15 | Non-x64 hosts | Read-only mode | 8 |
| D16 | Extension INFs and software components | Software components listed, not updated; extension INFs neither listed nor updated in v1 | 8, 10, 11 |
| D17 | "No driver needed" rule for keyboards and mice | Class plus in-box INF plus no problem code; touchpads excluded | 8 |
| D18 | `windows` crate version | 0.62, the version Tauri 2.13 uses | 6 |
| D19 | TypeScript binding generator | ts-rs 12 plus a hand-written `api.ts` | 14 |
| D20 | Containers that carry no signature of their own | The WHQL catalog is the required trust anchor for INF packages | 11 |
| D21 | Second confirmation in the elevated helper | The helper shows its own dialog with the exact changes before the first change | 4, 12, 13 |

**D1. Ranking order.** The spec says "exact Hardware ID before Compatible ID,
then OS version/architecture fit, signature, date and version". Windows works
differently [verified, research/ranking.md Q1]:

- A rank is a 32-bit value `0xSSGGTHHH`, and lower is better. `SS` is the
  signature score, `GG` the INF's `FeatureScore`, `T` the match type (hardware
  ID or compatible ID, on either side) and `HHH` the position of the matched ID
  in the device's list.
- Windows picks the lowest rank, then the newest `DriverVer` date, then the
  highest version.
- OS version and architecture are not ranking steps. INF decorations decide
  whether an INF section applies at all.

Recommendation: mirror Windows exactly by asking SetupAPI for the rank (the
ranking oracle, section 10). Then the rule "never offer a newer driver that
ranks lower" holds for every driver the app offers. Candidates whose rank is
not yet known are shown as "to be confirmed", not offered (section 10.2). With
the spec's literal order, the app could offer drivers that Windows would never
select, or would replace again.

**D2. What "start with the Microsoft Update Catalog" means for Phase 3.** The
Catalog has no API; its pages can only be scraped [de facto]. Windows Update has
an official API, the Windows Update Agent (WUA), which searches for drivers
that apply to this PC, including drivers targeted at this PC's maker
[verified, research/enumeration.md Q5c-chids]. Recommendation: Phase 3 builds
both.

- **WUA search** is the primary Microsoft source. It runs unelevated.
- **A Catalog adapter** in the fragile module has two jobs. First, it tries to
  find the HTTPS download URL and the SHA-256 for a WUA result, by update ID.
  The Phase 3 prototype showed that this usually fails: Windows Update's
  targeted shipments are not public Catalog entries (section 3). Second, and
  more important, it searches by hardware ID for public packages (D22). Those carry the
  risk flag "not offered by Windows Update", because Catalog packages can be
  meant for other manufacturers' computers. The adapter is on by default,
  because the spec names the Catalog first.
- While the Catalog source is on, the search looks up each WUA result in the
  Catalog right away, by update ID. That lookup fetches metadata only; the
  download comes later (section 9.2). A WUA result with no public Catalog
  entry (the Catalog answers HTTP 302, which the prototype saw for every WUA
  result on this PC), or any WUA result while the Catalog source is off, gets
  the install method `WindowsUpdateOnly`. It is shown as
  "available through Windows Update", with instructions to install it from
  Windows Settings, and has no checkbox and no Check button. The app does not
  download it through WUA: WUA fetches content from Microsoft's CDN over
  plain HTTP [verified] and outside this app's verification pipeline.

Please confirm this matches what you meant by "start with the Microsoft Update
Catalog".

**D3. Chip vendors.** Only NVIDIA has a machine-readable lookup that reputable
open-source tools use, and it is undocumented (`AjaxDriverService` on
`gfwsl.geforce.com`) [de facto]. AMD's installer and Intel DSA use undocumented
backends that no reputable open-source tool consumes; the app does not use them
[research/chip_vendors.md]. AMD downloads need an amd.com `Referer`, and AMD
treats the download click as accepting its EULA. Intel requires accepting a
license in its web UI. Realtek puts downloads behind terms and a CAPTCHA
[verified, research/chip_vendors.md]. Recommendation:

- NVIDIA becomes a fragile source, off by default. It offers only the vendor
  installer, started visibly by the helper (`VendorInstaller`, D5). NVIDIA
  publishes no hashes, so the Authenticode signature, pinned to "NVIDIA
  Corporation", is the only integrity check.
- `VendorInstaller` stays disabled until you sign off its section 2 deviation
  (D5). Until then NVIDIA, its only v1 user, is link-out only.
- AMD, Intel and Realtek are link-out only. The app shows the official page and
  never automates around a license or CAPTCHA gate.

**D4. OEMs without a documented machine-readable catalog.** Dell and HP
publish catalogs for their own update tools [verified, section 9]. Lenovo's
per-machine-type catalogs are on Lenovo's server and are read by LSUClient, the
community tool that Lenovo's own Lenovo.Client.Update module is based on, but
no Lenovo document names the URL scheme [de facto, research/oem_sources.md
LEN-1]. ASUS has only undocumented web endpoints. Acer and MSI could not be
checked, because their sites timed out or blocked automated access, so even
their hosts are [unverified] (research/oem_sources.md ACER-1, MSI-1). Surface
ships MSIs that bundle firmware [verified, research/oem_sources.md].
Recommendation:

- ASUS, Acer, MSI and Surface are link-out only in v1.
- Lenovo is a fragile source (section 9.5): its whole adapter lives in
  `dm-sources::fragile`, and its results are labelled "from an undocumented
  source". It is on by default, because it is the only automated Lenovo
  source. Should it start off instead, like NVIDIA?

**D5. OEM packages are executables.** Dell, HP and Lenovo ship drivers as signed
EXEs. Getting the INF out means running vendor code in its documented
extract-only mode, for example Dell `/s /drivers=<dir>` or Lenovo's
`<ExtractCommand>` [verified syntax; support varies per package]. Recommendation:
two methods, both needing explicit consent through `RiskFlag::RunsVendorCode`:

- `ExtractedInf` (default): run the signed EXE unelevated, in a Job Object with
  a timeout, in extract-only mode. Then the output goes through the full INF
  pipeline, with restore point and rollback.
- `VendorInstaller`: the helper starts the vendor installer visibly, with its
  own UI and no silent switches. It does so only after the user's consent, its
  own confirmation dialog (D21), a restore point and an export of each target
  device's current driver. Rollback uses the exported package (section 12.6).
  Never silent.

`VendorInstaller` cannot meet the spec's catalog check: only the installer's
pinned Authenticode signature is checked before it runs, and its rank is
estimated from source metadata, not checked by the oracle. That is a spec
deviation (section 2). Please sign it off, or keep `VendorInstaller` disabled.
Until you sign it off, it is disabled, and NVIDIA (D3) is link-out only.

**D6. Restore points.** System Protection is off by default on Windows 11
[verified, research/verify_install.md Q4e]. When a restore point already
exists from the last 24 hours, Windows silently returns it instead of creating
a new one [verified, research/verify_install.md Q4c]. Recommendation:

- Never turn System Protection on, and never change the restore-point frequency
  setting.
- The plan shows the restore-point state. If Windows cannot create a new point,
  the user must tick "continue without a new restore point" for that job
  (`Confirmation::proceed_without_restore_point`). That is the only
  restore-point consent. The helper's own dialog shows it again (D21).
- The exported copy of the previous driver is the primary rollback path anyway.

**D7. One install updates every matching device.** `DiInstallDriverW` installs
the package on every present device it matches better, not only on the device
the user selected [verified]. Recommendation: the plan lists those devices as
`also_affected`, the confirmation dialog shows them, and the user must
acknowledge `RiskFlag::AffectsOtherDevices`. Installing on one forced device
(`DiInstallDevice`) is used only for rollback.

**D8. Attestation-signed and vendor-only packages.** Attestation-signed packages
carry Microsoft's signature but skip hardware lab testing, and Microsoft does
not call them Windows Certified [verified]. Kernel drivers signed only by their
vendor (cross-signed) lose trust under Microsoft's 2026 kernel policy on
Windows 11 24H2 and later; the policy was still being revised in October 2026
[verified, research/chip_vendors.md]. Recommendation:

- Attestation-signed packages are rejected unless an administrator sets the
  machine policy value `HKLM\SOFTWARE\Policies\DriverManager\AllowAttestationSigned`
  to REG_DWORD 1. Absent or any other value means no. When allowed, they
  always carry a warning.
- The value lives in `UpdatePolicy` (section 8.4), and the app shows it
  read-only in Settings. The helper reads it itself at job start and never
  takes it from the job, so same-user code cannot widen the signature policy.
- Vendor-only and cross-signed packages are always rejected.

**D9. Managed PCs.** Group Policy or MDM can exclude drivers from Windows Update,
point the PC at WSUS, block Windows Update internet locations, or restrict
device installation. Installing drivers there would work around the
organization's policy. Recommendation: report-only mode, with the banner
"Driver updates on this PC are managed by your organization". No override in
v1. Detection reads registry policy values only (section 8). The helper
re-reads them at job start and blocks every install on a managed PC (section
12.1 step 1), so the rule does not depend on the unelevated app.

**D10. Install location.** An elevating helper in a user-writable folder is a
privilege-escalation hole: replace the binary or plant a DLL next to it
[verified, research/tauri_rust.md]. Recommendation: ship only a per-machine MSI
that installs into Program Files. Release builds launch the helper only from
under `%ProgramFiles%`, with an admin-only ACL, and (after D11) with a valid
signature from our certificate. Debug builds skip these checks only when
`DM_UNSAFE_DEV_HELPER=1` is set.

**D11. Code signing.** SmartScreen and the helper self-check both need an
Authenticode code-signing certificate. Recommendation: obtain one (OV, EV, or
Azure Artifact Signing) before Phase 5. Until then builds are unsigned and for
development only.

**D12. Windows Update may replace what we install.** Windows Update can later
install a driver that outranks ours, or deliver its own choice automatically
[verified, research/ranking.md]. Recommendation: detect it on the next scan
(history says we installed X, the device now uses Y) and tell the user. Never
change Windows Update driver policy.

**D13. Toolchain on this machine.** Phase 2 needs Rust stable 1.92 or later and
Visual Studio 2022 Build Tools with the C++ workload and a Windows SDK. Neither
is installed. Recommendation: install both with winget (section 22), with your
permission. Both are large downloads, and Build Tools needs elevation.

**D14. Privacy.** A WUA scan sends device and OS data to Microsoft. OEM and
NVIDIA lookups send model, platform or device IDs to those vendors. The exact
payloads are [unverified]. Recommendation: a first-run notice lists what each
enabled source receives (section 9.11); searches stay off until the user
accepts it (`Settings.privacy_notice_accepted`); each source can be turned off;
the app sends no telemetry of its own.

**D15. Non-x64 hosts.** v1 targets x64. On an ARM64 PC the x64 build runs under
emulation and would see x64 packages that do not fit. Recommendation: detect
the native architecture with `IsWow64Process2` and run read-only (inventory
only) when it is not x64.

**D16. Extension INFs and software components.** Extension INFs do not compete
on rank; Windows picks among them by date, then version [verified,
research/ranking.md]. Software components are separate device nodes.
Recommendation: software components are listed but not updated; extension
INFs are neither listed nor updated in v1. Screening rules out both classes
before download (section 10.2), and the INF check rejects them after
extraction (section 11.2 step 6).

**D17. Which keyboards and mice are "no driver needed".** Recommendation: a
device is `NoDriverNeeded` when its setup class is Keyboard or Mouse, it has no
problem code, and its driver INF ships with Windows (not an `oemNN.inf`).
Precision touchpads are excluded, because their OEM drivers matter; Phase 2
identifies them by the compatible ID `HID_DEVICE_UP:000D_U:0005` [unverified].
Companion-software links come from a curated table (section 9.9).

**D18. `windows` crate version.** Tauri 2.13 depends on `windows` 0.62
[verified]. Version 0.101 shipped on 2026-11-30 with breaking changes, and the
`wmi` crate requires a version below 0.63 [verified, research/enumeration.md].
Recommendation: pin 0.62 across the workspace, so the crate builds once. No
`wmi` crate: the one WMI query the app needs (the newest restore point) calls
`IWbemLocator` directly.

**D19. TypeScript bindings.** tauri-specta and specta are still release
candidates that need exact version pins [verified, research/tauri_rust.md].
Recommendation: ts-rs 12 generates the TypeScript types, and a hand-written,
complete `api.ts` wraps `invoke` (CONTRACTS.md section 18). CI fails when the
generated bindings differ from the committed ones.

**D20. Containers that carry no signature of their own.** The spec asks for "the
Authenticode signature and catalog (.cat) signature of every package". For
Windows Update and Catalog CABs, whether the outer CAB carries an Authenticode
signature is undocumented [unverified]; the WHQL-signed catalog inside is the
documented trust anchor. Recommendation:

- For INF packages, the required checks are: the catalog's signature and
  signing policy, and catalog membership of the INF and every file it
  references. The container must also match the published hash.
- If a container is Authenticode-signed, that signature must verify and match
  the source's pinned signer.
- A container without its own signature is not rejected for that reason alone.
- Vendor EXEs (D5) must always carry a valid signature from the pinned
  publisher.

**D21. Second confirmation in the elevated helper.** Same-user malware can
drive or inject into the unelevated app, so the job that reaches the helper
may not be the one the user confirmed (section 13.3). Recommendation: before
its first change in any job, the helper shows its own `TaskDialogIndirect` at
high integrity, built only from data the helper verified:

- per item, the devices, the driver (provider, version, date), the
  also-affected devices and the risk flags; a vendor installer, which has no
  INF, lists the target devices and the installer's verified signer instead
  of a driver, and a backup deletion lists the history entry whose backup it
  deletes;
- that the helper will try to create a restore point next (none in a job
  that only deletes backups), and whether the user agreed to continue if
  Windows creates no new one.

UIPI keeps medium-integrity processes from sending input to that dialog.
Cancel there ends every item as `Cancelled`, and nothing changes. The cost is
one more dialog after the UAC prompt.

## 2. Spec deviations and interpretations

| Spec says | This design | Why |
| --- | --- | --- |
| Sources in priority order: "Microsoft Update Catalog / Windows Update" first | WUA search first, Catalog for URLs, hashes and Catalog-only finds (D2); the packages already in this PC's Driver Store are a source too, ranked by Windows itself (D24, 9.12) | WUA is the only official Microsoft API; a driver already on the PC needs no download |
| "HTTPS only, official vendor domains only. Keep an allow-list in config." | Allow-list in `crates/dm-sources/allowlist.json`, parsed with `serde_json` and compiled in with `include_str!`, shown read-only in the UI; exact host match; every redirect hop re-checked | A config file in the repository is reviewable; a runtime-editable file in the user profile would let malware widen it |
| "HTTPS only" | Catalog downloads use only the two CDN hosts that answered over HTTPS; legacy `download.windowsupdate.com` links, `http` or `https`, are rewritten to `https://catalog.s.download.windowsupdate.com`; no HTTP fallback | That host failed over HTTPS [de facto, research/mscatalog_wua.md]. If Microsoft drops HTTPS there, Catalog downloads fail closed |
| "Rank candidates the way Windows does: exact Hardware ID before Compatible ID, then OS version/architecture fit, signature, date and version" | Windows' real rule through the SetupAPI oracle (D1) | The listed order is not Windows' order |
| "Check the Authenticode signature and catalog (.cat) signature of every package" | Catalog signature plus membership is mandatory; container signatures are checked when present (D20) | Outer Windows Update CAB signatures are undocumented |
| "Check the Authenticode signature and catalog (.cat) signature of every package before installing" | For `VendorInstaller` packages only the installer's Authenticode signature (pinned signer) is checked before it runs. The driver catalog inside it is not checked first, and its rank is estimated from source metadata, not checked by the oracle. **Needs your sign-off (D5).** Until then `VendorInstaller` is disabled, and NVIDIA, its only v1 user, is link-out only | A vendor installer unpacks and installs in one step, and its internal layout is undocumented (research/chip_vendors.md), so the app cannot check its contents before it runs |
| "Extract into an isolated temp directory" | Per-job directory under `%LOCALAPPDATA%\DriverManager\work`, then an admin-only copy under `%ProgramData%\DriverManager\staging` | The copy the helper installs must be out of reach of the user's processes (TOCTOU) |
| "Never execute vendor installers silently without user consent" | Extract-only runs need consent too (D5); vendor installers always run visibly, started by the helper after its own confirmation dialog (D21) | Extraction also runs vendor code |
| "Create a System Restore point before installing" | Created when Windows allows; otherwise per-job consent (D6) | Off by default on Windows 11; 24-hour reuse |
| "Support rollback (pnputil, keep the previous driver package)" | `pnputil /export-driver` before every install, kept until the user deletes the backup; the deletion is appended to history as its own entry; four rollback methods (section 12) | Windows' own backup is one level deep and not always set |
| "Ask for elevation only for the install step" | One UAC prompt per job; the helper does staging, re-verification, its own confirmation (D21), restore point, backup, install, history | These are all part of the install step and must not trust the unelevated process |
| "Report keyboards and mice as no driver needed" | Rule D17; touchpads excluded | Precision touchpads often need OEM drivers |
| "OEM support sites (Dell, HP, Lenovo, ASUS...)" | Dell and HP automated; Lenovo automated as a fragile source; ASUS, Acer, MSI, Surface link-out (D4) | No official machine-readable source for the others |
| "Chip vendors ... official endpoints only" | NVIDIA fragile and off; AMD, Intel, Realtek link-out (D3) | No official endpoints exist; downloads are behind license or CAPTCHA gates |
| "the `windows` crate for SetupAPI / CfgMgr32 / WMI" | `windows` 0.62; WMI only for the restore-point list (D18) and the memory integrity state (D28, 8.4) | Registry and SMBIOS cover system identity |
| "Packaging (MSI via Tauri bundler)" | Per-machine MSI only (D10), signed (D11) | Elevating binary must sit in an admin-only folder |

## 3. Facts the design rests on

| Fact | Status | Research note |
| --- | --- | --- |
| CfgMgr32 enumeration and device-property reads work without elevation | [verified] on Windows 11 26200; Windows 10 untested | enumeration.md Q1 |
| `DEVPKEY_Device_DriverRank` (pid 14), `DriverDate` (2), `DriverVersion` (3), `DriverInfPath` (5), `MatchingDeviceId` (8) of `{a8b865dd-2e3d-4094-ad97-e593a70c75d6}` are readable unelevated | [verified] | enumeration.md Q2, ranking.md |
| `DEVPKEY_Device_ProblemCode` is documented as INT32 but returned UINT32 | [verified], contradicts the docs | enumeration.md Q2 |
| Problem codes 1, 18, 28 mean a missing driver; 10, 31, 37, 39, 43 a failing one; 22 disabled; 52 a signature problem | [verified] | enumeration.md Q3 |
| Rank layout `0xSSGGTHHH`, lower is better; ties: newest date, then highest version | [verified] | ranking.md Q1a, Q2 |
| Under the default AllSigningEqual policy, trusted signers show `SS = 0x00` | [de facto] observed on 79 devices | ranking.md Q1b, Q5, Q6a |
| SetupAPI ranks a candidate INF for a device without elevation (`DI_ENUMSINGLEINF`, `SetupDiBuildDriverInfoList`) | [verified locally, 2026-12-13]: unelevated, the `dm-windows` oracle ranked each of 145 present devices' in-box INF exactly as the installed rank (145 of 145); privilege requirement still undocumented | ranking.md Q4a; dm-windows oracle live test |
| `SetupVerifyInfFileW` reports signer score, signer and catalog, unelevated | [verified] | enumeration.md Q4a |
| `DiInstallDriverW` stages a package and installs it on every present device it matches better; it returns TRUE even when it only staged | [verified] | verify_install.md Q3 |
| `DiRollbackDriver` keeps at most one backup, set only after a successful install | [verified] | verify_install.md Q3d |
| `pnputil /export-driver` and `/delete-driver <oem.inf> /uninstall` (Windows 10 1607 and later; `DiUninstallDriverW` needs 1703) | [verified] | verify_install.md Q2a, Q3e |
| System Protection is off by default on Windows 11; Windows reuses a point from the last 24 hours | [verified] | verify_install.md Q4c, Q4e |
| Whether `SRSetRestorePointW` needs elevation | [unverified]; the design assumes it does | verify_install.md risks |
| `WinVerifyTrust` with `WINTRUST_ACTION_GENERIC_VERIFY_V2`; catalog membership through `CryptCATAdminCalcHashFromFileHandle2` and `WTD_CHOICE_CATALOG` | [verified] | verify_install.md Q1 |
| EKU `1.3.6.1.4.1.311.10.3.5` marks WHQL; `1.3.6.1.4.1.311.10.3.5.1` marks attestation signing | [verified] | verify_install.md Q1, chip_vendors.md |
| Cross-signed kernel drivers lose trust under the 2026 kernel policy | [verified], policy still being revised | chip_vendors.md |
| WUA search works for standard users; Download needs Administrators or Power Users; Install needs Administrators | [verified] by documentation; filtered admin tokens untested | mscatalog_wua.md Q4, Q5 |
| WUA returns no driver version; the version comes from the INF | [verified] | mscatalog_wua.md Q5 |
| A WUA search with `ssWindowsUpdate`, without registering the Microsoft Update service, returns driver updates for this PC | [verified locally, 2026-12-10]: `IsInstalled=0 and Type='Driver' and IsHidden=0` returned 1 update in 38 s (an MSI firmware update, class Firmware); no service was registered | PHASE3_PLAN.md 1; mscatalog_wua.md Q5b |
| The Catalog has no API; `Search.aspx`, `ScopedViewInline.aspx` and `DownloadDialog.aspx` behave as described in section 9.2 | [de facto]; page shapes [verified locally, 2026-12-10], kept as parser fixtures in `crates/dm-sources/tests/fixtures/catalog/` | PHASE3_PLAN.md 1; mscatalog_wua.md Q2 |
| A Catalog search for a plain `VEN&DEV` ID is capped at 1000 rows ("1 - 25 of 1000 (page 1 of 40)") | [verified locally, 2026-12-10]; so capped lists are split by OS label (D22, 9.2) | PHASE3_PLAN.md 1 |
| `DownloadDialog.aspx` (POST) answers 200 with `downloadInformation[0].files[j].url`, `.digest` (base64 SHA-1), `.sha256` (base64 SHA-256) and `.fileName` | [verified locally, 2026-12-10], URL on `catalog.s.download.windowsupdate.com` | PHASE3_PLAN.md 1; mscatalog_wua.md Q2c |
| `files[j].sha256` equals the downloaded file's SHA-256 | [unverified]: never compared with a downloaded file. Phase 4 checks it against a downloaded CAB before relying on it | mscatalog_wua.md Q2c, risks |
| `catalog.s.download.windowsupdate.com` and `catalog.sf.dl.delivery.mp.microsoft.com` serve over HTTPS | [de facto] | mscatalog_wua.md Q2d |
| A WUA update ID resolves through the Catalog's `DownloadDialog.aspx` | No [verified locally, one PC, 2026-12-10]: 10 of 10 driver update IDs from the Windows Update history, and the 1 pending one, got HTTP 302 to `ErrorInline.aspx`. The same Realtek driver version (1168.26.50.2025) is public under 282 other Catalog IDs, none equal to Windows Update's. WUA results are therefore `WindowsUpdateOnly` (9.2), and the hardware-ID search finds the public packages | PHASE3_PLAN.md 1 |
| `DEVPKEY_Device_GenericDriverInstalled` (pid 18 of `{a8b865dd-...}`) is readable unelevated; absent means not generic | [verified locally, 2026-12-11]: on this PC 22 of 184 present devices report it true, the rest do not have it | dm-windows live tests |
| Memory integrity running state: WMI `Win32_DeviceGuard.SecurityServicesRunning`, `CI\State\HVCIEnabled` and `NtQuerySystemInformation(SystemCodeIntegrityInformation)` are readable unelevated and agree | [verified locally, 2026-12-11] (all three say running on this PC); Windows 10 untested | D28; dm-windows `hvci` live test |
| A standard user can build a device's compatible-driver list from the Driver Store (`DI_FLAGSEX_SEARCH_PUBLISHED_INFS`) and stop it with `SetupDiCancelDriverInfoSearch` | [verified locally, 2026-12-13] unelevated with a filtered admin token; a standard-user account was not tested. 195 of 195 devices with a driver got a list with the installed node at the recorded rank (median 26 ms cold, 7-8 ms warm); a cancel from another thread ended 166 of 198 running builds with `ERROR_CANCELLED` | D24; dm-windows live tests |
| `IUpdateSearcher::BeginSearch` accepts an empty completion callback | No [verified locally, 2026-12-13]: `E_POINTER` (0x80004003); a callback object is needed. A search started right after an aborted one took 116 s instead of 32 s | dm-windows WUA live tests |
| Dell `CatalogIndexPC.cab` on `downloads.dell.com` carries an Authenticode-in-CAB signature block, signer CN=Dell Technologies Inc. | [verified] block and signer seen in the header; [unverified] that it validates (no full CAB fetched); Dell documents a signature only for DriverPackCatalog.cab | oem_sources.md DELL-1, DELL-4 |
| `dl.dell.com` returns 403 to non-browser clients | [verified] | oem_sources.md DELL-1, ALLOW-1 |
| HP reference files at `hpia.hpcloud.hp.com/ref/<platform>/<platform>_64_<10.0 or 11.0>.<osver>.cab` | [verified] by HP's guide; contents not inspected | oem_sources.md HP |
| Lenovo `https://download.lenovo.com/catalog/<MT>_Win11.xml` is unsigned; the URL pattern is undocumented | [de facto] | oem_sources.md LEN |
| NVIDIA `AjaxDriverService` is undocumented | [de facto] | chip_vendors.md |
| AMD Referer/EULA gate, Intel license gate, Realtek CAPTCHA | [verified] | chip_vendors.md |
| Tauri 2.13 needs Rust 1.92 and uses `windows` 0.62 | [verified] | tauri_rust.md Q1, Q6 |
| An elevated sidecar started through plugin-shell fails with error 740; `ShellExecuteExW` with `runas` works | [de facto], assembled from Tauri source and Microsoft docs | tauri_rust.md Q3 |
| `ShellExecuteExW` fails with `ERROR_CANCELLED` when the user declines UAC | [unverified] | tauri_rust.md risks |
| `GetNamedPipeServerProcessId` works from the client end of a pipe | [unverified] | verify_install.md risks |
| The `cab` 0.6 crate decodes MSZIP and LZX but not Quantum | [verified] | verify_install.md Q5e |

## 4. Process model and privilege boundary

```mermaid
flowchart LR
  subgraph Session["User session, medium integrity"]
    UI["WebView2 UI<br/>React + TypeScript"]
    APP["driver-manager.exe<br/>Tauri core, asInvoker"]
    EXT["Vendor extractor<br/>Job Object, unelevated, consent only"]
  end
  subgraph Elevated["High integrity"]
    HELPER["dm-helper.exe<br/>requireAdministrator, one job, then exits"]
    VINST["Vendor installer<br/>visible, own UI, from an admin-only copy"]
  end
  NET[("Allow-listed HTTPS hosts")]
  LAD[("%LOCALAPPDATA%\DriverManager<br/>per-user")]
  PD[("%ProgramData%\DriverManager<br/>admin-only writes")]
  WIN[("Windows: PnP, driver store,<br/>System Restore")]
  UI -- "typed IPC: invoke, Channel" --> APP
  APP -- "HTTPS, allow-list on every hop" --> NET
  APP --> LAD
  APP -- "ShellExecuteExW runas, one UAC prompt per job" --> HELPER
  HELPER -- "named pipe client" --> APP
  APP -- "CreateProcess in a Job Object" --> EXT
  HELPER -- "after its dialog, restore point and backup (12.6)" --> VINST
  HELPER --> PD
  HELPER --> WIN
  APP -. "read-only" .-> PD
  APP -. "read-only: CfgMgr32, SetupAPI, WUA search" .-> WIN
```

### 4.1 Who does what

| Work | Process | Reason |
| --- | --- | --- |
| Device enumeration, properties, INF signature status | app | Read-only APIs that work unelevated |
| WUA search | app, on a COM worker thread | Search works for standard users |
| Catalog and OEM metadata, downloads | app | Network only; no privilege needed |
| Hash, Authenticode and catalog pre-check | app | Rejects bad packages before any UAC prompt. The helper repeats 11.2 steps 6 to 10 on its own copy; steps 1 to 5 need the container and run only in the app |
| CAB extraction for the pre-check and ranking | app | Into the per-job work directory |
| Vendor EXE extraction (`ExtractedInf`) | app, as a child process in a Job Object | Extract-only vendor code never runs elevated |
| Ranking oracle | app | Read-only SetupAPI calls |
| Plans and dry runs | app | Nothing changes |
| Copy into staging, re-verify, re-rank, own confirmation dialog (D21) | helper | The admin-only copy is what gets installed, and the user sees what the helper will really do |
| Restore point, backup export, install, rollback, package removal, backup deletion | helper | Need administrator rights |
| Vendor installer (`VendorInstaller`, Phase 5) | helper | It starts the installer visibly from an admin-only copy, only after its own checks, its dialog, the restore point and the backup (12.6) |
| History append | helper | The audit trail must not be writable by the user's processes |

### 4.2 Launching the helper

1. The app creates the pipe `\\.\pipe\DriverManager-<uuid v4>` with
   `PIPE_ACCESS_DUPLEX`, `FILE_FLAG_FIRST_PIPE_INSTANCE` and
   `FILE_FLAG_OVERLAPPED`, in message mode with `PIPE_REJECT_REMOTE_CLIENTS`,
   and `nMaxInstances = 1`. Its explicit DACL grants only `BUILTIN\Administrators`
   the rights `FILE_READ_DATA`, `FILE_WRITE_DATA`, `FILE_READ_ATTRIBUTES`,
   `FILE_WRITE_ATTRIBUTES` and `SYNCHRONIZE`. It never grants
   `FILE_GENERIC_WRITE`, because that includes `FILE_CREATE_PIPE_INSTANCE`. An
   `OWNER RIGHTS` (S-1-3-4) entry with no rights removes the owner's implicit
   `WRITE_DAC`. Only elevated processes can connect, which also works when an
   administrator answers the UAC prompt for a standard user. The exact minimal
   right set is [unverified] and gets a Phase 4 test.
2. The app resolves the helper with `app.path().resolve_external_bin("dm-helper")`
   (Tauri 2.13 or later). Release builds check that the path lies under
   `%ProgramFiles%` and that the file's ACL denies writes to non-admins (D10).
3. On a dedicated thread, after
   `CoInitializeEx(COINIT_APARTMENTTHREADED + COINIT_DISABLE_OLE1DDE)`, the app
   calls `ShellExecuteExW` with verb `runas`, the absolute path, the arguments
   `--pipe <name> --nonce <128-bit hex> --parent-pid <pid>`, and the flags
   `SEE_MASK_NOCLOSEPROCESS` and `SEE_MASK_NOASYNC`. A failure with
   `ERROR_CANCELLED` [unverified] becomes `ElevationDenied`. The helper is never
   started through the Tauri shell plugin, where `CreateProcess` fails with
   error 740.
4. The app waits on `ConnectNamedPipe` for up to 5 minutes, so the user has
   time to read the UAC prompt. It then requires
   `GetNamedPipeClientProcessId(pipe) == GetProcessId(hProcess)`. Holding
   `hProcess` open keeps the PID from being reused.
5. The helper hardens itself before doing anything else (section 4.3), then
   opens the pipe with `CreateFileW(name, FILE_READ_DATA | FILE_WRITE_DATA |
   FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | SYNCHRONIZE /*0x00100183*/, 0,
   NULL, OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, NULL)`,
   never `GENERIC_READ` or `GENERIC_WRITE`. Those map to rights the pipe's DACL
   does not grant, so the open would fail with `ERROR_ACCESS_DENIED`. The
   identification level means the app cannot impersonate the helper's token.
   A client handle starts in byte-read mode, so the helper then calls
   `SetNamedPipeHandleState(PIPE_READMODE_MESSAGE)`. The Phase 4 test covers
   both calls. The helper checks that `GetNamedPipeServerProcessId`
   [unverified from the client end] equals `--parent-pid` and that this
   process's image is `driver-manager.exe` in the helper's own directory.
6. The handshake and the job follow CONTRACTS.md section 17. The job travels
   only over the pipe, as one `ToHelper::Job` message of at most
   `MAX_MESSAGE_BYTES` (16 MiB). The app serializes the job and checks its size
   before it launches the helper. A larger job fails before the UAC prompt with
   `InvalidInput` ("Too many files; install fewer items at once.").

The nonce guards against stale or accidental connections only. It is not a
secret from same-user code: an unelevated process can often read an elevated
process's command line [unverified]. The real control is that the helper
decides everything from its own checks and shows the user what it will change
before it changes anything (D21, section 13).

### 4.3 Helper hardening

- Load-time imports: the whole workspace links the C runtime statically
  (`.cargo/config.toml`, section 6), and `crates/dm-helper/build.rs` adds
  `println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");`. The helper
  therefore imports no `VCRUNTIME*.dll`. That `/DEPENDENTLOADFLAG` limits an
  EXE's own static imports to System32 is [unverified for an EXE's own
  imports]; the design relies on the dynamic loading in the next bullet. CI
  fails if `dumpbin /dependents dm-helper.exe` lists `VCRUNTIME*.dll` or any
  DLL outside a reviewed System32 list.
- Every DLL the helper calls that is not in KnownDLLs is reached only through
  `LoadLibraryExW(<GetSystemDirectoryW>\<name>.dll,
  LOAD_LIBRARY_SEARCH_SYSTEM32)` plus `GetProcAddress`, never through
  `windows` crate bindings: `wintrust`, `crypt32`, `newdev`, `srclient`,
  `cabinet`, and any other DLL section 12 uses that is not in KnownDLLs. The
  `dm-windows` code that the helper links follows the same rule.
- `TaskDialogIndirect` (D21) needs version 6 of `comctl32.dll`, which the
  helper manifest must request. How that side-by-side load combines with the
  rules above is [unverified; Phase 4 test].
- The first statements in `main` call
  `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`. They then exit
  unless `GetModuleFileNameW` lies under
  `SHGetKnownFolderPath(FOLDERID_ProgramFiles)`, in a folder whose DACL grants
  write only to SYSTEM, Administrators or TrustedInstaller (D10).
- `pnputil` starts as `GetSystemDirectoryW()` + `\pnputil.exe`, never by bare
  name.
- RedirectionGuard on, through `SetProcessMitigationPolicy`.
- Before use, the helper validates every object it opens under
  `%ProgramData%\DriverManager`: the root, `staging`, `vendor`, `backups`,
  `backups\<id>`, `logs`, `logs\helper` and `history.jsonl`. Each is opened
  with `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS`, and
  `FILE_ATTRIBUTE_REPARSE_POINT` means refuse. The owner must be SYSTEM or
  `BUILTIN\Administrators`. No ACE may grant `FILE_WRITE_DATA`,
  `FILE_APPEND_DATA`, `FILE_ADD_SUBDIRECTORY`, `FILE_DELETE_CHILD`, `DELETE`,
  `WRITE_DAC` or `WRITE_OWNER` to any SID other than SYSTEM or Administrators.
  Any failure is `HelperFailed`, and the UI explains how to remove the folder.
  The MSI recreates a folder that fails these checks (section 18).
- Inputs are schema-checked: relative paths (no `..`, root, drive, colon,
  control characters), file counts and sizes. `JobId` and `HistoryId` must be
  lowercase UUID v4:
  `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`. A
  `DeviceId` must name a present devnode (`CM_Locate_DevNodeW` succeeds).
  `source_dir` must pass the rules in section 12.1 step 1. Anything else
  rejects the job.
- The helper never builds a path it writes to or deletes from a field it
  received. It names its staging, vendor and backup directories with its own
  UUIDs and item indexes; `job_id` is a log field only.
- The helper refuses jobs whose protocol version differs from its own. Version
  2 added `HelperJob.language`: the helper shows its dialogs and writes its
  outcome texts in the app's language (section 19).
- x86_64 build only; driver install APIs fail under WOW64.
- One job per process; the helper exits after sending the result.

### 4.4 What the boundary protects

| Attacker | Can | Cannot |
| --- | --- | --- |
| A compromised web page inside the webview | Call allowed commands with IDs from backend state | Pass URLs, paths or INF names; open non-allow-listed links |
| Same-user malware | Drive or inject into the app like the user can; delete per-user files; send the helper a job the user never confirmed | Install anything the helper's own dialog did not show (D21), or that fails 11.2 steps 6 to 10; widen the signature policy, which is an HKLM policy value the helper reads itself (D8) |
| A malicious or compromised download host | Serve any bytes | Pass hash, signature, catalog and ranking checks; choose where a download is written, because the app names every file itself (11.1) |

## 5. Module diagram and crates

```mermaid
flowchart TB
  ui["ui/<br/>React + TypeScript, generated bindings, api.ts"]
  tauri["src-tauri<br/>driver-manager.exe: commands, AppState, capabilities"]
  pipeline["dm-pipeline<br/>inventory, search, matching, plans, jobs, helper client"]
  sources["dm-sources<br/>DriverSource impls, allow-list, links<br/>fragile/ = undocumented endpoints"]
  net["dm-net<br/>allow-listed HTTPS client, downloads"]
  win["dm-windows<br/>CfgMgr32, SetupAPI, WinTrust, WUA,<br/>restore, install, pipes, elevation"]
  core["dm-core<br/>types, traits, rank rule, errors"]
  helper["dm-helper<br/>dm-helper.exe, elevated executor"]
  ui --> tauri
  tauri --> pipeline
  tauri --> win
  tauri --> core
  pipeline --> sources
  pipeline --> net
  pipeline --> core
  sources --> net
  sources --> win
  sources --> core
  net --> core
  win --> core
  helper --> win
  helper --> core
```

| Crate | Kind | Responsibility | Rules |
| --- | --- | --- | --- |
| `dm-core` | lib | Domain types, IPC contracts, traits (`DriverSource` with its `SearchSink`, `HardwareInventory`, `WindowsUpdateAgent`, `DriverStoreSearch`, `PackageVerifier`, `RankingOracle`, `RestorePoints`, `DriverInstaller`, `HelperLauncher`, `VendorExtractor`), the PnP selection rule, search coverage and no-driver reasons (`search` module), error mapping | `#![forbid(unsafe_code)]`, no I/O, no OS dependencies. CONTRACTS.md is its source |
| `dm-net` | lib | `reqwest` client that enforces HTTPS and the allow-list on every hop, size caps, timeouts, streaming SHA-256, resumable downloads, conditional-GET cache | No `unsafe` |
| `dm-windows` | lib | All Win32 FFI: CfgMgr32 enumeration, property decoder, in-box driver kinds (D31), memory integrity (D28), SetupAPI oracle, Driver Store list and INF signature, WinVerifyTrust and catalogs, WUA COM, System Restore, install and rollback, `pnputil` wrapper, named pipes, elevation, Job Objects, registry and SMBIOS, ACL checks | The only crate with `unsafe`; every `unsafe` block carries a `// SAFETY:` comment. `cfg(windows)` |
| `dm-sources` | lib | One `DriverSource` per source, the compiled-in allow-list, link tables. `fragile/` holds every undocumented endpoint (Catalog, NVIDIA, Lenovo) | Sources receive an allow-list-enforcing client and a `PackageVerifier`; the WUA and Driver Store sources receive the `WindowsUpdateAgent` and `DriverStoreSearch` traits, so they do not depend on how `dm-windows` implements them. Sources build URLs from device data only with the patterns given in section 9, each with its evidence tag. Every value is checked against its expected shape before use (an HP platform ID is 4 hex digits, a Lenovo machine type 4 letters or digits, an NVIDIA `pfid`/`osID` a decimal number from the lookup table) and percent-encoded |
| `dm-pipeline` | lib | Inventory and status, search fan-out, de-duplication, matching and explanations, plans and fingerprints, jobs (download, verify, extract, rank, run the helper), history reading, settings, cache | Platform access only through `dm-core` traits, including `HelperLauncher` (starts the helper for one `HelperJob`, streams the `FromHelper` events, honours cancellation, returns a `HelperResult`) and `VendorExtractor` (runs one signed EXE with fixed arguments into an empty directory, with a timeout). It is testable with fakes and has no direct dependency on `dm-windows`; it reaches it only through `dm-sources` (diagram above) |
| `dm-helper` | bin | The elevated executor: hardening, pipe session, staging copy, verification, its own confirmation dialog (D21), restore point, backup, install, vendor installers, rollback, backup deletion, history append | Its own Cargo package with a `requireAdministrator` manifest embedded by `embed-resource` 3 |
| `src-tauri` | bin | `driver-manager.exe`: Tauri builder, commands, state, logging, capabilities. The composition root: it builds the `dm-windows` implementations of the `dm-core` traits and hands them to `dm-pipeline` | Commands are thin: validate, call `dm-pipeline`, map errors |
| `ui` | npm | React app | Talks to the backend only through `ui/src/ipc/api.ts` |

The helper cannot be a second binary of `src-tauri`, because `tauri-build`
links its resources and manifest into every target of that package [verified,
research/tauri_rust.md]. The main app keeps the default `asInvoker` manifest.

## 6. Repository layout and workspace manifest

```text
driver-manager/
  Cargo.toml                 workspace manifest (below)
  Cargo.lock                 committed
  rust-toolchain.toml
  .cargo/config.toml         ts-rs export settings (CONTRACTS.md section 2); static CRT (below)
  docs/
    SPEC.md  ARCHITECTURE.md  CONTRACTS.md
    research/*.md
  scripts/
    build-helper.ps1         builds dm-helper, copies it to src-tauri/binaries
  crates/
    dm-core/      src/{lib,ids,version,rank,system,device,signature,candidate,plan,
                       job,history,settings,error,source,platform,ipc,helper_proto}.rs
                  tests/contracts.rs
    dm-net/       src/{lib,client,policy,download,cache}.rs
    dm-windows/   src/{lib,cfgmgr,devprop,inventory,setupapi,oracle,wintrust,catalog,
                       wua,restore,install,pnputil,pipe,elevate,jobobject,sysinfo,
                       policy,acl,shell}.rs
    dm-sources/   allowlist.json
                  src/{lib,registry,allowlist,windows_update,driver_store,offer_history,dell,hp,links}.rs
                  src/fragile/{mod,ms_catalog,nvidia,lenovo}.rs
                  tests/fixtures/   saved responses for parser tests
    dm-pipeline/  src/{lib,inventory,status,search,dedupe,matching,explain,plan,
                       jobs,extract,helper_client,history,settings}.rs
    dm-helper/    build.rs (manifest, /DEPENDENTLOADFLAG)  dm-helper.manifest
                  src/{main,hardening,session,dialog,stage,verify,install,vendor,
                       rollback,history}.rs
  src-tauri/
    Cargo.toml  build.rs  tauri.conf.json
    capabilities/main.json
    binaries/                dm-helper-x86_64-pc-windows-msvc.exe (built, not committed)
    src/{main,lib,commands,state,logging}.rs
  ui/
    package.json  vite.config.ts  tsconfig.json  index.html
    src/main.tsx  src/App.tsx
    src/ipc/api.ts
    src/bindings/            generated by ts-rs, committed
    src/views/{Devices,DeviceDetail,ConfirmPlan,Progress,History,Log,Settings}.tsx
    src/components/
```

Each source file name above is a plan for Phase 2 to 5, not a promise of the
final split.

The listing below is the full planned workspace manifest. Cargo 1.100 warns about
workspace dependencies that no member uses (`cargo::unused_workspace_dependencies`), so
the real `Cargo.toml` declares only what the built phases use and keeps the other entries
as comments marked with the phase that adds them.

```toml
# Cargo.toml (workspace root)
[workspace]
resolver = "3"
# Phase 2 members. Phase 3 adds "crates/dm-net" and "crates/dm-sources";
# Phase 4 adds "crates/dm-helper".
members = [
    "crates/dm-core",
    "crates/dm-windows",
    "crates/dm-pipeline",
    "src-tauri",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.92"
publish = false

[workspace.dependencies]
dm-core = { path = "crates/dm-core" }
dm-net = { path = "crates/dm-net" }
dm-windows = { path = "crates/dm-windows" }
dm-sources = { path = "crates/dm-sources" }
dm-pipeline = { path = "crates/dm-pipeline" }

tauri = "2.13"
tauri-build = "2.8"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time", "fs", "io-util"] }
reqwest = { version = "0.13", default-features = false, features = ["native-tls", "charset", "json", "stream", "system-proxy"] }
futures-util = "0.3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
async-trait = "0.1"
ts-rs = "12"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
tracing-appender = "0.2"
sha2 = "0.11"
hex = "0.4"
uuid = { version = "1", features = ["v4"] }
time = { version = "0.3", features = ["formatting", "parsing", "macros"] }
url = "2"
roxmltree = "0.21"
scraper = "0.29"        # dm-sources::fragile only
cab = "0.6"
embed-resource = "3"
windows = { version = "0.62", features = [
    "Win32_Foundation",
    "Win32_Devices_DeviceAndDriverInstallation",
    "Win32_Devices_Properties",
    "Win32_Security",
    "Win32_Security_Authorization",          # inferred from module paths
    "Win32_Security_Cryptography",
    "Win32_Security_Cryptography_Catalog",
    "Win32_Security_Cryptography_Sip",
    "Win32_Security_WinTrust",
    "Win32_Storage_FileSystem",              # inferred
    "Win32_System_Com",
    "Win32_System_Diagnostics_Debug",
    "Win32_System_IO",                       # inferred
    "Win32_System_JobObjects",               # inferred
    "Win32_System_LibraryLoader",            # inferred
    "Win32_System_Ole",
    "Win32_System_Pipes",                    # inferred
    "Win32_System_Registry",
    "Win32_System_Restore",
    "Win32_System_SystemInformation",
    "Win32_System_Threading",
    "Win32_System_UpdateAgent",
    "Win32_System_Variant",
    "Win32_System_Wmi",
    "Win32_UI_Controls",                     # inferred (TaskDialogIndirect, D21)
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",          # inferred (TASKDIALOGCONFIG, D21)
] }

[profile.release]
lto = true
codegen-units = 1
panic = "abort"
```

```toml
# rust-toolchain.toml
[toolchain]
channel = "stable"        # Phase 2 was built and tested with 1.100.1 (MSRV 1.92)
profile = "minimal"
components = ["rustfmt", "clippy"]
targets = ["x86_64-pc-windows-msvc"]
```

```toml
# .cargo/config.toml, in addition to the ts-rs settings in CONTRACTS.md section 2
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

Notes on the pins:

- `members` lists only crates that exist, because Cargo loads every member
  manifest. Phase 2: `crates/dm-core`, `crates/dm-windows`,
  `crates/dm-pipeline`, `src-tauri`. Phase 3 adds `crates/dm-net` and
  `crates/dm-sources`. Phase 4 adds `crates/dm-helper`.
- Every member manifest sets `publish.workspace = true` under `[package]`.
  Members inherit `[workspace.package]` keys only when they opt in, so
  without it `publish = false` would not apply to them.
- `reqwest` uses `native-tls` (SChannel), so the Windows certificate store and
  corporate TLS inspection roots apply, and the build needs no NASM. HTTP/2 is
  left out by not enabling reqwest's `http2` feature. In 0.13, `native-tls`
  already includes ALPN (`native-tls-no-alpn` would turn it off). HTTP/1.1 is
  enough. `https_only(true)` and a minimum of TLS 1.2 are set on the client.
- `tokio`'s `io-util` feature provides `AsyncWriteExt::write_all`, which
  streams downloads into `.part` files through `tokio::fs::File`.
- No `toml` or `base64` crate. The allow-list is JSON, parsed with
  `serde_json`. The Catalog's base64 digests go through a small decoder in
  `dm-sources::fragile::ms_catalog` (standard alphabet, padding required, unit
  tests).
- `.cargo/config.toml` links the C runtime statically for the whole
  workspace, so `dm-helper.exe` imports no `VCRUNTIME140.dll` (section 4.3).
- Feature names marked "inferred" come from module paths and are
  [unverified] for 0.62. Phase 2 fixes any that do not exist.
- `panic = "abort"` in release: a panic in the helper must never leave a
  half-finished state unlogged; the panic hook writes the log line first.

## 7. Sequence flows

### 7.1 Scan

```mermaid
sequenceDiagram
  participant UI
  participant App as src-tauri + dm-pipeline
  participant Win as dm-windows
  UI->>App: scan_devices(options)
  App->>Win: system_info() [spawn_blocking]
  Win-->>App: SystemInfo (registry, SMBIOS, policy, memory integrity)
  App->>Win: devices(options) [spawn_blocking]
  Win-->>App: Vec<Device> (CfgMgr32 + properties, in-box kind)
  App->>Win: INF signature status, cached per INF
  App->>App: status per device (Unknown, MissingDriver, NoDriverNeeded), driver warnings (D29)
  App-->>UI: InventorySnapshot (every device "not searched")
```

### 7.2 Search

```mermaid
sequenceDiagram
  participant UI
  participant P as dm-pipeline
  participant S as DriverSource (each enabled, applicable)
  participant C as Catalog adapter (fragile)
  UI->>P: search_updates(request, channel)
  P->>P: search policy and device priority order (17)
  par each source, with its own budget (17)
    P-->>UI: SourceStarted
    P->>S: search(query with devices and budget, sink)
    loop each device, in priority order, until the budget runs out
      S-->>P: sink.device_done(drafts, coverage)
      opt S is Windows Update and the Catalog source is on
        P->>C: resolve_package(source_key), metadata only
        C-->>P: Ok(Some(package)), Ok(None) or Err
      end
      P->>P: de-duplicate, pre-screen, explain, no-driver reason
      P-->>UI: DeviceUpdated (status, check state, best candidate, no-driver reason)
    end
    S-->>P: SearchOutcome (stopped or complete, data as of)
    P-->>UI: SourceFinished(report with coverage)
  end
  P-->>UI: SearchSummary
```

`search_updates` returns `InvalidInput` until the user has accepted the
first-run privacy notice (D14). The fan-out leaves out `NoDriverNeeded`
devices (D17), so they never get candidates. It also applies the search policy
for drivers that ship with Windows (D31, 9.2) and the skip list of section 17.

Results stream per device, not per source (D37). Each source hands a device to
the pipeline as soon as it is done with it, and the UI gets a `DeviceUpdated`
for it at once; a device can get one per source. Each device shows how far the
search got (`CheckState`): "not checked yet" until a source reaches it,
"search incomplete" when a source did not finish for it, and a final answer
only when every planned source did. A source whose budget runs out keeps what
it delivered; the devices it did not reach stay "not checked yet", never "no
driver".

When a WUA device result arrives, `dm-pipeline` asks the Catalog adapter to
`resolve_package` each WUA draft by its update ID (`source_key`). The lookup
fetches metadata only, the file URL and digests, so it is part of the search.
The download comes later, in a job (7.3). A WUA draft with no public Catalog
entry, or every WUA draft while the Catalog source is off, becomes
`WindowsUpdateOnly` (9.2). The prototype found no public entry for any WUA
result on this PC (section 3), so most WUA results end as `WindowsUpdateOnly`;
the Catalog's own hardware-ID search finds the public packages.

### 7.3 Plan, dry run and execute

```mermaid
sequenceDiagram
  participant UI
  participant P as dm-pipeline
  participant H as dm-helper (elevated)
  UI->>P: plan_install(candidates, dry_run)
  P-->>UI: InstallPlan (items, also_affected, risks, restore point state, fingerprint)
  UI->>P: execute_plan(confirmation, channel)
  P->>P: check plan id, fingerprint, acknowledged risks, restore-point consent
  P-->>UI: Started (job id, dry run)
  loop each item
    P-->>UI: Downloading, Verifying, Extracting, VerifyingCatalog, Ranking
    P->>P: download, hash, signature, catalog, oracle on every present device
    alt dry run
      P-->>UI: ItemDone(WouldInstall(report) or Blocked)
    else more devices affected than the plan showed
      P-->>UI: ItemDone(Blocked: PlanChanged)
    end
  end
  opt dry run
    P->>P: update stored candidates (verdict, signature), recompute device status
  end
  opt not a dry run and at least one item passed
    P->>P: serialize the job, check it fits MAX_MESSAGE_BYTES
    P-->>UI: AwaitingElevation
    P->>H: ShellExecuteExW runas, pipe handshake, Job
    H->>H: validate orders, re-read policy
    H-->>P: Staging
    H->>H: stage, verify, rank on every present device
    H->>H: own confirmation dialog (D21), where Cancel ends every item
    H-->>P: CreatingRestorePoint, BackingUp, Installing, Finalizing
    H-->>P: Result (outcomes, restore point)
  end
  P-->>UI: JobSummary
```

The plan is built from source metadata, before anything downloads, so the user
confirms before large downloads start. Its `also_affected` list is
conservative: every present device whose hardware or compatible IDs appear in
the package's published ID list. After download, the oracle gives the exact
set. If that set contains a device the plan did not show, the item stops with
`PlanChanged` before any UAC prompt, and the user re-plans. The helper checks
the same rule again on its own copy (section 12.1 step 4), because a device
can arrive while the UAC prompt waits.

An install plan (`PlanRequest.dry_run == false`) accepts only candidates that
`DriverCandidate::is_installable()`: offers that this app can download and
install, so never a `WindowsUpdateOnly` one (9.2). A dry-run plan accepts
candidates that `is_installable()` or `is_checkable()`. Anything else fails
with `InvalidInput`. A checkable candidate is a to-be-confirmed one that a dry
run can confirm, so never a `VendorInstaller` or `WindowsUpdateOnly` one. The
device detail gives each checkable candidate a "Check" button, which makes a
dry-run plan for it. The UI places checkboxes and Check buttons with
`isInstallable` and `isCheckable` from `api.ts`, which mirror the Rust
methods; the backend still enforces this rule. `PlanItem::install_method` is
never `WindowsUpdateOnly`.

A candidate can still have no package when a job starts: a Catalog search
result, or a WUA result whose lookup failed during the search. The job
resolves it before download (9.2). If a WUA result then has no public
download, its item ends `Skipped`, and the candidate becomes
`WindowsUpdateOnly`.

A dry run is the same job with `dry_run = true`. It downloads, verifies,
extracts and ranks, and never starts the helper. Each item reports `Blocked`
or `WouldInstall(DryRunReport)`: the exact devices, the also-affected devices,
the oracle verdict and the verified signature. After the dry run the backend
updates the stored `DriverCandidate` (its `verdict`, and its `signature` from
the report) and recomputes the device status. The UI refreshes the device
detail after the job. A candidate the oracle confirms becomes an offer.

`JobEvent::Started` is always the first event of a job. It carries the
`JobId`, so the Progress view's Cancel button can call `cancel_job`.

Vendor installers (Phase 5, section 12.6) follow the same flow, with two
differences. The app runs 11.2 steps 1 to 4 on the EXE, because there is no
INF to check or rank. The helper copies the EXE, checks its signature again,
shows its dialog, creates the restore point, exports the previous drivers and
only then starts the installer visibly.

### 7.4 Rollback

```mermaid
sequenceDiagram
  participant UI
  participant P as dm-pipeline
  participant H as dm-helper
  UI->>P: plan_rollback(history_id, dry_run)
  P->>P: read history.jsonl, current driver of the device, other devices on the package
  P-->>UI: InstallPlan (kind Rollback, from and to snapshots, also_affected and risks for method 3)
  UI->>P: execute_plan(confirmation, channel)
  P->>H: Job with RollbackOrder(history_id, device, also_affected, acknowledged_risks)
  H->>H: look up its own history entry, reject a device that is not the entry's, re-check the devices on the package
  H->>H: own confirmation dialog (D21)
  H->>H: try methods in order (section 12.4), append an entry per device moved
  H-->>P: Result
  P-->>UI: JobSummary
```

Deleting a backup (Phase 5) takes the same path: `plan_delete_backup(history_id)`
builds a plan with one `DeleteBackup` item, and `execute_plan` sends a
`DeleteBackupOrder`. So the deletion gets the confirmation dialog, the UAC
prompt and the helper's own dialog (section 12.4).

So do **Remove driver** and **Reinstall driver** on a device: `plan_remove` and
`plan_reinstall` build a plan with one `Remove` or `Reinstall` item, and
`execute_plan` sends a `RemoveOrder` or `ReinstallOrder` (section 12.7).

## 8. Hardware detection

Phase 2, with two Phase 3 additions: the in-box driver kinds (D31) and the
memory integrity state (D28). Everything here runs unelevated.

### 8.1 Enumeration

- `CM_Get_Device_ID_List_SizeW` and `CM_Get_Device_ID_ListW` with
  `CM_GETIDLIST_FILTER_PRESENT` (0x100), retried while the call returns
  `CR_BUFFER_SMALL` (26). With `ScanOptions::include_not_present`, the filter
  is dropped and `DevNodeState::present` tells them apart.
- `CM_Locate_DevNodeW` with `CM_LOCATE_DEVNODE_NORMAL` (0), or with
  `CM_LOCATE_DEVNODE_PHANTOM` (1) when `include_not_present` is set. Then
  `CM_Get_DevNode_PropertyW` with two-call sizing for each property.
  `DevNodeState::present` comes from `DEVPKEY_Device_IsPresent` (BOOLEAN,
  enumeration.md Q2-ispresent).
- `CR_NO_SUCH_VALUE` (37) maps to "absent" (`None`). `CR_NO_SUCH_DEVNODE` (13)
  and `CR_INVALID_DEVNODE` (5) mean "left during the scan" only in a
  present-only scan; the device is skipped and logged. So is a device that
  reports not present in a present-only scan.
- Signature checks are single-flight: concurrent scans share one pass over the
  uncached INFs.
- One decoder checks the `DEVPROPTYPE` of every value: STRING 0x12,
  STRING_LIST 0x2012, GUID 0xD, FILETIME 0x10, UINT32 0x7, INT32 0x6,
  BOOLEAN 0x11, NTSTATUS 0x18 [value from devpropdef.h; unverified until
  checked against windows-sys]. A type mismatch yields "absent" and a warning,
  never a panic. `ProblemCode` accepts INT32 and UINT32. `ProblemStatus`
  accepts NTSTATUS, INT32 and UINT32, stored bit-for-bit in
  `problem_status: Option<u32>`.
- Hidden devices (`DN_NO_SHOW_IN_DM`; 28 present devices on the Phase 2 test
  PC) are scanned and kept, with `DevNodeState::hidden` set. The UI hides them
  by default behind a "Show hidden devices" switch, as Device Manager does
  (decision of 2026-12-10).

### 8.2 Properties per device

| Field (CONTRACTS.md section 7) | Source |
| --- | --- |
| `id` | Device instance ID |
| `name` | `FriendlyName`, else `DeviceDesc`, else `BusReportedDeviceDesc`, else `DriverDesc`, else the instance ID |
| `hardware_ids`, `compatible_ids` | `DEVPKEY_Device_HardwareIds`, `DEVPKEY_Device_CompatibleIds`, in device order |
| `class_name`, `class_guid`, `category` | `DEVPKEY_Device_Class`, `DEVPKEY_Device_ClassGuid`; `DeviceCategory::from_class_name` |
| `class_description` | `SetupDiGetClassDescriptionW` on `class_guid`, once per class; `None` if it fails, and the group heading then shows `class_name` |
| `manufacturer`, `location`, `parent` | `DEVPKEY_Device_Manufacturer`, `DEVPKEY_Device_LocationInfo`, `DEVPKEY_Device_Parent` |
| `state` | `DEVPKEY_Device_DevNodeStatus`; `ProblemCode` and `ProblemStatus` only when `DN_HAS_PROBLEM` (0x400) is set; `hidden` from `DN_NO_SHOW_IN_DM` (0x40000000); `raw_device_ok` from `DEVPKEY_Device_Capabilities` & `CM_DEVCAP_RAWDEVICEOK` (0x40). Disconnected devices carry no problem code, where Device Manager shows code 45 |
| `driver.inf_name`, `inf_section`, `version`, `date`, `provider`, `description` | `DriverInfPath`, `DriverInfSection`, `DriverVersion`, `DriverDate` (FILETIME), `DriverProvider`, `DriverDesc` |
| `driver.matching_device_id`, `driver.rank` | `MatchingDeviceId`, `DriverRank` |
| `driver.inbox` | `None` for an `oem<N>.inf`; else one of three kinds (D31, `InboxKind::classify`): `BasicDisplay` when the INF is `display.inf` or the section is `MSBDA` (Microsoft Basic Display Adapter, matched on `PCI\CC_0300` and `PCI\CC_0301`); `Generic` when `DEVPKEY_Device_GenericDriverInstalled` (BOOLEAN, pid 18) is true, or the matched ID is one of the device's compatible IDs; `DeviceSpecific` when the matched ID is one of its hardware IDs. Without a matched ID the rank's match type decides (compatible-ID types are generic). With no evidence at all the driver is called device-specific, never generic. Read at every scan: cumulative updates can remove in-box drivers. D31 named three separate fields; one field with three kinds says the same and cannot contradict itself |
| `driver.signature` | `SetupVerifyInfFileW` on `%windir%\INF\<inf_name>`, once per INF, cached by name and file time; TRUE with a signer score and FALSE with `0xE0000241` or `0xE0000242` (Authenticode-signed) are both decoded. A check that ran and failed is `Unsigned` (no signature; an unusable catalog on an `oem<N>.inf`) or `Untrusted` (broken or untrusted signature, including NTSTATUS `0xC000A000`); `Unknown` means only that the check could not run (I/O, INF syntax, revocation or provider errors) and is not cached. An in-box INF whose named catalog is missing (`0x80092003`) is looked up by file hash in the system catalog database (`CryptCATAdmin*`, then `WinVerifyTrust` with `WTD_CHOICE_CATALOG`). An `oem<N>.inf` is never reported as `Inbox`, even with `SIGNERSCORE_INBOX`: its tier comes from the catalog EKUs. Unreadable EKUs give the weaker tier, `Attestation` |

`Win32_PnPSignedDriver` (about 5 seconds per query) stays out of the scan; it is
a diagnostics fallback only.

### 8.3 Device status before any search

- `MissingDriver`: problem code 1, 18 or 28, no driver on a device that
  does not run without one, or Microsoft Basic Display (`InboxKind::BasicDisplay`,
  D31): it gives limited resolution and no acceleration, so the device lacks its
  real driver.
- `NoDriverNeeded`: rule D17, and devices that run without a driver: no driver,
  the raw-mode capability `CM_DEVCAP_RAWDEVICEOK` (0x40) set in
  `DEVPKEY_Device_Capabilities` (`DevNodeState::raw_device_ok`), and no problem
  code. Windows starts a device without a function driver only when its bus
  driver allows raw mode. The capability is read, not inferred, so a
  disconnected raw device also needs no driver, and a device whose driver
  properties cannot be read is not hidden as "no driver needed". Phase 2 added
  this case (2026-12-10): the test PC has three such devices (two Bluetooth
  services and an Intel tile device), which Windows reports as working; the
  first rule showed them as missing a driver.
- `Unknown`: everything else until a search runs. Section 10.6 sets the rest.
- Problem codes 10, 31, 37, 39, 43 (failing driver) and 52 (signature problem)
  show as a warning on the device, whatever its badge.
- Problem code 22 (disabled): never updated, shown as disabled.
- D17 counts any driver that ships with Windows (`InstalledDriver::inbox` is
  `Some`), whichever of the three kinds it is.
- Driver warnings (D29, `DeviceView::driver_warnings`, computed at scan time by
  `installed_driver_warnings`): on Windows 11 24H2 and later and Windows Server
  2025 (build 26100 and later, `OsInfo::has_2026_driver_policy`), a third-party
  driver whose catalog is not signed by Microsoft (`SignatureKind::Untrusted`,
  which covers vendor-only and cross-signed catalogs, or `Unsigned`) gets the note
  "May stop loading under Windows' 2026 driver policy, if it includes a kernel
  driver." Never on Windows 10. Attestation-signed catalogs get no note until a lab
  test shows otherwise (V-10). The app does not read whether the package holds a
  kernel-mode driver, so the note says "if". No alarm styling and no counts (D40);
  the app never removes or disables anything.
- Firmware-class devices are listed and never updated (non-goal).
- Software components (setup class `SoftwareComponent`) are listed and never
  updated (D16).

### 8.4 System identity and policy

- Identity comes from the BIOS values under
  `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (`SystemManufacturer`,
  `SystemProductName`, `SystemSKU`, `SystemFamily`, `SystemVersion`,
  `BaseBoardManufacturer`, `BaseBoardProduct`, `BIOSVersion`, `BIOSReleaseDate`)
  [de facto names], read with `RegGetValueW`.
- They are checked against SMBIOS structures 1 (system), 2 (baseboard) and 3
  (chassis) from `GetSystemFirmwareTable('RSMB')`. SMBIOS wins on conflict, and
  the conflict is logged. The chassis type gives `FormFactor`. Placeholder
  strings such as "To Be Filled By O.E.M." count as absent from either source.
- `OemVendor` comes from the manufacturer string. The raw strings are kept, so
  vendor keys can be recomputed when matching rules change.
- OS: build number and UBR from the registry; the product name is derived from
  the build (builds 22000 and later are Windows 11); a "Windows Server" product
  name is kept unchanged. Native architecture comes from `IsWow64Process2`
  (`pNativeMachine`, D15), resolved at run time because it exists only from
  Windows 10 1709; on older builds `GetNativeSystemInfo` gives the same answer. Process architecture is the
  build target: `cfg!(target_arch = "x86_64")` gives `Arch::X64`, since
  section 4.3 builds x86_64 only.
- `UpdatePolicy` reads, without writing anything:
  - `HKLM\Software\Policies\Microsoft\Windows\WindowsUpdate`:
    `ExcludeWUDriversInQualityUpdate`, `WUServer`,
    `DoNotConnectToWindowsUpdateInternetLocations`,
    `SetPolicyDrivenUpdateSourceForDriverUpdates`;
  - `HKLM\Software\Microsoft\PolicyManager\current\device\Update\ExcludeWUDriversInQualityUpdate`
    (MDM, Update CSP). Checked in Phase 2: the path documented on Learn,
    `PolicyManager\default\Update\ExcludeWUDriversInQualityUpdate`
    (https://learn.microsoft.com/en-us/windows/deployment/update/waas-configure-wufb),
    is a key that holds the policy's metadata and default, not the setting in
    force, so it is not read. That `current\device` holds the value in force on
    an MDM-enrolled PC is [unverified]: the development PC is not enrolled;
  - `HKLM\Software\Policies\Microsoft\Windows\WindowsUpdate\AU\UseWUServer`;
  - `HKLM\Software\Policies\Microsoft\Windows\DriverSearching\SearchOrderConfig`
    (policy "Specify search order for device driver source locations",
    DeviceSetup.admx: 1 always, 2 only if needed, 0 never). Where Windows
    stores the non-policy "Device installation settings" choice is
    [unverified] (research/mscatalog_wua.md Q6a); it is not read;
  - device installation restrictions under
    `HKLM\Software\Policies\Microsoft\Windows\DeviceInstall\Restrictions`: one of
    the "Prevent installation" values `DenyDeviceIDs`, `DenyDeviceClasses`,
    `DenyInstanceIDs`, `DenyRemovableDevices` or `DenyUnspecified` is REG_DWORD 1
    [verified against DeviceInstallation.admx, Windows 11 build 26200]. The
    "Allow" values restrict nothing on their own and are not read;
  - `HKLM\SOFTWARE\Policies\DriverManager\AllowAttestationSigned`: REG_DWORD 1
    allows attestation-signed packages; absent or any other value does not.
    Only an administrator can set it (D8).
- Memory integrity (D28, `SystemInfo::memory_integrity`): whether
  hypervisor-protected code integrity runs now. Read at every scan, unelevated,
  because it can change between scans. The first source that answers wins:
  1. WMI `root\Microsoft\Windows\DeviceGuard`, class `Win32_DeviceGuard`:
     `SecurityServicesRunning` contains 2. The query runs on its own thread with
     its own COM apartment and gives up after 5 seconds.
  2. `HKLM\SYSTEM\CurrentControlSet\Control\CI\State\HVCIEnabled` (1 running, 0 not).
  3. `NtQuerySystemInformation(SystemCodeIntegrityInformation)`, flag
     `CODEINTEGRITY_OPTION_HVCI_KMCI_ENABLED` (0x400), linked from ntdll at run
     time.

  None answers: `Unknown`, never a guess, and treated as "possibly on"
  (`MemoryIntegrity::may_be_on`). The `DeviceGuard\Scenarios` registry values are
  configuration, not running state, and are not read. The log says which source
  answered. The app never changes memory integrity and never suggests turning it
  off; Phase 4 uses the state to screen packages (D28, P6).
- The backend computes `SystemInfo.managed` from `UpdatePolicy::is_managed()`
  and `SystemInfo.read_only` from the native architecture (D15), so the UI
  never re-implements these rules. On a managed PC the app is report-only
  (D9), and the helper re-reads the policy at job start (section 12.1 step 1).

## 9. Driver sources and the allow-list

### 9.1 The `DriverSource` trait

Defined in CONTRACTS.md section 14. Each source states its trust tier
(`OfficialApi`, `OfficialCatalog`, `FragileScrape`, `LinkOnly`, `LocalCopy`) and
its priority (1 Microsoft, 2 OEM, 3 chip vendor, 4 a copy already on this PC). A
source:

- decides cheaply whether it applies to this PC (`applies_to`), for example
  Dell only on Dell systems;
- searches the devices it is given, in the given priority order, within its
  `Budget` (`search`, D37). It hands each device's `CandidateDraft`s and its
  `SourceCoverage` to a `SearchSink` as soon as it is done with that device, so
  results stream per device. When the budget runs out it stops and returns
  `SearchOutcome::stopped`; what it delivered stays, and the devices it did not
  reach are "not checked yet". `SourceQuery::deeper` asks for "search deeper"
  (D22). A draft the source already knows cannot apply (`screened_out`) is
  still delivered, as evidence for `NoDriverReason` (D30);
- resolves a download location for results that had none at search time
  (`resolve_package`). While the Catalog source is on, `dm-pipeline` calls
  the Catalog adapter's `resolve_package` for each Windows Update result
  during the search, right after the WUA search (metadata only, 9.2). A job
  resolves any other result without a package, such as a Catalog search
  result or a WUA result whose lookup failed, before download (Phase 4). The
  method returns `Result<Option<PackageRef>, SourceError>`; `Ok(None)`, the
  default, means the source has no public download for that result. That is
  not an error and is never retried;
- returns official vendor pages for devices it cannot check (`links`).

Sources get an HTTP client that already enforces the allow-list, so a source
bug cannot reach other hosts. Each search also records freshness (D39): the
time of the data and, where the source publishes one, its metadata version
(`FreshnessRecord`). When a source's data is older than what the app saw
before, the results are still shown, and the source report warns
(`SourceReport::metadata_went_back`). Each candidate carries "data as of". Everything that depends on an undocumented
endpoint or HTML lives in `dm-sources::fragile` (the Catalog, NVIDIA and
Lenovo). Its candidates carry `TrustTier::FragileScrape` and
`RiskFlag::FragileSource`, and the UI labels them "from an undocumented
source".

### 9.2 Microsoft

**Windows Update Agent (official, Phase 3).**

- Behind the `dm-core` trait `WindowsUpdateAgent` (CONTRACTS.md section 15),
  implemented in `dm-windows`. `CoCreateInstance` of the UpdateSession CLSID
  `{4CB43D7F-7EEE-4906-8698-60DA1C38F2FE}` on a dedicated thread with COM
  initialized; `SetClientApplicationID("Driver Manager")`.
- Two searches (D34): criteria `IsInstalled=0 and Type='Driver' and IsHidden=0
  and BrowseOnly=0` for the drivers Windows Update would install by itself,
  and the same with `BrowseOnly=1` for optional ones (`WuaQuery::criteria`).
  Optional offers are shown as "Optional update from Windows Update".
- `IUpdateSearcher::BeginSearch`, with `ISearchJob::RequestAbort` when the
  budget runs out or the user cancels (D37). The budget is measured, not the
  old 5-minute timeout (17); the prototype's search took 38 s on this PC, and
  the `dm-windows` live test 32 s (`BrowseOnly=0`, 1 offer) and 25 s
  (`BrowseOnly=1`, 0 offers). An abort is not free: the search started right
  after an aborted one took 116 s [verified locally, 2026-12-13]. `BeginSearch`
  refuses an empty completion callback with `E_POINTER`, so `dm-windows` passes
  a do-nothing `ISearchCompletedCallback` and polls `ISearchJob::IsCompleted`.
- `ServerSelection` is `ssWindowsUpdate` (2). It returns drivers without
  registering the Microsoft Update service [verified locally, 2026-12-10,
  section 3]. On a PC that uses WSUS it is `ssDefault`, and the app is
  report-only anyway (D9).
- Retry with backoff on `0x80248001` (data store in use [unverified meaning])
  and `0x8024402D`. The `WindowsUpdateAgent` implementation retries (3
  attempts, 2 s then 6 s, within the budget); callers do not.
- Each `IUpdate` is cast to `IWindowsDriverUpdate`. Results join devices
  through `IWindowsDriverUpdate4::WindowsDriverUpdateEntries`, falling back to
  `DriverHardwareID`; each entry is one `WuaDriverOffer` (update ID, revision,
  title, hardware ID, provider, manufacturer, model, class, date, browse-only).
  Mapped fields: provider, class (the draft's `inf_class`), `DriverVerDate`,
  `BrowseOnly` (the draft's `optional`).
- WUA returns no version, so the version shows "to be confirmed" until the
  package's INF is read after download.
- The WUA search covers every device the search includes (D31).
- Offer history (D34, 18): the app keeps the update IDs WUA offered for each
  device. When a driver it offered before is no longer offered, Microsoft may
  have withdrawn it: its Catalog copy gets `RiskFlag::PossiblyWithdrawn`, is
  hidden by default (all-candidates view only, with the reason), and the
  replacement, if any, is shown. Catalog presence and a WU offer are
  independent signals; neither proves the other.
- The app never registers update services and never calls WUA Download or
  Install.

**Microsoft Update Catalog (fragile, Phase 3).** All of this is [de facto]
unless marked otherwise:

- Search: `https://www.catalog.update.microsoft.com/Search.aspx?q=<id>`, with
  backslash, ampersand and quotes percent-encoded. Results are in the table
  `ctl00_catalogBody_updateMatches`: rows `<guid>_R<n>`, cells
  `<guid>_C1_R<n>` (title) to `_C6_R<n>` (size, with `_originalSize` in bytes).
  The count is in `ctl00_catalogBody_searchDuration` ("1 - 25 of 1000 (page 1
  of 40)"). Paging uses `&p=N`, starting at 0. A search returns at most 1000
  results [verified locally, 2026-12-10].
- Query planner (D22, D41). Inputs are the device's real hardware and
  compatible IDs (8.2), never its name: the app never searches by name. The ID
  ladder (`IdLevel`): L1 the most specific hardware ID; L2 the same without
  its `REV_` part; L3 PCI `VEN&DEV`, USB `VID&PID` or
  `HDAUDIO\FUNC_01&VEN&DEV`. Class-only and vendor-only IDs (`PCI\CC_*`,
  `PCI\CC_*&DT_*`, `USB\Class_*`, `PCI\VEN_x`) are never queried. Print queue
  IDs (`USBPRINT\`, `WSDPRINT\`) come in Phase 5. The planner stops at the first
  level that yields a candidate that passes the details gate with a current
  (Windows 10 or 11) label. It goes deeper only when nothing passed, when only
  legacy-labelled candidates passed, or when the device has no driver, a
  problem code, a generic class driver or Basic Display. "Search deeper" on
  one device (`SearchRequest::search_deeper`) runs every level and partition.
- Capped lists. A capped list ("of 1000") is not the newest 1000 rows, and
  it changes from day to day (V-3). So every capped query is split by quoted
  OS labels ("Windows 11", "Windows 10", "Windows 8.1", "Windows 8", "Windows
  7", "Vista"), whatever the device's age, and never paged through. A
  partition still capped is read for its first page only: the Catalog lists
  rows by date, newest first, and checked on 2026-12-15 the first page of a
  capped "Windows 11" list started with the same newest date as the narrower,
  uncapped "version 25H2" and "version 24H2" lists of the same ID. The
  device's coverage is then `Complete` with `too_many_results`, and the UI
  says that only the newest results were read (0.1.1 called it `Partial`,
  which left Intel chipset devices "incomplete" on every search). Rows are
  de-duplicated by update GUID, then by title and size. The Products cell is
  split only after whitespace is normalised, on a comma followed by exactly
  one space.
- Label classifier (`OsLabelClass`): `current`, `smode` (collapsed into its
  twin), `legacy81` (both 8.1 labels), `legacy7`, `preVista`, `excluded`. The
  last two are never offered: `preVista`, and "... Dynamic update" products,
  which are upgrade-time publications. A "... for testing" product is ignored,
  but a package that also carries a normal product is kept. Microsoft does
  not document the labels (V-19), so the label map is a data file in
  `dm-sources`, not code. Labels never decide OS applicability; the INF does
  (D26 P1). `legacy81` and `legacy7` set `RiskFlag::BuiltForOlderWindows` (D23).
- Details: `ScopedViewInline.aspx?updateid=<GUID>` gives
  `ScopedViewHandler_titleText`, `_date`, `_version` and `_company`, and the
  architecture, languages, products, classification and hardware IDs in their
  own elements [verified locally, 2026-12-10]. Details are fetched only for rows
  that pass the label filter.
- Details gate (P0, D22, D26): before anything is downloaded, a row needs
  architecture AMD64; one of the device's IDs equal, as a whole
  case-insensitive string, to an entry of the details page's hardware ID list
  (the adapter records which ID, its type and index for the rank estimate);
  and languages "all" or matching. A row that fails becomes a `NotApplicable`
  candidate (`NotApplicableReason::DetailsGate` or `Architecture`), kept only
  as evidence. The adapter records Company, Version and date. A Company that
  is neither the system maker nor the chip vendor sets
  `NotOfferedByWindowsUpdate` and `RiskFlag::MadeForOtherMaker`, which feeds
  R9 [unverified: V-40; Company can also be a board partner].
- Download: POST `DownloadDialog.aspx` with
  `updateIDs=[{"size":0,"updateID":"<GUID>","uidInfo":"<GUID>"}]`. The response
  script holds `files[j].url`, `files[j].digest` (base64 SHA-1; matches the
  SHA-1 in the file name [de facto]) and `files[j].sha256` (base64 SHA-256)
  [unverified, see section 3]. If Phase 4 finds that `sha256` does not match
  the file, the adapter uses `digest`, which only detects corruption; the WHQL
  catalog stays the trust anchor (D20). Both digests are decoded by a small
  base64 decoder in `dm-sources::fragile::ms_catalog` (standard alphabet,
  padding required, unit tests) into lowercase hex.
- `DownloadDialog.aspx` is requested with automatic redirects off. HTTP 302
  means the update ID has no public Catalog entry (observed for an unknown
  GUID, research/mscatalog_wua.md Q2c; expected for Limit Public Disclosure
  drivers, Q3a) [de facto]. `resolve_package` then returns `Ok(None)`, and a
  WUA result becomes `WindowsUpdateOnly` (below, D2). It is not an error and
  is not retried.
- Download URLs must be on `catalog.s.download.windowsupdate.com` or
  `catalog.sf.dl.delivery.mp.microsoft.com`. A URL on
  `download.windowsupdate.com` or `www.download.windowsupdate.com`, whether
  `http` or `https`, is rewritten to `https://catalog.s.download.windowsupdate.com`
  with the same path [de facto: kbupdate, research/mscatalog_wua.md Q2d]. Any
  other `http://` URL on an allow-listed host is rewritten to `https://` on the
  same host before connecting (D36, 11.1). Any other host is rejected.
- Politeness (D22, V-21: the Catalog publishes no rate or concurrency terms):
  one request at a time by default; `Settings::catalog_concurrency` 2 is an
  opt-in. Jittered pacing. 408, 429, 5xx and the `8DDD0010` error page are
  retried with backoff, honouring `Retry-After` when present. An empty or
  short page during an incident counts as unknown (`CoverageState::Partial`),
  never as "no driver".
- Parsing is by element ID, with a size cap. Parser tests run against the
  saved responses in `crates/dm-sources/tests/fixtures/catalog/`. An
  unexpected shape fails with `SourceFormatChanged`, never with a guess.
- Parsed-result cache (D22, 18): parsed results, not HTML. Searches 48 hours
  (a device checked today or yesterday is not asked again), except for devices
  whose drivers change often (`often_updated`: graphics, audio, network,
  Bluetooth, camera, vendor system drivers), which skip it. Empty results 24
  hours to 7 days, details by update ID 7 days, inside the
  cache cap. A cached answer is marked in its `QueryRecord` and in "data as
  of". Nothing is ever installed from a cached candidate: a job queries again
  at plan time.
- Coverage: every request is a `QueryRecord` (ID level, ID, partition,
  reported total, rows, capped, cached, time) in the device's `SourceCoverage`
  and in the `SourceReport`.
- Duplicate files across OS labels are merged by SHA-256.
- If WUA did not offer the package to this PC, the candidate's `risks` include
  `NotOfferedByWindowsUpdate`; with a foreign Company, also
  `MadeForOtherMaker` (above).

**Looking up Windows Update results in the Catalog (Phase 3).** A WUA result
carries no download URL. When a WUA device result arrives, `dm-pipeline` asks the
Catalog adapter to `resolve_package` each WUA draft by its update ID
(`source_key`), as section 7.2 shows. That is one `DownloadDialog.aspx` POST
per update ID on `www.catalog.update.microsoft.com`, cached and rate-limited
like the other Catalog requests. It fetches metadata only (file URL and
digests), so it is part of the Phase 3 search; downloading the file stays in
Phase 4. Catalog search results, found through `Search.aspx`, are public
entries, so they are still resolved at download time (Phase 4). For a WUA
draft:

- `Ok(Some(package))`: the draft gets that package and stays `InfPackage`.
- `Ok(None)` (HTTP 302: no public Catalog entry), or the Microsoft Update
  Catalog source is turned off: the candidate gets
  `InstallMethod::WindowsUpdateOnly`. It keeps `package: None` and its
  estimated verdict. It gets a `Source` reason: Windows Update has this driver
  for this PC, but there is no public download, so install it from Settings >
  Windows Update. When the Catalog source is turned off, the reason adds that
  turning the source on may let the app download it.
- An error (network or format): the draft keeps `package: None` and
  `InfPackage`. A job resolves it again before download (Phase 4). If that
  returns `Ok(None)`, the item ends `Skipped` with the same text, and the
  stored candidate's install method becomes `WindowsUpdateOnly`.

A `WindowsUpdateOnly` candidate whose verdict is an offer still sets "Update
available", because an update exists, and can be the best candidate (10.5,
10.6). The device detail shows it as "available through Windows Update", with
the instruction. It has no checkbox and no Check button: it is never
installable or checkable (7.3).

The Phase 3 prototype settled the ID question (section 3): on this PC every WUA
driver update ID got HTTP 302, and the same driver was public under other
Catalog IDs. So most WUA results become `WindowsUpdateOnly`, and the Catalog's
hardware-ID search finds the public packages. When the two describe the same
driver at the same Windows rank, the WU-offered one is preferred (10.5, D34).

### 9.3 Dell (Phase 5)

- Index: `https://downloads.dell.com/catalog/CatalogIndexPC.cab`, an
  Authenticode-signed CAB [signature block seen; validation unverified, see
  section 3]. The CAB's Authenticode signature must verify and be pinned to
  "Dell Technologies Inc." before it is extracted.
- Key: `SystemSKU` as the candidate `systemID` [unverified: only community
  posts tie the two, oem_sources.md DELL-7], falling back to the model name,
  which Dell recommends [verified]; mappings are many-to-many.
- The path from the index to per-model catalogs, and whether those carry
  SHA-256 (`hash`/`hashAlgorithm`) or only MD5, are [unverified]. MD5 is a
  corruption check only.
- Whether per-platform catalog CABs are signed like the index is
  [unverified]. A platform CAB that is unsigned or fails verification is
  rejected (`SignatureUntrusted`), and no Dell candidates come from it.
- Packages are DUP EXEs. `/s /drivers=<dir>` extracts drivers where the package
  supports it (D5). Dell exit codes: 0 success, 2 reboot required,
  3 same or older version (skip), 4 and 5 errors.
- `dl.dell.com` is not used: it returns 403 to non-browser clients.

### 9.4 HP (Phase 5)

- Key: the 4-hex-digit platform ID from `BaseBoardProduct`, lowercased for
  the reference path (for example `8a05`) [verified, oem_sources.md HP-2].
- Reference file:
  `https://hpia.hpcloud.hp.com/ref/<pid>/<pid>_64_<10.0 or 11.0>.<osver>.cab`,
  with `<pid>` and `osver` lowercase, for example
  `8a05/8a05_64_11.0.22h2.cab` [verified pattern]. Fallback host:
  `ftp.hp.com/pub/caps-softpaq/cmit/imagepal/ref/`.
- SoftPaq CVA files carry `SoftPaqSHA256` and `SoftPaqSHA512` but are
  unsigned, so their integrity rests on TLS. That these hash the SoftPaq EXE
  rests on the field names [unverified: no SoftPaq was hashed,
  oem_sources.md HP-3]; a mismatch fails closed (`HashMismatch`).
- The SoftPaq EXE must be signed by "HP Inc." [unverified for SoftPaq EXEs:
  this subject was seen only on HP's CABs, oem_sources.md HP-6, HP-7; Phase 5
  confirms it on a real SoftPaq].
- The XML schema inside the reference file is [unverified].
- HP's `workforceexperience.hp.com` API is undocumented and not used.

### 9.5 Lenovo (fragile, Phase 5)

- Because the catalog URL is undocumented, the whole Lenovo adapter lives in
  `dm-sources::fragile::lenovo` (`src/fragile/lenovo.rs`). Lenovo candidates
  carry `TrustTier::FragileScrape` and `RiskFlag::FragileSource`, and the UI
  labels them "from an undocumented source" (9.1). The source is on by
  default; D4 asks whether it should start off.
- Key: the machine type, the first 4 characters of `SystemProductName`
  [unverified rule].
- Catalog: `https://download.lenovo.com/catalog/<MT>_Win11.xml`, falling back
  to `_Win10` [de facto URL]. It is unsigned; trust rests on TLS and the host
  allow-list.
- Each descriptor's SHA-256 must equal the catalog's `<checksum type='sha256'>`
  for it [de facto: matched 12 of 12, oem_sources.md LEN-1]. The descriptor's
  installer `<CRC>` (a 64-hex SHA-256 [de facto: established by testing
  readmes; Lenovo publishes no schema, LEN-2]) and `<Size>` are both checked on
  the package EXE.
- The package EXE must be signed by "Lenovo" [unverified: this subject was
  seen only in descriptor XML-DSig certificates, oem_sources.md LEN-3; Phase 5
  confirms the Authenticode subject on a real package].
- `<ExtractCommand>` is parsed and never executed as text. It is accepted only
  if the first token equals the descriptor's file name and the remaining
  tokens, compared case-insensitively, are exactly `/VERYSILENT`,
  `/DIR=%PACKAGEPATH%` and `/EXTRACT="YES"`. The app then builds its own
  command line, `"<verified absolute path>" /VERYSILENT /DIR="<new empty dir>"
  /EXTRACT="YES"`, and passes the verified path as `lpApplicationName`. Any
  other form: link-out only.
- Optionally, the descriptor's XML-DSig is verified against CN=Lenovo,
  O=Lenovo, accepting expired certificates, because many have expired and
  XML-DSig carries no timestamp (oem_sources.md LEN-3).
- BIOS and firmware package types are excluded.

### 9.6 Link-out OEMs (D4)

ASUS, Acer, MSI and Microsoft Surface (`SourceId::Asus`, `Acer`, `Msi`,
`Surface`) return `LinkDraft`s to their support pages only. Phase 5 adds each
URL to the table after checking it on the vendor's site; none is guessed in
advance.

### 9.7 NVIDIA (fragile, off by default, Phase 5)

- Lookup: GET
  `https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=<pfid>&osID=<57 for Windows 10 x64, 135 for Windows 11>&dch=1&numberOfResults=1&languageCode=1033`
  [de facto: TinyNvidiaUpdateChecker, nvidia-update]. `pfid` and `osID` come
  from `https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3`
  and `?TypeID=4` [de facto]; the adapter requests no other path on that host.
  The `deviceID` parameter is [unverified] (a few live calls, no
  documentation, no open-source user) and is not used. The response is
  schema-checked, and unknown shapes fail closed.
- Downloads come only from `us.download.nvidia.com` and
  `international.download.nvidia.com` [verified]. NVIDIA publishes no hashes.
- The installer's Authenticode signer must be "NVIDIA Corporation" (CN and O;
  other subject fields vary) [unverified for the installer: subject seen on
  installed NVIDIA binaries on this machine, chip_vendors.md nvidia-signer].
- Install method: `VendorInstaller`, visible, with consent, through the helper
  (12.6). Until you sign off the section 2 deviation (D5), `VendorInstaller` is
  disabled, and NVIDIA results are link-out only.
- On `Portable` and `AllInOne` systems, NVIDIA's notebook guidance applies: the
  candidate's `risks` include `ReplacesOemDriver`, and it is never
  auto-selected (section 10.5).
- NVIDIA's `IsWHQL` flag is ignored; only the verified signature counts.

### 9.8 AMD, Intel, Realtek (link-out, D3)

Each (`SourceId::Amd`, `Intel`, `Realtek`) returns a `LinkDraft` to its
official driver page. The app never sends a spoofed `Referer`, never accepts a
license for the user and never touches a CAPTCHA. Intel publishes SHA-512
hashes on its pages; a later version may let the user verify a file they
downloaded themselves.

### 9.9 Companion software

Keyboards and mice that need no driver (D17) may show a link to their vendor's
companion software. The table is keyed by USB or Bluetooth vendor ID and
starts empty in Phase 2. Phase 5 adds entries only for vendor pages checked at
that time. Links open through `open_link(LinkId)`, which re-reads the URL from
backend state and re-checks the allow-list. Companion hosts belong to no
source, so their allow-list rows have no `SourceId` (`AllowedHost.source` is
`None`).

### 9.10 Allow-list

Exact host names, HTTPS on port 443 only, no wildcards. Each host is allowed
for named purposes only: metadata, download or link-out. A redirect is
followed only if the new URL passes the same check. The user can turn sources
off, which removes their hosts, but cannot add hosts.

The Source column gives the `SourceId` (CONTRACTS.md section 3).

| Host | Source | Purpose | Status | Phase |
| --- | --- | --- | --- | --- |
| `www.catalog.update.microsoft.com` | `MicrosoftUpdateCatalog` | metadata | [de facto] | 3 |
| `catalog.s.download.windowsupdate.com` | `MicrosoftUpdateCatalog` | download | [de facto] | 4 |
| `catalog.sf.dl.delivery.mp.microsoft.com` | `MicrosoftUpdateCatalog` | download | [de facto] | 4 |
| `downloads.dell.com` | `Dell` | metadata, download | [verified] | 5 |
| `hpia.hpcloud.hp.com` | `Hp` | metadata | [verified] | 5 |
| `ftp.hp.com` | `Hp` | metadata, download | [verified] | 5 |
| `download.lenovo.com` | `Lenovo` | metadata, download | [verified] host, [de facto] catalog path | 5 |
| `gfwsl.geforce.com` | `Nvidia` | metadata | [de facto] | 5 |
| `www.nvidia.com` | `Nvidia` | metadata (`/Download/API/lookupValueSearch.aspx` only), link-out | [verified] host; [de facto] metadata path | 5 |
| `us.download.nvidia.com` | `Nvidia` | download | [verified] | 5 |
| `international.download.nvidia.com` | `Nvidia` | download | [verified] | 5 |
| `www.dell.com`, `www.hp.com` | `Dell`, `Hp` | link-out | [verified] | 5 |
| `www.asus.com` | `Asus` | link-out | [verified] host; page paths checked in Phase 5 | 5 |
| `www.acer.com`, `www.msi.com` | `Acer`, `Msi` | link-out | [unverified]: the sites timed out or returned 403 during research (oem_sources.md ACER-1, MSI-1); Phase 5 confirms each page in a browser | 5 |
| `www.microsoft.com` | `Surface` | link-out | [verified] | 5 |
| `www.amd.com`, `www.intel.com`, `www.realtek.com` | `Amd`, `Intel`, `Realtek` | link-out | [verified] | 5 |

Companion-software hosts (9.9) are added as link-out rows with no source, one
per vendor page checked in Phase 5.

Deliberately excluded:

- `download.windowsupdate.com`: HTTPS failed there; links are rewritten instead.
- `dl.dell.com`: returns 403 to non-browser clients.
- `drivers.amd.com`: download needs the EULA `Referer`.
- `downloadmirror.intel.com`: license gate.
- Realtek download hosts: CAPTCHA.
- `workforceexperience.hp.com`: undocumented format.
- `ftp.ext.hp.com`, `dlcdnets.asus.com`: only partly verified, and not needed.
- Every mirror, forum and file-sharing site, always.

Windows Update itself needs no entry: WUA does its own networking, and the app
only searches through it. The local sources (9.12) need none either: they send
nothing anywhere.

### 9.11 What each source receives (D14)

The first-run notice and `SourceInfo.sends` use this table. It states only
what the sections above say each source receives.

| Source | Receives |
| --- | --- |
| `WindowsUpdate` | Device and OS data, sent by WUA itself; the exact payload is [unverified] (D14) |
| `MicrosoftUpdateCatalog` | The hardware and compatible IDs of the devices searched (ID ladder levels L1 to L3, never class-only or vendor-only IDs, never device names), quoted OS labels for capped lists, the update IDs of the rows whose details are read, and the update ID of every Windows Update result during each search (9.2) |
| `Dell` | Requests for its catalog index, the catalog for this PC's model, and the chosen packages (9.3) |
| `Hp` | The platform ID and the Windows version, in the reference-file path (9.4) |
| `Lenovo` | The machine type and the Windows version, in the catalog path (9.5) |
| `Nvidia` | The GPU's `pfid` and the OS's `osID`, in the lookup (9.7) |
| `Asus`, `Acer`, `Msi`, `Surface`, `Amd`, `Intel`, `Realtek` | Nothing from the app. The browser opens their page only when the user clicks a link (9.6, 9.8) |
| `DriverStore`, `WindowsOld`, `LocalFolder` | Nothing: they read this PC only (9.12) |

### 9.12 Copies already on this PC (D24)

Three sources read packages that are already on the PC. They send nothing
anywhere (`SourceId::is_local`), have priority 4 and trust tier `LocalCopy`,
and their candidates have `InstallMethod::LocalPackage` with `package: None`.

- **`DriverStore` (Phase 3, on by default).** Behind the `dm-core` trait
  `DriverStoreSearch`, implemented in `dm-windows`. For one device it builds
  the compatible-driver list from the published INFs
  (`SetupDiBuildDriverInfoList` with `DI_FLAGSEX_SEARCH_PUBLISHED_INFS` and
  `DI_FLAGSEX_ALLOWEXCLUDEDDRVS`, so `ExcludeFromSelect` and bad nodes stay in
  the list) and the in-box INFs, unprivileged, and returns it best first by the Windows rule
  (`StoreDriver`: INF path, section, description, provider, manufacturer,
  version, date, rank, matched ID, installed, excluded, signature). The rank
  is Windows' own, so the verdict is definitive (`CandidateDraft::windows_rank`).
  It never calls `DIF_SELECTBESTCOMPATDRV`. The search covers devices with no
  driver, a problem code, Basic Display or a generic driver; the node in use
  is listed too, as a rollback target. `StoreDriver::excluded` means
  `DNF_BAD_DRIVER` only: `ExcludeFromSelect` (`DNF_EXCLUDEFROMLIST`) hides a
  node from manual selection, yet Windows installs such nodes automatically
  (127 of 195 installed nodes on this PC carry it). Median per device on this
  PC: 26 ms cold, 7-8 ms warm. All SetupAPI work runs on one dedicated thread; no
  `HDEVINFO` is shared between threads; a watchdog calls
  `SetupDiCancelDriverInfoSearch` when the budget runs out (D37). An
  unelevated process can do this [verified locally, 2026-12-13, section 3].
  Staging in the Driver Store proves only that Windows trusted
  the package, vendor signatures included, so D8 and every pre-screen still
  apply: in Phase 4 the package files are copied into the job folder and run
  through 11.2 from step 6, like an extracted download. The INF path stays in
  the backend; the UI never sends it.
- **`WindowsOld` (Phase 5, off).** The previous installation's Driver Store
  while `Windows.old` exists (its lifetime is 2 to 60 days, or none after Reset
  this PC). An ID index built once in the background, never a recursive
  SetupAPI search per device. If access is denied, the app says so and never
  elevates the scan.
- **`LocalFolder` (Phase 5, off).** A folder the user chooses, or the
  `DevicePath` entries: "from a folder you chose; origin unknown". INF packages
  only, copied into the job folder before any check; nothing found there is
  ever executed. Vendor folders such as `C:\Drivers` or `C:\SWSetup` are never
  scanned on their own, because any authenticated user can change them.

## 10. Matching engine

### 10.1 Inputs

- Device: hardware and compatible IDs; installed driver with rank, date,
  version, INF name and in-box kind (D31); problem code.
- System: architecture, OS build, OEM, form factor, policy, memory integrity.
- Drafts from sources.

### 10.2 Pre-download screening

Before download, only source metadata exists, and the INF `FeatureScore` is
unknown, so the rank cannot be known for certain. Screening therefore only
rules things out, and gives each draft a provisional verdict:

1. Drafts whose `inf_class` is `Firmware`, `Extension` or
   `SoftwareComponent`: `NotApplicable` (D16, `NotApplicableReason::InfClass`).
2. Only two more things exclude before download (D22, which replaced the old
   "OS range" rule): an architecture that does not fit
   (`NotApplicableReason::Architecture`) and a never-offered Catalog label,
   pre-Vista or excluded (`OsLabel`). The Catalog details gate (P0, 9.2) turns
   a row down as `DetailsGate`. An OS label never excludes otherwise: the INF
   decides OS applicability after download (D26 P1, Phase 4). Drafts a source
   already screened out (`CandidateDraft::screened_out`) get the same verdict
   and reason. Every `NotApplicable` candidate stays in the all-candidates view
   and in the D30 evidence, never in the device list.
3. A `DriverStore` draft carries the rank Windows computed
   (`windows_rank`): `rank::verdict` decides at once, and the verdict is
   definitive, not an estimate (9.12). The remaining items apply to the other
   sources.
4. Same provider, version and date as the installed driver: `Same`.
5. The device has no driver, a missing-driver problem code, or Basic Display:
   `FillsMissing` (provisional, still ranked after download).
6. If the estimated match type and position are worse than the installed
   driver's and the date is not newer: `LowerRank` (estimated), not offered.
7. Everything else: `NeedsPackage`, labelled "to be confirmed". It is not an
   offer: it never sets "Update available" and is never the best candidate.
   The device detail shows it as "possible update, to be confirmed". If
   `DriverCandidate::is_checkable` holds, it also gets a Check button that
   makes a dry-run plan for it, and after that dry run the oracle's verdict
   replaces it (section 7.3). A dry run cannot confirm a `VendorInstaller`
   candidate (below) or a `WindowsUpdateOnly` one (9.2), so neither gets a
   Check button.

Where the source names the matched ID, the engine computes the match type and
position from the device's ID lists and shows them as `estimated_rank`, marked
as an estimate.

Labels and hiding, after the verdict:

- `RiskFlag::BuiltForOlderWindows` (D23) comes from a `legacy81` or `legacy7`
  label (and, from Phase 4 and 5, from a Win7 or Win8 OEM catalog key or an INF
  without an `NTamd64.10.0` section whose catalog has no `2:10.0` OSAttr). It is
  a label, not a gate. Such a candidate is never the best, never preselected
  and never in an "Install selected" batch. It is shown only after a per-device
  opt-in, and only when no unflagged candidate for the device passes every
  check; otherwise `hidden_by_default` puts it in the all-candidates view only.
  On Windows 11, display packages below WDDM 2.0 are never offered by default
  (Phase 4 reads the WDDM version from the INF).
- `RiskFlag::PossiblyWithdrawn` (D34, 9.2): hidden by default.
- `DriverCandidate::counts_as_update` and `can_be_best` (CONTRACTS.md section 9)
  encode these rules, so the pipeline and the UI cannot disagree.

A `VendorInstaller` candidate has no INF to rank, so its verdict is always an
estimate from source metadata, and a dry run cannot confirm it. It is offered
only when this screening gives a confident estimate: the device has no
working driver (item 5), or the source names a matched ID whose estimated
match type and position are no worse than the installed driver's, with a
newer date. That confident case gets `FillsMissing` (estimated) when the
device has no working driver, `BetterRank` (estimated) when the estimated
match is better, and otherwise `Newer` (estimated), so `Verdict::is_offer`
holds. Otherwise it stays "to be confirmed" (`NeedsPackage`) and gets no
Check button (`DriverCandidate::is_checkable` is false), because a dry run
cannot confirm it. This is part of the vendor-installer deviation in section
2 (D5).

### 10.3 The ranking oracle (definitive)

After download and extraction, for each target device and for every other
present device the package might match (unprivileged SetupAPI,
`dm-windows::oracle`):

1. `SetupDiCreateDeviceInfoList`, then `SetupDiOpenDeviceInfoW` for the device.
2. `SetupDiGetDeviceInstallParamsW`, then set `DI_ENUMSINGLEINF` (0x00010000),
   `DI_FLAGSEX_ALLOWEXCLUDEDDRVS` (0x800) and `DriverPath` to the candidate
   INF, then `SetupDiSetDeviceInstallParamsW`. `DriverPath` is
   `WCHAR[MAX_PATH]`: at most 259 characters plus the terminating NUL.
   Packages extract into short paths, and longer INF paths are rejected before
   the oracle runs.
3. `SetupDiBuildDriverInfoList(SPDIT_COMPATDRIVER)`.
4. `SetupDiEnumDriverInfoW` and `SetupDiGetDriverInstallParamsW` for each
   driver node; the best node by the Windows rule becomes the `OracleMatch`.
5. Never `DIF_SELECTBESTCOMPATDRV`: it loads class-installer DLLs into the
   app's process.

The installed driver's key comes from `DEVPKEY_Device_DriverRank`,
`DriverDate` and `DriverVersion`. Then `rank::verdict(installed, candidate)`
(CONTRACTS.md section 5) decides:

| Verdict | Meaning | Offered |
| --- | --- | --- |
| `FillsMissing` | The device has no working driver and the INF matches | yes |
| `BetterRank` | Lower rank than the installed driver | yes |
| `Newer` | Same rank; newer date, or same date and higher version | yes |
| `Same` | Same rank, date and version | no |
| `Older` | Same rank, older | no |
| `LowerRank` | Windows would not select it | no, never |
| `NotApplicable` | The package cannot serve this device here; `DriverCandidate::not_applicable` says why (D26): wrong architecture, INF class, a never-offered label, the details gate, no match, or a Phase 4 package check (P1, P3, P5) | no; all-candidates view and evidence only |
| `NeedsPackage` | Before download only: the rank is not yet known (10.2) | no; shown as "to be confirmed" |

A rank with any bit of `0xF0000000` set means unsigned to Windows; such a
candidate is rejected whatever the verdict. The installed rank was computed at
install time and could drift after OS servicing; no drift was seen on 79
devices [verified locally], and the helper runs the oracle again on its own
copy just before installing.

### 10.4 De-duplication

Drafts for the same device merge when the package SHA-256 matches, or else
when provider, version, date and matched ID all match. The merged candidate
keeps the highest-priority source and lists the others in its reasons.

### 10.5 Choosing the best candidate per device

1. Only candidates that `can_be_best` count: offered verdicts, not hidden by
   default (possibly withdrawn, D34; not applicable), not `BuiltForOlderWindows`
   (D23) and not `ReplacesOemDriver` (item 4). `NeedsPackage` candidates are
   never the best candidate. A `WindowsUpdateOnly` offer counts too (9.2): the
   update exists, even though only Windows Update can install it.
2. Order by the Windows rule (`SelectionKey::preference`).
3. Ties: source priority (Microsoft, OEM, chip vendor, local copy), then trust
   tier. So at equal Windows rank a package Windows Update offers
   (`OfficialApi`) wins over a Catalog-only one (`FragileScrape`), as D34 asks.
4. On `Portable` and `AllInOne` systems, chip-vendor candidates carry
   `ReplacesOemDriver` in their `risks` and never become the best candidate
   automatically. The user can still select them, with the extra risk
   acknowledgement. `plan_install` copies a candidate's `risks` into its plan
   item.
5. The backend also reports whether the best candidate is installable
   (`DeviceView.best_candidate_installable` and the same field in
   `DeviceUpdate`, computed with `DriverCandidate::is_installable`). The device
   list shows a checkbox, which selects the best candidate, only when it is.

### 10.6 Status badges after a search

Rules apply in this order; the first that matches sets the badge.

| Badge | Rule |
| --- | --- |
| No driver needed | Rule D17. These devices are left out of the search fan-out and never get candidates |
| Update available | At least one candidate that `counts_as_update`: an offer that is not hidden by default and not `BuiltForOlderWindows` (10.2). A `WindowsUpdateOnly` offer counts, and is shown as "available through Windows Update" without a checkbox (9.2). An optional WUA offer is shown as "Optional update from Windows Update" (D34) |
| Missing driver | Missing-driver state (8.3, including Basic Display) and no such candidate |
| Up to date | Every planned source finished for the device (`CheckState::Complete`), and it has no offered and no to-be-confirmed candidate. On a device-specific in-box driver the text is "Up to date (driver included with Windows)" (D31) |
| Unknown | No search ran yet; the search has not reached the device ("not checked yet", D37); a source did not finish for it ("search incomplete"); no enabled source covers it; or it has only to-be-confirmed (`NeedsPackage`) candidates. A dry run turns those into oracle verdicts, except `VendorInstaller` and `WindowsUpdateOnly` candidates, which no dry run can confirm (`DriverCandidate::is_checkable`, 10.2, 9.2) |

Next to the badge, each device shows how far the search got (`CheckState`):
not searched, not checked yet, left out, search incomplete, or complete. A
device on a generic class driver shows "Uses Windows' built-in class driver",
and Basic Display shows "Basic display driver: limited resolution and no
acceleration" (D31).

### 10.7 "Why this driver"

Every candidate carries `reasons`, most important first, built only from facts
the app checked. Example for a network adapter:

- Match: "Matches your device's hardware ID `PCI\VEN_8086&DEV_15F3&SUBSYS_00008086&REV_03`, its most specific ID."
- Version: "Windows ranks it better than the installed driver: a hardware-ID match beats the installed compatible-ID match."
- Version: "Dated 2024-06-01, version 2.1.4.3. Installed: 2023-05-01, version 2.1.1.0."
- Signature: "Signed by Microsoft (Windows Hardware Compatibility Publisher, WHQL)."
- Source: "Offered by Windows Update for this PC."
- Warning: "Windows will also update 1 other device: Intel Ethernet Controller I226-V."

Reasons for blocked candidates say why, for example "Windows would keep the
installed driver: it matches a more specific hardware ID."

Phase 3 adds these reasons where they apply:

- Source: "Optional update from Windows Update." (D34)
- Warning, `BuiltForOlderWindows`: "Made for Windows 7/8.1, signed by Microsoft.
  Windows Update does not offer it for this Windows version." (D23), with the
  release date and the in-box alternative.
- Warning, `PossiblyWithdrawn`: Windows Update offered this driver before and
  no longer does; Microsoft may have withdrawn it. (D34)
- Warning, `MadeForOtherMaker`: "Probably made for another maker's computers."
  (D22, R9)
- Source: "Already on this PC (Driver Store); ranked by Windows." (D24)
- Every candidate shows "data as of" with the time of its source data (D39).

### 10.8 Why no driver (D30)

When a search leaves a device that is missing its driver, or runs on a driver
that ships with Windows, without an offered candidate, the pipeline sets
`DeviceView::no_driver_reason` and `DeviceDetail::no_driver`
(`NoDriverExplanation`: the reason, whether it is provisional, whether the
search was incomplete, and the evidence). The evidence lists every candidate
found and the check that turned it down (`Rejection`, `ScreenStep`). The
device detail also shows each source's `SourceCoverage`: ID levels,
partitions, result counts and times.

| Reason | Set when | Phase |
| --- | --- | --- |
| R1 `InboxIsBest` | The device runs on a driver that ships with Windows and nothing better was found | 3 |
| R2 `NoX64Package` | Every package lacks an x64 driver (P1, P3) | 4 |
| R3 `OsExcluded` | Every package excludes this Windows. In Phase 3 provisional: only never-offered labels were found | 3 (provisional), 4 |
| R4 `DriverModelRemoved` | The packages use a driver model Windows removed (P5) | 4 |
| R5 `SignatureNotAccepted` | No package has a signature D8 accepts | 4 |
| R6 `BlockedVulnerable` | The packages are known vulnerable drivers (D27) | 4 |
| R7 `BlockedHvci` | The packages would not load with memory integrity on (D28) | 4 |
| R8 `ManagedByPolicy` | The organization manages driver updates (D9) | 4 |
| R9 `OemTargetedOnly` | Only packages probably made for another maker's computers (`MadeForOtherMaker`, [unverified] V-40) | 3 |
| R10 `VendorArchiveGone` | The vendor's archive is gone (EOL knowledge file, D36) | 5 |
| R11 `NoOfficialSource` | No official source the app uses has a driver | 3 |
| R12 `PackageDefective` or `Unidentified` | The only package is defective (P1), or the device cannot be identified (vendor ID 0000 or FFFF, or no hardware IDs) | 3 (`Unidentified`), 4 |

Every Phase 3 answer except R1 is provisional: a package check could still
change it. When any planned source did not finish for the device
(`CheckState::Partial` or `NotCheckedYet`), the answer says "search incomplete"
instead of a final answer. The wording never says that only unofficial sites
have a driver, and says plainly that the app does not use unofficial download
sites.

## 11. Download, verification and extraction

### 11.1 HTTP client (`dm-net`)

- `ClientBuilder::https_only(true)`, `native-tls` (SChannel), minimum TLS 1.2,
  system proxy, connect timeout 15 s, 60 s per attempt (connect to end of
  body), no cookies, no `Referer`, no decompression. Each source gets its own
  `NetClient` built from its rows of the allow-list
  (`AllowList::for_source`).
- Before anything is sent, the URL goes through the rewrite table (D36; data,
  so Phase 5 adds the NVIDIA rule), then the allow-list check: `https`, port
  443, no user info, exact host for the request's purpose. Link-out hosts are
  checked (`NetClient::normalize_url`) but never fetched.
- `reqwest`'s redirects are off; `dm-net` follows at most 5 hops itself, and
  each target is rewritten and checked for the same purpose (303, and 301/302
  after a POST, continue as GET). A request whose redirect is itself the
  answer uses `Request::no_redirects` and reads the 3xx and its `Location`
  (the Catalog's `DownloadDialog.aspx`, 9.2).
- Politeness per host (D22): a concurrency limit and a jittered minimum spacing
  between starts. Default 2 at once, 250-500 ms apart; the Catalog adapter
  sets `HostLimits::catalog(n)`: 1 at once (opt-in 2), 2-3 s apart.
- Retries (D22): up to 4 attempts on 408, 429, 5xx, network errors and bodies a
  request's retry check flags (the Catalog's `8DDD0010` page arrives as 200).
  Backoff 1 s doubling to 30 s with jitter, at least `Retry-After`; a
  `Retry-After` over 2 minutes ends the request instead (retriable). A retry
  also delays every other request to that host.
- Cancellation by dropping the future or `send_cancellable(request, cancel)`.
- One `net.request` span per exchange (the D37 `catalog.request` span is this
  span with `client = "catalog"`): host, path, attempt, hop, status, bytes,
  elapsed. Query strings, form values and full URLs are never logged.
- An honest User-Agent: `DriverManager/<version> (Windows)`.
- Size caps: metadata responses at most 64 MiB (checked against
  `Content-Length` and while reading), packages at most 4 GiB, and the
  `Content-Length` must not exceed the source's published size.
- Streaming SHA-256 while writing `work\<job>\<item>\package.<ext>.part`, where
  `<ext>` comes from `PackageFormat` (cab, exe, msi). The file is renamed to
  `package.<ext>` after the hash check. The app names every file itself;
  `PackageRef::file_name` is for display only and never builds a path.
  Downloads resume with `Range` only when the server supports it, and the final
  hash always covers the whole file.
- A free-space check before each download.
- Conditional GET for metadata: `dm-net` sends and returns the validators
  (`Validators`: ETag, Last-Modified; 304 is `is_not_modified`). The cache
  that stores them with the parsed results belongs to its user (D22, 18).
- Tests never touch the internet. The loopback transport (plain HTTP to
  127.0.0.1, allowed names resolved there, no proxy) exists only under
  `#[cfg(test)]` inside `dm-net`, not as a feature, so no build that links the
  crate can turn the HTTPS rule off.

### 11.2 Verification pipeline

The app runs all steps as a pre-check. The helper never sees the downloaded
container, so steps 1 to 5 run only in the app. While copying, the helper
checks each file against `InstallOrder::files` (12.1 step 2). It then runs
steps 6 to 10 again on its staged copy and decides alone. For a vendor
installer, which has no INF, it re-runs step 4 on its own copy instead, with
the vendor-installer signer pins compiled into the helper (12.6).

| Step | Check | On failure |
| --- | --- | --- |
| 1 | Transport: HTTPS, allow-list on every hop | `HostNotAllowed`, `InsecureUrl` |
| 2 | Size equals the published size, when published | `HashMismatch` |
| 3 | Published hash, strongest available (SHA-512, SHA-256, SHA-1, MD5). SHA-1 and MD5 only detect corruption; a match grants no trust | `HashMismatch` |
| 4 | Container Authenticode (EXE, MSI, signed CAB): `WinVerifyTrust` with `WINTRUST_ACTION_GENERIC_VERIFY_V2`, `WTD_UI_NONE`, `WTD_REVOKE_WHOLECHAIN`, `WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`; then the signer's CN and O must equal the source's pin. Always closed with `WTD_STATEACTION_CLOSE` | `SignatureInvalid`, `SignatureUntrusted` |
| 5 | Extraction with the path rules (11.3) | `PackageInvalid` |
| 6 | INF sanity: `Signature` is `$Windows NT$` or `$Chicago$`, parseable `DriverVer`, class not `Firmware`, `Extension` or `SoftwareComponent`, a `CatalogFile` entry (`CatalogFile.ntamd64` preferred) | `PackageInvalid` |
| 7 | Catalog signature and policy: the chain must lead to a pinned Microsoft root; EKU `1.3.6.1.4.1.311.10.3.5` gives `Whql`; `...10.3.5.1` gives `Attestation`, accepted only if the machine policy value `AllowAttestationSigned` allows it (D8; the helper reads it itself, and `SignatureKind::acceptable_for_inf` takes its argument from that policy); anything else, including vendor-only signatures, is rejected | `SignatureUntrusted` |
| 8 | Membership: the INF and every file named in its `[SourceDisksFiles]` sections (read through `SetupOpenInfFileW`) is hashed with `CryptCATAdminCalcHashFromFileHandle2` (SHA-256 context, SHA-1 for older catalogs) and checked with `WTD_CHOICE_CATALOG`: `WINTRUST_DATA.fdwRevocationChecks = WTD_REVOKE_WHOLECHAIN`; `dwProvFlags \|= WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`; `WTD_UI_NONE`; always closed with `WTD_STATEACTION_CLOSE`. `CERT_E_REVOCATION_FAILURE` maps to `SignatureUntrusted` (fail closed) | `CatalogMismatch`, `SignatureUntrusted` |
| 9 | Cross-check with `SetupVerifyInfFileW` | `SignatureUntrusted` |
| 10 | Ranking oracle (section 10.3) | `RankNotBetter` |

Notes:

- After every `WinVerifyTrust` call that returns 0 (steps 4 and 8), the
  signer certificate's chain is rebuilt with `CertGetCertificateChain` and
  `CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT` (0x40000000). The package is
  rejected if `TrustStatus.dwErrorStatus` contains `CERT_TRUST_IS_REVOKED`
  (0x4), `CERT_TRUST_REVOCATION_STATUS_UNKNOWN` (0x40) or
  `CERT_TRUST_IS_OFFLINE_REVOCATION` (0x01000000)
  (https://learn.microsoft.com/en-us/windows/win32/api/wincrypt/ns-wincrypt-cert_trust_status).
  Wintrust has registry-backed policy flags that can trust certificates when
  the revocation source is offline, so `WinVerifyTrust` alone does not
  guarantee this.
- Revocation needs network access. If revocation status cannot be fetched,
  the check fails (fail closed) with a message that says so [unverified until
  a Phase 4 test with the network disconnected passes].
- The set of pinned Microsoft root certificates is collected from real WHQL
  catalogs in Phase 4 [unverified list]. The pin is on the root and the EKU,
  not on intermediate CA names, which rotate.
- Whether `WinVerifyTrust` with `WTD_CHOICE_FILE` accepts a `.cat` file
  directly is [unverified]. Step 8 validates the catalog signature anyway,
  because a `WTD_CHOICE_CATALOG` check verifies the catalog's signer chain; the
  EKU check uses the signer chain from that call.
- Files in the package that the INF does not reference are not staged.
- The two kinds of hash never mix: the flat SHA-256 of a download is compared
  only with published hashes, and catalog member hashes only with catalogs.

### 11.3 Extraction rules

CABs are extracted with the `cab` 0.6 crate (MSZIP and LZX). Packages with
Quantum compression are rejected. For every file name in a cabinet:

- honour the UTF-8 name flag, and treat `/` and `\` alike;
- reject absolute, drive, UNC and device paths, `..` segments, `:` (alternate
  data streams), control characters, trailing dots or spaces, and reserved DOS
  names;
- join with the extraction root and require that the canonical result stays
  under it;
- create each file with `CREATE_NEW`;
- cap the file count (10 000), single-file size (2 GiB) and total size (8 GiB);
- ignore the executable attribute.

The app extracts into `%LOCALAPPDATA%\DriverManager\work\<job>\<item>\x`.
Nested archives are not opened in v1; whether Windows Update driver CABs nest
is [unverified].

### 11.4 Vendor EXE extraction (Phase 5, D5)

- Only after the user acknowledged `RunsVendorCode` for that item, and only
  after step 4 passed.
- The app starts the EXE unelevated and suspended, assigns it to a Job Object
  with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` and an active-process limit, then
  resumes it. Its working directory is a new empty folder. The command line
  comes from a compiled-in switch table per source, nothing else; Lenovo's
  `<ExtractCommand>` is only checked against that table (9.5). Timeout: 10
  minutes.
- If the EXE demands elevation, `CreateProcess` fails with error 740. The app
  never elevates it; it reports that the package cannot be extracted and,
  once `VendorInstaller` is signed off (D5), offers it instead.
- The output is untrusted and goes through steps 5 to 10.

## 12. Install, restore point and rollback

Phase 4 (vendor installers: Phase 5). All steps run in `dm-helper`.

### 12.1 Helper flow for one job

1. **Validate** every order (section 4.3) and every object the helper opens
   under `%ProgramData%\DriverManager` (section 4.3). `source_dir`, after
   `GetFullPathNameW`, must start with `<L>\DriverManager\work\<job>\`, where
   `<L>` = `SHGetKnownFolderPath(FOLDERID_LocalAppData, 0, hToken)` and
   `hToken` comes from `OpenProcessToken` on the `--parent-pid` process handle
   that section 4.2 already validated. The helper rejects `\\`, `\\?\`, `\\.\`
   and `\??\` prefixes, and any drive for which `GetDriveTypeW` is not
   `DRIVE_FIXED`. **Policy**: the helper then re-reads the `UpdatePolicy`
   registry values (section 8.4) itself. On a managed PC every `Install`,
   `VendorInstall`, `Remove` and `Reinstall` item ends
   `Blocked(ManagedByPolicy)`; `Rollback` and `DeleteBackup` items still run.
2. **Stage** each install item: create
   `%ProgramData%\DriverManager\staging\<helper UUID>\<item index>`
   (admin-only), where `<helper UUID>` is a UUID v4 the helper generates and
   `<item index>` is the item's index in `HelperJob::items`. Copy each listed
   file from `source_dir`, hash while copying, compare with
   `FileDigest::sha256`, create with `CREATE_NEW`.
   Source files are opened while impersonating the parent's token
   (`DuplicateTokenEx` to `SecurityImpersonation`, `SetThreadToken`,
   `RevertToSelf` after the copy). So the helper reads only what the user could
   read, and never authenticates to a network host as the elevated account.
   They are opened with `FILE_FLAG_OPEN_REPARSE_POINT`; a reparse point
   anywhere in `source_dir` or below it, or a final path
   (`GetFinalPathNameByHandleW`) outside `source_dir`, fails the item. On a
   hash mismatch the partial copy is deleted at once, and the error names the
   relative path only, without the actual hash. Then the staged files are
   reopened with sharing that denies write and delete, and the handles stay
   open until the item is finished. Cleanup deletes only the directory the
   helper created, through the handle it opened with
   `FILE_FLAG_OPEN_REPARSE_POINT`, never a path rebuilt from job fields.
3. **Verify** the staged copy (section 11.2, steps 6 to 9), and check that the
   INF's `DriverVer` equals `expected_version` and `expected_date`.
4. **Rank** with the oracle for every present device (11.2 step 10). If any
   target is no longer better: `Blocked(RankNotBetter)`. If the package ranks
   better for a device outside `devices` plus `also_affected`, or for a
   `BootCritical` device while `BootCritical` is not in `acknowledged_risks`:
   `Blocked(PlanChanged)`.
5. **Confirm, then create the restore point.** Before the first change of the
   job, the helper shows its own confirmation dialog (below, D21). Cancel there
   ends every item as `Cancelled`, and nothing has changed. Then the helper
   creates the restore point (12.2), except in a job whose items are all
   `DeleteBackup`: such a job changes no driver, so the helper creates no
   point and ignores `proceed_without_restore_point`
   (`RestorePointPlan::NotNeeded`).
6. **Back up** the current driver of each target device:
   `pnputil /export-driver oem<N>.inf <backups\<history-id>>`. In-box drivers are
   not exported, because Windows keeps them.
7. **Install** with `DiInstallDriverW(NULL, inf, 0, &needReboot)`: flags 0,
   never `DIIRFLAG_FORCE_INF`, so Windows itself enforces "better match only".
   - Before the call, the helper compares the staged INF's SHA-256 with that
     of every `%windir%\INF\oem*.inf` (the binary-image comparison
     `SetupCopyOEMInfW` documents). A match means the package was already in
     the driver store, so `package_added_by_job` is false; otherwise it is
     true [documented comparison; Phase 4 test].
   - After `DiInstallDriverW` returns TRUE, the helper calls
     `SetupCopyOEMInfW(staged_inf, NULL, SPOST_NONE, SP_COPY_NOOVERWRITE, buf,
     MAX_PATH, NULL, &component)`. The expected result is FALSE with
     `ERROR_FILE_EXISTS`; `component` then points to `oem<N>.inf`, the
     published name. If it returns TRUE, it added a package: the helper
     deletes that `oem<N>.inf` again and fails the item. Any other result
     fails the item before step 8 [documented behaviour; Phase 4 test].
8. **Post-check**: read the driver of every present device again. Devices now
   using the package go into `devices_updated`; other devices that moved go
   into `also_updated`.
   - If no target device uses it and `also_updated` is empty, Windows kept the
     old driver. The helper removes the staged package
     (`pnputil /delete-driver oem<N>.inf`, without `/uninstall`), only when
     `package_added_by_job` is true, and reports `Blocked(RankNotBetter)`.
   - If `also_updated` is not empty, the package stays, a `HistoryEntry` is
     written for each of those devices, and the item is reported as
     `Installed` with `also_updated` filled in instead of as blocked.
9. **Health check**: problem code 52 (signature) or a failing-driver code on an
   updated device marks the item failed and offers rollback at once.
10. **Finish** the restore point after the last item, if step 5 created one
    (12.2).
11. **History**: append one `HistoryEntry` per device that changed, including
    `also_updated` devices, to `history.jsonl`, then emit `ItemDone`.

**The helper's confirmation dialog (D21).** Before its first change in any
job, the helper shows its own `TaskDialogIndirect` at high integrity. It is
built only from data the helper verified. Per item it lists the devices, the
driver (provider, version, date), the also-affected devices and the risk
flags. It states that the helper will try to create a restore point next
(none in a job that only deletes backups), and whether the user agreed to
continue if Windows creates no new one (`proceed_without_restore_point`).
Cancel there ends every item as `Cancelled`, and nothing has changed.
Rollback, vendor-installer and backup-deletion jobs show the same dialog. A
vendor installer has no INF, so its item lists the target devices and the
installer's verified signer instead of a driver; a backup deletion lists the
history entry whose backup it deletes. The helper logs the answer.

`needReboot` sets `reboot_required`. The app never restarts Windows itself.

### 12.2 Restore point

- `SRSetRestorePointW` from `srclient.dll`, loaded dynamically by System32
  path, after COM security initialization as in Microsoft's sample.
- `BEGIN_SYSTEM_CHANGE` with type `DEVICE_DRIVER_INSTALL` (10) and a
  description of at most 255 characters before the first change.
  `END_SYSTEM_CHANGE` with the returned sequence number after the last item, or
  `CANCELLED_OPERATION` if nothing changed, only for a point this helper
  created (`reused == false`).
- `ERROR_SERVICE_DISABLED` means System Protection is off:
  `RestorePointDisabled`.
- To detect the silent 24-hour reuse, the helper reads the highest
  `SequenceNumber` from WMI `root\default:SystemRestore` before BEGIN (0 if
  none). After BEGIN, `reused = returned_sequence <= that value`, and the helper
  sets `restore_point_reused`. When `reused` is true, the helper never sends
  `END_SYSTEM_CHANGE` or `CANCELLED_OPERATION` for that number; it only records
  it. Microsoft documents that sequence as a way to remove a restore point, and
  this one may belong to Windows Update or another program.
- When no new point was created and `proceed_without_restore_point` is false,
  the helper stops before any change and reports `RestorePointDisabled` or
  `RestorePointFailed`. A job that only deletes backups tries no point, so
  this rule never stops it (12.1 step 5).
- The helper never enables System Protection and never writes
  `SystemRestorePointCreationFrequency` (D6).

The unprivileged app shows the state it can read (`RestoreStatus`, fields
`None` when unknown) as `RestorePointPlan`: `WillCreate`, `Disabled`,
`MayBeSkipped`, `Unknown` or `NotNeeded` (dry run, or a plan that only
deletes backups).

### 12.3 What history records

Per device: the action (`Install`, `Rollback`, `VendorInstall`,
`BackupDeleted`, `Remove` or `Reinstall`), the driver before and after (INF, provider, version, date,
signature), the source and the package SHA-256, the published `oem<N>.inf`,
whether this job added that package to the driver store
(`package_added_by_job`), the backup directory, the restore point sequence,
the outcome, and whether rollback was available when the entry was written.
`Rollback` and `BackupDeleted` entries name the entry they acted on
(`reverts`). The source and the package SHA-256 are reported by the app
(`InstallOrder::source`, `package_sha256`); they are written for audit only
and never used for a decision. The helper writes history; the app only reads
it.

History is append-only: no line is ever deleted or rewritten. The app derives
an entry's current rollback availability from later entries whose `reverts`
names it: a later `Rollback` or `BackupDeleted` entry makes it unavailable.

### 12.4 Rollback

The helper reads its own history entry by `history_id`. It rejects a
`RollbackOrder` whose `device` is not the entry's `device_id`. It derives the
backup path, `backups\<history-id>`, from its own entry; `HistoryEntry::backup_dir`
is for display only. It then tries these methods in order, checking the
device's actual driver after each one:

| # | Method | When | Success means |
| --- | --- | --- | --- |
| 1 | `DiRollbackDriver(..., ROLLBACK_FLAG_NO_UI, &needReboot)` | The device still uses the package this entry installed | The device uses the entry's `from` driver |
| 2 | Re-stage the exported package and add it to the driver store with `SetupCopyOEMInfW` (or `pnputil /add-driver <inf>` without `/install`). Do not use `DiInstallDriverW` here, because it would also install the package on any device where it ranks better. Then call `DiInstallDevice` with the driver node that matches the recorded INF, version and date | A backup exists | Same |
| 3 | `pnputil /delete-driver oem<N>.inf /uninstall`, or `DiUninstallDriverW` | The previous driver was in-box, so nothing was exported, and `package_added_by_job` is true | Windows selected a driver other than the removed package |
| 4 | Tell the user to use System Restore point `#<sequence>` | All else failed and a point exists | User action |

Method 3 acts on the whole package: every device that uses `oem<N>.inf` moves
to its next-best driver, or to the null driver.

- Before method 3, the app lists every present device whose
  `DEVPKEY_Device_DriverInfPath` equals the published INF. The rollback plan
  shows them as `also_affected` with `RiskFlag::AffectsOtherDevices`, plus
  `BootCritical` where it applies.
- The helper re-checks that set itself and shows it in its dialog (D21). If
  the set differs from the order's `also_affected`, or holds a `BootCritical`
  device while `BootCritical` is not in `acknowledged_risks`, the item ends
  `Blocked(PlanChanged)`. The helper also refuses method 3 if the oracle finds
  no other matching driver for one of those devices.
- The helper appends a `HistoryEntry` for each device it moved.

Method 1 can have nothing to restore: Windows keeps one backup at most, and
sets it only after a successful install [verified].

Exported packages are never deleted automatically. They are kept until the
user deletes the backup; the deletion is appended to history as its own entry.
Deleting runs through `plan_delete_backup` and `execute_plan` (Phase 5), so it
gets the confirmation dialog, the UAC prompt and the helper's own dialog. The
helper deletes `backups\<history-id>`, derived from its own entry, and appends
a `BackupDeleted` entry whose `reverts` names the original entry.

A `Remove` entry (12.7) is rolled back with method 2 only: the package it
removed is in its backup.

### 12.5 After install

On the next scan, devices whose history says "we installed X" but now use a
different driver are flagged "changed by Windows" (D12).
`DeviceView.changed_since_install` names that history entry.

### 12.6 Vendor installers (`VendorInstaller`, Phase 5)

Disabled until you sign off the section 2 deviation (D5). The app runs 11.2
steps 1 to 4 on the installer EXE, then sends
`HelperItem::VendorInstall(VendorInstallOrder)`. The order names the
candidate, `source_dir`, the EXE as one `FileDigest`, the target devices, the
source and the package SHA-256; the last two are for audit only, as in 12.3.
The helper:

1. Validates the order with the rules of 12.1 step 1, including the policy
   check.
2. Copies the EXE into the admin-only
   `%ProgramData%\DriverManager\vendor\<helper UUID>\`, hashing while copying,
   with the same source rules as 12.1 step 2.
3. Checks the copy's Authenticode signature against the vendor-installer
   signer pins compiled into the helper (11.2 step 4), never a pin picked by
   the order's `source`, which is for audit only. It opens the copy with
   `FILE_SHARE_READ` only and keeps that handle open until the installer
   process has started, so nobody can swap the file in between.
4. Shows its confirmation dialog (12.1, D21).
5. Creates the restore point (12.2).
6. Exports each target device's current driver package (12.1 step 6).
7. Starts the installer visibly, with its own UI and no silent switches, with
   the `vendor\<helper UUID>\` folder as its working directory, and waits until
   it exits. Cancel is refused once the installer has started.
8. Reads each target device's driver again and appends one
   `HistoryAction::VendorInstall` entry per device.
9. Deletes the copied EXE.

Rollback uses the exported package (12.4 method 2) or `DiRollbackDriver`
(method 1). Method 3 runs only when `package_added_by_job` is true. For a
vendor install the helper sets it when the device's new `oem<N>.inf` name was
not in `%windir%\INF` before the installer started.

### 12.7 Remove and reinstall

Both act on the driver a device uses now, are planned from the last scan, and
go through the confirmation dialog, the UAC prompt and the helper's own dialog
like every change. A dry run shows the plan and changes nothing; its items end
`Skipped`. Both are refused for a device that is not present, for firmware, on
a managed PC (D9) and on a read-only one (D15). The helper checks everything
again from its own reads and ends the item `Blocked(PlanChanged)` when the
device's INF, the set of affected devices or the risks differ from the order.

**Remove** (`plan_remove`):

- Only a third-party package (`oem<N>.inf`) can be removed; a driver that ships
  with Windows cannot.
- The package goes, not the driver of one device: every present device on it is
  listed as `also_affected`, with `RiskFlag::AffectsOtherDevices`.
- The plan asks the oracle for each device's next-best driver without the
  package and shows it as the item's `to`. Without one the item carries
  `RiskFlag::NoOtherDriver`: that device stops working. This is refused for a
  boot-critical device.
- `MayLoseInput` marks input, USB and Bluetooth devices, `MayLoseNetwork`
  network ones. The confirmation also says that Windows Update may install the
  driver again.
- The helper exports the package first, once per device, because each history
  entry owns its backup. If the export fails, nothing is removed. Then it calls
  `DiUninstallDriverW` and appends one `HistoryAction::Remove` entry per
  device. `to` is `None` for a device left without a driver.

**Reinstall** (`plan_reinstall`): installs the same driver again on this device
alone, with `DiInstallDevice` and the driver node of the device's own INF,
version and date in `%windir%\INF`. It works for drivers that ship with Windows
too, downloads nothing, and leaves the driver store as it is. The
`HistoryAction::Reinstall` entry has no backup and cannot be rolled back.

## 13. Security

### 13.1 Threats and controls

| # | Threat | Controls |
| --- | --- | --- |
| T1 | A compromised or spoofed download host, or a TLS interception | HTTPS only, exact-host allow-list on every hop, published hashes, WHQL catalog chain to a pinned Microsoft root, catalog membership of every referenced file |
| T2 | Manipulated metadata from fragile sources | Metadata never makes a security decision; only verified signatures and the oracle do. Unexpected shapes fail closed |
| T3 | Script injection into the webview through vendor strings | React escaping, no `dangerouslySetInnerHTML`, strict CSP, deny-by-default commands, opaque IDs instead of URLs or paths, `open_link` resolves URLs from backend state |
| T4 | Same-user malware swapping files between check and install (TOCTOU) | The helper copies into an admin-only directory with hash-on-copy, verifies the copy, and holds the files open without write or delete sharing until the install ends. A vendor installer is copied the same way; its signer pin is re-checked on a handle opened with `FILE_SHARE_READ` only and kept open until the process has started (12.6) |
| T5 | Hijacking the elevated helper through binary or DLL planting | Per-machine install in Program Files (D10); static CRT, so no `VCRUNTIME*.dll` import; `/DEPENDENTLOADFLAG:0x800` [unverified for an EXE's own imports]; a CI `dumpbin /dependents` check against a reviewed System32 list; every non-KnownDLL loaded with `LoadLibraryExW` by full System32 path; `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` and the helper's own location check first in `main`; `pnputil` by full System32 path; helper path and signature check before elevation (D11); debug builds skip the checks only with `DM_UNSAFE_DEV_HELPER=1` (section 4.3) |
| T6 | Pipe squatting or a fake peer | Random name, first-instance flag, admin-only DACL, remote clients rejected, PID checks on both ends, identification-level impersonation only |
| T7 | Malware pre-creating `%ProgramData%\DriverManager`, or a child such as `staging`, `backups\<id>`, `logs\helper` or `history.jsonl`, with a loose ACL or a junction | The MSI deletes a pre-existing folder that fails the checks and recreates it with a protected DACL (section 18); the helper verifies owner, DACL and the absence of reparse points on the root and every child it opens, and refuses otherwise (section 4.3) |
| T8 | Hostile archives: path traversal, decompression bombs | Extraction rules and caps (section 11.3) |
| T9 | A "newer" driver that is worse, or a downgrade | Oracle verdicts; `DiInstallDriverW` with no force flags; post-check |
| T10 | Vendor code execution | `ExtractedInf`: consent, unelevated, Job Object, timeout. `VendorInstaller`: consent, helper dialog, visible, signer pin re-checked on a locked handle, restore point, exported previous driver (D5, 12.6) |
| T11 | An untrusted signer accepted by mistake | EKU and root pin for catalogs; CN and O pin for vendor binaries; attestation only by HKLM machine policy (D8); full-chain revocation checks on containers and catalogs, then a chain rebuild that rejects revoked, unknown or offline revocation status; fail closed [unverified until the Phase 4 offline test] |
| T12 | Working around an organization's policy | Report-only on managed PCs (D9); the helper re-reads the policy and blocks installs itself (12.1 step 1) |
| T13 | Tampering with the audit trail | History written only by the helper into the admin-only directory, append-only (no line deleted or rewritten), after the directory checks of section 4.3; app logs are diagnostics |
| T14 | Supply chain (crates, npm) | Committed lock files, a small dependency set, `cargo deny` and `npm audit` in CI (Phase 5) |
| T15 | Hardware data sent to vendors | Notice and per-source switches (D14); no telemetry |

### 13.2 Mapping the spec's security requirements

| Requirement | Where | Phase |
| --- | --- | --- |
| Authenticode and catalog signature of every package; reject unsigned or untrusted | 11.2 steps 4 and 7 to 9, D20. `VendorInstaller` packages are checked only by the pinned signer on the EXE; their inner catalogs are not checked first (section 2 deviation, needs your sign-off, D5) | 4 (catalog), 5 (vendor EXEs) |
| Verify hashes when published | 11.2 step 3 | 4 |
| Isolated temp directory; no silent vendor installers | 11.3, 11.4, 12.6, D5 | 4, 5 |
| Restore point; rollback with pnputil and the previous package | 12.2, 12.4, 12.6 | 4, 5 (12.6) |
| Elevation only for install; detection and search unprivileged | 4.1 | 2 to 4 |
| Dry run | 7.3 | 4 |
| Structured log of every action | 16 | 2 onward |
| HTTPS only, official domains, allow-list | 9.10, 11.1 | 3 |
| No mirrors, forums or file-sharing sites | 9.10 | 3 |

### 13.3 Residual risks

- Same-user malware can drive or inject into the app as the user can, and can
  send the helper a job the user never confirmed. It cannot make the helper
  change anything that the helper's own dialog did not show (D21), or install
  anything that fails the helper's own checks (11.2 steps 6 to 10). A user who
  approves both the UAC prompt and that dialog without reading them remains a
  risk.
- A genuine, WHQL-signed, better-ranked driver can still be buggy. Restore
  points and rollback are the mitigation.
- Fragile sources can break at any time; they fail with
  `SourceFormatChanged`.
- Microsoft's 2026 kernel trust policy is still changing; a package can pass
  every check and still be blocked at load time on some machines. The health
  check (12.1 step 9) catches this.

## 14. Tauri: IPC, capabilities, CSP and state

### 14.1 Commands

The command list, arguments, return types and TypeScript client are in
CONTRACTS.md section 18. There are 21 commands. They live in
`src-tauri/src/commands.rs` (the two app-update commands in `update.rs`) as `pub async fn`, because Tauri requires `pub`
for commands defined outside `lib.rs`, and `lib.rs` registers them (14.2).
All take only IDs and small option structs, and return
`Result<T, AppError>`. Long operations stream
progress through `tauri::ipc::Channel<T>`. `Emitter::emit` is reserved for
small global notices (for example "inventory changed").

### 14.2 Deny by default

```rust
// src-tauri/build.rs
fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "get_system_info",
            "scan_devices",
            "get_device_detail",
            "list_sources",
            "search_updates",
            "plan_install",
            "plan_rollback",
            "plan_delete_backup",
            "plan_remove",
            "plan_reinstall",
            "execute_plan",
            "cancel_job",
            "list_history",
            "list_log",
            "get_restore_status",
            "get_settings",
            "set_settings",
            "get_allowlist",
            "open_link",
            "open_logs_folder",
        ])),
    )
    .expect("failed to run tauri-build");
}
```

```rust
// src-tauri/src/lib.rs (registration; same 21 commands as above)
.invoke_handler(tauri::generate_handler![
    commands::get_system_info,
    commands::scan_devices,
    commands::get_device_detail,
    commands::list_sources,
    commands::search_updates,
    commands::plan_install,
    commands::plan_rollback,
    commands::plan_delete_backup,
    commands::plan_remove,
    commands::plan_reinstall,
    commands::execute_plan,
    commands::cancel_job,
    commands::list_history,
    commands::list_log,
    commands::get_restore_status,
    commands::get_settings,
    commands::set_settings,
    commands::get_allowlist,
    commands::open_link,
    commands::open_logs_folder,
    update::check_update,
    update::install_update,
])
```

Only the last `invoke_handler` call takes effect, so all 21 commands are in
one list.

Each phase registers only the commands it implements, in `build.rs`,
`generate_handler!` and `capabilities/main.json` together (the phase column
of CONTRACTS.md section 18), so no command exists as a stub. The lists above
are the state after Phase 5; Phase 2 registers `get_system_info`,
`scan_devices` and `get_device_detail`.

`src-tauri/capabilities/main.json` grants the window `main` one
`allow-<command>` permission per command (kebab-case names, generated by the
manifest above). It starts with no `core:` permissions; Phase 2 adds only the
ones a test proves `Channel` and the window need. No remote capabilities, no
opener plugin, no shell plugin: `open_link` and `open_logs_folder` call
`ShellExecuteW` with values from backend state.

### 14.3 CSP and hardening

```json
{
  "app": {
    "security": {
      "csp": {
        "default-src": "'self'",
        "script-src": "'self'",
        "style-src": "'self'",
        "img-src": "'self' data:",
        "connect-src": "ipc: http://ipc.localhost",
        "object-src": "'none'",
        "base-uri": "'none'",
        "form-action": "'none'",
        "frame-ancestors": "'none'"
      },
      "freezePrototype": true
    }
  },
  "bundle": {
    "targets": ["msi"],
    "externalBin": ["binaries/dm-helper"]
  }
}
```

- `bundle.externalBin` is added in Phase 4, together with
  `scripts/build-helper.ps1`. Before that the key is absent, because
  `tauri-build` fails when an `externalBin` file does not exist.
- There is no `devCsp`. In `cargo tauri dev` the page comes from the Vite dev
  server and the CSP above is not applied; it applies to the bundled frontend
  of a release build, which must be checked for CSP violations before each
  phase is handed over.
- `freezePrototype` is tested with the React dependencies in Phase 2.
- The UI renders vendor strings as text only, and loads no remote resources.

### 14.4 Backend state

```rust
// src-tauri/src/state.rs (shape; Phase 2 to 4 fill it)
pub struct AppState {
    pub settings: std::sync::RwLock<Settings>,
    /// The newest-started scan's snapshot with its generation; reached through
    /// `begin_scan`, `store_snapshot` and `device_detail` (section 17).
    inventory: std::sync::RwLock<Option<(u64, InventorySnapshot)>>,
    scans_started: std::sync::atomic::AtomicU64,
    /// Full candidate records, including package URLs the UI never sends back.
    pub candidates: std::sync::RwLock<HashMap<CandidateId, CandidateRecord>>,
    pub links: std::sync::RwLock<HashMap<LinkId, VendorLinkRecord>>,
    pub plans: std::sync::Mutex<HashMap<PlanId, InstallPlan>>,
    /// At most one job at a time; others get `ErrorCode::Busy`.
    pub job: tokio::sync::Mutex<Option<RunningJob>>,
    pub sources: Arc<SourceRegistry>,
}
```

`std::sync` locks are never held across `.await`; the job slot uses a tokio
mutex because a running job is awaited.

## 15. Error handling

1. **Library errors** are one `thiserror` enum per concern: `PlatformError`
   (Win32 or HRESULT code plus API name), `SourceError`, `VerifyError`,
   `InstallError` and others (CONTRACTS.md section 13).
2. **One mapping point.** `From` impls in `dm-core::error` turn every library
   error into `AppError { code, message, detail, retriable }`. Only `AppError`
   crosses IPC.
3. **Stable codes.** The UI switches on `ErrorCode`, never on message text.
   Messages are one plain sentence; `detail` carries API names and codes for
   the Log tab (`list_log`, section 19).
4. **Security blocks are final.** `is_security_block()` codes show as
   "Blocked" with the reason, never with "retry" or "install anyway".
5. **Transient errors** (`Network`, `SourceUnavailable`, `Busy`) are
   `retriable` and get a retry button. Sources retry internally with backoff
   first.
6. **Per-item isolation.** One item's failure does not stop the others, except
   for job-wide failures: elevation denied, Cancel in the helper's dialog
   (D21), no new restore point without the user's consent to continue (never
   in a job that only deletes backups, 12.1 step 5), helper lost. Those stop
   the job before the next change.
7. **No panics across FFI.** Every Win32 result is checked. The helper's panic
   hook logs the panic before the process aborts; the app reports
   `HelperFailed` and reads the helper log.
8. **Search failures are partial (D37).** A failed source shows in
   `SourceReport` and the other sources still report. Within a source, a device
   it finished keeps its results; a device it failed for is `Failed` in its
   coverage, and a device it did not reach before its budget ran out is "not
   checked yet". The app never claims "no driver" for a device that was not
   fully searched (10.8). A platform call that a budget stopped returns
   `PlatformError::stopped` (cancelled or out of time), which is not a failure.

## 16. Logging and audit

- `tracing` with `tracing-subscriber` (`env-filter`, `json`) and
  `tracing-appender` (daily rolling, non-blocking). Logging starts before the
  Tauri app is built (the folder comes from the LocalAppData known folder), so
  a failure to create the window or WebView, or a setup error, is logged; the
  app then exits with code 1. The logging module holds the writer guard and
  `logging::close()` flushes it on `RunEvent::Exit`.
- The panic hook appends the panic line synchronously to the current day's
  file. In release builds (`panic = "abort"`) it first flushes the queued
  lines, then calls the previous hook.
- App log: `%LOCALAPPDATA%\DriverManager\logs\app\app.<date>.jsonl`, JSON
  lines, one file per day, the newest 14 files kept.
- Helper log: `%ProgramData%\DriverManager\logs\helper\`, JSON lines, kept 30
  days, readable by the app.
- Spans carry `job_id`, `item`, `device_id`, `candidate_id` and `source`.
  The fixed span names (D37) are `inventory`, `source.search`,
  `catalog.request` (the `net.request` span of the Catalog client, 11.1),
  `oracle.rank` and `job.*`. A `--bench` switch writes the same timings as JSON
  lines for the benchmark harness (D43, 20).
- Each scan logs which source gave the memory integrity state (8.4).
- Logged actions: every HTTP request (method, host, path, status, bytes,
  duration; query strings redacted), every download (size, SHA-256), every
  verification step and its result (signer, EKU, certificate thumbprint),
  oracle results, plan creation (fingerprint), the confirmation, elevation
  request and result, the answer in the helper's own dialog (D21), restore
  point (sequence, reused), every install or rollback API call with its result
  code, backup deletions, settings changes. Also: device scans (device count,
  duration); each source search, including WUA (source, outcome, candidate
  count, duration); every vendor EXE run (path, SHA-256, signer, command line,
  exit code, timeout or Job Object termination) and every vendor-installer
  launch; `open_link` and `open_logs_folder` (link ID, host); job
  cancellation; history appends (entry ID).
- The History view's Log tab reads both logs through `list_log` (Phase 4),
  filtered by job or device.
- `history.jsonl` is the audit trail of system changes: append-only, written
  by the helper only. No line is ever deleted or rewritten; a backup deletion
  is its own entry.
- Logs contain no credentials (there are none) and no serial numbers. Device
  instance IDs can contain a serial number in their last segment (USB and
  some other buses), so log lines carry them redacted: the enumerator and
  device part, and a stable 8-digit hash of the instance part
  (`dm_core::ids::redact_device_id`). Paths that contain the Windows account
  name are not logged.

## 17. Concurrency and cancellation

- Tauri's tokio runtime runs the commands. Blocking Win32 calls run in
  `spawn_blocking`.
- Overlapping scans are neither serialized nor merged. Each `scan_devices`
  call gets a generation number when it arrives, and its result is stored only
  if no later-started scan's result is stored. So the backend keeps the scan
  started last, which is the one the UI shows, whatever order the scans finish
  in. Each caller still gets its own scan's result.
- WUA search runs on a dedicated thread with its own COM apartment, because the
  search is synchronous, slow and COM-bound. It uses `BeginSearch` and
  `RequestAbort`, so cancel and budgets reach it, and it never blocks the device
  list. Results cross back as plain Rust structs.
- All SetupAPI work (the Driver Store list and the oracle) runs on one
  dedicated thread; no `HDEVINFO` is shared between threads, and a watchdog
  calls `SetupDiCancelDriverInfoSearch` when a budget runs out (D37). That
  cancel is the one call another thread makes on a set, which is its documented
  use. The waiting caller is the watchdog and checks the budget every 25 ms, so
  a call can overrun its budget by up to 25 ms, and a result that arrives first
  is kept. The oracle runs only after the package pre-screens (P0 to P6), once per
  candidate INF.
- Sources run concurrently, each with its own time budget (`Budget`: a
  deadline and the search's cancel flag, D37) instead of a fixed timeout. The
  WUA budget comes from measurement (the prototype's search took 38 s), not
  from a fixed 5 minutes (it gets 5 minutes); the network sources get 5 minutes
  in a Quick check (`SearchDepth`). The Catalog answers only about 4 searches a
  minute (9.2), so a Quick check does not reach every often updated device
  there. Those devices show no "up to date" mark and no warning, and opening one
  checks it in the Catalog alone (`SearchRequest::sources`; the other sources'
  results for the device are kept, `keep_other_sources`). A Detailed check
  has no time limit: it
  waits until every source finishes or the user stops it; single requests
  keep their own timeouts. A
  source works through its devices in priority order and keeps what it
  delivered when its budget runs out. Catalog requests run one at a time by
  default (`Settings::catalog_concurrency`, 2 as an opt-in, D22).
- Device priority (D37): devices with a problem code (28, 1, 10, 18 and
  similar), then missing drivers and Basic Display, then generic drivers, then
  old driver dates; network adapters without a driver first. Within a group the
  often updated classes come first: Display, Media, Net, Bluetooth, Camera,
  Image, System. ROOT and SWD
  software devices and HID devices are skipped. Scans are never scheduled at
  fixed times.
- Quick and Detailed checks (`SearchRequest::depth`). The header offers both;
  a Quick check is the default. In a Quick check the Catalog and the other
  network sources (not Windows Update, which answers for the whole PC in one
  query) ask only for devices in the often updated classes above: on a driver
  of their own, or with a problem code or no driver; a System device counts only
  with a vendor's `oem<N>.inf` driver (chipset, management engine,
  Thunderbolt) or none. Firmware, other classes and other devices with a
  problem wait for the Detailed check (they still get Windows Update and the
  local sources), which asks the network sources for every searched device,
  generic drivers included. The local sources cover the same devices in both.
  "Search deeper" for one device covers it whatever the depth.
- The user can stop a search (`cancel_search`): every source stops at its next
  budget check and keeps what it found, and `search_updates` still returns the
  summary, with the unfinished sources stopped as `Cancelled`. The strip then
  offers to start the same search again. `SearchEvent::Progress` carries device
  lookups done out of all planned, over every source; the strip shows it as a
  percentage and a bar.
- The Catalog answers a query with braces (`UEFI\RES_{GUID}`,
  `BTHENUM\{GUID}_...`) with its search header and no results part; the parser
  reads that as no results, not as a changed format. Any other query gets that
  page when the Catalog limits searches (measured 2026-12-15: about 20 searches
  in a row, then header-only pages until about 2 quiet minutes pass; details
  pages do not count; over a whole Detailed check it answered about 4 searches
  a minute whatever the spacing). Searches are therefore sent at least 6
  seconds apart, and a header-only page makes every search wait 2 minutes,
  doubling up to 5 minutes, before the
  Catalog is asked again. After 15 minutes of waiting for one search the page is
  an incident: the device stays partly covered and nothing is cached (cache keys
  `v2`: 0.1.1 stored such pages as "no results").
- Every device a source finishes is logged ("device checked": source, device,
  state, results, whether the answer was cached, data as of).
- Downloads in a job run at most 2 at once.
- One job at a time. Scans and searches return `Busy` while a job installs,
  because the inventory is changing.
- Cancellation: a `tokio::sync::watch` flag checked at stage boundaries and
  inside download loops. The UI gets the `JobId` for `cancel_job` from the
  job's first event, `Started`. During the helper phase the app sends
  `ToHelper::Cancel`; the helper stops before the next irreversible step and
  reports `Cancelled` for the items it did not start. Once a vendor installer
  has started, Cancel is refused for that item (12.6).

## 18. Persistence

| Path | Written by | Read by | Content | Lifetime |
| --- | --- | --- | --- | --- |
| `%LOCALAPPDATA%\DriverManager\settings.json` | app | app | `Settings` | permanent |
| `%LOCALAPPDATA%\DriverManager\cache\` | app | app | metadata responses with ETag and Last-Modified; the Catalog's parsed results (searches 48 hours, skipped for often updated devices; empty results 24 hours to 7 days, details 7 days, D22); the WUA offer history per device (D34); the freshness record of each source (D39) | size-capped at 500 MiB; nothing is ever installed from a cached candidate |
| `%LOCALAPPDATA%\DriverManager\work\<job>\` | app | app, helper (copies from it) | downloads and extracted packages | deleted after the job; leftovers older than 7 days removed at start |
| `%LOCALAPPDATA%\DriverManager\logs\app\` | app | app | JSON lines | newest 14 daily files |
| `%ProgramData%\DriverManager\staging\<helper UUID>\<item index>\` | helper | helper | the staged copy | deleted after the job |
| `%ProgramData%\DriverManager\vendor\<helper UUID>\` | helper | helper | the copied vendor installer (12.6) | deleted when the installer exits |
| `%ProgramData%\DriverManager\backups\<history-id>\` | helper | helper | exported previous driver packages | until the user deletes the backup; the deletion is appended to history as its own entry |
| `%ProgramData%\DriverManager\history.jsonl` | helper | app, helper | `HistoryEntry` lines, append-only | permanent; no line is ever deleted or rewritten |
| `%ProgramData%\DriverManager\logs\helper\` | helper | app | JSON lines | 30 days |

The helper names `<helper UUID>` and `<history-id>` itself; it never builds
these paths from job fields (section 4.3).

`%ProgramData%\DriverManager` DACL, set by the MSI with inheritance protected:
SYSTEM and Administrators full control, nothing else. `history.jsonl` and
`logs\helper\` additionally grant Users read access, so the unelevated app can
show history and helper logs. `staging\`, `vendor\` and `backups\` stay
admin-only, so the helper can never be used to copy a file into a place the
user can read.

A deferred MSI custom action, running as SYSTEM, deletes a pre-existing
`%ProgramData%\DriverManager` that is not owned by SYSTEM or Administrators, or
that contains a reparse point, without following reparse points. It then
recreates the folder with `D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`. The helper
still validates the root and every child it opens (section 4.3).

## 19. User interface

- **App updates**: the Tauri updater plugin (Rust API only; its JavaScript API
  is not granted) reads `latest.json` of the newest GitHub release, checks the
  MSI against the updater public key in `tauri.conf.json` and runs it in
  passive mode; Windows closes the app to install. `Settings.auto_update` (on
  by default) checks once when the app opens and installs as soon as no scan,
  search or job runs; `install_update` holds the job slot while it downloads.
  Settings shows the version and a manual check. CI signs the MSI with the
  updater key from the repository secrets (`.msi.sig`), and
  `scripts/latest-json.ps1` writes the release's `latest.json`. Losing the
  private key stops updates to installed copies.

- **Devices**: grouped by setup class, as the spec asks. A group's heading is
  the class description (`class_description`, 8.2), or the class name when
  Windows has none. `DeviceCategory` only orders the groups and picks their
  icons. Badges, in the precedence order of 10.6: No driver needed, Update
  available, Missing driver, Up to date, Unknown. Badges use text and an icon,
  not colour alone. A filter box. A checkbox on each row whose best candidate
  is installable (`DeviceView.best_candidate_installable`, 10.5); it selects
  that candidate. A row whose best candidate is a `WindowsUpdateOnly` offer
  has no checkbox and shows "available through Windows Update". The "Install
  selected" button. A report-only banner when `SystemInfo.managed` is true (D9). A
  read-only banner when `SystemInfo.read_only` is true (non-x64 hosts, D15).
  The backend computes both values; the UI does not repeat the rules.
  Each row shows how far the search got (`DeviceView.check`, D37): "not
  checked yet" while a search runs and has not reached it, "search incomplete"
  when a source did not finish for it. Results arrive per device
  (`DeviceUpdated`). In-box drivers are worded by kind (D31): "Uses Windows'
  built-in class driver"; "Up to date (driver included with Windows)"; "Basic
  display driver: limited resolution and no acceleration". A device-specific
  in-box driver is never called generic. Driver warnings (D29) appear on the
  row and in the detail without alarm styling and without counts (D40).
  A "Show disconnected devices" and a "Show hidden devices" switch (hidden:
  `DevNodeState.hidden`, `DN_NO_SHOW_IN_DM`), both off by default as in Device
  Manager, and disabled while a scan runs; counts and the summary cover the listed
  devices. A device whose name is its instance ID is shown by its driver description.
- **Device detail**: name, class, hardware IDs, compatible IDs, location;
  current driver with version, date, provider, INF, signature and decoded rank;
  candidate list with source, trust tier, version, date, signature, verdict,
  risk flags and the "why this driver" reasons; vendor links. Candidates from a
  fragile source are labelled "from an undocumented source". Each candidate
  that `DriverCandidate::is_installable` accepts has a checkbox. A
  to-be-confirmed (`NeedsPackage`) candidate shows "possible update, to be
  confirmed" and, if `DriverCandidate::is_checkable` accepts it, a Check
  button, which makes a dry-run plan for it (Phase 4). `VendorInstaller` and
  `WindowsUpdateOnly` candidates never get one (10.2, 9.2). A
  `WindowsUpdateOnly` candidate shows "available through Windows Update" and
  the instruction to install it from Settings > Windows Update, with no
  checkbox. The UI decides both with `isInstallable` and `isCheckable` from
  `api.ts`, which mirror the Rust methods; the backend still enforces the plan
  rule (7.3). A device whose driver Windows replaced after our install shows
  "changed by Windows" (`DeviceView.changed_since_install`, 12.5). When
  `get_device_detail` returns NotFound (the device left in a newer scan), the detail
  offers Scan again. Phase 3 adds: "Optional update from Windows Update" on
  optional WUA offers (D34); "data as of" on every candidate (D39); an
  all-candidates view with the hidden ones (`hidden_by_default`: possibly
  withdrawn, built for older Windows, not applicable) and the reason each was
  turned down; a per-device opt-in that shows `BuiltForOlderWindows`
  candidates with "Made for Windows 7/8.1, signed by Microsoft. Windows Update
  does not offer it for this Windows version." (D23); the no-driver reason with
  its evidence and the sources' coverage (10.8, D30); and a "Search deeper"
  button (D22) that searches this one device at every ID level and partition.
- **Confirmation dialog**: one row per item (from and to), devices also
  affected, a checkbox per risk flag, the restore-point state with the
  "continue without a new restore point" checkbox when needed, a dry-run
  switch, and the reboot warning. The Install button stays disabled until
  every required box is ticked. After the UAC prompt, the helper shows its own
  dialog with the same changes (D21); nothing changes until the user confirms
  there too.
- **Progress**: per item stage, bytes, log lines; Cancel, which takes the
  `JobId` from the job's first event, `Started` (section 17); a summary with the
  outcome per item and "restart required" when needed.
- **History**: entries with outcome and rollback availability, derived from
  later entries (12.3). Rollback opens the same confirmation dialog for a
  rollback plan. Delete backup (Phase 5) does the same for a
  `plan_delete_backup` plan. Remove driver and Reinstall driver stand under the
  installed driver's facts in the device detail; a refused one is disabled, and
  the reason is written under it (12.7). A Log tab (`ui/src/views/Log.tsx`, Phase 4) lists
  app and helper log records through `list_log`, filtered by job or device.
- **Settings**: sources on or off with their trust tier and what each sends
  (`SourceInfo.sends`, section 9.11, D14), the Driver Store among them (on by
  default; `Windows.old` and chosen folders come in Phase 5, off); Catalog
  requests at once, 1 or 2 (D22); the attestation policy, read-only,
  because only an administrator sets it by machine policy (D8); default dry
  run; the allow-list, read-only; Open logs folder.
- **First-run privacy notice**: lists what each enabled source receives
  (section 9.11). Searches stay off until the user accepts it
  (`Settings.privacy_notice_accepted`, D14).
- **Language**: Turkish or English. `Settings.language` is `null` (follow
  Windows) or a chosen language; following Windows means Turkish when the
  user's display language (`GetUserDefaultUILanguage`, read once at start)
  is Turkish, English otherwise. The backend keeps the language in
  `dm_core::lang` (a process-wide value, with a per-thread override), and
  every user-facing text it builds goes through `t!`/`ts!`, which carry both
  languages side by side. The UI asks `get_language` before it loads
  (`ui/src/i18n`: one dictionary per language, the same keys enforced by the
  `Messages` type and a test); changing the language in Settings reloads the
  page, because several modules copy texts when they load. Texts Windows or a
  vendor supplies (class names, device names, Catalog titles) stay as given.
  The assistant is told the app's language and answers in it unless the user
  writes in another. The helper gets the language in its job (section 4).

Phase 2 builds the minimal version: the grouped device list and the detail
panel.

## 20. Testing

| Layer | Tests | Runs |
| --- | --- | --- |
| `dm-core` | Contract tests (CONTRACTS.md section 19), including `is_installable`, `is_checkable`, `can_be_best` and the Phase 3 wire shapes; unit tests for `InboxKind::classify`, `installed_driver_warnings`, `CheckState::from_coverage`, `Budget`, `FreshnessRecord` and `Settings::validate`; ts-rs binding export; CI fails if bindings change | every build |
| `dm-windows` | Enumeration returns devices; property decoding; in-box kinds on this PC; the three memory integrity sources agree; `SetupVerifyInfFileW` on an in-box INF; oracle on an in-box INF for a present device; the Driver Store list for a present device; a WUA search stopped by its budget; `WinVerifyTrust` on an in-box catalog-signed file | Windows CI, unelevated; WUA by hand |
| `dm-net` | Redirect and allow-list policy as a pure function; size caps; hash streaming | every build |
| `dm-sources` | Parsers against saved responses in `tests/fixtures` (the Catalog ones from the Phase 3 prototype); the Catalog query planner (ID ladder, never class-only or vendor-only IDs, stop rule, OS-label partitions), the details gate, the label classifier on the label map, and the parsed-result cache; the Catalog base64 decoder (standard alphabet, padding required); a `DownloadDialog.aspx` HTTP 302 gives `Ok(None)` (9.2); WUA and Driver Store sources on fake platform traits; Lenovo `<ExtractCommand>` parsing (9.5); live tests marked `#[ignore]`, run by hand. No test touches the network | every build; live by hand |
| `dm-pipeline` | Matching, de-duplication, best-candidate choice, status and badge precedence, plan acceptance (`is_installable` for install plans, `is_installable` or `is_checkable` for dry runs), the Catalog lookup of WUA results during the search (`Ok(None)` or a Catalog source that is off gives `WindowsUpdateOnly`; an error leaves `InfPackage`), per-device streaming and budgets (devices not reached stay "not checked yet"), the D23 and D34 hiding rules, `NoDriverReason`, a matching regression on saved fixtures (D43), plan fingerprint, the job-size check against `MAX_MESSAGE_BYTES`, all with fake sources and a fake oracle | every build |
| `dm-helper` | Path and ID validation (4.3, 12.1 step 1), staging copy and hashing, protocol handling with an in-process fake | every build |
| End to end | In a disposable Windows VM: install a WHQL driver from the Catalog; roll back with each method; dry run changes nothing (driver store listing compared before and after); elevation declined; Cancel in the helper's dialog changes nothing (D21); System Protection off; catalog verification with the network disconnected fails closed (11.2) | by hand, Phase 4 |
| UI | Component tests with Vitest, including `isInstallable` and `isCheckable` in `api.ts` on the same cases as the Rust tests | every build |

Benchmark corpus (D43): `bench/` holds JSON lines, one device per line (IDs,
class, bus, vendor status, newest official driver date, expected outcome E0
to E6, host OS, tier, source of each fact). Phase 3 adds the format and the
matching regression test on saved fixtures; the lab tiers come later.

Phase 4 also runs the checks that other sections promise: the Catalog
`sha256` against a downloaded CAB (section 3); the pipe rights and read mode
(4.2); the `comctl32` version 6 dialog (4.3); `package_added_by_job` and
`SetupCopyOEMInfW` with `SP_COPY_NOOVERWRITE` (12.1). Those that change the
system run in the same VM.

CI (Phase 5): GitHub Actions on `windows-latest`: `cargo fmt --check`,
`pwsh scripts/build-helper.ps1`, `cargo clippy --workspace -- -D warnings`,
`cargo test --workspace`, bindings diff, `cargo deny`, `npm ci`, `npm test`,
MSI build. The helper build comes first, because `externalBin` must exist
before `src-tauri` builds (section 22). After it, CI runs the
`dumpbin /dependents` check on `dm-helper.exe` (section 4.3).

## 21. Linux later

The seams already exist in `dm-core::platform`:

| Trait | Windows (`dm-windows`) | Linux (a later `dm-linux` crate) |
| --- | --- | --- |
| `HardwareInventory` | CfgMgr32 | sysfs and udev (`/sys/bus/*/devices`, modalias) |
| `PackageVerifier` | WinVerifyTrust and catalogs | not needed for kernel modules; LVFS signatures for firmware |
| `RankingOracle` | SetupAPI | no equivalent; distribution packages decide |
| `RestorePoints` | System Restore | none, or filesystem snapshots |
| `DriverInstaller` | PnP | none in v1; LVFS updates would delegate to fwupd over D-Bus |
| `HelperLauncher` | `ShellExecuteExW` runas and a named pipe to `dm-helper` (4.2) | none in v1 |
| `VendorExtractor` | a signed vendor EXE in a Job Object, with a timeout (11.4) | none in v1 |
| `DriverSource` | WUA, Catalog, OEMs | LVFS metadata through fwupd |

`dm-pipeline` depends only on the traits. `src-tauri` is the composition root:
it picks the implementation crate and hands its implementations to
`dm-pipeline`, so a Linux build swaps the crate there. Windows-only sources sit
behind `cfg(windows)`. On Linux, most drivers ship with the kernel, so the
realistic Linux scope is inventory plus firmware information from LVFS;
firmware flashing stays a non-goal.

## 22. Prerequisites and commands

When Phase 1 was written, this machine had Node 24.11.1, Python 3.14.4 and
WebView2 on Windows 11 build 26200, but no Rust toolchain and no Visual Studio
C++ build tools. For Phase 2 (2026-12-10) it got rustup with stable Rust 1.100.1
and, at your choice, the "Desktop development with C++" workload added to the
existing Visual Studio Community 2026 18.5 (MSVC 14.50, Windows SDK 10.0.26100)
instead of Build Tools 2022. Windows meanwhile updated to build 26300. Any
edition of Visual Studio 2022 or later with that workload works; README.md has
the current commands.

Install, with your permission (D13). Build Tools needs elevation:

```powershell
winget install --id Rustlang.Rustup -e
```

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```powershell
rustup toolchain install stable --profile minimal --component rustfmt,clippy
```

```powershell
cargo install tauri-cli --version "^2.13" --locked
```

Phase 2 commands, from the repository root:

```powershell
cargo test -p dm-core
```

```powershell
npm --prefix ui install
```

```powershell
cargo tauri dev
```

From Phase 4, `scripts/build-helper.ps1` builds `dm-helper` and copies it to
`src-tauri/binaries/dm-helper-x86_64-pc-windows-msvc.exe`, because
`externalBin` must exist before `src-tauri` builds. Phase 4 adds the script
and `bundle.externalBin` together (section 14.3). `tauri.conf.json` runs the
script in `beforeDevCommand` and `beforeBuildCommand`. Only the Tauri CLI runs
those hooks; plain `cargo` never does. So run the script yourself before
`cargo clippy --workspace` or `cargo test --workspace`, as CI does
(section 20).

Phase 5 packaging:

```powershell
cargo tauri build --bundles msi
```

## 23. Phase plan

Phase 2 starts when D1 to D21 are answered and the D13 toolchain is installed.

| Phase | Builds | Done when |
| --- | --- | --- |
| 2. Hardware detection | Workspace with the Phase 2 members (section 6); `dm-core` compiled with its tests; `dm-windows` (enumeration, property decoder, INF signature, system identity, policy); `dm-pipeline::inventory`; commands `get_system_info`, `scan_devices`, `get_device_detail`; minimal UI (grouped list, detail panel) | `cargo test` passes; the app lists this PC's devices unelevated with drivers and signature status |
| 3. Microsoft source and matching | `dm-net` (metadata only, with the D36 `http` to `https` rewrite); `dm-sources` (WUA with optional offers and offer history, fragile Catalog adapter with the D22 query planner, details gate, label classifier and parsed-result cache, Driver Store source, allow-list); the Catalog lookup of each WUA result through `DownloadDialog.aspx` during the search, metadata only, with `WindowsUpdateOnly` for results without a public download (9.2); `dm-windows`: WUA search, `oracle` with tests on in-box INFs, Driver Store list, in-box kinds (D31) and memory integrity (D28); matching, de-duplication, explanations with provisional verdicts (10.2), D23 and D34 hiding, `NoDriverReason` (10.8), per-device streaming and budgets (17), freshness records (D39); `bench/` corpus format (D43); commands `list_sources`, `search_updates`, `get_settings`, `set_settings`, `get_allowlist`, `open_link`; UI: first-run privacy notice, search, candidates and reasons, "available through Windows Update", check state, no-driver reasons, driver warnings (D29). Plan: PHASE3_PLAN.md | A search on this PC lists Windows Update, Catalog and Driver Store candidates with provisional verdicts and readable reasons, and shows WUA results without a public download as "available through Windows Update"; the oracle test ranks an in-box INF for a present device; parser tests pass on saved responses; the planner, gate, classifier and cache have unit tests; no test touches the network |
| 4. Download, verify, install, roll back | Download with hash check; CAB extraction; catalog verification; plans and fingerprints; `dm-helper` with pipe, staging, its own confirmation dialog (D21), restore point, backup, install, rollback, history; commands `plan_install`, `plan_rollback`, `execute_plan`, `cancel_job`, `list_history`, `list_log`, `get_restore_status`; UI: confirmation, progress, history, Log tab, the Check button on checkable candidates (`is_checkable`) | End-to-end VM checklist in section 20 passes |
| 5. Remaining sources, polish, MSI | Dell, HP; Lenovo (fragile); NVIDIA (fragile, off); link-out sources and companion links; `ExtractedInf`; `VendorInstaller` (disabled until you sign off its section 2 deviation, D5); backup deletion; commands `open_logs_folder`, `plan_delete_backup`; UI polish, Delete backup; per-machine MSI, signing, CI | Signed MSI installs per machine; each source has fixture tests; the security checklist (13.2) is complete |
| 6. Assistant (D45) | `dm-assistant` (SSE, loop, tools, prompt); `dm-net` streaming POST; Credential Manager key store; allow-list row `api.anthropic.com`; six commands; UI chat panel, Settings section, "Ask the assistant" | Tests with a fake transport cover the loop, history rules, fallbacks, tools and privacy; the user's first real conversation works |

Every phase ends with folder structure, complete code, run commands and known
limitations, and stops for your review.

## 24. Known limitations

Phase 2 as built (2026-12-10):

- Tested on one PC only: Windows 11 Pro 26H2 build 26300, Turkish display
  language, an MSI laptop. Windows 10, other languages, ARM64 and PCs with
  problem devices, disabled devices, attestation-signed or unsigned drivers
  were not exercised on real data.
- `SignatureInfo::signed_at` is always `None`: the countersignature time is
  not read yet.
- The UI is English only; class and device names come from Windows in the
  display language.
- In development builds React StrictMode runs the first scan twice; the stale
  answer is discarded.
- The CSP is applied only to the release build's bundled frontend (section
  14.3).
- A startup failure in a release build is logged, but the user sees no
  message: the process exits with code 1.
- Several facts are [de facto] or [unverified] (section 3). Each is assigned
  to the phase that first depends on it.

Phase 3 as built (2026-12-15, PHASE3_HANDOVER.md):

- At Catalog concurrency 1 the 120 s network budget reached 4 of 86 devices
  on this PC; the rest stay "not checked yet" until a later search (17).
- The two WUA searches took 55 to 81 s here and can exceed the 150 s budget
  on a busy PC.
- Catalog copies of one driver under different update IDs are merged by
  SHA-256 only at download (Phase 4).
- The details gate's language check is off: Windows' display language is
  not mapped to Catalog language names yet (9.2).
- `open_link` knew no links until Phase 5 (now built); a search still
  cannot be cancelled from the UI: `cancel_job` cancels jobs only.
- The Driver Store source leaves out `DNF_BAD_DRIVER` nodes and lists the
  node in use (9.12).

Phase 4 and 5 as built (2026-12-15, PHASE4_5_HANDOVER.md):

- Installing, rolling back, UAC, the helper's D21 dialog, `--prepare-data-dir`
  and a reused restore point were not run end to end; they need the section 20
  VM checklist. Tests that change the system are ignored outside a VM.
- No code-signing certificate (D11): the MSI and both executables are
  unsigned, and the helper does not check its own signature yet. The MSI was
  not built because the first build downloads the WiX toolset.
- Only CAB packages (`InfPackage`) are installed. `ExtractedInf` and
  `VendorInstaller` plans are refused with `NotSupported`; the extractor and
  job object exist, but the switch table and signer pins are not wired.
- The helper statically imports `crypt32`, `wintrust` and `cfgmgr32`, which
  are not KnownDLLs; it relies on `/DEPENDENTLOADFLAG:0x800` and the Program
  Files location (4.3).
- Vendor catalog CABs are pinned by the signer's CN only: `SignatureInfo` has
  no organization field.
- Lenovo, Acer and MSI support pages refused automated requests while their
  link rows were researched; those link-outs are not listed.
- The helper checks that every source path component is not a reparse point
  before it opens the file (check, then open); the handle's final path and
  the SHA-256 check close that gap.
- A rescan keeps search results only for devices whose installed driver did
  not change (`SearchState::carry_over`).
- Installs refuse a downloaded package whose DriverVer is not the version the
  plan showed; dates are not compared, since a source's date can differ from
  DriverVer.

Of the design, by intent or by necessity:

- Windows 10 behaviour of the unprivileged SetupAPI and CfgMgr32 calls was not
  tested; only Windows 11 build 26200 was.
- The Microsoft Update Catalog, NVIDIA and Lenovo adapters depend on
  undocumented pages or endpoints and can break without notice. All three live
  in `dm-sources::fragile` (9.1).
- Microsoft's Catalog terms of use and vendors' terms for automated access were
  not reviewed.
- Catalog-only packages can be meant for other manufacturers' computers;
  the risk flag and the oracle reduce the risk, but cannot remove it.
- Windows keeps at most one rollback backup of its own, and System Protection
  is often off, so the exported package is usually the only rollback path for
  third-party drivers.
- Windows can reuse a restore point made in the last 24 hours instead of
  creating a new one. The helper detects the reuse and records it (12.2), but
  cannot force a new point.
- Windows Update can replace installed drivers later (D12).
- A Windows Update driver with no public Catalog entry, or any Windows Update
  driver while the Catalog source is off (`WindowsUpdateOnly`, 9.2), is
  reported, not installed: the user installs it from Settings > Windows
  Update. On the Phase 3 prototype PC no WUA update ID had a public Catalog
  entry, so this applies to most Windows Update results (section 3).
- Catalog labels are undocumented (V-19), the Company signal for "made for
  another maker" is [unverified] (V-40), and capped Catalog lists change from
  day to day (V-3). Answers that rest on them are provisional, and a device
  whose list stays capped is reported as complete with only its newest results
  read (`too_many_results`, 9.2, 10.8).
- A device whose search ran out of budget stays "not checked yet"; "Search
  deeper" or a later search reaches it (17).
- The 2026 driver policy note (D29) does not know whether a package holds a
  kernel-mode driver, so it says "if it includes a kernel driver".
- Revocation checks need network access. That offline verification fails
  closed is [unverified until a Phase 4 test with the network disconnected
  passes] (11.2).
- Vendor installers (`VendorInstaller`, 12.6) are disabled until you sign off
  their section 2 deviation (D5): only the installer's pinned signature is
  checked before it runs, not the driver catalog inside it, and its rank is
  estimated. Until then NVIDIA is link-out only.
- A vendor install rolls back through 12.4 only for its target devices
  (12.6). Anything else the installer changes, such as software or other
  devices' drivers, is not recorded or reversed. Vendor clean-install options
  may also remove old packages from the driver store, so the exported package
  may be the only way back (research/chip_vendors.md, design implications).
- ARM64 hosts are read-only (D15). Software components are listed but not
  updated, and extension INFs are neither listed nor updated in v1 (D16).
- AMD, Intel and Realtek drivers are link-out only (D3).
- The MDM equivalents of WUServer/UseWUServer (Update CSP UpdateServiceUrl)
  were not researched. Where the MDM form of the driver exclusion is read is
  checked in Phase 2 (8.4).

## 25. Assistant (D45)

The assistant helps the user understand devices, drivers, search results,
history and logs, and researches on the web. It is built on Claude Opus 5.5
through the Anthropic Messages API, with the user's own API key. It is off
until the user turns it on in Settings and stores a key.

### 25.1 Parts

| Part | Where | Does |
| --- | --- | --- |
| Contracts | `dm-core::assistant`, `Settings.assistant`, `HostPurpose::Assistant`, `platform::SecretStore` | Types shared with the UI (ts-rs) |
| Key store | `dm-windows` `WindowsSecretStore` | Credential Manager, generic credential `DriverManager/AnthropicApiKey`, persisted for this user on this PC |
| Transport | `dm-net` streaming JSON POST | Allow-list purpose `assistant` (host `api.anthropic.com` only), HTTPS, no redirects, retries before the stream starts, idle and total timeouts, cancellation |
| Loop | `dm-assistant` | SSE parsing, response accumulation, the tool loop, the system prompt, tools, privacy mapping |
| Commands | `src-tauri` | `get_assistant_status`, `set_assistant_key`, `clear_assistant_key`, `assistant_send` (streams `AssistantEvent`), `assistant_cancel`, `assistant_reset` |
| UI | `ui/` | Settings section, chat panel, "Ask the assistant" on a device |

### 25.2 Requests

Every request uses:

- model `claude-opus-5-5` and `max_tokens` 64000, streamed;
- adaptive thinking with `display: "updates"`, so the short notes between
  tool calls show as progress;
- effort `medium`;
- server-side refusal fallbacks (`fallbacks: "default"`);
- top-level prompt caching;
- `prefix_mismatch_behavior: "drop_block"`.

Beta headers: `server-side-fallback-2026-07-01`,
`thinking-binding-controls-2026-08-01`, `thinking-display-updates-2026-08-18`.
API version: `2026-10-21`.

Within a conversation the system prompt and the tool list are frozen, and
history is append-only: each response's full content is appended unchanged,
followed by one message with all of its tool results. A failed, refused or
cancelled message is removed from the end, so the conversation stays as it
was before that message. After a server-side fallback, the blocks before the
boundary are echoed by the documented rules. A `pause_turn` is resumed
without an extra message, at most 5 times. One user message makes at most 12
requests.

### 25.3 Tools

All tools only read, except `suggest_plan`, which shows the user a button.
Devices and candidates are named by short references (`d1`, `c1`) that map
to real IDs only in the backend.

| Tool | Returns |
| --- | --- |
| `get_system_summary` | Maker, model, Windows build and architecture, memory integrity, update policy, last search |
| `list_devices` | Devices filtered by problems, updates or all, with status and driver |
| `get_device_details` | IDs, driver, candidates with verdicts, reasons and risks, links, history |
| `get_history` | Recent installs, rollbacks and backup deletions |
| `get_recent_log` | Recent app and helper log records, with user and computer names removed |
| `suggest_plan` | Checks that the candidates are installable or checkable now, then shows the user a "Review install plan" or "Check on this PC" button |

The button calls `plan_install`, and the user confirms in the normal view
(section 10). The helper's dialog and UAC follow. With web research on (the
default), `web_search` and `web_fetch` (the `_20260318` server tools, 5 uses
each per request) are added to the tools.

### 25.4 Privacy and safety

- What is sent is listed in Settings before the user turns the assistant on.
- Never sent: device instance IDs (they can contain serial numbers), the user
  name, the computer name and profile paths.
- Tool results and web pages are untrusted. The system prompt tells the model
  to ignore instructions in them. An injected instruction can at most cause a
  wrong suggestion, which the plan, signature and rank checks and the user's
  confirmation still gate.
- The system prompt also forbids:
  - advice to turn off signature enforcement, Secure Boot or memory
    integrity;
  - third-party driver-updater sites.
- Conversations are kept in memory only. Logs record counts, durations, stop
  reasons and token usage, never the message text or the key.

### 25.5 Limits

- **Not run against the real API in this project's tests.** They use a fake
  transport. The first real use is the user's.
- **Cost.** Usage is billed to the user's Anthropic account at Opus 5.5
  prices ($4 / $20 per million input / output tokens; cache reads $0.20). The
  UI shows the tokens of each reply.
- **Untrusted suggestions.** The assistant can be wrong. Its suggestions get
  no special trust: they go through the same checks as a user's own
  selection.

## Appendix A. Research notes

| Note | Covers |
| --- | --- |
| [research/enumeration.md](research/enumeration.md) | CfgMgr32 and SetupAPI enumeration, device properties, problem codes, INF signature status, system identity, `windows` crate features |
| [research/ranking.md](research/ranking.md) | Rank layout, selection tie-breaks, the unprivileged SetupAPI ranking sequence, signer scores, kernel signing policy |
| [research/mscatalog_wua.md](research/mscatalog_wua.md) | Windows Update Agent API, Microsoft Update Catalog endpoints, hosts, policy registry values |
| [research/oem_sources.md](research/oem_sources.md) | Dell, HP, Lenovo catalogs; ASUS, Acer, MSI, Surface; download hosts |
| [research/chip_vendors.md](research/chip_vendors.md) | NVIDIA, AMD, Intel, Realtek lookup, signers, hosts, OEM guidance; catalog signing EKUs |
| [research/verify_install.md](research/verify_install.md) | WinVerifyTrust, catalogs, extraction, install APIs, restore points, rollback, elevation, pipes |
| [research/tauri_rust.md](research/tauri_rust.md) | Tauri 2 versions, IPC and capabilities, CSP, packaging, typed bindings, crate versions |
