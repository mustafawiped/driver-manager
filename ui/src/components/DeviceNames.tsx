import type { DeviceId } from "../bindings/DeviceId";
import { tr } from "../i18n";
import { MachineText } from "./MachineText";

interface DeviceNamesProps {
  ids: readonly DeviceId[];
  /** The device's name in the current inventory; `null` when it is not listed. */
  deviceName(id: DeviceId): string | null;
}

/**
 * Devices a plan or job names, by name. A device the inventory does not list (it left, or
 * the list is older than the plan) is shown by its instance ID.
 */
export function DeviceNames({ ids, deviceName }: DeviceNamesProps) {
  if (ids.length === 0) return <span className="kv-none">{tr.devices.none}</span>;
  return (
    <ul className="kv-list">
      {ids.map((id) => {
        const name = deviceName(id);
        return (
          <li key={id}>
            {name === null ? (
              <span className="mono">
                <MachineText text={id} />
              </span>
            ) : (
              <span title={id}>{name}</span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
