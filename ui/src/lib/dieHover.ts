// The device under the pointer, shared by the list and the die without re-rendering either
// side's parents: pointing at a row lights its block, and the other way round.
import type { DeviceId } from "../bindings/DeviceId";

let current: DeviceId | null = null;
const listeners = new Set<() => void>();

export function setDieHover(id: DeviceId | null): void {
  if (id === current) return;
  current = id;
  for (const listener of listeners) listener();
}

export function getDieHover(): DeviceId | null {
  return current;
}

export function subscribeDieHover(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
