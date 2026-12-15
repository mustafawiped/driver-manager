# Driver Manager

A driver manager for Windows 10 and 11 (x64), built with Tauri 2, Rust and React. It lists
the PC's hardware with its drivers and signatures, finds newer drivers from trusted sources
only, verifies them and installs them after you confirm, with a restore point, a backup of
the previous driver and a rollback.

- Searches Windows Update, the Microsoft Update Catalog, the Driver Store and the Dell, HP
  and Lenovo catalogs; links to official pages for other makers.
- Dry-run check: download, hash, signature, catalog and Windows' own ranking, no install.
- Installs through a separate elevated helper (`dm-helper.exe`) that shows its own
  confirmation dialog and records history.
- Optional assistant (Claude, with your own Anthropic API key) that explains devices,
  results and logs and can suggest a plan for you to review.
- Turkish or English interface; follows Windows' display language unless you pick one in
  Settings.
- Updates itself from GitHub releases (signed with the updater key; can be turned off in
  Settings).

> **Not verified on real hardware:** installing, rolling back and the helper's UAC flow.
> Try installs in a disposable VM, not on a PC you rely on. Builds are unsigned.

Docs: [SPEC](docs/SPEC.md) · [ARCHITECTURE](docs/ARCHITECTURE.md) ·
[CONTRACTS](docs/CONTRACTS.md) · [handover](docs/PHASE4_5_HANDOVER.md)

## Prerequisites

- Windows 10 or 11 x64 with the WebView2 Runtime.
- Rust via rustup (`rust-toolchain.toml` picks the toolchain).
- Visual Studio 2022+ or Build Tools with "Desktop development with C++".
- Node.js 24 and npm.
- Tauri CLI: `cargo install tauri-cli --version "^2.13" --locked`

## Run

```powershell
npm --prefix ui install
```

```powershell
cargo tauri dev
```

This builds the helper, starts Vite on port 1420 and opens the window. The app runs
unelevated; debug builds launch the helper only when `DM_UNSAFE_DEV_HELPER=1` is set.

## Checks

Build the helper and the UI once per checkout (plain `cargo` needs both):

```powershell
pwsh scripts/build-helper.ps1
```

```powershell
npm --prefix ui run build
```

Then:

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
npm --prefix ui test
```

Run `check:bindings` before `cargo test`, which rewrites `ui/src/bindings`. Live tests
that contact Windows Update are `#[ignore]`d; tests marked
`#[ignore = "VM only: changes the system"]` must never run outside a disposable VM. CI
(`.github/workflows/ci.yml`) runs all checks and builds the MSI.

## Package

```powershell
cargo tauri build --bundles msi
```

A per-machine MSI into `%ProgramFiles%\Driver Manager`. Set `DM_SIGN_THUMBPRINT` to sign
(`scripts/sign.ps1`).

## Preview the UI in a browser

```powershell
npm --prefix ui run dev
```

Open http://localhost:1420/preview.html. Commands are answered from fixtures; add
`?state=` (for example `install`, `history`, `assistant-reply`; the full list is at the top
of `ui/src/dev/preview.tsx`) and `&lang=en` for an English Windows.

## Layout

```text
crates/dm-core      shared types; the TypeScript bindings come from here
crates/dm-windows   all unsafe Windows calls (SetupAPI, WUA, restore points, install)
crates/dm-pipeline  inventory, search, matching, plans, jobs, history, logs
crates/dm-net       allow-listed HTTPS client
crates/dm-sources   driver sources
crates/dm-helper    the elevated executor
crates/dm-assistant the Claude assistant
src-tauri/          Tauri commands and state
ui/                 React 19 + Vite + TypeScript
docs/               spec, architecture, contracts
```

Logs: `%LOCALAPPDATA%\DriverManager\logs\app\` (app) and
`%ProgramData%\DriverManager\logs\helper\` (helper).
