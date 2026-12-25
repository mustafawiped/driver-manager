import { RotateCcw, ScrollText, Trash2 } from "lucide-react";
import type { DeviceId } from "../bindings/DeviceId";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { SourceId } from "../bindings/SourceId";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import { ACTION_LABELS, backupDeletable, changedDriver, currentRollback, entryOutcome, revertedEntry } from "../lib/history";
import { snapshotLine } from "../lib/plan";
import { formatDateTime } from "../lib/search";
import { KeyValue, KeyValueList } from "./KeyValue";
import { MachineText } from "./MachineText";
import { SignatureLabel } from "./SignatureLabel";

export interface HistoryEntryActions {
  /** Why Roll back and Delete backup cannot run now (a job runs); `null` when they can. */
  blocked: string | null;
  onRollback(entry: HistoryEntry): void;
  onDeleteBackup(entry: HistoryEntry): void;
  /** Opens the Log tab filtered to the entry's job; absent where there is no Log tab. */
  onShowLog?(entry: HistoryEntry): void;
  /** The device is in the inventory: its name links to its detail. */
  onSelectDevice?(id: DeviceId): void;
  isListed?(id: DeviceId): boolean;
}

interface HistoryEntryCardProps extends HistoryEntryActions {
  entry: HistoryEntry;
  /** Every entry, for what later entries did to this one (12.3). */
  all: readonly HistoryEntry[];
  names(id: SourceId): string;
  /** Leave out the device's name: the card sits in that device's own detail. */
  hideDevice?: boolean;
}

/**
 * One history entry: what changed, when, the driver before and after, the outcome, and
 * whether it can still be rolled back or its backup deleted, derived from later entries.
 */
export function HistoryEntryCard({
  entry,
  all,
  names,
  hideDevice = false,
  blocked,
  onRollback,
  onDeleteBackup,
  onShowLog,
  onSelectDevice,
  isListed,
}: HistoryEntryCardProps) {
  const outcome = entryOutcome(entry);
  const rollback = currentRollback(entry, all);
  const deletable = backupDeletable(entry, all);
  const reverted = revertedEntry(entry, all);
  const linked = onSelectDevice !== undefined && (isListed?.(entry.deviceId) ?? false);
  const changesDriver = changedDriver(entry);
  const before = snapshotLine(entry.from);
  const after = snapshotLine(entry.to);

  return (
    <li className="hist-entry">
      <div className="hist-head">
        <p className="hist-title">
          <span className="hist-action">{ACTION_LABELS[entry.action]}</span>
          {hideDevice ? null : (
            <>
              {" "}
              {linked ? (
                <button type="button" className="link-button" onClick={() => onSelectDevice?.(entry.deviceId)}>
                  {entry.deviceName}
                </button>
              ) : (
                <span>{entry.deviceName}</span>
              )}
            </>
          )}
        </p>
        <span className={cx("hist-outcome", `tone-${outcome.tone}`)}>{outcome.label}</span>
        <time className="hist-time" dateTime={entry.at}>
          {formatDateTime(entry.at)}
        </time>
      </div>

      <KeyValueList className="hist-kv">
        {entry.action === "backupDeleted" ? null : (
          <>
            <KeyValue label={tr.history.before}>
              {before === null || entry.from === null ? (
                <span className="kv-none">{tr.history.noDriver}</span>
              ) : (
                <span className="kv-stack">
                  <span>{before}</span>
                  <SignatureLabel kind={entry.from.signature} />
                </span>
              )}
            </KeyValue>
            <KeyValue label={tr.history.after}>
              {after === null || entry.to === null ? (
                <span className="kv-none">{entry.action === "remove" ? tr.history.noDriver : tr.history.notRecorded}</span>
              ) : (
                <span className="kv-stack">
                  <span>{after}</span>
                  <SignatureLabel kind={entry.to.signature} />
                </span>
              )}
            </KeyValue>
          </>
        )}
        {reverted === null ? null : (
          <KeyValue label={entry.action === "rollback" ? tr.history.undid : tr.history.backupOf}>
            {tr.history.revertedOn(ACTION_LABELS[reverted.action], formatDateTime(reverted.at))}
          </KeyValue>
        )}
        {entry.source === null || !changesDriver ? null : <KeyValue label={tr.history.source}>{names(entry.source)}</KeyValue>}
        {entry.publishedInf === null ? null : (
          <KeyValue label={tr.history.driverStoreName}>
            <span className="mono">{entry.publishedInf}</span>
          </KeyValue>
        )}
        {entry.restorePointSequence === null ? null : (
          <KeyValue label={tr.history.restorePoint}>
            <span className="num">#{entry.restorePointSequence}</span>
          </KeyValue>
        )}
        {entry.outcome.result === "failed" || entry.outcome.result === "blocked" ? (
          <KeyValue label={tr.history.why}>{entry.outcome.detail.message}</KeyValue>
        ) : null}
        {changesDriver ? (
          <KeyValue label={tr.history.rollback}>
            {rollback.state === "available" ? tr.history.available : <span className="kv-none">{rollback.reason}</span>}
          </KeyValue>
        ) : null}
        {changesDriver && entry.backupDir !== null ? (
          <KeyValue label={tr.history.backup}>
            {deletable ? (
              <span className="mono">
                <MachineText text={entry.backupDir} />
              </span>
            ) : (
              <span className="kv-none">{tr.history.deleted}</span>
            )}
          </KeyValue>
        ) : null}
      </KeyValueList>

      {rollback.state === "available" || deletable || onShowLog !== undefined ? (
        <div className="hist-actions">
          {rollback.state === "available" ? (
            <button
              type="button"
              className="button"
              aria-disabled={blocked !== null || undefined}
              title={blocked ?? tr.history.rollbackTitle}
              onClick={() => {
                if (blocked === null) onRollback(entry);
              }}
            >
              <RotateCcw />
              {tr.history.rollbackButton}
            </button>
          ) : null}
          {deletable ? (
            <button
              type="button"
              className="button"
              aria-disabled={blocked !== null || undefined}
              title={blocked ?? tr.history.deleteBackupTitle}
              onClick={() => {
                if (blocked === null) onDeleteBackup(entry);
              }}
            >
              <Trash2 />
              {tr.history.deleteBackupButton}
            </button>
          ) : null}
          {onShowLog === undefined ? null : (
            <button type="button" className="button" onClick={() => onShowLog(entry)}>
              <ScrollText />
              {tr.history.showLog}
            </button>
          )}
        </div>
      ) : null}
    </li>
  );
}
