// Keyboard movement through the visible rows of the device list.

export type NavigationKey = "ArrowDown" | "ArrowUp" | "Home" | "End";

export function isNavigationKey(key: string): key is NavigationKey {
  return key === "ArrowDown" || key === "ArrowUp" || key === "Home" || key === "End";
}

/** A group of the list as keyboard navigation sees it. */
export interface NavigationGroup<T> {
  key: string;
  collapsed: boolean;
  ids: readonly T[];
}

/** A stop for Up, Down, Home and End: a group header or a visible row. */
export type NavigationItem<T> = { kind: "group"; key: string } | { kind: "row"; id: T };

/**
 * The list as a tree reads it: each group header, then its rows unless it is collapsed.
 * Up and Down step through this, so a collapsed header stays reachable from the keyboard.
 */
export function navigationItems<T>(groups: readonly NavigationGroup<T>[]): NavigationItem<T>[] {
  return groups.flatMap((g) => [
    { kind: "group" as const, key: g.key },
    ...(g.collapsed ? [] : g.ids.map((id) => ({ kind: "row" as const, id }))),
  ]);
}

/** The item after a navigation key, from the item that has focus (`null`: from outside). */
export function moveFocus<T>(
  items: readonly NavigationItem<T>[],
  current: NavigationItem<T> | null,
  key: NavigationKey,
): NavigationItem<T> | null {
  const same = (item: NavigationItem<T>) =>
    current !== null &&
    (item.kind === "group" ? current.kind === "group" && current.key === item.key : current.kind === "row" && current.id === item.id);
  const index = items.findIndex(same);
  return moveSelection(items, index < 0 ? null : items[index] ?? null, key);
}

/**
 * The ID to select after a navigation key. When the current selection is not visible
 * (filtered out or in a collapsed group), Down starts at the top and Up at the bottom.
 */
export function moveSelection<T>(visible: readonly T[], current: T | null, key: NavigationKey): T | null {
  if (visible.length === 0) return null;
  const last = visible.length - 1;
  const index = current === null ? -1 : visible.indexOf(current);
  switch (key) {
    case "Home":
      return visible[0] ?? null;
    case "End":
      return visible[last] ?? null;
    case "ArrowDown":
      return visible[index < 0 ? 0 : Math.min(index + 1, last)] ?? null;
    case "ArrowUp":
      return visible[index < 0 ? last : Math.max(index - 1, 0)] ?? null;
  }
}
