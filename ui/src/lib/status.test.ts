import { describe, expect, it } from "vitest";
import { SIGNATURE_META, ekuName, isMicrosoftSigned, signatureLabel } from "./status";

describe("signatureLabel", () => {
  it("tells a check that gave no verdict from a check that did not run", () => {
    expect(SIGNATURE_META.unknown.label).toBe("Could not be verified");
    expect(signatureLabel(null)).toBe("Not checked");
    expect(
      signatureLabel({ kind: "unknown", signer: null, issuer: null, certSha256: null, signedAt: null, ekus: [] }),
    ).toBe("Could not be verified");
  });

  it("counts only in-box and WHQL signatures as signed by Microsoft", () => {
    expect(["inbox", "whql"].every((k) => isMicrosoftSigned(k as "inbox" | "whql"))).toBe(true);
    expect(isMicrosoftSigned("untrusted")).toBe(false);
    expect(isMicrosoftSigned(null)).toBe(false);
  });
});

describe("ekuName", () => {
  it("names the driver-signing EKUs seen on this PC and leaves others to their number", () => {
    expect(ekuName("1.3.6.1.4.1.311.10.3.5")).toBe("Windows Hardware Driver Verification");
    expect(ekuName("1.3.6.1.4.1.311.10.3.39")).toBe("EV WHQL signing");
    expect(ekuName("1.2.3.4")).toBeNull();
  });
});
