// A running plan, folded from the `JobEvent`s `execute_plan` streams (ARCHITECTURE.md 7.3,
// 17), and what the Progress view says about it. Pure: the App holds it in a reducer.
import type { AppError } from "../bindings/AppError";
import type { ErrorCode } from "../bindings/ErrorCode";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { ItemOutcome } from "../bindings/ItemOutcome";
import type { JobEvent } from "../bindings/JobEvent";
import type { JobId } from "../bindings/JobId";
import type { JobStage } from "../bindings/JobStage";
import type { JobSummary } from "../bindings/JobSummary";
import type { LogLevel } from "../bindings/LogLevel";
import type { PlanItemKind } from "../bindings/PlanItemKind";
import { locale } from "../i18n";
import { tr } from "../i18n";
import type { PlanSpec } from "./plan";
import { VERDICT_META, isOfferVerdict } from "./search";
import { SIGNATURE_META, type Tone } from "./status";

export interface ItemProgress {
  /** The latest stage reported for this item; `null` before its first. */
  stage: JobStage | null;
  doneBytes: number;
  totalBytes: number | null;
  /** Set by `ItemDone`, or from the summary for an item that got none. */
  outcome: ItemOutcome | null;
}

export interface JobLine {
  /** Milliseconds since the job started, as the UI received it. */
  offsetMs: number;
  level: LogLevel;
  message: string;
}

export type JobPhase = "running" | "finished" | "failed";

/** Cancel asked for; sent once the `JobId` is known (it arrives with `Started`). */
export type CancelState = "none" | "requested" | "sent" | "failed";

export interface JobRun {
  /** Increases with every job, so a late answer of an older one is ignored. */
  id: number;
  spec: PlanSpec;
  plan: InstallPlan;
  /** From `Started`, the job's first event. */
  jobId: JobId | null;
  phase: JobPhase;
  /** The latest job-wide stage (`StageEvent.item` is null). */
  stage: JobStage | null;
  /** The latest stage reported, job-wide or for an item: what the job is doing now. */
  current: { item: number | null; stage: JobStage } | null;
  items: ItemProgress[];
  log: JobLine[];
  summary: JobSummary | null;
  /** `execute_plan` rejected: the job did not run to its end. */
  error: AppError | null;
  cancel: CancelState;
  startedAt: number;
  finishedAt: number | null;
}

export type JobAction =
  | { type: "start"; id: number; spec: PlanSpec; plan: InstallPlan; at: number }
  | { type: "event"; id: number; event: JobEvent; at: number }
  | { type: "finished"; id: number; summary: JobSummary; at: number }
  | { type: "failed"; id: number; error: AppError; at: number }
  | { type: "cancelRequested"; id: number }
  | { type: "cancelSent"; id: number; ok: boolean }
  /** The Progress view was closed after the job ended. */
  | { type: "dismiss" };

/** The newest lines the view keeps; older ones are in the Log tab. */
export const JOB_LOG_LIMIT = 500;

function emptyItem(): ItemProgress {
  return { stage: null, doneBytes: 0, totalBytes: null, outcome: null };
}

function withItem(job: JobRun, index: number, change: (item: ItemProgress) => ItemProgress): JobRun {
  if (index < 0 || index >= job.items.length) return job;
  return { ...job, items: job.items.map((item, i) => (i === index ? change(item) : item)) };
}

export function jobReducer(state: JobRun | null, action: JobAction): JobRun | null {
  if (action.type === "start") {
    return {
      id: action.id,
      spec: action.spec,
      plan: action.plan,
      jobId: null,
      phase: "running",
      stage: null,
      current: null,
      items: action.plan.items.map(emptyItem),
      log: [],
      summary: null,
      error: null,
      cancel: "none",
      startedAt: action.at,
      finishedAt: null,
    };
  }
  if (action.type === "dismiss") return state === null || state.phase === "running" ? state : null;
  if (state === null || state.id !== action.id) return state;

  switch (action.type) {
    case "event": {
      if (state.phase !== "running") return state;
      const { event } = action;
      switch (event.kind) {
        case "started":
          return { ...state, jobId: event.data.jobId };
        case "stage": {
          const current = { item: event.data.item, stage: event.data.stage };
          return event.data.item === null
            ? { ...state, stage: event.data.stage, current }
            : { ...withItem(state, event.data.item, (item) => ({ ...item, stage: event.data.stage })), current };
        }
        case "progress":
          return withItem(state, event.data.item, (item) => ({
            ...item,
            doneBytes: event.data.doneBytes,
            totalBytes: event.data.totalBytes,
          }));
        case "log": {
          const line: JobLine = { offsetMs: action.at - state.startedAt, ...event.data };
          return { ...state, log: [...state.log, line].slice(-JOB_LOG_LIMIT) };
        }
        case "itemDone":
          return withItem(state, event.data.item, (item) => ({ ...item, outcome: event.data.outcome }));
      }
      return state;
    }
    case "finished": {
      // The summary is the record: same order as the plan's items.
      const items = state.items.map((item, i) => ({ ...item, outcome: action.summary.outcomes[i] ?? item.outcome }));
      return {
        ...state,
        items,
        jobId: state.jobId ?? action.summary.jobId,
        phase: "finished",
        summary: action.summary,
        finishedAt: action.at,
      };
    }
    case "failed":
      return { ...state, phase: "failed", error: action.error, finishedAt: action.at };
    case "cancelRequested":
      return state.phase === "running" && (state.cancel === "none" || state.cancel === "failed")
        ? { ...state, cancel: "requested" }
        : state;
    case "cancelSent":
      return state.cancel === "requested" ? { ...state, cancel: action.ok ? "sent" : "failed" } : state;
  }
}

// Wording ----------------------------------------------------------------------------------

/** Each stage as a plain phrase (CONTRACTS.md 11, ARCHITECTURE.md 11.2 and 12.1). */
const STAGE_TEXT: Readonly<Record<JobStage, string>> = tr.job.stage;

/** The stage in plain words, for an item of this kind. */
export function stageText(stage: JobStage, kind: PlanItemKind | undefined): string {
  if (stage === "installing" && kind === "remove") return tr.job.stageRemoving;
  if (stage === "installing" && kind === "reinstall") return tr.job.stageReinstalling;
  return STAGE_TEXT[stage];
}

/** A job-wide stage with more to say than its phrase. */
export const STAGE_NOTE: Partial<Record<JobStage, string>> = {
  awaitingElevation: tr.job.stageNoteElevation,
  staging: tr.job.stageNoteStaging,
};

export interface OutcomeMeta {
  label: string;
  tone: Tone;
  /** One sentence under the label; vendor and backend strings are shown as text. */
  detail: string | null;
  /** A verification or policy refusal: shown as final, never with "try again" (15.4). */
  final: boolean;
}

/** Mirrors `ErrorCode::is_security_block`. */
export function isSecurityBlock(code: ErrorCode): boolean {
  return (
    code === "hostNotAllowed" ||
    code === "insecureUrl" ||
    code === "hashMismatch" ||
    code === "signatureInvalid" ||
    code === "signatureUntrusted" ||
    code === "catalogMismatch" ||
    code === "packageInvalid" ||
    code === "rankNotBetter" ||
    code === "managedByPolicy"
  );
}

function updatedText(count: number, also: number): string | null {
  if (count === 0 && also === 0) return null;
  const main = count === 0 ? "" : tr.job.usesNewDriver(count);
  const extra = also === 0 ? "" : `${main === "" ? "" : " "}${tr.job.alsoMoved(also)}`;
  return main + extra;
}

/** What happened to one item. */
export function outcomeMeta(outcome: ItemOutcome, kind: PlanItemKind): OutcomeMeta {
  switch (outcome.result) {
    case "installed": {
      const report = outcome.detail;
      if (kind === "deleteBackup") return { label: tr.job.outcomeBackupDeleted, tone: "ok", detail: null, final: false };
      if (kind === "remove") {
        const others = report.alsoUpdated.length;
        return { label: tr.job.outcomeRemoved, tone: "ok", detail: others === 0 ? null : tr.job.otherChanged(others), final: false };
      }
      if (kind === "reinstall") return { label: tr.job.outcomeReinstalled, tone: "ok", detail: null, final: false };
      return {
        label: tr.job.outcomeInstalled,
        tone: "ok",
        detail: updatedText(report.devicesUpdated.length, report.alsoUpdated.length),
        final: false,
      };
    }
    case "rolledBack":
      return {
        label: tr.job.outcomeRolledBack,
        tone: "ok",
        detail: outcome.detail.alsoUpdated.length === 0 ? null : tr.job.otherChanged(outcome.detail.alsoUpdated.length),
        final: false,
      };
    case "wouldInstall": {
      const report = outcome.detail;
      const signature = SIGNATURE_META[report.signature.kind].label;
      if (isOfferVerdict(report.verdict)) {
        const also = report.alsoAffected.length === 0 ? "" : ` ${tr.job.wouldAlsoUpdate(report.alsoAffected.length)}`;
        return {
          label: tr.job.outcomeCheckPassed,
          tone: "update",
          detail: `${tr.job.checkDetail(VERDICT_META[report.verdict].label, signature)}${also}`,
          final: false,
        };
      }
      return {
        label: tr.job.outcomeCheckedNoUpdate,
        tone: "neutral",
        detail: tr.job.checkDetail(VERDICT_META[report.verdict].label, signature),
        final: false,
      };
    }
    case "blocked":
      return { label: tr.job.outcomeBlocked, tone: "problem", detail: outcome.detail.message, final: true };
    case "failed":
      return {
        label: tr.job.outcomeFailed,
        tone: "problem",
        detail: outcome.detail.message,
        final: isSecurityBlock(outcome.detail.code),
      };
    case "skipped":
      return { label: tr.job.outcomeSkipped, tone: "neutral", detail: outcome.detail, final: false };
    case "cancelled":
      return { label: tr.job.outcomeCancelled, tone: "neutral", detail: tr.job.cancelledDetail, final: false };
  }
}

/** The view's title while the job runs and after it. */
export function jobTitle(job: JobRun): string {
  const n = job.plan.items.length;
  const kind = job.plan.items[0]?.kind ?? "install";
  const running = job.phase === "running";
  if (job.plan.dryRun) return running ? tr.job.titleChecking(n) : tr.job.titleCheckEnded;
  switch (kind) {
    case "install":
      return running ? tr.job.titleInstalling(n) : tr.job.titleInstallEnded;
    case "rollback":
      return running ? tr.job.titleRollingBack : tr.job.titleRollbackEnded;
    case "deleteBackup":
      return running ? tr.job.titleDeletingBackup : tr.job.titleDeleteEnded;
    case "remove":
      return running ? tr.job.titleRemoving : tr.job.titleRemoveEnded;
    case "reinstall":
      return running ? tr.job.titleReinstalling : tr.job.titleReinstallEnded;
  }
}

/** The outcome of each item, counted: "2 kuruldu, 1 engellendi." */
export function outcomeCounts(job: JobRun): string {
  const counts = new Map<string, number>();
  for (const [i, item] of job.items.entries()) {
    if (item.outcome === null) continue;
    const kind = job.plan.items[i]?.kind ?? "install";
    const label = outcomeMeta(item.outcome, kind).label.toLocaleLowerCase(locale());
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const unfinished = job.items.filter((i) => i.outcome === null).length;
  const parts = [...counts.entries()].map(([label, count]) => tr.job.counted(count, label));
  if (unfinished > 0 && job.phase !== "running") parts.push(tr.job.notDoneCount(unfinished));
  return parts.length === 0 ? "" : `${parts.join(", ")}.`;
}

/**
 * The job's ending in one or two sentences: the failure that stopped it, or the counts, the
 * restart and the restore point (D40: no more than the summary says).
 */
export function jobEnding(job: JobRun): string {
  if (job.phase === "running") return "";
  if (job.phase === "failed") {
    const why = job.error === null ? tr.job.stopped : failureText(job.error);
    const counts = outcomeCounts(job);
    return counts === "" ? why : `${why} ${counts}`;
  }
  const summary = job.summary;
  const parts = [outcomeCounts(job)];
  if (summary !== null && !summary.dryRun) {
    if (summary.restorePointSequence !== null) {
      parts.push(
        summary.restorePointReused
          ? tr.job.restoreReused(summary.restorePointSequence)
          : tr.job.restoreCreated(summary.restorePointSequence),
      );
    }
  }
  if (summary?.dryRun) parts.push(tr.job.nothingChanged);
  return parts.filter((p) => p !== "").join(" ");
}

/**
 * Job-wide failures in plain words (ARCHITECTURE.md 15.6). The backend's own sentence is used
 * where the code alone says too little.
 */
export function failureText(error: AppError): string {
  switch (error.code) {
    case "elevationDenied":
      return tr.job.failElevationDenied;
    case "cancelled":
      return tr.job.failCancelled;
    case "planChanged":
      return tr.job.failPlanChanged;
    case "busy":
      return tr.job.failBusy;
    case "restorePointDisabled":
      return tr.job.failRestoreDisabled;
    case "restorePointFailed":
      return tr.job.failRestoreFailed;
    default:
      return error.message;
  }
}

/** "12,4 MB / 48,0 MB", "12,4 MB". */
export function bytesText(done: number, total: number | null): string {
  return total === null ? formatBytes(done) : tr.job.bytesOf(formatBytes(done), formatBytes(total));
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return tr.job.bytes(bytes);
  if (bytes < 1024 * 1024) return tr.job.kilobytes(Math.max(1, Math.round(bytes / 1024)));
  if (bytes < 1024 * 1024 * 1024) return tr.job.megabytes(bytes / (1024 * 1024));
  return tr.job.gigabytes(bytes / (1024 * 1024 * 1024));
}

/** 0 to 1 while the size is known; `null` when it is not. */
export function downloadFraction(item: ItemProgress): number | null {
  if (item.totalBytes === null || item.totalBytes <= 0) return null;
  return Math.min(1, Math.max(0, item.doneBytes / item.totalBytes));
}

/** Cancel is offered while the job runs and has not been asked to stop. */
export function canCancel(job: JobRun): boolean {
  return job.phase === "running" && (job.cancel === "none" || job.cancel === "failed");
}

/** The job changed drivers on this PC: the inventory is out of date and should be scanned again. */
export function changedDrivers(job: JobRun): boolean {
  if (job.plan.dryRun) return false;
  return job.items.some(
    (item, i) =>
      job.plan.items[i]?.kind !== "deleteBackup" &&
      (item.outcome?.result === "installed" || item.outcome?.result === "rolledBack"),
  );
}

/** Restart needed: the summary says so, or an item's report does. */
export function restartRequired(job: JobRun): boolean {
  if (job.summary?.rebootRequired) return true;
  return job.items.some(
    (item) =>
      (item.outcome?.result === "installed" || item.outcome?.result === "rolledBack") && item.outcome.detail.rebootRequired,
  );
}

/** What the live region says when an item ends. */
export function itemAnnouncement(job: JobRun, index: number): string | null {
  const item = job.items[index];
  const planItem = job.plan.items[index];
  if (item?.outcome == null || planItem === undefined) return null;
  return `${planItem.title}: ${outcomeMeta(item.outcome, planItem.kind).label}.`;
}
