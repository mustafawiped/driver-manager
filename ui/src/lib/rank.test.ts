import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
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
      [tr.decoders.signatureScore, [31, 24], "00", tr.decoders.trustedSigner, "ok"],
      [tr.decoders.featureScore, [23, 16], "FF", tr.decoders.featureNotSet, "neutral"],
      [tr.decoders.matchType, [15, 12], "2", tr.decoders.matchTypes.compatibleToHardware, "neutral"],
      [tr.decoders.idPosition, [11, 0], "005", "6 uyumlu kimlikten 6.", "neutral"],
    ]);
  });

  it("keeps the signature cell neutral unless Microsoft signed the package", () => {
    for (const kind of ["inbox", "whql"] as const) {
      expect(decodeRank(0x00ff_0000, [], [], kind).fields[0]?.tone).toBe("ok");
    }
    for (const kind of ["untrusted", "attestation", "trustedPublisher", "unknown", null] as const) {
      const [signature] = decodeRank(0x00ff_0000, [], [], kind).fields;
      expect(signature?.tone, String(kind)).toBe("neutral");
      expect(signature?.meaning).toBe(tr.decoders.trustedSignerAlike);
    }
  });

  it("flags an unsigned rank and a feature score set by the INF, without a second base", () => {
    const [signature, feature, type] = decodeRank(0x8012_0000, ["HW0"], []).fields;
    expect(signature?.meaning).toBe(tr.decoders.unsigned);
    expect(signature?.tone).toBe("problem");
    expect(feature?.value).toBe("12");
    expect(feature?.meaning).toBe(tr.decoders.featureSet);
    expect(type?.meaning).toBe(tr.decoders.matchTypes.hardwareToHardware);
    expect(type?.tone).toBe("ok");
  });

  it("counts the ID position from 1, like the ID lists, against the list's length", () => {
    const position = (rank: number, hw: string[], compat: string[] = []) =>
      decodeRank(rank, hw, compat).fields.find((f) => f.key === "idPosition")?.meaning;
    expect(position(0x00ff_0000, ["HW0"])).toBe("1 donanım kimliğinden 1.");
    expect(position(0x00ff_0001, ["HW0", "HW1", "HW2", "HW3"])).toBe("4 donanım kimliğinden 2.");
    expect(position(0x00ff_0005, ["HW0", "HW1"])).toBe("6. donanım kimliği; cihazda yalnızca 2 tane var");
    expect(position(0x00ff_2000, ["HW0"], [])).toBe("1. uyumlu kimlik; cihazda hiç yok");
    // Compatible-to-compatible: HHH = 0x102, and only its low byte (2) indexes the device's list.
    expect(position(0x00ff_3102, ["HW0"], ["C0", "C1", "C2"])).toBe("Düşük bayt: 3 uyumlu kimlikten 3.");
    expect(position(0x00ff_7000, ["HW0"])).toBe(tr.decoders.noIdList);
  });

  it("names every match type briefly", () => {
    const type = (rank: number) => decodeRank(rank, [], []).fields.find((f) => f.key === "matchType")?.meaning;
    expect([0x00ff_0000, 0x00ff_1000, 0x00ff_2000, 0x00ff_3000, 0x00ff_9000].map(type)).toEqual([
      "Donanımdan donanıma",
      "Donanımdan uyumluya",
      "Uyumludan donanıma",
      "Uyumludan uyumluya",
      "Tanımsız",
    ]);
  });

  it("explains the best kind of match in one sentence", () => {
    expect(explainRank(0x00ff_0000)).toBe(
      "Windows bu sürücüyü cihazın en ayrıntılı donanım kimliğiyle eşleştirdi: en iyi eşleşme türü.",
    );
    expect(explainRank(0x00ff_0001)).toMatch(/donanım kimliklerinden biriyle eşleştirdi, ancak en ayrıntılı olanla değil/);
    expect(explainRank(0x00ff_1000)).toMatch(/donanım kimliklerinden birini INF'teki bir uyumlu kimlikle/);
    expect(explainRank(0x00ff_2005)).toMatch(/uyumlu kimliklerinden birini INF'teki bir donanım kimliğiyle/);
    // The match type only decides between drivers whose signature and feature scores tie.
    expect(explainRank(0x00ff_2005)).toMatch(/imza ve özellik puanları aynı olan/);
    expect(explainRank(0x00ff_3000)).toMatch(/en genel eşleşme türü/);
    expect(explainRank(0x00ff_7000)).toMatch(/tanımlı değil/);
  });
});

describe("ordinal", () => {
  it("writes the number and a full stop, as Turkish does", () => {
    expect([1, 2, 3, 4, 11, 12, 13, 21, 101, 1000].map(ordinal)).toEqual([
      "1.", "2.", "3.", "4.", "11.", "12.", "13.", "21.", "101.", "1.000.",
    ]);
  });
});
