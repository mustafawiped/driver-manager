import { CircleExclamationPoint, Download, RotateCw, Square } from "lucide-react";
import { useCallback, useEffect, useId, useImperativeHandle, useMemo, useRef, type ReactNode, type Ref } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { SearchDepth } from "../bindings/SearchDepth";
import type { SourceId } from "../bindings/SourceId";
import { CategoryIcon } from "../components/CategoryIcon";
import { RunSources } from "../components/RunSources";
import { StateMessage } from "../components/StateMessage";
import { StatusBadge } from "../components/StatusBadge";
import { tr } from "../i18n";
import { useCandidates } from "../ipc/useCandidates";
import { cx } from "../lib/cx";
import { deviceConditions } from "../lib/conditions";
import { displayName, searchHasRun } from "../lib/devices";
import { setDieHover } from "../lib/dieHover";
import { formatDriverDate } from "../lib/format";
import type { Remote } from "../lib/remote";
import { RISK_LABELS } from "../lib/search";
import { runComplete, runPercent, runStopped, runSummary, type SearchRun } from "../lib/searchRun";
import type { Picked } from "../lib/selection";
import type { UpdateSections } from "../lib/updates";
import { shortProviderName } from "../lib/vendors";

const T = tr.updates;

export interface UpdatesHandle {
  /** Moves focus to the device's row, else to the page's title. */
  focusRow(id: DeviceId | null): void;
}

interface UpdatesProps {
  ref?: Ref<UpdatesHandle>;
  /** Another page is open; this one keeps its place. */
  hidden: boolean;
  /** The scan, with only the devices the app lists. */
  scan: Remote<InventorySnapshot>;
  scanning: boolean;
  onRescan(): void;
  sections: UpdateSections;
  /** The latest search. One for a single device has its own strip above the page. */
  run: SearchRun | null;
  names(id: SourceId): string;
  onSearch(depth: SearchDepth): void;
  /** Why a check cannot start now; `null` when it can. */
  searchBlocked: string | null;
  onStop(): void;
  onShowReport(): void;
  /** This PC shows its inventory only (D15). */
  readOnly: boolean;
  onShowDevices(): void;
  selectedId: DeviceId | null;
  onSelect(id: DeviceId): void;
  picked: Picked;
  onPick(id: DeviceId, checked: boolean): void;
  onPickAll(): void;
  onClearPicked(): void;
  onInstall(): void;
  /** The PC is managed or read-only: nothing here installs. */
  installHidden: boolean;
  /** Why installing cannot start now; `null` when it can. */
  installBlocked: string | null;
}

/**
 * Where the app opens, and what it is for: the drivers that can be updated, installed version
 * beside the new one, and one button that installs the ticked ones. Before a check it offers
 * the two checks; while one runs its results arrive here.
 */
export function Updates({
  ref,
  hidden,
  scan,
  scanning,
  onRescan,
  sections,
  run,
  names,
  onSearch,
  searchBlocked,
  onStop,
  onShowReport,
  readOnly,
  onShowDevices,
  selectedId,
  onSelect,
  picked,
  onPick,
  onPickAll,
  onClearPicked,
  onInstall,
  installHidden,
  installBlocked,
}: UpdatesProps) {
  const titleId = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const { installable, windowsUpdate, trouble } = sections;
  const views = scan.state === "ready" ? scan.value.devices : null;
  const check = run?.scope.kind === "all" ? run : null;
  const running = check?.phase === "running";
  const found = installable.length + windowsUpdate.length;
  const searched = useMemo(() => views !== null && searchHasRun(views), [views]);

  // A candidate picked in the device's detail replaces the best one here too.
  const wanted = useMemo(
    () =>
      [...installable, ...windowsUpdate].flatMap((v) => {
        const candidate = picked.get(v.device.id) ?? v.bestCandidate;
        return candidate === null ? [] : [{ device: v.device.id, candidate }];
      }),
    [installable, windowsUpdate, picked],
  );
  const takenAt = scan.state === "ready" ? scan.value.takenAt : "";
  const candidates = useCandidates(wanted, `${takenAt}|${run?.id ?? 0}|${run?.phase ?? ""}`);

  useImperativeHandle(
    ref,
    () => ({
      focusRow(id) {
        const rows = list.current?.querySelectorAll<HTMLButtonElement>("[data-device-id]") ?? [];
        const row = [...rows].find((r) => r.dataset.deviceId === id);
        (row ?? title.current)?.focus();
      },
    }),
    [],
  );

  const checks = (
    <ul className="check-choices">
      {(["quick", "detailed"] as const).map((depth) => (
        <li key={depth} className="check-choice">
          <div>
            <h2 className="check-name">{depth === "quick" ? tr.app.quickCheck : tr.app.detailedCheck}</h2>
            <p className="check-note">{depth === "quick" ? T.quickNote : T.detailedNote}</p>
          </div>
          <button
            type="button"
            className={cx("button button-large", depth === "quick" && "button-primary")}
            aria-disabled={searchBlocked !== null || undefined}
            title={searchBlocked ?? undefined}
            onClick={() => {
              if (searchBlocked === null) onSearch(depth);
            }}
          >
            {depth === "quick" ? T.startQuick : T.startDetailed}
          </button>
        </li>
      ))}
    </ul>
  );

  // Nothing to check: Windows reported no device, or only hidden ones.
  const none = !readOnly && views !== null && views.length === 0;
  let heading: string;
  let lead: ReactNode = null;
  let action: ReactNode = null;
  if (readOnly) {
    heading = T.titleReadOnly;
    action = (
      <button type="button" className="button" onClick={onShowDevices}>
        {T.showDevices}
      </button>
    );
  } else if (scan.state === "loading") heading = T.titleReading;
  else if (scan.state === "error" || none) heading = T.name;
  else if (running && check !== null) {
    heading = T.titleSearching;
    lead = check.reached.size === 0 ? tr.search.waiting : tr.search.soFar(check.reached.size);
    action = (
      <button
        type="button"
        className="button"
        data-action="stop-search"
        aria-disabled={check.stopping || undefined}
        onClick={() => {
          if (!check.stopping) onStop();
        }}
      >
        <Square size={14} />
        {check.stopping ? tr.search.stopping : tr.search.stop}
      </button>
    );
  } else if (check !== null) {
    const failed = check.phase === "failed";
    const broken = failed ? tr.search.titleFailed : runStopped(check) ? tr.search.titleStopped : null;
    const depth = check.scope.kind === "all" ? check.scope.depth : "quick";
    heading = found > 0 ? T.titleFound(found) : (broken ?? T.titleNone);
    lead = (
      <>
        {found > 0 && broken !== null ? `${broken}. ` : ""}
        {runSummary(check, names)}
        {failed || depth === "detailed" ? "" : ` ${tr.search.quickHint}`}{" "}
        <button type="button" className="link-button" onClick={onShowReport}>
          {tr.search.showReport}
        </button>
      </>
    );
    if (!runComplete(check)) {
      action = (
        <button
          type="button"
          className="button"
          data-action="restart-search"
          aria-disabled={searchBlocked !== null || undefined}
          title={searchBlocked ?? undefined}
          onClick={() => {
            if (searchBlocked === null) onSearch(depth);
          }}
        >
          <RotateCw size={14} />
          {tr.search.restart}
        </button>
      );
    }
  } else if (found > 0) heading = T.titleFound(found);
  else if (searched) heading = T.titleNone;
  else {
    heading = T.titleIdle;
    lead = T.leadIdle(views?.length ?? 0);
  }
  const idle = !readOnly && !none && scan.state === "ready" && check === null && found === 0;

  const pickable = !installHidden && !running;
  const row = (view: DeviceView, canPick: boolean) => {
    const id = picked.get(view.device.id) ?? view.bestCandidate;
    return (
      <UpdateRow
        key={view.device.id}
        view={view}
        candidate={id === null ? null : candidates.get(id)}
        names={names}
        selected={view.device.id === selectedId}
        checked={canPick ? picked.has(view.device.id) : null}
        onSelect={onSelect}
        onPick={onPick}
      />
    );
  };

  return (
    <section className="pane page-pane updates" hidden={hidden} aria-labelledby={titleId} aria-busy={running || scanning}>
      <div className={cx("updates-scroll scroll", pickable && installable.length > 0 && "is-pickable")}>
        <header className="page-head">
          <div className="page-head-text">
            <h1 id={titleId} ref={title} tabIndex={-1} className="page-title">
              {heading}
              {running && check !== null ? <span className="page-percent num">{tr.search.percent(runPercent(check))}</span> : null}
            </h1>
            {lead === null ? null : <p className="page-lead">{lead}</p>}
          </div>
          {action}
        </header>
        {check === null || !(running || !runComplete(check)) ? null : (
          <div className="check-progress">
            {running ? (
              <progress
                className="search-progress"
                max={100}
                value={runPercent(check)}
                aria-label={tr.search.progressLabel}
                aria-valuetext={tr.search.percent(runPercent(check))}
              />
            ) : null}
            <RunSources run={check} names={names} />
          </div>
        )}
        {scan.state === "error" || none ? (
          <div className="updates-state">
            <StateMessage
              icon={CircleExclamationPoint}
              tone={scan.state === "error" ? "problem" : undefined}
              title={scan.state === "error" ? scan.error.message : tr.devices.noneReported}
              detail={scan.state === "error" ? scan.error.detail : null}
              action={
                <button type="button" className="button" aria-disabled={scanning || undefined} onClick={() => !scanning && onRescan()}>
                  {tr.devices.scanAgain}
                </button>
              }
            />
          </div>
        ) : null}
        {scan.state === "loading" && !readOnly ? <SkeletonRows /> : null}
        {idle ? checks : null}
        {scan.state !== "ready" ? null : (
          <div
            ref={list}
            onPointerOver={(e) => setDieHover((e.target as HTMLElement).closest<HTMLElement>("[data-device-id]")?.dataset.deviceId ?? null)}
            onPointerLeave={() => setDieHover(null)}
          >
            {installable.length === 0 ? null : (
              <section aria-label={T.listLabel}>
                <div className="update-columns">
                  {pickable ? <MasterCheck views={installable} picked={picked} onAll={onPickAll} onNone={onClearPicked} /> : null}
                  <span className="update-column-device">{T.device}</span>
                  <span className="update-column-old">{T.installed}</span>
                  <span className="update-column-new">{T.available}</span>
                </div>
                <ul className="update-list">{installable.map((v) => row(v, pickable))}</ul>
              </section>
            )}
            {windowsUpdate.length === 0 ? null : (
              <UpdateSection title={T.windowsUpdateTitle} lead={T.windowsUpdateLead}>
                {windowsUpdate.map((v) => row(v, false))}
              </UpdateSection>
            )}
            {trouble.length === 0 ? null : (
              <UpdateSection title={T.troubleTitle} lead={T.troubleLead}>
                {trouble.map((v) => row(v, false))}
              </UpdateSection>
            )}
          </div>
        )}
      </div>
      {!pickable || installable.length === 0 ? null : (
        <footer className="page-footer">
          <div className="page-footer-text">
            <p className="page-footer-count num" role="status">
              {picked.size === 0 ? T.noneSelected : T.selected(picked.size)}
            </p>
            <p className="page-footer-note">{installBlocked ?? (picked.size === 0 ? T.selectFirst : T.reviewFirst)}</p>
          </div>
          <button
            type="button"
            className="button button-primary button-large"
            data-action="install-updates"
            aria-disabled={installBlocked !== null || picked.size === 0 || undefined}
            onClick={() => {
              if (installBlocked === null && picked.size > 0) onInstall();
            }}
          >
            <Download />
            {picked.size === 0 ? T.installNone : T.install(picked.size)}
          </button>
        </footer>
      )}
    </section>
  );
}

function UpdateSection({ title, lead, children }: { title: string; lead: string; children: ReactNode }) {
  const titleId = useId();
  return (
    <section className="update-section" aria-labelledby={titleId}>
      <h2 id={titleId} className="update-section-title">
        {title}
      </h2>
      <p className="update-section-lead">{lead}</p>
      <ul className="update-list">{children}</ul>
    </section>
  );
}

/** Ticks every installable driver, or none; a dash while only some are ticked. */
function MasterCheck({ views, picked, onAll, onNone }: { views: readonly DeviceView[]; picked: Picked; onAll(): void; onNone(): void }) {
  const box = useRef<HTMLInputElement>(null);
  const count = views.filter((v) => picked.has(v.device.id)).length;
  const all = count === views.length;
  useEffect(() => {
    if (box.current !== null) box.current.indeterminate = count > 0 && !all;
  }, [count, all]);
  return (
    <input
      ref={box}
      type="checkbox"
      className="update-check"
      data-action="select-all"
      aria-label={T.selectAll}
      title={T.selectAll}
      checked={all}
      onChange={() => (all ? onNone() : onAll())}
    />
  );
}

interface UpdateRowProps {
  view: DeviceView;
  /** What the row offers: `undefined` while it is read, `null` when there is none. */
  candidate: DriverCandidate | null | undefined;
  names(id: SourceId): string;
  selected: boolean;
  /** `null`: the row has no checkbox. */
  checked: boolean | null;
  onSelect(id: DeviceId): void;
  onPick(id: DeviceId, checked: boolean): void;
}

function UpdateRow({ view, candidate, names, selected, checked, onSelect, onPick }: UpdateRowProps) {
  const { device } = view;
  const name = displayName(device);
  const offered = view.bestCandidate !== null;
  const select = useCallback(() => onSelect(device.id), [onSelect, device.id]);
  const provider = candidate?.provider ?? device.driver?.provider ?? null;
  // "Not offered by Windows Update" is what the source beside it already says.
  const risks = (candidate?.risks ?? []).flatMap((r) => (r === "notOfferedByWindowsUpdate" ? [] : (RISK_LABELS[r] ?? [])));
  return (
    <li className="update-item">
      {checked === null ? null : (
        <input
          type="checkbox"
          className="update-check"
          aria-label={tr.devices.selectUpdate(name)}
          checked={checked}
          onChange={(e) => onPick(device.id, e.target.checked)}
        />
      )}
      <button type="button" className="update-row" data-device-id={device.id} aria-current={selected ? "true" : undefined} onClick={select}>
        <CategoryIcon category={device.category} setupClass={device.className} size={18} className="group-icon update-icon" />
        <span className="update-main">
          <span className="update-name" title={name}>
            {name}
          </span>
          <span className="update-facts">
            {offered ? (
              <>
                {provider === null ? null : <span className="update-provider">{shortProviderName(provider)}</span>}
                {candidate ? <span>{names(candidate.source)}</span> : null}
                {risks.map((risk) => (
                  <span key={risk} className="update-risk">
                    {risk}
                  </span>
                ))}
              </>
            ) : (
              deviceConditions(device.state).map((c) => <span key={c.kind}>{c.label}</span>)
            )}
          </span>
        </span>
        {offered ? (
          <span className="update-versions">
            <Release className="update-old" label={T.installedVersion} version={device.driver?.version ?? null} date={device.driver?.date ?? null} none={device.driver === null ? T.noDriver : T.versionUnknown} />
            {candidate === undefined ? (
              <span className="update-release update-new" aria-hidden="true">
                <span className="bone bone-meta" />
              </span>
            ) : (
              <Release className="update-new" label={T.newVersion} version={candidate?.version ?? null} date={candidate?.date ?? null} none={T.versionUnknown} />
            )}
          </span>
        ) : (
          <span className="update-status">
            <StatusBadge status={view.status} />
          </span>
        )}
      </button>
    </li>
  );
}

function Release({ className, label, version, date, none }: { className: string; label: string; version: string | null; date: string | null; none: string }) {
  return (
    <span className={cx("update-release", className)}>
      <span className="sr-only">{label}</span>
      {version === null ? <span className="update-version is-none">{none}</span> : <span className="update-version mono">{version}</span>}
      {date === null ? null : <span className="update-date num">{formatDriverDate(date)}</span>}
    </span>
  );
}

function SkeletonRows() {
  return (
    <div className="update-list skeleton" aria-hidden="true">
      {[0, 1, 2, 3, 4, 5].map((i) => (
        <div key={i} className="update-skeleton">
          <span className="bone bone-title" />
          <span className="bone bone-meta" />
        </div>
      ))}
    </div>
  );
}

