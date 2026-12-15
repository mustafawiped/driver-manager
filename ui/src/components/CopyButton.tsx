import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { tr } from "../i18n";
import { cx } from "../lib/cx";

type CopyState = "idle" | "copied" | "failed";

interface CopyButtonProps {
  value: string;
  /** What is copied, a noun phrase for the button's name: "Kopyala: cihaz örnek kimliği". */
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
        title={state === "failed" ? tr.devices.copyFailed : tr.devices.copy(label)}
        onClick={copy}
      >
        {state === "copied" ? <Check size={16} /> : <Copy size={16} />}
      </button>
      <span className="sr-only" role="status">
        {state === "copied" ? tr.devices.copied : state === "failed" ? tr.devices.copyFailed : ""}
      </span>
    </>
  );
}
