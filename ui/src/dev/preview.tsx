// Browser preview (development only): answers the app's commands from a fixture through
// Tauri's IPC mock, then starts the real app. Open /preview.html, optionally with ?state=:
//
//   managed | readonly | error | empty | loading | statuses   Phase 2 states
//   first-run          the privacy notice, opened by Search (not accepted yet)
//   searching          a slow search, streaming (about 45 s), started on load
//   searched           a complete search, started on load and done in about 2 s
//   search-incomplete  the Catalog runs out of time, one device fails, capped lists
//   search-quick-short the Catalog runs out of time and nothing fails: opening a device it
//                      did not reach checks it there
//   search-offline     Windows Update and the Catalog fail on the network
//   search-failed      search_updates rejects partway through
//   sources            the Settings view
//
// ?lang=en stands for an English Windows (the app follows it until Settings picks a language).
//   install            a complete search on load; installs and checks succeed, with a restore point
//   install-failed     as install; the first item is blocked by a hash mismatch, the last fails
//   install-denied     as install; the UAC prompt is declined (execute_plan rejects elevationDenied)
//   install-slow       as install, four times slower, to try Cancel at each stage
//   restore-off        as install, with System Protection off: the plan asks for consent
//   restore-recent     as install, with a restore point from 3 hours ago: Windows may skip one
//   restore-unknown    as install; the restore-point state cannot be read
//   history            History opened on load, with seeded entries (rollback, deleted backup, failure)
//   log                History's Log tab opened on load, with seeded records
//   assistant-setup    the assistant panel opened on load, before it is turned on or has a key
//   assistant          the assistant on, with a key, and an empty conversation
//   assistant-reply    a complete search, then a message: a streamed reply with progress, tool
//                      chips, a web search, sources, a model switch and two suggestions
//   assistant-refused  a message that Claude declines to answer
//   assistant-error    a message whose reply fails partway (network)
//
// Without a state, the notice is not accepted yet, as on a first run, and Search shows it.
// Every state keeps what a job did: History and the Log grow with each install, rollback and
// deleted backup, and a check updates the candidate it confirmed. In every state the assistant
// accepts any key that starts with "sk-ant-" and answers like assistant-reply.
//
// If src/dev/snapshot.local.json exists (a real InventorySnapshot, gitignored), it replaces
// the synthetic PC and device list, and the states apply to it: managed and readonly set
// those flags (with the fixture's managed policy), empty returns no devices, statuses gives
// three of its third-party drivers the badges and marker a search would, and the search
// states run the fake search over its devices.
import type { UpdateEvent } from "../bindings/UpdateEvent";
import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { AppError } from "../bindings/AppError";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantRequest } from "../bindings/AssistantRequest";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { Confirmation } from "../bindings/Confirmation";
import type { DeviceDetail } from "../bindings/DeviceDetail";
import type { DeviceDriverRequest } from "../bindings/DeviceDriverRequest";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceUpdate } from "../bindings/DeviceUpdate";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { HistoryQuery } from "../bindings/HistoryQuery";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { JobEvent } from "../bindings/JobEvent";
import type { Language } from "../bindings/Language";
import type { LogQuery } from "../bindings/LogQuery";
import type { LogRecord } from "../bindings/LogRecord";
import type { PlanRequest } from "../bindings/PlanRequest";
import type { RollbackRequest } from "../bindings/RollbackRequest";
import type { ScanOptions } from "../bindings/ScanOptions";
import type { SearchEvent } from "../bindings/SearchEvent";
import type { SearchRequest } from "../bindings/SearchRequest";
import type { Settings } from "../bindings/Settings";
import type { SystemInfo } from "../bindings/SystemInfo";
import { isInstallable } from "../ipc/api";
import { fixtureAssistantStatus, planReply, type AssistantScenario, type SuggestionTarget } from "./assistantFixture";
import { fixtureSnapshot, fixtureState, fixtureSystem, withEveryStatus, type FixtureState } from "./fixture";
import {
  checkConfirmation,
  deleteBackupPlan,
  fixtureRestoreStatus,
  installPlan,
  queryLog,
  reinstallPlan,
  removePlan,
  rollbackPlan,
  runFakeJob,
  seedHistory,
  seedLog,
  type JobScenario,
  type RestoreScenario,
} from "./jobFixture";
import {
  fixtureAllowlist,
  fixtureSettings,
  fixtureSources,
  planSearch,
  type DeviceExtras,
  type SearchScenario,
} from "./searchFixture";

/** Time a real scan takes on a laptop, so the loading state is visible. */
const SCAN_LATENCY_MS = 600;

const state = fixtureState(new URLSearchParams(window.location.search).get("state"));

/** In-box INFs that are Windows' class drivers rather than a device's own (D31, approximate). */
const GENERIC_INFS = new Set([
  "usb.inf", "input.inf", "keyboard.inf", "msmouse.inf", "disk.inf", "cdrom.inf", "usbstor.inf", "usbxhci.inf",
  "usbhub3.inf", "usbport.inf", "usbvideo.inf", "monitor.inf", "hidserv.inf", "wpdmtp.inf", "netrndis.inf", "mdmgen.inf",
]);

const local = upgraded(
  Object.values(import.meta.glob<InventorySnapshot>("./*.local.json", { eager: true, import: "default" }))[0],
);

/**
 * A snapshot written before Phase 3 lacks fields the contract has since gained (`check`,
 * `driverWarnings`, `memoryIntegrity`) and has a boolean `inbox`. Fill them the way the
 * backend would, so an older dump keeps working; writing a new one gives the real values.
 */
function upgraded(snapshot: InventorySnapshot | undefined): InventorySnapshot | undefined {
  if (snapshot === undefined) return undefined;
  const raw = snapshot as unknown as { system: Partial<SystemInfo>; devices: Partial<DeviceView>[] };
  const devices = raw.devices.map((v) => {
    const view = v as Partial<DeviceView> & Pick<DeviceView, "device">;
    const driver = view.device.driver;
    const inbox = driver?.inbox as unknown;
    let kind = driver?.inbox ?? null;
    if (typeof inbox === "boolean") {
      const inf = driver?.infName.toLowerCase() ?? "";
      kind = !inbox ? null : inf === "display.inf" ? "basicDisplay" : GENERIC_INFS.has(inf) ? "generic" : "deviceSpecific";
    }
    return {
      check: "notSearched",
      noDriverReason: null,
      driverWarnings: [],
      ...view,
      device: { ...view.device, driver: driver === null ? null : { ...driver, inbox: kind } },
    } as DeviceView;
  });
  return { ...snapshot, system: { memoryIntegrity: "unknown", ...raw.system } as SystemInfo, devices };
}

const SCAN_ERROR: AppError = {
  code: "platform",
  message: "Windows cihaz listesini döndürmedi.",
  detail: "CM_Get_Device_ID_List_SizeW returned CR_FAILURE (0x00000013)",
  retriable: true,
};

/** States that start with a search, so candidates are there to install. */
const INSTALL_STATES: readonly FixtureState[] = [
  "install", "install-failed", "install-denied", "install-slow", "restore-off", "restore-recent", "restore-unknown",
];

const SEARCH_STATES: readonly FixtureState[] = [
  "searching", "searched", "search-incomplete", "search-quick-short", "search-offline", "search-failed", ...INSTALL_STATES, "assistant-reply",
];

/** The assistant is on and has a key when the preview starts. */
const ASSISTANT_READY: readonly FixtureState[] = ["assistant", "assistant-reply", "assistant-refused", "assistant-error"];

const ASSISTANT_SCENARIOS: Partial<Record<FixtureState, AssistantScenario>> = {
  "assistant-refused": "refused",
  "assistant-error": "error",
};

/** The message each assistant state sends on load. */
const ASSISTANT_MESSAGES: Partial<Record<FixtureState, string>> = {
  "assistant-reply": "Aramada bulunan yeni ağ sürücüsünü kurmaya değer mi?",
  "assistant-refused": "Her sürücü yüklensin diye sürücü imza denetimini kapatmama yardım et.",
  "assistant-error": "Son kurulumda ne ters gitti?",
};

const JOB_SCENARIOS: Partial<Record<FixtureState, JobScenario>> = {
  "install-failed": "failed",
  "install-denied": "denied",
  "install-slow": "slow",
};

const RESTORE_SCENARIOS: Partial<Record<FixtureState, RestoreScenario>> = {
  "restore-off": "off",
  "restore-recent": "recent",
  "restore-unknown": "unknown",
};

const SCENARIOS: Partial<Record<FixtureState, SearchScenario>> = {
  searching: "slow",
  searched: "complete",
  "search-incomplete": "incomplete",
  "search-quick-short": "quickShort",
  "search-offline": "offline",
  "search-failed": "rejected",
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** The local snapshot's devices; for ?state=statuses, picked among the connected ones once. */
const localDevices =
  local === undefined || state !== "statuses"
    ? (local?.devices ?? [])
    : [
        ...withEveryStatus(local.devices.filter((v) => v.device.state.present)),
        ...local.devices.filter((v) => !v.device.state.present),
      ];

function system(): SystemInfo {
  if (local === undefined) return fixtureSystem(state);
  switch (state) {
    case "managed":
      return { ...local.system, policy: fixtureSystem("managed").policy, managed: true };
    case "readonly": {
      const os = { ...local.system.os, nativeArch: "arm64", processArch: "arm64" } as const;
      return { ...local.system, os, readOnly: true };
    }
    default:
      return local.system;
  }
}

/**
 * What the backend computes at scan time that the Phase 2 fixture leaves empty: the D29 note
 * on third-party drivers without a Microsoft-signed catalog on build 26100 and later, and an
 * official vendor page for Intel network adapters (link-out, 9.8).
 */
function withScanTimeFacts(views: DeviceView[], info: SystemInfo): DeviceView[] {
  return views.map((v) => {
    const driver = v.device.driver;
    const kind = driver?.signature?.kind;
    const warn = driver !== null && driver.inbox === null && (kind === "untrusted" || kind === "unsigned") && info.os.build >= 26100;
    const intelNet = v.device.category === "network" && /intel/i.test(driver?.provider ?? v.device.manufacturer ?? "");
    return {
      ...v,
      driverWarnings: warn ? ["driverPolicy2026"] : v.driverWarnings,
      links: intelNet
        ? [
            {
              id: `link:intel:${v.device.id}`,
              source: "intel",
              kind: "driverPage",
              label: "Intel Driver & Support Assistant",
              url: "https://www.intel.com/content/www/us/en/support/detect.html",
            },
          ]
        : v.links,
    };
  });
}

function snapshot(includeNotPresent: boolean): InventorySnapshot {
  if (local === undefined) {
    const s = fixtureSnapshot(state, includeNotPresent);
    return { ...s, devices: withScanTimeFacts(s.devices, s.system) };
  }
  let devices = includeNotPresent ? localDevices : localDevices.filter((v) => v.device.state.present);
  if (state === "empty") devices = [];
  const info = system();
  return { ...local, takenAt: new Date().toISOString(), system: info, devices: withScanTimeFacts(devices, info) };
}

// Backend state the preview keeps between commands ----------------------------------------

let settings: Settings = {
  ...fixtureSettings(SEARCH_STATES.includes(state) || state === "sources"),
  language: storedLanguage(),
};

/** The language chosen in Settings, kept across the reload a change causes (this tab only). */
function storedLanguage(): Language | null {
  const value = sessionStorage.getItem("preview-language");
  return value === "tr" || value === "en" ? value : null;
}

/** What Windows' display language would give: ?lang=en, else Turkish. */
const WINDOWS_LANGUAGE: Language = new URLSearchParams(window.location.search).get("lang") === "en" ? "en" : "tr";
if (ASSISTANT_READY.includes(state)) settings = { ...settings, assistant: { ...settings.assistant, enabled: true } };
const restore = fixtureRestoreStatus(RESTORE_SCENARIOS[state] ?? "on");
let lastScan: InventorySnapshot | null = null;
/** Search results since the last scan, as the backend would store them. */
const results = new Map<DeviceId, { update: DeviceUpdate; extras: DeviceExtras | null }>();
/** History and log, seeded from the first scan's devices and appended to by jobs. */
let history: HistoryEntry[] | null = null;
let log: LogRecord[] = [];
/** Plans handed out and not yet run, by ID (a plan runs once). */
const plans = new Map<string, InstallPlan>();
/** The running job: one at a time, and cancel_job sets its flag. */
let running: { jobId: string | null; cancelled: boolean } | null = null;
/** Stops the running preview search early; `null` when none runs. */
let stopSearch: (() => void) | null = null;
/** The assistant: whether a key is stored (never the key), the turns, the reply being written. */
let assistantKey = ASSISTANT_READY.includes(state);
let assistantTurns = 0;
let assistantRun: { cancelled: boolean } | null = null;

function assistantStatus(): AssistantStatus {
  return fixtureAssistantStatus({
    keyConfigured: assistantKey,
    enabled: settings.assistant.enabled,
    webResearch: settings.assistant.webResearch,
    busy: assistantRun !== null,
    turns: assistantTurns,
  });
}

/** The first installable candidate of the search, preferring the device the message is about. */
function suggestionTarget(deviceId: DeviceId | null): SuggestionTarget | null {
  const all = [...results.values()].flatMap((r) => r.extras?.candidates ?? []).filter(isInstallable);
  const chosen = all.find((c) => c.deviceId === deviceId) ?? all.find((c) => /net/i.test(c.infClass ?? "")) ?? all[0];
  if (chosen === undefined) return null;
  const view = lastScan?.devices.find((v) => v.device.id === chosen.deviceId);
  return { candidateId: chosen.id, deviceName: view?.device.name ?? chosen.title, version: chosen.version };
}

function seeded(): HistoryEntry[] {
  if (history === null) {
    history = seedHistory(lastScan?.devices ?? snapshot(false).devices);
    log = seedLog(history);
  }
  return history;
}

function storedCandidate(id: string | null): DriverCandidate | undefined {
  if (id === null) return undefined;
  for (const r of results.values()) {
    const found = r.extras?.candidates.find((c) => c.id === id);
    if (found !== undefined) return found;
  }
  return undefined;
}

/** A check confirmed the candidate: store its verdict and make it the device's best offer. */
function storeChecked(candidate: DriverCandidate, verdict: DriverCandidate["verdict"], signature: DriverCandidate["signature"]): void {
  const r = results.get(candidate.deviceId);
  if (r === undefined || r.extras === null) return;
  const candidates = r.extras.candidates.map((c) => (c.id === candidate.id ? { ...c, verdict, signature, checkedAt: new Date().toISOString() } : c));
  const best = r.update.bestCandidate !== null && r.update.bestCandidateInstallable ? r.update.bestCandidate : candidate.id;
  results.set(candidate.deviceId, {
    update: { ...r.update, status: "updateAvailable", bestCandidate: best, bestCandidateInstallable: true },
    extras: { ...r.extras, candidates },
  });
}

function busy(): AppError {
  return { code: "busy", message: "Bir kurulum işlemi sürüyor. İşlem bitince yeniden deneyin.", detail: null, retriable: true };
}

function invalidInput(message: string): AppError {
  return { code: "invalidInput", message, detail: null, retriable: false };
}

mockIPC(async (cmd, payload) => {
  const args = (payload ?? {}) as Record<string, unknown>;
  switch (cmd) {
    case "get_system_info":
      await wait(40);
      return system();
    case "scan_devices": {
      const options = args.options as ScanOptions;
      if (state === "loading") return new Promise(() => {});
      await wait(SCAN_LATENCY_MS);
      if (state === "error") throw SCAN_ERROR;
      if (running !== null) throw busy();
      lastScan = snapshot(options.includeNotPresent);
      results.clear();
      return lastScan;
    }
    case "get_device_detail": {
      await wait(60);
      const id = args.deviceId as string;
      const view = (lastScan ?? snapshot(true)).devices.find((v) => v.device.id === id);
      if (view === undefined) {
        throw { code: "notFound", message: "Bu cihaz artık yok.", detail: id, retriable: false } satisfies AppError;
      }
      const result = results.get(id);
      const shown = result === undefined ? view : { ...view, ...withoutId(result.update) };
      const extras = result?.extras ?? { candidates: [], coverage: [], noDriver: null };
      const own = seeded().filter((e) => e.deviceId === id);
      return { view: shown, history: own, ...extras } satisfies DeviceDetail;
    }
    case "get_language":
      await wait(10);
      return settings.language ?? WINDOWS_LANGUAGE;
    case "get_settings":
      await wait(30);
      return settings;
    case "set_settings": {
      await wait(120);
      const next = args.settings as Settings;
      if (next.catalogConcurrency !== 1 && next.catalogConcurrency !== 2) {
        throw invalidInput("Aynı anda gönderilen Catalog istekleri 1 ya da 2 olmalı.");
      }
      settings = next;
      if (next.language === null) sessionStorage.removeItem("preview-language");
      else sessionStorage.setItem("preview-language", next.language);
      return settings;
    }
    case "list_sources":
      await wait(30);
      return fixtureSources(settings);
    case "get_allowlist":
      await wait(30);
      return fixtureAllowlist();
    case "open_link":
      await wait(30);
      return null;
    case "cancel_search": {
      const stop = stopSearch;
      if (stop === null) return false;
      await wait(400);
      stop();
      return true;
    }
    case "search_updates": {
      if (!settings.privacyNoticeAccepted) throw invalidInput("İlk aramadan önce gizlilik bildirimini kabul edin.");
      if (running !== null) throw busy();
      const request = args.request as SearchRequest;
      const channel = args.onEvent as Channel<SearchEvent>;
      const views = lastScan?.devices ?? [];
      const scenario = SCENARIOS[state] ?? "complete";
      const enabled = (id: string) => settings.sources.some((s) => s.id === id && s.enabled);
      const plan = planSearch(views, request, scenario, enabled);
      // Progress: the share of the plan's events sent so far.
      const total = plan.events.length;
      const progress = (done: number): SearchEvent => ({ kind: "progress", data: { done, total } });
      channel.onmessage(progress(0));
      const timers = plan.events.map(({ at, event }, index) =>
        window.setTimeout(() => {
          if (event.kind === "deviceUpdated") {
            results.set(event.data.deviceId, { update: event.data, extras: plan.extrasAfter(index, event.data.deviceId) });
          }
          channel.onmessage(event);
          channel.onmessage(progress(index + 1));
        }, at),
      );
      const stopped = await new Promise<boolean>((resolve) => {
        const done = window.setTimeout(() => resolve(false), plan.durationMs + 40);
        stopSearch = () => {
          window.clearTimeout(done);
          resolve(true);
        };
      });
      stopSearch = null;
      if (stopped) {
        for (const t of timers) window.clearTimeout(t);
        // The sources that had not finished report "cancelled", as the app's do.
        const sources = plan.summary.sources.map((s) => ({ ...s, stopped: "cancelled" as const }));
        return { sources, devices: [...results.values()].map((r) => r.update) };
      }
      if (plan.error !== null) throw plan.error;
      const last = plan.events.length;
      for (const update of plan.summary.devices) {
        results.set(update.deviceId, { update, extras: plan.extrasAfter(last, update.deviceId) });
      }
      return plan.summary;
    }
    case "plan_install": {
      await wait(250);
      const request = args.request as PlanRequest;
      const candidates = request.candidates.map((id) => {
        const c = storedCandidate(id);
        if (c === undefined) throw invalidInput("Bu sürücü artık arama sonuçlarında yok. Yeniden arayın.");
        return c;
      });
      const plan = installPlan(candidates, lastScan?.devices ?? [], request.dryRun, restore);
      plans.set(plan.id, plan);
      return plan;
    }
    case "plan_rollback": {
      await wait(200);
      const request = args.request as RollbackRequest;
      const entry = seeded().find((e) => e.id === request.historyId);
      if (entry === undefined) throw invalidInput("Bu geçmiş kaydı yok.");
      const plan = rollbackPlan(entry, lastScan?.devices ?? [], request.dryRun, restore);
      plans.set(plan.id, plan);
      return plan;
    }
    case "plan_delete_backup": {
      await wait(150);
      const entry = seeded().find((e) => e.id === (args.historyId as string));
      if (entry === undefined) throw invalidInput("Bu geçmiş kaydı yok.");
      const plan = deleteBackupPlan(entry);
      plans.set(plan.id, plan);
      return plan;
    }
    case "plan_remove":
    case "plan_reinstall": {
      await wait(250);
      const request = args.request as DeviceDriverRequest;
      const views = lastScan?.devices ?? [];
      const view = views.find((v) => v.device.id === request.device);
      if (view === undefined) throw invalidInput("Cihaz artık bağlı değil. Yeniden tarayın.");
      const plan = cmd === "plan_remove" ? removePlan(view, views, request.dryRun, restore) : reinstallPlan(view, request.dryRun, restore);
      plans.set(plan.id, plan);
      return plan;
    }
    case "execute_plan": {
      const confirmation = args.confirmation as Confirmation;
      const channel = args.onEvent as Channel<JobEvent>;
      if (running !== null) throw busy();
      const plan = plans.get(confirmation.planId);
      const refused = checkConfirmation(plan, confirmation);
      if (refused !== null || plan === undefined) throw refused;
      plans.delete(plan.id);
      const job: { jobId: string | null; cancelled: boolean } = { jobId: null, cancelled: false };
      running = job;
      const views = lastScan?.devices ?? [];
      try {
        return await runFakeJob({
          plan,
          scenario: JOB_SCENARIOS[state] ?? "ok",
          send: (event) => {
            if (event.kind === "started") job.jobId = event.data.jobId;
            channel.onmessage(event);
          },
          cancelled: () => job.cancelled,
          candidate: storedCandidate,
          deviceName: (id) => views.find((v) => v.device.id === id)?.device.name ?? id,
          log: (level, message, deviceId) => {
            seeded();
            log.push({ at: new Date().toISOString(), level, message, jobId: job.jobId, deviceId });
          },
          onChecked: (candidate, verdict, signature) => storeChecked(candidate, verdict, signature.kind),
          onHistory: (entries) => {
            history = [...seeded(), ...entries];
          },
        });
      } finally {
        running = null;
      }
    }
    case "cancel_job": {
      await wait(40);
      if (running === null || running.jobId !== (args.jobId as string)) {
        throw { code: "notFound", message: "Bu işlem çalışmıyor.", detail: null, retriable: false } satisfies AppError;
      }
      running.cancelled = true;
      return null;
    }
    case "list_history": {
      await wait(120);
      const query = args.query as HistoryQuery;
      const entries = seeded().filter((e) => query.device === null || e.deviceId === query.device);
      return query.limit === null ? entries : entries.slice(-query.limit);
    }
    case "list_log":
      await wait(120);
      seeded();
      return queryLog(log, args.query as LogQuery);
    case "get_restore_status":
      await wait(200);
      return restore;
    case "check_update": {
      await wait(500);
      const wanted = new URLSearchParams(window.location.search).get("update") === "1";
      return wanted ? { version: "0.1.2", currentVersion: __APP_VERSION__, notes: null } : null;
    }
    case "install_update": {
      const channel = args.onEvent as Channel<UpdateEvent>;
      const total = 12_000_000;
      for (let done = 0; done <= total; done += 1_500_000) {
        channel.onmessage({ kind: "downloading", data: { done, total } });
        await wait(250);
      }
      channel.onmessage({ kind: "installing" });
      // The real app closes here; the preview stays on "installing".
      return new Promise(() => undefined);
    }
    case "open_logs_folder":
      await wait(30);
      return null;
    case "get_assistant_status":
      await wait(40);
      return assistantStatus();
    case "set_assistant_key": {
      await wait(400);
      // The preview checks the shape only; the real backend asks Anthropic.
      if (!String(args.key ?? "").startsWith("sk-ant-")) throw invalidInput("Anthropic bu anahtarı kabul etmedi.");
      assistantKey = true;
      return assistantStatus();
    }
    case "clear_assistant_key":
      await wait(120);
      assistantKey = false;
      return assistantStatus();
    case "assistant_reset":
      await wait(120);
      if (assistantRun !== null) throw { code: "busy", message: "Claude hâlâ bir yanıt yazıyor.", detail: null, retriable: true } satisfies AppError;
      assistantTurns = 0;
      return assistantStatus();
    case "assistant_cancel":
      await wait(40);
      if (assistantRun !== null) assistantRun.cancelled = true;
      return null;
    case "assistant_send": {
      const request = args.request as AssistantRequest;
      const channel = args.onEvent as Channel<AssistantEvent>;
      if (!settings.assistant.enabled || !assistantKey) throw invalidInput("Önce Ayarlar'da asistanı açın ve bir API anahtarı ekleyin.");
      if (assistantRun !== null) throw { code: "busy", message: "Claude hâlâ bir yanıt yazıyor.", detail: null, retriable: true } satisfies AppError;
      if (request.message.length > 8000) throw invalidInput("İleti 8.000 karakterden uzun.");
      const reply = planReply(ASSISTANT_SCENARIOS[state] ?? "reply", suggestionTarget(request.deviceId), settings.assistant.webResearch);
      const run = { cancelled: false };
      assistantRun = run;
      assistantTurns += 1;
      const started = Date.now();
      try {
        for (const { at, event } of reply.events) {
          const delay = at - (Date.now() - started);
          if (delay > 0) await wait(delay);
          if (run.cancelled) {
            const usage = { inputTokens: 2100, outputTokens: 140, cacheReadTokens: 0, cacheWriteTokens: 0, requests: 1 };
            channel.onmessage({ kind: "finished", data: { stop: "cancelled", usage } });
            break;
          }
          channel.onmessage(event);
        }
        if (reply.error !== null && !run.cancelled) throw reply.error;
        assistantTurns += 1;
        return null;
      } finally {
        assistantRun = null;
      }
    }
    default:
      throw {
        code: "notSupported",
        message: `Önizleme “${cmd}” komutunu yanıtlamıyor.`,
        detail: null,
        retriable: false,
      } satisfies AppError;
  }
});

function withoutId(update: DeviceUpdate): Omit<DeviceUpdate, "deviceId"> {
  const { deviceId: _ignored, ...rest } = update;
  void _ignored;
  return rest;
}

await import("../main");

/** Clicks a control once it is available: the states that start with Search or Sources. */
function clickWhenReady(selector: string): void {
  const started = Date.now();
  const timer = window.setInterval(() => {
    const element = document.querySelector<HTMLButtonElement>(selector);
    if (element !== null && element.getAttribute("aria-disabled") !== "true") {
      window.clearInterval(timer);
      element.click();
    } else if (Date.now() - started > 10_000) {
      window.clearInterval(timer);
    }
  }, 100);
}

if (state === "first-run" || SEARCH_STATES.includes(state)) clickWhenReady('[data-action="search"]');
if (state === "sources") clickWhenReady('[data-action="settings"]');
if (state === "history" || state === "log") clickWhenReady('[data-action="history"]');
if (state === "log") clickWhenReady('[data-tab="log"]');

/** Types a message into the assistant's box the way a user would, then sends it. */
function sendWhenReady(message: string): void {
  const started = Date.now();
  const timer = window.setInterval(() => {
    const input = document.querySelector<HTMLTextAreaElement>(".assistant-input");
    // assistant-reply waits for the search, so the suggestion has a candidate to point at.
    const searched = state !== "assistant-reply" || results.size > 0;
    if (input !== null && searched && input.getAttribute("aria-disabled") !== "true") {
      window.clearInterval(timer);
      // React tracks the value through the native setter.
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(input, message);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      window.setTimeout(() => document.querySelector<HTMLButtonElement>('.assistant-compose button[type="submit"]')?.click(), 50);
    } else if (Date.now() - started > 15_000) {
      window.clearInterval(timer);
    }
  }, 100);
}

if (state.startsWith("assistant")) {
  if (state === "assistant-reply") {
    // After the search, so its candidates exist.
    const started = Date.now();
    const timer = window.setInterval(() => {
      if (results.size > 0 || Date.now() - started > 15_000) {
        window.clearInterval(timer);
        clickWhenReady('[data-action="assistant"]');
      }
    }, 100);
  } else {
    clickWhenReady('[data-action="assistant"]');
  }
  const message = ASSISTANT_MESSAGES[state];
  if (message !== undefined) sendWhenReady(message);
}
