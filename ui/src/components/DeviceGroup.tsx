import { ChevronDown } from "lucide-react";
import { memo, useCallback, useId } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import type { DeviceGroup as Group } from "../lib/devices";
import { dieTone } from "../lib/die";
import { CategoryIcon } from "./CategoryIcon";
import { DeviceRow } from "./DeviceRow";

interface DeviceGroupProps {
  group: Group;
  collapsed: boolean;
  onToggle(key: string): void;
  /** The selected device, when it is in this group. */
  selectedId: DeviceId | null;
  /** The list's tab stop, when it is in this group: `group:<key>` or `row:<id>`. */
  tabStop: string | null;
  checked: ReadonlySet<DeviceId>;
  /** Rows may offer a checkbox (`DeviceRow.pickable`). */
  pickable: boolean;
  /** An update search has run; see `DeviceRow`. */
  searched: boolean;
  onSelect(id: DeviceId): void;
  onCheck(id: DeviceId, checked: boolean): void;
  rowElements: Map<DeviceId, HTMLButtonElement>;
  headerElements: Map<string, HTMLButtonElement>;
}

/**
 * A setup class: a sticky header that collapses the group, then its rows. The header's icon
 * sits in the column of the rows' condition icons and its heading on the names' left edge;
 * the count and the chevron end the line.
 */
export const DeviceGroup = memo(function DeviceGroup({
  group,
  collapsed,
  onToggle,
  selectedId,
  tabStop,
  checked,
  pickable,
  searched,
  onSelect,
  onCheck,
  rowElements,
  headerElements,
}: DeviceGroupProps) {
  const bodyId = useId();
  const register = useCallback(
    (element: HTMLButtonElement | null) => {
      if (element === null) return;
      headerElements.set(group.key, element);
      return () => {
        headerElements.delete(group.key);
      };
    },
    [headerElements, group.key],
  );

  // What asks for attention inside, said on the header so a closed group hides nothing.
  const updates = group.views.filter((v) => v.bestCandidate !== null).length;
  const faults = group.views.filter((v) => dieTone(v) === "fault").length;

  return (
    <li className="group">
      <h3 className="group-heading">
        <button
          ref={register}
          type="button"
          className="group-toggle"
          data-group-key={group.key}
          aria-expanded={!collapsed}
          aria-controls={bodyId}
          tabIndex={tabStop === `group:${group.key}` ? 0 : -1}
          onClick={() => onToggle(group.key)}
        >
          <CategoryIcon category={group.category} setupClass={group.setupClass} className="group-icon" />
          <span className="group-name">{group.heading}</span>
          <span className="group-findings num">
            {updates === 0 ? null : <span className="tone-update">{tr.die.updates(updates)}</span>}
            {faults === 0 ? null : <span className="tone-missing">{tr.devices.groupFaults(faults)}</span>}
          </span>
          <span className="group-count num">
            <span className="sr-only">, </span>
            {group.views.length}
            <span className="sr-only">{tr.devices.groupCount}</span>
          </span>
          <ChevronDown className="group-chevron" />
        </button>
      </h3>
      <div id={bodyId} className={cx("group-body", collapsed && "is-collapsed")} inert={collapsed}>
        <ul className="group-rows" aria-label={group.heading}>
          {group.views.map((view) => (
            <DeviceRow
              key={view.device.id}
              view={view}
              selected={view.device.id === selectedId}
              tabbable={tabStop === `row:${view.device.id}`}
              checked={checked.has(view.device.id)}
              pickable={pickable}
              searched={searched}
              onSelect={onSelect}
              onCheck={onCheck}
              rowElements={rowElements}
            />
          ))}
        </ul>
      </div>
    </li>
  );
});
