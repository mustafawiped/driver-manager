import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
import { SIGNATURE_META, driverOrigin, ekuName, isMicrosoftSigned, signatureLabel } from "./status";

const t = tr.status;

describe("signatureLabel", () => {
  it("tells a check that gave no verdict from a check that did not run", () => {
    expect(SIGNATURE_META.unknown.label).toBe(t.signatureUnknown);
    expect(signatureLabel(null)).toBe(t.signatureNotChecked);
    expect(t.signatureUnknown).not.toBe(t.signatureNotChecked);
    expect(
      signatureLabel({ kind: "unknown", signer: null, issuer: null, certSha256: null, signedAt: null, ekus: [] }),
    ).toBe(t.signatureUnknown);
  });

  it("counts only in-box and WHQL signatures as signed by Microsoft", () => {
    expect(["inbox", "whql"].every((k) => isMicrosoftSigned(k as "inbox" | "whql"))).toBe(true);
    expect(isMicrosoftSigned("untrusted")).toBe(false);
    expect(isMicrosoftSigned(null)).toBe(false);
  });
});

describe("ekuName", () => {
  it("names the driver-signing EKUs seen on this PC and leaves others to their number", () => {
    expect(ekuName("1.3.6.1.4.1.311.10.3.5")).toBe("Windows Donanım Sürücüsü Doğrulaması");
    expect(ekuName("1.3.6.1.4.1.311.10.3.39")).toBe("EV WHQL imzalama");
    expect(ekuName("1.2.3.4")).toBeNull();
  });
});

describe("driverOrigin", () => {
  it("names the three kinds of drivers that ship with Windows (D31)", () => {
    expect(driverOrigin(null)).toBe(t.originThirdParty);
    expect(driverOrigin("deviceSpecific")).toBe(t.originDeviceSpecific);
    expect(driverOrigin("generic")).toBe(t.originGeneric);
    expect(driverOrigin("basicDisplay")).toBe(t.originBasicDisplay);
    expect(driverOrigin(null)).toBe("Üçüncü taraf paketi");
  });
});
