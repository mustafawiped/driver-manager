// The UI language, kept apart from ./index so ./locale can read it without an import cycle.
// ./index's `setLanguage` is the only writer.
import type { Language } from "../bindings/Language";

let language: Language = "tr";

export function currentLanguage(): Language {
  return language;
}

export function storeLanguage(next: Language): void {
  language = next;
}
