import type { ReactNode } from "react";
import { tr } from "../i18n";
import { cx } from "../lib/cx";

/** A two-column table of labels and values, one hairline per row. */
export function KeyValueList({ children, className }: { children: ReactNode; className?: string }) {
  return <dl className={cx("kv", className)}>{children}</dl>;
}

export function KeyValue({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="kv-row">
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** The value for a field Windows did not report. */
export function NotReported() {
  return <span className="kv-none">{tr.devices.notReported}</span>;
}

/** The text, or "Bildirilmedi" when it is missing or blank. */
export function TextOrNone({ value }: { value: string | null }) {
  return value === null || value.trim() === "" ? <NotReported /> : <>{value}</>;
}

/** A machine string in mono, or "Bildirilmedi". */
export function MonoOrNone({ value }: { value: string | null }) {
  return value === null || value.trim() === "" ? <NotReported /> : <span className="mono">{value}</span>;
}
