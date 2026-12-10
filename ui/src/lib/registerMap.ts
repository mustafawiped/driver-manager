// Splits a raw machine string into the parts a register-map decoder links to its cells.

export interface RawPiece {
  text: string;
  /** Where the piece starts in the raw string. */
  start: number;
  /** The cell this text was decoded into, or null for separators and keys between fields. */
  key: string | null;
}

export interface RawRange {
  key: string;
  /** Half-open range in the raw string. */
  range: readonly [number, number];
}

/** Covers the whole string in order. Ranges that overlap, are empty or run past the end are ignored. */
export function splitRaw(raw: string, ranges: readonly RawRange[]): RawPiece[] {
  const sorted = [...ranges].sort((a, b) => a.range[0] - b.range[0]);
  const pieces: RawPiece[] = [];
  let at = 0;
  for (const { key, range } of sorted) {
    const [start, end] = range;
    if (start < at || start >= end || end > raw.length) continue;
    if (start > at) pieces.push({ text: raw.slice(at, start), start: at, key: null });
    pieces.push({ text: raw.slice(start, end), start, key });
    at = end;
  }
  if (at < raw.length) pieces.push({ text: raw.slice(at), start: at, key: null });
  return pieces;
}
