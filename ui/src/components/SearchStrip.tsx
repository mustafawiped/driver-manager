import {
  CircleCheck,
  CircleDashed,
  CircleExclamationPoint,
  CircleMinus,
  CircleX,
  LoaderCircle,
  X,
  type LucideIcon,
} from "lucide-react";
import type { SourceId } from "../bindings/SourceId";
import { tr } from "../i18n";
import { runComplete, runSummary, sourceState, sourceStateText, type SearchRun, type SourceState } from "../lib/searchRun";
import type { Tone } from "../lib/status";

const STATE_ICONS: Readonly<Record<SourceState, LucideIcon>> = {
  running: LoaderCircle,
  done: CircleCheck,
  incomplete: CircleDashed,
  stopped: CircleMinus,
  skipped: CircleMinus,
  failed: CircleX,
};

const STATE_TONES: Readonly<Record<SourceState, Tone | null>> = {
  running: null,
  done: "ok",
  incomplete: "missing",
  stopped: "missing",
  skipped: "neutral",
  failed: "problem",
};

interface SearchStripProps {
  run: SearchRun;
  names(id: SourceId): string;
  /** The device a "Search deeper" run is for. */
  deviceName: string | null;
  /** Opens the overview, which has each source's full report. */
  onShowReport(): void;
  onDismiss(): void;
}

/**
 * The search under the header: while it runs, each source's state and how many devices have
 * results; when it ends, one honest sentence about what finished (D40), the way to the full
 * report, and a close button. Only the title line is a live region, so a screen reader hears
 * the start, each source as it finishes (`announcement`, from the App) and the end, not every
 * device.
 */
export function SearchStrip({ run, names, deviceName, onShowReport, onDismiss }: SearchStripProps) {
  const running = run.phase === "running";
  const failed = run.phase === "failed";
  const reached = run.reached.size;

  const depth = run.scope.kind === "all" ? run.scope.depth : "quick";
  let title: string;
  if (running) title = deviceName === null ? tr.search.titleRunning[depth] : tr.search.titleRunningDevice(deviceName);
  else if (failed) title = tr.search.titleFailed;
  else if (runComplete(run))
    title = deviceName === null ? tr.search.titleFinished[depth] : tr.search.titleFinishedDevice(deviceName);
  // Not "finished": some answers are not final (D40).
  else title = deviceName === null ? tr.search.titleEnded[depth] : tr.search.titleEndedDevice(deviceName);
  // After a Quick check of the whole PC, the way to the rest.
  const hint = !running && !failed && run.scope.kind === "all" && run.scope.depth === "quick" ? ` ${tr.search.quickHint}` : "";

  const TitleIcon = running ? LoaderCircle : failed ? CircleExclamationPoint : runComplete(run) ? CircleCheck : CircleDashed;

  return (
    <section className={`search-strip${failed ? " is-failed" : ""}`} aria-label={tr.search.stripLabel}>
      <div className="search-strip-head">
        <TitleIcon className={running ? "spin search-strip-icon" : "search-strip-icon"} />
        <div className="search-strip-text">
          <p className="search-strip-title">{title}</p>
          <p className="search-strip-detail">
            {running
              ? reached === 0
                ? tr.search.waiting
                : tr.search.soFar(reached)
              : `${runSummary(run, names)}${hint}`}
          </p>
        </div>
        {running ? null : (
          <div className="search-strip-actions">
            <button type="button" className="button" onClick={onShowReport}>
              {tr.search.showReport}
            </button>
            <button type="button" className="icon-button" title={tr.common.close} aria-label={tr.search.closeSummary} onClick={onDismiss}>
              <X size={16} />
            </button>
          </div>
        )}
      </div>
      {run.sources.length === 0 ? null : (
        <ul className="search-sources" aria-label={tr.search.sourcesLabel}>
          {run.sources.map((progress) => {
            const state = sourceState(progress, run.phase);
            const Icon = STATE_ICONS[state];
            const tone = STATE_TONES[state];
            return (
              <li key={progress.id} className="search-source">
                <span className={tone === null ? "search-source-icon" : `search-source-icon tone-${tone}`}>
                  <Icon size={14} className={state === "running" ? "spin" : undefined} />
                </span>
                <span className="search-source-name">{names(progress.id)}</span>
                <span className="search-source-state">{sourceStateText(progress, run.phase)}</span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
