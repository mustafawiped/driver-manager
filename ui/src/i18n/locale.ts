// Number and date formatting for the current UI language (./current). Counts and decimals
// use Intl ("11.000" and "12,4" in Turkish, "11,000" and "12.4" in English); month names are
// spelled out here so dates read the same in every runtime and test ("1 Mart 2024",
// "1 March 2024").
import { currentLanguage } from "./current";

const MONTH_NAMES = {
  tr: [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
    "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık",
  ],
  en: [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
  ],
} as const;

/** The BCP 47 tag for Intl and `toLocaleLowerCase`. */
export function locale(): string {
  return currentLanguage() === "tr" ? "tr-TR" : "en-GB";
}

/** Month names, January first. */
export function months(): readonly string[] {
  return MONTH_NAMES[currentLanguage()];
}

/** "11.000" / "11,000": a count with the language's digit grouping. */
export function formatCount(n: number): string {
  return Math.max(0, Math.round(n)).toLocaleString(locale());
}

/** "12,4" / "12.4": a number with exactly `digits` decimals. */
export function formatDecimal(value: number, digits: number): string {
  return value.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits });
}
