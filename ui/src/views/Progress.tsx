import {
  CircleCheck,
  CircleExclamationPoint,
  CircleMinus,
  CircleX,
  Clock,
  History as HistoryIcon,
  ListChecks,
  LoaderCircle,
  Power,
  ShieldX,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useId, useRef } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { ItemOutcome } from "../bindings/ItemOutcome";
import type { PlanItem } from "../bindings/PlanItem";
import { DeviceNames } from "../components/DeviceNames";
import { Section } from "../components/Section";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import { formatDuration } from "../lib/search";
import {
  STAGE_NOTE,
  stageText,
  bytesText,
  canCancel,
  downloadFraction,
  jobEnding,
  jobTitle,
  outcomeMeta,
  restartRequired,
  type ItemProgress,
  type JobRun,
} from "../lib/job";
import type { PlanSpec } from "../lib/plan";

interface ProgressProps {
  job: JobRun;
  deviceName(id: DeviceId): string | null;
  onCancel(): void;
  /** Back to where the user was; ends the view once the job has ended. */
  onClose(): void;
  onShowHistory(): void;
  /** Plan the same request again, after the plan changed or a transient failure. */
  onPlanAgain(spec: PlanSpec): void;
}

const OUTCOME_ICONS: Readonly<Record<ItemOutcome["result"], LucideIcon>> = {
  installed: CircleCheck,
  rolledBack: CircleCheck,
  wouldInstall: ListChecks,
  blocked: ShieldX,
  failed: CircleX,
  skipped: CircleMinus,
  cancelled: CircleMinus,
};

/**
 * A running plan (ARCHITECTURE.md 19): the job-wide stage, each item's stage, bytes and
 * outcome, the job's messages, and Cancel, which takes the job ID from the first event
 * (`Started`). When the job ends: what happened to each item, whether Windows needs a
 * restart, and the restore point.
 */
export function Progress({ job, deviceName, onCancel, onClose, onShowHistory, onPlanAgain }: ProgressProps) {
  const titleId = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const running = job.phase === "running";

  // The view opens in answer to the confirmation: focus moves to its title.
  useEffect(() => {
    title.current?.focus();
  }, [job.id]);

  const stage = job.current?.stage ?? null;
  const stageItem = job.current?.item == null ? null : (job.plan.items[job.current.item] ?? null);
  const ended = !running;
  const ending = jobEnding(job);
  const planAgain = job.error !== null && (job.error.code === "planChanged" || job.error.retriable);
  const restart = ended && restartRequired(job);
  const took = job.finishedAt === null ? null : formatDuration(job.finishedAt - job.startedAt);

  let HeadIcon: LucideIcon = LoaderCircle;
  if (job.phase === "failed") HeadIcon = CircleExclamationPoint;
  else if (job.phase === "finished") HeadIcon = CircleCheck;

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId} aria-busy={running}>
        <header className="detail-head has-icon">
          <span className="detail-icon">
            <HeadIcon size={20} className={cx(running && "spin")} />
          </span>
          <div>
            <h1 id={titleId} ref={title} tabIndex={-1} className="detail-title">
              {jobTitle(job)}
            </h1>
            <p className="detail-sub">
              {job.plan.dryRun
                ? tr.job.subDryRun
                : running
                  ? tr.job.subRunning
                  : took === null
                    ? tr.job.subEnded
                    : tr.job.took(took)}
            </p>
          </div>
        </header>

        {running ? (
          <div className="job-now">
            <p className="job-stage" aria-live="polite">
              {job.cancel === "requested" || job.cancel === "sent"
                ? tr.job.cancellingNote
                : stage === null
                  ? job.jobId === null
                    ? tr.job.starting
                    : tr.job.working
                  : stageItem === null
                    ? `${stageText(stage, undefined)}…`
                    : `${stageItem.title}: ${stageText(stage, stageItem.kind)}…`}
            </p>
            {stage === null || stageItem !== null || STAGE_NOTE[stage] === undefined ? null : (
              <p className="job-stage-note">{STAGE_NOTE[stage]}</p>
            )}
            {job.cancel === "failed" ? (
              <p className="job-stage-note" role="alert">
                {tr.job.cancelFailed}
              </p>
            ) : null}
            <button
              type="button"
              className="button"
              data-action="cancel-job"
              aria-disabled={!canCancel(job) || undefined}
              title={canCancel(job) ? tr.job.cancelTitle : undefined}
              onClick={() => {
                if (canCancel(job)) onCancel();
              }}
            >
              {job.cancel === "requested" || job.cancel === "sent" ? tr.job.cancelling : tr.job.cancel}
            </button>
          </div>
        ) : (
          <div className={cx("job-ending", job.phase === "failed" && "is-failed")} role={job.phase === "failed" ? "alert" : undefined}>
            <p>{ending}</p>
            {job.error?.detail ? <p className="callout-detail mono">{job.error.detail}</p> : null}
            <div className="job-actions">
              {planAgain ? (
                <button type="button" className="button" onClick={() => onPlanAgain(job.spec)}>
                  {tr.job.planAgain}
                </button>
              ) : null}
              {job.plan.dryRun ? null : (
                <button type="button" className="button" onClick={onShowHistory}>
                  <HistoryIcon />
                  {tr.job.showHistory}
                </button>
              )}
              <button type="button" className="button" onClick={onClose}>
                {tr.common.close}
              </button>
            </div>
          </div>
        )}

        {restart ? (
          <p className="callout">
            <Power size={16} />
            {tr.job.restart}
          </p>
        ) : null}

        <Section title={job.plan.items.length === 1 ? tr.job.itemsOne : tr.job.items(job.plan.items.length)}>
          <ol className="job-items">
            {job.plan.items.map((item, i) => (
              <JobItem
                key={i}
                item={item}
                progress={job.items[i] ?? null}
                running={running}
                deviceName={deviceName}
              />
            ))}
          </ol>
        </Section>

        <Section title={tr.job.messages}>
          {job.log.length === 0 ? (
            <p className="empty-note">{running ? tr.job.noMessagesYet : tr.job.noMessages}</p>
          ) : (
            <ol className="job-log">
              {job.log.map((line, i) => (
                <li key={i} className={cx("job-log-line", line.level !== "info" && `tone-${line.level === "warn" ? "missing" : "problem"}`)}>
                  <span className="job-log-time num">+{formatDuration(line.offsetMs)}</span>
                  <span className="job-log-level">{line.level === "info" ? null : line.level === "warn" ? tr.job.levelWarning : tr.job.levelError}</span>
                  <span className="job-log-text">{line.message}</span>
                </li>
              ))}
            </ol>
          )}
          <p className="section-lead job-log-foot">{tr.job.logFoot}</p>
        </Section>
      </article>
    </div>
  );
}

interface JobItemProps {
  item: PlanItem;
  progress: ItemProgress | null;
  running: boolean;
  deviceName(id: DeviceId): string | null;
}

function JobItem({ item, progress, running, deviceName }: JobItemProps) {
  const outcome = progress?.outcome ?? null;
  const meta = outcome === null ? null : outcomeMeta(outcome, item.kind);
  const Icon = outcome === null ? (running ? LoaderCircle : Clock) : OUTCOME_ICONS[outcome.result];
  const fraction = progress === null ? null : downloadFraction(progress);
  const downloading = outcome === null && progress?.stage === "downloading";

  let state: string;
  if (meta !== null) state = meta.label;
  else if (!running) state = tr.job.itemNotDone;
  else if (progress?.stage == null) state = tr.job.itemWaiting;
  else state = stageText(progress.stage, item.kind);

  return (
    <li className="job-item">
      <span className={cx("job-item-icon", meta !== null && `tone-${meta.tone}`)}>
        <Icon size={16} className={cx(outcome === null && running && progress?.stage != null && "spin")} />
      </span>
      <div className="job-item-body">
        <p className="job-item-title">{item.title}</p>
        <div className="job-item-devices">
          <DeviceNames ids={item.devices} deviceName={deviceName} />
        </div>
        <p className={cx("job-item-state", meta !== null && `tone-${meta.tone}`)}>
          <span className="job-item-label">{state}</span>
          {meta?.final ? <span className="job-item-final">{tr.job.itemFinal}</span> : null}
        </p>
        {meta?.detail ? <p className="job-item-detail">{meta.detail}</p> : null}
        {outcome !== null && (outcome.result === "blocked" || outcome.result === "failed") && outcome.detail.detail ? (
          <p className="callout-detail mono">{outcome.detail.detail}</p>
        ) : null}
        {downloading && progress !== null ? (
          <div className="job-bytes">
            {fraction === null ? null : (
              <progress className="job-progress" max={1} value={fraction} aria-label={tr.job.downloadOf(item.title)} />
            )}
            <span className="num">{bytesText(progress.doneBytes, progress.totalBytes)}</span>
          </div>
        ) : null}
      </div>
    </li>
  );
}
