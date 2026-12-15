# Phase 3 plan: Microsoft sources and matching

Date: 2026-12-10. Inputs: ARCHITECTURE.md section 23 (Phase 3 row), sections 7.2,
9, 10, and the Phase 3 parts of the decisions D22-D44 the user approved on
2026-12-10 (research/legacy_decisions.md, "Changes:" line of each decision).

Phase 3 searches; it never downloads a driver package and never installs.
The only network traffic is Windows Update searches (made by WUA itself) and
metadata requests to `www.catalog.update.microsoft.com`, and only after the
user accepts the first-run privacy notice (D14).

## 1. Prototype results (2026-12-10, this PC)

These settle the [unverified] facts that section 3 and 9.2 left to the Phase 3
prototype. Raw responses are kept as parser fixtures in
`crates/dm-sources/tests/fixtures/catalog/`.

| Question | Result |
| --- | --- |
| Does WUA with `ServerSelection = ssWindowsUpdate` (2) return drivers without registering the Microsoft Update service? | Yes [verified locally]. `IsInstalled=0 and Type='Driver' and IsHidden=0` returned 1 update in 38 s (an MSI firmware update, class Firmware). No service was registered. |
| Does a WUA update ID resolve through Catalog `DownloadDialog.aspx`? | Not on this PC. 10 of 10 driver update IDs from the WU history, and the 1 pending one, got HTTP 302 to `ErrorInline.aspx`. The same driver version (Realtek Net 1168.26.50.2025) is public in the Catalog under 282 other update IDs, none equal to the WU one. So WU's targeted shipments are not public Catalog entries; WUA results become `WindowsUpdateOnly` as 9.2 already specifies, and the Catalog search (by hardware ID) is what finds public packages. [verified locally, one PC] |
| Catalog search page shape | As 9.2: table `ctl00_catalogBody_updateMatches`, rows `<guid>_R<n>`, cells `<guid>_C1_R<n>` (title) to `_C6_R<n>` (size, with `_originalSize` in bytes); count in `ctl00_catalogBody_searchDuration` ("1 - 25 of 1000 (page 1 of 40)"). A plain `VEN&DEV` query is capped at 1000, so D22's partitioning is needed. [verified locally] |
| Details page | `ScopedViewInline.aspx?updateid=<guid>`: `ScopedViewHandler_titleText`, `_date`, `_version`, `_company`; architecture, languages, products, classification and hardware IDs in their own divs. [verified locally] |
| Download metadata | `DownloadDialog.aspx` POST answers 200 with `downloadInformation[0].files[j].url`, `.digest` (base64 SHA-1), `.sha256` (base64 SHA-256), `.fileName`; the URL was on `catalog.s.download.windowsupdate.com`. [verified locally; the digests are checked against a file only in Phase 4] |

## 2. What Phase 3 builds

The original Phase 3 row of section 23, plus these parts of the approved
decisions. Anything not listed stays in its later phase.

| Decision | Phase 3 part |
| --- | --- |
| D22 | Catalog query planner (ID ladder L1-L3, never class-only or vendor-only IDs, no name search), OS-label partitions for capped lists, details gate, label classifier with the label map as a data file, parsed-result cache, coverage fields in `SourceReport`, Catalog concurrency setting (1, opt-in 2), "search deeper" per device |
| D23 | `RiskFlag::BuiltForOlderWindows` from the label class; wording; such candidates never best and never preselected |
| D24 | Driver Store source: unprivileged SetupAPI compatible-driver list per device, ranked by Windows itself |
| D26 | Contracts for the `NotApplicable` reasons; P0 (the D22 gate). P1-P6 are Phase 4 (they need the package) |
| D28 | Three-state memory integrity read in `SystemInfo` (an addition to Phase 2) |
| D29 | Installed-driver warnings that need no new data: the 2026 driver policy note for non-WHQL kernel drivers on Windows 11 24H2+ |
| D30 | `NoDriverReason` with evidence and coverage; Phase 3 sets R1, provisional R3, R9, R11, R12 |
| D31 | Three inbox kinds detected and worded (an addition to Phase 2); search policy for generic drivers |
| D34 | Optional WUA offers (`BrowseOnly=1` search), `BeginSearch` with abort, "possibly withdrawn" from an offer-history cache, WU preferred at equal rank |
| D36 | `http://` to `https://` rewrite before connecting, in `dm-net` and the Catalog adapter |
| D37 | `DeviceUpdated` streaming, per-source budgets, "not checked yet", device priority order, dedicated threads for WUA and SetupAPI, tracing spans |
| D39 | Freshness records per source and "data as of" on candidates |
| D41 | Catalog planner ID rules (print queue IDs are Phase 5) |
| D43 | `bench/` corpus format and a matching regression test on saved fixtures |

Not in Phase 3: downloads, the oracle on downloaded INFs at plan time (the
oracle itself is built and tested on in-box INFs), D25 name database, D27,
D32, D35, D38, D42.

## 3. Work split

Stage 1 fixes the contracts; stage 2 builds in parallel against them; stage 3
wires and tests end to end.

1. **Design and contracts.** Fold the Phase 3 parts above into ARCHITECTURE.md
   and CONTRACTS.md; implement them in `dm-core` with tests; regenerate the
   bindings. New platform traits let `dm-sources` use WUA and the Driver Store
   without depending on how `dm-windows` implements them.
   In parallel: **`dm-net`**, the allow-listed metadata client.
2. **`dm-windows`** (WUA COM search, SetupAPI oracle, Driver Store list,
   memory integrity, inbox kinds), **`dm-sources`** (Catalog adapter, WUA and
   Driver Store sources, allow-list, label map), **`dm-pipeline::search`**
   (fan-out, screening, de-duplication, best candidate, badges, reasons,
   `NoDriverReason`), **UI** (privacy notice, search, candidates, reasons,
   sources).
3. **`src-tauri`** commands and settings; live search on this PC; then an
   independent review, fixes, and the handover.

## 4. Done when

- A search on this PC lists Windows Update, Catalog and Driver Store
  candidates with provisional verdicts and readable reasons; Windows Update
  results without a public download show as "available through Windows
  Update".
- The oracle test ranks an in-box INF for a present device.
- Parser tests pass on the saved Catalog responses; the planner, gate,
  classifier and cache have unit tests; no test touches the network.
- `cargo test`, clippy with `-D warnings`, fmt, the bindings check, the UI
  tests and build all pass; the release build runs with its CSP and no errors.
