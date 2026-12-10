import { Fragment } from "react";

/** Rows per placeholder group: the shape of a real list, nothing more. */
const SHAPE = [2, 3, 1, 4, 2] as const;

/** Quiet placeholders while Windows is read. Hidden from assistive technology; the
 * toolbar's status line says what is happening. Rows carry no badge bone: before a search
 * a row shows a badge only for the few devices that need no driver or have none. */
export function SkeletonList() {
  return (
    <div className="skeleton" aria-hidden="true">
      {SHAPE.map((rows, g) => (
        <Fragment key={g}>
          <div className="skeleton-group">
            <span className="bone bone-icon" />
            <span className="bone bone-heading" />
            <span className="bone bone-count" />
            <span />
          </div>
          {Array.from({ length: rows }, (_, r) => (
            <div className="skeleton-row" key={r}>
              <span />
              <span className="skeleton-lines">
                <span className="bone bone-title" />
                <span className="bone bone-meta" />
              </span>
            </div>
          ))}
        </Fragment>
      ))}
    </div>
  );
}
