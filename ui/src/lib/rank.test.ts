import { describe, expect, it } from "vitest";
import {
  decodeRank,
  deviceIdIndex,
  explainRank,
  featureScore,
  idScore,
  isSigned,
  matchType,
  matchedId,
  matchedList,
  ordinal,
  signatureScore,
} from "./rank";

describe("rank fields", () => {
  // Same cases as `rank_fields_decode` in crates/dm-core/tests/contracts.rs.
  it("rank_fields_decode", () => {
    const rank = 0x00ff_2005;
    expect(matchType(rank)).toBe("compatibleToHardware");
    expect(featureScore(rank)).toBe(0xff);
    expect(deviceIdIndex(rank)).toBe(5);
    expect(isSigned(rank)).toBe(true);
    expect(isSigned(0x80ff_0001)).toBe(false);

    const hardwareIds = ["PCI\\VEN_8086&DEV_15F3"];
    const compatibleIds = Array.from({ length: 6 }, (_, i) => `COMPAT${i}`);
    expect(matchedId(rank, hardwareIds, compatibleIds)).toBe("COMPAT5");
  });

  it("splits SS, GG, T and HHH", () => {
    const rank = 0x0d12_3abc;
    expect(signatureScore(rank)).toBe(0x0d);
    expect(featureScore(rank)).toBe(0x12);
    expect(matchType(rank)).toBe("compatibleToCompatible");
    expect(idScore(rank)).toBe(0xabc);
  });

  it("reads only the low byte of HHH for compatible-to-compatible matches", () => {
    expect(deviceIdIndex(0x00ff_3102)).toBe(2);
    expect(deviceIdIndex(0x00ff_2102)).toBe(0x102);
  });

  it("maps every match type nibble", () => {
    expect(matchType(0x00ff_0000)).toBe("hardwareToHardware");
    expect(matchType(0x00ff_1000)).toBe("hardwareToCompatible");
    expect(matchType(0x00ff_2000)).toBe("compatibleToHardware");
    expect(matchType(0x00ff_3000)).toBe("compatibleToCompatible");
    expect(matchType(0x00ff_4000)).toBe("undefined");
    expect(matchType(0x00ff_f000)).toBe("undefined");
  });

  it("points hardware matches into the hardware IDs and has no ID for an undefined type", () => {
    const hw = ["HW0", "HW1"];
    const compat = ["C0"];
    expect(matchedList(0x00ff_1001)).toBe("hardware");
    expect(matchedId(0x00ff_0001, hw, compat)).toBe("HW1");
    expect(matchedId(0x00ff_0002, hw, compat)).toBeNull();
    expect(matchedList(0x00ff_5000)).toBeNull();
    expect(matchedId(0x00ff_5000, hw, compat)).toBeNull();
  });

  it("treats any bit of the top nibble as unsigned", () => {
    expect(isSigned(0x0fff_ffff)).toBe(true);
    expect(isSigned(0x10ff_0000)).toBe(false);
    expect(isSigned(0xff00_0000)).toBe(false);
  });
});

describe("decodeRank", () => {
  it("decodes the fields the register map draws", () => {
    const decoded = decodeRank(0x00ff_2005, ["HW0"], ["C0", "C1", "C2", "C3", "C4", "PCI\\CC_0C0330"], "whql");
    expect(decoded.hex).toBe("0x00FF2005");
    expect(decoded.list).toBe("compatible");
    expect(decoded.index).toBe(5);
    expect(decoded.matchedId).toBe("PCI\\CC_0C0330");
    expect(decoded.fields.map((f) => [f.label, f.bits, f.value, f.meaning, f.tone])).toEqual([
      ["Signature score", [31, 24], "00", "Trusted signer", "ok"],
      ["Feature score", [23, 16], "FF", "Not set by the INF", "neutral"],
      ["Match type", [15, 12], "2", "Compatible to hardware", "neutral"],
      ["ID position", [11, 0], "005", "6th of 6 compatible IDs", "neutral"],
    ]);
  });

  it("keeps the signature cell neutral unless Microsoft signed the package", () => {
    for (const kind of ["inbox", "whql"] as const) {
      expect(decodeRank(0x00ff_0000, [], [], kind).fields[0]?.tone).toBe("ok");
    }
    for (const kind of ["untrusted", "attestation", "trustedPublisher", "unknown", null] as const) {
      const [signature] = decodeRank(0x00ff_0000, [], [], kind).fields;
      expect(signature?.tone, String(kind)).toBe("neutral");
      expect(signature?.meaning).toBe("Trusted signer; Windows ranks all trusted signatures alike");
    }
  });

  it("flags an unsigned rank and a feature score set by the INF, without a second base", () => {
    const [signature, feature, type] = decodeRank(0x8012_0000, ["HW0"], []).fields;
    expect(signature?.meaning).toBe("Unsigned or unknown signature");
    expect(signature?.tone).toBe("problem");
    expect(feature?.value).toBe("12");
    expect(feature?.meaning).toBe("Set by the INF; lower is preferred");
    expect(type?.meaning).toBe("Hardware to hardware");
    expect(type?.tone).toBe("ok");
  });

  it("counts the ID position from 1, like the ID lists, against the list's length", () => {
    const position = (rank: number, hw: string[], compat: string[] = []) =>
      decodeRank(rank, hw, compat).fields.find((f) => f.key === "idPosition")?.meaning;
    expect(position(0x00ff_0000, ["HW0"])).toBe("1st of 1 hardware ID");
    expect(position(0x00ff_0001, ["HW0", "HW1", "HW2", "HW3"])).toBe("2nd of 4 hardware IDs");
    expect(position(0x00ff_0005, ["HW0", "HW1"])).toBe("6th hardware ID; the device lists only 2");
    expect(position(0x00ff_2000, ["HW0"], [])).toBe("1st compatible ID; the device lists none");
    // Compatible-to-compatible: HHH = 0x102, and only its low byte (2) indexes the device's list.
    expect(position(0x00ff_3102, ["HW0"], ["C0", "C1", "C2"])).toBe("Low byte: 3rd of 3 compatible IDs");
    expect(position(0x00ff_7000, ["HW0"])).toBe("No ID list for this match type");
  });

  it("names every match type briefly", () => {
    const type = (rank: number) => decodeRank(rank, [], []).fields.find((f) => f.key === "matchType")?.meaning;
    expect([0x00ff_0000, 0x00ff_1000, 0x00ff_2000, 0x00ff_3000, 0x00ff_9000].map(type)).toEqual([
      "Hardware to hardware",
      "Hardware to compatible",
      "Compatible to hardware",
      "Compatible to compatible",
      "Not defined",
    ]);
  });

  it("explains the best kind of match in one sentence", () => {
    expect(explainRank(0x00ff_0000)).toBe(
      "Windows matched this driver to the device's most specific hardware ID: the best kind of match.",
    );
    expect(explainRank(0x00ff_0001)).toMatch(/one of the device's hardware IDs, though not the most specific/);
    expect(explainRank(0x00ff_1000)).toMatch(/hardware IDs to a compatible ID in the INF/);
    expect(explainRank(0x00ff_2005)).toMatch(/compatible IDs to a hardware ID in the INF/);
    // The match type only decides between drivers whose signature and feature scores tie.
    expect(explainRank(0x00ff_2005)).toMatch(/with the same signature and feature scores/);
    expect(explainRank(0x00ff_3000)).toMatch(/most generic kind of match/);
    expect(explainRank(0x00ff_7000)).toMatch(/does not define/);
  });
});

describe("ordinal", () => {
  it("uses st, nd, rd and th, with th for 11 to 13", () => {
    expect([1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101, 111, 112].map(ordinal)).toEqual([
      "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "101st", "111th", "112th",
    ]);
  });
});
