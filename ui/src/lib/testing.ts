// Builders for unit tests. Not imported by application code.
import type { DevNodeState } from "../bindings/DevNodeState";
import type { Device } from "../bindings/Device";
import type { DeviceView } from "../bindings/DeviceView";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import type { DriverSnapshot } from "../bindings/DriverSnapshot";
import type { HistoryEntry } from "../bindings/HistoryEntry";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { PlanItem } from "../bindings/PlanItem";
import type { SystemInfo } from "../bindings/SystemInfo";

export function driver(overrides: Partial<InstalledDriver> = {}): InstalledDriver {
  return {
    infName: "oem42.inf",
    infSection: null,
    provider: "Intel",
    version: "1.0.0.0",
    date: "2024-03-01",
    description: null,
    matchingDeviceId: null,
    rank: 0x00ff_0000,
    signature: null,
    inbox: null,
    ...overrides,
  };
}

/** A present, started device without a problem; not hidden, not raw-capable. */
export function state(overrides: Partial<DevNodeState> = {}): DevNodeState {
  return {
    present: true,
    started: true,
    disabled: false,
    problem: null,
    problemStatus: null,
    hidden: false,
    rawDeviceOk: false,
    ...overrides,
  };
}

export function view(device: Partial<Device> = {}, rest: Partial<Omit<DeviceView, "device">> = {}): DeviceView {
  return {
    device: {
      id: `ROOT\\TEST\\${device.name ?? "0000"}`,
      name: "Test device",
      manufacturer: null,
      className: "System",
      classDescription: "System devices",
      classGuid: "{4d36e97d-e325-11ce-bfc1-08002be10318}",
      category: "chipset",
      hardwareIds: [],
      compatibleIds: [],
      state: state(),
      driver: driver({ inbox: "deviceSpecific", infName: "machine.inf" }),
      location: null,
      parent: null,
      ...device,
    },
    status: "unknown",
    check: "notSearched",
    noDriverReason: null,
    driverWarnings: [],
    bestCandidate: null,
    bestCandidateInstallable: false,
    changedSinceInstall: null,
    links: [],
    ...rest,
  };
}

export function system(overrides: Partial<SystemInfo> = {}): SystemInfo {
  return {
    manufacturer: "Dell Inc.",
    productName: "Latitude 5530",
    productVersion: null,
    sku: "0B0B",
    family: "Latitude",
    baseboardManufacturer: "Dell Inc.",
    baseboardProduct: "0R6TKJ",
    biosVersion: "1.24.0",
    biosReleaseDate: "08/14/2024",
    chassisType: 10,
    formFactor: "portable",
    oem: "dell",
    os: {
      productName: "Windows 11 Pro",
      version: "10.0.26200",
      build: 26200,
      ubr: 7462,
      displayVersion: "25H2",
      nativeArch: "x64",
      processArch: "x64",
    },
    policy: {
      excludeWuDrivers: false,
      wsusServer: null,
      noInternetWu: false,
      driversFromWsus: null,
      searchOrderConfig: null,
      deviceInstallRestricted: false,
      allowAttestationSigned: false,
    },
    memoryIntegrity: "running",
    managed: false,
    readOnly: false,
    ...overrides,
  };
}

export function snapshot(overrides: Partial<DriverSnapshot> = {}): DriverSnapshot {
  return { infName: "oem42.inf", provider: "Intel", version: "1.0.0.0", date: "2024-03-01", signature: "whql", ...overrides };
}

export function planItem(overrides: Partial<PlanItem> = {}): PlanItem {
  return {
    kind: "install",
    candidateId: "cand-1",
    historyId: null,
    title: "Intel - Net - 2.1.4.3",
    devices: ["PCI\\VEN_8086&DEV_15F3\\0"],
    alsoAffected: [],
    from: snapshot(),
    to: snapshot({ infName: null, version: "2.1.4.3", date: "2024-06-01" }),
    installMethod: "infPackage",
    risks: [],
    ...overrides,
  };
}

export function plan(overrides: Partial<InstallPlan> = {}): InstallPlan {
  return {
    id: "plan-1",
    createdAt: "2026-12-13T10:00:00Z",
    dryRun: false,
    items: [planItem()],
    restorePoint: { state: "willCreate" },
    needsElevation: true,
    fingerprint: "f".repeat(64),
    ...overrides,
  };
}

export function historyEntry(overrides: Partial<HistoryEntry> = {}): HistoryEntry {
  return {
    id: "h-1",
    jobId: "job-1",
    at: "2026-12-10T09:00:00Z",
    action: "install",
    reverts: null,
    deviceId: "PCI\\VEN_8086&DEV_15F3\\0",
    deviceName: "Intel Ethernet Controller I225-V",
    source: "microsoft-update-catalog",
    from: snapshot(),
    to: snapshot({ infName: "oem57.inf", version: "2.1.4.3", date: "2024-06-01" }),
    packageSha256: "a".repeat(64),
    publishedInf: "oem57.inf",
    packageAddedByJob: true,
    backupDir: "backups\\h-1",
    restorePointSequence: 41,
    outcome: { result: "installed", detail: { publishedInf: "oem57.inf", devicesUpdated: ["PCI\\VEN_8086&DEV_15F3\\0"], alsoUpdated: [], rebootRequired: false } },
    rollback: { state: "available" },
    ...overrides,
  };
}
