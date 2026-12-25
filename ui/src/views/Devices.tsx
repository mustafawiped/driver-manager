import { CircleExclamationPoint, Download, HardDrive, ListFilter, SearchX } from "lucide-react";
import {
  useCallback,
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type FocusEvent,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
} from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import { DeviceGroup } from "../components/DeviceGroup";
import { FilterBox, type FilterBoxHandle } from "../components/FilterBox";
import { InventorySummary } from "../components/InventorySummary";
import { SkeletonList } from "../components/SkeletonList";
import { StateMessage } from "../components/StateMessage";
import { StatusDescriptions } from "../components/StatusBadge";
import { Switch } from "../components/Switch";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import { setDieHover } from "../lib/dieHover";
import { filterGroups, groupDevices, inventorySummary, matchesFilter, searchHasRun } from "../lib/devices";
import { isNavigationKey, moveFocus, navigationItems, type NavigationItem } from "../lib/navigation";
import type { Remote } from "../lib/remote";
import { pickableCount } from "../lib/selection";

export interface DevicesHandle {
  focusFilter(): void;
  /** Lists only the devices that match. */
  filter(query: string): void;
  /** Moves focus to the list's tab stop, else to the filter. */
  focusList(): void;
  /**
   * Makes a row visible (clears a filter that hides it, expands its group), scrolls to it
   * and makes it the list's tab stop. When the row is not listed yet (a hidden device whose
   * switch the caller has just turned on), it waits for the next device list.
   */
  revealRow(id: DeviceId): void;
}

interface DevicesProps {
  ref?: Ref<DevicesHandle>;
  /** Another page is open; this one keeps its place. */
  hidden: boolean;
  /** The scan, with only the devices the list shows (`listedViews`). */
  scan: Remote<InventorySnapshot>;
  scanning: boolean;
  /** An update search runs: the summary waits for its end (`inventorySummary`). */
  searching: boolean;
  includeNotPresent: boolean;
  onIncludeNotPresentChange(value: boolean): void;
  showHidden: boolean;
  onShowHiddenChange(value: boolean): void;
  /** Devices the last search left out are listed too. */
  showLeftOut: boolean;
  onShowLeftOutChange(value: boolean): void;
  /** Devices of the scan that the list leaves out because they are hidden. */
  hiddenCount: number;
  selectedId: DeviceId | null;
  onSelect(id: DeviceId | null): void;
  onRescan(): void;
  /** Devices picked for installation (`lib/selection`). */
  picked: ReadonlySet<DeviceId>;
  onPick(id: DeviceId, checked: boolean): void;
  onClearPicked(): void;
  /** "Select all": every listed device with an installable best candidate. */
  onPickAll(): void;
  onInstallSelected(): void;
  /** The PC is managed or read-only: the list offers no installs at all. */
  installHidden: boolean;
  /** Why installing cannot start now (a search or a job runs); `null` when it can. */
  installBlocked: string | null;
}

const NO_VIEWS: readonly DeviceView[] = [];
const NO_KEYS: ReadonlySet<string> = new Set();

function toggled<T>(set: ReadonlySet<T>, value: T): ReadonlySet<T> {
  const next = new Set(set);
  if (!next.delete(value)) next.add(value);
  return next;
}

function without<T>(set: ReadonlySet<T>, value: T): ReadonlySet<T> {
  if (!set.has(value)) return set;
  const next = new Set(set);
  next.delete(value);
  return next;
}

/**
 * The Devices page: every device of the PC, with the filter, the disconnected- and hidden-devices switches, the summary, and
 * the grouped rows.
 */
export function Devices({
  ref,
  hidden,
  scan,
  scanning,
  searching,
  includeNotPresent,
  onIncludeNotPresentChange,
  showHidden,
  onShowHiddenChange,
  showLeftOut,
  onShowLeftOutChange,
  hiddenCount,
  selectedId,
  onSelect,
  onRescan,
  picked,
  onPick,
  onClearPicked,
  onPickAll,
  onInstallSelected,
  installHidden,
  installBlocked,
}: DevicesProps) {
  const views = scan.state === "ready" ? scan.value.devices : NO_VIEWS;
  const [query, setQuery] = useState("");
  // Groups start collapsed; this holds the ones the user opened.
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(NO_KEYS);
  // While a filter is active, groups collapse separately and start open for each new query.
  const [filterCollapsed, setFilterCollapsed] = useState<{ query: string; keys: ReadonlySet<string> }>({
    query: "",
    keys: NO_KEYS,
  });
  const [focusKey, setFocusKey] = useState<string | null>(null);
  // A reveal asked for, and the device list it was asked against.
  const [revealRequest, setRevealRequest] = useState<{ id: DeviceId; views: readonly DeviceView[] } | null>(null);
  const [reveal, setReveal] = useState<{ id: DeviceId } | null>(null);

  // The switches sit behind a button, which is marked while any of them is on.
  const [optionsOpen, setOptionsOpen] = useState(false);
  const optionsOn = includeNotPresent || showHidden || showLeftOut;

  const headingId = useId();
  const optionsId = useId();
  const filter = useRef<FilterBoxHandle>(null);
  const listScroll = useRef<HTMLDivElement>(null);
  const scanAgainButton = useRef<HTMLButtonElement>(null);
  // "Scan again" in the list was pressed: put focus back in the list when the scan ends.
  const restoreFocus = useRef(false);
  const rowElements = useRef(new Map<DeviceId, HTMLButtonElement>()).current;
  const headerElements = useRef(new Map<string, HTMLButtonElement>()).current;

  const filtering = query.trim() !== "";
  const groups = useMemo(() => groupDevices(views), [views]);
  const collapsed = useMemo(
    () => new Set(groups.map((g) => g.key).filter((k) => !expanded.has(k))),
    [groups, expanded],
  );
  const collapsedKeys = filtering ? (filterCollapsed.query === query ? filterCollapsed.keys : NO_KEYS) : collapsed;

  const shown = useMemo(() => filterGroups(groups, query), [groups, query]);
  const searched = useMemo(() => searchHasRun(views), [views]);
  // The checkbox column exists only when some row can be selected for installation.
  const selectable = useMemo(
    () => !installHidden && (picked.size > 0 || views.some((v) => v.bestCandidateInstallable)),
    [views, picked, installHidden],
  );
  const selectedCount = installHidden ? 0 : picked.size;
  // Devices "Select all" would still add.
  const unpickedCount = useMemo(
    () => (installHidden ? 0 : pickableCount(views.filter((v) => !picked.has(v.device.id)))),
    [views, picked, installHidden],
  );
  const groupOf = useMemo(() => {
    const map = new Map<DeviceId, string>();
    for (const group of groups) for (const view of group.views) map.set(view.device.id, group.key);
    return map;
  }, [groups]);
  const visibleIds = useMemo(
    () => shown.flatMap((g) => (collapsedKeys.has(g.key) ? [] : g.views.map((v) => v.device.id))),
    [shown, collapsedKeys],
  );
  // Up, Down, Home and End move over the headers and the visible rows, as in a tree.
  const navItems = useMemo(
    () =>
      navigationItems(
        shown.map((g) => ({ key: g.key, collapsed: collapsedKeys.has(g.key), ids: g.views.map((v) => v.device.id) })),
      ),
    [shown, collapsedKeys],
  );
  const matchCount = useMemo(() => shown.reduce((n, g) => n + g.views.length, 0), [shown]);

  // One tab stop for the whole list: the last focused item if it is still there, else the
  // selected row, else the first row, else the first group header.
  const tabStop = useMemo(() => {
    const present = (key: string | null): key is string => {
      if (key === null) return false;
      if (key.startsWith("row:")) return visibleIds.includes(key.slice(4));
      return shown.some((g) => `group:${g.key}` === key);
    };
    if (present(focusKey)) return focusKey;
    if (selectedId !== null && visibleIds.includes(selectedId)) return `row:${selectedId}`;
    if (visibleIds[0] !== undefined) return `row:${visibleIds[0]}`;
    return shown[0] === undefined ? null : `group:${shown[0].key}`;
  }, [focusKey, selectedId, visibleIds, shown]);

  const toggle = useCallback(
    (key: string) => {
      if (filtering) {
        setFilterCollapsed((prev) => ({ query, keys: toggled(prev.query === query ? prev.keys : NO_KEYS, key) }));
      } else {
        setExpanded((prev) => toggled(prev, key));
      }
    },
    [filtering, query],
  );


  const select = useCallback((id: DeviceId) => onSelect(id), [onSelect]);
  const applyFilter = useCallback((value: string) => setQuery(value), []);

  const focusRow = useCallback(
    (id: DeviceId) => {
      const element = rowElements.get(id);
      element?.focus({ preventScroll: true });
      element?.scrollIntoView({ block: "nearest" });
    },
    [rowElements],
  );

  // A sticky header has no reliable scrollIntoView: scroll so that the place it holds in
  // the flow, the top of its group, is inside the viewport.
  const focusHeader = useCallback(
    (key: string) => {
      const header = headerElements.get(key);
      const scroller = listScroll.current;
      if (header === undefined) return;
      header.focus({ preventScroll: true });
      const group = header.closest(".group");
      if (scroller === null || group === null) return;
      const top = group.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      const bottom = top + header.offsetHeight;
      if (top < scroller.scrollTop) scroller.scrollTop = top;
      else if (bottom > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = bottom - scroller.clientHeight;
    },
    [headerElements],
  );

  const focusList = useCallback(() => {
    if (tabStop?.startsWith("row:")) focusRow(tabStop.slice(4));
    else if (tabStop?.startsWith("group:")) focusHeader(tabStop.slice(6));
    else filter.current?.focus();
  }, [tabStop, focusRow, focusHeader]);

  useImperativeHandle(
    ref,
    () => ({
      focusFilter() {
        filter.current?.focus();
      },
      filter: setQuery,
      focusList,
      revealRow(id) {
        setRevealRequest({ id, views });
      },
    }),
    [focusList, views],
  );

  // Carries out a reveal once the row is in the device list.
  useEffect(() => {
    if (revealRequest === null) return;
    const view = views.find((v) => v.device.id === revealRequest.id);
    if (view === undefined) {
      // Asked against an older list and still not listed: give up.
      if (revealRequest.views !== views) setRevealRequest(null);
      return;
    }
    const { id } = revealRequest;
    setRevealRequest(null);
    if (filtering && !matchesFilter(view, query)) setQuery("");
    const key = groupOf.get(id);
    if (key !== undefined) {
      setExpanded((prev) => (prev.has(key) ? prev : new Set(prev).add(key)));
      setFilterCollapsed((prev) => ({ query: prev.query, keys: without(prev.keys, key) }));
    }
    // The revealed row becomes the list's tab stop, so Shift+Tab and the arrows start there.
    setFocusKey(`row:${id}`);
    setReveal({ id });
  }, [revealRequest, views, filtering, query, groupOf]);

  useEffect(() => {
    if (reveal === null) return;
    rowElements.get(reveal.id)?.scrollIntoView({ block: "nearest" });
    // A group that was collapsed grows over --collapse; scroll again once it has.
    const timer = window.setTimeout(() => {
      rowElements.get(reveal.id)?.scrollIntoView({ block: "nearest" });
      setReveal(null);
    }, 200);
    return () => window.clearTimeout(timer);
  }, [reveal, rowElements]);

  // A row chosen while another page was open comes into view with this one.
  useEffect(() => {
    if (!hidden && selectedId !== null) rowElements.get(selectedId)?.scrollIntoView({ block: "nearest" });
    // Only when the page opens; while it is open the list scrolls on its own terms.
  }, [hidden]);

  // A new query starts the list at its first match, unless the selected row is still shown:
  // then the list keeps it in view.
  const lastQuery = useRef(query);
  useLayoutEffect(() => {
    if (lastQuery.current === query) return;
    lastQuery.current = query;
    const scroller = listScroll.current;
    if (scroller === null) return;
    if (selectedId !== null && visibleIds.includes(selectedId)) {
      rowElements.get(selectedId)?.scrollIntoView({ block: "nearest" });
    } else {
      scroller.scrollTop = 0;
    }
  }, [query, selectedId, visibleIds, rowElements]);

  // After "Scan again" in the list: its button goes away when the scan brings devices, so
  // focus returns to the list's tab stop (or to the button, if it is still there).
  useEffect(() => {
    if (scanning || !restoreFocus.current) return;
    restoreFocus.current = false;
    if (scanAgainButton.current !== null) scanAgainButton.current.focus();
    else focusList();
  }, [scanning, focusList]);

  const enterList = () => {
    const target = selectedId !== null && visibleIds.includes(selectedId) ? selectedId : visibleIds[0];
    if (target === undefined) return;
    if (target !== selectedId) onSelect(target);
    focusRow(target);
  };

  const onFocus = (e: FocusEvent<HTMLDivElement>) => {
    const { deviceId, groupKey } = (e.target as HTMLElement).dataset;
    if (deviceId !== undefined) setFocusKey(`row:${deviceId}`);
    else if (groupKey !== undefined) setFocusKey(`group:${groupKey}`);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement;
    const rowId = target.dataset.deviceId;
    const groupKey = target.dataset.groupKey;
    if (rowId === undefined && groupKey === undefined) return;

    if (e.key === "Escape") {
      e.preventDefault();
      onSelect(null);
      return;
    }

    if (isNavigationKey(e.key)) {
      e.preventDefault();
      const current: NavigationItem<DeviceId> =
        rowId !== undefined ? { kind: "row", id: rowId } : { kind: "group", key: groupKey ?? "" };
      const next = moveFocus(navItems, current, e.key);
      if (next?.kind === "row") {
        onSelect(next.id);
        focusRow(next.id);
      } else if (next?.kind === "group") {
        focusHeader(next.key);
      }
      return;
    }

    if (e.key === "ArrowLeft") {
      e.preventDefault();
      if (rowId !== undefined) {
        const key = groupOf.get(rowId);
        if (key !== undefined) focusHeader(key);
      } else if (groupKey !== undefined && !collapsedKeys.has(groupKey)) {
        toggle(groupKey);
      }
      return;
    }

    if (e.key === "ArrowRight" && groupKey !== undefined) {
      e.preventDefault();
      if (collapsedKeys.has(groupKey)) {
        toggle(groupKey);
      } else {
        const first = shown.find((g) => g.key === groupKey)?.views[0]?.device.id;
        if (first !== undefined) {
          onSelect(first);
          focusRow(first);
        }
      }
    }
  };

  const scanAgain = (
    <button
      ref={scanAgainButton}
      type="button"
      className="button"
      // aria-disabled keeps focus on the button while the scan runs.
      aria-disabled={scanning || undefined}
      onClick={() => {
        if (scanning) return;
        restoreFocus.current = true;
        // An error gives way to the skeleton at once: hold focus on the list meanwhile.
        if (scan.state === "error") listScroll.current?.focus();
        onRescan();
      }}
    >
      {tr.devices.scanAgain}
    </button>
  );

  // The summary describes the inventory and stays put while you filter (the match count sits
  // in the filter field) and while a rescan runs (the header says "Scanning…"), so the list
  // never jumps. An empty inventory and an error are explained by the body below; the empty
  // inventory is also announced here, unseen, because the body is not a live region.
  const emptyTitle = hiddenCount > 0 ? tr.devices.onlyHidden : tr.devices.noneReported;
  let summary: ReactNode = null;
  let quietSummary = false;
  if (scan.state === "loading") summary = tr.devices.reading;
  else if (scan.state === "ready" && views.length > 0) {
    summary = <InventorySummary sentences={inventorySummary(views, searching)} onFilter={applyFilter} />;
  } else if (scan.state === "ready") {
    summary = <span className="sr-only">{emptyTitle}</span>;
    quietSummary = true;
  }

  let body: ReactNode;
  if (scan.state === "loading") {
    body = <SkeletonList />;
  } else if (scan.state === "error") {
    body = (
      <StateMessage
        icon={CircleExclamationPoint}
        tone="problem"
        title={scan.error.message}
        detail={scan.error.detail}
        action={scanAgain}
      />
    );
  } else if (views.length === 0) {
    body = <StateMessage icon={HardDrive} title={emptyTitle} action={hiddenCount > 0 ? null : scanAgain} />;
  } else if (shown.length === 0) {
    body = (
      <StateMessage
        icon={SearchX}
        title={tr.devices.noMatch(query.trim())}
        action={
          <button
            type="button"
            className="button"
            onClick={() => {
              setQuery("");
              filter.current?.focus();
            }}
          >
            {tr.devices.clearFilter}
          </button>
        }
      />
    );
  } else {
    const selectedGroup = selectedId === null ? undefined : groupOf.get(selectedId);
    const stopGroup =
      tabStop === null ? undefined : tabStop.startsWith("group:") ? tabStop.slice(6) : groupOf.get(tabStop.slice(4));
    body = (
      <ul className={cx("groups", selectable && "has-selectable")}>
        {shown.map((group) => (
          <DeviceGroup
            key={group.key}
            group={group}
            collapsed={collapsedKeys.has(group.key)}
            onToggle={toggle}
            selectedId={group.key === selectedGroup ? selectedId : null}
            tabStop={group.key === stopGroup ? tabStop : null}
            checked={picked}
            pickable={!installHidden}
            searched={searched}
            onSelect={select}
            onCheck={onPick}
            rowElements={rowElements}
            headerElements={headerElements}
          />
        ))}
      </ul>
    );
  }

  return (
    <section className="pane page-pane list-pane" hidden={hidden} aria-labelledby={headingId}>
      <div className="list-toolbar">
        <h1 id={headingId} className="page-title">
          {tr.devices.heading}
        </h1>
        <div className="list-find">
          <FilterBox
            ref={filter}
            value={query}
            onChange={setQuery}
            onArrowDown={enterList}
            count={scan.state === "ready" && filtering ? { shown: matchCount, total: views.length } : null}
            disabled={scan.state !== "ready" || views.length === 0}
          />
          <button
            type="button"
            className={cx("button list-options", optionsOn && "is-on")}
            aria-expanded={optionsOpen}
            aria-controls={optionsId}
            aria-label={tr.devices.viewOptions}
            title={tr.devices.viewOptions}
            onClick={() => setOptionsOpen((open) => !open)}
          >
            <ListFilter />
          </button>
        </div>
        <div id={optionsId} className="list-switches" hidden={!optionsOpen}>
          <Switch
            checked={includeNotPresent}
            onChange={onIncludeNotPresentChange}
            label={tr.devices.showDisconnected}
            disabled={scanning}
          />
          <Switch checked={showHidden} onChange={onShowHiddenChange} label={tr.devices.showHidden} disabled={scanning} />
          <Switch checked={showLeftOut} onChange={onShowLeftOutChange} label={tr.devices.showLeftOut} disabled={scanning} />
        </div>
        <p className={cx("summary", quietSummary && "is-quiet")} role="status">
          {summary}
        </p>
      </div>
      <div
        ref={listScroll}
        className="list-scroll scroll"
        tabIndex={-1}
        aria-busy={scanning}
        onKeyDown={onKeyDown}
        onFocus={onFocus}
        onPointerOver={(e) => setDieHover((e.target as HTMLElement).closest<HTMLElement>("[data-device-id]")?.dataset.deviceId ?? null)}
        onPointerLeave={() => setDieHover(null)}
      >
        {body}
      </div>
      {selectedCount === 0 ? null : (
        <footer className="page-footer">
          <div className="page-footer-text">
            <p className="page-footer-count num" role="status">
              {tr.updates.selected(selectedCount)}
            </p>
          </div>
          {unpickedCount === 0 ? null : (
            <button
              type="button"
              className="button"
              data-action="select-all"
              title={tr.devices.selectAllTitle}
              onClick={onPickAll}
            >
              {tr.devices.selectAll(unpickedCount)}
            </button>
          )}
          <button type="button" className="button" onClick={onClearPicked}>
            {tr.devices.clearSelection}
          </button>
          <button
            type="button"
            className="button button-primary"
            data-action="install-selected"
            aria-disabled={installBlocked !== null || undefined}
            title={installBlocked ?? tr.devices.installSelectedTitle}
            onClick={() => {
              if (installBlocked === null) onInstallSelected();
            }}
          >
            <Download />
            {tr.updates.install(selectedCount)}
          </button>
        </footer>
      )}
      <StatusDescriptions />
    </section>
  );
}
