import { CircleCheck, CircleDashed, CircleMinus, CircleX, LoaderCircle, type LucideIcon } from "lucide-react";
import type { SourceId } from "../bindings/SourceId";
import { tr } from "../i18n";
import { sourceState, sourceStateText, type SearchRun, type SourceState } from "../lib/searchRun";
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

/** Each source of a search and how far it got, in words. */
export function RunSources({ run, names }: { run: SearchRun; names(id: SourceId): string }) {
  if (run.sources.length === 0) return null;
  return (
    <ul className="search-sources" aria-label={tr.search.sourcesLabel}>
      {run.sources.map((progress) => {
        const state = sourceState(progress, run.phase, run.scope);
        const Icon = STATE_ICONS[state];
        const tone = STATE_TONES[state];
        return (
          <li key={progress.id} className="search-source">
            <span className={tone === null ? "search-source-icon" : `search-source-icon tone-${tone}`}>
              <Icon size={14} className={state === "running" ? "spin" : undefined} />
            </span>
            <span className="search-source-name">{names(progress.id)}</span>
            <span className="search-source-state">{sourceStateText(progress, run.phase, run.scope)}</span>
          </li>
        );
      })}
    </ul>
  );
}
