import {
  ChevronRight,
  CircleArrowUp,
  CircleCheck,
  CircleDashed,
  CircleHelp,
  CircleMinus,
  CircleX,
  Cloud,
  Crosshair,
  Cpu,
  Globe,
  History,
  ListChecks,
  LoaderCircle,
  ShieldCheck,
  Telescope,
  TriangleExclamationPoint,
  type LucideIcon,
} from "lucide-react";
import { useId, useState } from "react";
import type { CandidateId } from "../bindings/CandidateId";
import type { CoverageState } from "../bindings/CoverageState";
import type { DeviceDetail } from "../bindings/DeviceDetail";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { NoDriverExplanation } from "../bindings/NoDriverExplanation";
import type { QueryRecord } from "../bindings/QueryRecord";
import type { ReasonKind } from "../bindings/ReasonKind";
import type { SourceCoverage } from "../bindings/SourceCoverage";
import type { SourceId } from "../bindings/SourceId";
import type { Verdict } from "../bindings/Verdict";
import { tr } from "../i18n";
import { isCheckable, isInstallable } from "../ipc/api";
import { cx } from "../lib/cx";
import { formatDriverDate } from "../lib/format";
import {
  CERTAINTY_TEXT,
  CHECK_META,
  checkDetail,
  COVERAGE_META,
  ID_LEVEL_LABELS,
  NOT_APPLICABLE_TEXT,
  OFFICIAL_ONLY_TEXT,
  OPTIONAL_UPDATE,
  OS_LABEL_TEXT,
  RISK_LABELS,
  SCREEN_STEP_LABELS,
  TRUST_LABELS,
  VERDICT_META,
  WINDOWS_UPDATE_INSTRUCTION,
  WINDOWS_UPDATE_ONLY,
  candidateGroups,
  formatDateTime,
  hiddenReason,
  noDriverText,
  verdictCertainty,
} from "../lib/search";
import type { Remote } from "../lib/remote";
import { KeyValue, KeyValueList } from "./KeyValue";
import { MachineText } from "./MachineText";
import { Subsection } from "./Section";
import { SignatureLabel } from "./SignatureLabel";
import { Switch } from "./Switch";

const REASON_ICONS: Readonly<Record<ReasonKind, LucideIcon>> = {
  match: Crosshair,
  signature: ShieldCheck,
  version: History,
  compatibility: Cpu,
  source: Globe,
  warning: TriangleExclamationPoint,
};

const VERDICT_ICONS: Readonly<Record<Verdict, LucideIcon>> = {
  fillsMissing: CircleArrowUp,
  betterRank: CircleArrowUp,
  newer: CircleArrowUp,
  needsPackage: CircleHelp,
  same: CircleCheck,
  older: CircleMinus,
  lowerRank: CircleMinus,
  notApplicable: CircleX,
};

const COVERAGE_ICONS: Readonly<Record<CoverageState, LucideIcon>> = {
  complete: CircleCheck,
  partial: CircleDashed,
  failed: CircleX,
  notReached: CircleMinus,
};

/** What the device's candidates offer: a checkbox to pick one for "Install selected", and Check. */
export interface CandidateActions {
  /** The candidate picked for this device, if any. */
  picked: CandidateId | null;
  onPick(candidate: DriverCandidate, checked: boolean): void;
  /** Plans a dry run of a to-be-confirmed candidate (the Check button, 7.3). */
  onCheck(candidate: DriverCandidate): void;
  /** Why picking and checking cannot run now (a search or a job runs); `null` when they can. */
  blocked: string | null;
}

interface SearchResultsProps {
  view: DeviceView;
  /** `null` on a PC that is managed or read-only: no installs are offered. */
  actions: CandidateActions | null;
  detail: Remote<DeviceDetail>;
  names(id: SourceId): string;
  /** "Search deeper" is unavailable, and why; `null` when it can run. */
  deeperBlocked: string | null;
  /** A deeper search for this device is the one running. */
  deeperRunning: boolean;
  /** The device is being checked in the Microsoft Update Catalog alone (`catalogPending`). */
  catalogChecking?: boolean;
  onSearchDeeper(): void;
}

/**
 * The device's search results (ARCHITECTURE.md 10.5 to 10.8, 19): the best candidate with its
 * reasons, the other candidates, the opt-in for drivers built for older Windows, the
 * all-candidates view, why no driver is offered, what each source covered, and "Search deeper".
 */
export function SearchResults({
  view,
  actions,
  detail,
  names,
  deeperBlocked,
  deeperRunning,
  catalogChecking = false,
  onSearchDeeper,
}: SearchResultsProps) {
  const [showOlder, setShowOlder] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const deeperId = useId();
  const value = detail.state === "ready" ? detail.value : null;
  const candidates = value?.candidates ?? [];
  const groups = candidateGroups(candidates, view.bestCandidate);
  const searched = view.check !== "notSearched" || candidates.length > 0 || (value?.coverage.length ?? 0) > 0;

  return (
    <section className="section" aria-labelledby={`${deeperId}-title`}>
      <h2 id={`${deeperId}-title`} className="section-title">
        {tr.results.title}
      </h2>

      {catalogChecking ? (
        <p className="catalog-checking" role="status">
          <LoaderCircle className="spin" size={14} />
          {tr.results.catalogChecking}
        </p>
      ) : null}

      {!searched ? (
        <p className="empty-note">{tr.results.check.notSearchedDetail}</p>
      ) : detail.state === "loading" ? (
        <p className="empty-note">{tr.results.reading}</p>
      ) : (
        <>
          {value?.noDriver ? <NoDriver explanation={value.noDriver} names={names} /> : null}

          {groups.best === null ? null : (
            <Subsection title={tr.results.best}>
              <CandidateCard candidate={groups.best} names={names} actions={actions} best />
            </Subsection>
          )}

          {groups.others.length === 0 ? null : (
            <Subsection title={groups.best === null ? tr.results.candidates : tr.results.otherCandidates} count={groups.others.length}>
              <CandidateList candidates={groups.others} names={names} actions={actions} />
            </Subsection>
          )}

          {groups.best === null && groups.others.length === 0 && value !== null && value.noDriver === null ? (
            <p className="empty-note results-none">
              {view.check === "complete" || view.check === "partial"
                ? tr.results.noOther
                : checkDetail(view)}
            </p>
          ) : null}

          {groups.older.length === 0 && groups.hidden.length === 0 ? null : (
            <div className="results-switches">
              {groups.older.length === 0 ? null : (
                <Switch
                  checked={showOlder}
                  onChange={setShowOlder}
                  label={tr.results.showOlder(groups.older.length)}
                />
              )}
              {groups.hidden.length === 0 ? null : (
                <Switch checked={showAll} onChange={setShowAll} label={tr.results.showAll(candidates.length)} />
              )}
            </div>
          )}

          {showOlder && groups.older.length > 0 ? (
            <Subsection title={tr.results.olderTitle} count={groups.older.length}>
              <CandidateList candidates={groups.older} names={names} actions={actions} />
            </Subsection>
          ) : null}

          {showAll && groups.hidden.length > 0 ? (
            <Subsection title={tr.results.notOffered} count={groups.hidden.length}>
              <p className="subsection-lead">{tr.results.notOfferedLead}</p>
              <CandidateList candidates={groups.hidden} names={names} actions={actions} />
            </Subsection>
          ) : null}

          {value === null || value.coverage.length === 0 ? null : (
            <Subsection title={tr.results.coverageTitle}>
              <CoverageList coverage={value.coverage} names={names} />
            </Subsection>
          )}
        </>
      )}

      <div className="deeper">
        <p id={deeperId} className="deeper-text">
          {tr.results.deeperText}
        </p>
        <button
          type="button"
          className="button"
          aria-describedby={deeperId}
          aria-disabled={deeperBlocked !== null || undefined}
          title={deeperBlocked ?? undefined}
          onClick={() => {
            if (deeperBlocked === null) onSearchDeeper();
          }}
        >
          {deeperRunning ? <LoaderCircle className="spin" /> : <Telescope />}
          {deeperRunning ? tr.results.deeperRunning : tr.results.deeper}
        </button>
        {deeperBlocked === null || deeperRunning ? null : <p className="deeper-blocked">{deeperBlocked}</p>}
      </div>
    </section>
  );
}

// Candidates ------------------------------------------------------------------------------

interface CandidateListProps {
  candidates: readonly DriverCandidate[];
  names(id: SourceId): string;
  actions: CandidateActions | null;
}

function CandidateList({ candidates, names, actions }: CandidateListProps) {
  return (
    <ul className="cand-list">
      {candidates.map((c) => (
        <CandidateItem key={c.id} candidate={c} names={names} actions={actions} />
      ))}
    </ul>
  );
}

/** A collapsed candidate: what it is, where from and its verdict; open for the rest. */
function CandidateItem({ candidate, names, actions }: Omit<CandidateListProps, "candidates"> & { candidate: DriverCandidate }) {
  const [open, setOpen] = useState(false);
  const bodyId = useId();
  const verdict = VERDICT_META[candidate.verdict];
  const VerdictIcon = VERDICT_ICONS[candidate.verdict];
  const turnedDown = candidate.hiddenByDefault ? hiddenReason(candidate) : null;
  return (
    <li className="cand-item">
      <button
        type="button"
        className="cand-toggle"
        aria-expanded={open}
        aria-controls={bodyId}
        onClick={() => setOpen((v) => !v)}
      >
        <ChevronRight className="cand-chevron" size={16} />
        <span className="cand-line">
          <span className="cand-title">{candidate.title}</span>
          <span className="cand-meta">
            <span>{names(candidate.source)}</span>
            {candidate.version === null ? null : <span className="mono">{candidate.version}</span>}
            {candidate.date === null ? null : <span>{formatDriverDate(candidate.date)}</span>}
          </span>
          <span className={`cand-verdict tone-${verdict.tone}`}>
            <VerdictIcon size={14} />
            {verdict.label}
          </span>
          {turnedDown === null ? null : <span className="cand-why">{turnedDown}</span>}
          {actions !== null && actions.picked === candidate.id ? <span className="cand-picked">{tr.results.selected}</span> : null}
        </span>
      </button>
      <div id={bodyId} className="cand-body" hidden={!open}>
        {open ? <CandidateBody candidate={candidate} names={names} actions={actions} verdictShown /> : null}
      </div>
    </li>
  );
}

interface CandidateCardProps {
  candidate: DriverCandidate;
  names(id: SourceId): string;
  actions: CandidateActions | null;
  best: boolean;
}

function CandidateCard({ candidate, names, actions, best }: CandidateCardProps) {
  return (
    <div className={cx("cand-card", best && "is-best")}>
      <p className="cand-card-title">{candidate.title}</p>
      <CandidateBody candidate={candidate} names={names} actions={actions} verdictShown={false} />
    </div>
  );
}

interface CandidateBodyProps {
  candidate: DriverCandidate;
  names(id: SourceId): string;
  actions: CandidateActions | null;
  /** The verdict and why it was turned down are already on the line above (a list item). */
  verdictShown: boolean;
}

/** Everything about one candidate: verdict and how sure it is, how it installs, facts, reasons. */
function CandidateBody({ candidate: c, names, actions, verdictShown }: CandidateBodyProps) {
  const verdict = VERDICT_META[c.verdict];
  const VerdictIcon = VERDICT_ICONS[c.verdict];
  const certainty = CERTAINTY_TEXT[verdictCertainty(c)];
  const risks = c.risks.map((r) => RISK_LABELS[r]).filter((label): label is string => label !== null);
  const windowsUpdateOnly = c.installMethod === "windowsUpdateOnly";

  return (
    <div className="cand-content">
      {verdictShown ? (
        certainty === null ? null : <p className="cand-certainty is-alone">{certainty}</p>
      ) : (
        <>
          <p className={`cand-verdict-line tone-${verdict.tone}`}>
            <VerdictIcon size={16} />
            <span className="cand-verdict-text">{verdict.label}</span>
          </p>
          {certainty === null ? null : <p className="cand-certainty">{certainty}</p>}
          {c.notApplicable === null ? null : <p className="cand-plain">{NOT_APPLICABLE_TEXT[c.notApplicable]}</p>}
        </>
      )}

      {windowsUpdateOnly ? (
        <div className="cand-wu">
          <Cloud size={16} />
          <p>
            <span className="cand-wu-title">{WINDOWS_UPDATE_ONLY}.</span>{" "}
            {c.optional
              ? tr.results.windowsUpdateOptionalInstruction
              : WINDOWS_UPDATE_INSTRUCTION}
          </p>
        </div>
      ) : null}

      {actions === null ? null : <CandidateActionRow candidate={c} actions={actions} />}

      {c.optional || risks.length > 0 ? (
        <ul className="cand-tags" aria-label={tr.results.notes}>
          {c.optional ? <li className="tag">{OPTIONAL_UPDATE}</li> : null}
          {risks.map((label) => (
            <li key={label} className="tag tag-risk">
              {label}
            </li>
          ))}
        </ul>
      ) : null}

      <KeyValueList className="cand-kv">
        <KeyValue label={tr.results.source}>
          {names(c.source)}
          <span className={cx("kv-aside", c.trust === "fragileScrape" && "is-marked")}>{TRUST_LABELS[c.trust]}</span>
        </KeyValue>
        <KeyValue label={tr.results.provider}>{c.provider ?? <span className="kv-none">{tr.results.notReported}</span>}</KeyValue>
        <KeyValue label={tr.results.version}>
          {c.version === null ? <span className="kv-none">{tr.results.toBeConfirmed}</span> : <span className="mono">{c.version}</span>}
        </KeyValue>
        <KeyValue label={tr.results.date}>{c.date === null ? <span className="kv-none">{tr.results.notReported}</span> : formatDriverDate(c.date)}</KeyValue>
        <KeyValue label={tr.results.signature}>
          <SignatureLabel kind={c.signature} />
        </KeyValue>
        {c.matched === null ? null : (
          <KeyValue label={tr.results.matchedId}>
            <span className="kv-stack">
              <span className="mono">
                <MachineText text={c.matched.id} />
              </span>
              <span className="kv-aside">
                {tr.results.matchedWhere(c.matched.kind === "hardwareId", c.matched.position + 1)}
              </span>
            </span>
          </KeyValue>
        )}
        {c.osLabelClass === null ? null : <KeyValue label={tr.results.catalogLabel}>{OS_LABEL_TEXT[c.osLabelClass]}</KeyValue>}
        {c.package === null ? null : (
          <KeyValue label={tr.results.package}>
            <span className="mono">{c.package.fileName}</span>
            {c.package.sizeBytes === null ? null : <span className="kv-aside">{formatSize(c.package.sizeBytes)}</span>}
          </KeyValue>
        )}
        <KeyValue label={tr.results.dataAsOf}>
          {c.dataAsOf === null ? <span className="kv-none">{tr.results.notReported}</span> : formatDateTime(c.dataAsOf)}
        </KeyValue>
      </KeyValueList>

      {c.reasons.length === 0 ? null : (
        <div className="reasons">
          <h4 className="reasons-title">{tr.results.why}</h4>
          <ul className="reasons-list">
            {c.reasons.map((reason, i) => {
              const Icon = REASON_ICONS[reason.kind];
              return (
                <li key={i} className={cx("reason", reason.kind === "warning" && "is-warning")}>
                  <Icon size={14} />
                  <span>{reason.text}</span>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}

/**
 * The candidate's checkbox for "Install selected" (`isInstallable`), or its Check button
 * (`isCheckable`), which plans a dry run (ARCHITECTURE.md 7.3, 19). Neither for a
 * Windows-Update-only or vendor-installer candidate that only a later step can confirm.
 */
function CandidateActionRow({ candidate, actions }: { candidate: DriverCandidate; actions: CandidateActions }) {
  const noteId = useId();
  if (isInstallable(candidate)) {
    const checked = actions.picked === candidate.id;
    return (
      <div className="cand-actions">
        <label className="cand-pick">
          <input
            type="checkbox"
            checked={checked}
            aria-disabled={actions.blocked !== null || undefined}
            title={actions.blocked ?? undefined}
            onChange={(e) => {
              if (actions.blocked === null) actions.onPick(candidate, e.target.checked);
            }}
          />
          {tr.results.select}
        </label>
        <span className="cand-actions-note">
          {checked ? tr.results.selectedNote : tr.results.selectNote}
        </span>
      </div>
    );
  }
  if (isCheckable(candidate)) {
    return (
      <div className="cand-actions">
        <button
          type="button"
          className="button"
          data-action="check-candidate"
          aria-describedby={noteId}
          aria-disabled={actions.blocked !== null || undefined}
          title={actions.blocked ?? undefined}
          onClick={() => {
            if (actions.blocked === null) actions.onCheck(candidate);
          }}
        >
          <ListChecks />
          {tr.results.checkAction}
        </button>
        <span id={noteId} className="cand-actions-note">
          {tr.results.checkNote}
        </span>
      </div>
    );
  }
  return null;
}

function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return tr.results.kilobytes(Math.max(1, Math.round(bytes / 1024)));
  return tr.results.megabytes(bytes / (1024 * 1024));
}

// Why no driver (D30) ---------------------------------------------------------------------

function NoDriver({ explanation, names }: { explanation: NoDriverExplanation; names(id: SourceId): string }) {
  const { reason, provisional, incomplete, evidence } = explanation;
  const text = noDriverText(reason, provisional);
  return (
    <Subsection title={incomplete ? tr.results.searchIncomplete : tr.results.whyNoDriver}>
      <div className={cx("nodriver", incomplete && "is-incomplete")}>
        <p className="nodriver-reason">{incomplete ? tr.results.soFar(text) : text}</p>
        {incomplete ? <p className="nodriver-note">{CHECK_META.partial.detail}</p> : null}
        {provisional && !incomplete ? (
          <p className="nodriver-note">{tr.results.provisionalNote}</p>
        ) : null}
        <p className="nodriver-note">{OFFICIAL_ONLY_TEXT}</p>
      </div>
      {evidence.length === 0 ? null : (
        <>
          <h4 className="evidence-title">{tr.results.evidenceTitle(evidence.length)}</h4>
          <ul className="evidence">
            {evidence.map((r, i) => (
              <li key={`${r.candidate ?? r.title}-${i}`}>
                <span className="evidence-head">
                  <span className="evidence-name">{r.title}</span>
                  <span className="tag">{SCREEN_STEP_LABELS[r.step]}</span>
                </span>
                <span className="evidence-detail">
                  {names(r.source)}: {r.detail}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Subsection>
  );
}

// Coverage --------------------------------------------------------------------------------

function CoverageList({ coverage, names }: { coverage: readonly SourceCoverage[]; names(id: SourceId): string }) {
  return (
    <ul className="coverage">
      {coverage.map((c) => {
        const meta = COVERAGE_META[c.state];
        const Icon = COVERAGE_ICONS[c.state];
        return (
          <li key={c.source} className="coverage-row">
            <span className="coverage-head">
              <span className="coverage-name">{names(c.source)}</span>
              <span className={`coverage-state tone-${meta.tone}`}>
                <Icon size={14} />
                {meta.label}
              </span>
            </span>
            <span className="coverage-facts">
              {tr.results.beforeScreening(c.results)}
              {c.checkedAt === null ? null : tr.results.checkedAt(formatDateTime(c.checkedAt))}
              {c.dataAsOf === null || c.dataAsOf === c.checkedAt ? null : tr.results.dataAsOfAt(formatDateTime(c.dataAsOf))}
            </span>
            {c.tooManyResults ? <span className="coverage-note">{tr.results.tooManyResults}</span> : null}
            {c.queries.length === 0 ? null : <QueryList queries={c.queries} />}
          </li>
        );
      })}
    </ul>
  );
}

function QueryList({ queries }: { queries: readonly QueryRecord[] }) {
  const [open, setOpen] = useState(false);
  const listId = useId();
  const capped = queries.filter((q) => q.capped).length;
  return (
    <div className="queries">
      <button type="button" className="link-button queries-toggle" aria-expanded={open} aria-controls={listId} onClick={() => setOpen((v) => !v)}>
        {open ? tr.results.hideQueries(queries.length) : tr.results.showQueries(queries.length)}
      </button>
      {capped === 0 ? null : (
        <span className="queries-capped">
          {tr.results.capped(capped)}
        </span>
      )}
      <ol id={listId} className="query-list" hidden={!open}>
        {queries.map((q, i) => (
          <li key={i}>
            <span className="query-id mono">
              <MachineText text={q.id} />
              {q.partition === null ? null : <span className="query-partition"> {q.partition}</span>}
            </span>
            <span className="query-facts">
              {ID_LEVEL_LABELS[q.level]}.{" "}
              {q.reportedTotal === null ? tr.results.rows(q.rows) : tr.results.rowsOf(q.rows, q.reportedTotal)}
              {q.capped ? tr.results.cappedTag : ""}
              {q.cached ? tr.results.fromCache : ""}. {formatDateTime(q.at)}.
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}
