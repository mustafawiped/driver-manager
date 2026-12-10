import { Computer, Laptop, Monitor, PcCase, Server, type LucideIcon } from "lucide-react";
import type { FormFactor } from "../bindings/FormFactor";

const ICONS: Readonly<Record<FormFactor, LucideIcon>> = {
  desktop: PcCase,
  portable: Laptop,
  allInOne: Monitor,
  server: Server,
  unknown: Computer,
};

export function FormFactorIcon({ formFactor, size }: { formFactor: FormFactor; size?: number }) {
  const Icon = ICONS[formFactor];
  return <Icon size={size} />;
}
