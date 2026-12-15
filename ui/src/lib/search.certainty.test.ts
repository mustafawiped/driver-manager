import { describe, expect, it } from "vitest";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import { CERTAINTY_TEXT, verdictCertainty } from "./search";

function candidate(overrides: Partial<DriverCandidate>): DriverCandidate {
  return {
    id: "c",
    deviceId: "d",
    source: "microsoft-update-catalog",
    trust: "fragileScrape",
    title: "Network adapter driver",
    provider: "Intel",
    version: null,
    date: "2024-06-01",
    matched: null,
    osApplicability: null,
    arch: null,
    infClass: "Net",
    optional: false,
    package: null,
    installMethod: "infPackage",
    signature: "whql",
    estimatedRank: null,
    verdict: "newer",
    risks: [],
    reasons: [],
    notApplicable: null,
    osLabelClass: null,
    hiddenByDefault: false,
    dataAsOf: null,
    checkedAt: null,
    ...overrides,
  };
}

describe("verdictCertainty", () => {
  it("calls a source verdict an estimate until a Check confirms it on this PC", () => {
    expect(verdictCertainty(candidate({}))).toBe("estimate");
    const checked = candidate({ checkedAt: "2026-12-15T10:00:00Z" });
    expect(verdictCertainty(checked)).toBe("checked");
    expect(CERTAINTY_TEXT.checked).toMatch(/Bu bilgisayarda denetlendi/);
  });

  it("keeps Driver Store ranks definitive and facts without a certainty line", () => {
    expect(verdictCertainty(candidate({ trust: "localCopy" }))).toBe("definitive");
    expect(verdictCertainty(candidate({ verdict: "needsPackage" }))).toBe("pending");
    expect(verdictCertainty(candidate({ verdict: "notApplicable", checkedAt: "2026-12-15T10:00:00Z" }))).toBe("none");
  });
});
