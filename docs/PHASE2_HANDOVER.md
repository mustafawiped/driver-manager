# Phase 2 handover: hardware detection

Date: 2026-12-10. Status: accepted by the user on 2026-12-10, with the four design changes,
D22-D44 as recommended, and a git repository (first commit 0d4f9a9).

## What Phase 2 does

The app lists this PC's hardware and its installed drivers, without administrator rights
and without changing anything:

- every device, grouped by Windows setup class, with a filter;
- for each device: hardware and compatible IDs (decoded), location, parent, state, and the
  installed driver: version, date, provider, INF, the signature of its catalog (Microsoft
  WHQL, in-box, attestation, publisher-signed, unsigned) and the decoded driver rank;
- the PC's identity (manufacturer, model, board, firmware, Windows build) and the policies
  that limit driver updates (report-only and read-only banners);
- a structured JSON log of what it does.

It does not search, download or install drivers. Search is Phase 3; download, verification,
restore point, install and rollback are Phase 4. Until a search runs, most devices show no
badge ("Unknown"): that means "not compared with any source yet", not "something is wrong".

## Folder tree

```text
crates/dm-core/       shared types and contracts; TypeScript bindings are generated from here
crates/dm-windows/    all unsafe Win32 code: CfgMgr32, SetupAPI, catalog signatures, SMBIOS,
                      registry policies, the system catalog lookup (syscat.rs)
crates/dm-pipeline/   inventory scan and device status rules
src-tauri/            the app: commands, state, logging, window, CSP, capabilities
ui/                   React 19 + Vite + TypeScript; DESIGN.md describes the visual system
docs/                 SPEC, ARCHITECTURE, CONTRACTS, research/ (evidence and proposals)
```

## Commands

See README.md for prerequisites. From the repository root:

```powershell
npm --prefix ui install
cargo tauri dev
```

Checks (all pass on 2026-12-10):

| Check | Result |
| --- | --- |
| `npm --prefix ui run check:bindings` | bindings match (82 files) |
| `cargo build --workspace --all-targets` | 0 warnings |
| `cargo test --workspace` | 143 passed; plus `scan_matches_setupapi` (ignored by default) passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo fmt --all -- --check` | clean |
| `npm --prefix ui test` | 105 passed (13 files) |
| `npm --prefix ui run build` | builds |
| Release build (`cargo tauri build --no-bundle`), run once | CSP active, no console errors or CSP violations, fonts load; 183 present devices scanned in 0.65 s |

## Independent review

Four reviewers checked Phase 2 independently, and a second agent tried to refute each
finding. Notes and evidence are kept outside the project (scratch folder).

- **Data accuracy:** every one of the 222 devices on this PC was compared field by field with
  Windows' own tools (Get-PnpDeviceProperty, pnputil, the registry, Get-AuthenticodeSignature,
  SetupVerifyInfFileW on 458 INFs). No wrong value was found.
- **Findings:** 50 in total, 0 refuted (38 confirmed, 12 partly). All were fixed except where
  noted below. The most important:
  - a signature check that ran and failed showed as "Not checked"; it now shows Unsigned or
    Untrusted, and in-box INFs whose catalog is missing are checked through the system
    catalog database;
  - the filter did not fold Turkish İ/ı;
  - a collapsed group could not be reached again by keyboard;
  - release builds could lose the panic log line, and startup failures were not logged;
  - overlapping scans could leave the backend on an older snapshot than the UI;
  - device instance IDs (which can hold USB serial numbers) and the account name were logged;
  - "No driver needed" for driverless devices was inferred; it now reads Windows'
    `CM_DEVCAP_RAWDEVICEOK` capability.
- **New in the UI after review:** a "Show hidden devices" switch, off by default as in Device
  Manager (28 devices on this PC are hidden by Windows), and "Could not be verified" for a
  signature check that could not run.

## Changes to the design during Phase 2

These need your review, because they change or extend what was approved:

1. **Devices that run without a driver** count as "No driver needed" (ARCHITECTURE 8.3). This
   widens D17. On this PC it covers two Bluetooth services and an Intel tile device.
2. **Hidden devices** are hidden by default (ARCHITECTURE 8.1, 19).
3. **An `oem<N>.inf` is never reported as "Ships with Windows"**, even when Windows scores it
   as in-box; its tier comes from the catalog's EKUs (ARCHITECTURE 8.2).
4. **Device IDs in logs are redacted**: the instance part is replaced by a stable hash
   (ARCHITECTURE 16).

## Known limitations

- Tested on one PC only (Windows 11 Pro 26H2 build 26300, Turkish, MSI laptop). Problem
  devices, disabled devices, attestation-signed and unsigned drivers did not occur on real
  data; unit tests cover them.
- The signing time of a signature (`signedAt`) is not read yet.
- The UI is English only; class and device names come from Windows in its display language.
- In development builds React StrictMode runs the first scan twice; the stale answer is
  discarded.
- The CSP is applied only in release builds (not in `cargo tauri dev`).
- A startup failure in a release build is logged, but the user sees no message.
- The EKU 1.3.6.1.4.1.311.10.3.39 is labelled "EV WHQL signing", a descriptive placeholder:
  its official English name was not found in Microsoft documentation.
- `rust-toolchain.toml` uses the stable channel; Phase 2 was built and tested with 1.100.1.
  Pinning the exact version needs a toolchain download that failed for network reasons.
- The project is not under version control yet.

## Open questions for you

1. **Version control.** Shall I create a git repository and commit the Phase 2 baseline?
2. **Decisions D22-D44** from the older-hardware research are proposed in
   [research/legacy_decisions.md](research/legacy_decisions.md), with the evidence in
   `research/literature_review.md`, `legacy_hardware.md`, `competitors.md` and
   `benchmark_plan.md`. Phase 3 does not start before you approve or change them.
3. **The four design changes above.**
