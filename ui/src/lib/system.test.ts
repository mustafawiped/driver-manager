import { describe, expect, it } from "vitest";
import { pcDisplayName, pcModel, policyRows, searchOrderLabel, windowsVersion } from "./system";
import { system } from "./testing";

describe("pcModel", () => {
  it("uses the product name outside Lenovo", () => {
    expect(pcModel(system())).toEqual({ title: "Latitude 5530", alternate: null });
  });

  it("uses the friendly SystemVersion on Lenovo and shows both when they differ", () => {
    const lenovo = system({ oem: "lenovo", manufacturer: "LENOVO", productName: "20XWCTO1WW", productVersion: "ThinkPad X1 Carbon Gen 9" });
    expect(pcModel(lenovo)).toEqual({ title: "ThinkPad X1 Carbon Gen 9", alternate: "20XWCTO1WW" });
  });

  it("does not offer a revision outside Lenovo as a second model name", () => {
    expect(pcModel(system({ oem: "msi", productName: "Cyborg 15 A13VE", productVersion: "REV:1.0" }))).toEqual({
      title: "Cyborg 15 A13VE",
      alternate: null,
    });
  });

  it("falls back when one of the strings is missing or blank", () => {
    expect(pcModel(system({ oem: "lenovo", productVersion: " ", productName: "20XWCTO1WW" }))).toEqual({
      title: "20XWCTO1WW",
      alternate: null,
    });
    expect(pcModel(system({ productName: null, productVersion: null })).title).toBeNull();
  });
});

describe("pcDisplayName", () => {
  it("prefixes the brand unless the model already names it", () => {
    expect(pcDisplayName(system())).toBe("Dell Latitude 5530");
    expect(pcDisplayName(system({ oem: "hp", productName: "HP EliteBook 840 G9" }))).toBe("HP EliteBook 840 G9");
    expect(pcDisplayName(system({ oem: "other", manufacturer: "Framework", productName: "Laptop 13" }))).toBe("Framework Laptop 13");
  });

  it("says This PC when Windows reported nothing", () => {
    expect(pcDisplayName(system({ oem: "other", manufacturer: null, productName: null }))).toBe("This PC");
  });
});

describe("policy", () => {
  it("joins the build and update revision", () => {
    expect(windowsVersion(system().os)).toBe("10.0.26200.7462");
  });

  it("names the driver search order values", () => {
    expect([null, 0, 1, 2, 9].map(searchOrderLabel)).toEqual([
      "Not set",
      "Never search Windows Update",
      "Always search Windows Update",
      "Search Windows Update only if needed",
      "Value 9",
    ]);
  });

  it("lists every setting, the WSUS server as a machine string", () => {
    const rows = policyRows({ ...system().policy, wsusServer: "https://wsus.example:8531", driversFromWsus: true }, true);
    expect(rows.map((r) => [r.label, r.value])).toEqual([
      ["Managed by your organization", "Yes"],
      ["Drivers from Windows Update", "Allowed"],
      ["WSUS server", "https://wsus.example:8531"],
      ["Windows Update online", "Allowed"],
      ["Driver updates come from", "WSUS"],
      ["Driver search order", "Not set"],
      ["Device installation restrictions", "Not set"],
      ["Attestation-signed packages", "Not allowed"],
    ]);
    expect(rows.find((r) => r.label === "WSUS server")?.mono).toBe(true);
  });

  it("states each policy that is set as its verdict", () => {
    const policy = {
      ...system().policy,
      excludeWuDrivers: true,
      noInternetWu: true,
      deviceInstallRestricted: true,
      allowAttestationSigned: true,
    };
    const value = (label: string) => policyRows(policy, true).find((r) => r.label === label)?.value;
    expect(value("Drivers from Windows Update")).toBe("Excluded");
    expect(value("Windows Update online")).toBe("Blocked");
    expect(value("Device installation restrictions")).toBe("Set");
    expect(value("Attestation-signed packages")).toBe("Allowed");
  });
});
