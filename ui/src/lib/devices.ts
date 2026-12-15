// Grouping, ordering, filtering and summary of the device inventory. Pure functions.
import type { Device } from "../bindings/Device";
import type { DeviceCategory } from "../bindings/DeviceCategory";
import type { DeviceView } from "../bindings/DeviceView";
import { CONDITION_LABELS, describeProblem, deviceConditions, isFailingDriver } from "./conditions";
import { CHECK_META, DRIVER_WARNING_META, WINDOWS_UPDATE_ONLY, bestIsWindowsUpdateOnly, checkDetail } from "./search";
import { STATUS_META, driverOrigin, signatureLabel } from "./status";
import { tr } from "../i18n";

const t = tr.devices;

/** Group order of the device list. */
export const CATEGORY_ORDER: readonly DeviceCategory[] = [
  "display", "network", "audio", "storage", "chipset", "processor", "input", "bluetooth",
  "usb", "camera", "biometric", "printer", "monitor", "firmware", "software", "other",
];

export interface DeviceGroup {
  /** Stable key of the setup class. */
  key: string;
  heading: string;
  category: DeviceCategory;
  /** The setup class name (`Keyboard`, `Mouse`, `HIDClass`), which refines the group's icon. */
  setupClass: string | null;
  views: DeviceView[];
}

const collator = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

const present = (value: string | null): value is string => value !== null && value.trim() !== "";

/** The class description, else the class name, else "Diğer cihazlar". */
export function groupHeading(device: Device): string {
  if (present(device.classDescription)) return device.classDescription;
  if (present(device.className)) return device.className;
  return t.otherDevices;
}

function groupKey(device: Device): string {
  if (present(device.className)) return `class:${device.className.toLowerCase()}`;
  if (present(device.classGuid)) return `guid:${device.classGuid.toLowerCase()}`;
  return "none";
}

/**
 * The name the app shows. When Windows has no friendly name or description and the scan
 * fell back to the instance ID, the driver's description names the device instead.
 */
export function displayName(device: Device): string {
  const description = device.driver?.description?.trim() ?? "";
  return device.name === device.id && description !== "" ? description : device.name;
}

/**
 * Splits a name into a head and a short trailing parenthesised suffix, such as "(COM3)", so
 * that the list can truncate the head and keep the suffix that tells otherwise identical
 * names apart. `tail` is null when there is no such suffix (at most 14 characters inside
 * the parentheses, none of them a parenthesis).
 */
export function splitNameSuffix(name: string): { head: string; tail: string | null } {
  const match = /^(.*\S)\s+(\([^()]{1,14}\))$/.exec(name);
  return match === null ? { head: name, tail: null } : { head: match[1] ?? name, tail: match[2] ?? null };
}

/**
 * The devices the list shows: hidden devices (`DN_NO_SHOW_IN_DM`) only when asked, as in
 * Device Manager. Disconnected devices come from the scan only when asked, so a hidden,
 * disconnected device follows both switches.
 */
export function listedViews(
  views: readonly DeviceView[],
  showHidden: boolean,
  showLeftOut = true,
): readonly DeviceView[] {
  if (showHidden && showLeftOut) return views;
  return views.filter((v) => (showHidden || !v.device.state.hidden) && (showLeftOut || v.check !== "leftOut"));
}

function byName(a: DeviceView, b: DeviceView): number {
  return collator.compare(displayName(a.device), displayName(b.device)) || collator.compare(a.device.id, b.device.id);
}

/** Groups by setup class, in `CATEGORY_ORDER`, then by heading; rows by name. */
export function groupDevices(views: readonly DeviceView[]): DeviceGroup[] {
  const groups = new Map<string, DeviceGroup>();
  for (const view of views) {
    const key = groupKey(view.device);
    let group = groups.get(key);
    if (!group) {
      group = {
        key,
        heading: groupHeading(view.device),
        category: view.device.category,
        setupClass: view.device.className,
        views: [],
      };
      groups.set(key, group);
    }
    group.views.push(view);
  }
  const rank = (c: DeviceCategory) => CATEGORY_ORDER.indexOf(c);
  // "Diğer cihazlar", the catch-all for devices without a setup class, ends its category.
  const catchAll = (g: DeviceGroup) => (g.key === "none" ? 1 : 0);
  return [...groups.values()]
    .map((g) => ({ ...g, views: [...g.views].sort(byName) }))
    .sort(
      (a, b) =>
        rank(a.category) - rank(b.category) ||
        catchAll(a) - catchAll(b) ||
        collator.compare(a.heading, b.heading) ||
        collator.compare(a.key, b.key),
    );
}

/**
 * Case folding for the filter, applied to the text and the query alike. Beyond
 * `toLowerCase`, Turkish capital İ lowers to "i" plus a combining dot (U+0307), which is
 * dropped, and dotless ı folds to "i", so "İşlemci", "işlemci", "ISI" and "ısı" meet on the
 * same letters whatever the system language.
 */
export function foldCase(text: string): string {
  return text.toLowerCase().replace(/̇/g, "").replace(/ı/g, "i");
}

const haystacks = new WeakMap<DeviceView, string>();

function haystack(view: DeviceView): string {
  let text = haystacks.get(view);
  if (text === undefined) {
    const d = view.device;
    text = [
      d.name, d.classDescription, d.className, d.manufacturer,
      d.driver?.provider, d.driver?.infName, d.driver?.version, d.driver?.description,
      d.id, ...d.hardwareIds, ...d.compatibleIds,
      // What the row and the detail panel say about the device, so "failed", "disabled",
      // "code 10" or "no driver" find it. "Unknown" is left out: before a search every
      // device has it, and it would hide a device Windows names "Unknown device".
      view.status === "unknown" ? null : STATUS_META[view.status].label,
      ...deviceConditions(d.state).map((condition) => condition.label),
      d.state.problem === null ? null : describeProblem(d.state.problem),
      // The driver's origin and signature, as the detail panel words them.
      d.driver === null ? t.noDriverInstalled : driverOrigin(d.driver.inbox),
      d.driver === null ? null : signatureLabel(d.driver.signature),
      d.driver?.signature?.signer,
      d.driver?.signature?.issuer,
      // What a search added to the row: how far it got, Windows Update only, warnings.
      CHECK_META[view.check].label,
      bestIsWindowsUpdateOnly(view) ? WINDOWS_UPDATE_ONLY : null,
      ...view.driverWarnings.flatMap((w) => [DRIVER_WARNING_META[w].label, DRIVER_WARNING_META[w].text]),
    ]
      .filter((part): part is string => typeof part === "string")
      .join("\n");
    text = foldCase(text);
    haystacks.set(view, text);
  }
  return text;
}

/**
 * Case-insensitive substring match (`foldCase`) over the name, class description, class
 * name, manufacturer, the driver's provider, INF name, version and description, the device
 * instance ID, hardware and compatible IDs, the status, condition and problem text the app
 * shows for the device, and the driver's origin, signature label, signer and issuer.
 */
export function matchesFilter(view: DeviceView, query: string): boolean {
  const q = foldCase(query.trim());
  return q === "" || haystack(view).includes(q);
}

/** The groups with only their matching rows; groups without a match are dropped. */
export function filterGroups(groups: readonly DeviceGroup[], query: string): DeviceGroup[] {
  if (query.trim() === "") return [...groups];
  return groups
    .map((g) => ({ ...g, views: g.views.filter((v) => matchesFilter(v, query)) }))
    .filter((g) => g.views.length > 0);
}

/**
 * An update search has run when any device carries what only a search gives: a check state
 * past "not searched", an "Up to date" or "Update available" status, or a best candidate
 * (ARCHITECTURE.md 10.6).
 */
export function searchHasRun(views: readonly DeviceView[]): boolean {
  return views.some(
    (v) => v.check !== "notSearched" || v.status === "upToDate" || v.status === "updateAvailable" || v.bestCandidate !== null,
  );
}

export interface SummarySentence {
  /**
   * `count` leads; a `finding` counts devices worth a look; a `note` says what the app has
   * not done yet, so it reads as its own line rather than as one more finding.
   */
  kind: "count" | "finding" | "note";
  text: string;
  /** Filter text that lists exactly the devices a finding counts; `null` for the others. */
  filter: string | null;
}

/**
 * Inventory summary as sentences: the count, then only the non-zero findings (each with the
 * filter that lists its devices), then, until a search runs, the one note that explains why
 * no row has an update status. While a search runs (`searching`), the findings it changes
 * are left out and a note says so: the summary is a live region, and it should speak when
 * the search ends, not at every device the search reaches.
 */
export function inventorySummary(views: readonly DeviceView[], searching = false): SummarySentence[] {
  if (views.length === 0) return [{ kind: "count", text: t.noneReported, filter: null }];
  const classes = new Set(views.map((v) => groupKey(v.device))).size;
  const sentences: SummarySentence[] = [
    {
      kind: "count",
      text: t.summaryCount(views.length, classes),
      filter: null,
    },
  ];

  const updates = searching ? 0 : views.filter((v) => v.status === "updateAvailable").length;
  if (updates > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryUpdates(updates),
      filter: STATUS_META.updateAvailable.label,
    });
  }

  const missing = searching ? 0 : views.filter((v) => v.status === "missingDriver").length;
  if (missing > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryMissing(missing),
      filter: STATUS_META.missingDriver.label,
    });
  }

  const failed = views.filter((v) => isFailingDriver(v.device.state.problem)).length;
  if (failed > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryFailed(failed),
      filter: CONDITION_LABELS.failed,
    });
  }

  const thirdParty = views.filter((v) => v.device.driver !== null && !v.device.driver.inbox).length;
  if (thirdParty > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryThirdParty(thirdParty),
      filter: t.thirdPartyFilter,
    });
  }

  if (searching) {
    sentences.push({ kind: "note", text: t.summarySearching, filter: null });
    return sentences;
  }

  // How far the last search got, stated plainly (D37, D40), never folded into a finding.
  const notChecked = views.filter((v) => v.check === "notCheckedYet").length;
  if (notChecked > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryNotChecked(notChecked),
      filter: CHECK_META.notCheckedYet.label,
    });
  }
  const partial = views.filter((v) => v.check === "partial").length;
  if (partial > 0) {
    sentences.push({
      kind: "finding",
      text: t.summaryPartial(partial),
      filter: CHECK_META.partial.label,
    });
  }

  const catalogPending = views.filter((v) => v.check === "catalogPending").length;
  if (catalogPending > 0) sentences.push({ kind: "note", text: t.summaryCatalogPending(catalogPending), filter: null });

  if (!searchHasRun(views)) sentences.push({ kind: "note", text: t.noSearchYet, filter: null });
  return sentences;
}

/**
 * The detail panel's line under the device name: the class, then the manufacturer. Windows'
 * placeholders for generic devices, such as "(Standard keyboards)", name no manufacturer
 * and are left out.
 */
export function deviceSubtitle(device: Device): string {
  const manufacturer = device.manufacturer?.trim() ?? "";
  const placeholder = /^\(.*\)$/.test(manufacturer);
  return manufacturer === "" || placeholder ? groupHeading(device) : `${groupHeading(device)}, ${manufacturer}`;
}

/** Compatible ID of a HID precision touchpad collection (D17; dm-pipeline `TOUCHPAD_ID`). */
export const TOUCHPAD_ID = "HID_DEVICE_UP:000D_U:0005";

const carriesTouchpadId = (device: Device) =>
  [...device.hardwareIds, ...device.compatibleIds].some((id) => id.toUpperCase() === TOUCHPAD_ID);

/**
 * Parents (upper-case instance IDs) of precision touchpad collections. A touchpad's HID
 * device also has a mouse collection with only generic mouse IDs; like the backend (D17),
 * the app recognises it as the touchpad collection's sibling.
 */
export function touchpadParents(views: readonly DeviceView[]): ReadonlySet<string> {
  const parents = new Set<string>();
  for (const { device } of views) {
    if (device.parent !== null && carriesTouchpadId(device)) parents.add(device.parent.toUpperCase());
  }
  return parents;
}

/** The device is a precision touchpad collection or a sibling of one. */
export function isTouchpadPart(device: Device, parents: ReadonlySet<string>): boolean {
  return carriesTouchpadId(device) || (device.parent !== null && parents.has(device.parent.toUpperCase()));
}

/**
 * The note that explains a device's badge, if it needs one. `touchpad`: the device is part
 * of a precision touchpad (`isTouchpadPart`), which explains why a mouse there is not
 * "No driver needed".
 */
export function statusNote(view: DeviceView, touchpad = false): string | null {
  switch (view.status) {
    case "noDriverNeeded":
      return view.device.driver === null
        ? t.noteRawMode
        : t.noteInbox;
    case "updateAvailable":
      return bestIsWindowsUpdateOnly(view) ? `${WINDOWS_UPDATE_ONLY}.` : null;
    case "missingDriver":
    case "upToDate":
      return view.check === "partial" || view.check === "notCheckedYet" ? CHECK_META[view.check].detail : null;
    case "unknown": {
      // Unknown after a complete check: only to-be-confirmed candidates (10.6).
      if (view.check === "complete") return t.noteToConfirm;
      if (view.check !== "notSearched") return checkDetail(view);
      const className = view.device.className?.toLowerCase();
      // D17 would call an in-box keyboard or mouse "No driver needed", but not on a touchpad.
      if (touchpad && (className === "mouse" || className === "keyboard") && (view.device.driver?.inbox ?? null) !== null) {
        return t.noteTouchpad(STATUS_META.noDriverNeeded.label);
      }
      return t.noSearchYet;
    }
    default:
      return null;
  }
}

/** The note for categories this app lists but never updates. */
export function categoryNote(category: DeviceCategory): string | null {
  switch (category) {
    case "firmware":
      return t.noteFirmware;
    case "software":
      return t.noteSoftware;
    default:
      return null;
  }
}
