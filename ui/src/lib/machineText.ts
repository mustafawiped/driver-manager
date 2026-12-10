// Where a long machine string (a device instance ID, a hardware ID) may wrap. Browsers
// see these strings as one unbreakable word and, told to wrap anywhere, cut them mid-token
// ("SUBSYS_0094" / "8086"). Breaking just after a separator keeps every token whole.

/** Path, list and GUID separators: a line may end right after one of these. */
const SEPARATORS = new Set(["\\", "/", "&", ".", "-", "}"]);

/** Indexes where `text` may wrap: just after each separator, never at either end. */
export function machineBreaks(text: string): number[] {
  const points: number[] = [];
  for (let i = 1; i < text.length; i++) {
    if (SEPARATORS.has(text.charAt(i - 1))) points.push(i);
  }
  return points;
}

/**
 * Cuts `text[start, end)` at the break points inside it. A break that falls exactly on
 * `start` gives a leading empty chunk, so a slice can still mark it. Joining the chunks
 * gives the slice back.
 */
export function machineChunks(text: string, start = 0, end = text.length): string[] {
  const chunks: string[] = [];
  let at = start;
  for (const point of machineBreaks(text)) {
    if (point < start || point >= end) continue;
    chunks.push(text.slice(at, point));
    at = point;
  }
  chunks.push(text.slice(at, end));
  return chunks;
}
