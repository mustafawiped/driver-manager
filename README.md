# Driver Manager

[![ci](https://github.com/mustafawiped/driver-manager/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/mustafawiped/driver-manager/actions/workflows/ci.yml)

**English** · [Türkçe](README.tr.md)

**See every driver on your Windows PC, find newer ones from official sources only, and check
exactly what would change before anything does.**

Driver Manager is a desktop app for Windows 10 and 11 (x64), written in Rust with Tauri 2 and
React. It has no driver database of its own and no mirrors: it asks Microsoft and the PC's maker.
Every package it installs must be certified by Microsoft (WHQL) and must be one Windows itself
ranks above the driver you have.

> [!WARNING]
> **Early software. Scanning, searching and dry runs are what to try today.** Installing,
> removing and rolling back drivers pass their automated tests, but have not been proven on real
> hardware yet. Try those in a disposable virtual machine, not on a PC you rely on. The installer
> is not code-signed, so Windows SmartScreen will warn about it. You can help with
> [the VM checklist](docs/VM_CHECKLIST.md).

## What it does

- **Shows what you have.** Every device with its driver's version, date, provider, signature and
  problem code, and a readable breakdown of its hardware ID and driver rank.
- **Searches official sources only.** The hosts it may contact are
  [a fixed list compiled into the app](crates/dm-sources/allowlist.json), HTTPS only. You can
  turn sources off; nobody can add one.
- **Explains itself.** Each candidate says why it fits, or why no driver is offered.
- **Dry run.** Downloads a package, checks its hash and signatures, asks Windows how it ranks,
  and installs nothing.
- **Keeps a way back.** Before an install it creates a restore point (or stops and asks you if
  Windows cannot) and exports the third-party driver being replaced. History lists every change
  and offers a rollback.
- **Removes or reinstalls a driver** from the device's own page (from 0.1.5).
- **English and Turkish**, following Windows' language.

No ads, no bundled software, no paid tier and no telemetry.

## Install

1. Download the `.msi` from [the latest release](https://github.com/mustafawiped/driver-manager/releases/latest).
2. Run it. SmartScreen says "Windows protected your PC" because the file is unsigned. If you would
   rather not run an unsigned installer, [build it yourself](CONTRIBUTING.md#build).
3. Start with a **Quick check**, then use a **dry run** before you decide anything.

It needs Windows 10 or 11 on x64 and the WebView2 Runtime. On ARM64 it only shows devices. On a PC
whose driver updates are managed by an organization it reports and does not install.

The app updates itself from this repository's releases, and checks each update against a public key
built into the app. This is on by default; you can turn it off in Settings.

## Where drivers come from

| Source | What the app does |
| --- | --- |
| Microsoft Update Catalog | Searches by hardware ID, downloads, verifies and installs |
| Driver store on this PC | Finds better drivers Windows already has, and installs them |
| Windows Update | Shows what Windows Update offers. Those with no Catalog copy are installed from Windows Settings |
| Dell, HP, Lenovo | Reads the maker's catalog for your model and shows what it lists. **Their `.exe` packages cannot be installed from the app yet** |
| NVIDIA | Off by default. Shows the newest driver, does not install it |
| ASUS, Acer, MSI, Surface, AMD, Intel, Realtek | Links to the official page |

The Catalog, Lenovo and NVIDIA have no documented public API for this. Those adapters can break when
the site changes, and are kept apart in the code for that reason.

## What happens when you install

```mermaid
flowchart LR
  A[You pick a driver] --> B[Plan: what changes,<br/>which risks]
  B --> C[You confirm]
  C --> D[App downloads it,<br/>checks hash, signature<br/>and Windows' ranking]
  D --> E[UAC prompt<br/>starts the helper]
  E --> F[Helper copies the files to an<br/>admin-only folder and<br/>checks them again]
  F --> G[Helper's own<br/>confirmation dialog]
  G --> H[Restore point<br/>and backup]
  H --> I[Windows installs it]
  I --> J[Check the device,<br/>write history]
```

- **The app never runs as administrator.** Only `dm-helper.exe` does, for one job, and then it
  exits. There is no background service.
- **The helper does not trust the app.** It hashes, verifies and ranks the package again, and its
  dialog shows only facts it found itself.
- **Signatures:** the package's catalog must chain to a pinned Microsoft root and carry the WHQL
  usage. Every file the INF names must be in that catalog, and revocation must be checkable.
  Attestation-signed packages are refused unless an administrator allows them by policy.
- **Nothing is forced.** Windows' own ranking decides, and no force flag is used.

The threats this covers, and those it does not, are in
[ARCHITECTURE.md, section 13](docs/ARCHITECTURE.md#13-security). To report a vulnerability, see
[SECURITY.md](SECURITY.md).

## Privacy

Before the first search, the app shows what each source receives, and it searches only after you
accept. The Catalog gets hardware IDs, Dell gets requests for your model's catalog, HP and Lenovo
get the platform or machine type and the Windows version. Windows Update sends its own device data
to Microsoft. At start, the app asks GitHub whether a newer version of itself exists, unless you
turn that off.

**Optional assistant.** You can ask Claude about a device or a log with your own Anthropic API key.
It is off by default, costs what Anthropic bills you, and can only read and suggest: any change
still goes through the plan and the prompts above. Settings lists what it sends.

## Known limits

- Installing, removing and rolling back are not yet proven on real hardware.
- The MSI and both programs are unsigned.
- Only `.cab` packages and drivers already on the PC can be installed.
- A certified driver can still be a bad driver, and the app does not check packages against a list
  of known vulnerable drivers.
- No firmware or BIOS updates, no ARM64 installs, no offline driver packs.

The full list is in [ARCHITECTURE.md, section 24](docs/ARCHITECTURE.md#24-known-limitations).

**Looking for something else?** For a PC with no network driver, see
[Snappy Driver Installer Origin](https://www.glenn.delahoy.com/snappy-driver-installer-origin/), which works offline from
driver packs. To clean up old packages in the driver store, see
[Driver Store Explorer](https://github.com/lostindark/DriverStoreExplorer).

## Contributing

Bug reports, "it found the wrong driver" reports and VM test results are the most useful things you
can send now. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup, the checks and the code layout.
The design is in [ARCHITECTURE.md](docs/ARCHITECTURE.md) and [CONTRACTS.md](docs/CONTRACTS.md), the
interface in [DESIGN.md](ui/DESIGN.md).

Much of this code was written with an AI coding assistant (Claude); the commits say so.

## License

[MIT](LICENSE). The Archivo font in `ui/src/assets/fonts` keeps
[its own license](ui/src/assets/fonts/ARCHIVO-LICENSE.txt), the SIL Open Font License.
