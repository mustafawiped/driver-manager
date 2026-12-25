// Remove driver and Reinstall driver on a device's installed driver (ARCHITECTURE.md 12.7):
// what the app already knows will be refused. The backend checks all of this again, and the
// helper once more. Pure functions.
import type { Device } from "../bindings/Device";
import { tr } from "../i18n";

/** A package someone installed (`oemN.inf`), not a driver that ships with Windows. */
export function isThirdPartyInf(infName: string): boolean {
  return /^oem\d+\.inf$/i.test(infName);
}

function refusal(device: Device): string | null {
  if (!device.state.present) return tr.detail.refusedNotPresent;
  if (device.category === "firmware") return tr.detail.refusedFirmware;
  return null;
}

/** Why the device's driver can never be removed; `null` when a removal can be planned. */
export function removeRefusal(device: Device): string | null {
  if (device.driver === null) return tr.detail.noDriver;
  return refusal(device) ?? (isThirdPartyInf(device.driver.infName) ? null : tr.detail.refusedInbox);
}

/** Why the device's driver can never be reinstalled; `null` when that can be planned. */
export function reinstallRefusal(device: Device): string | null {
  if (device.driver === null) return tr.detail.noDriver;
  // Windows finds the driver to install again by its version and date.
  const known = device.driver.version !== null && device.driver.date !== null;
  return refusal(device) ?? (known ? null : tr.detail.refusedNoVersion);
}
