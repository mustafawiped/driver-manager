import { CirclePause, ShieldExclamationPoint, TriangleExclamationPoint, Unplug, type LucideIcon } from "lucide-react";
import type { Condition, ConditionKind } from "../lib/conditions";
import type { Tone } from "../lib/status";

const ICONS: Readonly<Record<ConditionKind, LucideIcon>> = {
  failed: TriangleExclamationPoint,
  signature: ShieldExclamationPoint,
  disabled: CirclePause,
  disconnected: Unplug,
};

/** Failures are red; disabled and disconnected are facts, so they stay neutral. */
export function conditionTone(kind: ConditionKind): Tone {
  return kind === "failed" || kind === "signature" ? "problem" : "neutral";
}

export function ConditionIcon({ kind }: { kind: ConditionKind }) {
  const Icon = ICONS[kind];
  return <Icon size={16} />;
}

/** Icon, label and the longer explanation, for the detail header. */
export function ConditionMarker({ condition }: { condition: Condition }) {
  return (
    <span className={`marker tone-${conditionTone(condition.kind)}`}>
      <ConditionIcon kind={condition.kind} />
      {condition.label}
      <span className="marker-detail">{condition.detail}</span>
    </span>
  );
}
