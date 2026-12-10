import { CircleExclamationPoint, Info } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import type { AppError } from "../bindings/AppError";
import type { DevNodeState } from "../bindings/DevNodeState";
import type { Device } from "../bindings/Device";
import type { DeviceDetail as Detail } from "../bindings/DeviceDetail";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import { CategoryIcon } from "../components/CategoryIcon";
import { ConditionMarker } from "../components/ConditionMarker";
import { CopyButton } from "../components/CopyButton";
import { HardwareIdDecoder } from "../components/HardwareIdDecoder";
import { IdList } from "../components/IdList";
import { KeyValue, KeyValueList, MonoOrNone, NotReported, TextOrNone } from "../components/KeyValue";
import { MachineText } from "../components/MachineText";
import { RankDecoder } from "../components/RankDecoder";
import { Section, Subsection } from "../components/Section";
import { SignatureLabel } from "../components/SignatureLabel";
import { StatusBadge } from "../components/StatusBadge";
import { describeProblem, deviceConditions } from "../lib/conditions";
import { categoryNote, deviceSubtitle, displayName, statusNote } from "../lib/devices";
import { formatDriverDate, formatHex32, formatTimestampDate, middleTruncate, yesNo } from "../lib/format";
import type { Remote } from "../lib/remote";
import { driverOrigin, ekuName } from "../lib/status";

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
          <span className="detail-icon">
            <CategoryIcon category={device.category} setupClass={device.className} size={20} />
          </span>
          <div>
            <h1 id={titleId} ref={title} tabIndex={-1} className="detail-title">
              {displayName(device)}
            </h1>
            <p className="detail-sub">{subtitle}</p>
            <div className="detail-flags">
              <StatusBadge status={view.status} />
              {note === null ? null : <span className="detail-note">{note}</span>}
            </div>
            {conditions.length === 0 ? null : (
              <ul className="detail-conditions">
                {conditions.map((condition) => (
                  <li key={condition.kind}>
                    <ConditionMarker condition={condition} />
                  </li>
                ))}
              </ul>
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

        <Section title="Hardware ID">
          {primaryId === undefined ? (
            <p className="empty-note">Windows reported no hardware IDs for this device.</p>
          ) : (
            <>
              <HardwareIdDecoder id={primaryId} />
              <IdList title="Hardware IDs" noun="hardware ID" ids={device.hardwareIds} matched={matched} />
            </>
          )}
          <IdList title="Compatible IDs" noun="compatible ID" ids={device.compatibleIds} matched={matched} />
        </Section>

        <DriverSection driver={device.driver} device={device} />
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
          {notFound ? "Scan again" : "Try again"}
        </button>
      </div>
    </div>
  );
}

function DriverSection({ driver, device }: { driver: InstalledDriver | null; device: Device }) {
  if (driver === null) {
    return (
      <Section title="Driver">
        <p className="empty-note">No driver installed.</p>
      </Section>
    );
  }
  return (
    <Section title="Driver">
      <KeyValueList>
        <KeyValue label="Provider">
          <TextOrNone value={driver.provider} />
        </KeyValue>
        <KeyValue label="Version">
          <MonoOrNone value={driver.version} />
        </KeyValue>
        <KeyValue label="Date">{driver.date === null ? <NotReported /> : formatDriverDate(driver.date)}</KeyValue>
        <KeyValue label="INF file">
          <span className="mono">{driver.infName}</span>
          {/* An in-box signature already says "Ships with Windows" under Signature. */}
          {driver.inbox && driver.signature?.kind === "inbox" ? null : (
            <span className="kv-aside">{driverOrigin(driver.inbox)}</span>
          )}
        </KeyValue>
        <KeyValue label="INF section">
          <MonoOrNone value={driver.infSection} />
        </KeyValue>
        <KeyValue label="Description">
          <TextOrNone value={driver.description} />
        </KeyValue>
      </KeyValueList>

      <Subsection title="Signature">
        <SignatureDetails signature={driver.signature} />
      </Subsection>

      <Subsection title="Driver rank">
        {driver.rank === null ? (
          <p className="empty-note">Windows did not report a rank for this driver.</p>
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
        <KeyValue label="Type">
          <SignatureLabel kind={null} />
        </KeyValue>
      </KeyValueList>
    );
  }
  const { certSha256 } = signature;
  return (
    <KeyValueList>
      {/* The subsection is titled "Signature"; its first row says which kind. */}
      <KeyValue label="Type">
        <SignatureLabel kind={signature.kind} />
      </KeyValue>
      {signature.signer === null ? null : <KeyValue label="Signer">{signature.signer}</KeyValue>}
      {signature.issuer === null ? null : <KeyValue label="Issuer">{signature.issuer}</KeyValue>}
      {certSha256 === null ? null : (
        <KeyValue label="Certificate SHA-256">
          <span className="mono kv-grow" title={certSha256}>
            {middleTruncate(certSha256)}
          </span>
          <CopyButton value={certSha256} label="the certificate SHA-256" />
        </KeyValue>
      )}
      {signature.signedAt === null ? null : (
        <KeyValue label="Timestamp">{formatTimestampDate(signature.signedAt)}</KeyValue>
      )}
      {signature.ekus.length === 0 ? null : (
        <KeyValue label="Enhanced key usage">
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

interface LocationSectionProps {
  device: Device;
  lookup(id: DeviceId): DeviceView | undefined;
  onSelectDevice(id: DeviceId): void;
}

function LocationSection({ device, lookup, onSelectDevice }: LocationSectionProps) {
  const parent = device.parent === null ? undefined : lookup(device.parent);
  return (
    <Section title="Location">
      <KeyValueList>
        <KeyValue label="Location">
          <TextOrNone value={device.location} />
        </KeyValue>
        <KeyValue label="Parent">
          {device.parent === null ? (
            <span className="kv-none">None</span>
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
        <KeyValue label="Device instance ID">
          <span className="mono kv-grow">
            <MachineText text={device.id} />
          </span>
          <CopyButton value={device.id} label="the device instance ID" />
        </KeyValue>
        <KeyValue label="Class GUID">
          <MonoOrNone value={device.classGuid} />
        </KeyValue>
      </KeyValueList>
    </Section>
  );
}

function StateSection({ state }: { state: DevNodeState }) {
  return (
    <Section title="State">
      <KeyValueList>
        <KeyValue label="Connected">{yesNo(state.present)}</KeyValue>
        <KeyValue label="Started">{yesNo(state.started)}</KeyValue>
        <KeyValue label="Disabled">{yesNo(state.disabled)}</KeyValue>
        <KeyValue label="Hidden by Device Manager">{yesNo(state.hidden)}</KeyValue>
        <KeyValue label="Problem">{state.problem === null ? "None" : describeProblem(state.problem)}</KeyValue>
        {state.problemStatus === null ? null : (
          <KeyValue label="Problem status">
            <span className="mono">{formatHex32(state.problemStatus)}</span>
          </KeyValue>
        )}
      </KeyValueList>
    </Section>
  );
}
