import type { DeviceView } from "../bindings/DeviceView";
import type { SystemInfo } from "../bindings/SystemInfo";
import { tr } from "../i18n";
import { CONDITION_LABELS } from "../lib/conditions";
import { dieTone } from "../lib/die";
import { STATUS_META } from "../lib/status";
import { pcModel } from "../lib/system";
import { currentCount } from "../lib/updates";

interface HomePlateProps {
  system: SystemInfo | null;
  /** `null` while Windows is read, or when that failed. */
  devices: readonly DeviceView[] | null;
  /** A search runs: how many are current is not known yet. */
  searching: boolean;
  onShowSystem(): void;
  /** Lists only the matching devices. */
  onFilter(query: string): void;
}

/** Under the die: whose PC it is, and the key to its marked blocks, each a way to list them. */
export function HomePlate({ system, devices, searching, onShowSystem, onFilter }: HomePlateProps) {
  const updates = devices?.filter((v) => v.status === "updateAvailable").length ?? 0;
  const missing = devices?.filter((v) => v.status === "missingDriver").length ?? 0;
  const failed = (devices?.filter((v) => dieTone(v) === "fault").length ?? 0) - missing;
  const current = searching ? 0 : currentCount(devices ?? []);
  const model = system === null ? null : pcModel(system).title;
  const keys = [
    { count: updates, text: tr.die.updates(updates), mark: "is-update", query: STATUS_META.updateAvailable.label },
    { count: missing, text: tr.die.missing(missing), mark: "is-fault", query: STATUS_META.missingDriver.label },
    { count: failed, text: tr.die.failed(failed), mark: "is-fault", query: CONDITION_LABELS.failed },
  ].filter((k) => k.count > 0);
  return (
    <div className="plate">
      <h2 className="plate-name">{model ?? tr.common.thisPc}</h2>
      <p className="plate-sub">
        {system?.manufacturer ? <span>{system.manufacturer}</span> : null}
        <button type="button" className="link-button" data-action="system" onClick={onShowSystem}>
          {tr.die.pcDetails}
        </button>
      </p>
      {devices === null || devices.length === 0 ? null : (
        <p className="plate-count num">
          {current > 0 ? tr.die.current(current, devices.length) : tr.die.unchecked(devices.length)}
        </p>
      )}
      {keys.length === 0 ? (
        devices === null || devices.length === 0 ? null : <p className="plate-hint">{tr.die.hint}</p>
      ) : (
        <ul className="plate-keys">
          {keys.map((k) => (
            <li key={k.query}>
              <button type="button" className="plate-key" title={tr.devices.showOnlyThese} onClick={() => onFilter(k.query)}>
                <span className={`plate-block ${k.mark}`} aria-hidden="true" />
                {k.text}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
