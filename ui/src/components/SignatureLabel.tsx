import { Shield, ShieldCheck, ShieldExclamationPoint, ShieldQuestionMark, ShieldX, type LucideIcon } from "lucide-react";
import type { SignatureKind } from "../bindings/SignatureKind";
import { SIGNATURE_META, SIGNATURE_NOT_CHECKED } from "../lib/status";

const ICONS: Readonly<Record<SignatureKind, LucideIcon>> = {
  inbox: ShieldCheck,
  whql: ShieldCheck,
  attestation: Shield,
  trustedPublisher: Shield,
  untrusted: ShieldExclamationPoint,
  unsigned: ShieldX,
  unknown: ShieldQuestionMark,
};

/**
 * The signature kind in words, with a shield whose shape and colour repeat the verdict.
 * `null`: the scan did not check the signature.
 */
export function SignatureLabel({ kind }: { kind: SignatureKind | null }) {
  const meta = kind === null ? { label: SIGNATURE_NOT_CHECKED, tone: "neutral" } : SIGNATURE_META[kind];
  const Icon = kind === null ? ShieldQuestionMark : ICONS[kind];
  return (
    <span className={`signature tone-${meta.tone}`}>
      <Icon size={16} />
      {meta.label}
    </span>
  );
}
