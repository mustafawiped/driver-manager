// Sources, settings and the allow-list as the UI shows them. Pure functions.
import type { AllowedHost } from "../bindings/AllowedHost";
import type { HostPurpose } from "../bindings/HostPurpose";
import type { Settings } from "../bindings/Settings";
import type { SourceId } from "../bindings/SourceId";
import type { SourceInfo } from "../bindings/SourceInfo";
import type { VendorLink } from "../bindings/VendorLink";
import { tr } from "../i18n";

/** Names for a source the backend has not described (`list_sources` failed or is pending). */
const FALLBACK_NAMES: Readonly<Record<SourceId, string>> = {
  "windows-update": "Windows Update",
  "microsoft-update-catalog": "Microsoft Update Catalog",
  dell: "Dell",
  hp: "HP",
  lenovo: "Lenovo",
  asus: "ASUS",
  acer: "Acer",
  msi: "MSI",
  surface: "Microsoft Surface",
  nvidia: "NVIDIA",
  amd: "AMD",
  intel: "Intel",
  realtek: "Realtek",
  "driver-store": "Driver Store",
  "windows-old": "Windows.old",
  "local-folder": tr.search.localFolder,
};

/** Mirrors `SourceId::is_local`: reads this PC only and sends nothing anywhere. */
export function isLocalSource(id: SourceId): boolean {
  return id === "driver-store" || id === "windows-old" || id === "local-folder";
}

export function sourceName(id: SourceId, sources: readonly SourceInfo[]): string {
  return sources.find((s) => s.id === id)?.name ?? FALLBACK_NAMES[id];
}

/** Settings are the authority on what is on; `SourceInfo.enabled` was true when listed. */
export function isSourceEnabled(id: SourceId, settings: Settings | null, sources: readonly SourceInfo[]): boolean {
  const setting = settings?.sources.find((s) => s.id === id);
  return setting?.enabled ?? sources.find((s) => s.id === id)?.enabled ?? false;
}

/** The same settings with one source turned on or off. */
export function withSource(settings: Settings, id: SourceId, enabled: boolean): Settings {
  const known = settings.sources.some((s) => s.id === id);
  const sources = known
    ? settings.sources.map((s) => (s.id === id ? { ...s, enabled } : s))
    : [...settings.sources, { id, enabled }];
  return { ...settings, sources };
}

export type SourceKind = "network" | "linkOut" | "local";

/** Asked over the network, only linked to, or read from this PC (9.6, 9.8, 9.12). */
export function sourceKind(source: SourceInfo): SourceKind {
  if (isLocalSource(source.id)) return "local";
  if (source.tier === "linkOnly") return "linkOut";
  return "network";
}

export const SOURCE_KIND_TITLES: Readonly<Record<SourceKind, string>> = {
  network: tr.search.kindNetwork,
  linkOut: tr.search.kindLinkOut,
  local: tr.search.kindLocal,
};

export interface SourceGroup {
  kind: SourceKind;
  sources: SourceInfo[];
}

/** Sources by kind, each kind in the backend's priority order. Empty kinds are left out. */
export function groupSources(sources: readonly SourceInfo[]): SourceGroup[] {
  const order: SourceKind[] = ["network", "linkOut", "local"];
  return order
    .map((kind) => ({
      kind,
      sources: sources.filter((s) => sourceKind(s) === kind).sort((a, b) => a.priority - b.priority),
    }))
    .filter((g) => g.sources.length > 0);
}

export interface NoticeEntry {
  names: string[];
  sends: string;
}

/**
 * The first-run notice (D14): what each enabled source receives, as the backend states it
 * (`SourceInfo.sends`, ARCHITECTURE.md 9.11). Sources that receive the same thing, such as
 * the link-out vendors, share one entry, so the notice stays short without dropping any.
 */
export function noticeEntries(sources: readonly SourceInfo[], settings: Settings | null): NoticeEntry[] {
  const entries: NoticeEntry[] = [];
  for (const group of groupSources(sources)) {
    for (const s of group.sources) {
      if (!isSourceEnabled(s.id, settings, sources)) continue;
      const same = entries.find((e) => e.sends === s.sends);
      if (same === undefined) entries.push({ names: [s.name], sends: s.sends });
      else same.names.push(s.name);
    }
  }
  return entries;
}

/** "Dell", "Dell ve HP", "Dell, HP ve Lenovo". */
export function joinNames(names: readonly string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} ${tr.search.and} ${names[names.length - 1]}`;
}

export const PURPOSE_LABELS: Readonly<Record<HostPurpose, string>> = {
  metadata: tr.search.purposeMetadata,
  download: tr.search.purposeDownload,
  linkOut: tr.search.purposeLinkOut,
  assistant: tr.assistant.hostPurpose,
};

/**
 * The link may be opened: its host is on the allow-list for link-out (9.10). The backend
 * re-reads the URL and checks again in `open_link`; the UI only offers what will pass.
 */
export function isAllowedLink(link: VendorLink, allowlist: readonly AllowedHost[]): boolean {
  let url: URL;
  try {
    url = new URL(link.url);
  } catch {
    return false;
  }
  if (url.protocol !== "https:" || (url.port !== "" && url.port !== "443")) return false;
  const host = url.hostname.toLowerCase();
  return allowlist.some((h) => h.purpose === "linkOut" && h.host.toLowerCase() === host);
}

/** The host of a link, for display next to it. */
export function linkHost(link: VendorLink): string {
  try {
    return new URL(link.url).hostname;
  } catch {
    return link.url;
  }
}

/** The Catalog setting (D22): 1 by default, 2 only as an opt-in. */
export const CATALOG_CONCURRENCY = [1, 2] as const;
