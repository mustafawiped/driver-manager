import { describe, expect, it } from "vitest";
import { formatBiosDate, formatDriverDate, formatHex32, formatTimestampDate, middleTruncate, plural } from "./format";

describe("formatDriverDate", () => {
  it("writes the day, month name and year", () => {
    expect(formatDriverDate("2024-03-01")).toBe("1 March 2024");
    expect(formatDriverDate("2023-12-31")).toBe("31 December 2023");
    expect(formatDriverDate("2024-02-29")).toBe("29 February 2024");
  });

  it("returns anything it cannot read unchanged", () => {
    expect(formatDriverDate("2023-02-29")).toBe("2023-02-29");
    expect(formatDriverDate("2024-13-01")).toBe("2024-13-01");
    expect(formatDriverDate("03/01/2024")).toBe("03/01/2024");
  });
});

describe("formatBiosDate", () => {
  it("reads the SMBIOS month/day/year form", () => {
    expect(formatBiosDate("08/14/2024")).toBe("14 August 2024");
    expect(formatBiosDate("1/2/2023")).toBe("2 January 2023");
    expect(formatBiosDate("20240814")).toBe("20240814");
  });
});

describe("formatHex32", () => {
  it("pads to eight uppercase digits, also above 2^31", () => {
    expect(formatHex32(0x00ff_2005)).toBe("0x00FF2005");
    expect(formatHex32(0xc000_0490)).toBe("0xC0000490");
    expect(formatHex32(0)).toBe("0x00000000");
  });
});

describe("middleTruncate", () => {
  it("keeps the head and tail of a long value", () => {
    const sha = "3f1a9c2e4b7d60581e2f9a0c7b3d5e6f8a9b0c1d2e3f4a5b6c7d8e9f07d42a10";
    expect(middleTruncate(sha)).toBe("3f1a9c2e4b…07d42a10");
    expect(middleTruncate(sha, 4, 4)).toBe("3f1a…2a10");
  });

  it("leaves short values alone", () => {
    expect(middleTruncate("0123456789abcdef")).toBe("0123456789abcdef");
  });
});

describe("plural", () => {
  it("picks the form by count", () => {
    expect(plural(1, "device", "devices")).toBe("1 device");
    expect(plural(0, "device", "devices")).toBe("0 devices");
  });
});

describe("formatTimestampDate", () => {
  it("keeps the date of an RFC 3339 timestamp", () => {
    expect(formatTimestampDate("2024-03-14T09:12:44Z")).toBe("14 March 2024");
    expect(formatTimestampDate("2024-03-14T23:30:00-05:00")).toBe("14 March 2024");
    expect(formatTimestampDate("yesterday")).toBe("yesterday");
  });
});
