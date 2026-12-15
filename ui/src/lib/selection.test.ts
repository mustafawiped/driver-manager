import { describe, expect, it } from "vitest";
import {
  NOTHING_PICKED,
  dropCandidates,
  keepListed,
  pickAll,
  pickCandidate,
  pickRow,
  pickableCount,
  pickedCandidates,
} from "./selection";
import { view } from "./testing";

const A = view({ id: "A" }, { bestCandidate: "a-best", bestCandidateInstallable: true });
const B = view({ id: "B" }, { bestCandidate: "b-best", bestCandidateInstallable: true });
const WU_ONLY = view({ id: "W" }, { bestCandidate: "w-best", bestCandidateInstallable: false });

describe("selection", () => {
  it("picks a row's best candidate only when it is installable", () => {
    const picked = pickRow(NOTHING_PICKED, A, true);
    expect([...picked]).toEqual([["A", "a-best"]]);
    expect(pickRow(picked, WU_ONLY, true)).toBe(picked);
    expect(pickRow(picked, A, false).size).toBe(0);
  });

  it("keeps one candidate per device: a candidate's checkbox replaces the row's pick", () => {
    let picked = pickRow(NOTHING_PICKED, A, true);
    picked = pickCandidate(picked, "A", "a-other", true);
    expect(picked.get("A")).toBe("a-other");
    expect(pickCandidate(picked, "A", "a-best", false)).toBe(picked);
    expect(pickCandidate(picked, "A", "a-other", false).size).toBe(0);
  });

  it("lists the candidates in the list's order and drops what a job took care of", () => {
    let picked = pickRow(NOTHING_PICKED, B, true);
    picked = pickRow(picked, A, true);
    expect(pickedCandidates(picked, [A, B])).toEqual(["a-best", "b-best"]);
    expect([...dropCandidates(picked, ["a-best"]).keys()]).toEqual(["B"]);
    expect(dropCandidates(picked, ["zzz"])).toBe(picked);
  });

  it("forgets devices that are no longer listed", () => {
    const picked = pickRow(pickRow(NOTHING_PICKED, A, true), B, true);
    expect([...keepListed(picked, [B]).keys()]).toEqual(["B"]);
    expect(keepListed(picked, [A, B])).toBe(picked);
  });

  it("picks every installable best candidate at once, keeping a device's own pick", () => {
    const own = pickCandidate(NOTHING_PICKED, "B", "b-other", true);
    const all = pickAll(own, [A, B, WU_ONLY]);
    expect([...all].sort()).toEqual([
      ["A", "a-best"],
      ["B", "b-other"],
    ]);
    expect(pickAll(all, [A, B, WU_ONLY])).toBe(all);
  });

  it("counts the devices a select-all would pick", () => {
    expect(pickableCount([A, B, WU_ONLY])).toBe(2);
    expect(pickableCount([WU_ONLY])).toBe(0);
  });
});
