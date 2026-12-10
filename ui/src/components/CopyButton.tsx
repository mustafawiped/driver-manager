import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cx } from "../lib/cx";

type CopyState = "idle" | "copied" | "failed";

interface CopyButtonProps {
  value: string;
  /** What is copied, for the button's name: "Copy the device instance ID". */
  label: string;
}

/** Copies a machine string. Shown on hover of its row and on keyboard focus. */
export function CopyButton({ value, label }: CopyButtonProps) {
  const [state, setState] = useState<CopyState>("idle");
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copy = () => {
    window.clearTimeout(timer.current);
    const write = navigator.clipboard?.writeText(value) ?? Promise.reject(new Error("No clipboard"));
    write
      .then(
        () => setState("copied"),
        () => setState("failed"),
      )
      .finally(() => {
        timer.current = window.setTimeout(() => setState("idle"), 1600);
      });
  };

  return (
    <>
      <button
        type="button"
        className={cx("icon-button copy", state === "copied" && "is-copied")}
        title={state === "failed" ? "Could not copy" : `Copy ${label}`}
        onClick={copy}
      >
        {state === "copied" ? <Check size={16} /> : <Copy size={16} />}
      </button>
      <span className="sr-only" role="status">
        {state === "copied" ? "Copied" : state === "failed" ? "Could not copy" : ""}
      </span>
    </>
  );
}
