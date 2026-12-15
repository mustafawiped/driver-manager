import { useId, type ReactNode } from "react";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { SourceId } from "../bindings/SourceId";
import type { SourceReport } from "../bindings/SourceReport";
import type { SystemInfo } from "../bindings/SystemInfo";
import { FormFactorIcon } from "../components/FormFactorIcon";
import { InventorySummary } from "../components/InventorySummary";
import { KeyValue, KeyValueList, MonoOrNone, NotReported, TextOrNone } from "../components/KeyValue";
import { Section } from "../components/Section";
import { inventorySummary } from "../lib/devices";
import { formatCount, tr } from "../i18n";
import { formatBiosDate } from "../lib/format";
import type { Remote } from "../lib/remote";
import { MEMORY_INTEGRITY_META, STOP_TEXT, formatDateTime, formatDuration, type SearchScope } from "../lib/search";
import { runSummary, sourceStateText, type SearchRun } from "../lib/searchRun";
import { archLabel, formFactorLabel, pcModel, policyRows, windowsVersion } from "../lib/system";

interface SystemOverviewProps {
  system: SystemInfo | null;
  /** `get_system_info` failed and no scan has brought the information yet. */
  systemFailed: boolean;
  scan: Remote<InventorySnapshot>;
  scanning: boolean;
  /** The latest update search since the scan, if any. */
  run: SearchRun | null;
  names(id: SourceId): string;
  /** The name of the device a "Search deeper" run was for. */
  runDevice: string | null;
}

/** "This PC": shown when no device is selected. */
export function SystemOverview({ system, systemFailed, scan, scanning, run, names, runDevice }: SystemOverviewProps) {
  const titleId = useId();

  let summary: ReactNode = null;
  if (scan.state === "loading" || scanning) summary = tr.overview.readingDevices;
  else if (scan.state === "ready") {
    summary = <InventorySummary sentences={inventorySummary(scan.value.devices, run?.phase === "running")} />;
  }

  if (system === null) {
    return (
      <div className="detail-scroll scroll">
        <article className="detail-content" aria-labelledby={titleId}>
          <h1 id={titleId} className="sr-only">
            {tr.common.thisPc}
          </h1>
          {systemFailed ? (
            <p className="empty-note">{tr.overview.noSystem}</p>
          ) : (
            <div className="overview-skeleton overview-loading" aria-hidden="true">
              <span className="bone bone-title" />
              <span className="bone bone-meta" />
            </div>
          )}
        </article>
      </div>
    );
  }

  const model = pcModel(system);
  const lenovo = system.oem === "lenovo";
  const { os } = system;

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId}>
        <header className="detail-head">
          <span className="detail-icon">
            <FormFactorIcon formFactor={system.formFactor} size={20} />
          </span>
          <div>
            <h1 id={titleId} className="overview-title">
              {model.title ?? tr.common.thisPc}
            </h1>
            {system.manufacturer === null ? null : <p className="overview-sub">{system.manufacturer}</p>}
            {model.alternate === null ? null : (
              <p className="overview-alt">
                {tr.overview.alsoReportedAs}<span className="mono">{model.alternate}</span>
              </p>
            )}
            {summary === null ? null : <p className="overview-summary">{summary}</p>}
          </div>
        </header>

        {run === null || run.phase === "running" ? null : <LastSearch run={run} names={names} runDevice={runDevice} />}

        <Section title={tr.overview.system}>
          <KeyValueList>
            <KeyValue label={tr.overview.manufacturer}>
              <TextOrNone value={system.manufacturer} />
            </KeyValue>
            {/* The machine string of the two, in mono here as in the header: Lenovo's product
                name is a machine type (20XWCTO1WW) and its version the marketing name;
                elsewhere the version is a revision such as REV:1.0. */}
            <KeyValue label={tr.overview.productName}>
              {lenovo ? <MonoOrNone value={system.productName} /> : <TextOrNone value={system.productName} />}
            </KeyValue>
            <KeyValue label={tr.overview.version}>
              {lenovo ? <TextOrNone value={system.productVersion} /> : <MonoOrNone value={system.productVersion} />}
            </KeyValue>
            <KeyValue label={tr.overview.sku}>
              <MonoOrNone value={system.sku} />
            </KeyValue>
            <KeyValue label={tr.overview.family}>
              <TextOrNone value={system.family} />
            </KeyValue>
            <KeyValue label={tr.overview.formFactor}>{formFactorLabel(system.formFactor)}</KeyValue>
          </KeyValueList>
        </Section>

        <Section title={tr.overview.board}>
          <KeyValueList>
            <KeyValue label={tr.overview.manufacturer}>
              <TextOrNone value={system.baseboardManufacturer} />
            </KeyValue>
            <KeyValue label={tr.overview.product}>
              <MonoOrNone value={system.baseboardProduct} />
            </KeyValue>
          </KeyValueList>
        </Section>

        <Section title={tr.overview.firmware}>
          <KeyValueList>
            <KeyValue label={tr.overview.biosVersion}>
              <MonoOrNone value={system.biosVersion} />
            </KeyValue>
            <KeyValue label={tr.overview.releaseDate}>
              {system.biosReleaseDate === null ? <NotReported /> : formatBiosDate(system.biosReleaseDate)}
            </KeyValue>
          </KeyValueList>
        </Section>

        <Section title={tr.overview.windows}>
          <KeyValueList>
            <KeyValue label={tr.overview.product}>{os.productName}</KeyValue>
            <KeyValue label={tr.overview.displayVersion}>
              <TextOrNone value={os.displayVersion} />
            </KeyValue>
            <KeyValue label={tr.overview.version}>
              <span className="mono">{windowsVersion(os)}</span>
            </KeyValue>
            <KeyValue label={tr.overview.nativeArch}>{archLabel(os.nativeArch)}</KeyValue>
            <KeyValue label={tr.overview.processArch}>{archLabel(os.processArch)}</KeyValue>
            {/* D28: read at every scan; the app never changes it and never suggests turning it off. */}
            <KeyValue label={tr.overview.memoryIntegrity}>
              {MEMORY_INTEGRITY_META[system.memoryIntegrity].label}
              {MEMORY_INTEGRITY_META[system.memoryIntegrity].note === null ? null : (
                <span className="kv-aside">{MEMORY_INTEGRITY_META[system.memoryIntegrity].note}</span>
              )}
            </KeyValue>
          </KeyValueList>
        </Section>

        <Section title={tr.overview.policy}>
          <KeyValueList>
            {policyRows(system.policy, system.managed).map((row) => (
              <KeyValue key={row.label} label={row.label}>
                {row.mono ? <span className="mono">{row.value}</span> : row.value}
                {row.note === undefined ? null : <span className="kv-aside">{row.note}</span>}
              </KeyValue>
            ))}
          </KeyValueList>
        </Section>
      </article>
    </div>
  );
}

/**
 * The report of the latest search, source by source (D37, D39, D40): how it ended, how many
 * devices each source finished, and how old its data is. Shown above the PC's identity once
 * a search has ended, because it is what the user came back for.
 */
function LastSearch({ run, names, runDevice }: { run: SearchRun; names(id: SourceId): string; runDevice: string | null }) {
  return (
    <Section title={runDevice === null ? tr.overview.lastSearch : tr.overview.lastSearchFor(runDevice)}>
      <p className="section-lead">{runSummary(run, names)}</p>
      {run.error?.detail ? <p className="callout-detail mono">{run.error.detail}</p> : null}
      {run.sources.length === 0 ? null : (
        <ul className="report-list">
          {run.sources.map((progress) => {
            const r = progress.report;
            return (
              <li key={progress.id} className="report">
                <p className="report-head">
                  <span className="report-name">{names(progress.id)}</span>
                  <span className="report-state">{sourceStateText(progress, run.phase, run.scope)}</span>
                </p>
                {r === null ? (
                  <p className="report-facts">{tr.overview.noReport}</p>
                ) : (
                  <KeyValueList>
                    <KeyValue label={tr.overview.devices}>
                      <span className="num">{deviceCounts(r, run.scope)}</span>
                    </KeyValue>
                    <KeyValue label={tr.overview.results}>
                      <span className="num">
                        {tr.overview.resultsFound(r.results, r.candidates)}
                      </span>
                    </KeyValue>
                    {r.queries.length === 0 ? null : (
                      <KeyValue label={tr.overview.catalogQueries}>
                        <span className="num">
                          {tr.overview.queriesSent(r.queries.length)}
                          {r.queries.some((q) => q.cached) ? tr.overview.queriesCached(r.queries.filter((q) => q.cached).length) : ""}
                          {r.queries.some((q) => q.capped) ? tr.overview.queriesCapped(r.queries.filter((q) => q.capped).length) : ""}
                        </span>
                      </KeyValue>
                    )}
                    <KeyValue label={tr.overview.time}>
                      <span className="num">{formatDuration(r.elapsedMs)}</span>
                      {r.stopped === null ? null : <span className="kv-aside">{STOP_TEXT[r.stopped]}</span>}
                    </KeyValue>
                    <KeyValue label={tr.overview.dataAsOf}>
                      {r.dataAsOf === null ? <span className="kv-none">{tr.overview.notReported}</span> : formatDateTime(r.dataAsOf)}
                      {r.metadataWentBack ? (
                        <span className="kv-aside">
                          {tr.overview.wentBack}
                        </span>
                      ) : null}
                    </KeyValue>
                  </KeyValueList>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </Section>
  );
}

/** "88 cihaza soruldu, tümü tamamlandı", or only the counts that are not zero. */
function deviceCounts(r: SourceReport, scope: SearchScope): string {
  // The Catalog's leftover in a Quick check is checked per device when opened.
  const notReached =
    scope.kind === "all" && scope.depth === "quick" && r.source === "microsoft-update-catalog"
      ? tr.overview.countCheckedWhenOpened
      : tr.overview.countNotReached;
  const asked = tr.overview.asked(r.devicesPlanned);
  const newest = r.devicesTooManyResults > 0 ? ` (${tr.overview.newestOnly(r.devicesTooManyResults)})` : "";
  if (r.devicesPlanned > 0 && r.devicesComplete === r.devicesPlanned) return `${asked}, ${tr.overview.allComplete}${newest}`;
  const parts = [
    [r.devicesComplete, tr.overview.countComplete],
    [r.devicesPartial, tr.overview.countIncomplete],
    [r.devicesFailed, tr.overview.countFailed],
    [r.devicesNotReached, notReached],
  ] as const;
  const shown = parts.filter(([n]) => n > 0).map(([n, label]) => `${formatCount(n)} ${label}`);
  return shown.length === 0 ? asked : `${asked}: ${shown.join(", ")}${newest}`;
}
