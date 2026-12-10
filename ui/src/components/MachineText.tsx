import { Fragment } from "react";
import { machineChunks } from "../lib/machineText";

interface MachineTextProps {
  text: string;
  /** Render only `text[start, end)`, breaking where the whole string would. */
  start?: number;
  end?: number;
}

/** A machine string that wraps just after its separators (`\`, `&`, …) instead of mid-token. */
export function MachineText({ text, start, end }: MachineTextProps) {
  return (
    <>
      {machineChunks(text, start, end).map((chunk, i) => (
        <Fragment key={i}>
          {i === 0 ? null : <wbr />}
          {chunk}
        </Fragment>
      ))}
    </>
  );
}
