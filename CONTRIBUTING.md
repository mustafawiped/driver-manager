# Contributing

Issues and pull requests are welcome in English or Turkish. Contributions are accepted under the
project's [MIT license](LICENSE).

## What helps most now

1. **VM test results.** Installs, removals and rollbacks have not been proven on real Windows
   installations. [docs/VM_CHECKLIST.md](docs/VM_CHECKLIST.md) lists what to run and what to send.
2. **Wrong or missing results.** A driver that does not fit, or one the app should have found. Use
   the "Wrong or missing driver" issue form.
3. **Windows 10 and other languages.** Most testing so far was on one Windows 11 PC.

For anything larger than a fix, open an issue first, so we can agree on it before you write it.

## Ground rules for changes

These keep a tool that changes drivers safe. A pull request that breaks one will be asked to change:

- **Official sources only.** No mirrors, driver packs, forums or file-sharing sites. A new host needs
  a row in `crates/dm-sources/allowlist.json` and a link to the vendor's page that shows it is theirs.
- **No weaker checks.** No force flags, no unsigned packages, no skipped revocation.
- **Do not guess.** If a source does not give a version or a date, the app says so.
- **`unsafe` stays in `crates/dm-windows`**, with a `SAFETY` comment.
- **Both languages.** Every text in the app exists in Turkish and English.

## Build

You need Windows 10 or 11 x64 and:

- the WebView2 Runtime;
- Rust through rustup (`rust-toolchain.toml` picks the toolchain);
- Visual Studio 2022 or later, or its Build Tools, with "Desktop development with C++";
- Node.js 24 and npm;
- the Tauri CLI: `cargo install tauri-cli --version "^2.13" --locked`.

```powershell
npm --prefix ui install
```

```powershell
cargo tauri dev
```

This builds the helper, starts Vite on port 1420 and opens the window. The app runs unelevated;
debug builds launch the helper only when `DM_UNSAFE_DEV_HELPER=1` is set.

To build the installer (a per-machine MSI into `%ProgramFiles%\Driver Manager`):

```powershell
cargo tauri build --bundles msi
```

Set `DM_SIGN_THUMBPRINT` to sign it (`scripts/sign.ps1`).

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
cargo fmt --all --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

```powershell
npm --prefix ui test
```

Run `check:bindings` before `cargo test`, which rewrites `ui/src/bindings`. CI
(`.github/workflows/ci.yml`) runs all of these and builds the MSI.

> [!CAUTION]
> Tests marked `#[ignore = "VM only: changes the system"]` change drivers, restore points or
> `%ProgramData%`. Never run them outside a disposable virtual machine.

## Work on the interface without Windows devices

```powershell
npm --prefix ui run dev
```

Open http://localhost:1420/preview.html. Commands are answered from fixtures. Add `?state=` (for
example `install`, `history` or `assistant-reply`; the full list is at the top of
`ui/src/dev/preview.tsx`) and `&lang=en` for an English Windows.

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
docs/               spec, architecture, contracts, research
```

Logs: `%LOCALAPPDATA%\DriverManager\logs\app\` (app) and `%ProgramData%\DriverManager\logs\helper\`
(helper). Look through a log before you attach it: it can name your devices.
