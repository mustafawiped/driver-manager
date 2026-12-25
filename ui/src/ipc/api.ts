// ui/src/ipc/api.ts
import { Channel, invoke } from "@tauri-apps/api/core";
import type { UpdateEvent } from "../bindings/UpdateEvent";
import type { UpdateInfo } from "../bindings/UpdateInfo";
import type { AllowedHost } from "../bindings/AllowedHost";
import type { AppError } from "../bindings/AppError";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantRequest } from "../bindings/AssistantRequest";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { Confirmation } from "../bindings/Confirmation";
import type { DeviceDetail } from "../bindings/DeviceDetail";
import type { DeviceDriverRequest } from "../bindings/DeviceDriverRequest";
import type { DeviceId } from "../bindings/DeviceId";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { HistoryId } from "../bindings/HistoryId";
import type { HistoryQuery } from "../bindings/HistoryQuery";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { JobEvent } from "../bindings/JobEvent";
import type { JobId } from "../bindings/JobId";
import type { JobSummary } from "../bindings/JobSummary";
import type { Language } from "../bindings/Language";
import type { LinkId } from "../bindings/LinkId";
import type { LogQuery } from "../bindings/LogQuery";
import type { LogRecord } from "../bindings/LogRecord";
import type { PlanRequest } from "../bindings/PlanRequest";
import type { RestoreStatus } from "../bindings/RestoreStatus";
import type { RollbackRequest } from "../bindings/RollbackRequest";
import type { ScanOptions } from "../bindings/ScanOptions";
import type { SearchEvent } from "../bindings/SearchEvent";
import type { SearchRequest } from "../bindings/SearchRequest";
import type { SearchSummary } from "../bindings/SearchSummary";
import type { Settings } from "../bindings/Settings";
import type { SourceInfo } from "../bindings/SourceInfo";
import type { SystemInfo } from "../bindings/SystemInfo";
import type { Verdict } from "../bindings/Verdict";

/** Narrow an unknown rejection value to the backend's error shape. */
export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { code?: unknown }).code === "string" &&
    typeof (value as { message?: unknown }).message === "string"
  );
}

/** Mirrors `Verdict::is_offer`. */
function isOffer(verdict: Verdict): boolean {
  return verdict === "fillsMissing" || verdict === "betterRank" || verdict === "newer";
}

/** Mirrors `DriverCandidate::is_installable`: the candidate gets a checkbox. */
export function isInstallable(c: DriverCandidate): boolean {
  return isOffer(c.verdict) && c.installMethod !== "windowsUpdateOnly";
}

/** Mirrors `DriverCandidate::is_checkable`: the candidate gets a Check button. */
export function isCheckable(c: DriverCandidate): boolean {
  return (
    c.verdict === "needsPackage" &&
    c.installMethod !== "vendorInstaller" &&
    c.installMethod !== "windowsUpdateOnly"
  );
}

function channel<T>(onEvent: (event: T) => void): Channel<T> {
  const ch = new Channel<T>();
  ch.onmessage = onEvent;
  return ch;
}

export const api = {
  getSystemInfo: () => invoke<SystemInfo>("get_system_info"),
  scanDevices: (options: ScanOptions) => invoke<InventorySnapshot>("scan_devices", { options }),
  getDeviceDetail: (deviceId: DeviceId) => invoke<DeviceDetail>("get_device_detail", { deviceId }),
  listSources: () => invoke<SourceInfo[]>("list_sources"),
  searchUpdates: (request: SearchRequest, onEvent: (e: SearchEvent) => void) =>
    invoke<SearchSummary>("search_updates", { request, onEvent: channel(onEvent) }),
  /** Stops the running search; it still returns its summary. `false` when none ran. */
  cancelSearch: () => invoke<boolean>("cancel_search"),
  /** The newer release on GitHub, or `null` when this version is the newest. */
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  /** Installs the release `checkUpdate` found; Windows closes the app to install it. */
  installUpdate: (onEvent: (e: UpdateEvent) => void) => invoke<null>("install_update", { onEvent: channel(onEvent) }),
  planInstall: (request: PlanRequest) => invoke<InstallPlan>("plan_install", { request }),
  planRollback: (request: RollbackRequest) => invoke<InstallPlan>("plan_rollback", { request }),
  planDeleteBackup: (historyId: HistoryId) => invoke<InstallPlan>("plan_delete_backup", { historyId }),
  planRemove: (request: DeviceDriverRequest) => invoke<InstallPlan>("plan_remove", { request }),
  planReinstall: (request: DeviceDriverRequest) => invoke<InstallPlan>("plan_reinstall", { request }),
  executePlan: (confirmation: Confirmation, onEvent: (e: JobEvent) => void) =>
    invoke<JobSummary>("execute_plan", { confirmation, onEvent: channel(onEvent) }),
  cancelJob: (jobId: JobId) => invoke<void>("cancel_job", { jobId }),
  listHistory: (query: HistoryQuery) => invoke<HistoryEntry[]>("list_history", { query }),
  listLog: (query: LogQuery) => invoke<LogRecord[]>("list_log", { query }),
  getRestoreStatus: () => invoke<RestoreStatus>("get_restore_status"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  /** The language the app is in: Settings.language, else Windows' display language. */
  getLanguage: () => invoke<Language>("get_language"),
  getAllowlist: () => invoke<AllowedHost[]>("get_allowlist"),
  openLink: (linkId: LinkId) => invoke<void>("open_link", { linkId }),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  // The assistant (D45). The key goes to the backend once and never comes back: the status
  // only says whether one is stored.
  getAssistantStatus: () => invoke<AssistantStatus>("get_assistant_status"),
  setAssistantKey: (key: string) => invoke<AssistantStatus>("set_assistant_key", { key }),
  clearAssistantKey: () => invoke<AssistantStatus>("clear_assistant_key"),
  /** Resolves when the reply ends; its events stream before. */
  assistantSend: (request: AssistantRequest, onEvent: (e: AssistantEvent) => void) =>
    invoke<void>("assistant_send", { request, onEvent: channel(onEvent) }),
  assistantCancel: () => invoke<void>("assistant_cancel"),
  /** A new conversation: the backend forgets the current one. */
  assistantReset: () => invoke<AssistantStatus>("assistant_reset"),
} as const;
