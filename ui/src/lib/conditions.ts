// Device Manager problem codes and the condition markers a row shows next to its badge
// (ARCHITECTURE.md 8.3). Markers are independent of the status badge.
import type { DevNodeState } from "../bindings/DevNodeState";

const PROBLEM_MEANINGS: Readonly<Record<number, string>> = {
  1: "Not configured",
  10: "Cannot start",
  18: "Reinstall needed",
  22: "Disabled",
  24: "Not present or not working",
  28: "Drivers not installed",
  31: "Not working: Windows cannot load the drivers",
  37: "Driver initialization failed",
  39: "Driver corrupted or missing",
  43: "Stopped after reporting problems",
  52: "Signature cannot be verified",
};

/** Codes 10, 31, 37, 39, 43: a driver is installed but fails to load or start. */
export function isFailingDriver(code: number | null): boolean {
  return code === 10 || code === 31 || code === 37 || code === 39 || code === 43;
}

/** "Code 10: Cannot start", or "Problem code 7" for a code without a known meaning. */
export function describeProblem(code: number): string {
  const meaning = PROBLEM_MEANINGS[code];
  return meaning === undefined ? `Problem code ${code}` : `Code ${code}: ${meaning}`;
}

export type ConditionKind = "failed" | "signature" | "disabled" | "disconnected";

/** Marker labels, shared with the filter and the summary's filter shortcuts. */
export const CONDITION_LABELS: Readonly<Record<ConditionKind, string>> = {
  failed: "Driver failed",
  signature: "Signature problem",
  disabled: "Disabled",
  disconnected: "Disconnected",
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
    // The label already says "Disabled"; the detail says how, without repeating the word.
    out.push({ kind: "disabled", label: CONDITION_LABELS.disabled, detail: "Turned off in Device Manager or by a policy." });
  }
  if (!state.present) {
    out.push({ kind: "disconnected", label: CONDITION_LABELS.disconnected, detail: "Installed, but not connected right now." });
  }
  return out;
}
