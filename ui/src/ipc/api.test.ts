// Mirrors the Rust contract tests in crates/dm-core/tests/contracts.rs (CONTRACTS.md section 19)
// for the `api.ts` helpers that decide checkboxes and Check buttons.
import { describe, expect, it } from "vitest";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { InstallMethod } from "../bindings/InstallMethod";
import type { Verdict } from "../bindings/Verdict";
import { isAppError, isCheckable, isInstallable } from "./api";

function candidate(overrides: Partial<DriverCandidate> = {}): DriverCandidate {
  return {
    id: "c",
    deviceId: "d",
    source: "windows-update",
    trust: "officialApi",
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
    verdict: "fillsMissing",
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

const ALL_METHODS: InstallMethod[] = ["infPackage", "extractedInf", "vendorInstaller", "windowsUpdateOnly", "localPackage"];
const ALL_VERDICTS: Verdict[] = [
  "fillsMissing", "betterRank", "newer", "same", "older", "lowerRank", "notApplicable", "needsPackage",
];
const OFFERS: Verdict[] = ["fillsMissing", "betterRank", "newer"];

describe("isInstallable", () => {
  it("windows_update_only_candidates_are_never_installable", () => {
    // Windows Update has a driver for a device with none, but no public download.
    const offered = candidate({ installMethod: "windowsUpdateOnly", verdict: "fillsMissing" });
    expect(isInstallable(offered)).toBe(false);

    const downloadable = { ...offered, installMethod: "infPackage" as const };
    expect(isInstallable(downloadable)).toBe(true);
  });

  it("accepts exactly the offers this app can download", () => {
    for (const verdict of ALL_VERDICTS) {
      for (const installMethod of ALL_METHODS) {
        const expected = OFFERS.includes(verdict) && installMethod !== "windowsUpdateOnly";
        expect(isInstallable(candidate({ verdict, installMethod })), `${verdict}/${installMethod}`).toBe(expected);
      }
    }
  });
});

describe("isCheckable", () => {
  it("only_candidates_a_dry_run_can_confirm_are_checkable", () => {
    const pending = candidate({ installMethod: "infPackage", verdict: "needsPackage" });
    expect(isCheckable(pending)).toBe(true);
    expect(isInstallable(pending)).toBe(false);
    // No INF to rank, or nothing to download.
    for (const installMethod of ["vendorInstaller", "windowsUpdateOnly"] as const) {
      expect(isCheckable({ ...pending, installMethod }), installMethod).toBe(false);
    }
  });

  it("never offers a Check button for a verdict that is already known", () => {
    for (const verdict of ALL_VERDICTS.filter((v) => v !== "needsPackage")) {
      expect(isCheckable(candidate({ verdict })), verdict).toBe(false);
    }
  });
});

describe("isAppError", () => {
  it("narrows the backend's error shape and nothing else", () => {
    expect(isAppError({ code: "platform", message: "A Windows API call failed.", detail: null, retriable: false })).toBe(true);
    expect(isAppError(new Error("boom"))).toBe(false);
    expect(isAppError("platform")).toBe(false);
    expect(isAppError(null)).toBe(false);
  });
});
