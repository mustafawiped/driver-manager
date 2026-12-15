// Device Manager problem codes and the condition markers a row shows next to its badge
// (ARCHITECTURE.md 8.3). Markers are independent of the status badge.
import type { DevNodeState } from "../bindings/DevNodeState";
import { tr } from "../i18n";

const t = tr.status;

const PROBLEM_MEANINGS: Readonly<Record<number, string>> = t.problems;

/** Codes 10, 31, 37, 39, 43: a driver is installed but fails to load or start. */
export function isFailingDriver(code: number | null): boolean {
  return code === 10 || code === 31 || code === 37 || code === 39 || code === 43;
}

/** "Kod 10: Başlatılamıyor", or "Sorun kodu 7" for a code without a known meaning. */
export function describeProblem(code: number): string {
  const meaning = PROBLEM_MEANINGS[code];
  return meaning === undefined ? t.problemCodeBare(code) : t.problemCode(code, meaning);
}

export type ConditionKind = "failed" | "signature" | "disabled" | "disconnected";

/** Marker labels, shared with the filter and the summary's filter shortcuts. */
export const CONDITION_LABELS: Readonly<Record<ConditionKind, string>> = {
  failed: t.conditionFailed,
  signature: t.conditionSignature,
  disabled: t.conditionDisabled,
  disconnected: t.conditionDisconnected,
};

export interface Condition {
  kind: ConditionKind;
  label: string;
  /** Longer text for tooltips and the detail panel. */
  detail: string;
}

/** Markers in display order: failures first, then disabled, then disconnected. */
export function deviceConditions(state: DevNodeState): Condition[] {
  const out: Condition[] = [];
  const code = state.problem;
  if (code !== null && isFailingDriver(code)) {
    out.push({ kind: "failed", label: CONDITION_LABELS.failed, detail: describeProblem(code) });
  }
  if (code === 52) {
    out.push({ kind: "signature", label: CONDITION_LABELS.signature, detail: describeProblem(code) });
  }
  if (code === 22 || state.disabled) {
    // The label already says "Devre dışı"; the detail says how, without repeating the words.
    out.push({ kind: "disabled", label: CONDITION_LABELS.disabled, detail: t.disabledDetail });
  }
  if (!state.present) {
    out.push({ kind: "disconnected", label: CONDITION_LABELS.disconnected, detail: t.disconnectedDetail });
  }
  return out;
}
