import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
import {
  backupDeletable,
  currentRollback,
  deviceChoices,
  entryOutcome,
  filterLevel,
  formatLogTime,
  jobChoices,
  logQuery,
  mayHaveMore,
  newestFirst,
  restoreStatusText,
  revertedEntry,
} from "./history";
import { historyEntry } from "./testing";

const INSTALL = historyEntry();

describe("rollback availability", () => {
  it("keeps what was written with the entry while nothing later reverts it", () => {
    expect(currentRollback(INSTALL, [INSTALL])).toEqual({ state: "available" });
    const unavailable = historyEntry({ rollback: { state: "unavailable", reason: "No backup was made." } });
    expect(currentRollback(unavailable, [unavailable])).toEqual({ state: "unavailable", reason: "No backup was made." });
  });

  it("is gone once a later entry rolled the install back or deleted its backup", () => {
    const rollback = historyEntry({ id: "h-2", action: "rollback", reverts: "h-1", at: "2026-12-11T10:30:00Z" });
    const r = currentRollback(INSTALL, [INSTALL, rollback]);
    expect(r.state).toBe("unavailable");
    expect(r.state === "unavailable" ? r.reason : "").toMatch(/^11 Aralık 2026 .* tarihinde geri alındı\.$/);
    const deleted = historyEntry({ id: "h-3", action: "backupDeleted", reverts: "h-1" });
    expect(currentRollback(INSTALL, [INSTALL, deleted]).state).toBe("unavailable");
    expect(revertedEntry(rollback, [INSTALL, rollback])).toBe(INSTALL);
  });

  it("offers no rollback for a rollback or a deletion", () => {
    const rollback = historyEntry({ id: "h-2", action: "rollback", reverts: "h-1" });
    expect(currentRollback(rollback, [rollback]).state).toBe("unavailable");
  });
});

describe("backupDeletable", () => {
  it("is true for an install with a backup that no later entry deleted", () => {
    expect(backupDeletable(INSTALL, [INSTALL])).toBe(true);
    expect(backupDeletable(historyEntry({ backupDir: null }), [])).toBe(false);
    const deleted = historyEntry({ id: "h-3", action: "backupDeleted", reverts: "h-1" });
    expect(backupDeletable(INSTALL, [INSTALL, deleted])).toBe(false);
    expect(backupDeletable(deleted, [INSTALL, deleted])).toBe(false);
  });

  it("stays true after a rollback: backups are kept until the user deletes them", () => {
    const rollback = historyEntry({ id: "h-2", action: "rollback", reverts: "h-1" });
    expect(backupDeletable(INSTALL, [INSTALL, rollback])).toBe(true);
  });
});

describe("lists", () => {
  it("sorts newest first and keeps the given order for equal times", () => {
    const a = historyEntry({ id: "a", at: "2026-12-01T00:00:00Z" });
    const b = historyEntry({ id: "b", at: "2026-12-05T00:00:00Z" });
    const c = historyEntry({ id: "c", at: "2026-12-05T00:00:00Z" });
    expect(newestFirst([a, b, c]).map((e) => e.id)).toEqual(["b", "c", "a"]);
  });

  it("offers each job and device once", () => {
    const a = historyEntry({ id: "a", jobId: "j1", deviceId: "D1", deviceName: "Wi-Fi", at: "2026-12-01T00:00:00Z" });
    const b = historyEntry({ id: "b", jobId: "j1", deviceId: "D2", deviceName: "Audio", at: "2026-12-01T00:00:00Z" });
    const c = historyEntry({ id: "c", jobId: "j2", deviceId: "D1", deviceName: "Wi-Fi", at: "2026-12-02T00:00:00Z" });
    expect(jobChoices([a, b, c], null).map((x) => x.value)).toEqual(["j2", "j1"]);
    expect(jobChoices([a], "j9")[0]).toEqual({ value: "j9", label: tr.history.latestJob });
    expect(deviceChoices([a, b, c])).toEqual([
      { value: "D2", label: "Audio" },
      { value: "D1", label: "Wi-Fi" },
    ]);
  });

  it("names each outcome", () => {
    expect(entryOutcome(INSTALL)).toEqual({ label: tr.history.outcomeSucceeded, tone: "ok" });
    expect(entryOutcome(historyEntry({ outcome: { result: "cancelled" } })).label).toBe(tr.history.outcomeCancelled);
  });
});

describe("restoreStatusText", () => {
  it("says what the unprivileged app can tell", () => {
    expect(restoreStatusText({ enabled: true, lastCreated: "2026-12-12T08:00:00Z" }).note).toMatch(/12 Aralık 2026/);
    expect(restoreStatusText({ enabled: false, lastCreated: null }).value).toBe(tr.history.restoreOff);
    expect(restoreStatusText({ enabled: null, lastCreated: null })).toEqual({
      value: tr.common.unknown,
      note: tr.history.restoreUnknownNote,
    });
  });
});

describe("log", () => {
  const records = [
    { at: "2026-12-13T10:00:00Z", level: "info", message: "a", jobId: null, deviceId: null },
    { at: "2026-12-13T10:00:01Z", level: "warn", message: "b", jobId: null, deviceId: null },
    { at: "2026-12-13T10:00:02Z", level: "error", message: "c", jobId: null, deviceId: null },
  ] as const;

  it("filters by the lowest level shown", () => {
    expect(filterLevel(records, "all")).toHaveLength(3);
    expect(filterLevel(records, "warn").map((r) => r.message)).toEqual(["b", "c"]);
    expect(filterLevel(records, "error").map((r) => r.message)).toEqual(["c"]);
  });

  it("asks for one more page at a time and tells when more may exist", () => {
    expect(logQuery({ job: "j", device: null, pages: 2 })).toEqual({ job: "j", device: null, limit: 400 });
    expect(mayHaveMore({ job: null, device: null, pages: 1 }, 200)).toBe(true);
    expect(mayHaveMore({ job: null, device: null, pages: 1 }, 199)).toBe(false);
  });

  it("shows the time to the second", () => {
    expect(formatLogTime("2026-12-13T10:00:07Z", 0)).toBe("13 Aralık 2026 10:00:07");
    expect(formatLogTime("not a time", 0)).toBe("not a time");
  });
});
