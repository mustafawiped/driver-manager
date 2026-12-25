import { LoaderCircle, RotateCw } from "lucide-react";
import type { SearchDepth } from "../bindings/SearchDepth";
import { formatCount, tr } from "../i18n";
import { cx } from "../lib/cx";
import { AppMark } from "./AppMark";

/** The pages the header's tabs open. A job's page has no tab: its strip leads there. */
export type Tab = "updates" | "devices" | "assistant" | "history" | "settings";

interface HeaderProps {
  /** The open page; `null` while a job's progress is shown. */
  tab: Tab | null;
  onTab(tab: Tab): void;
  /** Drivers that can be updated. */
  updateCount: number;
  /** How far a check of the whole PC got, 0 to 100; `null` when none runs. */
  percent: number | null;
  /** Claude is writing a reply. */
  assistantBusy: boolean;
  /**
   * Why scanning is unavailable for a reason other than a search or a scan (a job changes
   * drivers, so the inventory is changing); `null` otherwise.
   */
  scanBlocked: string | null;
  scanning: boolean;
  onScan(): void;
  /** An update search runs. */
  searching: boolean;
  /**
   * Why Search is unavailable right now (a scan runs, a read-only PC); `null` when it is
   * available. Shown as the button's tooltip.
   */
  searchBlocked: string | null;
  /** The whole-PC check that runs; `null` when none does (none, or "Search deeper"). */
  searchingDepth: SearchDepth | null;
  onSearch(depth: SearchDepth): void;
}

const TABS: readonly { id: Tab; label: string; title?: string }[] = [
  { id: "updates", label: tr.updates.name },
  { id: "devices", label: tr.devices.heading },
  { id: "assistant", label: tr.assistant.name, title: tr.assistant.headerTitle },
  { id: "history", label: tr.app.history, title: tr.app.historyTitle },
  { id: "settings", label: tr.app.settings, title: tr.app.settingsTitle },
];

/** Where you are on the left, what acts on the PC on the right. */
export function Header({
  tab,
  onTab,
  updateCount,
  percent,
  assistantBusy,
  scanBlocked,
  scanning,
  onScan,
  searching,
  searchBlocked,
  searchingDepth,
  onSearch,
}: HeaderProps) {
  const searchUnavailable = searching || searchBlocked !== null;
  const scanUnavailable = scanning || searching || scanBlocked !== null;
  return (
    <header className="header">
      <div className="brand">
        <AppMark />
        <span className="brand-name">Driver Manager</span>
      </div>
      <nav className="header-nav">
        {TABS.map(({ id, label, title }) => (
          <button
            key={id}
            type="button"
            className="nav-item"
            data-action={id}
            aria-current={tab === id ? "page" : undefined}
            title={title}
            onClick={() => onTab(id)}
          >
            {label}
            {id === "updates" && percent !== null ? <span className="nav-count num">{tr.search.percent(percent)}</span> : null}
            {id === "updates" && percent === null && updateCount > 0 ? (
              <span className="nav-count num">
                <span aria-hidden="true">{formatCount(updateCount)}</span>
                <span className="sr-only">{tr.updates.tabCount(updateCount)}</span>
              </span>
            ) : null}
            {id === "assistant" && assistantBusy ? <LoaderCircle size={14} className="spin" /> : null}
          </button>
        ))}
      </nav>
      <div className="header-actions">
        {/* aria-disabled, not disabled: a disabled button would drop keyboard focus to the page. */}
        <button
          type="button"
          className="button header-scan"
          aria-disabled={scanUnavailable || undefined}
          aria-label={scanning ? tr.app.scanning : tr.app.scanAgain}
          title={searching ? tr.common.searchRuns : (scanBlocked ?? tr.app.scanAgain)}
          onClick={() => {
            if (!scanUnavailable) onScan();
          }}
        >
          <RotateCw className={cx(scanning && "spin")} />
        </button>
        {(["detailed", "quick"] as const).map((depth) => (
          <button
            key={depth}
            type="button"
            className="button"
            data-action={depth === "quick" ? "search" : "search-detailed"}
            aria-disabled={searchUnavailable || undefined}
            title={searchBlocked ?? (depth === "quick" ? tr.app.quickCheckTitle : tr.app.detailedCheckTitle)}
            onClick={() => {
              if (!searchUnavailable) onSearch(depth);
            }}
          >
            {searchingDepth === depth ? <LoaderCircle className="spin" /> : null}
            {depth === "quick" ? tr.app.quickCheck : tr.app.detailedCheck}
          </button>
        ))}
      </div>
    </header>
  );
}
