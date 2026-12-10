import { memo, useCallback } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import { deviceConditions } from "../lib/conditions";
import { displayName, splitNameSuffix } from "../lib/devices";
import { cx } from "../lib/cx";
import { shortProviderName } from "../lib/vendors";
import { ConditionIcon, conditionTone } from "./ConditionMarker";
import { StatusBadge, statusDescriptionId } from "./StatusBadge";

export interface DeviceRowProps {
  view: DeviceView;
  selected: boolean;
  /** The row is the list's single tab stop. */
  tabbable: boolean;
  checked: boolean;
  /**
   * An update search has run. Until then every "Unknown" badge says the same thing, so
   * rows leave it out and the summary says it once.
   */
  searched: boolean;
  onSelect(id: DeviceId): void;
  onCheck(id: DeviceId, checked: boolean): void;
  /** Row buttons by device, for keyboard movement. */
  rowElements: Map<DeviceId, HTMLButtonElement>;
}

/**
 * The driver's provider and version as siblings: when the line runs out of room the
 * provider gives way and the version stays whole.
 */
function DriverLine({ driver }: { driver: InstalledDriver | null }) {
  if (driver === null) return <span className="row-driver">No driver installed</span>;
  const provider = driver.provider?.trim() ? driver.provider : null;
  const short = provider === null ? null : shortProviderName(provider);
  return (
    <span className="row-driver">
      {provider === null ? (
        <span className="row-provider mono">{driver.infName}</span>
      ) : (
        <span className="row-provider" title={short === provider ? undefined : provider}>
          {short}
        </span>
      )}
      {driver.version === null ? null : <span className="row-version mono">{driver.version}</span>}
    </span>
  );
}

/** Two lines: the name, then condition labels and the driver's provider and version. */
export const DeviceRow = memo(function DeviceRow({
  view,
  selected,
  tabbable,
  checked,
  searched,
  onSelect,
  onCheck,
  rowElements,
}: DeviceRowProps) {
  const { device } = view;
  const name = displayName(device);
  const { head, tail } = splitNameSuffix(name);
  const conditions = deviceConditions(device.state);
  const first = conditions[0];
  const badge = view.status === "unknown" && !searched ? null : view.status;

  const register = useCallback(
    (element: HTMLButtonElement | null) => {
      if (element === null) return;
      rowElements.set(device.id, element);
      return () => {
        rowElements.delete(device.id);
      };
    },
    [rowElements, device.id],
  );

  return (
    <li className={cx("row-item", !device.state.present && "is-disconnected")}>
      {/* Phase 3: a checkbox picks the best candidate for installation. Never true in Phase 2. */}
      {view.bestCandidateInstallable ? (
        <input
          type="checkbox"
          className="row-check"
          aria-label={`Select the update for ${name}`}
          checked={checked}
          onChange={(e) => onCheck(device.id, e.target.checked)}
        />
      ) : null}
      <button
        ref={register}
        type="button"
        className="row"
        data-device-id={device.id}
        aria-current={selected ? "true" : undefined}
        aria-describedby={badge === null ? undefined : statusDescriptionId(badge)}
        tabIndex={tabbable ? 0 : -1}
        onClick={() => onSelect(device.id)}
      >
        <span className={cx("row-gutter", first !== undefined && `tone-${conditionTone(first.kind)}`)}>
          {first === undefined ? null : <ConditionIcon kind={first.kind} />}
        </span>
        <span className="row-text">
          <span className="row-name" title={name}>
            {tail === null ? (
              <span className="row-name-head">{name}</span>
            ) : (
              <>
                <span className="row-name-head">{head}</span> <span className="row-name-tail">{tail}</span>
              </>
            )}
          </span>
          <span className="row-meta">
            {conditions.map((condition) => (
              <span key={condition.kind} className={`row-condition tone-${conditionTone(condition.kind)}`}>
                {condition.label}
              </span>
            ))}
            <DriverLine driver={device.driver} />
          </span>
        </span>
        {badge === null ? null : <StatusBadge status={badge} />}
      </button>
    </li>
  );
});
