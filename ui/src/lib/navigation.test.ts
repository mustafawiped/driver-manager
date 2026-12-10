import { describe, expect, it } from "vitest";
import { isNavigationKey, moveFocus, moveSelection, navigationItems } from "./navigation";

const rows = ["a", "b", "c"];

describe("moveFocus", () => {
  const items = navigationItems([
    { key: "display", collapsed: false, ids: ["gpu"] },
    { key: "net", collapsed: true, ids: ["wifi", "lan"] },
    { key: "audio", collapsed: false, ids: ["speaker", "mic"] },
  ]);
  const row = (id: string) => ({ kind: "row" as const, id });
  const group = (key: string) => ({ kind: "group" as const, key });

  it("lists each header, then its rows unless the group is collapsed", () => {
    expect(items).toEqual([group("display"), row("gpu"), group("net"), group("audio"), row("speaker"), row("mic")]);
  });

  it("reaches a collapsed group's header with Up and Down", () => {
    expect(moveFocus(items, group("audio"), "ArrowUp")).toEqual(group("net"));
    expect(moveFocus(items, row("gpu"), "ArrowDown")).toEqual(group("net"));
    expect(moveFocus(items, group("net"), "ArrowDown")).toEqual(group("audio"));
    expect(moveFocus(items, row("speaker"), "ArrowUp")).toEqual(group("audio"));
  });

  it("goes to the first header and the last row with Home and End", () => {
    expect(moveFocus(items, row("speaker"), "Home")).toEqual(group("display"));
    expect(moveFocus(items, group("net"), "End")).toEqual(row("mic"));
  });

  it("enters from outside at the top or the bottom", () => {
    expect(moveFocus(items, null, "ArrowDown")).toEqual(group("display"));
    expect(moveFocus(items, row("gone"), "ArrowUp")).toEqual(row("mic"));
  });
});

describe("moveSelection", () => {
  it("moves one row and stops at the ends", () => {
    expect(moveSelection(rows, "a", "ArrowDown")).toBe("b");
    expect(moveSelection(rows, "c", "ArrowDown")).toBe("c");
    expect(moveSelection(rows, "b", "ArrowUp")).toBe("a");
    expect(moveSelection(rows, "a", "ArrowUp")).toBe("a");
  });

  it("jumps with Home and End", () => {
    expect(moveSelection(rows, "b", "Home")).toBe("a");
    expect(moveSelection(rows, "b", "End")).toBe("c");
  });

  it("enters the list from outside it", () => {
    expect(moveSelection(rows, null, "ArrowDown")).toBe("a");
    expect(moveSelection(rows, "hidden", "ArrowDown")).toBe("a");
    expect(moveSelection(rows, "hidden", "ArrowUp")).toBe("c");
  });

  it("selects nothing in an empty list", () => {
    expect(moveSelection([], "a", "ArrowDown")).toBeNull();
  });

  it("recognises only the navigation keys", () => {
    expect(["ArrowDown", "ArrowUp", "Home", "End"].every(isNavigationKey)).toBe(true);
    expect(isNavigationKey("Enter")).toBe(false);
  });
});
