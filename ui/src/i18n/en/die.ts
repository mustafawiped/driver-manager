// English text: the die, the PC drawn as a map of its devices. See ./index.ts.
import { formatCount } from "../locale";
import { count } from "./util";

export const die = {
  label: (n: number) => `Map of the ${count(n, "device")} in this PC. The list holds the same devices.`,
  hint: "Each block is a device. Click to open it, drag to turn the die.",
  pcDetails: "PC details",
  updates: (n: number) => count(n, "update"),
  missing: (n: number) => count(n, "missing driver"),
  /** After a search: how many devices have the newest driver. */
  current: (n: number, total: number) => `${formatCount(n)} of ${count(total, "device")} up to date.`,
  unchecked: (total: number) => `${count(total, "device")}.`,
  failed: (n: number) => `${count(n, "driver")} failed to start`,
} as const;
