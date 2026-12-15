import { CircleExclamationPoint, CircleX, History as HistoryIcon, Info, TriangleExclamationPoint, type LucideIcon } from "lucide-react";
import { useCallback, useId, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { AppError } from "../bindings/AppError";
import type { DeviceId } from "../bindings/DeviceId";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { JobId } from "../bindings/JobId";
import type { LogLevel } from "../bindings/LogLevel";
import type { SourceId } from "../bindings/SourceId";
import { HistoryEntryCard, type HistoryEntryActions } from "../components/HistoryEntryCard";
import { OpenLogsFolder } from "../components/OpenLogsFolder";
import { RestoreStatusList } from "../components/RestoreStatusList";
import { Section } from "../components/Section";
import { tr } from "../i18n";
import { api } from "../ipc/api";
import { useRemote } from "../ipc/useRemote";
import { cx } from "../lib/cx";
import {
  LEVEL_FILTERS,
  LEVEL_META,
  deviceChoices,
  filterLevel,
  formatLogTime,
  jobChoices,
  logQuery,
  mayHaveMore,
  newestFirst,
  restoreStatusText,
  type LevelFilter,
  type LogFilter,
} from "../lib/history";
import type { Remote } from "../lib/remote";

export type HistoryTab = "changes" | "log";

interface HistoryProps extends Omit<HistoryEntryActions, "onShowLog"> {
  /** The tab shown first. */
  initialTab: HistoryTab;
  /** Changes when a job ends, so the history and log are read again. */
  version: number;
  /** The job this session ran last, offered first in the log's job filter. */
  latestJob: JobId | null;
  names(id: SourceId): string;
  deviceName(id: DeviceId): string | null;
}

const TABS: readonly { id: HistoryTab; label: string }[] = [
  { id: "changes", label: tr.history.tabChanges },
  { id: "log", label: tr.history.tabLog },
];

/**
 * The audit trail (ARCHITECTURE.md 12.3, 19): every change the helper made, with rollback
 * and backup deletion; and the Log tab, which reads the app and helper logs through
 * `list_log`, filtered by job or device.
 */
export function History({ initialTab, version, latestJob, names, deviceName, ...actions }: HistoryProps) {
  const titleId = useId();
  const tabsId = useId();
  const [tab, setTab] = useState<HistoryTab>(initialTab);
  const [logJob, setLogJob] = useState<JobId | null>(null);
  const tabElements = useRef(new Map<HistoryTab, HTMLButtonElement>()).current;

  const [history, reloadHistory] = useRemote(() => api.listHistory({ device: null, limit: null }), version);
  const entries = useMemo(() => (history.state === "ready" ? history.value : []), [history]);

  const showLog = useCallback((entry: HistoryEntry) => {
    setLogJob(entry.jobId);
    setTab("log");
    tabElements.get("log")?.focus();
  }, [tabElements]);

  const onTabKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    const index = TABS.findIndex((t) => t.id === tab);
    let next: number | null = null;
    if (e.key === "ArrowRight") next = (index + 1) % TABS.length;
    else if (e.key === "ArrowLeft") next = (index - 1 + TABS.length) % TABS.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = TABS.length - 1;
    if (next === null) return;
    e.preventDefault();
    const target = TABS[next];
    if (target === undefined) return;
    setTab(target.id);
    tabElements.get(target.id)?.focus();
  };

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId}>
        <header className="detail-head">
          <span className="detail-icon">
            <HistoryIcon size={20} />
          </span>
          <div>
            <h1 id={titleId} className="detail-title">
              {tr.history.title}
            </h1>
            <p className="detail-sub">{tr.history.sub}</p>
          </div>
        </header>

        <div className="tabs" role="tablist" aria-label={tr.history.title}>
          {TABS.map((t) => (
            <button
              key={t.id}
              ref={(el) => {
                if (el === null) tabElements.delete(t.id);
                else tabElements.set(t.id, el);
              }}
              type="button"
              role="tab"
              id={`${tabsId}-${t.id}`}
              className="tab"
              data-tab={t.id}
              aria-selected={tab === t.id}
              aria-controls={`${tabsId}-${t.id}-panel`}
              tabIndex={tab === t.id ? 0 : -1}
              onClick={() => setTab(t.id)}
              onKeyDown={onTabKey}
            >
              {t.label}
            </button>
          ))}
        </div>

        <div role="tabpanel" id={`${tabsId}-${tab}-panel`} aria-labelledby={`${tabsId}-${tab}`} className="tab-panel">
          {tab === "changes" ? (
            <Changes
              history={history}
              entries={entries}
              onRetry={reloadHistory}
              names={names}
              actions={{ ...actions, onShowLog: showLog }}
            />
          ) : (
            <Log
              entries={entries}
              latestJob={latestJob}
              job={logJob}
              onJobChange={setLogJob}
              deviceName={deviceName}
              version={version}
            />
          )}
        </div>
      </article>
    </div>
  );
}

// Changes ----------------------------------------------------------------------------------

interface ChangesProps {
  history: Remote<HistoryEntry[]>;
  entries: readonly HistoryEntry[];
  onRetry(): void;
  names(id: SourceId): string;
  actions: HistoryEntryActions;
}

function Changes({ history, entries, onRetry, names, actions }: ChangesProps) {
  const [restore, reloadRestore] = useRemote(() => api.getRestoreStatus(), "restore");
  const sorted = useMemo(() => newestFirst(entries), [entries]);

  return (
    <>
      <Section title={tr.history.systemProtection}>
        {restore.state === "loading" ? (
          <p className="empty-note">{tr.history.reading}</p>
        ) : restore.state === "error" ? (
          <LoadError error={restore.error} what={tr.history.restoreReadError} onRetry={reloadRestore} />
        ) : (
          <RestoreStatusList value={restoreStatusText(restore.value)} />
        )}
      </Section>

      <Section title={tr.history.changes}>
        {history.state === "loading" ? (
          <p className="empty-note">{tr.history.readingHistory}</p>
        ) : history.state === "error" ? (
          <LoadError error={history.error} what={tr.history.historyReadError} onRetry={onRetry} />
        ) : sorted.length === 0 ? (
          <p className="empty-note">{tr.history.empty}</p>
        ) : (
          <>
            <p className="section-lead">
              {tr.history.lead}
            </p>
            <ol className="hist-list">
              {sorted.map((entry) => (
                <HistoryEntryCard key={entry.id} entry={entry} all={entries} names={names} {...actions} />
              ))}
            </ol>
          </>
        )}
      </Section>
    </>
  );
}

function LoadError({ error, what, onRetry }: { error: AppError; what: string; onRetry(): void }) {
  return (
    <div className="callout callout-error callout-flush" role="alert">
      <CircleExclamationPoint size={16} />
      <div className="callout-body">
        <p>
          {what} {error.message}
        </p>
        {error.detail ? <p className="callout-detail mono">{error.detail}</p> : null}
        <button type="button" className="button" onClick={onRetry}>
          {tr.common.tryAgain}
        </button>
      </div>
    </div>
  );
}

// Log --------------------------------------------------------------------------------------

const LEVEL_ICONS: Readonly<Record<LogLevel, LucideIcon | null>> = {
  info: null,
  warn: TriangleExclamationPoint,
  error: CircleX,
};

interface LogProps {
  entries: readonly HistoryEntry[];
  latestJob: JobId | null;
  job: JobId | null;
  onJobChange(job: JobId | null): void;
  deviceName(id: DeviceId): string | null;
  version: number;
}

function Log({ entries, latestJob, job, onJobChange, deviceName, version }: LogProps) {
  const [device, setDevice] = useState<DeviceId | null>(null);
  const [level, setLevel] = useState<LevelFilter>("all");
  const [pages, setPages] = useState(1);
  const jobFieldId = useId();
  const deviceFieldId = useId();
  const levelFieldId = useId();

  const filter: LogFilter = { job, device, pages };
  const key = `${job ?? ""}|${device ?? ""}|${pages}|${version}`;
  const [records, reload] = useRemote(() => api.listLog(logQuery(filter)), key);

  const jobs = useMemo(() => {
    const choices = jobChoices(entries, latestJob !== null && !entries.some((e) => e.jobId === latestJob) ? latestJob : null);
    // A job picked elsewhere ("Show log") is offered even if the history no longer lists it.
    return job !== null && !choices.some((c) => c.value === job) ? [{ value: job, label: job }, ...choices] : choices;
  }, [entries, latestJob, job]);
  const devices = useMemo(() => deviceChoices(entries), [entries]);

  const all = records.state === "ready" ? records.value : [];
  const shown = useMemo(() => newestFirst(filterLevel(all, level)), [all, level]);
  const more = records.state === "ready" && mayHaveMore(filter, all.length);

  const recordDevice = (id: DeviceId) => deviceName(id) ?? entries.find((e) => e.deviceId === id)?.deviceName ?? null;

  return (
    <>
      <div className="log-filters">
        <label className="field" htmlFor={jobFieldId}>
          <span className="field-label">{tr.history.job}</span>
          <select
            id={jobFieldId}
            className="select"
            value={job ?? ""}
            onChange={(e) => {
              onJobChange(e.target.value === "" ? null : e.target.value);
              setPages(1);
            }}
          >
            <option value="">{tr.history.everyJob}</option>
            {jobs.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field" htmlFor={deviceFieldId}>
          <span className="field-label">{tr.history.device}</span>
          <select
            id={deviceFieldId}
            className="select"
            value={device ?? ""}
            onChange={(e) => {
              setDevice(e.target.value === "" ? null : e.target.value);
              setPages(1);
            }}
          >
            <option value="">{tr.history.everyDevice}</option>
            {devices.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field" htmlFor={levelFieldId}>
          <span className="field-label">{tr.history.show}</span>
          <select id={levelFieldId} className="select" value={level} onChange={(e) => setLevel(e.target.value as LevelFilter)}>
            {LEVEL_FILTERS.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
      </div>

      <p className="section-lead log-lead">
        <Info size={14} />
        {tr.history.logLead}
      </p>

      {records.state === "loading" ? (
        <p className="empty-note">{tr.history.readingLog}</p>
      ) : records.state === "error" ? (
        <LoadError error={records.error} what={tr.history.logReadError} onRetry={reload} />
      ) : shown.length === 0 ? (
        <p className="empty-note">
          {all.length === 0 ? tr.history.noRecords : tr.history.noRecordsAtLevel}
        </p>
      ) : (
        <ol className="log-list" aria-label={tr.history.logRecords}>
          {shown.map((r, i) => {
            const meta = LEVEL_META[r.level];
            const Icon = LEVEL_ICONS[r.level];
            const name = r.deviceId === null ? null : recordDevice(r.deviceId);
            return (
              <li key={`${r.at}-${i}`} className="log-record">
                <span className={cx("log-level", `tone-${meta.tone}`)}>
                  {Icon === null ? null : <Icon size={14} />}
                  {meta.label}
                </span>
                <time className="log-time num" dateTime={r.at}>
                  {formatLogTime(r.at)}
                </time>
                <span className="log-message">{r.message}</span>
                {name === null ? null : <span className="log-about">{name}</span>}
              </li>
            );
          })}
        </ol>
      )}

      <div className="log-foot">
        {more ? (
          <button type="button" className="button" onClick={() => setPages((n) => n + 1)}>
            {tr.history.showOlder}
          </button>
        ) : null}
        <OpenLogsFolder />
      </div>
    </>
  );
}
