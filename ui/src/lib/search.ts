// Wording and rules for update search results (Phase 3): check states, verdicts, trust tiers,
// risks, the no-driver reasons and coverage. Pure functions; the components choose icons.
// Every sentence here states only what the backend reported (D40: no inflated claims).
import type { CandidateId } from "../bindings/CandidateId";
import type { CheckState } from "../bindings/CheckState";
import type { CoverageState } from "../bindings/CoverageState";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceUpdate } from "../bindings/DeviceUpdate";
import type { DeviceView } from "../bindings/DeviceView";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import type { DriverWarning } from "../bindings/DriverWarning";
import type { IdLevel } from "../bindings/IdLevel";
import type { MemoryIntegrity } from "../bindings/MemoryIntegrity";
import type { NoDriverReason } from "../bindings/NoDriverReason";
import type { NotApplicableReason } from "../bindings/NotApplicableReason";
import type { OsLabelClass } from "../bindings/OsLabelClass";
import type { RiskFlag } from "../bindings/RiskFlag";
import type { ScreenStep } from "../bindings/ScreenStep";
import type { SearchDepth } from "../bindings/SearchDepth";
import type { StopReason } from "../bindings/StopReason";
import type { Verdict } from "../bindings/Verdict";
import { months } from "../i18n";
import { tr } from "../i18n";
import type { Tone } from "./status";

const T = tr.results;

// Check state ------------------------------------------------------------------------------

export interface CheckMeta {
  /** Shown on the row next to the badge; `null` where the badge already says it all. */
  label: string | null;
  /** One sentence for the detail panel. */
  detail: string;
}

/**
 * How far the search got for a device (D37). `complete` and `notSearched` carry no row label:
 * a final badge needs no qualifier, and before any search the summary says it once.
 */
export const CHECK_META: Readonly<Record<CheckState, CheckMeta>> = {
  notSearched: { label: null, detail: T.check.notSearchedDetail },
  notCheckedYet: { label: T.check.notCheckedYet, detail: T.check.notCheckedYetDetail },
  leftOut: { label: T.check.leftOut, detail: T.check.leftOutDetail },
  // True both while a search runs (some sources have answered) and after it (some never did).
  partial: { label: T.check.partial, detail: T.check.partialDetail },
  // Only the Catalog is still to ask (a Quick check's time ran out): no warning, no tick.
  catalogPending: { label: null, detail: T.check.catalogPendingDetail },
  complete: { label: null, detail: T.check.completeDetail },
};

/** Why a device was left out of the search (ARCHITECTURE.md 17, D17, D37). */
export function leftOutReason(view: DeviceView): string {
  const why = T.check.leftOutWhy;
  const enumerator = view.device.id.split("\\")[0]?.toUpperCase();
  if (enumerator === "ROOT") return why.root;
  if (enumerator === "SWD") return why.software;
  if (enumerator === "HID") return why.hid;
  if (view.status === "noDriverNeeded") return why.noDriverNeeded;
  return why.noSource;
}

/** The detail sentence for a device's check state; a left-out device says why. */
export function checkDetail(view: DeviceView): string {
  return view.check === "leftOut" ? leftOutReason(view) : CHECK_META[view.check].detail;
}

/** Applies one streamed result to a device row. */
export function applyUpdate(view: DeviceView, update: DeviceUpdate): DeviceView {
  return {
    ...view,
    status: update.status,
    check: update.check,
    noDriverReason: update.noDriverReason,
    bestCandidate: update.bestCandidate,
    bestCandidateInstallable: update.bestCandidateInstallable,
  };
}

/** The reverse of `applyUpdate`: a device row's search-dependent state, as an update. */
export function updateOf(view: DeviceView): DeviceUpdate {
  return {
    deviceId: view.device.id,
    status: view.status,
    check: view.check,
    noDriverReason: view.noDriverReason,
    bestCandidate: view.bestCandidate,
    bestCandidateInstallable: view.bestCandidateInstallable,
  };
}

/** What a running search is asked to cover: every device, or one ("Search deeper"). */
/** A whole-PC check (Quick or Detailed), or "Search deeper" for one device. */
export type SearchScope = { kind: "all"; depth: SearchDepth } | { kind: "device"; id: DeviceId };

/**
 * The rows as the list shows them: each streamed result applied; and while a search runs,
 * every device in its scope that has no result yet reads "not checked yet" (D37). Devices
 * that need no driver are always left out of the fan-out (D17), so they never wait.
 */
export function mergeUpdates(
  views: readonly DeviceView[],
  updates: ReadonlyMap<DeviceId, DeviceUpdate>,
  pending: { scope: SearchScope; reached: ReadonlySet<DeviceId> } | null,
): readonly DeviceView[] {
  if (updates.size === 0 && pending === null) return views;
  return views.map((v) => {
    const id = v.device.id;
    const update = updates.get(id);
    let next = update === undefined ? v : applyUpdate(v, update);
    const inScope = pending !== null && (pending.scope.kind === "all" || pending.scope.id === id);
    if (inScope && !pending.reached.has(id) && next.status !== "noDriverNeeded") {
      next = { ...next, check: "notCheckedYet" };
    }
    return next;
  });
}

/**
 * The row's best candidate is a Windows Update offer that only Windows Update can install.
 * The backend's best candidate always `counts_as_update`, so it is an offer; an offer that
 * is not installable is exactly a `WindowsUpdateOnly` one (`isInstallable` in api.ts). The
 * row needs no `DeviceDetail` to say it is available through Windows Update (ARCHITECTURE.md 19).
 */
export function bestIsWindowsUpdateOnly(view: DeviceView): boolean {
  return view.bestCandidate !== null && !view.bestCandidateInstallable;
}

export const WINDOWS_UPDATE_ONLY = T.windowsUpdateOnly;
export const WINDOWS_UPDATE_INSTRUCTION = T.windowsUpdateInstruction;
export const OPTIONAL_UPDATE = T.optionalUpdate;

// Verdicts ---------------------------------------------------------------------------------

/** Mirrors `Verdict::is_offer`. */
export function isOfferVerdict(verdict: Verdict): boolean {
  return verdict === "fillsMissing" || verdict === "betterRank" || verdict === "newer";
}

export const VERDICT_META: Readonly<Record<Verdict, { label: string; tone: Tone }>> = {
  fillsMissing: { label: T.verdict.fillsMissing, tone: "update" },
  betterRank: { label: T.verdict.betterRank, tone: "update" },
  newer: { label: T.verdict.newer, tone: "update" },
  needsPackage: { label: T.verdict.needsPackage, tone: "neutral" },
  same: { label: T.verdict.same, tone: "neutral" },
  older: { label: T.verdict.older, tone: "neutral" },
  lowerRank: { label: T.verdict.lowerRank, tone: "neutral" },
  notApplicable: { label: T.verdict.notApplicable, tone: "neutral" },
};

export type Certainty = "definitive" | "checked" | "estimate" | "pending" | "none";

/**
 * How sure the verdict is (10.2, 9.12). A Driver Store candidate carries the rank Windows
 * itself computed, so its verdict is definitive. Every other comparison before download is
 * an estimate from the source's metadata until a Check (dry run) ranks the downloaded package
 * on this PC (`checkedAt`); `needsPackage` is the open question itself, and a
 * `notApplicable` verdict is a fact from that metadata, not a comparison.
 */
export function verdictCertainty(c: DriverCandidate): Certainty {
  if (c.checkedAt !== null && c.verdict !== "notApplicable") return "checked";
  if (c.verdict === "needsPackage") return "pending";
  if (c.verdict === "notApplicable") return "none";
  return c.trust === "localCopy" ? "definitive" : "estimate";
}

export const CERTAINTY_TEXT: Readonly<Record<Certainty, string | null>> = {
  ...T.certainty,
  none: null,
};

// Sources and trust ------------------------------------------------------------------------

// ARCHITECTURE.md 19: candidates from a fragile source are labelled "from an undocumented source".
export const TRUST_LABELS = T.trust;

// Risks --------------------------------------------------------------------------------------

/**
 * Short labels for candidate risks. `fragileSource` is left out: the trust tier already says
 * it comes from an undocumented source, and a thing is said once.
 */
export const RISK_LABELS: Readonly<Record<RiskFlag, string | null>> = {
  ...T.risk,
  fragileSource: null,
};

export const OLDER_WINDOWS_TEXT = T.olderWindows;
export const POSSIBLY_WITHDRAWN_TEXT = T.possiblyWithdrawn;

export const OS_LABEL_TEXT: Readonly<Record<OsLabelClass, string>> = T.osLabel;

export const NOT_APPLICABLE_TEXT: Readonly<Record<NotApplicableReason, string>> = T.notApplicable;

/**
 * Why a candidate is listed only in the all-candidates view (`hidden_by_default`): not
 * applicable, possibly withdrawn (D34), or built for older Windows while a current driver
 * passes every check (D23).
 */
export function hiddenReason(c: DriverCandidate): string | null {
  if (c.notApplicable !== null) return NOT_APPLICABLE_TEXT[c.notApplicable];
  if (c.risks.includes("possiblyWithdrawn")) return POSSIBLY_WITHDRAWN_TEXT;
  if (c.risks.includes("builtForOlderWindows")) return OLDER_WINDOWS_TEXT;
  return null;
}

export interface CandidateGroups {
  best: DriverCandidate | null;
  /** Listed by default, best first is excluded; offers, then to-be-confirmed, then the rest. */
  others: DriverCandidate[];
  /** `BuiltForOlderWindows` candidates shown only after the per-device opt-in (D23). */
  older: DriverCandidate[];
  /** `hidden_by_default`: the rest of the all-candidates view. */
  hidden: DriverCandidate[];
}

function listOrder(c: DriverCandidate): number {
  if (isOfferVerdict(c.verdict)) return 0;
  if (c.verdict === "needsPackage") return 1;
  return 2;
}

/** Splits a device's candidates the way the detail panel lists them (ARCHITECTURE.md 19). */
export function candidateGroups(candidates: readonly DriverCandidate[], bestId: CandidateId | null): CandidateGroups {
  const best = bestId === null ? null : (candidates.find((c) => c.id === bestId) ?? null);
  const others: DriverCandidate[] = [];
  const older: DriverCandidate[] = [];
  const hidden: DriverCandidate[] = [];
  for (const c of candidates) {
    if (c === best) continue;
    if (c.hiddenByDefault) hidden.push(c);
    else if (c.risks.includes("builtForOlderWindows")) older.push(c);
    else others.push(c);
  }
  // A stable sort keeps the backend's order within each kind.
  others.sort((a, b) => listOrder(a) - listOrder(b));
  return { best, others, older, hidden };
}

// Why no driver (D30) ---------------------------------------------------------------------

export const NO_DRIVER_TEXT: Readonly<Record<NoDriverReason, string>> = T.noDriver;

/** In Phase 3 a provisional R3 rests on labels only (10.8). */
export const NO_DRIVER_PROVISIONAL_TEXT: Partial<Record<NoDriverReason, string>> = T.noDriverProvisional;

export function noDriverText(reason: NoDriverReason, provisional: boolean): string {
  return (provisional ? NO_DRIVER_PROVISIONAL_TEXT[reason] : undefined) ?? NO_DRIVER_TEXT[reason];
}

/** Said with every no-driver answer (D30): where the app looks, and where it never does. */
export const OFFICIAL_ONLY_TEXT = T.officialOnly;

export const SCREEN_STEP_LABELS: Readonly<Record<ScreenStep, string>> = T.screenStep;

// Coverage --------------------------------------------------------------------------------

export const COVERAGE_META: Readonly<Record<CoverageState, { label: string; tone: Tone }>> = {
  complete: { label: T.coverage.complete, tone: "ok" },
  partial: { label: T.coverage.partial, tone: "missing" },
  failed: { label: T.coverage.failed, tone: "problem" },
  notReached: { label: T.coverage.notReached, tone: "neutral" },
};

export const ID_LEVEL_LABELS: Readonly<Record<IdLevel, string>> = T.idLevel;

export const STOP_TEXT: Readonly<Record<StopReason, string>> = T.stop;

// Installed driver and system -------------------------------------------------------------

export const DRIVER_WARNING_META: Readonly<Record<DriverWarning, { label: string; text: string }>> = {
  driverPolicy2026: { label: T.driverPolicy2026, text: T.driverPolicy2026Text },
};

export const MEMORY_INTEGRITY_META: Readonly<Record<MemoryIntegrity, { label: string; note: string | null }>> = {
  running: { label: T.memoryIntegrityOn, note: null },
  notRunning: { label: T.memoryIntegrityOff, note: null },
  unknown: { label: tr.common.unknown, note: T.memoryIntegrityUnknownNote },
};

// Time ------------------------------------------------------------------------------------

/**
 * RFC 3339 time as local date and time, "13 Aralık 2026 14:02". `offsetMinutes` is the
 * local zone's offset as `Date.getTimezoneOffset` gives it; tests pass a fixed one.
 */
export function formatDateTime(rfc3339: string, offsetMinutes?: number): string {
  const ms = Date.parse(rfc3339);
  if (Number.isNaN(ms)) return rfc3339;
  const offset = offsetMinutes ?? new Date(ms).getTimezoneOffset();
  const local = new Date(ms - offset * 60_000);
  const hh = String(local.getUTCHours()).padStart(2, "0");
  const mm = String(local.getUTCMinutes()).padStart(2, "0");
  return T.dateTime(`${local.getUTCDate()} ${months()[local.getUTCMonth()]} ${local.getUTCFullYear()}`, `${hh}:${mm}`);
}

/** "41 sn", "2 dk 5 sn". */
export function formatDuration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return T.seconds(seconds);
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  return rest === 0 ? T.minutes(minutes) : T.minutesSeconds(minutes, rest);
}
