import { describe, expect, it } from "vitest";
import type { SearchSummary } from "../bindings/SearchSummary";
import { tr } from "../i18n";
import { leftOutReason } from "./search";
import { INITIAL_SEARCH, runPercent, runStopped, searchReducer, type SearchState } from "./searchRun";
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
