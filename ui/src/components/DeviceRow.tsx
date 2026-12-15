import { memo, useCallback } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import { tr } from "../i18n";
import { deviceConditions } from "../lib/conditions";
import { displayName, splitNameSuffix } from "../lib/devices";
import { cx } from "../lib/cx";
import { CHECK_META, DRIVER_WARNING_META, WINDOWS_UPDATE_ONLY, bestIsWindowsUpdateOnly, leftOutReason } from "../lib/search";
import { driverOrigin } from "../lib/status";
import { shortProviderName } from "../lib/vendors";
import { ConditionIcon, conditionTone } from "./ConditionMarker";
import { StatusBadge, statusDescriptionId } from "./StatusBadge";

export interface DeviceRowProps {
  view: DeviceView;
  selected: boolean;
  /** The row is the list's single tab stop. */
  tabbable: boolean;
  checked: boolean;
  /** Installs are offered on this PC (not managed, not read-only). */
  pickable: boolean;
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
  if (driver === null) return <span className="row-driver">{tr.devices.noDriverInstalled}</span>;
  const provider = driver.provider?.trim() ? driver.provider : null;
  const short = provider === null ? null : shortProviderName(provider);
  // D31: a generic class driver and Basic Display are named for what they are, never as a
  // device's own driver; the detail panel has the full wording.
  const kind =
    driver.inbox === "generic"
      ? tr.devices.builtInClassDriver
      : driver.inbox === "basicDisplay"
        ? tr.devices.basicDisplayDriver
        : null;
  return (
    <span className="row-driver">
      {kind !== null ? (
        <span className="row-provider" title={driverOrigin(driver.inbox)}>
          {kind}
        </span>
      ) : provider === null ? (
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
  pickable,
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
  const badge = view.status === "unknown" && (!searched || view.check === "catalogPending") ? null : view.status;
  // An "Unknown" badge says why it is unknown (CHECK_META's row label); other
  // badges keep their words and the check state goes on the meta line.
  // A device left out of the search says so, with the reason in its tooltip, even when its
  // badge already says it needs no driver.
  const check = view.status === "noDriverNeeded" && view.check !== "leftOut" ? null : CHECK_META[view.check].label;
  const checkOnBadge = check !== null && view.status === "unknown";
  const windowsUpdateOnly = bestIsWindowsUpdateOnly(view);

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
      {/* A checkbox picks the best candidate for installation, only when it is installable
          (10.5); a Windows-Update-only best candidate gets none. A device whose candidate was
          picked in the detail keeps its tick here, so it can be unticked from the list. */}
      {pickable && (view.bestCandidateInstallable || checked) ? (
        <input
          type="checkbox"
          className="row-check"
          aria-label={tr.devices.selectUpdate(name)}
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
            {check === null || checkOnBadge ? null : (
              <span className="row-check-state" title={view.check === "leftOut" ? leftOutReason(view) : undefined}>
                {check}
              </span>
            )}
            {windowsUpdateOnly ? <span className="row-note">{WINDOWS_UPDATE_ONLY}</span> : null}
            {/* D29: a note, not an alarm; the full sentence is in the tooltip and the detail. */}
            {view.driverWarnings.map((w) => (
              <span key={w} className="row-note" title={DRIVER_WARNING_META[w].text}>
                {DRIVER_WARNING_META[w].label}
              </span>
            ))}
            <DriverLine driver={device.driver} />
          </span>
        </span>
        {badge === null ? null : <StatusBadge status={badge} label={checkOnBadge ? check : undefined} />}
      </button>
    </li>
  );
});
