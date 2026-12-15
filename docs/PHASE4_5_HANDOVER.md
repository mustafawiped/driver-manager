# Phase 4 and 5 handover: install, roll back, remaining sources, packaging

Date: 2026-12-15. Status: built and checked on this PC without changing the system;
waiting for your review. Not committed yet. The end-to-end install check (ARCHITECTURE.md
section 20) needs a disposable VM and was not run.

You asked to build all remaining phases at once. Phase 4 and Phase 5 were built together
by four parallel work streams, then integrated, reviewed independently and fixed.

## What Phase 4 and 5 add

- **Download and verification (11).** Downloads are HTTPS only, through the allow-list
  (`HostPurpose::Download`). Each goes to a `.part` file with a size cap and is hashed
  while streaming; it is renamed only when the hash matches. CABs are extracted under the
  11.3 rules: no traversal, no reserved names, count and size caps, nothing executed.
  Packages are verified with WinVerifyTrust: the catalog, WHQL or attestation policy, and
  the INF plus every `[SourceDisksFiles]` file as catalog members.
- **Check (dry run).** The app downloads, verifies and lets Windows rank the package on
  this PC, then stores the verdict on the candidate (`checkedAt`, shown as "Checked on
  this PC"). A dry run never starts the helper.
- **Plans and fingerprints.** `plan_install`, `plan_rollback` and `plan_delete_backup`
  list each item, the devices the package also affects, the risks and the restore-point
  plan. `execute_plan` builds the plan again and refuses with `PlanChanged` when its
  fingerprint differs. It also refuses when the downloaded package's DriverVer is not the
  version the plan showed.
- **The elevated helper (`dm-helper.exe`, 4.3, 12.1).**
  - It is its own package with a `requireAdministrator` manifest, a static CRT and no
    `VCRUNTIME` imports. It is hardened at start: DLL search order, mitigations and an
    install-location check in release builds.
  - The app starts it with `runas` and talks to it over a named pipe with an admin-only
    DACL, a nonce, and PID checks in both directions.
  - It validates every path and ID, reads the package while impersonating the user, and
    stages and hashes it into an admin-only folder, where it verifies the package again.
  - It shows its own confirmation dialog (D21), creates a restore point, exports a
    backup, installs on the planned devices only and appends history. One job per run.
- **Rollback and backup deletion (12.4, Phase 5).** Rollback uses Windows' own rollback,
  the exported backup or package removal, as 12.4 allows. Backups can be deleted from
  History.
- **History, logs and restore status.** The History view reads
  `%ProgramData%\DriverManager\history.jsonl`. The Log tab reads the app and helper JSON
  logs. `get_restore_status` reads whether System Protection is on.
- **D12.** A device whose driver changed after this app installed one shows "Changed by
  Windows".
- **Phase 5 sources.**

  | Source | Kind | Applies to | Default |
  | --- | --- | --- | --- |
  | Dell | official catalog, signed CAB | Dell PCs | on |
  | HP | official catalog, signed CAB | HP PCs | on |
  | Lenovo | fragile | Lenovo PCs | on |
  | NVIDIA | fragile | NVIDIA display devices | off |

  Link-out sources: ASUS, Acer, MSI, Surface, AMD, Intel and Realtek. There are also
  companion-software links for input devices. `open_link` opens a page only if the URL
  came from backend state and its host is on a `linkOut` row of the allow-list.
- **Packaging and CI.**
  - Per-machine MSI with the helper as `externalBin`.
  - A WiX fragment whose deferred custom action runs `dm-helper --prepare-data-dir`. It
    deletes a planted or loosened `%ProgramData%\DriverManager` without following
    reparse points, then recreates it with the protected DACL.
  - `scripts/sign.ps1`, `build-helper.ps1` and `check-helper-imports.ps1`.
  - `deny.toml` and `.github/workflows/ci.yml`.
- **UI.** The UI adds:
  - checkboxes and "Install selected";
  - Check buttons;
  - the confirmation view (risks, restore point, dry-run switch);
  - live progress with Cancel;
  - History with Roll back and Delete backup, and the Log tab;
  - Settings (sources, Catalog concurrency, default dry run, logs folder);
  - vendor and companion links.

## Commands

All 18 commands of CONTRACTS.md section 18 are registered. The ACL (`build.rs`,
`capabilities/main.json`) grants exactly those.

## Checks (this PC, Windows 11 26300, no system changes)

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace` | 569 pass, 0 fail; 17 ignored (VM-only and live) |
| `cargo deny check` | advisories, bans, licences, sources ok |
| `npm --prefix ui test` / `run build` | 150 tests pass / build ok |
| `scripts/check-helper-imports.ps1` | no C runtime DLL imports |
| `cargo tauri build --bundles msi` | MSI built (4.94 MiB); contents checked read-only, not installed |
| Live, read-only | WinVerifyTrust on signed, tampered and unsigned files; restore status; the pipe DACL refuses an unelevated client; known folders; the Driver Store package path of every installed driver is under `FileRepository` |
| Release build over CDP | see below |

In the release build, checked over CDP:

- The UI renders and the CSP is active (`eval` refused). There are no console errors.
- The scan found 197 devices, and every device detail opened.
- `get_restore_status` reports System Protection off on this PC.
- History is empty, and the log returns records.
- 31 vendor links are shown.
- Unknown plan, history and job IDs are refused with `notFound`. An empty plan is refused
  with `invalidInput`.
- A Driver Store search ran in the app. The Driver Store had no installable or checkable
  candidate on this PC: 23 were "same" and 2 "lower rank". So a real dry run there would
  need a Catalog download, which was not done without your consent. Plan creation
  correctly refused a "same" candidate.
- The temporary `settings.json` and `freshness.json` were deleted afterwards.

## Independent review

A separate reviewer read the Phase 4/5 code. It found nothing critical. It reported that
these held up:

- the pipe handshake, and the parent and PID checks;
- the impersonated reads and the staging hashes;
- catalog verification;
- CAB and path checks;
- download allow-listing;
- frame decoding;
- the job-object extractor.

Fixed after the review:

| # | Finding | Fix |
| --- | --- | --- |
| 1 | After a successful install, a failure in post-processing deleted the backups and wrote no history | Once Windows reports the install, the helper reads the devices itself, keeps the backups and always writes history; the outcome is `Failed` ("installed, but…") when it cannot confirm everything |
| 2 | A device Windows could not rank was left out of the also-affected and boot-critical checks (app and helper) | Both the app and the helper now stop the item (`Platform`) before anything changes |
| 3 | The helper's dialog showed the risks and affected devices the app sent | The dialog is built from the helper's own ranking, device facts and verified signature; every risk it finds must have been acknowledged, or the item is blocked. Details open expanded. The app checks the same risks before the UAC prompt, so a package found attestation-signed only after download is planned again instead of failing after elevation |
| 4 | When the pipe broke, the job summary overwrote outcomes the helper had already reported | Reported outcomes are kept; test added |
| 5 | The downloaded package's version was not compared with the plan | `PlanChanged` when DriverVer differs from the shown version; test added |
| 6 | A package added to the store was left behind when Windows kept the old driver | The same cleanup as "no device moved" (deleted without force) |
| 7 | A failed history write was only logged | The item becomes `Failed` (`HelperFailed`) with the error and the kept backup folders; an Error log line is sent |
| 8 | Backups already exported were left behind when a later backup failed | The earlier backups are removed |
| 9 | The helper's history read could fail or under-read past 64 MiB | A file over the cap blocks rollback and backup deletion; otherwise it is decoded lossily, line by line |
| 10 | The helper accepted reserved DOS names (`NUL`, `COM1`) in paths | Refused in every path component, with the extractor's rule |
| 11 | Rollback method 2 picked the best node, not the recorded one | Only a node whose version and date match the record is used; otherwise method 2 is not tried |
| 12 | A scan or search could start at the same moment as a job | One lock now covers scans, searches and jobs (`AppState::begin_activity`); test added |
| 14 | A timed-out restore-point BEGIN could let the job continue | The job stops before any change, even with "continue without a restore point"; END is never sent for it, and later restore-point calls are refused |

Also changed because of the review: an install the helper recorded as `Failed` after it
changed a device (a failed health check, or the case of finding 1) can now be rolled back
from History; before, only `Installed` entries could.

Left as documented limitations: finding 13 (the reparse-point walk is check-then-open,
mitigated by the handle-based final-path check and the hash), and the design gaps below.

## Changes to the design

- **Rescan keeps search results.** A rescan (the UI rescans after every job) keeps the
  results of devices whose installed driver did not change (`SearchState::carry_over`). A
  device whose driver changed drops its results and shows "not checked yet". A search of
  an older scan that finishes late is dropped.
- **Driver Store packages are read from `FileRepository`.** `StoreDriver::package_inf`
  holds the path from `SetupGetInfDriverStoreLocationW`. `%windir%\INF\oemNN.inf` has
  none of the package's files next to it.
- **The MSI does not set the data folder's ACL itself.** WiX permission tables would
  follow a planted junction as SYSTEM, so the helper's `--prepare-data-dir` mode does it
  (section 18).
- **`DiskSpace` trait and `DriverCandidate::checked_at`** were added to dm-core.
  `SourceError::SignatureInvalid` was added for vendor catalog CABs.

## Known limitations

- **Not run end to end.** Installing, rolling back, UAC, the D21 dialog with its
  manifest, `--prepare-data-dir`, and a reused restore point were not run. They need the
  VM checklist (section 20). Tests that change the system are
  `#[ignore = "VM only: changes the system"]`.
  Also VM-only: whether `DiInstallDriverW` leaves the package in the store when it
  reports `NotBetter`; real `SetupCopyOEMInfW` failures; whether an exported
  package's DriverVer equals the recorded driver version and date (rollback method 2
  depends on it); the expanded dialog; a slow restore-point BEGIN.
- **Unsigned.** There is no code-signing certificate (D11). The MSI and both executables
  are unsigned. The helper does not yet check its own Authenticode signature, which D10
  asks for once a certificate exists.
- **The MSI was built but not installed.** `cargo tauri build --bundles msi` (WiX 3.14.1,
  downloaded and hash-checked by Tauri) produced
  `target\release\bundle\msi\Driver Manager_0.1.0_x64_en-US.msi` (4.94 MiB, SHA-256
  `5AC6DB89F1B8A5DDB50AC4112177893564E1CD3CB9CABD0B31AD8BF25DEF8725`). Read back with
  WiX `dark` (read-only):
  - per-machine (`ALLUSERS=1`) into `ProgramFiles64Folder\Driver Manager`;
  - `PrepareDataDir` is deferred, not impersonated, after `InstallFiles`, condition
    `NOT REMOVE~="ALL"`;
  - the HKLM `Software\DriverManager\DataDirPrepared` key path is present;
  - downgrades are refused (`bundle.windows.allowDowngrades: false`, "A newer version of
    Driver Manager is already installed.");
  - the packaged helper is byte-identical to the built one. The packaged app differs
    only in Tauri's 3-byte bundle-type marker ("MSI" instead of "UNK").

  Installing it would run the helper as SYSTEM and change `%ProgramData%`, so it belongs
  to the VM checklist. Tauri's own template adds the following, all left as Tauri sets
  them:
  - a deferred PowerShell step that downloads the WebView2 bootstrapper, but only when
    WebView2 is missing;
  - HKCU shortcut keys;
  - the manufacturer "drivermanager".

  `signCommand` also runs on WiX's own extension DLLs during the build.
- **Only CAB packages are installed.** `ExtractedInf` (Dell, HP, Lenovo EXE packages)
  and `VendorInstaller` (NVIDIA, D5) plans are refused with `NotSupported`. The extractor
  code and job object exist, but the switch table and signer pins are not wired to plans.
  On Dell, HP and Lenovo PCs their candidates are therefore shown but cannot be installed
  yet.
- **Restore point reuse.** Windows reuses a restore point made in the last 24 hours. As
  12.2 says, the helper then changes nothing unless you chose "continue without a new
  restore point". In practice a second install within a day needs that choice.
- **Static imports.** The helper still statically imports `crypt32`, `wintrust` and
  `cfgmgr32` (non-KnownDLLs). It relies on `/DEPENDENTLOADFLAG:0x800` and the Program
  Files location. That flag is unverified for an EXE's own imports.
- **Signer pins.** Vendor catalog CABs are pinned by the signer's CN only; `SignatureInfo`
  has no organization (O) field.
- **Unreachable link pages.** Lenovo, Acer and MSI support pages, SteelSeries GG and the
  Microsoft Mouse and Keyboard Center refused automated requests during the build. Their
  link-outs are not listed. This PC (an MSI laptop) therefore shows no maker link.
- **Unverified HP switches.** The HP SoftPaq extract switches (`-e -s -f<dir>`) are
  unverified.
- **No data folder.** If `%LOCALAPPDATA%` is unknown, downloads go to the temporary
  folder and the helper refuses them (the source must be under
  `%LOCALAPPDATA%\DriverManager\work`).
- **Two rollback derivations.** The UI derives rollback availability itself
  (`ui/src/lib/history.ts`) as well as the backend. Both agree in meaning.
- **Earlier phases.** The Phase 2 and 3 limitations (ARCHITECTURE.md section 24) still
  apply.

## Open questions for you

1. Run the VM checklist (section 20) before relying on installs.
2. Whether to install the MSI on this PC before the VM checklist has passed (it puts the
   helper in Program Files; the app can then install drivers for real).
3. A code-signing certificate (D11), or keep development builds unsigned.
4. Whether to wire `ExtractedInf` for Dell, HP and Lenovo now (switch table and signer
   pins), and whether to accept the D5 deviation for vendor installers.
5. Commit: nothing is committed. Phases 3, 4 and 5 are in the working tree.
