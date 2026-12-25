import { BotMessageSquare, CircleExclamationPoint, ExternalLink, History as HistoryIcon, Info, PackageMinus, RefreshCw } from "lucide-react";
import { useEffect, useId, useRef, type ReactNode } from "react";
import type { AllowedHost } from "../bindings/AllowedHost";
import type { AppError } from "../bindings/AppError";
import type { DevNodeState } from "../bindings/DevNodeState";
import type { Device } from "../bindings/Device";
import type { DeviceDetail as Detail } from "../bindings/DeviceDetail";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import type { SourceId } from "../bindings/SourceId";
import type { VendorLink } from "../bindings/VendorLink";
import { ConditionMarker } from "../components/ConditionMarker";
import { CopyButton } from "../components/CopyButton";
import { HardwareIdDecoder } from "../components/HardwareIdDecoder";
import { HistoryEntryCard, type HistoryEntryActions } from "../components/HistoryEntryCard";
import { IdList } from "../components/IdList";
import { KeyValue, KeyValueList, MonoOrNone, NotReported, TextOrNone } from "../components/KeyValue";
import { MachineText } from "../components/MachineText";
import { RankDecoder } from "../components/RankDecoder";
import { SearchResults, type CandidateActions } from "../components/SearchResults";
import { Section, Subsection } from "../components/Section";
import { SignatureLabel } from "../components/SignatureLabel";
import { StatusBadge } from "../components/StatusBadge";
import { tr } from "../i18n";
import { describeProblem, deviceConditions } from "../lib/conditions";
import { categoryNote, deviceSubtitle, displayName, statusNote } from "../lib/devices";
import { reinstallRefusal, removeRefusal } from "../lib/driverActions";
import { formatDriverDate, formatHex32, formatTimestampDate, middleTruncate, yesNo } from "../lib/format";
import { newestFirst } from "../lib/history";
import type { Remote } from "../lib/remote";
import { DRIVER_WARNING_META } from "../lib/search";
import { isAllowedLink, linkHost } from "../lib/sources";
import { driverOrigin, ekuName, statusLabel } from "../lib/status";

/** Remove driver and Reinstall driver. Both open the confirmation; neither changes anything. */
export interface DriverActions {
  /** Why neither can run now (a job, scan or search runs); `null` when they can. */
  blocked: string | null;
  onRemove(device: DeviceId): void;
  onReinstall(device: DeviceId): void;
}

interface DeviceDetailProps {
  /** The snapshot's row, or the fresher one from `get_device_detail` once it arrives. */
  view: DeviceView;
  detail: Remote<Detail>;
  onRetry(): void;
  /** Scans again: the answer to `notFound`, which a retry on the same snapshot cannot fix. */
  onRescan(): void;
  /** The device is part of a precision touchpad (`isTouchpadPart`). */
  touchpad: boolean;
  /** Finds a device in the current snapshot, for the parent link. */
  lookup(id: DeviceId): DeviceView | undefined;
  onSelectDevice(id: DeviceId): void;
  /** Move focus to the title when shown, after following a link inside the panel. */
  focusOnMount: boolean;
  names(id: SourceId): string;
  /** Why "Search deeper" cannot run now; `null` when it can. */
  deeperBlocked: string | null;
  /** The running search is a deeper search for this device. */
  deeperRunning: boolean;
  /** The device is being checked in the Microsoft Update Catalog alone. */
  catalogChecking?: boolean;
  onSearchDeeper(): void;
  /** Hosts `open_link` may open; vendor links elsewhere are shown but not offered. */
  allowlist: readonly AllowedHost[];
  onOpenLink(link: VendorLink): void;
  /** Pick and Check on the candidates; `null` when the PC offers no installs. */
  candidateActions: CandidateActions | null;
  /** Remove and Reinstall on the installed driver; `null` when the PC offers no installs. */
  driverActions: DriverActions | null;
  /** Roll back and Delete backup on this device's history entries. */
  historyActions: HistoryEntryActions;
  onShowHistory(): void;
  /** Opens the assistant about this device; `null` while the assistant is off. */
  onAskAssistant: (() => void) | null;
}

export function DeviceDetail({
  view,
  detail,
  onRetry,
  onRescan,
  touchpad,
  lookup,
  onSelectDevice,
  focusOnMount,
  names,
  deeperBlocked,
  deeperRunning,
  catalogChecking = false,
  onSearchDeeper,
  allowlist,
  onOpenLink,
  candidateActions,
  driverActions,
  historyActions,
  onShowHistory,
  onAskAssistant,
}: DeviceDetailProps) {
  const { device } = view;
  const titleId = useId();
  const title = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    if (focusOnMount) title.current?.focus();
  }, [focusOnMount]);

  // The error callout, and the button in it, goes away as soon as the retry starts: keep
  // keyboard focus in the panel, on its title.
  const retry = () => {
    onRetry();
    title.current?.focus();
  };
  const rescan = () => {
    onRescan();
    title.current?.focus();
  };

  const conditions = deviceConditions(device.state);
  const note = statusNote(view, touchpad);
  const kindNote = categoryNote(device.category);
  const subtitle = deviceSubtitle(device);
  const primaryId = device.hardwareIds[0];
  const matched = device.driver?.matchingDeviceId ?? null;

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId} aria-busy={detail.state === "loading"}>
        <header className="detail-head">
          <div>
            <h1 id={titleId} ref={title} tabIndex={-1} className="detail-title">
              {displayName(device)}
            </h1>
            <p className="detail-sub">{subtitle}</p>
            <div className="detail-flags">
              <StatusBadge status={view.status} label={statusLabel(view.status, device.driver?.inbox ?? null)} />
              {note === null ? null : <span className="detail-note">{note}</span>}
            </div>
            {view.changedSinceInstall === null ? null : (
              <p className="detail-changed">
                <HistoryIcon size={14} />
                <span>
                  {tr.detail.changedByWindows}{" "}
                  <button type="button" className="link-button" onClick={onShowHistory}>
                    {tr.detail.showHistory}
                  </button>
                </span>
              </p>
            )}
            {conditions.length === 0 ? null : (
              <ul className="detail-conditions">
                {conditions.map((condition) => (
                  <li key={condition.kind}>
                    <ConditionMarker condition={condition} />
                  </li>
                ))}
              </ul>
            )}
            {onAskAssistant === null ? null : (
              <button type="button" className="button detail-ask" onClick={onAskAssistant}>
                <BotMessageSquare />
                {tr.assistant.askButton}
              </button>
            )}
          </div>
        </header>

        {kindNote === null ? null : (
          <p className="callout">
            <Info size={16} />
            {kindNote}
          </p>
        )}

        {detail.state === "error" ? <DetailError error={detail.error} onRetry={retry} onRescan={rescan} /> : null}

        <SearchResults
          view={view}
          actions={candidateActions}
          detail={detail}
          names={names}
          deeperBlocked={deeperBlocked}
          deeperRunning={deeperRunning}
          catalogChecking={catalogChecking}
          onSearchDeeper={onSearchDeeper}
        />

        <Section title={tr.detail.hardwareId}>
          {primaryId === undefined ? (
            <p className="empty-note">{tr.detail.noHardwareIds}</p>
          ) : (
            <>
              <HardwareIdDecoder id={primaryId} />
              <IdList title={tr.detail.hardwareIds} noun={tr.detail.hardwareIdNoun} ids={device.hardwareIds} matched={matched} />
            </>
          )}
          <IdList title={tr.detail.compatibleIds} noun={tr.detail.compatibleIdNoun} ids={device.compatibleIds} matched={matched} />
        </Section>

        <DriverSection driver={device.driver} device={device} warnings={view.driverWarnings} actions={driverActions} />
        {view.links.length === 0 ? null : <LinksSection links={view.links} allowlist={allowlist} onOpen={onOpenLink} />}
        {detail.state === "ready" && detail.value.history.length > 0 ? (
          <DeviceHistory entries={detail.value.history} names={names} actions={historyActions} onShowHistory={onShowHistory} />
        ) : null}
        <LocationSection device={device} lookup={lookup} onSelectDevice={onSelectDevice} />
        <StateSection state={device.state} />
      </article>
    </div>
  );
}

function DetailError({ error, onRetry, onRescan }: { error: AppError; onRetry(): void; onRescan(): void }) {
  // Not found: the device left after the list was read. Asking again would get the same
  // answer from the same snapshot; a new scan brings the list up to date.
  const notFound = error.code === "notFound";
  return (
    <div className="callout callout-error" role="alert">
      <CircleExclamationPoint size={16} />
      <div className="callout-body">
        <p>{error.message}</p>
        {error.detail ? <p className="callout-detail mono">{error.detail}</p> : null}
        <button type="button" className="button" onClick={notFound ? onRescan : onRetry}>
          {notFound ? tr.detail.scanAgain : tr.common.tryAgain}
        </button>
      </div>
    </div>
  );
}

interface DriverSectionProps {
  driver: InstalledDriver | null;
  device: Device;
  warnings: DeviceView["driverWarnings"];
  actions: DriverActions | null;
}

function DriverButtons({ device, actions }: { device: Device; actions: DriverActions }) {
  const noRemove = removeRefusal(device);
  const noReinstall = reinstallRefusal(device);
  const button = (label: string, title: string, refusal: string | null, icon: ReactNode, run: (id: DeviceId) => void) => {
    const why = refusal ?? actions.blocked;
    return (
      <button
        type="button"
        className="button"
        aria-disabled={why !== null || undefined}
        title={why ?? title}
        onClick={() => {
          if (why === null) run(device.id);
        }}
      >
        {icon}
        {label}
      </button>
    );
  };
  // What stays refused is written out: a title alone is easy to miss.
  const notes = [noRemove, noReinstall].filter((n, i, all): n is string => n !== null && all.indexOf(n) === i);
  return (
    <div className="driver-actions">
      <div className="driver-buttons">
        {button(tr.detail.reinstallDriver, tr.detail.reinstallTitle, noReinstall, <RefreshCw />, actions.onReinstall)}
        {button(tr.detail.removeDriver, tr.detail.removeTitle, noRemove, <PackageMinus />, actions.onRemove)}
      </div>
      {notes.map((n) => (
        <p key={n} className="driver-note">
          {n}
        </p>
      ))}
    </div>
  );
}

function DriverSection({ driver, device, warnings, actions }: DriverSectionProps) {
  if (driver === null) {
    return (
      <Section title={tr.detail.driver}>
        <p className="empty-note">{tr.detail.noDriver}</p>
      </Section>
    );
  }
  return (
    <Section title={tr.detail.driver}>
      {/* D29: a plain note, without alarm styling or counts (D40). */}
      {warnings.map((w) => (
        <p key={w} className="callout callout-flush">
          <Info size={16} />
          {DRIVER_WARNING_META[w].text}
        </p>
      ))}
      <KeyValueList>
        <KeyValue label={tr.detail.provider}>
          <TextOrNone value={driver.provider} />
        </KeyValue>
        <KeyValue label={tr.detail.version}>
          <MonoOrNone value={driver.version} />
        </KeyValue>
        <KeyValue label={tr.detail.date}>{driver.date === null ? <NotReported /> : formatDriverDate(driver.date)}</KeyValue>
        <KeyValue label={tr.detail.infFile}>
          <span className="mono">{driver.infName}</span>
          {/* An in-box signature already says "Ships with Windows" under Signature. */}
          {driver.inbox === "deviceSpecific" && driver.signature?.kind === "inbox" ? null : (
            <span className="kv-aside">{driverOrigin(driver.inbox)}</span>
          )}
        </KeyValue>
        <KeyValue label={tr.detail.infSection}>
          <MonoOrNone value={driver.infSection} />
        </KeyValue>
        <KeyValue label={tr.detail.description}>
          <TextOrNone value={driver.description} />
        </KeyValue>
      </KeyValueList>
      {actions === null ? null : <DriverButtons device={device} actions={actions} />}

      <Subsection title={tr.detail.signature}>
        <SignatureDetails signature={driver.signature} />
      </Subsection>

      <Subsection title={tr.detail.rank}>
        {driver.rank === null ? (
          <p className="empty-note">{tr.detail.noRank}</p>
        ) : (
          <RankDecoder
            rank={driver.rank}
            hardwareIds={device.hardwareIds}
            compatibleIds={device.compatibleIds}
            signatureKind={driver.signature?.kind ?? null}
          />
        )}
      </Subsection>
    </Section>
  );
}

function SignatureDetails({ signature }: { signature: SignatureInfo | null }) {
  if (signature === null) {
    return (
      <KeyValueList>
        <KeyValue label={tr.detail.signatureType}>
          <SignatureLabel kind={null} />
        </KeyValue>
      </KeyValueList>
    );
  }
  const { certSha256 } = signature;
  return (
    <KeyValueList>
      {/* The subsection is titled "Signature"; its first row says which kind. */}
      <KeyValue label={tr.detail.signatureType}>
        <SignatureLabel kind={signature.kind} />
      </KeyValue>
      {signature.signer === null ? null : <KeyValue label={tr.detail.signer}>{signature.signer}</KeyValue>}
      {signature.issuer === null ? null : <KeyValue label={tr.detail.issuer}>{signature.issuer}</KeyValue>}
      {certSha256 === null ? null : (
        <KeyValue label={tr.detail.certSha256}>
          <span className="mono kv-grow" title={certSha256}>
            {middleTruncate(certSha256)}
          </span>
          <CopyButton value={certSha256} label={tr.detail.certSha256Copy} />
        </KeyValue>
      )}
      {signature.signedAt === null ? null : (
        <KeyValue label={tr.detail.timestamp}>{formatTimestampDate(signature.signedAt)}</KeyValue>
      )}
      {signature.ekus.length === 0 ? null : (
        <KeyValue label={tr.detail.eku}>
          <ul className="kv-list">
            {signature.ekus.map((oid) => {
              const name = ekuName(oid);
              return (
                <li key={oid}>
                  {name ?? <span className="mono">{oid}</span>}
                  {name === null ? null : <span className="kv-aside mono">{oid}</span>}
                </li>
              );
            })}
          </ul>
        </KeyValue>
      )}
    </KeyValueList>
  );
}

interface LinksSectionProps {
  links: readonly VendorLink[];
  allowlist: readonly AllowedHost[];
  onOpen(link: VendorLink): void;
}

/** Official vendor pages, opened in the browser through `open_link` (9.6, 9.9). */
function LinksSection({ links, allowlist, onOpen }: LinksSectionProps) {
  return (
    <Section title={tr.detail.vendorPages}>
      <ul className="link-list">
        {links.map((link) => {
          const allowed = isAllowedLink(link, allowlist);
          return (
            <li key={link.id}>
              {allowed ? (
                <button type="button" className="link-button link-out" onClick={() => onOpen(link)}>
                  {link.label}
                  <ExternalLink size={14} />
                </button>
              ) : (
                <span>{link.label}</span>
              )}
              <span className="kv-aside mono">{linkHost(link)}</span>
              {allowed ? null : <span className="kv-aside">{tr.detail.notAllowed}</span>}
              <span className="kv-aside">
                {link.kind === "companionSoftware" ? tr.detail.companionSoftware : tr.detail.driverPage}
              </span>
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

interface DeviceHistoryProps {
  entries: readonly HistoryEntry[];
  names(id: SourceId): string;
  actions: HistoryEntryActions;
  onShowHistory(): void;
}

/** What this app changed on the device, newest first, with rollback (ARCHITECTURE.md 12.3). */
function DeviceHistory({ entries, names, actions, onShowHistory }: DeviceHistoryProps) {
  const sorted = newestFirst(entries);
  return (
    <Section title={tr.detail.changesByApp}>
      <ol className="hist-list">
        {sorted.map((entry) => (
          <HistoryEntryCard key={entry.id} entry={entry} all={entries} names={names} hideDevice {...actions} />
        ))}
      </ol>
      <button type="button" className="button section-action" onClick={onShowHistory}>
        <HistoryIcon />
        {tr.detail.showAllHistory}
      </button>
    </Section>
  );
}

interface LocationSectionProps {
  device: Device;
  lookup(id: DeviceId): DeviceView | undefined;
  onSelectDevice(id: DeviceId): void;
}

function LocationSection({ device, lookup, onSelectDevice }: LocationSectionProps) {
  const parent = device.parent === null ? undefined : lookup(device.parent);
  return (
    <Section title={tr.detail.location}>
      <KeyValueList>
        <KeyValue label={tr.detail.location}>
          <TextOrNone value={device.location} />
        </KeyValue>
        <KeyValue label={tr.detail.parent}>
          {device.parent === null ? (
            <span className="kv-none">{tr.detail.none}</span>
          ) : parent === undefined ? (
            <span className="mono">
              <MachineText text={device.parent} />
            </span>
          ) : (
            <span className="kv-stack">
              <span>
                <button type="button" className="link-button" onClick={() => onSelectDevice(parent.device.id)}>
                  {displayName(parent.device)}
                </button>
              </span>
              <span className="kv-aside mono">
                <MachineText text={device.parent} />
              </span>
            </span>
          )}
        </KeyValue>
        <KeyValue label={tr.detail.instanceId}>
          <span className="mono kv-grow">
            <MachineText text={device.id} />
          </span>
          <CopyButton value={device.id} label={tr.detail.instanceIdCopy} />
        </KeyValue>
        <KeyValue label={tr.detail.classGuid}>
          <MonoOrNone value={device.classGuid} />
        </KeyValue>
      </KeyValueList>
    </Section>
  );
}

function StateSection({ state }: { state: DevNodeState }) {
  return (
    <Section title={tr.detail.state}>
      <KeyValueList>
        <KeyValue label={tr.detail.connected}>{yesNo(state.present)}</KeyValue>
        <KeyValue label={tr.detail.started}>{yesNo(state.started)}</KeyValue>
        <KeyValue label={tr.detail.disabled}>{yesNo(state.disabled)}</KeyValue>
        <KeyValue label={tr.detail.hiddenByDeviceManager}>{yesNo(state.hidden)}</KeyValue>
        <KeyValue label={tr.detail.problem}>{state.problem === null ? tr.detail.none : describeProblem(state.problem)}</KeyValue>
        {state.problemStatus === null ? null : (
          <KeyValue label={tr.detail.problemStatus}>
            <span className="mono">{formatHex32(state.problemStatus)}</span>
          </KeyValue>
        )}
      </KeyValueList>
    </Section>
  );
}
