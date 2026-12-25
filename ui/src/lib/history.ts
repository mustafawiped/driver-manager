// The history of system changes (ARCHITECTURE.md 12.3, 19) and the app and helper log
// (section 16), as the History view shows them. Pure functions.
import type { DeviceId } from "../bindings/DeviceId";
import type { HistoryAction } from "../bindings/HistoryAction";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { JobId } from "../bindings/JobId";
import type { LogLevel } from "../bindings/LogLevel";
import type { LogQuery } from "../bindings/LogQuery";
import type { LogRecord } from "../bindings/LogRecord";
import type { RestoreStatus } from "../bindings/RestoreStatus";
import type { RollbackAvailability } from "../bindings/RollbackAvailability";
import { locale } from "../i18n";
import { tr } from "../i18n";
import { formatDateTime } from "./search";
import type { Tone } from "./status";

export const ACTION_LABELS: Readonly<Record<HistoryAction, string>> = {
  install: tr.history.actionInstall,
  rollback: tr.history.actionRollback,
  vendorInstall: tr.history.actionVendorInstall,
  backupDeleted: tr.history.actionBackupDeleted,
  remove: tr.history.actionRemove,
  reinstall: tr.history.actionReinstall,
};

/** Newest first; entries with the same time keep the order `list_history` gave them. */
export function newestFirst<T extends { at: string }>(entries: readonly T[]): T[] {
  return entries
    .map((entry, index) => ({ entry, index, ms: Date.parse(entry.at) }))
    .sort((a, b) => (Number.isNaN(b.ms) || Number.isNaN(a.ms) ? 0 : b.ms - a.ms) || a.index - b.index)
    .map((x) => x.entry);
}

function laterReverting(entry: HistoryEntry, all: readonly HistoryEntry[], action: HistoryAction): HistoryEntry | null {
  return all.find((e) => e.reverts === entry.id && e.action === action && e.id !== entry.id) ?? null;
}

/** The entry changed a driver in a way that can be undone: an install or a removal. */
export function changedDriver(entry: HistoryEntry): boolean {
  return entry.action === "install" || entry.action === "vendorInstall" || entry.action === "remove";
}

/**
 * The entry's rollback availability now (12.3): what was written with it, unless a later
 * entry rolled it back or deleted its backup. History is append-only, so the app derives
 * this from later entries whose `reverts` names it.
 */
export function currentRollback(entry: HistoryEntry, all: readonly HistoryEntry[]): RollbackAvailability {
  if (!changedDriver(entry)) return { state: "unavailable", reason: tr.history.onlyInstallRollsBack };
  const rolledBack = laterReverting(entry, all, "rollback");
  if (rolledBack !== null) {
    return { state: "unavailable", reason: tr.history.rolledBackOn(formatDateTime(rolledBack.at)) };
  }
  const deleted = laterReverting(entry, all, "backupDeleted");
  if (deleted !== null) {
    return { state: "unavailable", reason: tr.history.backupDeletedOn(formatDateTime(deleted.at)) };
  }
  return entry.rollback;
}

/**
 * The entry has a backup of the previous driver that the user can delete (12.4): an install
 * or a removal that exported one, whose backup no later entry deleted.
 */
export function backupDeletable(entry: HistoryEntry, all: readonly HistoryEntry[]): boolean {
  return changedDriver(entry) && entry.backupDir !== null && laterReverting(entry, all, "backupDeleted") === null;
}

/** The entry this one acted on, for "Geri alınan: 3 Mayıs tarihli kurulum". */
export function revertedEntry(entry: HistoryEntry, all: readonly HistoryEntry[]): HistoryEntry | null {
  return entry.reverts === null ? null : (all.find((e) => e.id === entry.reverts) ?? null);
}

/** The outcome written with an entry, in a word. */
export function entryOutcome(entry: HistoryEntry): { label: string; tone: Tone } {
  switch (entry.outcome.result) {
    case "installed":
      return { label: entry.action === "backupDeleted" ? tr.history.outcomeDone : tr.history.outcomeSucceeded, tone: "ok" };
    case "rolledBack":
      return { label: tr.history.outcomeSucceeded, tone: "ok" };
    case "wouldInstall":
      return { label: tr.history.outcomeDryRun, tone: "neutral" };
    case "blocked":
      return { label: tr.history.outcomeBlocked, tone: "problem" };
    case "failed":
      return { label: tr.history.outcomeFailed, tone: "problem" };
    case "skipped":
      return { label: tr.history.outcomeSkipped, tone: "neutral" };
    case "cancelled":
      return { label: tr.history.outcomeCancelled, tone: "neutral" };
  }
}

export interface Choice<T> {
  value: T;
  label: string;
}

/** The jobs in the history, newest first, for the Log tab's job filter. */
export function jobChoices(entries: readonly HistoryEntry[], extra: JobId | null): Choice<JobId>[] {
  const choices: Choice<JobId>[] = [];
  if (extra !== null) choices.push({ value: extra, label: tr.history.latestJob });
  for (const e of newestFirst(entries)) {
    if (choices.some((c) => c.value === e.jobId)) continue;
    choices.push({
      value: e.jobId,
      label: tr.history.jobChoice(formatDateTime(e.at), ACTION_LABELS[e.action].toLocaleLowerCase(locale()), e.deviceName),
    });
  }
  return choices;
}

/** The devices in the history, by name, for the Log tab's device filter. */
export function deviceChoices(entries: readonly HistoryEntry[]): Choice<DeviceId>[] {
  const choices: Choice<DeviceId>[] = [];
  for (const e of entries) {
    if (!choices.some((c) => c.value === e.deviceId)) choices.push({ value: e.deviceId, label: e.deviceName });
  }
  return choices.sort((a, b) => a.label.localeCompare(b.label));
}

// Restore status ---------------------------------------------------------------------------

/** What `get_restore_status` says, as a value and a note. */
export function restoreStatusText(status: RestoreStatus): { value: string; note: string | null } {
  const last = status.lastCreated === null ? null : tr.history.restoreNewest(formatDateTime(status.lastCreated));
  if (status.enabled === true) return { value: tr.history.restoreOn, note: last };
  if (status.enabled === false) {
    return {
      value: tr.history.restoreOff,
      note: tr.history.restoreOffNote,
    };
  }
  return {
    value: tr.common.unknown,
    note: `${tr.history.restoreUnknownNote}${last === null ? "" : ` ${last}`}`,
  };
}

// Log --------------------------------------------------------------------------------------

export const LEVEL_META: Readonly<Record<LogLevel, { label: string; tone: Tone }>> = {
  info: { label: tr.history.levelInfo, tone: "neutral" },
  warn: { label: tr.history.levelWarning, tone: "missing" },
  error: { label: tr.history.levelError, tone: "problem" },
};

export type LevelFilter = "all" | "warn" | "error";

export const LEVEL_FILTERS: readonly Choice<LevelFilter>[] = [
  { value: "all", label: tr.history.filterAll },
  { value: "warn", label: tr.history.filterWarn },
  { value: "error", label: tr.history.filterError },
];

const RANK: Readonly<Record<LogLevel, number>> = { info: 0, warn: 1, error: 2 };

export function filterLevel(records: readonly LogRecord[], filter: LevelFilter): LogRecord[] {
  if (filter === "all") return [...records];
  const min = RANK[filter];
  return records.filter((r) => RANK[r.level] >= min);
}

/** Records read per page; "Daha eski kayıtları göster" asks for the next page's worth. */
export const LOG_PAGE = 200;

export interface LogFilter {
  job: JobId | null;
  device: DeviceId | null;
  pages: number;
}

export function logQuery(filter: LogFilter): LogQuery {
  return { job: filter.job, device: filter.device, limit: LOG_PAGE * Math.max(1, filter.pages) };
}

/** More records may exist: the backend returned as many as it was asked for. */
export function mayHaveMore(filter: LogFilter, returned: number): boolean {
  return returned >= LOG_PAGE * Math.max(1, filter.pages);
}

/** "13 Aralık 2026, 14:02:07", in local time (24-hour, as tr-TR writes it). */
export function formatLogTime(rfc3339: string, offsetMinutes?: number): string {
  const ms = Date.parse(rfc3339);
  if (Number.isNaN(ms)) return rfc3339;
  const offset = offsetMinutes ?? new Date(ms).getTimezoneOffset();
  const seconds = String(new Date(ms - offset * 60_000).getUTCSeconds()).padStart(2, "0");
  return `${formatDateTime(rfc3339, offset)}:${seconds}`;
}
