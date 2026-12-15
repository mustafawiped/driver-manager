# English Language Option Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the whole app (UI, backend messages, elevated helper dialogs) available in English as well as Turkish, chosen in Settings.

**Architecture:** `dm-core::lang` holds a process-wide current `Language` plus a per-thread override for tests; every user-facing Rust text becomes a bilingual `t!`/`ts!` macro call. The UI keeps one live `tr` object whose contents are deep-replaced on a language switch, so code that captured a section (`const T = tr.assistant`) stays valid; the root re-renders.

**Tech Stack:** Rust (workspace crates, ts-rs, windows 0.62), React 19 + TypeScript + Vitest, Tauri 2.

**Spec:** `docs/superpowers/specs/2026-12-15-english-language-design.md`

## Global Constraints

- Setting values: "Follow Windows" (default), "Türkçe", "English". Stored as `language: null | "tr" | "en"` in `settings.json`; old files without the field load as `null`.
- Follow Windows: primary LANGID of `GetUserDefaultUILanguage()` == `0x1F` (Turkish) gives `tr`, anything else `en`.
- `detail` fields, logs (`tracing`) and the assistant system prompt body stay English.
- Already generated text (history, cached search results) is not re-translated.
- Default for code paths with no setting yet (tests, before settings load): Turkish, so existing Turkish assertions keep passing.
- No new dependencies.

## Review Focus

1. Text-matching logic (`is_estimate_text`, `ALREADY_ROLLED_BACK`, tests comparing `r.text ==`) must recognise text produced in either language, including a search run in one language and re-checked after a switch. Test in Task 3.
2. Helper started for a job must speak the app's current language even when Windows is Turkish and the setting is English. Test in Task 4.
3. Switching language while a module has captured `tr.<section>` or a nested object (`tr.job.stage`) must show the new language without reload. Test in Task 6.
4. A key present in `tr` but missing in `en` (or a function vs. string mismatch) must fail `tsc`. Enforced by the `Messages` type in Task 6.
5. Any Turkish literal left outside `t!`/`ts!` in non-test Rust code is an English-mode leak. Grep check in Task 8.

---

### Task 1: `dm-core::lang` and the `language` setting

**Files:**
- Create: `crates/dm-core/src/lang.rs`
- Modify: `crates/dm-core/src/lib.rs` (add `pub mod lang;`), `crates/dm-core/src/settings.rs`
- Generated: `ui/src/bindings/Language.ts`, `ui/src/bindings/Settings.ts`

**Interfaces:**
- Produces:
  - `#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)] #[serde(rename_all = "lowercase")] #[ts(export)] pub enum Language { Tr, En }`
  - `pub fn current() -> Language` (thread override, else global, else `Tr`)
  - `pub fn set_global(lang: Language)`
  - `pub fn with<R>(lang: Language, f: impl FnOnce() -> R) -> R` (thread-local override, restored on exit, also on panic)
  - `pub fn resolve(pref: Option<Language>, windows_turkish: bool) -> Language`
  - `#[macro_export] macro_rules! t { (tr: $tr:literal, en: $en:literal $(,)?) => ... }` → `String` via `format!` (inline captures work)
  - `#[macro_export] macro_rules! ts { (tr: $tr:literal, en: $en:literal $(,)?) => ... }` → `&'static str`
  - `Settings.language: Option<Language>` with `#[serde(default)]`, default `None`

- [ ] **Step 1: Tests in `lang.rs`**: `current()` is `Tr` by default; `with(En, || t!(tr: "a {x}", en: "b {x}"))` with `x = 1` gives `"b 1"`; after `with` returns, `current()` is back to the previous value; `ts!` returns the `&'static str` of the active language; `resolve(None, true) == Tr`, `resolve(None, false) == En`, `resolve(Some(En), true) == En`. In `settings.rs`: JSON without `language` deserialises to `language: None`.
- [ ] **Step 2: Run** `cargo test -p dm-core lang` → FAIL (module missing).
- [ ] **Step 3: Implement.** Global is an `AtomicU8` (0 = unset). Override is a `thread_local! Cell<Option<Language>>`; `with` uses a drop guard.
- [ ] **Step 4: Run** `cargo test -p dm-core` → PASS; check `ui/src/bindings/Language.ts` exists and `Settings.ts` has `language: Language | null`.

### Task 2: Windows UI language and app wiring

**Files:**
- Modify: `Cargo.toml` (windows feature `"Win32_Globalization"`), `crates/dm-windows/src/sysinfo.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`, `crates/dm-core/src/ipc.rs` (command list, if commands are enumerated there), `docs/CONTRACTS.md`

**Interfaces:**
- Consumes: `lang::{Language, resolve, set_global, current}` (Task 1)
- Produces:
  - `dm_windows::sysinfo::windows_ui_is_turkish() -> bool` (`false` off Windows)
  - Tauri command `get_language() -> Language`: the effective language
  - On startup after settings load, and in `set_settings` after save: `lang::set_global(resolve(settings.language, windows_ui_is_turkish()))`

- [ ] **Step 1: Test** in `dm-windows/tests/live.rs`: `windows_ui_is_turkish()` returns without panicking. Test in src-tauri (or wherever `set_settings` logic is unit-testable): saving settings with `language: Some(En)` makes `get_language()` return `En`.
- [ ] **Step 2: Implement** with `windows::Win32::Globalization::GetUserDefaultUILanguage()`, primary id `langid & 0x3FF == 0x1F`.
- [ ] **Step 3: Run** `cargo test -p dm-windows -p driver-manager` (the src-tauri package name as in its `Cargo.toml`) → PASS. Document `get_language` and `Settings.language` in `docs/CONTRACTS.md`.

### Task 3: dm-pipeline texts

**Files:**
- Modify: `crates/dm-pipeline/src/{explain,jobs,plan,search,persist,matching,package,inventory,history,recheck,fetch,extract,settings}.rs`, tests in the same files and `jobs_tests.rs`

**Interfaces:**
- Consumes: `dm_core::{t, ts}`, `dm_core::lang` (Task 1)
- Produces: the `explain.rs` constants become functions of the same name in snake case returning `String`: `windows_update_only()`, `catalog_off_hint()`, `built_for_older_windows()`, `possibly_withdrawn()`, `made_for_other_maker()`, `estimate_note()`. `TO_BE_CONFIRMED` becomes `TO_BE_CONFIRMED: [&str; 2] = ["doğrulanacak", "to be confirmed"]`; `is_estimate_text` checks both languages of both markers. `history::ALREADY_ROLLED_BACK` becomes a `[&str; 2]` checked with `contains`.

- [ ] **Step 1: Tests:** `lang::with(En, ..)` around an existing explain test asserts English reason text; `is_estimate_text` is `true` for a Turkish estimate reason while `current()` is `En`, and the reverse; an English "already rolled back" entry is recognised while `current()` is `Tr`.
- [ ] **Step 2: Run** `cargo test -p dm-pipeline` → new tests FAIL.
- [ ] **Step 3: Convert** every user-facing Turkish literal to `t!`/`ts!` with an English translation; keep `detail` and `tracing` text untouched; update the `explain.rs` module doc ("in plain Turkish" → "in the user's language").
- [ ] **Step 4: Run** `cargo test -p dm-pipeline` → PASS (existing Turkish assertions unchanged).

### Task 4: Helper protocol and dm-helper texts

**Files:**
- Modify: `crates/dm-core/src/helper_proto.rs`, `crates/dm-pipeline/src/jobs.rs` (job build at ~line 1041), `crates/dm-helper/src/{flow,dialog,session,validate}.rs`, `flow_tests.rs`, `jobs_tests.rs`, `docs/ARCHITECTURE.md` (helper protocol section)

**Interfaces:**
- Consumes: Task 1
- Produces: `HelperJob.language: Language` (required field); `HELPER_PROTOCOL_VERSION = 2`. `jobs.rs` fills it from `lang::current()`. The helper calls `lang::set_global(job.language)` right after the job is read and validated, before any dialog.

- [ ] **Step 1: Tests:** a job with `language: En` makes the helper's risk text (`dialog.rs` `RiskFlag::NetworkDrop`) English; a version-1 job is refused by `validate`.
- [ ] **Step 2: Run** `cargo test -p dm-helper` → FAIL.
- [ ] **Step 3: Implement** the field, version bump, `set_global` call, and convert `flow.rs`/`dialog.rs` literals (`ts!` for the `match` arms returning `&'static str`).
- [ ] **Step 4: Run** `cargo test -p dm-helper -p dm-pipeline -p dm-core` → PASS.

### Task 5: Remaining crates (assistant, net, sources, core, src-tauri)

**Files:**
- Modify: `crates/dm-assistant/src/{api,tools,service,sse,key,transport,prompt}.rs`, `service_tests.rs`, `crates/dm-net/src/{error,request}.rs`, `crates/dm-sources/src/{links,driver_store,windows_update,hp,dell}.rs`, `crates/dm-sources/src/fragile/{nvidia,lenovo,ms_catalog/mod}.rs`, `crates/dm-core/src/{error,settings}.rs`, `src-tauri/src/{commands,assistant,state}.rs`

**Interfaces:**
- Consumes: Task 1
- Produces: the assistant's system prompt gains one appended line chosen per request: `"Reply in Turkish."` or `"Reply in English."` from `lang::current()`; the prompt body stays as is.

- [ ] **Step 1: Test** in `dm-assistant`: the built prompt ends with `"Reply in English."` under `lang::with(En, ..)`; one `dm-net` error message is English under `En`.
- [ ] **Step 2: Run** `cargo test -p dm-assistant -p dm-net` → FAIL.
- [ ] **Step 3: Convert** all literals in the listed files.
- [ ] **Step 4: Run** `cargo test --workspace` → PASS.

### Task 6: UI dictionaries and live switching

**Files:**
- Move: `ui/src/i18n/sections/*` → `ui/src/i18n/tr/*`; `ui/src/i18n/tr.ts` → `ui/src/i18n/tr/index.ts` (exports `trMessages`)
- Create: `ui/src/i18n/en/*` (same files, English), `ui/src/i18n/en/index.ts` (exports `enMessages: Messages`), `ui/src/i18n/index.ts`, `ui/src/i18n/i18n.test.ts`
- Modify: `ui/src/i18n/locale.ts`, `ui/src/lib/{format,search,history,job,hardwareId}.ts`, `ui/src/App.tsx` (`JOB_RUNS`), every file importing `../i18n/tr` (path only)

**Interfaces:**
- Produces from `ui/src/i18n/index.ts`:
  - `type Messages` = `typeof trMessages` deep-widened (string literals → `string`, readonly tuples → `readonly string[]`, functions keep signatures)
  - `export const tr: Messages`: the live object, starts as a deep copy of `trMessages`
  - `export function setLanguage(lang: Language): void`: deep in-place copy of the chosen dictionary into `tr` (objects merged recursively, arrays replaced by content), updates `document.documentElement.lang`, notifies subscribers
  - `export function currentLanguage(): Language`, `export function onLanguageChange(cb: () => void): () => void`
  - `export { formatCount, formatDecimal }`
- `locale.ts`: `LOCALE` and `MONTHS` become `locale(): string` (`"tr-TR"`/`"en-GB"`) and `months(): readonly string[]`; `formatCount`/`formatDecimal` use `locale()`. Callers in `lib/` switch to the functions.
- `hardwareId.ts` `FUNCTIONS` and `App.tsx` `JOB_RUNS` read `tr` at call time instead of at module load.

- [ ] **Step 1: Tests** in `i18n.test.ts`: `setLanguage("en")` then a reference captured before the switch (`const T = tr.assistant`) shows `T.send === "Send"`; `tr.job.stage` object identity unchanged across switch; `formatCount(11000)` is `"11.000"` in `tr` and `"11,000"` in `en`; `setLanguage("tr")` restores Turkish; a recursive key walk finds the same key paths and the same `typeof` per leaf in `trMessages` and `enMessages`. `afterEach` resets to `"tr"`.
- [ ] **Step 2: Run** `npm test --prefix ui` → FAIL.
- [ ] **Step 3: Implement**, write all English sections, sed the import paths.
- [ ] **Step 4: Run** `npm test --prefix ui` and `npx --prefix ui tsc --noEmit -p ui` → PASS.

### Task 7: Language selector and startup

**Files:**
- Modify: `ui/src/main.tsx`, `ui/src/views/Settings.tsx`, `ui/src/i18n/{tr,en}/settings.ts`, `ui/src/ipc/*` (add `getLanguage`), `ui/src/dev/*` (fixture answers `get_language` and keeps `language` in settings), `ui/index.html`, `ui/preview.html`

**Interfaces:**
- Consumes: `setLanguage`, `onLanguageChange` (Task 6); command `get_language` (Task 2); `Settings.language` (Task 1)
- Produces: `main.tsx` awaits `getLanguage()` and calls `setLanguage` before the first render; a root component re-renders the app with `key={language}` on `onLanguageChange`. Settings gets a "Dil / Language" select: `Windows'a göre (Türkçe)` / `Follow Windows (English)` showing the resolved language, `Türkçe`, `English`; option labels for the two languages are always in their own language. After a successful save, the view calls `getLanguage()` then `setLanguage`.

- [ ] **Step 1: Test** (existing Settings view test style): choosing "English" and saving sends `language: "en"` and the heading changes to the English `tr.settings.title`.
- [ ] **Step 2: Run** `npm test --prefix ui` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test --prefix ui` → PASS; open the preview, switch to English, screenshot Devices, Settings and a device detail.

### Task 8: Leak check and docs

**Files:**
- Modify: `docs/ARCHITECTURE.md` (a short "Language" section), `README.md` (one line)

- [ ] **Step 1: Run** `grep -rnE "[çğıöşüÇĞİÖŞÜ]" crates src-tauri --include=*.rs`, ignoring `*_tests.rs`, `#[cfg(test)]` modules, comments and lines inside `t!`/`ts!` calls. Expected: nothing left.
- [ ] **Step 2: Run** the same idea on `ui/src` outside `i18n/tr/` and tests. Expected: nothing left.
- [ ] **Step 3: Run** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm test --prefix ui`, `npm run build --prefix ui`, `npm run check:bindings --prefix ui` → all PASS.
- [ ] **Step 4:** Write the docs. No commit unless the user asks.
