import { BotMessageSquare, History, LoaderCircle, RotateCw, ScanSearch, Search, SlidersHorizontal } from "lucide-react";
import type { SearchDepth } from "../bindings/SearchDepth";
import type { SystemInfo } from "../bindings/SystemInfo";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import { pcDisplayName } from "../lib/system";
import { AppMark } from "./AppMark";
import { FormFactorIcon } from "./FormFactorIcon";

interface HeaderProps {
  system: SystemInfo | null;
  /** The "This PC" overview is what the detail pane shows. */
  overviewShown: boolean;
  onShowOverview(): void;
  /** The Settings view is what the detail pane shows. */
  sourcesShown: boolean;
  onShowSources(): void;
  /** The History view is what the detail pane shows. */
  historyShown: boolean;
  onShowHistory(): void;
  /** The assistant is what the detail pane shows. */
  assistantShown: boolean;
  /** Claude is writing a reply. */
  assistantBusy: boolean;
  onShowAssistant(): void;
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

export function Header({
  system,
  overviewShown,
  onShowOverview,
  sourcesShown,
  onShowSources,
  historyShown,
  onShowHistory,
  assistantShown,
  assistantBusy,
  onShowAssistant,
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
        <span>Driver Manager</span>
      </div>
      <button
        type="button"
        className="identity"
        aria-current={overviewShown ? "true" : undefined}
        title={tr.app.overviewTitle}
        onClick={onShowOverview}
      >
        <FormFactorIcon formFactor={system?.formFactor ?? "unknown"} />
        <span className="identity-name">{system === null ? tr.common.thisPc : pcDisplayName(system)}</span>
      </button>
      <div className="header-actions">
        <button
          type="button"
          className="button header-view header-assistant"
          data-action="assistant"
          aria-current={assistantShown ? "true" : undefined}
          title={tr.assistant.headerTitle}
          onClick={onShowAssistant}
        >
          {assistantBusy ? <LoaderCircle className="spin" /> : <BotMessageSquare />}
          {/* Narrow windows show the icon only; the name stays for screen readers. */}
          <span className="header-view-label">{tr.assistant.name}</span>
        </button>
        <button
          type="button"
          className="button header-view"
          data-action="history"
          aria-current={historyShown ? "true" : undefined}
          title={tr.app.historyTitle}
          onClick={onShowHistory}
        >
          <History />
          <span className="header-view-label">{tr.app.history}</span>
        </button>
        <button
          type="button"
          className="button header-view header-sources"
          aria-current={sourcesShown ? "true" : undefined}
          title={tr.app.settingsTitle}
          onClick={onShowSources}
        >
          <SlidersHorizontal />
          <span className="header-view-label">{tr.app.settings}</span>
        </button>
        {/* aria-disabled, not disabled: a disabled button would drop keyboard focus to the page. */}
        <button
          type="button"
          className="button"
          aria-disabled={scanUnavailable || undefined}
          title={searching ? tr.common.searchRuns : (scanBlocked ?? undefined)}
          onClick={() => {
            if (!scanUnavailable) onScan();
          }}
        >
          <RotateCw className={cx(scanning && "spin")} />
          {scanning ? tr.app.scanning : tr.app.scanAgain}
        </button>
        <button
          type="button"
          className="button"
          data-action="search-detailed"
          aria-disabled={searchUnavailable || undefined}
          title={searchBlocked ?? tr.app.detailedCheckTitle}
          onClick={() => {
            if (!searchUnavailable) onSearch("detailed");
          }}
        >
          {searchingDepth === "detailed" ? <LoaderCircle className="spin" /> : <ScanSearch />}
          {searchingDepth === "detailed" ? tr.app.searching : tr.app.detailedCheck}
        </button>
        <button
          type="button"
          className="button button-primary"
          data-action="search"
          aria-disabled={searchUnavailable || undefined}
          title={searchBlocked ?? tr.app.quickCheckTitle}
          onClick={() => {
            if (!searchUnavailable) onSearch("quick");
          }}
        >
          {searchingDepth === "quick" ? <LoaderCircle className="spin" /> : <Search />}
          {searchingDepth === "quick" ? tr.app.searching : tr.app.quickCheck}
        </button>
      </div>
    </header>
  );
}
