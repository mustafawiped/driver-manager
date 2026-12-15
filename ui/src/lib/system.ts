// Labels for the PC identity in the header and the "This PC" overview.
import type { Arch } from "../bindings/Arch";
import type { FormFactor } from "../bindings/FormFactor";
import type { OemVendor } from "../bindings/OemVendor";
import type { OsInfo } from "../bindings/OsInfo";
import type { SystemInfo } from "../bindings/SystemInfo";
import type { UpdatePolicy } from "../bindings/UpdatePolicy";
import { tr } from "../i18n";
import { yesNo } from "./format";

const clean = (value: string | null): string | null => (value !== null && value.trim() !== "" ? value.trim() : null);

export interface PcModel {
  /** The friendly model name: `productVersion` on Lenovo, `productName` elsewhere. */
  title: string | null;
  /**
   * Lenovo only: the machine type (`productName`) when the title is the marketing name and
   * the two differ. Elsewhere `productVersion` is a revision ("REV:1.0") or a placeholder,
   * not a second name for the model; the System section shows it as Version.
   */
  alternate: string | null;
}

export function pcModel(system: SystemInfo): PcModel {
  const name = clean(system.productName);
  const version = clean(system.productVersion);
  if (system.oem !== "lenovo") return { title: name ?? version, alternate: null };
  const title = version ?? name;
  const alternate = name !== null && title !== null && name.toLowerCase() !== title.toLowerCase() ? name : null;
  return { title, alternate };
}

const BRANDS: Record<OemVendor, string | null> = {
  dell: "Dell",
  hp: "HP",
  lenovo: "Lenovo",
  asus: "ASUS",
  acer: "Acer",
  msi: "MSI",
  microsoft: "Microsoft",
  other: null,
};

/** Short identity for the header: brand plus model, e.g. "Dell Latitude 5530". */
export function pcDisplayName(system: SystemInfo): string {
  const { title } = pcModel(system);
  const brand = BRANDS[system.oem] ?? clean(system.manufacturer);
  if (title === null) return brand ?? tr.common.thisPc;
  if (brand === null || title.toLowerCase().startsWith(brand.toLowerCase())) return title;
  return `${brand} ${title}`;
}

/** `major.minor.build.ubr`, e.g. `10.0.26200.7462`. */
export function windowsVersion(os: OsInfo): string {
  return `${os.version}.${os.ubr}`;
}

export function archLabel(arch: Arch): string {
  switch (arch) {
    case "x86":
      return "x86";
    case "x64":
      return "x64";
    case "arm64":
      return "Arm64";
    case "unknown":
      return tr.common.unknown;
  }
}

export function formFactorLabel(formFactor: FormFactor): string {
  switch (formFactor) {
    case "desktop":
      return tr.overview.desktop;
    case "portable":
      return tr.overview.portable;
    case "allInOne":
      return tr.overview.allInOne;
    case "server":
      return tr.overview.server;
    case "unknown":
      return tr.common.unknown;
  }
}

/** The "Specify search order for device driver source locations" policy value. */
export function searchOrderLabel(value: number | null): string {
  switch (value) {
    case null:
      return tr.overview.notSet;
    case 0:
      return tr.overview.orderNever;
    case 1:
      return tr.overview.orderAlways;
    case 2:
      return tr.overview.orderIfNeeded;
    default:
      return tr.overview.orderValue(value);
  }
}

export interface PolicyRow {
  label: string;
  value: string;
  /** The value is a machine string (a server URL) and renders in mono. */
  mono?: boolean;
  note?: string;
}

/**
 * Rows of the Policy section, in the order the overview shows them. Labels fit the 200px
 * label column on one line; the values carry the verdict.
 */
export function policyRows(policy: UpdatePolicy, managed: boolean): PolicyRow[] {
  return [
    { label: tr.overview.managed, value: yesNo(managed) },
    { label: tr.overview.wuDrivers, value: policy.excludeWuDrivers ? tr.overview.excluded : tr.overview.allowed },
    policy.wsusServer === null
      ? { label: tr.overview.wsusServer, value: tr.overview.notSet }
      : { label: tr.overview.wsusServer, value: policy.wsusServer, mono: true },
    { label: tr.overview.wuOnline, value: policy.noInternetWu ? tr.overview.blocked : tr.overview.allowed },
    {
      label: tr.overview.driversFrom,
      value: policy.driversFromWsus === null ? tr.overview.notSet : policy.driversFromWsus ? "WSUS" : "Windows Update",
    },
    { label: tr.overview.searchOrder, value: searchOrderLabel(policy.searchOrderConfig) },
    { label: tr.overview.installRestrictions, value: policy.deviceInstallRestricted ? tr.overview.set : tr.overview.notSet },
    {
      label: tr.overview.attestationSigned,
      value: policy.allowAttestationSigned ? tr.overview.allowed : tr.overview.notAllowed,
      note: tr.overview.adminOnly,
    },
  ];
}
