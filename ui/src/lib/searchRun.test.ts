import { describe, expect, it } from "vitest";
import type { SearchSummary } from "../bindings/SearchSummary";
import { tr } from "../i18n";
import { leftOutReason } from "./search";
import { INITIAL_SEARCH, runPercent, runStopped, searchReducer, sourceState, sourceStateText, type SearchState } from "./searchRun";
import { view } from "./testing";

const ALL = { kind: "all", depth: "quick" } as const;

function started(): SearchState {
  return searchReducer(INITIAL_SEARCH, { type: "start", id: 1, scope: ALL, at: 0 });
}

describe("search progress", () => {
  it("follows Progress events as a percentage and ends at 100", () => {
    let s = started();
    expect(runPercent(s.run!)).toBe(0);
    s = searchReducer(s, { type: "event", id: 1, event: { kind: "progress", data: { done: 1, total: 3 } } });
    expect(runPercent(s.run!)).toBe(33);
    // An older search's event is ignored.
    const late = searchReducer(s, { type: "event", id: 0, event: { kind: "progress", data: { done: 3, total: 3 } } });
    expect(runPercent(late.run!)).toBe(33);
    const summary: SearchSummary = { sources: [], devices: [] };
    s = searchReducer(s, { type: "finished", id: 1, summary, at: 5 });
    expect(runPercent(s.run!)).toBe(100);
  });

  it("marks a stopped search, and a run whose sources were cancelled as stopped", () => {
    let s = searchReducer(started(), { type: "stopping", id: 1 });
    expect(s.run!.stopping).toBe(true);
    const report = {
      source: "microsoft-update-catalog",
      outcome: { state: "ok" },
      stopped: "cancelled",
    } as unknown as SearchSummary["sources"][number];
    s = searchReducer(s, { type: "event", id: 1, event: { kind: "sourceStarted", data: report.source } });
    s = searchReducer(s, { type: "finished", id: 1, summary: { sources: [report], devices: [] }, at: 5 });
    expect(runStopped(s.run!)).toBe(true);
    // "Stopping" after the end changes nothing.
    expect(searchReducer(s, { type: "stopping", id: 1 })).toBe(s);
  });
});

describe("leftOutReason", () => {
  const why = tr.results.check.leftOutWhy;
  it("names why a device was left out", () => {
    expect(leftOutReason(view({ id: "SWD\\MMDEVAPI\\X" }))).toBe(why.software);
    expect(leftOutReason(view({ id: "HID\\VID_046D&PID_C31C\\1" }))).toBe(why.hid);
    expect(leftOutReason(view({ id: "ROOT\\LEGACY\\0" }))).toBe(why.root);
    expect(leftOutReason(view({ id: "PCI\\X\\1" }, { status: "noDriverNeeded" }))).toBe(why.noDriverNeeded);
    expect(leftOutReason(view({ id: "PCI\\X\\1" }))).toBe(why.noSource);
  });
});

describe("sourceStateText", () => {
  const report = (planned: number, complete: number, partial: number, tooMany: number) =>
    ({
      source: "microsoft-update-catalog",
      outcome: { state: "ok" },
      stopped: null,
      devicesPlanned: planned,
      devicesComplete: complete,
      devicesPartial: partial,
      devicesFailed: 0,
      devicesNotReached: 0,
      devicesTooManyResults: tooMany,
    }) as unknown as SearchSummary["sources"][number];
  const text = (r: SearchSummary["sources"][number]) => sourceStateText({ id: r.source, report: r }, "finished");

  it("calls devices over the Catalog's cap done, and says only their newest results were read", () => {
    expect(text(report(97, 97, 0, 16))).toBe(tr.search.doneNewestOnly(97, 16));
    expect(text(report(97, 97, 0, 0))).toBe(tr.search.doneFor(97));
    // Another source with a partly checked device is incomplete.
    expect(text({ ...report(97, 96, 1, 0), source: "windows-update" })).toBe(tr.search.incompleteFor(1));
  });

  it("calls the Catalog done whatever happened to it, in any depth", () => {
    const short = { ...report(40, 17, 1, 0), stopped: "outOfTime", devicesNotReached: 22 } as typeof report extends (...a: never[]) => infer R ? R : never;
    const progress = { id: short.source, report: short };
    expect(sourceState(progress, "finished", ALL)).toBe("done");
    expect(sourceState(progress, "finished", { kind: "all", depth: "detailed" })).toBe("done");
    const failed = { ...short, outcome: { state: "failed", detail: { message: "x" } } } as unknown as typeof short;
    expect(sourceState({ ...progress, report: failed }, "finished", ALL)).toBe("done");
  });

  it("drops skipped sources from the run", () => {
    let s = started();
    const skipped = { ...report(0, 0, 0, 0), source: "dell", outcome: { state: "skipped", detail: "not this PC" } } as unknown as SearchSummary["sources"][number];
    s = searchReducer(s, { type: "event", id: 1, event: { kind: "sourceStarted", data: "dell" } } as never);
    s = searchReducer(s, { type: "event", id: 1, event: { kind: "sourceFinished", data: skipped } } as never);
    expect(s.run?.sources).toEqual([]);
  });
});
