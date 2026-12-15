// State of the update search the user started, folded from the streamed `SearchEvent`s
// (D37), and what the app says about it. Pure: the App holds it in a reducer.
import type { AppError } from "../bindings/AppError";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceUpdate } from "../bindings/DeviceUpdate";
import type { SearchEvent } from "../bindings/SearchEvent";
import type { SearchProgress } from "../bindings/SearchProgress";
import type { SearchSummary } from "../bindings/SearchSummary";
import type { SourceId } from "../bindings/SourceId";
import type { SourceReport } from "../bindings/SourceReport";
import { tr } from "../i18n";
import type { SearchScope } from "./search";
import { formatDuration } from "./search";
import { joinNames } from "./sources";

export interface SourceProgress {
  id: SourceId;
  /** Set by `SourceFinished`. */
  report: SourceReport | null;
}

export type RunPhase = "running" | "finished" | "failed";

export interface SearchRun {
  /** Increases with every search, so a late answer of an older one is ignored. */
  id: number;
  phase: RunPhase;
  scope: SearchScope;
  startedAt: number;
  finishedAt: number | null;
  /** Sources in the order they started. */
  sources: SourceProgress[];
  /** Devices this run has a result for that is more than "not checked yet". */
  reached: ReadonlySet<DeviceId>;
  error: AppError | null;
  /** The latest `Progress` event; `null` before the first. */
  progress: SearchProgress | null;
  /** "Stop" was pressed: the sources are stopping and the summary is on its way. */
  stopping: boolean;
}

export interface SearchState {
  run: SearchRun | null;
  /** The latest result per device, from every search since the scan. */
  updates: ReadonlyMap<DeviceId, DeviceUpdate>;
  /** The strip under the header was closed after the run ended. */
  dismissed: boolean;
}

export const INITIAL_SEARCH: SearchState = { run: null, updates: new Map(), dismissed: false };

export type SearchAction =
  | { type: "start"; id: number; scope: SearchScope; at: number }
  | { type: "event"; id: number; event: SearchEvent }
  | { type: "finished"; id: number; summary: SearchSummary; at: number }
  | { type: "failed"; id: number; error: AppError; at: number }
  | { type: "dismiss" }
  /** "Stop" was pressed for search `id`. */
  | { type: "stopping"; id: number }
  /** A new scan: device results belong to the old inventory. */
  | { type: "reset" }
  /**
   * Fresher device states read with `get_device_detail` after a job: a dry run updates the
   * stored candidates and recomputes the device's status (CONTRACTS.md 18). They replace the
   * streamed results, which would otherwise show the state from before the job.
   */
  | { type: "refresh"; updates: readonly DeviceUpdate[] };

function withUpdate(state: SearchState, run: SearchRun, update: DeviceUpdate): SearchState {
  const updates = new Map(state.updates);
  updates.set(update.deviceId, update);
  let reached = run.reached;
  if (update.check !== "notCheckedYet" && !reached.has(update.deviceId)) {
    reached = new Set(reached).add(update.deviceId);
  }
  return { ...state, updates, run: { ...run, reached } };
}

export function searchReducer(state: SearchState, action: SearchAction): SearchState {
  switch (action.type) {
    case "start":
      return {
        ...state,
        dismissed: false,
        run: {
          id: action.id,
          phase: "running",
          scope: action.scope,
          startedAt: action.at,
          finishedAt: null,
          sources: [],
          reached: new Set(),
          error: null,
          progress: null,
          stopping: false,
        },
      };
    case "event": {
      const run = state.run;
      if (run === null || run.id !== action.id || run.phase !== "running") return state;
      const { event } = action;
      switch (event.kind) {
        case "sourceStarted":
          if (run.sources.some((s) => s.id === event.data)) return state;
          return { ...state, run: { ...run, sources: [...run.sources, { id: event.data, report: null }] } };
        case "sourceFinished":
          return { ...state, run: { ...run, sources: finishSource(run.sources, event.data) } };
        case "deviceUpdated":
          return withUpdate(state, run, event.data);
        case "progress":
          return { ...state, run: { ...run, progress: event.data } };
      }
      return state;
    }
    case "finished": {
      const run = state.run;
      if (run === null || run.id !== action.id) return state;
      let next: SearchState = state;
      let current = run;
      for (const update of action.summary.devices) {
        next = withUpdate(next, current, update);
        current = next.run ?? current;
      }
      let sources = current.sources;
      for (const report of action.summary.sources) sources = finishSource(sources, report);
      return { ...next, run: { ...current, sources, phase: "finished", finishedAt: action.at } };
    }
    case "failed": {
      const run = state.run;
      if (run === null || run.id !== action.id) return state;
      return { ...state, run: { ...run, phase: "failed", error: action.error, finishedAt: action.at } };
    }
    case "stopping": {
      const run = state.run;
      if (run === null || run.id !== action.id || run.phase !== "running") return state;
      return { ...state, run: { ...run, stopping: true } };
    }
    case "dismiss":
      return state.run === null || state.run.phase === "running" ? state : { ...state, dismissed: true };
    case "reset":
      return INITIAL_SEARCH;
    case "refresh": {
      if (action.updates.length === 0) return state;
      const updates = new Map(state.updates);
      for (const update of action.updates) updates.set(update.deviceId, update);
      return { ...state, updates };
    }
  }
}

function finishSource(sources: SourceProgress[], report: SourceReport): SourceProgress[] {
  if (!sources.some((s) => s.id === report.source)) return [...sources, { id: report.source, report }];
  return sources.map((s) => (s.id === report.source ? { ...s, report } : s));
}

// Wording ---------------------------------------------------------------------------------

export type SourceState = "running" | "done" | "incomplete" | "stopped" | "skipped" | "failed";

/**
 * The Catalog in a Quick check ran out of time with nothing else short: the devices it did
 * not reach are checked one by one when opened (`catalogPending`), so this is no warning.
 */
function quickCatalogLeftover(r: SourceReport, scope: SearchScope | undefined): boolean {
  return (
    scope?.kind === "all" &&
    scope.depth === "quick" &&
    r.source === "microsoft-update-catalog" &&
    r.stopped === "outOfTime" &&
    r.devicesPartial + r.devicesFailed === 0 &&
    r.devicesNotReached > 0
  );
}

/**
 * One source's end state, from its report. "Incomplete" when it finished but some devices
 * are partial, failed or were not reached: the strip never calls that "done" (D40). The
 * one exception is the Catalog's leftover in a Quick check (`quickCatalogLeftover`).
 */
export function sourceState(progress: SourceProgress, runPhase: RunPhase, scope?: SearchScope): SourceState {
  const r = progress.report;
  if (r === null) return runPhase === "running" ? "running" : "stopped";
  if (r.outcome.state === "failed") return "failed";
  if (r.outcome.state === "skipped") return "skipped";
  if (quickCatalogLeftover(r, scope)) return "done";
  if (r.stopped !== null) return "stopped";
  if (r.devicesPartial + r.devicesFailed + r.devicesNotReached > 0) return "incomplete";
  return "done";
}

/** The source's line in the strip and the overview: one short, plain phrase. */
export function sourceStateText(progress: SourceProgress, runPhase: RunPhase, scope?: SearchScope): string {
  const r = progress.report;
  const state = sourceState(progress, runPhase, scope);
  switch (state) {
    case "running":
      return tr.search.running;
    case "failed":
      return r?.outcome.state === "failed" ? tr.search.failedWith(r.outcome.detail.message) : tr.search.failed;
    case "skipped":
      return r?.outcome.state === "skipped" ? tr.search.skippedWith(r.outcome.detail) : tr.search.skipped;
    case "stopped": {
      if (r === null) return tr.search.didNotFinish;
      const why = r.stopped === "cancelled" ? tr.search.cancelled : tr.search.outOfTime;
      const missed = r.devicesNotReached;
      return missed > 0 ? tr.search.stoppedMissed(why, missed) : tr.search.stopped(why);
    }
    case "incomplete": {
      if (r === null) return tr.search.incomplete;
      const short = r.devicesPartial + r.devicesFailed + r.devicesNotReached;
      return tr.search.incompleteFor(short);
    }
    case "done":
      if (r === null) return tr.search.done;
      if (quickCatalogLeftover(r, scope)) return tr.search.quickCatalog(r.devicesComplete, r.devicesNotReached);
      return r.devicesTooManyResults > 0
        ? tr.search.doneNewestOnly(r.devicesPlanned, r.devicesTooManyResults)
        : tr.search.doneFor(r.devicesPlanned);
  }
}

/** Every source that started finished for every device it was asked about. */
export function runComplete(run: SearchRun): boolean {
  return run.phase === "finished" && run.sources.length > 0 && run.sources.every((s) => sourceState(s, run.phase, run.scope) === "done");
}

/**
 * The sentence once the search has ended. It says what finished and what did not, and never
 * more than the reports say (D40).
 */
export function runSummary(run: SearchRun, names: (id: SourceId) => string): string {
  const took = run.finishedAt === null ? "" : tr.search.took(formatDuration(run.finishedAt - run.startedAt));
  if (run.phase === "failed") {
    const kept = run.reached.size;
    const what = run.error?.message ?? tr.search.searchFailed;
    return kept > 0 ? `${what} ${tr.search.keptBefore(kept)}` : what;
  }
  if (run.sources.length === 0) return `${took}${tr.search.noSource}`;
  if (runComplete(run)) {
    const left = run.sources.find((s) => s.report !== null && quickCatalogLeftover(s.report, run.scope))?.report;
    return `${took}${left ? tr.search.completeQuickCatalog(left.devicesNotReached) : tr.search.complete}`;
  }
  const done = run.sources.filter((s) => sourceState(s, run.phase, run.scope) === "done").map((s) => names(s.id));
  const short = run.sources.filter((s) => sourceState(s, run.phase, run.scope) !== "done").map((s) => names(s.id));
  const finished = done.length === 0 ? "" : tr.search.finishedNames(joinNames(done));
  return `${took}${finished}${tr.search.shortNames(joinNames(short))}`;
}

/**
 * How far the run is, 0 to 100: device lookups done out of all planned, over every source.
 * An ended run is at 100; a run without a `Progress` event yet, at 0.
 */
export function runPercent(run: SearchRun): number {
  if (run.phase !== "running") return 100;
  const p = run.progress;
  if (p === null || p.total === 0) return 0;
  return Math.min(100, Math.floor((p.done * 100) / p.total));
}

/** Whether the run was stopped with "Stop" (every unfinished source reports "cancelled"). */
export function runStopped(run: SearchRun): boolean {
  return run.phase === "finished" && run.sources.some((s) => s.report?.stopped === "cancelled");
}

/** What the live region says when a source finishes, so progress is heard, not only seen. */
export function sourceAnnouncement(progress: SourceProgress, name: string, scope?: SearchScope): string {
  return `${name}: ${sourceStateText(progress, "finished", scope)}.`;
}
