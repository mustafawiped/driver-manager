# Requirements baseline (as given, 2026-12-07)

> Verbatim copy of the brief this project is built from. Do not edit; record
> changes as decisions in `ARCHITECTURE.md` (section "Decisions") instead.

## Role
You are a senior systems engineer with deep experience in Windows driver
architecture (PnP, INF files, driver signing), Rust systems programming,
and desktop app development with Tauri.

## Goal
Build a desktop application that:
1. Detects the hardware of the machine it runs on (CPU/chipset, GPU,
   network, audio, storage controllers, keyboard, mouse and other PnP devices).
2. Shows the installed driver for each device (version, date, provider,
   signature status).
3. Finds the newest compatible driver from TRUSTED sources, downloads it,
   verifies it, and installs it only after the user confirms.

## Tech stack
- Shell: Tauri 2
- Backend: Rust (stable), tokio, reqwest, serde, the `windows` crate for
  SetupAPI / CfgMgr32 / WMI
- Frontend: Vite + React + TypeScript
- Target platform (v1): Windows 10/11 x64. Design the hardware and driver
  layers behind traits so Linux (sysfs/udev, LVFS/fwupd) can be added later.

## Hardware detection requirements
- Enumerate devices via SetupAPI/CfgMgr32 (not just WMI) and collect:
  Hardware IDs, Compatible IDs (e.g. PCI\VEN_10DE&DEV_2684&SUBSYS_...),
  device class, current driver version/date/provider/INF name, and
  problem code (e.g. Code 28 = no driver installed).
- Also collect system manufacturer, model and SKU, because OEM laptops often
  need the OEM's driver rather than the chip vendor's.
- Keyboards and mice usually use Windows' built-in HID drivers. Report
  them as "no driver needed" and optionally link to the vendor's companion
  software. Don't invent driver packages for them.

## Driver sources (in priority order)
1. Microsoft Update Catalog / Windows Update (WHQL-signed)
2. OEM support sites (Dell, HP, Lenovo, ASUS…), matched by system model/SKU
3. Chip vendors (NVIDIA, AMD, Intel, Realtek), using official endpoints only
Rules:
- HTTPS only, official vendor domains only. Keep an allow-list in config.
- No third-party driver mirrors, forums or file-sharing sites, ever.
- Put each source behind a `DriverSource` trait. Where no official API
  exists, isolate the scraping in one module and mark it clearly as fragile.
- If you are not sure an endpoint or API exists, say so explicitly. Do not
  invent URLs or response formats.

## Matching logic
- Rank candidates the way Windows does: exact Hardware ID before Compatible
  ID, then OS version/architecture fit, signature, date and version.
- Never offer a "newer" driver that ranks lower than the installed one.
- Produce a human-readable explanation for each match ("why this driver").

## Security & safety (non-negotiable)
- Check the Authenticode signature and catalog (.cat) signature of every
  package before installing. Reject unsigned or untrusted packages.
- Verify hashes when the source publishes them.
- Extract into an isolated temp directory. Never execute vendor installers
  silently without user consent.
- Create a System Restore point before installing. Support rollback
  (pnputil, keep the previous driver package).
- Ask for elevation only for the install step. Detection and search run
  unprivileged.
- Dry-run mode that shows what would change without changing anything.
- Write a structured log of every action (tracing crate).

## UI
- Device list grouped by class, with status badges:
  Up to date / Update available / Missing driver / Unknown.
- Detail panel showing hardware IDs, current driver, candidate drivers, source
  and signature info.
- Download/install progress, plus an "Install selected" batch action
  with a confirmation dialog.
- Log/history view with rollback buttons.

## Non-goals (v1)
- BIOS/firmware flashing
- Unsigned or modified drivers
- Kernel-mode code of our own

## How to work
Work in phases. At the end of each phase, stop and wait for my review:
1. Architecture doc: module diagram, Rust crate layout, Tauri command API
   (typed IPC contracts), data models, and error handling strategy.
2. Hardware detection: Rust module, unit tests, minimal UI listing devices.
3. One driver source end to end (start with the Microsoft Update Catalog),
   plus the matching engine.
4. Download, verification and install pipeline with restore point
   and rollback.
5. Remaining sources, UI polish, packaging (MSI via Tauri bundler).

For each phase, give the folder structure, complete compilable code (no
placeholders like "// implement here"), the commands to run it, and the
known limitations. If a requirement is ambiguous or technically unsafe,
raise it before writing code. Start with Phase 1.
