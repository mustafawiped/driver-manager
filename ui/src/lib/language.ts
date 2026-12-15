// The app's language setting (Settings.language): follow Windows (null) or a chosen language.
// A change takes effect by reloading the page (see ../i18n/index.ts).
import type { Language } from "../bindings/Language";
import type { Settings } from "../bindings/Settings";

export type LanguageChoice = "windows" | Language;

export const LANGUAGE_CHOICES: readonly LanguageChoice[] = ["windows", "tr", "en"];

/** Each language's own name, the same in either UI language. */
const NAMES: Readonly<Record<Language, string>> = { tr: "Türkçe", en: "English" };

export function languageLabel(language: Language): string {
  return NAMES[language];
}

export function languageChoice(settings: Settings): LanguageChoice {
  return settings.language ?? "windows";
}

export function withLanguageChoice(settings: Settings, choice: LanguageChoice): Settings {
  return { ...settings, language: choice === "windows" ? null : choice };
}
