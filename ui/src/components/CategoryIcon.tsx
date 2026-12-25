import {
  AudioLines,
  Binary,
  Bluetooth,
  Cable,
  Camera,
  CircuitBoard,
  Component,
  Cpu,
  FingerprintPattern,
  Gpu,
  HardDrive,
  Keyboard,
  Monitor,
  Mouse,
  Network,
  Package,
  Printer,
  Usb,
  type LucideIcon,
} from "lucide-react";
import type { CSSProperties } from "react";
import type { DeviceCategory } from "../bindings/DeviceCategory";
import { FILM } from "../lib/die";

const ICONS: Readonly<Record<DeviceCategory, LucideIcon>> = {
  display: Gpu,
  network: Network,
  audio: AudioLines,
  storage: HardDrive,
  chipset: CircuitBoard,
  processor: Cpu,
  input: Keyboard,
  bluetooth: Bluetooth,
  usb: Usb,
  camera: Camera,
  biometric: FingerprintPattern,
  printer: Printer,
  monitor: Monitor,
  firmware: Binary,
  software: Package,
  other: Component,
};

/** Input devices span three setup classes; each gets its own picture. Keys are lowercase. */
const INPUT_ICONS: Readonly<Record<string, LucideIcon>> = {
  keyboard: Keyboard,
  mouse: Mouse,
  // Touchpads, consumer controls, sensors and vendor-defined devices: a neutral connector.
  hidclass: Cable,
};

interface CategoryIconProps {
  category: DeviceCategory;
  /** The setup class name, e.g. `Mouse`; refines the icon where a category spans classes. */
  setupClass?: string | null;
  size?: number;
  className?: string;
}

export function CategoryIcon({ category, setupClass, size, className }: CategoryIconProps) {
  const byClass = category === "input" && setupClass ? INPUT_ICONS[setupClass.toLowerCase()] : undefined;
  const Icon = byClass ?? ICONS[category];
  return <Icon size={size} className={className} style={{ "--film": `rgb(${FILM[category].join(" ")})` } as CSSProperties} />;
}
