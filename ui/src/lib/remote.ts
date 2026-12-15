// State of a backend request, and the error shape the UI shows for a rejection.
import type { AppError } from "../bindings/AppError";
import { tr } from "../i18n";
import { isAppError } from "../ipc/api";

export type Remote<T> = { state: "loading" } | { state: "ready"; value: T } | { state: "error"; error: AppError };

/**
 * Commands reject with `AppError`. Anything else (the IPC bridge itself failing) is wrapped
 * so the error view has one shape to show; the UI never branches on the message text.
 */
export function toAppError(error: unknown): AppError {
  if (isAppError(error)) return error;
  return {
    code: "internal",
    message: tr.app.requestFailed,
    detail: error instanceof Error ? error.message : String(error),
    retriable: true,
  };
}
