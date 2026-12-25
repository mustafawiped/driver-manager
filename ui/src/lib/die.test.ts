import { describe, expect, it } from "vitest";
import { cellAt, dieTone, layoutDie, lensFor, project, seedOf, squarify, unproject, wholeDie } from "./die";
import { groupDevices } from "./devices";
import { state, view } from "./testing";

describe("squarify", () => {
  it("fills the area in proportion to the weights, in input order", () => {
    const rects = squarify([1, 6, 3], { x: 10, y: 20, w: 100, h: 50 });
    const areas = rects.map((r) => r.w * r.h);
    expect(areas[0]).toBeCloseTo(500);
    expect(areas[1]).toBeCloseTo(3000);
    expect(areas[2]).toBeCloseTo(1500);
    for (const r of rects) {
      expect(r.x).toBeGreaterThanOrEqual(10);
      expect(r.x + r.w).toBeLessThanOrEqual(110.001);
      expect(r.y + r.h).toBeLessThanOrEqual(70.001);
    }
  });

  it("handles no weights and no room", () => {
    expect(squarify([], { x: 0, y: 0, w: 10, h: 10 })).toEqual([]);
    expect(squarify([1], { x: 0, y: 0, w: 0, h: 10 })[0]?.w).toBe(0);
  });
});

describe("dieTone", () => {
  it("puts a failing driver before everything else", () => {
    expect(dieTone(view({ state: state({ problem: 10 }) }, { status: "updateAvailable", check: "complete" }))).toBe("fault");
    expect(dieTone(view({}, { status: "missingDriver" }))).toBe("fault");
  });
  it("follows the search", () => {
    expect(dieTone(view())).toBe("idle");
    expect(dieTone(view({}, { check: "notCheckedYet" }))).toBe("pending");
    expect(dieTone(view({}, { check: "complete", status: "upToDate" }))).toBe("settled");
    expect(dieTone(view({}, { check: "complete", status: "updateAvailable" }))).toBe("update");
  });
});

describe("layoutDie", () => {
  const views = Array.from({ length: 40 }, (_, i) => view({ name: `D${i}`, className: `C${i % 7}` }));
  const die = layoutDie(groupDevices(views), 800, 340);

  it("gives every device one block that does not overlap another", () => {
    expect(die.cells).toHaveLength(40);
    expect(die.regions).toHaveLength(7);
    for (const c of die.cells) {
      expect(c.w).toBeGreaterThan(0);
      expect(cellAt(die.cells, c.x + c.w / 2, c.y + c.h / 2)?.id).toBe(c.id);
    }
  });

  it("is the same for the same devices", () => {
    expect(layoutDie(groupDevices([...views].reverse()), 800, 340)).toEqual(die);
  });
});

describe("the camera", () => {
  const die = { width: 1180, height: 740, cells: [], regions: [] };

  it("finds the point under a pixel again", () => {
    const lens = lensFor({ x: 400, y: 300, z: 12, span: 700, pitch: 0.7, yaw: -0.4 }, 900);
    for (const [x, y, z] of [[400, 300, 12], [150, 500, 0], [800, 90, 40]] as const) {
      const p = project(lens, x, y, z);
      const back = unproject(lens, p.x, p.y, z);
      expect(back.x).toBeCloseTo(x, 6);
      expect(back.y).toBeCloseTo(y, 6);
    }
  });

  it("fits the whole die into wide and tall areas", () => {
    for (const [w, h] of [[900, 500], [300, 700]] as const) {
      const lens = lensFor(wholeDie(die, w, h, 0.65, -0.4), w);
      for (const [x, y] of [[0, 0], [1180, 0], [0, 740], [1180, 740]] as const) {
        const p = project(lens, x, y, 0);
        expect(Math.abs(p.x)).toBeLessThan(w / 2 + 2);
        expect(Math.abs(p.y)).toBeLessThan(h / 2 + 2);
      }
    }
  });
});

it("seeds stay in 0..1", () => {
  for (const s of ["", "a", "PCI\\VEN_8086"]) expect(seedOf(s)).toBeLessThan(1);
});
