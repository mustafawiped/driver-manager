// What the Updates page lists: the devices with a newer driver, split by who can install it,
// and the devices whose driver is missing or fails. Pure functions.
import type { DeviceView } from "../bindings/DeviceView";
import { dieTone } from "./die";
import { groupDevices } from "./devices";

export interface UpdateSections {
  /** This app can install the best candidate. */
  installable: readonly DeviceView[];
  /** Only Windows Update can install it. */
  windowsUpdate: readonly DeviceView[];
  /** The driver is missing or fails, and no update was found that would fix it. */
  trouble: readonly DeviceView[];
}

/** Each device once, in the order of the device list. */
export function updateSections(views: readonly DeviceView[]): UpdateSections {
  const installable: DeviceView[] = [];
  const windowsUpdate: DeviceView[] = [];
  const trouble: DeviceView[] = [];
  for (const view of groupDevices(views).flatMap((g) => g.views)) {
    if (view.bestCandidate !== null) (view.bestCandidateInstallable ? installable : windowsUpdate).push(view);
    else if (dieTone(view) === "fault") trouble.push(view);
  }
  return { installable, windowsUpdate, trouble };
}

/** Devices whose driver a search found to be current. */
export function currentCount(views: readonly DeviceView[]): number {
  return views.filter((v) => v.status === "upToDate").length;
}
