// Install plans and what the user confirms (ARCHITECTURE.md 7.3, 12, 19): which plan to ask
// for, the dry-run choice, every risk the plan carries, the restore-point consent, and the
// `Confirmation` built from the boxes the user ticked. Pure functions.
import type { CandidateId } from "../bindings/CandidateId";
import type { Confirmation } from "../bindings/Confirmation";
import type { DeviceId } from "../bindings/DeviceId";
import type { DriverSnapshot } from "../bindings/DriverSnapshot";
import type { HistoryId } from "../bindings/HistoryId";
import type { InstallMethod } from "../bindings/InstallMethod";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { PlanItem } from "../bindings/PlanItem";
import type { PlanItemKind } from "../bindings/PlanItemKind";
import type { RestorePointPlan } from "../bindings/RestorePointPlan";
import type { RiskFlag } from "../bindings/RiskFlag";
import { tr } from "../i18n";
import { formatDriverDate } from "./format";
import { OLDER_WINDOWS_TEXT, POSSIBLY_WITHDRAWN_TEXT, RISK_LABELS, formatDateTime } from "./search";

// What to plan -----------------------------------------------------------------------------

/**
 * The request behind a confirmation: install (or, with `check`, the dry run of the device
 * detail's Check button), roll back a history entry, delete its backup, or remove or
 * reinstall the driver a device uses.
 */
export type PlanSpec =
  | { kind: "install"; candidates: CandidateId[]; check: boolean }
  | { kind: "rollback"; historyId: HistoryId }
  | { kind: "deleteBackup"; historyId: HistoryId }
  | { kind: "remove"; device: DeviceId }
  | { kind: "reinstall"; device: DeviceId };

export interface DryRunChoice {
  /** The switch's position when the dialog opens. */
  initial: boolean;
  /** Shown, but the user cannot turn it off: a Check is a dry run by definition. */
  locked: boolean;
  /** `plan_delete_backup` takes no dry-run flag, so the dialog shows no switch. */
  shown: boolean;
}

/**
 * The dry-run switch (ARCHITECTURE.md 19). It starts from `Settings.default_dry_run`. A Check
 * plans a candidate that only a dry run accepts (`isCheckable`), so its switch stays on.
 */
export function dryRunChoice(spec: PlanSpec, defaultDryRun: boolean): DryRunChoice {
  switch (spec.kind) {
    case "install":
      return spec.check
        ? { initial: true, locked: true, shown: true }
        : { initial: defaultDryRun, locked: false, shown: true };
    case "rollback":
    case "remove":
    case "reinstall":
      return { initial: defaultDryRun, locked: false, shown: true };
    case "deleteBackup":
      return { initial: false, locked: true, shown: false };
  }
}

// Risks ------------------------------------------------------------------------------------

/** Every risk flag in the plan, once each, in the order the items first carry them. */
export function planRisks(plan: InstallPlan): RiskFlag[] {
  const seen: RiskFlag[] = [];
  for (const item of plan.items) for (const risk of item.risks) if (!seen.includes(risk)) seen.push(risk);
  return seen;
}

/** The checkbox's label: the candidate list's short label; the trust tier's words for `fragileSource`. */
export function riskLabel(risk: RiskFlag): string {
  return RISK_LABELS[risk] ?? tr.plan.riskFallback;
}

/** One sentence per risk, under its checkbox in the confirmation. */
export const RISK_TEXT: Readonly<Record<RiskFlag, string>> = {
  ...tr.plan.riskText,
  builtForOlderWindows: OLDER_WINDOWS_TEXT,
  possiblyWithdrawn: POSSIBLY_WITHDRAWN_TEXT,
};

// Restore point ----------------------------------------------------------------------------

/**
 * The plan runs only if the user accepts continuing without a new restore point
 * (`Confirmation.proceed_without_restore_point`, CONTRACTS.md 10): System Protection is off,
 * or Windows may reuse a recent point. Never for a dry run, which changes nothing.
 */
export function restoreConsentRequired(plan: InstallPlan): boolean {
  if (plan.dryRun) return false;
  return plan.restorePoint.state === "disabled" || plan.restorePoint.state === "mayBeSkipped";
}

/** The consent is offered: required, or optional when the app cannot tell (`Unknown`). */
export function restoreConsentOffered(plan: InstallPlan): boolean {
  return !plan.dryRun && (restoreConsentRequired(plan) || plan.restorePoint.state === "unknown");
}

export interface RestoreText {
  title: string;
  text: string;
  /** The consent checkbox's label, when one is offered. */
  consent: string | null;
}

export function restorePointText(plan: InstallPlan): RestoreText {
  const point: RestorePointPlan = plan.restorePoint;
  const t = tr.plan;
  if (plan.dryRun) return { title: t.restoreDryTitle, text: t.restoreDryText, consent: null };
  switch (point.state) {
    case "willCreate":
      return { title: t.restoreCreateTitle, text: t.restoreCreateText, consent: null };
    case "disabled":
      return { title: t.restoreDisabledTitle, text: t.restoreDisabledText, consent: t.restoreDisabledConsent };
    case "mayBeSkipped":
      return {
        title: t.restoreReuseTitle,
        text: t.restoreReuseText(formatDateTime(point.since)),
        consent: t.restoreReuseConsent,
      };
    case "unknown":
      return { title: t.restoreUnknownTitle, text: t.restoreUnknownText, consent: t.restoreUnknownConsent };
    case "notNeeded":
      return { title: t.restoreNotNeededTitle, text: t.restoreNotNeededText, consent: null };
  }
}

// Confirmation -----------------------------------------------------------------------------

export interface ConfirmState {
  acknowledged: ReadonlySet<RiskFlag>;
  proceedWithoutRestorePoint: boolean;
}

/**
 * The risks the user must tick before the plan can run. A dry run changes nothing, so its
 * risks are shown as what an install would involve and need no tick.
 */
export function risksToAcknowledge(plan: InstallPlan): RiskFlag[] {
  return plan.dryRun ? [] : planRisks(plan);
}

/** What still stops the plan from running: unticked risks, and the restore-point consent. */
export function missingConsent(plan: InstallPlan, state: ConfirmState): { risks: RiskFlag[]; restorePoint: boolean } {
  return {
    risks: risksToAcknowledge(plan).filter((r) => !state.acknowledged.has(r)),
    restorePoint: restoreConsentRequired(plan) && !state.proceedWithoutRestorePoint,
  };
}

export function canConfirm(plan: InstallPlan, state: ConfirmState): boolean {
  if (plan.items.length === 0) return false;
  const missing = missingConsent(plan, state);
  return missing.risks.length === 0 && !missing.restorePoint;
}

/** Why the button is unavailable, for its tooltip and the line under it; `null` when it is. */
export function confirmBlocker(plan: InstallPlan, state: ConfirmState): string | null {
  if (plan.items.length === 0) return tr.plan.blockerEmpty;
  const missing = missingConsent(plan, state);
  if (missing.risks.length > 0 && missing.restorePoint) return tr.plan.blockerRisksAndRestore;
  if (missing.risks.length > 0) {
    return missing.risks.length === 1 ? tr.plan.blockerRisk : tr.plan.blockerRisks;
  }
  if (missing.restorePoint) return tr.plan.blockerRestore;
  return null;
}

/**
 * The `Confirmation` for `execute_plan`. It echoes the plan's ID and fingerprint, so the
 * backend refuses it if the plan changed. A dry run acknowledges the plan's risks as shown:
 * nothing changes, and installing later takes a new plan and new ticks.
 */
export function buildConfirmation(plan: InstallPlan, state: ConfirmState): Confirmation {
  const acknowledgedRisks = plan.dryRun ? planRisks(plan) : planRisks(plan).filter((r) => state.acknowledged.has(r));
  return {
    planId: plan.id,
    fingerprint: plan.fingerprint,
    acknowledgedRisks,
    proceedWithoutRestorePoint: restoreConsentOffered(plan) && state.proceedWithoutRestorePoint,
  };
}

// Wording ----------------------------------------------------------------------------------

export const ITEM_KIND_LABELS: Readonly<Record<PlanItemKind, string>> = {
  install: tr.plan.kindInstall,
  rollback: tr.plan.kindRollback,
  deleteBackup: tr.plan.kindDeleteBackup,
  remove: tr.plan.kindRemove,
  reinstall: tr.plan.kindReinstall,
};

function onlyKind(plan: InstallPlan): PlanItemKind | null {
  const first = plan.items[0]?.kind ?? null;
  return first !== null && plan.items.every((i) => i.kind === first) ? first : null;
}

/** The dialog's title. */
export function planTitle(plan: InstallPlan): string {
  const n = plan.items.length;
  const kind = onlyKind(plan);
  if (plan.dryRun) {
    if (kind === "rollback") return tr.plan.titleCheckRollback;
    if (kind === "remove") return tr.plan.titleCheckRemove;
    if (kind === "reinstall") return tr.plan.titleCheckReinstall;
    return tr.plan.titleCheck(n);
  }
  switch (kind) {
    case "install":
      return tr.plan.titleInstall(n);
    case "rollback":
      return tr.plan.titleRollback(n);
    case "deleteBackup":
      return n === 1 ? tr.plan.titleDeleteBackup : tr.plan.titleDeleteBackups(n);
    case "remove":
      return tr.plan.titleRemove;
    case "reinstall":
      return tr.plan.titleReinstall;
    case null:
      return tr.plan.titleMixed(n);
  }
}

/** The dialog's primary button. */
export function confirmLabel(plan: InstallPlan): string {
  if (plan.dryRun) return tr.plan.confirmCheck;
  switch (onlyKind(plan)) {
    case "install":
      return tr.plan.confirmInstall;
    case "rollback":
      return tr.plan.confirmRollback;
    case "deleteBackup":
      return plan.items.length === 1 ? tr.plan.confirmDeleteBackup : tr.plan.confirmDeleteBackups;
    case "remove":
      return tr.plan.confirmRemove;
    case "reinstall":
      return tr.plan.confirmReinstall;
    case null:
      return tr.plan.confirmContinue;
  }
}

/** The sentence under the title: what happens, and what the user still confirms after this. */
export function planLead(plan: InstallPlan): string {
  if (plan.dryRun) return onlyKind(plan) === "install" ? tr.plan.leadDryRun : tr.plan.leadDryRunShow;
  const lead = tr.plan.leadNothingYet;
  if (!plan.needsElevation) return `${lead} ${tr.plan.leadReview}`;
  return `${lead} ${tr.plan.leadElevation}`;
}

/** "Intel, 2.1.4.3, 1 Haziran 2024": the parts that are known, in that order. */
export function snapshotLine(snapshot: DriverSnapshot | null): string | null {
  if (snapshot === null) return null;
  const parts = [snapshot.provider, snapshot.version, snapshot.date === null ? null : formatDriverDate(snapshot.date)];
  const known = parts.filter((p): p is string => p !== null && p.trim() !== "");
  if (known.length === 0) return snapshot.infName;
  return known.join(", ");
}

/** How the item installs, when that is worth saying (`InstallMethod`). */
export const INSTALL_METHOD_TEXT: Readonly<Record<InstallMethod, string | null>> = {
  infPackage: null,
  extractedInf: tr.plan.methodExtracted,
  vendorInstaller: tr.plan.methodVendorInstaller,
  windowsUpdateOnly: null,
  localPackage: tr.plan.methodLocal,
};

/** What to know before a removal or a reinstall; `null` for the other kinds. */
export function itemNote(item: PlanItem): string | null {
  if (item.kind === "remove") return tr.plan.removeNote;
  if (item.kind === "reinstall") return tr.plan.reinstallNote;
  return null;
}

/** The labels of the two device lists of an item. */
export function deviceListTitles(item: PlanItem): { devices: string; alsoAffected: string } {
  switch (item.kind) {
    case "install":
      return { devices: tr.plan.devicesFor, alsoAffected: tr.plan.alsoChanges };
    case "rollback":
    case "remove":
    case "reinstall":
      return { devices: tr.plan.devicesDevice, alsoAffected: tr.plan.alsoChangesSamePackage };
    case "deleteBackup":
      return { devices: tr.plan.devicesBackupOf, alsoAffected: tr.plan.alsoChanges };
  }
}

/** Every device the plan changes, selected or not, once each. */
export function planDevices(plan: InstallPlan): DeviceId[] {
  const ids: DeviceId[] = [];
  for (const item of plan.items) for (const id of [...item.devices, ...item.alsoAffected]) if (!ids.includes(id)) ids.push(id);
  return ids;
}

/** The plan's items carry a risk that says a restart is likely. */
export function restartLikely(plan: InstallPlan): boolean {
  return !plan.dryRun && plan.items.some((i) => i.risks.includes("rebootLikely"));
}
