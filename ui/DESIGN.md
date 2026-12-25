# Driver Manager UI: design

## Concept: the work first, the chip beside it

The app opens on what there is to do: **Updates**, one list of the drivers that can be
updated, each with its installed and its new version, ticked and installed with one button.
Beside it stands the **die**: this PC drawn as a chip under a microscope, one region per setup
class and one block per device, as a live map of the same facts.

The die carries information, not decoration:

- **Height is attention.** Settled devices lie low, updates stand up like towers with a pale
  edge, missing or failing drivers stand red. Before a search the skyline is even.
- **Lit by the search.** Blocks a running search has not reached go dark, and light up as
  results stream in. The gold bond pads around the die light up clockwise as its progress, and
  as an install's.
- **A way in.** Pointing at a block or at a list row names the block. A click opens the device;
  the panel widens, the die shrinks to a band at its top and the camera flies to the block.
  Dragging turns the die, the wheel comes closer.
- **Stable.** Patterns and heights are seeded from the instance ID.
- **Never the only way.** The lists have every device, status and action in words. To
  assistive technology the die is one labelled image and not a tab stop. Without WebGL2 its
  panel stays plain and dark, and nothing else changes.

The second signature is the **register-map decoder**, which draws the hardware ID and the
driver rank as a datasheet field diagram, one grid track per bit.

## Principles

1. **One gold button.** Gold is the bond pads' colour. It fills the one main action of a view
   (install, start a check, confirm a plan) and progress, nothing else. Selection and focus are
   ink; hue otherwise belongs to the die, to the class icons (its legend) and to status.
2. **Evidence beside the finding.** A row says what is installed, what is new, from when and
   from which source. A version the source does not report is said to be missing, not guessed.
3. **Text plus icon, never colour alone.** Copy is sentence case, from the user's view. Say a
   thing once.
4. **Picked for you, decided by you.** After a check of the whole PC every installable update
   is ticked, unless something was picked already. Nothing changes before the plan is
   confirmed, and the plan's button comes after what it confirms, never pinned over it.
5. **Places on the left, actions on the right.** Updates, Devices, Assistant, History and
   Settings say where you are; Scan again and the two checks do something.
6. **Radii by hierarchy.** Panes 14px, decoder strip and callouts 8px, controls 8px, badges pill.
   No cards in cards, no gradients, no glass.
7. **Motion answers an action.** The camera takes 900ms to a device or back; blocks rise or
   sink in 620ms. The blocks rise out of the wafer once, at the first scan. At rest nothing is
   drawn. All of it stops under `prefers-reduced-motion`.

## The die (code)

`lib/die.ts` is pure and unit-tested: the layout (squarified treemap), tones, film colours,
and the camera (`project`, `unproject`, `wholeDie`). `components/dieShader.ts` has the GLSL: a
procedural floorplan on every block, metal layers on the walls, the wafer.
`components/dieRenderer.ts` owns the canvas, moves the camera and tells the page where to put
its names. `components/Die.tsx` is the React side; the canvas fills its host, and the camera
keeps its flight when that changes size. A name is drawn only where its whole text fits.
`components/HomePlate.tsx` sets the PC's name, how many devices are up to date, and the key.
`lib/dieHover.ts` shares the device under the pointer with the list.

## Tokens (`src/styles/tokens.css`)

What lies on the die's panel (`.on-stage`) uses the dark set in both schemes. The panes are
graphite with a trace of teal, light or dark, via `prefers-color-scheme`. `--gold*` is the main
action and progress; `--gold-line` is its darker form for thin marks on a light pane. Every text pair keeps at least
4.5:1 on the fill it sits on, translucent fills included; class icons, whose film colour is
mixed 28% towards the ink, keep at least 3:1.

## Type

Archivo at 118 to 125% width sets titles only, like the marking on a chip's package
(`--font-title`, kept in `src/assets/fonts` under the OFL). Atkinson Hyperlegible Next (UI) and Atkinson Hyperlegible Mono (machine strings only:
IDs, INF names, versions, hex; never labels), bundled through fontsource. Hardware IDs
mix 0/O/D, 1/I/l and 8/B; a hyperlegible face keeps them apart. Scale 12, 13, 14
(body, list), 16 (section titles), 20, 26 (device name), 28 (page titles), 40 (PC model in its
details); weights
400 / 550 / 700, line-height 1.45 body and 1.15 titles. Counts and the summary use
tabular figures. Long machine strings wrap only just after `\ & / . - }`
(`lib/machineText.ts`, rendered as `<wbr>`), with `text-wrap: balance`, so a token such as
`SUBSYS_00948086` is never cut in two and no line ends with a two-character orphan.

## Layout

Window 1280×800 by default, 960×640 minimum. A 56px header holds the app mark, the five
places as words, and the actions; up to 1080px the mark stands for the name. Banners appear
only when true.

Below it are two panes. The **page** takes the room; the **side** (`--side-width`, 290 to
440px) holds the die and the PC's name. Opening a device or the PC's details turns this round:
the list keeps `--list-width` (372 to 460px) and the side takes the rest, with the die as a
band above the content. The close button, or Esc in the panel or the list, closes it and gives
focus back to the row. Updates and Devices stay mounted, so scroll and filter survive a visit
elsewhere.

**Updates** is a table (tick, device with its source, installed, new). When its page is 640px
or narrower the two versions move under the name. Offers only Windows Update can install and
devices with a fault follow in sections of their own, without ticks. The footer keeps the count
and the install button in view. Before a check the page offers the two checks and what each
covers; while one runs it shows progress, the sources and the results so far.

**Devices** holds the filter (the match count sits at its end), the button for the display
switches, the summary and the grouped rows; a group's header counts its updates and faults. The
summary is sentences: the count, then only the non-zero findings, each a button that filters the
list. Its footer appears only once something is picked. A name keeps a short trailing
parenthesised suffix such as "(COM3)" whole while the rest of it truncates.

The detail pane scrolls on its own. Key/value tables keep a 200px label column; a copy
button sits in the margin right of the table, so it takes no room from the value. The
rank strip uses 32 tracks when its column is at least 720px wide (the default window);
narrower, it folds into two rows of 16 bits, 31–16 over 15–0 as datasheets do, so the
4-bit cell keeps room for its meaning. Either way every cell has the same width per bit.

## Component inventory

- **Die:** `Die`, `dieRenderer`, `dieShader`, `HomePlate`.
- **Updates:** the `Updates` view (rows, `MasterCheck`, footer), `RunSources` (what each source
  answered; shared with `SearchStrip`, which shows a check of single devices).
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
  `MachineText`; `FormFactorIcon`. Under the installed driver's facts stand Reinstall driver and
  Remove driver, both plain buttons (never gold); a refused one is disabled and its reason is
  written below it.
- **Decoders:** `RegisterMap` (raw string linked to its cells on hover; a strip that
  holds a value longer than 24 characters sets all its values at 14px instead of 18px;
  a register lays out on the bit grid), `HardwareIdDecoder` (bus-aware vendor names from
  `lib/vendors.ts`; "Enumerator" instead of "Bus" for SWD, ROOT and GUID enumerators),
  `RankDecoder` (the register strip, every cell with bit range, value, field name and
  meaning; one plain sentence; the matched ID).
- **Logic in `src/lib`, all pure and unit-tested:** `hardwareId`, `rank`, `registerMap`,
  `machineText`, `die`, `dieHover`, `updates` (what can be installed, what only Windows Update
  can, what is faulty), `devices` (grouping, filter over names, IDs, driver version, description, origin,
  signature label, signer, issuer and the status and condition text shown, with Turkish
  İ/ı case folding; summary), `conditions`, `format`, `system`, `status`, `vendors`, `navigation`,
  `remote`.
- **Bindings:** `src/bindings` is ts-rs output from `crates/dm-core`.
  `npm run check:bindings` regenerates it into a temporary folder and fails when any file
  differs (needs the Rust toolchain).
