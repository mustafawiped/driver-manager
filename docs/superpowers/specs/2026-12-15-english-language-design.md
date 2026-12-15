# English language option — design

Approved by the user on 2026-12-15.

## Intent

The app is Turkish only. Add English as a second language for the whole app: UI, backend
messages and the elevated helper's dialogs. In English mode no user-facing text stays Turkish.

## Goals

- A **Language** setting: "Follow Windows" (default), "Türkçe", "English".
- "Follow Windows": Windows UI language Turkish gives Turkish, anything else English.
- Stored in `settings.json`; settings files written before this change still load.
- UI: `ui/src/i18n/en.ts` with the same shape as `tr.ts`; TypeScript checks every key
  exists in both. Components keep reading one object; a language change re-renders.
- Numbers and dates follow the language ("11.000 / 1 Mart 2024", "11,000 / 1 March 2024").
- Rust: a process-wide current language in `dm-core`, every user-facing text written as
  both languages through one macro. Tests can pick a language per thread.
- Code that matches on generated text (the "to be confirmed" estimate marker,
  "already rolled back") recognises both languages.
- The helper learns the language from the job it receives, so its dialogs match.
- The assistant is told to reply in the chosen language.

## Non-goals

- `detail` fields, logs and the assistant's system prompt stay English.
- Text already generated (history entries, search results held in memory) stays in the
  language it was written in. A new search after a change uses the new language.
- No third language; the structure must allow one later without redesign.

## Approaches considered

1. **Own dictionaries + bilingual Rust macro (chosen).** Reuses the existing `tr` structure,
   no new dependency, text stays next to the code that uses it.
2. i18next / react-intl in the UI: replaces a working, typed structure for no gain.
3. Fluent (`.ftl`) files in Rust: heavy for ~400 strings and moves text away from code.

## Left to the builder

- Exact macro shape, the IPC/command surface that tells the UI the effective language,
  helper protocol version handling.
