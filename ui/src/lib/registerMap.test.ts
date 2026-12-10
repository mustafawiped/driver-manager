import { describe, expect, it } from "vitest";
import { parseHardwareId } from "./hardwareId";
import { splitRaw } from "./registerMap";

describe("splitRaw", () => {
  it("rebuilds the string from fields and the separators between them", () => {
    const id = "PCI\\VEN_8086&DEV_A0F0&REV_20";
    const segments = parseHardwareId(id)?.segments ?? [];
    const pieces = splitRaw(id, segments.map((s, i) => ({ key: String(i), range: [s.start, s.end] as const })));
    expect(pieces.map((p) => p.text).join("")).toBe(id);
    expect(pieces).toEqual([
      { text: "PCI", start: 0, key: "0" },
      { text: "\\", start: 3, key: null },
      { text: "VEN_8086", start: 4, key: "1" },
      { text: "&", start: 12, key: null },
      { text: "DEV_A0F0", start: 13, key: "2" },
      { text: "&", start: 21, key: null },
      { text: "REV_20", start: 22, key: "3" },
    ]);
  });

  it("maps the rank's hex digits to its fields", () => {
    const pieces = splitRaw("0x00FF2005", [
      { key: "idPosition", range: [7, 10] },
      { key: "signature", range: [2, 4] },
      { key: "feature", range: [4, 6] },
      { key: "matchType", range: [6, 7] },
    ]);
    expect(pieces.map((p) => [p.text, p.key])).toEqual([
      ["0x", null],
      ["00", "signature"],
      ["FF", "feature"],
      ["2", "matchType"],
      ["005", "idPosition"],
    ]);
  });

  it("ignores overlapping, empty and out-of-range ranges", () => {
    const pieces = splitRaw("ABCDEF", [
      { key: "a", range: [0, 3] },
      { key: "overlap", range: [2, 4] },
      { key: "empty", range: [4, 4] },
      { key: "past", range: [5, 9] },
    ]);
    expect(pieces).toEqual([
      { text: "ABC", start: 0, key: "a" },
      { text: "DEF", start: 3, key: null },
    ]);
  });
});
