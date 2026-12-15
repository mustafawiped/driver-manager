// Decodes a PnP hardware ID such as `PCI\VEN_8086&DEV_A0F0&SUBSYS_00748086&REV_20` into
// labelled segments for the register-map decoder. Pure: no I/O, no DOM.
import { tr } from "../i18n";
import { vendorName, type VendorNamespace } from "./vendors";

export type BusKind = "pci" | "usb" | "hid" | "hdaudio" | "acpi" | "other";

export interface IdSegment {
  /** Field name in sentence case: "Veri yolu", "Üretici", "Cihaz", ... */
  label: string;
  /** The value exactly as written in the ID. */
  value: string;
  /** A plain meaning when one is certain, such as the vendor's name. */
  meaning: string | null;
  /** Half-open range of the whole segment, key included, in the original ID. */
  start: number;
  end: number;
}

export interface DecodedHardwareId {
  id: string;
  bus: BusKind;
  segments: IdSegment[];
}

type Key = "VEN" | "VID" | "DEV" | "PID" | "SUBSYS" | "REV" | "MI" | "COL" | "FUNC" | "CC";

const SEGMENT = tr.decoders.segment;

const LABELS: Record<Key, string> = {
  VEN: SEGMENT.vendor,
  VID: SEGMENT.vendor,
  DEV: SEGMENT.device,
  PID: SEGMENT.product,
  SUBSYS: SEGMENT.subsystem,
  REV: SEGMENT.revision,
  MI: SEGMENT.interface,
  COL: SEGMENT.collection,
  FUNC: SEGMENT.function,
  CC: SEGMENT.classCode,
};

/** Keys each bus writes into its IDs. A part outside this set makes the rest one segment. */
const KEYS: Record<Exclude<BusKind, "other">, readonly Key[]> = {
  pci: ["VEN", "DEV", "SUBSYS", "REV", "CC"],
  usb: ["VID", "PID", "REV", "MI"],
  hid: ["VID", "PID", "VEN", "DEV", "REV", "MI", "COL"],
  hdaudio: ["FUNC", "VEN", "DEV", "SUBSYS", "REV"],
  acpi: ["VEN", "DEV"],
};

const BUSES: Record<string, Exclude<BusKind, "other">> = {
  PCI: "pci",
  USB: "usb",
  HID: "hid",
  HDAUDIO: "hdaudio",
  // Intel Smart Sound platforms enumerate the HD Audio codec on this bus, with the same keys.
  INTELAUDIO: "hdaudio",
  ACPI: "acpi",
};

/** HD Audio function group types (FUNC_xx). */
const FUNCTIONS: Record<string, string> = { "01": tr.decoders.functionAudio, "02": tr.decoders.functionModem };

interface Part {
  key: Key;
  value: string;
  start: number;
  end: number;
}

function parsePart(text: string, start: number, allowed: readonly Key[]): Part | null {
  const col = /^col(\d+)$/i.exec(text);
  const m = col ? ["", "COL", col[1]] : /^([A-Za-z]+)_(.+)$/.exec(text);
  if (!m || m[1] === undefined || m[2] === undefined) return null;
  const key = m[1].toUpperCase() as Key;
  if (!allowed.includes(key)) return null;
  return { key, value: m[2], start, end: start + text.length };
}

function vendorNamespace(bus: BusKind, key: Key): VendorNamespace | null {
  if (key === "VID") return "usb";
  if (key === "VEN" && (bus === "pci" || bus === "hdaudio")) return "pci";
  return null;
}

function meaningOf(bus: BusKind, part: Part): string | null {
  const ns = vendorNamespace(bus, part.key);
  if (ns) return vendorName(ns, part.value);
  if (part.key === "SUBSYS" && /^[0-9a-f]{8}$/i.test(part.value)) {
    // PCI writes the subsystem ID before its vendor; HD Audio writes the vendor first.
    if (bus === "pci") return vendorName("pci", part.value.slice(4));
    if (bus === "hdaudio") return vendorName("pci", part.value.slice(0, 4));
  }
  if (part.key === "FUNC") return FUNCTIONS[part.value] ?? null;
  return null;
}

/**
 * Splits a hardware ID into its bus and fields. Known buses (PCI, USB, HID, HDAUDIO and
 * INTELAUDIO, ACPI) are decoded key by key; anything else becomes its enumerator (SWD, ROOT,
 * a GUID) plus the rest as one segment. Returns `null` for an empty ID.
 */
export function parseHardwareId(id: string): DecodedHardwareId | null {
  if (id.trim() === "") return null;
  const slash = id.indexOf("\\");
  if (slash < 0) {
    return { id, bus: "other", segments: [{ label: SEGMENT.id, value: id, meaning: null, start: 0, end: id.length }] };
  }

  const busText = id.slice(0, slash);
  const rest = id.slice(slash + 1);
  const bus: BusKind = BUSES[busText.toUpperCase()] ?? "other";
  // SWD, ROOT and {GUID} enumerators are software, not buses.
  const segments: IdSegment[] = [
    { label: bus === "other" ? SEGMENT.enumerator : SEGMENT.bus, value: busText, meaning: null, start: 0, end: slash },
  ];
  const whole: IdSegment = { label: SEGMENT.id, value: rest, meaning: null, start: slash + 1, end: id.length };
  if (rest === "") return { id, bus, segments };
  if (bus === "other") return { id, bus, segments: [...segments, whole] };

  const parts: Part[] = [];
  let offset = slash + 1;
  for (const text of rest.split("&")) {
    const part = parsePart(text, offset, KEYS[bus]);
    if (!part) return { id, bus, segments: [...segments, whole] };
    parts.push(part);
    offset += text.length + 1;
  }
  for (const part of parts) {
    segments.push({
      label: LABELS[part.key],
      value: part.value,
      meaning: meaningOf(bus, part),
      start: part.start,
      end: part.end,
    });
  }
  return { id, bus, segments };
}
