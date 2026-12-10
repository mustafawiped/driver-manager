# Driver Manager UI: design

## Concept: "Bill of materials"

The app reads the PC the way an engineer reads a board: a calm, exact inventory in which
every value is something Windows reported. Machine strings are first-class: mono,
selectable, copyable and decoded. The chrome stays quiet. The one memorable element is
the **register-map decoder**, which draws the hardware ID and the driver rank as a
datasheet field diagram: joined cells, the value on top in mono, the field name and its
meaning below. The rank is a true register: a grid with one track per bit, so its cells
are exactly 8, 8, 4 and 12 bits wide, padding included, each with its bit range (31–24 …).
That is where the boldness goes; everything else is disciplined.

## Principles

1. **Colour is a signal.** Neutrals everywhere; hue only for status and the
   status-carrying decoder cells. Selection is ink inversion (dark bar in light, light
   bar in dark). Badges inside a selected row switch to a monochrome outline.
2. **Evidence over decoration.** No gradients, decorative shadows, stat cards, caps
   eyebrows or `A · B · C` meta strings. Every signal is text plus icon, never colour
   alone. Copy is sentence case, from the user's view. Say a thing once: a fact that is
   true of every row ("No update search has run yet.") goes in the summary, not on 52 rows.
3. **Density in the list, air in the detail.** Two-line rows (44px) in groups with
   sticky headers; the detail column is at most 760px wide, left-aligned, 40px between
   sections.
4. **Radii by hierarchy.** Panes 10px, decoder strip and callouts 8px (square inner
   cells), controls 6px, badges pill.
5. **Motion only in answer to an action.** Detail cross-fade 120ms, group collapse
   160ms, decoder cells draw in once with a staggered start (all done by 240ms). All of
   it, and the skeleton pulse, stops under `prefers-reduced-motion`.

## Tokens (`src/styles/tokens.css`)

The brief's palette is used as given, for both schemes via `prefers-color-scheme`, with
one token changed in each scheme for contrast. `--ink-3` (12–13px secondary text) sits
on the decoder's tinted cells and on hovered group headers as well as on the sheets, and
the brief's values fell short there:

| Token | Brief | Shipped | Lowest pair, brief → shipped |
| --- | --- | --- | --- |
| `--ink-3` light | `#6A7383` | `#626B7B` | on `--problem-bg` 4.18 → 4.70; on `--paper` 4.38 → 4.92 |
| `--ink-3` dark | `#8790A0` | `#949DAD` | on `--problem-bg` 4.33 → 5.09; on `--ok-bg` 4.36 → 5.13 |

Every text pair passes 4.5:1. Measured with translucent fills composited over the sheet
they sit on:

| Text on fill | Light | Dark |
| --- | --- | --- |
| `--ink-3` on `--sheet` / `--sheet-2` / `--paper` | 5.37 / 5.06 / 4.92 | 6.45 / 6.06 / 6.92 |
| `--ink-3` on `--ok-bg` / `--problem-bg` (decoder cells) | 4.74 / 4.70 | 5.13 / 5.09 |
| `--ink-3` on `--neutral-bg` (hovered group header) / row hover | 4.74 / 4.91 | 5.31 / 5.73 |
| `--ink-2` on `--ok-bg` / `--problem-bg` (cell meanings) | 6.43 / 6.38 | 6.56 / 6.51 |
| Status on its own tint: ok / update / missing / problem / neutral | 4.77 / 6.46 / 4.98 / 5.75 / 5.12 | 6.33 / 5.93 / 6.57 / 6.10 / 5.64 |
| `--select-ink-2` on `--select-bg` (selected row, second line) | 9.58 | 7.05 |

Tokens added on top of the brief: `--hover` / `--press` (faint ink washes),
`--skeleton`, `--select-ink-2` (72% select ink), `--focus` (= ink: focus rings are a 2px
ink outline, drawn inside rows, group headers and pane scrollers, which sit in clipped
panes), a 4px spacing scale (`--space-1`…`--space-12`), layout (`--gutter` 12px,
`--header-height` 52px, `--list-width` clamp(360px, 32vw, 440px), `--row-height` 44px,
`--group-height` 32px, `--detail-pad-x` 40px, `--detail-max` 760px) and motion (`--fade`
120ms, `--collapse` 160ms, one ease curve).

## Type

Atkinson Hyperlegible Next (UI) and Atkinson Hyperlegible Mono (machine strings only:
IDs, INF names, versions, hex; never labels), bundled through fontsource. Hardware IDs
mix 0/O/D, 1/I/l and 8/B; a hyperlegible face keeps them apart. Scale 12, 13, 14
(body, list), 16 (section titles), 20, 26 (device name), 32 (PC model); weights
400 / 550 / 700, line-height 1.45 body and 1.15 titles. Counts and the summary use
tabular figures. Long machine strings wrap only just after `\ & / . - }`
(`lib/machineText.ts`, rendered as `<wbr>`), with `text-wrap: balance`, so a token such as
`SUBSYS_00948086` is never cut in two and no line ends with a two-character orphan.

## Layout

Window 1280×800 by default, 960×640 minimum. A 52px header shares the workspace's
columns: the app mark sits on the filter's left edge, the PC identity button (outlined at
rest with `--ink-3` mixed 80% into the paper, at least 3:1; while the overview shows it is
filled and gets a 2px ink bar along its bottom edge: it is the way back to it) starts where the detail
content starts, and Scan again ends on the detail pane's right edge. Banners (managed,
read-only) appear only when true.

The list pane holds the filter (the match count, "24 of 52", sits at its end while a
filter is active, so nothing above the list moves as you type), the
disconnected-devices and hidden-devices switches (both off by default; they share a line or
stack, and are disabled while a scan runs), the summary and the grouped rows. Counts and the
summary cover only the devices shown. The summary is sentences:
the count, then only the non-zero findings, each a button that filters the list to its
devices, then "No update search has run yet." on its own line. Rows give the name 290px
at 960: the column before it holds only the condition icon (the 40px checkbox column
opens only when some row is installable, Phase 3), rows carry no "Unknown" badge until a
search has run, and the second line puts the provider (short brand, "Intel") before the
version, so the provider truncates and the version stays whole. A name keeps a short trailing
parenthesised suffix such as "(COM3)" whole while the rest of it truncates.

The detail pane scrolls on its own. Key/value tables keep a 200px label column; a copy
button sits in the margin right of the table, so it takes no room from the value. The
rank strip uses 32 tracks when its column is at least 720px wide (the default window);
narrower, it folds into two rows of 16 bits, 31–16 over 15–0 as datasheets do, so the
4-bit cell keeps room for its meaning. Either way every cell has the same width per bit.

## Component inventory

- **Frame:** `Header` (with `AppMark`, an inline SVG chip), `Banner`.
- **List:** `FilterBox` (Ctrl+F and `/` focus it, Esc clears it, Down enters the list;
  filled and without the `/` hint while unavailable), `Switch`, `InventorySummary`,
  `DeviceGroup` (sticky collapsible header with a count; icon by setup class: keyboard,
  mouse, HID), `DeviceRow` (one tab stop, roving focus; Up/Down/Home/End move over group headers and
  visible rows like a tree), `StatusBadge`,
  `ConditionMarker` / `ConditionIcon`, `CategoryIcon`, `SkeletonList`, `StateMessage`
  (error, empty inventory, and the empty filter with Clear filter).
- **Detail:** `DeviceDetail` and `SystemOverview` views; `Section` / `Subsection`;
  `KeyValueList` (hairline datasheet table on a subgrid); `IdList` (the matched ID tagged
  "Matched the installed driver", beside the ID or under it when both do not fit);
  `CopyButton` (on hover and focus; always on touch screens); `SignatureLabel` (signature kind `unknown` reads "Could not be verified"; "Not checked" only
  when there is no signature data); the detail's NotFound error offers Scan again, other
  errors Try again;
  `MachineText`; `FormFactorIcon`.
- **Decoders:** `RegisterMap` (raw string linked to its cells on hover; a strip that
  holds a value longer than 24 characters sets all its values at 14px instead of 18px;
  a register lays out on the bit grid), `HardwareIdDecoder` (bus-aware vendor names from
  `lib/vendors.ts`; "Enumerator" instead of "Bus" for SWD, ROOT and GUID enumerators),
  `RankDecoder` (the register strip, every cell with bit range, value, field name and
  meaning; one plain sentence; the matched ID).
- **Logic in `src/lib`, all pure and unit-tested:** `hardwareId`, `rank`, `registerMap`,
  `machineText`, `devices` (grouping, filter over names, IDs, driver version, description, origin,
  signature label, signer, issuer and the status and condition text shown, with Turkish
  İ/ı case folding; summary), `conditions`, `format`, `system`, `status`, `vendors`, `navigation`,
  `remote`.
- **Bindings:** `src/bindings` is ts-rs output from `crates/dm-core`.
  `npm run check:bindings` regenerates it into a temporary folder and fails when any file
  differs (needs the Rust toolchain).
