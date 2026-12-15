import { useCallback, useEffect, useState } from "react";
import { toAppError, type Remote } from "../lib/remote";

/**
 * Loads a value from the backend and keeps its state. It loads again when `key` changes or
 * `reload` is called; while it does, the value it has stays shown. An answer that arrives
 * after a newer request started is dropped.
 */
export function useRemote<T>(load: () => Promise<T>, key: unknown): [Remote<T>, () => void] {
  const [state, setState] = useState<Remote<T>>({ state: "loading" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    // An error gives way to "loading"; a value stays until the new one arrives.
    setState((prev) => (prev.state === "error" ? { state: "loading" } : prev));
    load().then(
      (value) => {
        if (live) setState({ state: "ready", value });
      },
      (error: unknown) => {
        if (live) setState({ state: "error", error: toAppError(error) });
      },
    );
    return () => {
      live = false;
    };
    // `load` is read when the key or the attempt changes, not on every render.
  }, [key, attempt]);

  const reload = useCallback(() => setAttempt((n) => n + 1), []);
  return [state, reload];
}
