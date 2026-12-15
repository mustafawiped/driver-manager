// A fake Phase 3 search for the browser preview: the sources, settings and allow-list the
// backend describes, and a timed stream of SearchEvents over whatever inventory the preview
// shows (the synthetic fixture or a local snapshot). Outcomes are assigned by device traits
// (missing driver, third-party, in-box kind, problem code), so every result state appears on
// any inventory. Candidates, reasons and coverage follow ARCHITECTURE.md 9.2, 9.12 and 10;
// versions, dates and update IDs are made up. Not shipped.
import type { AllowedHost } from "../bindings/AllowedHost";
import type { AppError } from "../bindings/AppError";
import type { CheckState } from "../bindings/CheckState";
import type { CoverageState } from "../bindings/CoverageState";
import type { Device } from "../bindings/Device";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceStatus } from "../bindings/DeviceStatus";
import type { DeviceUpdate } from "../bindings/DeviceUpdate";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { NoDriverExplanation } from "../bindings/NoDriverExplanation";
import type { QueryRecord } from "../bindings/QueryRecord";
import type { Reason } from "../bindings/Reason";
import type { SearchEvent } from "../bindings/SearchEvent";
import type { SearchRequest } from "../bindings/SearchRequest";
import type { SearchSummary } from "../bindings/SearchSummary";
import type { Settings } from "../bindings/Settings";
import type { SourceCoverage } from "../bindings/SourceCoverage";
import type { SourceId } from "../bindings/SourceId";
import type { SourceInfo } from "../bindings/SourceInfo";
import type { SourceReport } from "../bindings/SourceReport";
import type { StopReason } from "../bindings/StopReason";
import { currentLanguage } from "../i18n";

// Sources, settings, allow-list -----------------------------------------------------------

/** The backend's wording in the current language (dm-sources' `SENDS` texts). */
function text(tr: string, en: string): string {
  return currentLanguage() === "tr" ? tr : en;
}

/** `list_sources`: every `SourceId`, with dm-sources' "receives" wording. */
export function fixtureSources(settings: Settings): SourceInfo[] {
  const linkOut = text(
    "Uygulamadan hiçbir şey. Tarayıcı, sayfayı yalnızca kullanıcı bir bağlantıya tıkladığında açar.",
    "Nothing from the app. The browser opens the page only when the user clicks a link.",
  );
  const local = text(
    "Hiçbir şey: yalnızca bu bilgisayarda zaten bulunan sürücü paketlerini okur.",
    "Nothing: it only reads driver packages already on this PC.",
  );
  const rows: Omit<SourceInfo, "enabled">[] = [
    {
      id: "windows-update",
      name: "Windows Update",
      tier: "officialApi",
      priority: 1,
      sends: text(
        "Cihaz ve işletim sistemi verileri; bunları Windows Update Agent kendisi gönderir. Gönderilen verinin tam içeriği belgelenmemiştir.",
        "Device and operating system data, which the Windows Update Agent sends itself. What exactly it sends is not documented.",
      ),
    },
    {
      id: "microsoft-update-catalog",
      name: "Microsoft Update Catalog",
      tier: "fragileScrape",
      priority: 1,
      sends: text(
        "Aranan cihazların hardware ID ve compatible ID değerleri (ID merdiveninin L1-L3 düzeyleri; yalnızca sınıf ya da yalnızca üretici kimlikleri ve cihaz adları hiçbir zaman gönderilmez), sınırlı listeler için tırnak içinde işletim sistemi etiketleri, ayrıntıları okunan satırların güncelleme kimlikleri ve her aramada her Windows Update sonucunun güncelleme kimliği.",
        "The hardware IDs and compatible IDs of the devices searched for (levels L1-L3 of the ID ladder; class-only or vendor-only IDs and device names are never sent), operating system labels in quotes for limited lists, the update IDs of rows whose details are read, and the update ID of every Windows Update result in each search.",
      ),
    },
    {
      id: "dell",
      name: "Dell",
      tier: "officialCatalog",
      priority: 2,
      sends: text(
        "Katalog dizini, bu bilgisayarın modeline ait katalog ve seçilen paketler için istekler.",
        "The catalog index, the catalog for this PC's model, and requests for the chosen packages.",
      ),
    },
    {
      id: "hp",
      name: "HP",
      tier: "officialCatalog",
      priority: 2,
      sends: text(
        "Başvuru dosyasının yolunda platform kimliği ve Windows sürümü.",
        "The platform ID and Windows version in the path of the reference file.",
      ),
    },
    {
      id: "lenovo",
      name: "Lenovo",
      tier: "fragileScrape",
      priority: 2,
      sends: text("Katalog yolunda makine türü ve Windows sürümü.", "The machine type and Windows version in the catalog path."),
    },
    { id: "asus", name: "ASUS", tier: "linkOnly", priority: 2, sends: linkOut },
    { id: "acer", name: "Acer", tier: "linkOnly", priority: 2, sends: linkOut },
    { id: "msi", name: "MSI", tier: "linkOnly", priority: 2, sends: linkOut },
    { id: "surface", name: "Microsoft Surface", tier: "linkOnly", priority: 2, sends: linkOut },
    {
      id: "nvidia",
      name: "NVIDIA",
      tier: "fragileScrape",
      priority: 3,
      sends: text(
        "Sorguda ekran kartının pfid değeri ve işletim sisteminin osID değeri.",
        "The graphics card's pfid value and the operating system's osID value in the query.",
      ),
    },
    { id: "amd", name: "AMD", tier: "linkOnly", priority: 3, sends: linkOut },
    { id: "intel", name: "Intel", tier: "linkOnly", priority: 3, sends: linkOut },
    { id: "realtek", name: "Realtek", tier: "linkOnly", priority: 3, sends: linkOut },
    { id: "driver-store", name: "Driver Store", tier: "localCopy", priority: 4, sends: local },
    { id: "windows-old", name: "Windows.old", tier: "localCopy", priority: 4, sends: local },
    { id: "local-folder", name: text("Seçtiğiniz bir klasör", "A folder you chose"), tier: "localCopy", priority: 4, sends: local },
  ];
  return rows.map((r) => ({ ...r, enabled: settings.sources.find((s) => s.id === r.id)?.enabled ?? false }));
}

/** `Settings::default` (CONTRACTS.md 12), with the notice accepted or not. */
export function fixtureSettings(accepted: boolean): Settings {
  const off: SourceId[] = ["nvidia", "windows-old", "local-folder"];
  const ids: SourceId[] = [
    "windows-update", "microsoft-update-catalog", "dell", "hp", "lenovo", "asus", "acer", "msi", "surface",
    "nvidia", "amd", "intel", "realtek", "driver-store", "windows-old", "local-folder",
  ];
  return {
    sources: ids.map((id) => ({ id, enabled: !off.includes(id) })),
    privacyNoticeAccepted: accepted,
    defaultDryRun: false,
    catalogConcurrency: 1,
    assistant: { enabled: false, webResearch: true },
    language: null,
    autoUpdate: true,
  };
}

/** `get_allowlist`: ARCHITECTURE.md 9.10. */
export function fixtureAllowlist(): AllowedHost[] {
  const row = (host: string, source: SourceId | null, purpose: AllowedHost["purpose"], verified = true): AllowedHost => ({
    host,
    source,
    purpose,
    verified,
  });
  return [
    row("www.catalog.update.microsoft.com", "microsoft-update-catalog", "metadata", false),
    row("catalog.s.download.windowsupdate.com", "microsoft-update-catalog", "download", false),
    row("catalog.sf.dl.delivery.mp.microsoft.com", "microsoft-update-catalog", "download", false),
    row("downloads.dell.com", "dell", "metadata"),
    row("downloads.dell.com", "dell", "download"),
    row("hpia.hpcloud.hp.com", "hp", "metadata"),
    row("ftp.hp.com", "hp", "download"),
    row("download.lenovo.com", "lenovo", "metadata"),
    row("gfwsl.geforce.com", "nvidia", "metadata", false),
    row("us.download.nvidia.com", "nvidia", "download"),
    row("www.dell.com", "dell", "linkOut"),
    row("www.hp.com", "hp", "linkOut"),
    row("www.asus.com", "asus", "linkOut"),
    row("www.acer.com", "acer", "linkOut", false),
    row("www.msi.com", "msi", "linkOut", false),
    row("www.microsoft.com", "surface", "linkOut"),
    row("www.amd.com", "amd", "linkOut"),
    row("www.intel.com", "intel", "linkOut"),
    row("www.realtek.com", "realtek", "linkOut"),
    row("api.anthropic.com", null, "assistant"),
  ];
}

// Scenarios -------------------------------------------------------------------------------

export type SearchScenario = "complete" | "slow" | "incomplete" | "quickShort" | "offline" | "rejected";

interface ScenarioSpec {
  durationMs: number;
  /** The Catalog runs out of time after this share of its devices. */
  catalogStopsAfter: number | null;
  /** WUA and the Catalog fail on the network. */
  offline: boolean;
  /** `search_updates` rejects after this share of the stream. */
  rejectAt: number | null;
}

const SCENARIOS: Readonly<Record<SearchScenario, ScenarioSpec>> = {
  complete: { durationMs: 2400, catalogStopsAfter: null, offline: false, rejectAt: null },
  slow: { durationMs: 45_000, catalogStopsAfter: null, offline: false, rejectAt: null },
  incomplete: { durationMs: 3200, catalogStopsAfter: 0.7, offline: false, rejectAt: null },
  quickShort: { durationMs: 2400, catalogStopsAfter: 0.5, offline: false, rejectAt: null },
  offline: { durationMs: 1800, catalogStopsAfter: null, offline: true, rejectAt: null },
  rejected: { durationMs: 2400, catalogStopsAfter: null, offline: false, rejectAt: 0.35 },
};

export const SEARCH_REJECTED: AppError = {
  code: "busy",
  message: "A driver installation started, so the search stopped. Search again when it ends.",
  detail: null,
  retriable: true,
};

const NETWORK_FAILED: AppError = {
  code: "network",
  message: "The network is not available.",
  detail: "WinHTTP 12007 (ERROR_WINHTTP_NAME_NOT_RESOLVED) for www.catalog.update.microsoft.com",
  retriable: true,
};

const WUA_FAILED: AppError = {
  code: "platform",
  message: "Windows Update could not be reached.",
  detail: "IUpdateSearcher::EndSearch returned 0x8024402C (WU_E_PT_WINHTTP_NAME_NOT_RESOLVED)",
  retriable: true,
};

// Roles -------------------------------------------------------------------------------------

type Role =
  | "leftOut"
  | "wuOnlyFill"
  | "catalogFill"
  | "noSource"
  | "otherMaker"
  | "unidentified"
  | "storeBetter"
  | "catalogNewer"
  | "wuNewer"
  | "wuOptional"
  | "pending"
  | "upToDate"
  | "olderOnly"
  | "withdrawn"
  | "inboxBest"
  | "inboxUpToDate";

const THIRD_PARTY_ROLES: readonly Role[] = [
  "catalogNewer", "upToDate", "wuNewer", "pending", "olderOnly", "upToDate", "wuOptional", "withdrawn", "upToDate",
];
const MISSING_ROLES: readonly Role[] = ["catalogFill", "wuOnlyFill", "noSource", "otherMaker"];

function isLeftOut(view: DeviceView): boolean {
  const d = view.device;
  const id = d.id.toUpperCase();
  return (
    view.status === "noDriverNeeded" ||
    id.startsWith("ROOT\\") ||
    id.startsWith("SWD\\") ||
    d.className === "HIDClass" ||
    d.className === "SoftwareComponent" ||
    d.className === "Firmware" ||
    d.category === "processor"
  );
}

/** ARCHITECTURE.md 17: problem codes first, then missing drivers and Basic Display, then generic drivers. */
function priority(view: DeviceView): number {
  const d = view.device;
  if (d.state.problem !== null && view.status !== "missingDriver") return 0;
  if (view.status === "missingDriver") return d.category === "network" ? 1 : 2;
  if (d.driver?.inbox === "generic") return 3;
  return 4;
}

function assignRoles(views: readonly DeviceView[]): Map<DeviceId, Role> {
  const roles = new Map<DeviceId, Role>();
  let thirdParty = 0;
  let missing = 0;
  for (const view of views) {
    const d = view.device;
    let role: Role;
    if (isLeftOut(view)) role = "leftOut";
    else if (view.status === "missingDriver") {
      if (d.hardwareIds.length === 0) role = "unidentified";
      else if (d.driver?.inbox === "basicDisplay") role = "catalogFill";
      else role = MISSING_ROLES[missing++ % MISSING_ROLES.length] ?? "noSource";
    } else if (d.driver?.inbox === null && d.state.problem !== null) role = "storeBetter";
    else if (d.driver?.inbox === null) role = THIRD_PARTY_ROLES[thirdParty++ % THIRD_PARTY_ROLES.length] ?? "upToDate";
    else if (d.driver?.inbox === "generic") role = "inboxBest";
    else role = "inboxUpToDate";
    roles.set(d.id, role);
  }
  return roles;
}

// Candidate builders ----------------------------------------------------------------------

function hash(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return h >>> 0;
}

function hex(seed: string, length: number): string {
  let out = "";
  let h = hash(seed);
  while (out.length < length) {
    h = Math.imul(h ^ (h >>> 15), 2246822507) >>> 0;
    out += h.toString(16).padStart(8, "0");
  }
  return out.slice(0, length);
}

function guid(seed: string): string {
  const h = hex(seed, 32);
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

function newerVersion(version: string | null, seed: string): string {
  const parts = (version ?? "1.0.0.0").split(".").map((p) => Number.parseInt(p, 10) || 0);
  while (parts.length < 4) parts.push(0);
  const bump = 1 + (hash(seed) % 40);
  parts[3] = (parts[3] ?? 0) + bump * 7;
  parts[2] = (parts[2] ?? 0) + (hash(seed) % 3);
  return parts.join(".");
}

function laterDate(date: string | null, seed: string): string {
  const base = date === null ? Date.UTC(2023, 0, 10) : Date.parse(`${date}T00:00:00Z`);
  const days = 90 + (hash(seed) % 500);
  const later = Math.min(base + days * 86_400_000, Date.UTC(2026, 10, 20));
  return new Date(later).toISOString().slice(0, 10);
}

function provider(d: Device): string {
  const p = d.driver?.provider?.trim() || d.manufacturer?.trim() || "";
  if (p === "" || /^\(.*\)$/.test(p) || /^microsoft$/i.test(p)) return "Intel";
  return p.replace(/ Corporation$/i, "").replace(/\(R\)/g, "").trim();
}

function infClassOf(d: Device): string {
  return d.className ?? "System";
}

interface Context {
  now: string;
  cachedAt: string;
}

function base(d: Device, source: SourceId, ctx: Context, overrides: Partial<DriverCandidate>): DriverCandidate {
  return {
    id: `${source}:${hex(`${d.id}/${source}/${overrides.title ?? ""}`, 12)}`,
    deviceId: d.id,
    source,
    trust: source === "windows-update" ? "officialApi" : source === "driver-store" ? "localCopy" : "fragileScrape",
    title: "",
    provider: provider(d),
    version: null,
    date: null,
    matched: null,
    osApplicability: null,
    arch: "x64",
    infClass: infClassOf(d),
    optional: false,
    package: null,
    installMethod: "infPackage",
    signature: "whql",
    estimatedRank: null,
    verdict: "needsPackage",
    risks: [],
    reasons: [],
    notApplicable: null,
    osLabelClass: null,
    hiddenByDefault: false,
    dataAsOf: ctx.now,
    checkedAt: null,
    ...overrides,
  };
}

function matchReason(d: Device, position = 0): Reason | null {
  const id = d.hardwareIds[position];
  if (id === undefined) return null;
  const which = position === 0 ? "its most specific ID" : `number ${position + 1} in its list`;
  return { kind: "match", text: `Matches your device's hardware ID ${id}, ${which}.` };
}

function versionReason(d: Device, date: string, version: string | null): Reason {
  const installed = d.driver;
  const now = version === null ? `Dated ${date}; the version is known only after download.` : `Dated ${date}, version ${version}.`;
  const then =
    installed === null ? " No driver is installed." : ` Installed: ${installed.date ?? "no date"}, version ${installed.version ?? "unknown"}.`;
  return { kind: "version", text: `${now}${then}` };
}

const WHQL: Reason = { kind: "signature", text: "Signed by Microsoft (Windows Hardware Compatibility Publisher, WHQL)." };

function compact(reasons: (Reason | null)[]): Reason[] {
  return reasons.filter((r): r is Reason => r !== null);
}

function catalogPackage(seed: string) {
  const sha1 = hex(seed, 40);
  return {
    url: `https://catalog.s.download.windowsupdate.com/d/msdownload/update/driver/drvs/2025/09/${guid(seed)}_${sha1}.cab`,
    fileName: `${sha1}.cab`,
    sizeBytes: 180_000 + (hash(seed) % 9_000_000),
    hashes: [{ algorithm: "sha1" as const, hex: sha1 }, { algorithm: "sha256" as const, hex: hex(`${seed}/256`, 64) }],
    format: "cab" as const,
  };
}

function catalogTitle(d: Device, version: string): string {
  return `${provider(d)} - ${infClassOf(d)} - ${version}`;
}

/** A Catalog row found by hardware ID: an estimate until the package is checked. */
function catalogOffer(d: Device, ctx: Context, verdict: DriverCandidate["verdict"], extra: Partial<DriverCandidate> = {}) {
  const version = newerVersion(d.driver?.version ?? null, `${d.id}/cat`);
  const date = laterDate(d.driver?.date ?? null, `${d.id}/cat`);
  return base(d, "microsoft-update-catalog", ctx, {
    title: catalogTitle(d, version),
    version,
    date,
    matched: d.hardwareIds[0] === undefined ? null : { id: d.hardwareIds[0], kind: "hardwareId", position: 0 },
    osApplicability: "Windows 11 Client, version 24H2 and later, Servicing Drivers",
    osLabelClass: "current",
    package: catalogPackage(`${d.id}/cat`),
    verdict,
    risks: ["fragileSource", "notOfferedByWindowsUpdate"],
    reasons: compact([
      matchReason(d),
      verdict === "fillsMissing"
        ? { kind: "version", text: "Fills the missing driver; Windows still ranks it after download." }
        : { kind: "version", text: "Windows would probably rank it the same as the installed driver, and it is newer." },
      versionReason(d, date, version),
      WHQL,
      { kind: "source", text: "Found in the Microsoft Update Catalog by your device's hardware ID. Windows Update has not offered it to this PC." },
    ]),
    dataAsOf: ctx.cachedAt,
    ...extra,
  });
}

function wuOffer(d: Device, ctx: Context, verdict: DriverCandidate["verdict"], extra: Partial<DriverCandidate> = {}) {
  const version = newerVersion(d.driver?.version ?? null, `${d.id}/wu`);
  const date = laterDate(d.driver?.date ?? null, `${d.id}/wu`);
  const onlyWu = extra.installMethod === "windowsUpdateOnly";
  return base(d, "windows-update", ctx, {
    title: `${provider(d)} - ${infClassOf(d)} - ${version}`,
    date,
    matched: d.hardwareIds[0] === undefined ? null : { id: d.hardwareIds[0], kind: "hardwareId", position: 0 },
    package: onlyWu ? null : catalogPackage(`${d.id}/wu`),
    verdict,
    reasons: compact([
      matchReason(d),
      versionReason(d, date, null),
      WHQL,
      extra.optional
        ? { kind: "source", text: "Optional update from Windows Update." }
        : { kind: "source", text: "Offered by Windows Update for this PC." },
      onlyWu
        ? {
            kind: "source",
            text: "Windows Update has this driver for this PC, but there is no public download. Install it from Settings > Windows Update.",
          }
        : null,
    ]),
    ...extra,
  });
}

function storeCandidate(d: Device, ctx: Context, verdict: DriverCandidate["verdict"]) {
  const version = newerVersion(d.driver?.version ?? null, `${d.id}/store`);
  const date = laterDate(d.driver?.date ?? null, `${d.id}/store`);
  return base(d, "driver-store", ctx, {
    title: `${d.driver?.description ?? d.name} (${provider(d)})`,
    version,
    date,
    matched: d.hardwareIds[0] === undefined ? null : { id: d.hardwareIds[0], kind: "hardwareId", position: 0 },
    installMethod: "localPackage",
    estimatedRank: 0x00ff_0000,
    verdict,
    reasons: compact([
      matchReason(d),
      {
        kind: "version",
        text: "Windows ranks it better than the installed driver: a hardware-ID match beats the installed compatible-ID match.",
      },
      versionReason(d, date, version),
      WHQL,
      { kind: "source", text: "Already on this PC (Driver Store); ranked by Windows." },
    ]),
  });
}

function legacyCandidate(d: Device, ctx: Context, hidden: boolean) {
  const version = "6.3.9600.17016";
  return base(d, "microsoft-update-catalog", ctx, {
    title: catalogTitle(d, version),
    version,
    date: "2016-04-12",
    matched: d.hardwareIds[1] === undefined ? null : { id: d.hardwareIds[1], kind: "hardwareId", position: 1 },
    osApplicability: "Windows 8.1 and later drivers",
    osLabelClass: "legacy81",
    package: catalogPackage(`${d.id}/legacy`),
    verdict: "newer",
    risks: ["fragileSource", "notOfferedByWindowsUpdate", "builtForOlderWindows"],
    hiddenByDefault: hidden,
    reasons: compact([
      matchReason(d, 1),
      {
        kind: "warning",
        text: "Made for Windows 7/8.1, signed by Microsoft. Windows Update does not offer it for this Windows version. Released 2016-04-12; the driver that ships with Windows is the in-box alternative.",
      },
      WHQL,
      { kind: "source", text: "Found in the Microsoft Update Catalog under a Windows 8.1 label." },
    ]),
    dataAsOf: ctx.cachedAt,
  });
}

function notApplicableRow(d: Device, ctx: Context, reason: "detailsGate" | "infClass" | "architecture") {
  const version = newerVersion(d.driver?.version ?? null, `${d.id}/na/${reason}`);
  return base(d, "microsoft-update-catalog", ctx, {
    title:
      reason === "infClass"
        ? `${provider(d)} - Extension - ${version}`
        : reason === "architecture"
          ? `${provider(d)} - ${infClassOf(d)} - ${version} (ARM64)`
          : catalogTitle(d, version),
    version,
    date: laterDate(d.driver?.date ?? null, `${d.id}/na`),
    arch: reason === "architecture" ? "arm64" : "x64",
    infClass: reason === "infClass" ? "Extension" : infClassOf(d),
    osLabelClass: "current",
    verdict: "notApplicable",
    notApplicable: reason,
    risks: ["fragileSource"],
    hiddenByDefault: true,
    reasons: [
      {
        kind: "compatibility",
        text:
          reason === "detailsGate"
            ? "The Catalog's details page does not list any of this device's IDs."
            : reason === "infClass"
              ? "An extension package: it adds to the base driver and is never installed on its own."
              : "Built for ARM64, not for x64.",
      },
    ],
    dataAsOf: ctx.cachedAt,
  });
}

// Per-device plan -------------------------------------------------------------------------

interface Contribution {
  source: SourceId;
  candidates: DriverCandidate[];
  results: number;
  queries: QueryRecord[];
  state: CoverageState;
}

/** Complete, with a partition still capped: only its newest rows were read (the adapter's rule). */
function tooMany(c: Contribution): boolean {
  return c.state === "complete" && c.queries.some((q) => q.capped && q.partition !== null);
}

interface DevicePlan {
  view: DeviceView;
  role: Role;
  contributions: Contribution[];
  noDriver: NoDriverExplanation | null;
}

function catalogQueries(d: Device, ctx: Context, deeper: boolean, capped: boolean): QueryRecord[] {
  const id = d.hardwareIds[0];
  if (id === undefined) return [];
  const records: QueryRecord[] = [
    { level: "mostSpecific", id, partition: null, reportedTotal: 3, rows: 3, capped: false, cached: true, at: ctx.cachedAt },
  ];
  const vendorDevice = /^(PCI\\VEN_[0-9A-F]{4}&DEV_[0-9A-F]{4}|USB\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4})/i.exec(id)?.[1];
  if ((deeper || capped) && vendorDevice !== undefined) {
    records.push({ level: "withoutRevision", id: id.replace(/&REV_[0-9A-F]+$/i, ""), partition: null, reportedTotal: 41, rows: 25, capped: false, cached: false, at: ctx.now });
    records.push({ level: "vendorDevice", id: vendorDevice, partition: null, reportedTotal: 1000, rows: 25, capped: true, cached: false, at: ctx.now });
    for (const label of ['"Windows 11"', '"Windows 10"', '"Windows 8.1"', '"Windows 7"']) {
      const big = label === '"Windows 10"' && capped;
      records.push({
        level: "vendorDevice",
        id: vendorDevice,
        partition: label,
        reportedTotal: big ? 1000 : 140,
        rows: 25,
        capped: big,
        cached: false,
        at: ctx.now,
      });
    }
  }
  return records;
}

function planDevice(view: DeviceView, role: Role, ctx: Context, deeper: boolean, cappedCatalog: boolean): DevicePlan {
  const d = view.device;
  const contributions: Contribution[] = [];
  const add = (source: SourceId, candidates: DriverCandidate[], results = candidates.length, queries: QueryRecord[] = []) =>
    contributions.push({ source, candidates, results, queries, state: "complete" });
  const cq = (extra = false) => catalogQueries(d, ctx, deeper || extra, cappedCatalog);
  const storeCovers = d.driver === null || d.state.problem !== null || d.driver.inbox === "basicDisplay" || d.driver.inbox === "generic";
  let noDriver: NoDriverExplanation | null = null;

  switch (role) {
    case "leftOut":
      return { view, role, contributions, noDriver };
    case "wuOnlyFill":
      add("windows-update", [wuOffer(d, ctx, "fillsMissing", { installMethod: "windowsUpdateOnly" })]);
      add("microsoft-update-catalog", [], 0, cq());
      break;
    case "catalogFill":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", [catalogOffer(d, ctx, "fillsMissing")], 3, cq());
      break;
    case "noSource": {
      add("windows-update", [], 0);
      const gate = notApplicableRow(d, ctx, "architecture");
      add("microsoft-update-catalog", [gate], 2, cq(true));
      noDriver = {
        reason: "noOfficialSource",
        provisional: true,
        incomplete: false,
        evidence: [
          { source: "microsoft-update-catalog", candidate: gate.id, title: gate.title, step: "architecture", detail: "Built for ARM64, not for x64." },
        ],
      };
      break;
    }
    case "otherMaker": {
      add("windows-update", [], 0);
      const row = catalogOffer(d, ctx, "fillsMissing", {
        risks: ["fragileSource", "notOfferedByWindowsUpdate", "madeForOtherMaker"],
        hiddenByDefault: true,
        verdict: "needsPackage",
        provider: "Lenovo",
      });
      row.reasons = [...row.reasons, { kind: "warning", text: "Probably made for another maker's computers." }];
      add("microsoft-update-catalog", [row], 4, cq(true));
      noDriver = {
        reason: "oemTargetedOnly",
        provisional: true,
        incomplete: false,
        evidence: [
          { source: "microsoft-update-catalog", candidate: row.id, title: row.title, step: "package", detail: "Published by Lenovo, which is neither this PC's maker nor the chip's vendor." },
        ],
      };
      break;
    }
    case "unidentified":
      noDriver = { reason: "unidentified", provisional: true, incomplete: false, evidence: [] };
      add("windows-update", [], 0);
      break;
    case "storeBetter":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", [], 0, cq());
      break;
    case "catalogNewer":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", [catalogOffer(d, ctx, "newer"), notApplicableRow(d, ctx, "infClass")], 5, cq());
      break;
    case "wuNewer": {
      const wu = wuOffer(d, ctx, "newer");
      const cat = catalogOffer(d, ctx, "needsPackage", { version: newerVersion(d.driver?.version ?? null, `${d.id}/wu`), date: wu.date });
      cat.reasons = compact([matchReason(d), versionReason(d, cat.date ?? "", cat.version), WHQL, { kind: "source", text: "The same driver Windows Update offers, found in the Microsoft Update Catalog." }]);
      add("windows-update", [wu]);
      add("microsoft-update-catalog", [cat], 2, cq());
      break;
    }
    case "wuOptional":
      add("windows-update", [wuOffer(d, ctx, "newer", { optional: true, installMethod: "windowsUpdateOnly" })]);
      add("microsoft-update-catalog", [], 0, cq());
      break;
    case "pending":
      add("windows-update", [], 0);
      add(
        "microsoft-update-catalog",
        [
          catalogOffer(d, ctx, "needsPackage", {
            reasons: compact([
              matchReason(d, 1),
              { kind: "version", text: "It matches a less specific ID than the installed driver but is newer, so only its INF can tell which Windows prefers." },
              WHQL,
              { kind: "source", text: "Found in the Microsoft Update Catalog by your device's hardware ID." },
            ]),
            matched: d.hardwareIds[1] === undefined ? null : { id: d.hardwareIds[1], kind: "hardwareId", position: 1 },
          }),
        ],
        2,
        cq(),
      );
      break;
    case "upToDate":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", [], 1, cq());
      break;
    case "olderOnly":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", [legacyCandidate(d, ctx, false)], 3, cq(true));
      break;
    case "withdrawn": {
      add("windows-update", [], 0);
      const old = catalogOffer(d, ctx, "newer", {
        risks: ["fragileSource", "possiblyWithdrawn"],
        hiddenByDefault: true,
      });
      old.reasons = [
        ...old.reasons.filter((r) => r.kind !== "source"),
        { kind: "warning", text: "Windows Update offered this driver before and no longer does; Microsoft may have withdrawn it." },
      ];
      add("microsoft-update-catalog", [old], 2, cq());
      break;
    }
    case "inboxBest": {
      add("windows-update", [], 0);
      const gate = notApplicableRow(d, ctx, "detailsGate");
      add("microsoft-update-catalog", [gate], 1, cq());
      noDriver = {
        reason: "inboxIsBest",
        provisional: false,
        incomplete: false,
        evidence: [
          { source: "microsoft-update-catalog", candidate: gate.id, title: gate.title, step: "detailsGate", detail: "The Catalog's details page does not list any of this device's IDs." },
        ],
      };
      break;
    }
    case "inboxUpToDate":
      add("windows-update", [], 0);
      add("microsoft-update-catalog", hash(d.id) % 4 === 0 ? [notApplicableRow(d, ctx, "infClass")] : [], 1, cq());
      break;
  }
  if (storeCovers) {
    add("driver-store", role === "storeBetter" ? [storeCandidate(d, ctx, "betterRank")] : [], role === "storeBetter" ? 2 : 1);
  }
  return { view, role, contributions, noDriver };
}

// Status, as dm-pipeline computes it (ARCHITECTURE.md 10.5, 10.6) -------------------------

function countsAsUpdate(c: DriverCandidate): boolean {
  return (
    (c.verdict === "fillsMissing" || c.verdict === "betterRank" || c.verdict === "newer") &&
    !c.hiddenByDefault &&
    !c.risks.includes("builtForOlderWindows")
  );
}

function checkFrom(states: CoverageState[]): CheckState {
  if (states.length === 0) return "leftOut";
  if (states.every((s) => s === "notReached")) return "notCheckedYet";
  if (states.every((s) => s === "complete")) return "complete";
  return "partial";
}

function deviceUpdate(plan: DevicePlan, delivered: Contribution[], planned: number, final: boolean): DeviceUpdate {
  const v = plan.view;
  const candidates = delivered.flatMap((c) => c.candidates);
  const offered = candidates.filter(countsAsUpdate);
  // Source priority breaks ties: Windows Update first (D34), then the Catalog, then local copies.
  const order: SourceId[] = ["windows-update", "microsoft-update-catalog", "driver-store"];
  const best = [...offered].sort((a, b) => order.indexOf(a.source) - order.indexOf(b.source))[0] ?? null;
  const states = delivered.map((c) => c.state);
  while (states.length < planned) states.push("notReached");
  let check = checkFrom(states);
  if (!final && check === "notCheckedYet" && delivered.length > 0) check = "partial";
  // Every other source done, only the Catalog not reached: checked there when opened.
  if (
    check === "partial" &&
    delivered.length === planned &&
    delivered.every((c) => c.state === "complete" || (c.source === "microsoft-update-catalog" && c.state === "notReached"))
  ) {
    check = "catalogPending";
  }
  const pending = candidates.some((c) => c.verdict === "needsPackage" && !c.hiddenByDefault);
  let status: DeviceStatus = v.status;
  if (v.status !== "noDriverNeeded") {
    if (best !== null) status = "updateAvailable";
    else if (v.status === "missingDriver") status = "missingDriver";
    else if (check === "complete" && !pending) status = "upToDate";
    else status = "unknown";
  }
  const showReason = best === null && plan.noDriver !== null && delivered.length > 0;
  return {
    deviceId: v.device.id,
    status,
    check,
    noDriverReason: showReason ? (plan.noDriver?.reason ?? null) : null,
    bestCandidate: best?.id ?? null,
    bestCandidateInstallable: best !== null && best.installMethod !== "windowsUpdateOnly",
  };
}

// The stream ------------------------------------------------------------------------------

export interface DeviceExtras {
  candidates: DriverCandidate[];
  coverage: SourceCoverage[];
  noDriver: NoDriverExplanation | null;
}

export interface FakeSearch {
  /** Events with the time, in ms after the start, at which each is sent. */
  events: { at: number; event: SearchEvent }[];
  durationMs: number;
  summary: SearchSummary;
  /** `search_updates` rejects with this at `durationMs` instead of resolving. */
  error: AppError | null;
  /** What `get_device_detail` adds for a device once the event at that index has been sent. */
  extrasAfter(eventIndex: number, id: DeviceId): DeviceExtras | null;
}

const SOURCES_RUN: readonly SourceId[] = ["windows-update", "microsoft-update-catalog", "driver-store"];

export function planSearch(
  views: readonly DeviceView[],
  request: SearchRequest,
  scenario: SearchScenario,
  enabled: (id: SourceId) => boolean,
): FakeSearch {
  const spec = SCENARIOS[scenario];
  const T = request.searchDeeper ? Math.min(spec.durationMs, 2600) : spec.durationMs;
  const started = Date.now();
  const ctx: Context = {
    now: new Date(started).toISOString().replace(/\.\d{3}Z$/, "Z"),
    cachedAt: new Date(started - 6 * 3_600_000).toISOString().replace(/\.\d{3}Z$/, "Z"),
  };
  const at = (fraction: number) => new Date(started + fraction * T).toISOString().replace(/\.\d{3}Z$/, "Z");

  const inScope = request.devices === null ? views : views.filter((v) => request.devices?.includes(v.device.id));
  const ordered = [...inScope].sort((a, b) => priority(a) - priority(b));
  const roles = assignRoles(ordered);
  const plans = ordered.map((v) =>
    planDevice(v, roles.get(v.device.id) ?? "leftOut", ctx, request.searchDeeper, scenario === "incomplete"),
  );
  // A search that asks only some sources keeps the others' results (keep_other_sources).
  const running = SOURCES_RUN.filter((s) => enabled(s) && (request.sources === null || request.sources.includes(s)));
  for (const plan of plans) plan.contributions = plan.contributions.filter((c) => enabled(c.source));
  const kept = (plan: DevicePlan) => plan.contributions.filter((c) => !running.includes(c.source));

  // When each source delivers each device (D37: per device, as soon as the source is done).
  type Delivery = { at: number; plan: DevicePlan; contribution: Contribution };
  const deliveries: Delivery[] = [];
  const stopped = new Map<SourceId, StopReason>();
  const failedSources = new Set<SourceId>();
  const finishAt = new Map<SourceId, number>();
  const startAt = new Map<SourceId, number>([
    ["windows-update", 0.01],
    ["microsoft-update-catalog", 0.03],
    ["driver-store", 0.02],
  ]);

  const covered = (source: SourceId) =>
    running.includes(source) ? plans.filter((p) => p.contributions.some((c) => c.source === source)) : [];
  // Driver Store: local and fast, early.
  covered("driver-store").forEach((plan, i, all) => {
    const c = plan.contributions.find((x) => x.source === "driver-store");
    if (c) deliveries.push({ at: 0.05 + (0.15 * i) / Math.max(1, all.length), plan, contribution: c });
  });
  finishAt.set("driver-store", 0.22);
  // Windows Update: one WUA search, then every device at once (9.2).
  const wuPlans = covered("windows-update");
  if (spec.offline) {
    failedSources.add("windows-update");
    for (const plan of wuPlans) {
      const c = plan.contributions.find((x) => x.source === "windows-update");
      if (c) Object.assign(c, { state: "failed", candidates: [], results: 0 });
    }
    finishAt.set("windows-update", 0.4);
    wuPlans.forEach((plan) => {
      const c = plan.contributions.find((x) => x.source === "windows-update");
      if (c) deliveries.push({ at: 0.4, plan, contribution: c });
    });
  } else {
    wuPlans.forEach((plan, i, all) => {
      const c = plan.contributions.find((x) => x.source === "windows-update");
      if (c) deliveries.push({ at: 0.55 + (0.04 * i) / Math.max(1, all.length), plan, contribution: c });
    });
    finishAt.set("windows-update", 0.6);
  }
  // Catalog: device by device in priority order, one request at a time.
  const catPlans = covered("microsoft-update-catalog");
  // A search of one device (opening it) always finishes.
  const stops = spec.catalogStopsAfter !== null && request.devices === null;
  const stopAfter = stops ? Math.floor(catPlans.length * (spec.catalogStopsAfter ?? 1)) : catPlans.length;
  catPlans.forEach((plan, i, all) => {
    const c = plan.contributions.find((x) => x.source === "microsoft-update-catalog");
    if (c === undefined) return;
    if (spec.offline) {
      Object.assign(c, { state: "failed", candidates: [], results: 0, queries: [] });
      deliveries.push({ at: 0.3, plan, contribution: c });
      return;
    }
    if (i >= stopAfter) {
      Object.assign(c, { state: "notReached", candidates: [], results: 0, queries: [] });
      return;
    }
    if (scenario === "incomplete" && i === 1 && request.devices === null) Object.assign(c, { state: "failed", candidates: [], results: 0 });
    // A capped plain query is split by OS labels; a partition still capped is read for its
    // newest rows only, and the device counts as complete (`tooManyResults`).
    deliveries.push({ at: 0.1 + (0.84 * i) / Math.max(1, all.length), plan, contribution: c });
  });
  if (spec.offline) {
    failedSources.add("microsoft-update-catalog");
    finishAt.set("microsoft-update-catalog", 0.32);
  } else if (stops) {
    stopped.set("microsoft-update-catalog", "outOfTime");
    finishAt.set("microsoft-update-catalog", 0.8);
  } else {
    finishAt.set("microsoft-update-catalog", 0.96);
  }

  // Fold deliveries in time order into DeviceUpdated events and remember the detail after each.
  deliveries.sort((a, b) => a.at - b.at);
  const events: { at: number; event: SearchEvent }[] = [];
  for (const s of running) events.push({ at: (startAt.get(s) ?? 0) * T, event: { kind: "sourceStarted", data: s } });

  const delivered = new Map<DeviceId, Contribution[]>(plans.map((p) => [p.view.device.id, kept(p)]));
  // The detail a device has once the event that carries its update has been sent.
  const detailFor = new Map<SearchEvent, DeviceExtras>();
  const extrasOf = (plan: DevicePlan, list: Contribution[], final: boolean): DeviceExtras => ({
    candidates: list.flatMap((c) => c.candidates),
    coverage: list.map((c) => ({
      source: c.source,
      state: c.state,
      results: c.results,
      queries: c.queries,
      checkedAt: c.state === "notReached" ? null : ctx.now,
      dataAsOf: c.queries.some((q) => q.cached) ? ctx.cachedAt : ctx.now,
      tooManyResults: tooMany(c),
    })),
    noDriver:
      final && plan.noDriver !== null && !list.flatMap((c) => c.candidates).some(countsAsUpdate)
        ? { ...plan.noDriver, incomplete: list.some((c) => c.state !== "complete") }
        : null,
  });
  const finalUpdates = new Map<DeviceId, DeviceUpdate>();
  for (const d of deliveries) {
    const id = d.plan.view.device.id;
    const list = [...(delivered.get(id) ?? []), d.contribution];
    delivered.set(id, list);
    const reachable = d.plan.contributions.filter((c) => c.state !== "notReached").length;
    const final = list.length === reachable;
    const all = final ? d.plan.contributions : list;
    const update = deviceUpdate(d.plan, all, d.plan.contributions.length, final);
    if (final) finalUpdates.set(id, update);
    const event: SearchEvent = { kind: "deviceUpdated", data: update };
    events.push({ at: d.at * T, event });
    detailFor.set(event, extrasOf(d.plan, all, final));
  }

  // Reports per source (SourceReport counts add up to devices_planned).
  const reports: SourceReport[] = running.map((source) => {
    const plansFor = covered(source);
    const states = plansFor.map((p) => p.contributions.find((c) => c.source === source)?.state ?? "notReached");
    const count = (s: CoverageState) => states.filter((x) => x === s).length;
    const failed = failedSources.has(source);
    const queries = plansFor.flatMap((p) => p.contributions.find((c) => c.source === source)?.queries ?? []);
    const startFraction = startAt.get(source) ?? 0;
    const endFraction = finishAt.get(source) ?? 1;
    return {
      source,
      outcome: failed ? { state: "failed", detail: source === "windows-update" ? WUA_FAILED : NETWORK_FAILED } : { state: "ok" },
      candidates: plansFor.reduce((n, p) => n + (p.contributions.find((c) => c.source === source)?.candidates.length ?? 0), 0),
      elapsedMs: Math.round((endFraction - startFraction) * T),
      startedAt: at(startFraction),
      finishedAt: at(endFraction),
      stopped: stopped.get(source) ?? null,
      devicesPlanned: plansFor.length,
      devicesComplete: count("complete"),
      devicesPartial: count("partial"),
      devicesFailed: count("failed"),
      devicesNotReached: count("notReached"),
      devicesTooManyResults: plansFor.filter((p) => {
        const c = p.contributions.find((x) => x.source === source);
        return c !== undefined && tooMany(c);
      }).length,
      results: plansFor.reduce((n, p) => n + (p.contributions.find((c) => c.source === source)?.results ?? 0), 0),
      queries,
      dataAsOf: queries.some((q) => q.cached) ? ctx.cachedAt : ctx.now,
      metadataWentBack: scenario === "incomplete" && source === "microsoft-update-catalog",
    } satisfies SourceReport;
  });
  for (const report of reports) {
    events.push({ at: (finishAt.get(report.source) ?? 1) * T, event: { kind: "sourceFinished", data: report } });
  }
  events.sort((a, b) => a.at - b.at);

  // Devices no source reached at all, and the left-out ones, still get a final answer.
  for (const plan of plans) {
    const id = plan.view.device.id;
    if (finalUpdates.has(id)) continue;
    const update = deviceUpdate(plan, plan.contributions, plan.contributions.length, true);
    finalUpdates.set(id, update);
  }

  const finalExtras = new Map<DeviceId, DeviceExtras>();
  for (const plan of plans) finalExtras.set(plan.view.device.id, extrasOf(plan, plan.contributions, true));

  const rejectAt = spec.rejectAt;
  const keptEvents = rejectAt === null ? events : events.filter((e) => e.at <= rejectAt * T);

  return {
    events: keptEvents,
    durationMs: rejectAt === null ? T : rejectAt * T,
    summary: { sources: reports, devices: [...finalUpdates.values()] },
    error: rejectAt === null ? null : SEARCH_REJECTED,
    extrasAfter(eventIndex, id) {
      if (eventIndex >= keptEvents.length - 1 && rejectAt === null) return finalExtras.get(id) ?? null;
      let latest: DeviceExtras | null = null;
      for (let i = 0; i <= eventIndex && i < keptEvents.length; i++) {
        const event = keptEvents[i]?.event;
        if (event?.kind !== "deviceUpdated" || event.data.deviceId !== id) continue;
        latest = detailFor.get(event) ?? latest;
      }
      return latest;
    },
  };
}
