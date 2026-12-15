// Text and tone for status badges and signature kinds. Icons are chosen in the components;
// every signal is text plus icon, never colour alone.
import type { DeviceStatus } from "../bindings/DeviceStatus";
import type { InboxKind } from "../bindings/InboxKind";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import type { SignatureKind } from "../bindings/SignatureKind";
import { tr } from "../i18n";

const t = tr.status;

export type Tone = "ok" | "update" | "missing" | "problem" | "neutral";

export interface StatusMeta {
  label: string;
  tone: Tone;
  /** Tooltip and accessible description, when the label needs one. */
  description: string | null;
}

export const STATUS_META: Readonly<Record<DeviceStatus, StatusMeta>> = {
  noDriverNeeded: {
    label: t.noDriverNeeded,
    tone: "neutral",
    description: t.noDriverNeededDescription,
  },
  updateAvailable: { label: t.updateAvailable, tone: "update", description: null },
  missingDriver: { label: t.missingDriver, tone: "missing", description: t.missingDriverDescription },
  upToDate: { label: t.upToDate, tone: "ok", description: null },
  // True before and after a search; the check state and the note say why (10.6).
  unknown: { label: t.unknown, tone: "neutral", description: t.unknownDescription },
};

/**
 * The badge's words in the detail panel. "Up to date" on a device-specific in-box driver says
 * where the driver comes from (D31); a generic class driver is never called that.
 */
export function statusLabel(status: DeviceStatus, inbox: InboxKind | null): string {
  if (status === "upToDate" && inbox === "deviceSpecific") return t.upToDateInbox;
  return STATUS_META[status].label;
}

/**
 * Where the installed driver package came from (`InstalledDriver.inbox`): a third-party
 * package, or one of the three kinds of drivers that ship with Windows (D31).
 */
export function driverOrigin(inbox: InboxKind | null): string {
  switch (inbox) {
    case null:
      return t.originThirdParty;
    case "deviceSpecific":
      return t.originDeviceSpecific;
    case "generic":
      return t.originGeneric;
    case "basicDisplay":
      return t.originBasicDisplay;
  }
}

export const SIGNATURE_META: Readonly<Record<SignatureKind, { label: string; tone: Tone }>> = {
  inbox: { label: t.signatureInbox, tone: "ok" },
  whql: { label: t.signatureWhql, tone: "ok" },
  attestation: { label: t.signatureAttestation, tone: "neutral" },
  trustedPublisher: { label: t.signatureTrustedPublisher, tone: "neutral" },
  untrusted: { label: t.signatureUntrusted, tone: "missing" },
  unsigned: { label: t.signatureUnsigned, tone: "problem" },
  // The check ran and gave no verdict (for example, the catalog could not be read).
  unknown: { label: t.signatureUnknown, tone: "neutral" },
};

/** Shown when the scan did not check the signature at all (`signature === null`). */
export const SIGNATURE_NOT_CHECKED: string = t.signatureNotChecked;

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
  "1.3.6.1.5.5.7.3.3": t.ekuCodeSigning,
  "1.3.6.1.4.1.311.10.3.5": t.ekuDriverVerification,
  "1.3.6.1.4.1.311.10.3.5.1": t.ekuDriverAttestedVerification,
  "1.3.6.1.4.1.311.10.3.6": t.ekuSystemComponent,
  // szOID_EV_WHQL_CRYPTO in wincrypt.h. Microsoft's documentation gives it no display name
  // (not found on learn.microsoft.com), so this label is descriptive, built from the
  // constant's name; replace it with the name Windows shows once confirmed.
  "1.3.6.1.4.1.311.10.3.39": t.ekuEvWhql,
};

export function ekuName(oid: string): string | null {
  return EKU_NAMES[oid] ?? null;
}
