import { describe, expect, it } from "vitest";
import { machineBreaks, machineChunks } from "./machineText";

describe("machineBreaks", () => {
  it("allows a break just after each separator", () => {
    expect(machineBreaks("PCI\\VEN_8086&DEV_51F0")).toEqual([4, 13]);
  });

  it("never breaks at either end", () => {
    expect(machineBreaks("\\ABC&")).toEqual([1]);
    expect(machineBreaks("")).toEqual([]);
    expect(machineBreaks("&")).toEqual([]);
  });

  it("has no break inside a token", () => {
    expect(machineBreaks("SUBSYS_00948086")).toEqual([]);
  });
});

describe("machineChunks", () => {
  it("cuts an instance ID into whole tokens", () => {
    const id = "PCI\\VEN_10EC&DEV_525A&SUBSYS_0B041028&REV_01\\4&3C2D1E0F&0&00E1";
    const chunks = machineChunks(id);
    expect(chunks).toEqual([
      "PCI\\",
      "VEN_10EC&",
      "DEV_525A&",
      "SUBSYS_0B041028&",
      "REV_01\\",
      "4&",
      "3C2D1E0F&",
      "0&",
      "00E1",
    ]);
    expect(chunks.join("")).toBe(id);
  });

  it("splits GUID-shaped software IDs at dots, braces and hyphens", () => {
    expect(machineChunks("SWD\\MMDEVAPI\\{0.0.0.00000000}.{6b5e-41}")).toEqual([
      "SWD\\",
      "MMDEVAPI\\",
      "{0.",
      "0.",
      "0.",
      "00000000}",
      ".",
      "{6b5e-",
      "41}",
    ]);
  });

  it("cuts a slice in the whole string's places, marking a break at its start", () => {
    const id = "USB\\VID_1050&PID_0407";
    // "VID_1050&PID_" starts right after the backslash, so it starts with a break.
    expect(machineChunks(id, 4, 17)).toEqual(["", "VID_1050&", "PID_"]);
    expect(machineChunks(id, 0, 3)).toEqual(["USB"]);
    expect(machineChunks(id, 17)).toEqual(["0407"]);
  });

  it("returns one empty chunk for an empty string", () => {
    expect(machineChunks("")).toEqual([""]);
  });
});
