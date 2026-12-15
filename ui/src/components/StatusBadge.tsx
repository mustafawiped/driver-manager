import { CircleArrowUp, CircleCheck, CircleDashed, CircleExclamationPoint, CircleMinus, type LucideIcon } from "lucide-react";
import type { DeviceStatus } from "../bindings/DeviceStatus";
import { STATUS_META } from "../lib/status";

const ICONS: Readonly<Record<DeviceStatus, LucideIcon>> = {
  upToDate: CircleCheck,
  updateAvailable: CircleArrowUp,
  missingDriver: CircleExclamationPoint,
  noDriverNeeded: CircleMinus,
  unknown: CircleDashed,
};

/** Id of the hidden text that describes a status, for `aria-describedby` on list rows. */
export function statusDescriptionId(status: DeviceStatus): string | undefined {
  return STATUS_META[status].description === null ? undefined : `status-description-${status}`;
}

/** The hidden descriptions `statusDescriptionId` points to. Render once. */
export function StatusDescriptions() {
  return (
    <div hidden>
      {(Object.keys(STATUS_META) as DeviceStatus[]).map((status) => {
        const description = STATUS_META[status].description;
        return description === null ? null : (
          <p key={status} id={statusDescriptionId(status)}>
            {description}
          </p>
        );
      })}
    </div>
  );
}

/**
 * Text and icon on a tinted pill. The neutral "Unknown" badge is deliberately quiet. `label`
 * replaces the status's own words where the detail has room for more (`statusLabel`).
 */
export function StatusBadge({ status, label }: { status: DeviceStatus; label?: string }) {
  const meta = STATUS_META[status];
  const Icon = ICONS[status];
  return (
    <span className={`badge tone-${meta.tone}`} title={meta.description ?? undefined}>
      <Icon size={14} />
      {label ?? meta.label}
    </span>
  );
}
