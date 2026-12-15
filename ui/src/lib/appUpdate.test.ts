import { describe, expect, it } from "vitest";
import type { AppError } from "../bindings/AppError";
import { NO_UPDATE, autoInstallReady, updatePercent, updateShownInStrip, withUpdateEvent, type AppUpdate } from "./appUpdate";

const info = { version: "0.1.2", currentVersion: "0.1.1", notes: null };
const error: AppError = { code: "network", message: "x", detail: null, retriable: true };

describe("app update", () => {
  it("follows the download to the install", () => {
    let s: AppUpdate = { phase: "available", info };
    s = withUpdateEvent(s, { kind: "downloading", data: { done: 50, total: 200 } });
    expect(updatePercent(s)).toBe(25);
    s = withUpdateEvent(s, { kind: "downloading", data: { done: 10, total: null } });
    expect(updatePercent(s)).toBeNull();
    s = withUpdateEvent(s, { kind: "installing" });
    expect(s.phase).toBe("installing");
    // A late download event after the install started changes nothing.
    expect(withUpdateEvent(s, { kind: "downloading", data: { done: 1, total: 2 } })).toBe(s);
  });

  it("installs automatically only when on, found, and nothing runs", () => {
    const found: AppUpdate = { phase: "available", info };
    expect(autoInstallReady(found, true, false)).toBe(true);
    expect(autoInstallReady(found, false, false)).toBe(false);
    expect(autoInstallReady(found, true, true)).toBe(false);
    expect(autoInstallReady(NO_UPDATE, true, false)).toBe(false);
  });

  it("shows found and failing installs in the strip, not checks", () => {
    expect(updateShownInStrip({ phase: "available", info })).toBe(true);
    expect(updateShownInStrip({ phase: "failed", error, info })).toBe(true);
    expect(updateShownInStrip({ phase: "failed", error, info: null })).toBe(false);
    expect(updateShownInStrip({ phase: "upToDate" })).toBe(false);
  });
});
