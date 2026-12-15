// What "Install selected" installs: at most one candidate per device (ARCHITECTURE.md 19).
// A row's checkbox picks the device's best candidate; a candidate's checkbox in the detail
// picks that one instead. Pure functions over an immutable map.
import type { CandidateId } from "../bindings/CandidateId";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";

export type Picked = ReadonlyMap<DeviceId, CandidateId>;

export const NOTHING_PICKED: Picked = new Map();

/** A row's checkbox: on picks the best candidate, when it is installable; off drops the device. */
export function pickRow(picked: Picked, view: DeviceView, checked: boolean): Picked {
  const id = view.device.id;
  if (!checked) return dropDevice(picked, id);
  if (!pickable(view) || view.bestCandidate === null) return picked;
  const next = new Map(picked);
  next.set(id, view.bestCandidate);
  return next;
}

/** Whether a row's checkbox can pick the device's best candidate. */
function pickable(view: DeviceView): boolean {
  return view.bestCandidateInstallable && view.bestCandidate !== null;
}

/** How many of `views` a select-all would pick. */
export function pickableCount(views: readonly DeviceView[]): number {
  return views.filter(pickable).length;
}

/** "Select all": every listed device whose best candidate is installable. A device that
 * already has a pick (perhaps another candidate, chosen in the detail) keeps it. */
export function pickAll(picked: Picked, views: readonly DeviceView[]): Picked {
  const add = views.filter((v) => pickable(v) && !picked.has(v.device.id));
  if (add.length === 0) return picked;
  const next = new Map(picked);
  for (const v of add) if (v.bestCandidate !== null) next.set(v.device.id, v.bestCandidate);
  return next;
}

/** A candidate's checkbox: on replaces whatever the device had picked; off drops it if it was this one. */
export function pickCandidate(picked: Picked, device: DeviceId, candidate: CandidateId, checked: boolean): Picked {
  if (!checked) return picked.get(device) === candidate ? dropDevice(picked, device) : picked;
  if (picked.get(device) === candidate) return picked;
  const next = new Map(picked);
  next.set(device, candidate);
  return next;
}

export function dropDevice(picked: Picked, device: DeviceId): Picked {
  if (!picked.has(device)) return picked;
  const next = new Map(picked);
  next.delete(device);
  return next;
}

/** Without the candidates a job has taken care of. */
export function dropCandidates(picked: Picked, candidates: readonly CandidateId[]): Picked {
  if (![...picked.values()].some((c) => candidates.includes(c))) return picked;
  return new Map([...picked].filter(([, c]) => !candidates.includes(c)));
}

/** Only devices that are still listed. */
export function keepListed(picked: Picked, views: readonly DeviceView[]): Picked {
  const listed = new Set(views.map((v) => v.device.id));
  if ([...picked.keys()].every((id) => listed.has(id))) return picked;
  return new Map([...picked].filter(([id]) => listed.has(id)));
}

/** The candidates for `plan_install`, in the list's order of devices. */
export function pickedCandidates(picked: Picked, views: readonly DeviceView[]): CandidateId[] {
  const ordered: CandidateId[] = [];
  for (const v of views) {
    const c = picked.get(v.device.id);
    if (c !== undefined) ordered.push(c);
  }
  for (const [id, c] of picked) if (!views.some((v) => v.device.id === id)) ordered.push(c);
  return ordered;
}
