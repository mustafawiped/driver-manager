# Driver Manager

A driver manager for Windows 10 and 11 (x64), built with Tauri 2, Rust and React.
It lists the hardware in a PC with its installed drivers and their signature status.
Later phases will find newer drivers from trusted sources only, verify them and
install them after you confirm.

The full requirements are in [docs/SPEC.md](docs/SPEC.md), the design in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and the types shared by Rust and the UI
in [docs/CONTRACTS.md](docs/CONTRACTS.md).

## Status

Phase 2 of 5 (hardware detection) is built. The app:

- lists this PC's devices grouped by Windows setup class, without administrator rights
  and without changing anything;
- shows each device's current driver: version, date, provider, INF, the signature of
  its catalog and the decoded driver rank;
- shows the PC's manufacturer, model, Windows build and the policies that limit
  driver updates (managed or read-only);
- writes a structured log of what it does.

It does not search for, download or install drivers yet. That is Phase 3 (search)
and Phase 4 (download, verify, install, roll back).

## Prerequisites

- Windows 10 or 11, x64. WebView2 Runtime (part of Windows 11; on Windows 10 install
  the Microsoft Edge WebView2 Runtime if it is missing).
- Rust through rustup. `rust-toolchain.toml` selects the stable toolchain with
  rustfmt and clippy, and rustup installs it on first use.
- The MSVC linker and a Windows SDK: Visual Studio 2022 or later, any edition
  including Build Tools, with the "Desktop development with C++" workload. This
  repository was built with Visual Studio Community 2026 (MSVC 14.50, Windows SDK
  10.0.26100).
- Node.js 24 and npm.
- The Tauri CLI:

```powershell
cargo install tauri-cli --version "^2.13" --locked
```

## Run the app

From the repository root:

```powershell
npm --prefix ui install
```

```powershell
cargo tauri dev
```

`cargo tauri dev` starts the UI's Vite server on port 1420, builds the Rust side and
opens the window. The app runs unelevated.

## Checks

```powershell
npm --prefix ui run check:bindings
```

```powershell
cargo test --workspace
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo fmt --all -- --check
```

```powershell
npm --prefix ui test
```

```powershell
npm --prefix ui run build
```

- `cargo test` includes `crates/dm-windows/tests/live.rs`, which scans the PC it runs
  on. It only reads, needs no administrator rights and takes a few seconds. One more
  live test, `scan_matches_setupapi`, compares the scan with a second, independent
  SetupAPI reader; it is ignored by default. Run it with
  `cargo test -p dm-windows -- --include-ignored`.
- `cargo test -p dm-core` also writes the TypeScript bindings into `ui/src/bindings`
  (ts-rs; the folder is set in `.cargo/config.toml`).
- `check:bindings` regenerates the bindings into a temporary folder and fails if they
  differ from the ones in `ui/src/bindings`. Run it before `cargo test`, which rewrites
  `ui/src/bindings` and would hide a difference.

## Preview the UI in a browser

The UI can run in a normal browser with the Tauri commands answered from a fixture:

```powershell
npm --prefix ui run dev
```

Then open http://localhost:1420/preview.html. Add `?state=managed`, `readonly`,
`error`, `empty`, `loading` or `statuses` to see the other states. They also apply to a
local snapshot (below); there `statuses` gives three third-party drivers sample statuses.

To preview this PC's real devices instead of the fixture, write a snapshot first.
`--all` includes disconnected devices, which the "Show disconnected devices" switch needs:

```powershell
cargo run -p driver-manager --example dump_snapshot -- ui/src/dev/snapshot.local.json --all
```

The snapshot can contain device instance IDs with serial numbers in them, so
`ui/src/dev/*.local.json` is git-ignored. Delete the file to go back to the fixture.

## Logs

The app writes JSON lines to `%LOCALAPPDATA%\DriverManager\logs\app\`, one file a day,
and keeps 14 files. Set `DM_LOG` to change the filter, for example `DM_LOG=debug`.
Debug builds also print readable lines to the console.

## Layout

```text
crates/
  dm-core/       shared types and contracts; no Windows calls; the TypeScript bindings come from here
  dm-windows/    the only crate with unsafe code: SetupAPI, CfgMgr32, catalog signatures, SMBIOS, policies
  dm-pipeline/   inventory scan and device status; source and install traits come in later phases
src-tauri/       the app: Tauri commands, state, logging, window and content security policy
  examples/dump_snapshot.rs   writes a real InventorySnapshot for the browser preview
ui/              React 19 + Vite + TypeScript front end; DESIGN.md describes the visual system
docs/            specification, architecture, contracts and research notes
```

## Icons

`src-tauri/icons/app-icon.svg` is the source. To regenerate the icons:

```powershell
cargo tauri icon src-tauri/icons/app-icon.svg
```

The command also writes Android, iOS, macOS and Microsoft Store icons. Only the
Windows files are kept: `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`,
`icon.png` and `icon.ico`.
