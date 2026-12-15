import { Search, X } from "lucide-react";
import { useId, useImperativeHandle, useRef, type KeyboardEvent, type Ref } from "react";
import { cx } from "../lib/cx";
import { tr } from "../i18n";

export interface FilterBoxHandle {
  focus(): void;
}

export interface FilterCount {
  shown: number;
  total: number;
}

interface FilterBoxProps {
  ref?: Ref<FilterBoxHandle>;
  value: string;
  onChange(value: string): void;
  /** Down arrow: move into the list. */
  onArrowDown(): void;
  /**
   * How many devices match, while a filter is active. It sits at the end of the field, so
   * the summary above the list keeps its lines and the list does not move as you type.
   */
  count: FilterCount | null;
  disabled?: boolean;
}

/** Ctrl+F and "/" focus it (handled by the app); Esc clears it. */
export function FilterBox({ ref, value, onChange, onArrowDown, count, disabled = false }: FilterBoxProps) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);

  useImperativeHandle(ref, () => ({
    focus() {
      input.current?.focus();
      input.current?.select();
    },
  }));

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape" && value !== "") {
      e.preventDefault();
      e.stopPropagation();
      onChange("");
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      onArrowDown();
    }
  };

  let announcement = "";
  if (count !== null) {
    announcement =
      count.shown === 0 ? tr.devices.filterNoMatch : tr.devices.filterMatches(count.shown, count.total);
  }

  return (
    <div className={cx("filter", disabled && "is-disabled")}>
      <Search className="filter-icon" />
      <label htmlFor={id} className="sr-only">
        {tr.devices.filterLabel}
      </label>
      <input
        ref={input}
        id={id}
        className="filter-input"
        type="search"
        placeholder={tr.devices.filterLabel}
        autoComplete="off"
        spellCheck={false}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {/* No matches: the list says so, with a way out, so the field shows no "0 of n". */}
      {count === null || count.shown === 0 ? null : (
        <span className="filter-count num" aria-hidden="true">
          {tr.devices.filterCount(count.shown, count.total)}
        </span>
      )}
      <span className="sr-only" role="status">
        {announcement}
      </span>
      {value !== "" ? (
        <button
          type="button"
          className="icon-button filter-clear"
          title={tr.devices.clearFilter}
          onClick={() => {
            onChange("");
            input.current?.focus();
          }}
        >
          <X size={16} />
        </button>
      ) : disabled ? null : (
        <kbd className="filter-key" title={tr.devices.filterKey}>
          /
        </kbd>
      )}
    </div>
  );
}
