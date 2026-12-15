# Phase 3 handover: Microsoft sources and matching

Date: 2026-12-15. Status: built and checked on this PC; waiting for your review. Not
committed yet. Plan: [PHASE3_PLAN.md](PHASE3_PLAN.md).

## What Phase 3 does

The app now searches for driver updates, unelevated, and explains every answer. It still
never downloads or installs a driver (Phase 4).

- **Three sources.** Windows Update (the Windows Update Agent, automatic and optional
  offers), the Microsoft Update Catalog (fragile: undocumented HTML, metadata only) and the
  Driver Store (what Windows itself would pick from the packages already on this PC, with
  Windows' own rank).
- **First-run privacy notice (D14).** Nothing is searched until the user accepts it; it
  lists what each source receives.
- **Matching.** Each candidate gets a verdict (fills a missing driver, better rank, newer,
  same, lower rank, needs the package to decide, not applicable), readable reasons, risk
  flags (undocumented source, made for another maker, built for older Windows, not offered
  by Windows Update, possibly withdrawn) and "data as of". Windows Update results without a
  public Catalog download show as "available through Windows Update".
- **Streaming and budgets (D37).** Each device updates as each source finishes it. Every
  source has its own time budget; a device a source did not reach stays "not checked yet",
  never "no driver".
- **No-driver reasons (D30)**, coverage per source and device, freshness records (D39), the
  Windows Update offer history (D34), and the Catalog's parsed-result cache.

## What this session added

Most of Phase 3 was written before this session. This session found it incomplete (the
workspace did not compile) and finished it:

- `dm-sources`: the three modules that were declared but missing, with unit tests:
  `windows_update.rs` (WUA source, offer join by hardware ID, offer history, WSUS server
  choice), `driver_store.rs` (Driver Store source), `registry.rs` (builds the sources for
  the app; rebuilds the Catalog source when its concurrency setting changes); and the
  Catalog adapter's flow tests (`fragile/ms_catalog/tests.rs`) on the saved responses. A
  compile error in the Catalog cache and 10 clippy findings were fixed.
- `src-tauri`: the Phase 3 commands `list_sources`, `search_updates`, `get_settings`,
  `set_settings`, `get_allowlist`, `open_link`; backend state with settings, sources and
  search results; capabilities for the new commands.
- `src-tauri/examples/search_live.rs`: runs a full search on this PC from the command line
  (README, Checks).

## Commands

See README.md. From the repository root:

```powershell
npm --prefix ui install
```

```powershell
cargo tauri dev
```

## Checks (2026-12-15, this PC)

| Check | Result |
| --- | --- |
| `npm --prefix ui run check:bindings` | bindings match (97 files) |
| `cargo build --workspace --all-targets` | 0 warnings |
| `cargo test --workspace` | 356 passed, 0 failed, 9 ignored (live) |
| Ignored live tests, run by hand | oracle (2), Driver Store list, `scan_matches_setupapi`, memory integrity, Driver Store cancel, WUA search: pass. Driver Store watchdog: passed twice alone; failed once while a release build and three other live tests ran at the same time (its 500 ms bound) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo fmt --all -- --check` | clean |
| `npm --prefix ui test` | 106 passed (13 files) |
| `npm --prefix ui run build` | builds |
| Release build (`cargo tauri build --no-bundle`), checked over the WebView2 debugging port | UI renders (169 devices); CSP active (eval refused); the six Phase 3 commands pass the ACL and an unregistered one is refused; a search before the privacy notice is refused with `invalidInput`; a local search streamed 223 events through the channel in 0.75 s; no console errors. The test's `settings.json` and `freshness.json` were removed afterwards |

### Live search on this PC (`search_live`, no other load)

| Source | Time | Devices | Result |
| --- | --- | --- | --- |
| Windows Update | 54.6 s | 109 of 109 complete | 1 offer: an MSI firmware update, class Firmware, so not applicable (D16) and in the all-candidates view only |
| Microsoft Update Catalog | 120 s (budget) | 4 of 86 reached (partial), 82 not checked yet | 244 rows, 23 candidates, 19 queries |
| Driver Store | 0.2 s | 23 of 23 complete | 30 driver nodes |

The Catalog candidates found were Intel chipset INFs (10.1.36.6 and 10.1.36.7). Their
details pages name Compal, Luxshare, Weibu, Huaqin and ASUS as Company, so "made for
another maker" is correct for them. (Their 1968-07-18 date is real: Intel chipset INFs
use it.) No device on this PC had an update to offer.

In an earlier run, made while a release build kept the CPU busy, Windows Update used its
whole 150 s budget and reached no device. Alone, its two searches took 46 s and 35 s.

## Changes to the design during Phase 3

These need your review:

1. **`dm_sources::source_infos` was dropped** in favour of `dm_pipeline::settings::source_infos`;
   `dm-sources` exports `descriptors()` instead. One implementation instead of two.
2. **The Catalog source is rebuilt** when `catalog_concurrency` changes, because its HTTP
   client carries the limit. A running search keeps the source it started with.
3. **The Driver Store leaves out `DNF_BAD_DRIVER` nodes** (Windows will not use them). The
   node in use is listed, as 9.12 says; it shows as "the same as the installed driver".

## Known limitations

- **Catalog coverage per search is low.** At concurrency 1, with requests 2 to 3 s apart,
  the 120 s budget reached 4 of 86 devices. The rest stay "not checked yet". Later
  searches go further, because answers are cached, and "Search deeper" covers one device.
- Windows Update's two searches take 55 to 81 s here and can exceed the 150 s budget on
  a busy PC.
- The same Catalog driver can appear several times, under different update IDs. They are
  merged by SHA-256 only when the files are downloaded (Phase 4).
- The details gate's language check is off: Windows' display language is not yet mapped
  to Catalog language names.
- `open_link` answers `NotFound` for every link: no Phase 3 source suggests links (Phase 5).
- A running search cannot be cancelled from the UI; there is no command for it until
  `cancel_job` (Phase 4).
- "Available through Windows Update" was not seen on live data, because this PC's only
  Windows Update offer is firmware. Unit tests cover it.
- No independent review of the Phase 3 code was run yet (plan, stage 3).
- Everything listed for Phase 2 still applies (ARCHITECTURE.md 24).

## Open questions for you

1. **Catalog budget.** Keep 120 s per search (few devices per run, the rest on later runs),
   or raise it, or make concurrency 2 the default (the Catalog publishes no rate terms)?
2. **Independent review.** Run it before Phase 4 (several reviewer agents over about
   12,000 new lines), or go to Phase 4 now?
3. **Commit.** Phase 3 is not committed. Shall I commit it?
