// State of the app's own update (check_update, install_update), and what decides when an
// automatic update starts. Pure: the App holds the state.
import type { AppError } from "../bindings/AppError";
import type { UpdateEvent } from "../bindings/UpdateEvent";
import type { UpdateInfo } from "../bindings/UpdateInfo";

export type AppUpdate =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "upToDate" }
  | { phase: "available"; info: UpdateInfo }
  | { phase: "downloading"; info: UpdateInfo; done: number; total: number | null }
  | { phase: "installing"; info: UpdateInfo }
  /** `info` is the update that failed to install; `null` when the check failed. */
  | { phase: "failed"; error: AppError; info: UpdateInfo | null };

export const NO_UPDATE: AppUpdate = { phase: "idle" };

/** Folds one `install_update` event into the state. */
export function withUpdateEvent(state: AppUpdate, event: UpdateEvent): AppUpdate {
  if (state.phase !== "available" && state.phase !== "downloading") return state;
  if (event.kind === "installing") return { phase: "installing", info: state.info };
  return { phase: "downloading", info: state.info, done: event.data.done, total: event.data.total };
}

/** Download progress, 0 to 100; `null` when the size is unknown. */
export function updatePercent(state: AppUpdate): number | null {
  if (state.phase !== "downloading" || state.total === null || state.total === 0) return null;
  return Math.min(100, Math.floor((state.done * 100) / state.total));
}

/** An automatic update starts once one is found and nothing else runs. */
export function autoInstallReady(state: AppUpdate, auto: boolean, busy: boolean): boolean {
  return auto && !busy && state.phase === "available";
}

/** The strip under the header shows an update that was found, installs or failed to install. */
export function updateShownInStrip(state: AppUpdate): boolean {
  return (
    state.phase === "available" ||
    state.phase === "downloading" ||
    state.phase === "installing" ||
    (state.phase === "failed" && state.info !== null)
  );
}
