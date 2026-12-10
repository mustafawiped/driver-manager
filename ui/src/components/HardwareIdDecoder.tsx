import { parseHardwareId } from "../lib/hardwareId";
import { CopyButton } from "./CopyButton";
import { RegisterMap, type RegisterCell } from "./RegisterMap";

/** The device's most specific hardware ID, split into bus, vendor, device and the rest. */
export function HardwareIdDecoder({ id }: { id: string }) {
  const decoded = parseHardwareId(id);
  if (decoded === null) return null;
  const cells: RegisterCell[] = decoded.segments.map((segment, i) => ({
    key: String(i),
    value: segment.value,
    label: segment.label,
    meaning: segment.meaning,
    range: [segment.start, segment.end],
  }));
  return (
    <RegisterMap
      raw={decoded.id}
      cells={cells}
      label="Fields of the hardware ID"
      action={<CopyButton value={decoded.id} label="the hardware ID" />}
    />
  );
}
