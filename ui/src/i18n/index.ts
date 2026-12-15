// User-visible text in the current language. Every string the app shows lives in ./tr
// (Turkish) and ./en (English), one object per area, both with the same shape: `Messages`
// makes a key missing from either a type error. Code reads them through `tr` (`tr.devices.…`,
// `tr.assistant.…`); parameterised text is a function.
//
// The language is set once before the app's modules load (main.tsx), and a change in
// Settings reloads the page: several modules copy texts into constants when they load, so a
// language switch never happens under a running app. `setLanguage` still copies the new
// texts into the existing objects, so a reference to a section (`const T = tr.assistant`)
// stays valid in tests that switch.
import type { Language } from "../bindings/Language";
import { currentLanguage, storeLanguage } from "./current";
import { enMessages } from "./en";
import { formatCount, formatDecimal, locale, months } from "./locale";
import { trMessages } from "./tr";

/** A dictionary's type with every literal widened, so ./en need not repeat ./tr's text. */
type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => infer R
    ? (...args: A) => Widen<R>
    : T extends readonly (infer U)[]
      ? readonly Widen<U>[]
      : T extends object
        ? { readonly [K in keyof T]: Widen<T[K]> }
        : T;

export type Messages = Widen<typeof trMessages>;

const DICTIONARIES: Readonly<Record<Language, Messages>> = { tr: trMessages, en: enMessages };

type Bag = Record<string, unknown>;

function isBag(value: unknown): value is Bag {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Copies `from` into `into` in place: nested objects are merged, arrays refilled. */
function fill(into: Bag, from: Bag): void {
  for (const [key, value] of Object.entries(from)) {
    const target = into[key];
    if (isBag(value) && isBag(target)) fill(target, value);
    else if (Array.isArray(value) && Array.isArray(target)) target.splice(0, target.length, ...value);
    else if (isBag(value)) {
      const copy: Bag = {};
      fill(copy, value);
      into[key] = copy;
    } else if (Array.isArray(value)) into[key] = [...value];
    else into[key] = value;
  }
}

function fresh(lang: Language): Messages {
  const copy: Bag = {};
  fill(copy, DICTIONARIES[lang] as unknown as Bag);
  return copy as unknown as Messages;
}

/** The texts of the current language. */
export const tr: Messages = fresh("tr");

/** Makes `lang` the UI language: texts, number and date formats, and `<html lang>`. */
export function setLanguage(lang: Language): void {
  storeLanguage(lang);
  fill(tr as unknown as Bag, DICTIONARIES[lang] as unknown as Bag);
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

export { currentLanguage, formatCount, formatDecimal, locale, months };
