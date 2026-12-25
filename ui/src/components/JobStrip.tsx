import { CircleCheck, CircleExclamationPoint, LoaderCircle, X } from "lucide-react";
import { tr } from "../i18n";
import { jobEnding, jobTitle, stageText, type JobRun } from "../lib/job";

interface JobStripProps {
  job: JobRun;
  onShow(): void;
  onDismiss(): void;
}

/**
 * The running or ended job under the header, while another view is in front: its title, the
 * stage or the ending, and the way back to the Progress view.
 */
export function JobStrip({ job, onShow, onDismiss }: JobStripProps) {
  const running = job.phase === "running";
  const Icon = running ? LoaderCircle : job.phase === "failed" ? CircleExclamationPoint : CircleCheck;
  const done = job.items.filter((i) => i.outcome !== null).length;
  const detail = running
    ? tr.job.stripDetail(job.current === null ? tr.job.stripWorking : stageText(job.current.stage, job.plan.items[0]?.kind), done, job.items.length)
    : jobEnding(job);
  return (
    <section className={`search-strip${job.phase === "failed" ? " is-failed" : ""}`} aria-label={tr.job.stripLabel}>
      <div className="search-strip-head">
        <Icon className={running ? "spin search-strip-icon" : "search-strip-icon"} />
        <div className="search-strip-text">
          <p className="search-strip-title">{jobTitle(job)}</p>
          <p className="search-strip-detail">{detail}</p>
        </div>
        <div className="search-strip-actions">
          <button type="button" className="button" onClick={onShow}>
            {tr.job.showProgress}
          </button>
          {running ? null : (
            <button type="button" className="icon-button" title={tr.common.close} aria-label={tr.job.closeSummary} onClick={onDismiss}>
              <X size={16} />
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
