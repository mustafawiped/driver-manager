// The die: the inventory drawn as an annotated die shot. Every setup class is a region and
// every device a block inside it. Pure geometry and colour; components/dieRenderer.ts draws it.
import type { DeviceCategory } from "../bindings/DeviceCategory";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import { isFailingDriver } from "./conditions";
import type { DeviceGroup } from "./devices";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * How brightly a block is lit. `idle`: no search yet. `pending`: a search has not reached the
 * device. `settled`: nothing to do. `update` and `fault` are the two that ask for attention;
 * they also get an outline, and the list says both in words.
 */
export type DieTone = "idle" | "pending" | "settled" | "update" | "fault";

export interface DieCell extends Rect {
  id: DeviceId;
  category: DeviceCategory;
  /** 0 to 1, stable for a device, so its pattern never changes between scans. */
  seed: number;
  tone: DieTone;
}

export interface DieRegion extends Rect {
  key: string;
  heading: string;
}

export interface Die {
  width: number;
  height: number;
  cells: readonly DieCell[];
  regions: readonly DieRegion[];
}

/** Width of the bond-pad ring around the blocks. */
export const PAD_RING = 14;
const REGION_GAP = 5;
const CELL_GAP = 1.5;

/** Film colour of each category: the blocks, and the class icons in the list, which act as the legend. */
export const FILM: Readonly<Record<DeviceCategory, readonly [number, number, number]>> = {
  display: [201, 84, 112],
  network: [38, 150, 141],
  audio: [212, 154, 48],
  storage: [70, 120, 184],
  chipset: [128, 152, 62],
  processor: [208, 106, 58],
  input: [150, 134, 172],
  bluetooth: [58, 160, 196],
  usb: [70, 158, 112],
  camera: [216, 124, 112],
  biometric: [158, 92, 142],
  printer: [184, 166, 112],
  monitor: [52, 122, 140],
  firmware: [172, 136, 52],
  software: [120, 134, 154],
  other: [142, 146, 152],
};

/** FNV-1a, scaled to 0..1. */
export function seedOf(text: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    hash ^= text.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0) / 0x1_0000_0000;
}

/**
 * Squarified treemap (Bruls, Huizing, van Wijk): splits `area` in proportion to `weights`,
 * keeping the parts close to square. The result is in the order of `weights`.
 */
export function squarify(weights: readonly number[], area: Rect): Rect[] {
  const total = weights.reduce((sum, w) => sum + w, 0);
  const out: Rect[] = weights.map(() => ({ x: area.x, y: area.y, w: 0, h: 0 }));
  if (total <= 0 || area.w <= 0 || area.h <= 0) return out;
  const scale = (area.w * area.h) / total;
  const order = weights.map((w, index) => ({ index, size: w * scale })).sort((a, b) => b.size - a.size || a.index - b.index);

  let { x, y, w, h } = area;
  let at = 0;
  while (at < order.length) {
    const side = Math.min(w, h);
    let sum = 0;
    let worst = Infinity;
    let end = at;
    const largest = order[at]?.size ?? 0;
    while (end < order.length) {
      const size = order[end]?.size ?? 0;
      const next = sum + size;
      const ratio = Math.max((side * side * largest) / (next * next), (next * next) / (side * side * size));
      if (ratio > worst) break;
      sum = next;
      worst = ratio;
      end += 1;
    }
    const thick = sum / side;
    let offset = 0;
    for (const { index, size } of order.slice(at, end)) {
      const length = size / thick;
      out[index] = w >= h ? { x, y: y + offset, w: thick, h: length } : { x: x + offset, y, w: length, h: thick };
      offset += length;
    }
    if (w >= h) {
      x += thick;
      w -= thick;
    } else {
      y += thick;
      h -= thick;
    }
    at = end;
  }
  return out;
}

function inset(r: Rect, by: number): Rect {
  return { x: r.x + by, y: r.y + by, w: Math.max(0, r.w - 2 * by), h: Math.max(0, r.h - 2 * by) };
}

export function dieTone(view: DeviceView): DieTone {
  if (view.status === "missingDriver" || isFailingDriver(view.device.state.problem)) return "fault";
  if (view.check === "notCheckedYet") return "pending";
  if (view.status === "updateAvailable") return "update";
  if (view.check === "notSearched" && view.status === "unknown") return "idle";
  return view.check === "notSearched" ? "idle" : "settled";
}

/**
 * Lays the groups out on a die. A class's area grows with its device count, but slower, so
 * twelve processor threads do not crowd out a single graphics adapter.
 */
export function layoutDie(groups: readonly DeviceGroup[], width: number, height: number): Die {
  const core = inset({ x: 0, y: 0, w: width, h: height }, PAD_RING);
  const areas = squarify(
    groups.map((g) => g.views.length ** 0.62),
    core,
  );
  const cells: DieCell[] = [];
  const regions: DieRegion[] = [];
  groups.forEach((group, i) => {
    const area = areas[i];
    if (area === undefined) return;
    const region = inset(area, REGION_GAP / 2);
    regions.push({ key: group.key, heading: group.heading, ...region });
    // Processor threads are identical, and look it; other blocks vary a little in size.
    const same = group.category === "processor";
    const rects = squarify(
      group.views.map((v) => (same ? 1 : 0.7 + 0.8 * seedOf(v.device.id))),
      region,
    );
    group.views.forEach((view, j) => {
      const rect = rects[j];
      if (rect === undefined) return;
      cells.push({
        id: view.device.id,
        category: group.category,
        seed: same ? seedOf(group.key) : seedOf(view.device.id),
        tone: dieTone(view),
        ...inset(rect, CELL_GAP / 2),
      });
    });
  });
  return { width, height, cells, regions };
}

export function cellAt(cells: readonly DieCell[], x: number, y: number): DieCell | null {
  return cells.find((c) => x >= c.x && x <= c.x + c.w && y >= c.y && y <= c.y + c.h) ?? null;
}

/** The die's own size, in its own units. Upright, like the panel it stands in; the camera fits it, not the other way round. */
export const DIE_WIDTH = 780;
export const DIE_HEIGHT = 1060;

/**
 * Where the die is seen from. `x`, `y`, `z` is the point looked at and `span` how many die
 * units fit across the free part of the window there. `pitch` tilts the die away from the
 * viewer (0 looks straight down) and `yaw` turns it on the table, both in radians.
 */
export interface Camera {
  x: number;
  y: number;
  z: number;
  span: number;
  pitch: number;
  yaw: number;
}

/** A camera with the numbers every projection needs, for one free area `width` pixels wide. */
export interface Lens {
  camera: Camera;
  /** Pixels per die unit at the point looked at. */
  scale: number;
  /** Distance of the eye from that point, in die units. */
  eye: number;
}

export function lensFor(camera: Camera, width: number): Lens {
  return { camera, scale: width / camera.span, eye: camera.span * 1.9 };
}

/** Pixels from the centre of the free area. `near` is above 1 for points closer than the centre. */
export function project({ camera: c, scale, eye }: Lens, x: number, y: number, z: number): { x: number; y: number; near: number } {
  const dx = x - c.x;
  const dy = y - c.y;
  const dz = z - c.z;
  const x1 = Math.cos(c.yaw) * dx - Math.sin(c.yaw) * dy;
  const y1 = Math.sin(c.yaw) * dx + Math.cos(c.yaw) * dy;
  const near = eye / Math.max(1, eye - (y1 * Math.sin(c.pitch) + dz * Math.cos(c.pitch)));
  return { x: x1 * near * scale, y: (y1 * Math.cos(c.pitch) - dz * Math.sin(c.pitch)) * near * scale, near };
}

/** The point at height `z` that `project` puts at these pixels. */
export function unproject({ camera: c, scale, eye }: Lens, px: number, py: number, z: number): { x: number; y: number } {
  const sx = px / scale;
  const sy = py / scale;
  const dz = z - c.z;
  const sin = Math.sin(c.pitch);
  const cos = Math.cos(c.pitch);
  const y1 = ((sy * (eye - dz * cos)) / eye + dz * sin) / (cos + (sy * sin) / eye);
  const x1 = (sx * (eye - (y1 * sin + dz * cos))) / eye;
  return { x: c.x + Math.cos(c.yaw) * x1 + Math.sin(c.yaw) * y1, y: c.y - Math.sin(c.yaw) * x1 + Math.cos(c.yaw) * y1 };
}

/** The whole die, as large as a `width` by `height` area holds it from this angle. */
export function wholeDie(die: Die, width: number, height: number, pitch: number, yaw: number): Camera {
  const camera: Camera = { x: die.width / 2, y: die.height / 2, z: 0, span: die.width * 1.3, pitch, yaw };
  for (let i = 0; i < 10; i++) {
    const lens = lensFor(camera, width);
    const at = [0, 1].flatMap((u) => [0, 1].map((v) => project(lens, u * die.width, v * die.height, 0)));
    const left = Math.min(...at.map((p) => p.x));
    const right = Math.max(...at.map((p) => p.x));
    const top = Math.min(...at.map((p) => p.y));
    const bottom = Math.max(...at.map((p) => p.y));
    const middle = unproject(lens, (left + right) / 2, (top + bottom) / 2, 0);
    camera.x = middle.x;
    camera.y = middle.y;
    camera.span *= Math.max((right - left) / width, (bottom - top) / height);
  }
  return camera;
}
