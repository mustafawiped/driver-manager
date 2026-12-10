// Small, pure formatting helpers. No Intl, so output is identical in every locale and in tests.

const MONTHS = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
] as const;

function daysInMonth(year: number, month: number): number {
  if (month === 2) return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0 ? 29 : 28;
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

function formatDay(year: number, month: number, day: number): string | null {
  const name = MONTHS[month - 1];
  if (name === undefined || day < 1 || day > daysInMonth(year, month)) return null;
  return `${day} ${name} ${year}`;
}

/** `DriverDate` wire form `YYYY-MM-DD` to "1 March 2024". Anything else is returned unchanged. */
export function formatDriverDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return iso;
  return formatDay(Number(m[1]), Number(m[2]), Number(m[3])) ?? iso;
}

/** SMBIOS/registry BIOS date `MM/DD/YYYY` to "14 August 2024". Anything else is returned unchanged. */
export function formatBiosDate(raw: string): string {
  const m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(raw.trim());
  if (!m) return raw;
  return formatDay(Number(m[3]), Number(m[1]), Number(m[2])) ?? raw;
}

/** A u32 as `0x` plus eight uppercase hex digits, e.g. `0xC0000490`. */
export function formatHex32(value: number): string {
  return `0x${(value >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
}

/** Keeps the start and end of a long machine string: `3f1a9c2e4b…9e07d42a`. */
export function middleTruncate(value: string, head = 10, tail = 8): string {
  if (value.length <= head + tail + 1) return value;
  return `${value.slice(0, head)}…${value.slice(-tail)}`;
}

/** "1 device", "2 devices". */
export function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

export function yesNo(value: boolean): string {
  return value ? "Yes" : "No";
}

/** RFC 3339 timestamp to its calendar date, "14 March 2024". Anything else is returned unchanged. */
export function formatTimestampDate(rfc3339: string): string {
  const m = /^(\d{4}-\d{2}-\d{2})T/.exec(rfc3339.trim());
  return m?.[1] === undefined ? rfc3339 : formatDriverDate(m[1]);
}
