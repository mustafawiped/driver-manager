import { useState, type ReactNode } from "react";
import { tr } from "../i18n";
import { cx } from "../lib/cx";
import { splitRaw } from "../lib/registerMap";
import { MachineText } from "./MachineText";

export interface RegisterCell {
  key: string;
  /** The field's value, as written in the raw string. */
  value: string;
  label: string;
  meaning?: string | null;
  /** Most and least significant bit, for fields of a register. */
  bits?: readonly [number, number];
  /** Status hue, only for fields that carry a verdict. */
  tone?: "ok" | "problem";
  /**
   * Field width in bits. When every cell has one, the strip is a register: each cell is
   * exactly as wide as its bits. Without one, the cell fits its content.
   */
  width?: 4 | 8 | 12;
  /** Half-open range of the raw string this field was read from. */
  range: readonly [number, number];
}

interface RegisterMapProps {
  raw: string;
  cells: readonly RegisterCell[];
  /** Accessible name of the field list. */
  label: string;
  /** Shown after the raw string, e.g. a copy button. */
  action?: ReactNode;
}

/** Characters past which a value (a GUID, a software device path) sets the whole strip smaller. */
const LONG_VALUE = 24;

/**
 * The signature visual: the raw machine string above its fields, drawn as joined cells
 * like a datasheet's register diagram. Hovering a cell marks the characters it came
 * from, and the other way round.
 */
export function RegisterMap({ raw, cells, label, action }: RegisterMapProps) {
  const [active, setActive] = useState<string | null>(null);
  const hover = (key: string | null) => () => setActive(key);
  const dense = cells.some((cell) => cell.value.length > LONG_VALUE);
  const register = cells.length > 0 && cells.every((cell) => cell.width !== undefined);

  return (
    <div className={cx("regmap", register && "is-register")}>
      <div className="regmap-raw">
        <span className="regmap-raw-text mono">
          {splitRaw(raw, cells).map((piece, i) => {
            const text = <MachineText text={raw} start={piece.start} end={piece.start + piece.text.length} />;
            return piece.key === null ? (
              <span key={i}>{text}</span>
            ) : (
              <span
                key={i}
                className={cx("regmap-raw-part", active === piece.key && "is-active")}
                onMouseEnter={hover(piece.key)}
                onMouseLeave={hover(null)}
              >
                {text}
              </span>
            );
          })}
        </span>
        {action}
      </div>
      <ol className={cx("regmap-strip", dense && "is-dense")} aria-label={label}>
        {cells.map((cell) => (
          <li
            key={cell.key}
            className={cx(
              "regmap-cell",
              cell.width !== undefined && `bits-${cell.width}`,
              cell.tone !== undefined && `tone-${cell.tone}`,
              active === cell.key && "is-active",
            )}
            onMouseEnter={hover(cell.key)}
            onMouseLeave={hover(null)}
          >
            {/* Read in this order by screen readers; drawn value first. */}
            <span className="regmap-label">{cell.label}</span>
            <span className="regmap-value mono">
              <MachineText text={cell.value} />
            </span>
            {cell.meaning ? <span className="regmap-meaning">{cell.meaning}</span> : null}
            {cell.bits ? (
              <span className="regmap-bits mono">
                <span className="sr-only">{tr.decoders.registerBits}</span>
                {cell.bits[0]}–{cell.bits[1]}
              </span>
            ) : null}
          </li>
        ))}
      </ol>
    </div>
  );
}
