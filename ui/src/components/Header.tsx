import { RotateCw } from "lucide-react";
import type { SystemInfo } from "../bindings/SystemInfo";
import { cx } from "../lib/cx";
import { pcDisplayName } from "../lib/system";
import { AppMark } from "./AppMark";
import { FormFactorIcon } from "./FormFactorIcon";

interface HeaderProps {
  system: SystemInfo | null;
  /** The "This PC" overview is what the detail pane shows. */
  overviewShown: boolean;
  onShowOverview(): void;
  scanning: boolean;
  onScan(): void;
}

export function Header({ system, overviewShown, onShowOverview, scanning, onScan }: HeaderProps) {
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
        title="Show the overview of this PC"
        onClick={onShowOverview}
      >
        <FormFactorIcon formFactor={system?.formFactor ?? "unknown"} />
        <span className="identity-name">{system === null ? "This PC" : pcDisplayName(system)}</span>
      </button>
      <div className="header-actions">
        {/* aria-disabled, not disabled: a disabled button would drop keyboard focus to the page. */}
        <button
          type="button"
          className="button"
          aria-disabled={scanning || undefined}
          onClick={() => {
            if (!scanning) onScan();
          }}
        >
          <RotateCw className={cx(scanning && "spin")} />
          {scanning ? "Scanning…" : "Scan again"}
        </button>
      </div>
    </header>
  );
}
