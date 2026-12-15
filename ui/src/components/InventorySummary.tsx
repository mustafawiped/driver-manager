import { Fragment } from "react";
import { tr } from "../i18n";
import type { SummarySentence } from "../lib/devices";

interface InventorySummaryProps {
  sentences: readonly SummarySentence[];
  /**
   * Applies a finding's filter. With it, each finding is a button that lists its devices;
   * without it, the findings are plain text.
   */
  onFilter?(query: string): void;
}

/**
 * The inventory as sentences: the count first, then only the findings that are not zero.
 * A note, such as "No update search has run yet.", takes its own line: it is about the app,
 * not about the devices.
 */
export function InventorySummary({ sentences, onFilter }: InventorySummaryProps) {
  return (
    <>
      {sentences.map(({ kind, text, filter }, i) => {
        let sentence;
        if (kind === "count") sentence = <span className="summary-lead">{text}</span>;
        else if (kind === "note") sentence = <span className="summary-note">{text}</span>;
        else if (filter === null || onFilter === undefined) sentence = text;
        else {
          sentence = (
            <button
              type="button"
              className="summary-link"
              title={tr.devices.showOnlyThese}
              onClick={() => onFilter(filter)}
            >
              {text}
            </button>
          );
        }
        return (
          <Fragment key={text}>
            {i === 0 ? null : " "}
            {sentence}
          </Fragment>
        );
      })}
    </>
  );
}
