import { describe, expect, it } from "vitest";
import type { DeviceView } from "../bindings/DeviceView";
import { view } from "./testing";
import { currentCount, updateSections } from "./updates";

const names = (views: readonly DeviceView[]) => views.map((v) => v.device.name);

describe("updateSections", () => {
  const views = [
    view({ name: "wu" }, { status: "updateAvailable", check: "complete", bestCandidate: "c1" }),
    view({ name: "ours" }, { status: "updateAvailable", check: "complete", bestCandidate: "c2", bestCandidateInstallable: true }),
    view({ name: "missing" }, { status: "missingDriver", check: "complete" }),
    view({ name: "fixable" }, { status: "missingDriver", check: "complete", bestCandidate: "c3", bestCandidateInstallable: true }),
    view({ name: "current" }, { status: "upToDate", check: "complete" }),
    view({ name: "open" }, { status: "unknown", check: "notSearched" }),
  ];

  it("puts each device in the section of what can be done about it, and only there", () => {
    const sections = updateSections(views);
    expect([...names(sections.installable)].sort()).toEqual(["fixable", "ours"]);
    expect(names(sections.windowsUpdate)).toEqual(["wu"]);
    expect(names(sections.trouble)).toEqual(["missing"]);
  });

  it("lists a missing driver before any search", () => {
    expect(names(updateSections([view({ name: "m" }, { status: "missingDriver" })]).trouble)).toEqual(["m"]);
  });

  it("counts a device as current only when the search says so", () => {
    expect(currentCount(views)).toBe(1);
  });
});
