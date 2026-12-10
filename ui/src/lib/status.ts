// Text and tone for status badges and signature kinds. Icons are chosen in the components;
// every signal is text plus icon, never colour alone.
import type { DeviceStatus } from "../bindings/DeviceStatus";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import type { SignatureKind } from "../bindings/SignatureKind";

export type Tone = "ok" | "update" | "missing" | "problem" | "neutral";

export interface StatusMeta {
  label: string;
  tone: Tone;
  /** Tooltip and accessible description, when the label needs one. */
  description: string | null;
}

export const STATUS_META: Readonly<Record<DeviceStatus, StatusMeta>> = {
  noDriverNeeded: {
    label: "No driver needed",
    tone: "neutral",
    description: "Nothing to install. Windows runs it with its own driver or without one.",
  },
  updateAvailable: { label: "Update available", tone: "update", description: null },
  missingDriver: { label: "Missing driver", tone: "missing", description: "No working driver is installed." },
  upToDate: { label: "Up to date", tone: "ok", description: null },
  unknown: { label: "Unknown", tone: "neutral", description: "No update search has run yet." },
};

/** Where the installed driver package came from (`InstalledDriver.inbox`). */
export function driverOrigin(inbox: boolean): string {
  return inbox ? "Ships with Windows" : "Third-party package";
}

export const SIGNATURE_META: Readonly<Record<SignatureKind, { label: string; tone: Tone }>> = {
  inbox: { label: "Ships with Windows", tone: "ok" },
  whql: { label: "WHQL, signed by Microsoft", tone: "ok" },
  attestation: { label: "Attestation-signed by Microsoft", tone: "neutral" },
  trustedPublisher: { label: "Trusted publisher", tone: "neutral" },
  untrusted: { label: "Signed by its publisher, not by Microsoft", tone: "missing" },
  unsigned: { label: "Unsigned", tone: "problem" },
  // The check ran and gave no verdict (for example, the catalog could not be read).
  unknown: { label: "Could not be verified", tone: "neutral" },
};

/** Shown when the scan did not check the signature at all (`signature === null`). */
export const SIGNATURE_NOT_CHECKED = "Not checked";

/** The signature's label as the detail panel shows it. */
export function signatureLabel(signature: SignatureInfo | null): string {
  return signature === null ? SIGNATURE_NOT_CHECKED : SIGNATURE_META[signature.kind].label;
}

/** Microsoft signed the package itself (in-box or WHQL), not just a signer Windows trusts. */
export function isMicrosoftSigned(kind: SignatureKind | null): boolean {
  return kind === "inbox" || kind === "whql";
}

/** Enhanced key usage OIDs seen on driver signatures. Unknown OIDs show only the number. */
const EKU_NAMES: Readonly<Record<string, string>> = {
  "1.3.6.1.5.5.7.3.3": "Code signing",
  "1.3.6.1.4.1.311.10.3.5": "Windows Hardware Driver Verification",
  "1.3.6.1.4.1.311.10.3.5.1": "Windows Hardware Driver Attested Verification",
  "1.3.6.1.4.1.311.10.3.6": "Windows System Component Verification",
  // szOID_EV_WHQL_CRYPTO in wincrypt.h. Microsoft's documentation gives it no display name
  // (not found on learn.microsoft.com), so this label is descriptive, built from the
  // constant's name; replace it with the name an English Windows shows once confirmed.
  "1.3.6.1.4.1.311.10.3.39": "EV WHQL signing",
};

export function ekuName(oid: string): string | null {
  return EKU_NAMES[oid] ?? null;
}
