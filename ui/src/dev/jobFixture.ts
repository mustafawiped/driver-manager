// A fake Phase 4 and 5 backend for the browser preview: plans built from the searched
// candidates and the history, a timed `JobEvent` stream for each plan (with failure, denial
// and cancel scenarios), seeded history entries and log records, and the restore-point
// state. Follows ARCHITECTURE.md 7.3, 7.4 and 12 and CONTRACTS.md 10 to 12, 16 and 18;
// versions, hashes and IDs are made up. Not shipped.
import type { AppError } from "../bindings/AppError";
import type { Confirmation } from "../bindings/Confirmation";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { DriverSnapshot } from "../bindings/DriverSnapshot";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { ItemOutcome } from "../bindings/ItemOutcome";
import type { JobEvent } from "../bindings/JobEvent";
import type { JobSummary } from "../bindings/JobSummary";
import type { LogLevel } from "../bindings/LogLevel";
import type { LogQuery } from "../bindings/LogQuery";
import type { LogRecord } from "../bindings/LogRecord";
import type { PlanItem } from "../bindings/PlanItem";
import type { RestorePointPlan } from "../bindings/RestorePointPlan";
import type { RestoreStatus } from "../bindings/RestoreStatus";
import type { RiskFlag } from "../bindings/RiskFlag";
import type { SignatureInfo } from "../bindings/SignatureInfo";

export type JobScenario = "ok" | "failed" | "denied" | "slow";
export type RestoreScenario = "on" | "off" | "recent" | "unknown";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

function iso(ms: number): string {
  return new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");
}

function randomHex(length: number): string {
  let out = "";
  while (out.length < length) out += Math.floor(Math.random() * 0x1_0000_0000).toString(16).padStart(8, "0");
  return out.slice(0, length);
}

function error(code: AppError["code"], message: string, detail: string | null = null): AppError {
  return { code, message, detail, retriable: code === "network" || code === "busy" || code === "sourceUnavailable" };
}

// Restore points -------------------------------------------------------------------------

export function fixtureRestoreStatus(scenario: RestoreScenario, now = Date.now()): RestoreStatus {
  switch (scenario) {
    case "on":
      return { enabled: true, lastCreated: iso(now - 4 * DAY) };
    case "off":
      return { enabled: false, lastCreated: null };
    case "recent":
      return { enabled: true, lastCreated: iso(now - 3 * HOUR) };
    case "unknown":
      return { enabled: null, lastCreated: null };
  }
}

function restorePointFor(status: RestoreStatus, now = Date.now()): RestorePointPlan {
  if (status.enabled === false) return { state: "disabled" };
  if (status.enabled === null) return { state: "unknown" };
  if (status.lastCreated !== null && now - Date.parse(status.lastCreated) < DAY) {
    return { state: "mayBeSkipped", since: status.lastCreated };
  }
  return { state: "willCreate" };
}

// Plans ----------------------------------------------------------------------------------

/** Risks that follow from the kind of device (CONTRACTS.md 10). */
function deviceRisks(view: DeviceView | undefined): RiskFlag[] {
  switch (view?.device.category) {
    case "display":
      return ["displayFlicker", "rebootLikely"];
    case "network":
      return ["networkDrop"];
    case "storage":
    case "chipset":
      return ["bootCritical", "rebootLikely"];
    default:
      return [];
  }
}

function installedSnapshot(view: DeviceView | undefined): DriverSnapshot | null {
  const d = view?.device.driver;
  if (d == null) return null;
  return { infName: d.infName, provider: d.provider, version: d.version, date: d.date, signature: d.signature?.kind ?? "unknown" };
}

function unique<T>(values: readonly T[]): T[] {
  return values.filter((v, i) => values.indexOf(v) === i);
}

/**
 * Another listed device with the same PCI or USB vendor-and-device ID: the package would
 * install on it too (`also_affected`, 7.3). The preview's way to show that list.
 */
function siblings(view: DeviceView | undefined, views: readonly DeviceView[]): DeviceId[] {
  const id = view?.device.hardwareIds[0];
  const m = id === undefined ? null : /^(PCI\\VEN_[0-9A-F]{4}&DEV_[0-9A-F]{4}|USB\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4})/i.exec(id);
  if (view === undefined || m?.[1] === undefined) return [];
  const prefix = m[1].toUpperCase();
  return views
    .filter((v) => v.device.id !== view.device.id && v.device.hardwareIds.some((h) => h.toUpperCase().startsWith(prefix)))
    .map((v) => v.device.id);
}

function newPlan(items: PlanItem[], dryRun: boolean, restorePoint: RestorePointPlan): InstallPlan {
  return {
    id: `plan-${randomHex(8)}`,
    createdAt: iso(Date.now()),
    dryRun,
    items,
    restorePoint: dryRun ? { state: "notNeeded" } : restorePoint,
    needsElevation: !dryRun,
    fingerprint: randomHex(64),
  };
}

/** `plan_install`: one item per candidate, refused as the backend would (CONTRACTS.md 16). */
export function installPlan(
  candidates: readonly DriverCandidate[],
  views: readonly DeviceView[],
  dryRun: boolean,
  restore: RestoreStatus,
): InstallPlan {
  const items = candidates.map((c): PlanItem => {
    const offer = c.verdict === "fillsMissing" || c.verdict === "betterRank" || c.verdict === "newer";
    const installable = offer && c.installMethod !== "windowsUpdateOnly";
    const checkable = c.verdict === "needsPackage" && c.installMethod !== "vendorInstaller" && c.installMethod !== "windowsUpdateOnly";
    if (!(installable || (dryRun && checkable))) {
      throw error("invalidInput", "This driver cannot be planned.", `candidate ${c.id}: verdict ${c.verdict}, ${c.installMethod}`);
    }
    const view = views.find((v) => v.device.id === c.deviceId);
    const also = siblings(view, views);
    const risks = unique([...c.risks, ...deviceRisks(view), ...(also.length > 0 ? (["affectsOtherDevices"] as const) : [])]);
    return {
      kind: "install",
      candidateId: c.id,
      historyId: null,
      title: c.title,
      devices: [c.deviceId],
      alsoAffected: also,
      from: installedSnapshot(view),
      to: { infName: null, provider: c.provider, version: c.version, date: c.date, signature: c.signature },
      installMethod: c.installMethod,
      risks,
    };
  });
  return newPlan(items, dryRun, restorePointFor(restore));
}

/** `plan_rollback` (7.4): back to the entry's `from` driver. */
export function rollbackPlan(entry: HistoryEntry, views: readonly DeviceView[], dryRun: boolean, restore: RestoreStatus): InstallPlan {
  const view = views.find((v) => v.device.id === entry.deviceId);
  // Method 3 removes the package from every device that uses it (12.4).
  const method3 = entry.backupDir === null && entry.packageAddedByJob;
  const also = method3 ? siblings(view, views) : [];
  const item: PlanItem = {
    kind: "rollback",
    candidateId: null,
    historyId: entry.id,
    title: `${entry.deviceName}: back to ${entry.from?.version ?? "the previous driver"}`,
    devices: [entry.deviceId],
    alsoAffected: also,
    from: entry.to,
    to: entry.from ?? { infName: null, provider: null, version: null, date: null, signature: "unknown" },
    installMethod: "infPackage",
    risks: unique([...deviceRisks(view), ...(also.length > 0 ? (["affectsOtherDevices"] as const) : [])]),
  };
  return newPlan([item], dryRun, restorePointFor(restore));
}

/** `plan_remove` (12.7): the package goes from every device that uses the same INF. */
export function removePlan(view: DeviceView, views: readonly DeviceView[], dryRun: boolean, restore: RestoreStatus): InstallPlan {
  const { device } = view;
  const inf = device.driver?.infName.toLowerCase();
  const others = views.filter((v) => v.device.id !== device.id && v.device.state.present && v.device.driver?.infName.toLowerCase() === inf);
  const kinds = [view, ...others].map((v) => v.device.category);
  // The preview's guess: only display and network devices have an in-box fallback.
  const fallback = device.category === "display" || device.category === "network";
  const risks: RiskFlag[] = [
    ...(fallback ? [] : (["noOtherDriver"] as const)),
    ...(kinds.some((k) => k === "input" || k === "usb" || k === "bluetooth") ? (["mayLoseInput"] as const) : []),
    ...(kinds.includes("network") ? (["mayLoseNetwork"] as const) : []),
    ...(others.length > 0 ? (["affectsOtherDevices"] as const) : []),
    ...(kinds.includes("display") ? (["displayFlicker"] as const) : []),
  ];
  const item: PlanItem = {
    kind: "remove",
    candidateId: null,
    historyId: null,
    title: `Sürücüyü kaldır: ${device.name}`,
    devices: [device.id],
    alsoAffected: others.map((v) => v.device.id),
    from: installedSnapshot(view),
    to: fallback
      ? { infName: "inbox.inf", provider: "Microsoft", version: "10.0.26100.1", date: "2006-06-21", signature: "inbox" }
      : { infName: null, provider: null, version: null, date: null, signature: "unknown" },
    installMethod: "infPackage",
    risks,
  };
  return newPlan([item], dryRun, restorePointFor(restore));
}

/** `plan_reinstall` (12.7): the same driver again, on this device alone. */
export function reinstallPlan(view: DeviceView, dryRun: boolean, restore: RestoreStatus): InstallPlan {
  const from = installedSnapshot(view);
  const item: PlanItem = {
    kind: "reinstall",
    candidateId: null,
    historyId: null,
    title: `Sürücüyü yeniden yükle: ${view.device.name}`,
    devices: [view.device.id],
    alsoAffected: [],
    from,
    to: from ?? { infName: null, provider: null, version: null, date: null, signature: "unknown" },
    installMethod: "infPackage",
    risks: deviceRisks(view),
  };
  return newPlan([item], dryRun, restorePointFor(restore));
}

/** `plan_delete_backup`: no driver changes, so no restore point (12.1 step 5). */
export function deleteBackupPlan(entry: HistoryEntry): InstallPlan {
  const item: PlanItem = {
    kind: "deleteBackup",
    candidateId: null,
    historyId: entry.id,
    title: `Backup of ${entry.deviceName} from ${entry.at.slice(0, 10)}`,
    devices: [entry.deviceId],
    alsoAffected: [],
    from: null,
    to: entry.from ?? { infName: null, provider: null, version: null, date: null, signature: "unknown" },
    installMethod: "infPackage",
    risks: [],
  };
  const plan = newPlan([item], false, { state: "notNeeded" });
  return { ...plan, restorePoint: { state: "notNeeded" } };
}

/** What `execute_plan` checks before it runs a plan (CONTRACTS.md 10). */
export function checkConfirmation(plan: InstallPlan | undefined, c: Confirmation): AppError | null {
  if (plan === undefined || plan.fingerprint !== c.fingerprint) {
    return error("planChanged", "The plan changed since it was shown. Plan again.");
  }
  const risks = unique(plan.items.flatMap((i) => i.risks));
  const missing = risks.filter((r) => !c.acknowledgedRisks.includes(r));
  if (missing.length > 0) return error("invalidInput", "Every risk must be acknowledged.", `missing: ${missing.join(", ")}`);
  const needsConsent = !plan.dryRun && (plan.restorePoint.state === "disabled" || plan.restorePoint.state === "mayBeSkipped");
  if (needsConsent && !c.proceedWithoutRestorePoint) {
    return error("invalidInput", "Continuing without a new restore point needs your consent.");
  }
  return null;
}

// Jobs -----------------------------------------------------------------------------------

export interface FakeJobContext {
  plan: InstallPlan;
  scenario: JobScenario;
  send(event: JobEvent): void;
  cancelled(): boolean;
  candidate(id: string | null): DriverCandidate | undefined;
  deviceName(id: DeviceId): string;
  log(level: LogLevel, message: string, deviceId: DeviceId | null): void;
  /** A dry run confirmed a candidate: the backend stores the new verdict and signature. */
  onChecked(candidate: DriverCandidate, verdict: DriverCandidate["verdict"], signature: SignatureInfo): void;
  /** The helper changed the system: one history entry per device. */
  onHistory(entries: HistoryEntry[]): void;
}

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

let jobCounter = 0;

/** Runs a plan the way `execute_plan` would, event by event; rejects like it on job-wide failures. */
export async function runFakeJob(ctx: FakeJobContext): Promise<JobSummary> {
  const { plan, scenario, send } = ctx;
  const jobId = `job-${Date.now().toString(36)}-${++jobCounter}`;
  const pace = scenario === "slow" ? 4 : 1;
  const step = (ms: number) => wait(ms * pace);
  const outcomes: (ItemOutcome | null)[] = plan.items.map(() => null);
  const log = (level: LogLevel, message: string, item: number | null) => {
    send({ kind: "log", data: { level, message } });
    const device = item === null ? null : (plan.items[item]?.devices[0] ?? null);
    ctx.log(level, message, device);
  };
  const done = (item: number, outcome: ItemOutcome) => {
    outcomes[item] = outcome;
    send({ kind: "itemDone", data: { item, candidate: plan.items[item]?.candidateId ?? null, outcome } });
  };

  send({ kind: "started", data: { jobId, dryRun: plan.dryRun } });
  log("info", `Job started: ${plan.items.length} item(s), fingerprint ${plan.fingerprint.slice(0, 12)}…`, null);
  await step(300);

  // App side: download, verify, extract, check the catalog, rank (11.2 steps 1 to 10).
  for (const [i, item] of plan.items.entries()) {
    if (item.kind !== "install") continue;
    if (ctx.cancelled()) {
      done(i, { result: "cancelled" });
      continue;
    }
    const candidate = ctx.candidate(item.candidateId);
    const total = candidate?.package?.sizeBytes ?? 6_400_000;
    send({ kind: "stage", data: { item: i, stage: "downloading" } });
    for (let k = 1; k <= 8 && !ctx.cancelled(); k++) {
      await step(180);
      send({ kind: "progress", data: { item: i, doneBytes: Math.round((total * k) / 8), totalBytes: total } });
    }
    if (ctx.cancelled()) {
      log("info", "Cancelled during the download; the partial file was deleted.", i);
      done(i, { result: "cancelled" });
      continue;
    }
    log("info", `Downloaded ${candidate?.package?.fileName ?? "the package"} (${total} bytes).`, i);
    send({ kind: "stage", data: { item: i, stage: "verifying" } });
    await step(400);
    if (scenario === "failed" && i === 0) {
      log("error", "SHA-256 of the download does not match the published hash. The file was deleted.", i);
      done(i, {
        result: "blocked",
        detail: error("hashMismatch", "The download does not match the hash its source published.", "sha256 mismatch"),
      });
      continue;
    }
    log("info", "The size and the published SHA-256 match.", i);
    for (const stage of ["extracting", "verifyingCatalog", "ranking"] as const) {
      send({ kind: "stage", data: { item: i, stage } });
      await step(350);
    }
    log("info", "Catalog signed by Microsoft Windows Hardware Compatibility Publisher; every file is in the catalog.", i);
    if (plan.dryRun) {
      const signature: SignatureInfo = {
        kind: "whql",
        signer: "Microsoft Windows Hardware Compatibility Publisher",
        issuer: "Microsoft Windows Third Party Component CA 2014",
        certSha256: randomHex(64),
        signedAt: iso(Date.now() - 40 * DAY),
        ekus: ["1.3.6.1.5.5.7.3.3", "1.3.6.1.4.1.311.10.3.5"],
      };
      const verdict = candidate?.verdict === "needsPackage" ? "betterRank" : (candidate?.verdict ?? "newer");
      log("info", `Windows ranks it ${verdict === "betterRank" ? "better than" : "against"} the installed driver.`, i);
      if (candidate !== undefined) ctx.onChecked(candidate, verdict, signature);
      done(i, { result: "wouldInstall", detail: { devices: item.devices, alsoAffected: item.alsoAffected, verdict, signature } });
    }
  }

  const summary = (restorePointSequence: number | null, rebootRequired: boolean): JobSummary => ({
    jobId,
    dryRun: plan.dryRun,
    outcomes: outcomes.map((o) => o ?? { result: "cancelled" }),
    rebootRequired,
    restorePointSequence,
    restorePointReused: plan.restorePoint.state === "mayBeSkipped" && restorePointSequence !== null,
  });

  const pending = plan.items.map((_, i) => i).filter((i) => outcomes[i] === null);
  if (plan.dryRun || pending.length === 0) {
    log("info", "Job ended.", null);
    return summary(null, false);
  }

  // Helper side: elevation, staging, its own dialog, restore point, backup, install.
  send({ kind: "stage", data: { item: null, stage: "awaitingElevation" } });
  log("info", "Asking Windows for elevation (UAC).", null);
  await step(1800);
  if (scenario === "denied") {
    log("warn", "Elevation was declined; nothing changed.", null);
    throw error("elevationDenied", "Windows did not get permission to make changes.", "ShellExecuteExW: ERROR_CANCELLED (0x000004C7)");
  }
  if (ctx.cancelled()) {
    for (const i of pending) done(i, { result: "cancelled" });
    log("info", "Cancelled before the helper started; nothing changed.", null);
    return summary(null, false);
  }
  send({ kind: "stage", data: { item: null, stage: "staging" } });
  log("info", "Helper started; the staged copies match their hashes.", null);
  await step(900);
  log("info", "The helper's confirmation was accepted.", null);

  const onlyBackups = pending.every((i) => plan.items[i]?.kind === "deleteBackup");
  let sequence: number | null = null;
  if (!onlyBackups) {
    send({ kind: "stage", data: { item: null, stage: "creatingRestorePoint" } });
    await step(1200);
    if (plan.restorePoint.state === "disabled") {
      log("warn", "System Protection is off: no restore point. Continuing, as agreed.", null);
    } else {
      sequence = 40 + Math.floor(Math.random() * 20);
      log("info", `Restore point #${sequence} ${plan.restorePoint.state === "mayBeSkipped" ? "reused" : "created"}.`, null);
    }
  }

  let reboot = false;
  const entries: HistoryEntry[] = [];
  for (const i of pending) {
    const item = plan.items[i];
    if (item === undefined) continue;
    if (ctx.cancelled()) {
      done(i, { result: "cancelled" });
      continue;
    }
    if (item.kind !== "deleteBackup" && item.kind !== "reinstall") {
      send({ kind: "stage", data: { item: i, stage: "backingUp" } });
      await step(500);
    }
    send({ kind: "stage", data: { item: i, stage: "installing" } });
    await step(1100);
    if (scenario === "failed" && i === pending[pending.length - 1] && pending.length > 0 && plan.items.length > 1) {
      log("error", "DiInstallDriverW failed with 0xE0000203 (ERROR_NO_DRIVER_SELECTED).", i);
      const failure = error("installFailed", "Windows did not install the driver. Nothing changed for this device.", "DiInstallDriverW 0xE0000203");
      done(i, { result: "failed", detail: failure });
      continue;
    }
    send({ kind: "stage", data: { item: i, stage: "finalizing" } });
    await step(400);
    const adds = item.kind === "install" || item.kind === "rollback";
    const published = adds ? `oem${100 + Math.floor(Math.random() * 80)}.inf` : null;
    const rebootRequired = item.risks.includes("rebootLikely");
    reboot ||= rebootRequired;
    const report = { publishedInf: published, devicesUpdated: item.kind === "deleteBackup" ? [] : item.devices, alsoUpdated: item.alsoAffected, rebootRequired };
    const outcome: ItemOutcome = item.kind === "rollback" ? { result: "rolledBack", detail: report } : { result: "installed", detail: report };
    const message = {
      install: `Installed ${published ?? "the package"}; the device uses it.`,
      rollback: `Rolled back to ${item.to.version ?? "the previous driver"}; the device uses ${published ?? "it"}.`,
      deleteBackup: "Backup deleted.",
      remove: "The driver was removed; its backup was kept.",
      reinstall: "The same driver was installed again.",
    }[item.kind];
    log("info", message, i);
    done(i, outcome);
    for (const device of [...item.devices, ...item.alsoAffected]) {
      const id = `h-${randomHex(10)}`;
      entries.push({
        id,
        jobId,
        at: iso(Date.now()),
        action: item.kind === "deleteBackup" ? "backupDeleted" : item.kind,
        reverts: item.historyId,
        deviceId: device,
        deviceName: ctx.deviceName(device),
        source: ctx.candidate(item.candidateId)?.source ?? null,
        from: item.kind === "deleteBackup" ? null : item.from,
        to: item.kind === "deleteBackup" || (item.kind === "remove" && item.to.infName === null) ? null : { ...item.to, infName: published ?? item.to.infName },
        packageSha256: item.kind === "install" ? randomHex(64) : null,
        publishedInf: published,
        packageAddedByJob: item.kind === "install",
        backupDir: (item.kind === "install" || item.kind === "remove") && item.from !== null ? `backups\\${id}` : null,
        restorePointSequence: sequence,
        outcome,
        rollback:
          item.kind === "install" || item.kind === "remove"
            ? { state: "available" }
            : { state: "unavailable", reason: "This entry cannot be rolled back." },
      });
    }
  }
  if (sequence !== null) {
    send({ kind: "stage", data: { item: null, stage: "finalizing" } });
    await step(300);
  }
  ctx.onHistory(entries);
  log("info", "Job ended.", null);
  return summary(sequence, reboot);
}

// History and log ------------------------------------------------------------------------

function snapshotOf(view: DeviceView, version: string, date: string): DriverSnapshot {
  return {
    infName: view.device.driver?.infName ?? null,
    provider: view.device.driver?.provider ?? null,
    version,
    date,
    signature: "whql",
  };
}

/**
 * History for the preview: an install that can be rolled back, one that was rolled back (its
 * backup still kept), one whose backup was deleted, and a failed one. Built over the
 * inventory's third-party drivers, so it applies to any snapshot.
 */
export function seedHistory(views: readonly DeviceView[], now = Date.now()): HistoryEntry[] {
  const thirdParty = views.filter((v) => v.device.state.present && v.device.driver !== null && v.device.driver.inbox === null);
  const pick = (i: number) => thirdParty[i % Math.max(1, thirdParty.length)];
  const entries: HistoryEntry[] = [];
  const add = (entry: Omit<HistoryEntry, "deviceName">, view: DeviceView) =>
    entries.push({ ...entry, deviceName: view.device.name });
  const installed = (inf: string, devices: DeviceId[]): ItemOutcome => ({
    result: "installed",
    detail: { publishedInf: inf, devicesUpdated: devices, alsoUpdated: [], rebootRequired: false },
  });

  const a = pick(0);
  const b = pick(1);
  const c = pick(2);
  const d = pick(3);
  if (a === undefined || b === undefined || c === undefined || d === undefined) return [];
  const current = (v: DeviceView): DriverSnapshot => ({
    infName: v.device.driver?.infName ?? null,
    provider: v.device.driver?.provider ?? null,
    version: v.device.driver?.version ?? null,
    date: v.device.driver?.date ?? null,
    signature: v.device.driver?.signature?.kind ?? "whql",
  });

  // C: installed 30 days ago; its backup deleted 20 days ago.
  add({
    id: "h-seed-c1", jobId: "job-seed-1", at: iso(now - 30 * DAY), action: "install", reverts: null, deviceId: c.device.id,
    source: "windows-update", from: snapshotOf(c, "30.0.100.9805", "2023-11-02"), to: current(c),
    packageSha256: randomHex(64), publishedInf: "oem61.inf", packageAddedByJob: true, backupDir: "backups\\h-seed-c1",
    restorePointSequence: 38, outcome: installed("oem61.inf", [c.device.id]), rollback: { state: "available" },
  }, c);
  add({
    id: "h-seed-c2", jobId: "job-seed-2", at: iso(now - 20 * DAY), action: "backupDeleted", reverts: "h-seed-c1", deviceId: c.device.id,
    source: null, from: null, to: null, packageSha256: null, publishedInf: null, packageAddedByJob: false, backupDir: null,
    restorePointSequence: null, outcome: installed("oem61.inf", []), rollback: { state: "unavailable", reason: "This entry deleted a backup." },
  }, c);
  // B: installed 12 days ago, rolled back 11 days ago; its backup is still kept.
  add({
    id: "h-seed-b1", jobId: "job-seed-3", at: iso(now - 12 * DAY), action: "install", reverts: null, deviceId: b.device.id,
    source: "microsoft-update-catalog", from: current(b), to: snapshotOf(b, "6.0.9600.1", "2025-02-14"),
    packageSha256: randomHex(64), publishedInf: "oem88.inf", packageAddedByJob: true, backupDir: "backups\\h-seed-b1",
    restorePointSequence: 40, outcome: installed("oem88.inf", [b.device.id]), rollback: { state: "available" },
  }, b);
  add({
    id: "h-seed-b2", jobId: "job-seed-4", at: iso(now - 11 * DAY), action: "rollback", reverts: "h-seed-b1", deviceId: b.device.id,
    source: null, from: snapshotOf(b, "6.0.9600.1", "2025-02-14"), to: current(b), packageSha256: null, publishedInf: null,
    packageAddedByJob: false, backupDir: null, restorePointSequence: 41,
    outcome: { result: "rolledBack", detail: { publishedInf: null, devicesUpdated: [b.device.id], alsoUpdated: [], rebootRequired: false } },
    rollback: { state: "unavailable", reason: "This entry is a rollback." },
  }, b);
  // D: a failed install 2 days ago.
  add({
    id: "h-seed-d1", jobId: "job-seed-5", at: iso(now - 2 * DAY), action: "install", reverts: null, deviceId: d.device.id,
    source: "windows-update", from: current(d), to: snapshotOf(d, "11.0.6000.12", "2025-08-20"), packageSha256: randomHex(64),
    publishedInf: null, packageAddedByJob: false, backupDir: null, restorePointSequence: 42,
    outcome: { result: "failed", detail: error("installFailed", "Windows did not install the driver.", "DiInstallDriverW 0xE000022D") },
    rollback: { state: "unavailable", reason: "Nothing changed, so there is nothing to roll back." },
  }, d);
  // A: installed 5 days ago; can be rolled back.
  add({
    id: "h-seed-a1", jobId: "job-seed-6", at: iso(now - 5 * DAY), action: "install", reverts: null, deviceId: a.device.id,
    source: "windows-update", from: snapshotOf(a, "23.40.0.4", "2024-03-01"), to: current(a), packageSha256: randomHex(64),
    publishedInf: "oem57.inf", packageAddedByJob: true, backupDir: "backups\\h-seed-a1", restorePointSequence: 43,
    outcome: installed("oem57.inf", [a.device.id]), rollback: { state: "available" },
  }, a);
  return entries;
}

/** Log records for the seeded history, plus app lines around it. */
export function seedLog(history: readonly HistoryEntry[], now = Date.now()): LogRecord[] {
  const records: LogRecord[] = [
    { at: iso(now - 31 * DAY), level: "info", message: "App started, version 0.1.0.", jobId: null, deviceId: null },
    { at: iso(now - 31 * DAY + 4000), level: "info", message: "Scan: 52 devices in 0.8 s.", jobId: null, deviceId: null },
  ];
  for (const e of history) {
    const t = Date.parse(e.at);
    const line = (offset: number, level: LogLevel, message: string, device = true): LogRecord => ({
      at: iso(t - offset),
      level,
      message,
      jobId: e.jobId,
      deviceId: device ? e.deviceId : null,
    });
    records.push(line(9000, "info", `Plan created for ${e.deviceName}.`, false));
    records.push(line(8000, "info", "Confirmed in the app; elevation granted; the helper's dialog was accepted.", false));
    if (e.restorePointSequence !== null) records.push(line(6000, "info", `Restore point #${e.restorePointSequence} created.`, false));
    if (e.action === "install") records.push(line(3000, "info", `Exported the current driver to ${e.backupDir ?? "no backup (in-box)"}.`));
    if (e.outcome.result === "failed") {
      records.push(line(1000, "error", `${e.outcome.detail.message} ${e.outcome.detail.detail ?? ""}`.trim()));
    } else if (e.action === "backupDeleted") {
      records.push(line(1000, "info", "Backup deleted."));
    } else {
      records.push(line(1000, "info", `${e.action === "rollback" ? "Rolled back" : "Installed"}; post-check passed.`));
    }
  }
  records.push({ at: iso(now - 2 * DAY + 60_000), level: "warn", message: "Microsoft Update Catalog: request timed out; retried once.", jobId: null, deviceId: null });
  return records.sort((x, y) => Date.parse(x.at) - Date.parse(y.at));
}

/** `list_log`: the newest `limit` records that match, oldest first. */
export function queryLog(records: readonly LogRecord[], query: LogQuery): LogRecord[] {
  const matching = records.filter(
    (r) => (query.job === null || r.jobId === query.job) && (query.device === null || r.deviceId === query.device),
  );
  return query.limit === null ? matching : matching.slice(-query.limit);
}
