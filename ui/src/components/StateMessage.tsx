import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { cx } from "../lib/cx";

interface StateMessageProps {
  icon: LucideIcon;
  title: string;
  /** A machine string under the title, such as an error's detail. */
  detail?: string | null;
  tone?: "problem";
  action?: ReactNode;
}

/** The list pane's error and empty states: what happened, then what to do. */
export function StateMessage({ icon: Icon, title, detail, tone, action }: StateMessageProps) {
  return (
    <div className="state" role={tone === "problem" ? "alert" : undefined}>
      <Icon size={20} className={cx("state-icon", tone !== undefined && `tone-${tone}`)} />
      <p className="state-title">{title}</p>
      {detail ? <p className="state-detail mono">{detail}</p> : null}
      {action}
    </div>
  );
}
