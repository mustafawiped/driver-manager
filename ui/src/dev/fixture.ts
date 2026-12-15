// Synthetic inventory of a Dell Latitude 5530 for the browser preview. The IDs, INF names,
// ranks, versions and dates follow what Windows reports on this kind of laptop, but nothing
// here was read from a real machine (certificate thumbprints are made up). Not shipped.
import type { DevNodeState } from "../bindings/DevNodeState";
import type { Device } from "../bindings/Device";
import type { DeviceCategory } from "../bindings/DeviceCategory";
import type { DeviceStatus } from "../bindings/DeviceStatus";
import type { DeviceView } from "../bindings/DeviceView";
import type { InboxKind } from "../bindings/InboxKind";
import type { InstalledDriver } from "../bindings/InstalledDriver";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import type { SystemInfo } from "../bindings/SystemInfo";

export const FIXTURE_STATES = [
  "default", "managed", "readonly", "error", "empty", "loading", "statuses",
  // Phase 3: the privacy notice, a search in progress and its endings, and the Settings view.
  "first-run", "searching", "searched", "search-incomplete", "search-quick-short", "search-offline", "search-failed", "sources",
  // Phases 4 and 5: installs and their endings, the restore-point states, History and Log.
  "install", "install-failed", "install-denied", "install-slow", "restore-off", "restore-recent", "restore-unknown",
  "history", "log",
  // The assistant (D45): not set up, an empty conversation, a researched reply with
  // suggestions, a refusal and a failure.
  "assistant-setup", "assistant", "assistant-reply", "assistant-refused", "assistant-error",
] as const;
export type FixtureState = (typeof FIXTURE_STATES)[number];

export function fixtureState(value: string | null): FixtureState {
  return FIXTURE_STATES.find((s) => s === value) ?? "default";
}

interface SetupClass {
  className: string;
  classDescription: string;
  classGuid: string;
  category: DeviceCategory;
}

const CLASSES = {
  display: { className: "Display", classDescription: "Display adapters", classGuid: "{4d36e968-e325-11ce-bfc1-08002be10318}", category: "display" },
  net: { className: "Net", classDescription: "Network adapters", classGuid: "{4d36e972-e325-11ce-bfc1-08002be10318}", category: "network" },
  media: { className: "MEDIA", classDescription: "Sound, video and game controllers", classGuid: "{4d36e96c-e325-11ce-bfc1-08002be10318}", category: "audio" },
  audioEndpoint: { className: "AudioEndpoint", classDescription: "Audio inputs and outputs", classGuid: "{c166523c-fe0c-4a94-a586-f1a80cfbbf3e}", category: "audio" },
  scsiAdapter: { className: "SCSIAdapter", classDescription: "Storage controllers", classGuid: "{4d36e97b-e325-11ce-bfc1-08002be10318}", category: "storage" },
  diskDrive: { className: "DiskDrive", classDescription: "Disk drives", classGuid: "{4d36e967-e325-11ce-bfc1-08002be10318}", category: "storage" },
  system: { className: "System", classDescription: "System devices", classGuid: "{4d36e97d-e325-11ce-bfc1-08002be10318}", category: "chipset" },
  processor: { className: "Processor", classDescription: "Processors", classGuid: "{50127dc3-0f36-415e-a6cc-4cb3be910b65}", category: "processor" },
  keyboard: { className: "Keyboard", classDescription: "Keyboards", classGuid: "{4d36e96b-e325-11ce-bfc1-08002be10318}", category: "input" },
  mouse: { className: "Mouse", classDescription: "Mice and other pointing devices", classGuid: "{4d36e96f-e325-11ce-bfc1-08002be10318}", category: "input" },
  hid: { className: "HIDClass", classDescription: "Human Interface Devices", classGuid: "{745a17a0-74d3-11d0-b6fe-00a0c90f57da}", category: "input" },
  bluetooth: { className: "Bluetooth", classDescription: "Bluetooth", classGuid: "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}", category: "bluetooth" },
  usb: { className: "USB", classDescription: "Universal Serial Bus controllers", classGuid: "{36fc9e60-c465-11cf-8056-444553540000}", category: "usb" },
  camera: { className: "Camera", classDescription: "Cameras", classGuid: "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}", category: "camera" },
  biometric: { className: "Biometric", classDescription: "Biometric devices", classGuid: "{53d29ef7-377c-4d14-864b-eb3a85769359}", category: "biometric" },
  printQueue: { className: "PrintQueue", classDescription: "Print queues", classGuid: "{1ed2bbf9-11f0-4084-b21f-ad83a8e6dcdc}", category: "printer" },
  monitor: { className: "Monitor", classDescription: "Monitors", classGuid: "{4d36e96e-e325-11ce-bfc1-08002be10318}", category: "monitor" },
  firmware: { className: "Firmware", classDescription: "Firmware", classGuid: "{f2e7dd72-6468-4e36-b6f1-6488f42c1b52}", category: "firmware" },
  software: { className: "SoftwareComponent", classDescription: "Software components", classGuid: "{5c4c3332-344d-483c-8739-259e934c9cc8}", category: "software" },
  mtd: { className: "MTD", classDescription: "Memory technology devices", classGuid: "{4d36e970-e325-11ce-bfc1-08002be10318}", category: "other" },
  security: { className: "SecurityDevices", classDescription: "Security devices", classGuid: "{d94ee5d8-d189-4994-83d2-f68d7d41b0e6}", category: "other" },
  computer: { className: "Computer", classDescription: "Computer", classGuid: "{4d36e966-e325-11ce-bfc1-08002be10318}", category: "other" },
} as const satisfies Record<string, SetupClass>;

type ClassKey = keyof typeof CLASSES;

// Signatures ------------------------------------------------------------------------------

const INBOX_SIGNATURE: SignatureInfo = {
  kind: "inbox",
  signer: "Microsoft Windows",
  issuer: "Microsoft Windows Production PCA 2011",
  certSha256: "8c3f1b2a6e9d4c7f0a5b3e1d9c8f7a6b5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c0b",
  signedAt: null,
  ekus: ["1.3.6.1.5.5.7.3.3", "1.3.6.1.4.1.311.10.3.6"],
};

function whql(date: string): SignatureInfo {
  return {
    kind: "whql",
    signer: "Microsoft Windows Hardware Compatibility Publisher",
    issuer: "Microsoft Windows Third Party Component CA 2014",
    certSha256: "3f1a9c2e4b7d60581e2f9a0c7b3d5e6f8a9b0c1d2e3f4a5b6c7d8e9f07d42a10",
    signedAt: `${date}T09:12:44Z`,
    ekus: ["1.3.6.1.5.5.7.3.3", "1.3.6.1.4.1.311.10.3.5"],
  };
}

// Drivers ---------------------------------------------------------------------------------

/** A driver whose INF ships with Windows. */
function inbox(
  infName: string,
  infSection: string,
  description: string,
  rank: number,
  matchingDeviceId: string,
): InstalledDriver {
  return {
    infName,
    infSection,
    provider: "Microsoft",
    version: "10.0.26100.1",
    date: "2006-06-21",
    description,
    matchingDeviceId,
    rank,
    signature: INBOX_SIGNATURE,
    inbox: inboxKind(infName, infSection, rank),
  };
}

/**
 * The D31 kind, as `InboxKind::classify` decides it without the generic flag: Basic
 * Display by INF or section, else the match type in the rank (a compatible-ID match is a
 * class driver).
 */
function inboxKind(infName: string, infSection: string, rank: number): InboxKind {
  if (infName.toLowerCase() === "display.inf" || infSection.toUpperCase() === "MSBDA") return "basicDisplay";
  return ((rank >>> 12) & 0xf) >= 2 ? "generic" : "deviceSpecific";
}

interface OemDriver {
  n: number;
  provider: string;
  version: string;
  date: string;
  section: string;
  description: string;
  rank: number;
  matched: string;
}

/** A third-party package installed as `oem<n>.inf`. */
function oem(d: OemDriver): InstalledDriver {
  return {
    infName: `oem${d.n}.inf`,
    infSection: d.section,
    provider: d.provider,
    version: d.version,
    date: d.date,
    description: d.description,
    matchingDeviceId: d.matched,
    rank: d.rank,
    signature: whql(d.date),
    inbox: null,
  };
}

// IDs ---------------------------------------------------------------------------------------

/** The hardware and compatible IDs Windows builds for a PCI function, most specific first. */
function pci(ven: string, dev: string, subsys: string, rev: string, cc: string) {
  const base = `PCI\\VEN_${ven}&DEV_${dev}`;
  const cls = cc.slice(0, 4);
  return {
    hw: [`${base}&SUBSYS_${subsys}&REV_${rev}`, `${base}&SUBSYS_${subsys}`, `${base}&CC_${cc}`, `${base}&CC_${cls}`],
    compat: [
      `${base}&REV_${rev}`,
      base,
      `PCI\\VEN_${ven}&CC_${cc}`,
      `PCI\\VEN_${ven}&CC_${cls}`,
      `PCI\\VEN_${ven}`,
      `PCI\\CC_${cc}`,
      `PCI\\CC_${cls}`,
    ],
  };
}

// Devices -----------------------------------------------------------------------------------

interface Spec {
  id: string;
  name: string;
  cls: ClassKey | null;
  manufacturer?: string;
  hw?: string[];
  compat?: string[];
  driver: InstalledDriver | null;
  state?: Partial<DevNodeState>;
  location?: string;
  parent?: string;
  /** Overrides the status the backend would compute before any search. */
  status?: DeviceStatus;
}

/** Parent of the precision touchpad's HID collections (the touch pad and its mouse). */
const TOUCHPAD_PARENT = "ACPI\\DLL0B04\\4&1E2D3C4B&0";

/**
 * ARCHITECTURE 8.3 and D17, as the backend computes them before any search
 * (crates/dm-pipeline/src/status.rs). The fixture has one precision touchpad, so its
 * collections are known by their parent.
 */
function statusBeforeSearch(device: Device): DeviceStatus {
  const problem = device.state.problem;
  const runsWithoutDriver = device.driver === null && device.state.rawDeviceOk && problem === null;
  if (runsWithoutDriver) return "noDriverNeeded";
  if (device.driver === null || problem === 1 || problem === 18 || problem === 28) return "missingDriver";
  if (device.driver.inbox === "basicDisplay") return "missingDriver";
  const keyboardOrMouse = device.className === "Keyboard" || device.className === "Mouse";
  const touchpad =
    [...device.hardwareIds, ...device.compatibleIds].includes("HID_DEVICE_UP:000D_U:0005") ||
    device.parent === TOUCHPAD_PARENT;
  if (keyboardOrMouse && problem === null && device.driver.inbox !== null && !touchpad) return "noDriverNeeded";
  return "unknown";
}

function view(spec: Spec): DeviceView {
  const cls: SetupClass | null = spec.cls === null ? null : CLASSES[spec.cls];
  const device: Device = {
    id: spec.id,
    name: spec.name,
    manufacturer: spec.manufacturer ?? null,
    className: cls?.className ?? null,
    classDescription: cls?.classDescription ?? null,
    classGuid: cls?.classGuid ?? null,
    category: cls?.category ?? "other",
    hardwareIds: spec.hw ?? [],
    compatibleIds: spec.compat ?? [],
    state: {
      present: true,
      started: true,
      disabled: false,
      problem: null,
      problemStatus: null,
      hidden: false,
      rawDeviceOk: false,
      ...spec.state,
    },
    driver: spec.driver,
    location: spec.location ?? null,
    parent: spec.parent ?? null,
  };
  return {
    device,
    status: spec.status ?? statusBeforeSearch(device),
    check: "notSearched",
    noDriverReason: null,
    driverWarnings: [],
    bestCandidate: null,
    bestCandidateInstallable: false,
    changedSinceInstall: null,
    links: [],
  };
}

const ROOT_COMPLEX = "ACPI\\PNP0A08\\0";
const ACPI_SYSTEM = "ACPI_HAL\\PNP0C08\\0";
const ROOT_PORT_NVME = "PCI\\VEN_8086&DEV_51B0&SUBSYS_0B041028&REV_01\\3&11583659&0&30";
const ROOT_PORT_PEG = "PCI\\VEN_8086&DEV_464D&SUBSYS_0B041028&REV_02\\3&11583659&0&08";
const XHCI = "PCI\\VEN_8086&DEV_51ED&SUBSYS_0B041028&REV_01\\3&11583659&0&A0";
const ROOT_HUB = "USB\\ROOT_HUB30\\4&2E1A3B4C&0&0";
const WIFI = "PCI\\VEN_8086&DEV_51F0&SUBSYS_00948086&REV_01\\3&11583659&0&A3";
const SST_BUS = "PCI\\VEN_8086&DEV_51C8&SUBSYS_0B041028&REV_01\\3&11583659&0&FB";
const IGPU = "PCI\\VEN_8086&DEV_46A8&SUBSYS_0B041028&REV_0C\\3&11583659&0&10";
const WEBCAM = "USB\\VID_0BDA&PID_5634\\200901010001";
const RECEIVER = "USB\\VID_046D&PID_C52B\\5&1F2E3D4C&0&2";
const RECEIVER_MI_00 = "USB\\VID_046D&PID_C52B&MI_00\\6&2A1B3C4D&0&0000";
const RECEIVER_MI_01 = "USB\\VID_046D&PID_C52B&MI_01\\6&2A1B3C4D&0&0001";
const CPU_NAME = "12th Gen Intel(R) Core(TM) i7-1265U";
const CPU_ID = "ACPI\\GENUINEINTEL_-_INTEL64_FAMILY_6_MODEL_154_-_12TH_GEN_INTEL(R)_CORE(TM)_I7-1265U";

function processors(): DeviceView[] {
  const family = "GenuineIntel_-_Intel64_Family_6";
  const hw = [
    `ACPI\\${family}_Model_154_-_${CPU_NAME.replaceAll(" ", "_")}`,
    `*${family}_Model_154_-_${CPU_NAME.replaceAll(" ", "_")}`,
    `ACPI\\${family}_Model_154`,
    `*${family}_Model_154`,
    `ACPI\\${family}`,
    `*${family}`,
    "ACPI\\GenuineIntel_-_Intel64",
    "*GenuineIntel_-_Intel64",
    "ACPI\\GenuineIntel",
    "*GenuineIntel",
  ];
  return Array.from({ length: 12 }, (_, i) =>
    view({
      id: `${CPU_ID}\\_${i}`,
      name: CPU_NAME,
      cls: "processor",
      manufacturer: "Intel",
      hw,
      driver: inbox("cpu.inf", "IntelPPM_Inst.NT", "Intel Processor", 0x00ff_0006, "acpi\\genuineintel_-_intel64"),
      parent: ACPI_SYSTEM,
    }),
  );
}

function presentDevices(): DeviceView[] {
  const igpu = pci("8086", "46A8", "0B041028", "0C", "030000");
  const dgpu = pci("10DE", "1F9F", "0B041028", "A1", "030200");
  const wifi = pci("8086", "51F0", "00948086", "01", "028000");
  const ethernet = pci("8086", "1A1E", "0B041028", "01", "020000");
  const xhci = pci("8086", "51ED", "0B041028", "01", "0C0330");
  const nvme = pci("144D", "A80A", "A801144D", "00", "010802");
  const portNvme = pci("8086", "51B0", "0B041028", "01", "060400");
  const portPeg = pci("8086", "464D", "0B041028", "02", "060400");
  const i2c = pci("8086", "51E8", "0B041028", "01", "0C8000");
  const mei = pci("8086", "51E0", "0B041028", "01", "078000");
  const smbus = pci("8086", "51A3", "0B041028", "01", "0C0500");
  const sst = pci("8086", "51C8", "0B041028", "01", "040100");
  const cardReader = pci("10EC", "525A", "0B041028", "01", "FF0000");
  const dtt = pci("8086", "461D", "0B041028", "02", "118000");
  const usbClass = (cls: string, sub: string, prot: string) => [
    `USB\\Class_${cls}&SubClass_${sub}&Prot_${prot}`,
    `USB\\Class_${cls}&SubClass_${sub}`,
    `USB\\Class_${cls}`,
  ];
  const composite = [
    "USB\\DevClass_00&SubClass_00&Prot_00",
    "USB\\DevClass_00&SubClass_00",
    "USB\\DevClass_00",
    "USB\\COMPOSITE",
  ];

  return [
    // Display
    view({
      id: IGPU,
      name: "Intel(R) Iris(R) Xe Graphics",
      cls: "display",
      manufacturer: "Intel Corporation",
      ...igpu,
      driver: oem({
        n: 87,
        provider: "Intel Corporation",
        version: "31.0.101.5333",
        date: "2024-02-22",
        section: "iADLPM_w10_DS",
        description: "Intel(R) Iris(R) Xe Graphics",
        rank: 0x00ff_2001,
        matched: "pci\\ven_8086&dev_46a8",
      }),
      location: "PCI bus 0, device 2, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_10DE&DEV_1F9F&SUBSYS_0B041028&REV_A1\\4&2B8260C3&0&0008",
      name: "NVIDIA GeForce MX550",
      cls: "display",
      manufacturer: "NVIDIA",
      ...dgpu,
      driver: oem({
        n: 91,
        provider: "NVIDIA",
        version: "31.0.15.5222",
        date: "2024-03-19",
        section: "Section112",
        description: "NVIDIA GeForce MX550",
        rank: 0x00e0_0001,
        matched: "pci\\ven_10de&dev_1f9f&subsys_0b041028",
      }),
      location: "PCI bus 1, device 0, function 0",
      parent: ROOT_PORT_PEG,
    }),

    // Network
    view({
      id: WIFI,
      name: "Intel(R) Wi-Fi 6E AX211 160MHz",
      cls: "net",
      manufacturer: "Intel Corporation",
      ...wifi,
      driver: oem({
        n: 31,
        provider: "Intel",
        version: "23.40.0.4",
        date: "2024-03-01",
        section: "Install_MPCIEX_GfP2_AX211_160_AX_6GHz",
        description: "Intel(R) Wi-Fi 6E AX211 160MHz",
        rank: 0x00ff_0001,
        matched: "pci\\ven_8086&dev_51f0&subsys_00948086",
      }),
      location: "PCI bus 0, device 20, function 3",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_8086&DEV_1A1E&SUBSYS_0B041028&REV_01\\3&11583659&0&FE",
      name: "Intel(R) Ethernet Connection (16) I219-LM",
      cls: "net",
      manufacturer: "Intel",
      ...ethernet,
      driver: oem({
        n: 44,
        provider: "Intel",
        version: "12.19.2.60",
        date: "2023-11-27",
        section: "E1A1E.10.0.1.26100",
        description: "Intel(R) Ethernet Connection (16) I219-LM",
        rank: 0x00ff_0000,
        matched: "PCI\\VEN_8086&DEV_1A1E&SUBSYS_0B041028&REV_01",
      }),
      location: "PCI bus 0, device 31, function 6",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "{5D624F94-8850-40C3-A3FA-A4FD2080BAF3}\\VWIFIMP_WFD\\5&2A1E0F2B&0&11",
      name: "Microsoft Wi-Fi Direct Virtual Adapter",
      cls: "net",
      manufacturer: "Microsoft",
      hw: ["{5d624f94-8850-40c3-a3fa-a4fd2080baf3}\\vwifimp_wfd"],
      driver: inbox(
        "netvwifimp.inf",
        "vwifimp_wfd.ndi",
        "Microsoft Wi-Fi Direct Virtual Adapter",
        0x00ff_0000,
        "{5d624f94-8850-40c3-a3fa-a4fd2080baf3}\\vwifimp_wfd",
      ),
      // Device Manager hides it unless View > Show hidden devices is on.
      state: { started: false, disabled: true, problem: 22, hidden: true },
      parent: WIFI,
    }),

    // Audio
    view({
      id: "INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_10280B04&REV_1000\\5&1C8E3B9&0&0001",
      name: "Realtek Audio",
      cls: "media",
      manufacturer: "Realtek",
      hw: [
        "INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_10280B04&REV_1000",
        "INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_10280B04",
        "INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0257&REV_1000",
        "INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0257",
        "INTELAUDIO\\FUNC_01&VEN_10EC",
        "INTELAUDIO\\FUNC_01",
      ],
      driver: oem({
        n: 23,
        provider: "Realtek Semiconductor Corp.",
        version: "6.0.9549.1",
        date: "2023-08-31",
        section: "IntcAzAudModel_10280B04",
        description: "Realtek Audio",
        rank: 0x00ff_0001,
        matched: "intelaudio\\func_01&ven_10ec&dev_0257&subsys_10280b04",
      }),
      parent: SST_BUS,
    }),
    view({
      id: "INTELAUDIO\\CTLR_DEV_51C8&LINKTYPE_02&DEVTYPE_00&VEN_8086&DEV_AE20&SUBSYS_0B041028&REV_0001\\4&4D6C1A2&0&0",
      name: "Intel(R) Smart Sound Technology for Digital Microphones",
      cls: "media",
      manufacturer: "Intel(R) Corporation",
      hw: [
        "INTELAUDIO\\CTLR_DEV_51C8&LINKTYPE_02&DEVTYPE_00&VEN_8086&DEV_AE20&SUBSYS_0B041028&REV_0001",
        "INTELAUDIO\\CTLR_DEV_51C8&LINKTYPE_02&DEVTYPE_00&VEN_8086&DEV_AE20&SUBSYS_0B041028",
        "INTELAUDIO\\CTLR_DEV_51C8&LINKTYPE_02&DEVTYPE_00",
      ],
      driver: oem({
        n: 25,
        provider: "Intel(R) Corporation",
        version: "10.29.0.9677",
        date: "2023-10-12",
        section: "IntcDMic_Install",
        description: "Intel(R) Smart Sound Technology for Digital Microphones",
        rank: 0x00ff_0002,
        matched: "intelaudio\\ctlr_dev_51c8&linktype_02&devtype_00",
      }),
      parent: SST_BUS,
    }),
    view({
      id: "SWD\\MMDEVAPI\\{0.0.0.00000000}.{8D6A1E5B-3F0B-4C6E-9C1A-2E7F4D3B6A90}",
      name: "Speakers (Realtek(R) Audio)",
      cls: "audioEndpoint",
      manufacturer: "Microsoft",
      hw: ["MMDEVAPI\\AudioEndpoints"],
      driver: inbox("audioendpoint.inf", "NO_DRV", "Audio Endpoint", 0x00ff_0000, "MMDEVAPI\\AudioEndpoints"),
    }),

    // Storage
    view({
      id: "PCI\\VEN_144D&DEV_A80A&SUBSYS_A801144D&REV_00\\4&1A2B3C4D&0&0030",
      name: "Standard NVM Express Controller",
      cls: "scsiAdapter",
      manufacturer: "Standard NVM Express Controller",
      ...nvme,
      driver: inbox("stornvme.inf", "Stornvme_Inst", "Standard NVM Express Controller", 0x00ff_2005, "PCI\\CC_010802"),
      location: "PCI bus 2, device 0, function 0",
      parent: ROOT_PORT_NVME,
    }),
    view({
      id: "SCSI\\DISK&VEN_NVME&PROD_SAMSUNG_MZVL2512\\5&2F4A1B3C&0&000000",
      name: "SAMSUNG MZVL2512HCJQ-00BL7",
      cls: "diskDrive",
      manufacturer: "(Standard disk drives)",
      hw: [
        "SCSI\\DiskNVMe____SAMSUNG_MZVL2512HCJQ-00BL7GXA7801Q",
        "SCSI\\DiskNVMe____SAMSUNG_MZVL2512HCJQ-00BL7",
        "SCSI\\DiskNVMe____",
        "SCSINVMe____SAMSUNG_MZVL2512HCJQ-00BL7G",
        "NVMe____SAMSUNG_MZVL2512HCJQ-00BL7G",
        "GenDisk",
      ],
      compat: ["SCSI\\Disk", "SCSI\\RAW"],
      driver: inbox("disk.inf", "disk_install.NT", "Disk drive", 0x00ff_0005, "GenDisk"),
      location: "Bus Number 0, Target Id 0, LUN 0",
      parent: "PCI\\VEN_144D&DEV_A80A&SUBSYS_A801144D&REV_00\\4&1A2B3C4D&0&0030",
    }),

    // System devices
    view({
      id: ROOT_COMPLEX,
      name: "PCI Express Root Complex",
      cls: "system",
      manufacturer: "(Standard system devices)",
      hw: ["ACPI\\PNP0A08", "*PNP0A08"],
      compat: ["ACPI\\PNP0A03", "*PNP0A03"],
      driver: inbox("machine.inf", "PCI_DRV_ROOT", "PCI Express Root Complex", 0x00ff_0001, "*PNP0A08"),
      parent: ACPI_SYSTEM,
    }),
    view({
      id: ROOT_PORT_NVME,
      name: "PCI Express Root Port",
      cls: "system",
      manufacturer: "(Standard system devices)",
      ...portNvme,
      driver: inbox("machine.inf", "PCI_DRV", "PCI Express Root Port", 0x00ff_2006, "PCI\\CC_0604"),
      location: "PCI bus 0, device 6, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: ROOT_PORT_PEG,
      name: "PCI Express Root Port",
      cls: "system",
      manufacturer: "(Standard system devices)",
      ...portPeg,
      driver: inbox("machine.inf", "PCI_DRV", "PCI Express Root Port", 0x00ff_2006, "PCI\\CC_0604"),
      location: "PCI bus 0, device 1, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_8086&DEV_51E8&SUBSYS_0B041028&REV_01\\3&11583659&0&A8",
      name: "Intel(R) Serial IO I2C Host Controller - 51E8",
      cls: "system",
      manufacturer: "Intel Corporation",
      ...i2c,
      driver: oem({
        n: 18,
        provider: "Intel Corporation",
        version: "30.100.2237.20",
        date: "2022-09-08",
        section: "iaLPSS2_I2C_ADL_Device",
        description: "Intel(R) Serial IO I2C Host Controller - 51E8",
        rank: 0x00ff_2001,
        matched: "pci\\ven_8086&dev_51e8",
      }),
      location: "PCI bus 0, device 21, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_8086&DEV_51E0&SUBSYS_0B041028&REV_01\\3&11583659&0&B0",
      name: "Intel(R) Management Engine Interface #1",
      cls: "system",
      manufacturer: "Intel",
      ...mei,
      driver: oem({
        n: 12,
        provider: "Intel",
        version: "2406.5.5.0",
        date: "2024-01-30",
        section: "HECI_INST_ADLP",
        description: "Intel(R) Management Engine Interface #1",
        rank: 0x00ff_2001,
        matched: "pci\\ven_8086&dev_51e0",
      }),
      location: "PCI bus 0, device 22, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_8086&DEV_51A3&SUBSYS_0B041028&REV_01\\3&11583659&0&FC",
      name: "Intel(R) SMBus - 51A3",
      cls: "system",
      manufacturer: "INTEL",
      ...smbus,
      driver: oem({
        n: 9,
        provider: "INTEL",
        version: "10.1.37.7",
        date: "2021-03-24",
        section: "Needs_NO_DRV",
        description: "Intel(R) SMBus - 51A3",
        rank: 0x00ff_2001,
        matched: "pci\\ven_8086&dev_51a3",
      }),
      location: "PCI bus 0, device 31, function 4",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: SST_BUS,
      name: "Intel(R) Smart Sound Technology BUS",
      cls: "system",
      manufacturer: "Intel(R) Corporation",
      ...sst,
      driver: oem({
        n: 24,
        provider: "Intel(R) Corporation",
        version: "10.29.0.9677",
        date: "2023-10-12",
        section: "IntcAudioBus_Install",
        description: "Intel(R) Smart Sound Technology BUS",
        rank: 0x00ff_0001,
        matched: "pci\\ven_8086&dev_51c8&subsys_0b041028",
      }),
      location: "PCI bus 0, device 31, function 3",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "ACPI\\INT33A1\\0",
      name: "Intel(R) Power Engine Plug-in",
      cls: "system",
      manufacturer: "Intel",
      hw: ["ACPI\\VEN_INT&DEV_33A1", "ACPI\\INT33A1", "*INT33A1"],
      driver: inbox("intelpep.inf", "IntelPEP_Device.NT", "Intel(R) Power Engine Plug-in", 0x00ff_0001, "ACPI\\INT33A1"),
      parent: ACPI_SYSTEM,
    }),
    view({
      id: ACPI_SYSTEM,
      name: "Microsoft ACPI-Compliant System",
      cls: "system",
      manufacturer: "Microsoft",
      hw: ["ACPI_HAL\\PNP0C08", "*PNP0C08"],
      driver: inbox("acpi.inf", "ACPI_Inst.NT", "Microsoft ACPI-Compliant System", 0x00ff_0001, "*PNP0C08"),
      parent: "ROOT\\ACPI_HAL\\0000",
    }),

    // Processors
    ...processors(),

    // Input
    view({
      id: "ACPI\\DLLK0B04\\4&2B3A1C5D&0",
      name: "Standard PS/2 Keyboard",
      cls: "keyboard",
      manufacturer: "(Standard keyboards)",
      hw: ["ACPI\\VEN_DLLK&DEV_0B04", "ACPI\\DLLK0B04", "*DLLK0B04"],
      compat: ["*PNP0303"],
      driver: inbox("keyboard.inf", "STANDARD_Inst", "Standard PS/2 Keyboard", 0x00ff_2000, "*PNP0303"),
      parent: ACPI_SYSTEM,
    }),
    view({
      id: "HID\\VID_046D&PID_C52B&MI_00\\7&1D3E2A4B&0&0000",
      name: "HID Keyboard Device",
      cls: "keyboard",
      manufacturer: "(Standard keyboards)",
      hw: ["HID\\VID_046D&PID_C52B&REV_2410&MI_00", "HID\\VID_046D&PID_C52B&MI_00", "HID\\VID_046D&UP:0001_U:0006"],
      compat: ["HID_DEVICE_SYSTEM_KEYBOARD", "HID_DEVICE_UP:0001_U:0006", "HID_DEVICE"],
      driver: inbox("keyboard.inf", "HID_Keyboard_Inst.NT", "HID Keyboard Device", 0x00ff_2000, "HID_DEVICE_SYSTEM_KEYBOARD"),
      parent: RECEIVER_MI_00,
    }),
    view({
      id: "HID\\VID_046D&PID_C52B&MI_01&COL01\\7&2E4F3B5C&0&0000",
      name: "HID-compliant mouse",
      cls: "mouse",
      manufacturer: "Microsoft",
      hw: ["HID\\VID_046D&PID_C52B&REV_2410&MI_01&Col01", "HID\\VID_046D&PID_C52B&MI_01&Col01", "HID\\VID_046D&UP:0001_U:0002"],
      compat: ["HID_DEVICE_SYSTEM_MOUSE", "HID_DEVICE_UP:0001_U:0002", "HID_DEVICE"],
      driver: inbox("msmouse.inf", "HID_Mouse_Inst.NT", "HID-compliant mouse", 0x00ff_2000, "HID_DEVICE_SYSTEM_MOUSE"),
      parent: RECEIVER_MI_01,
    }),
    view({
      id: "HID\\DLL0B04&COL01\\5&3A2B1C4D&0&0000",
      name: "Dell Touchpad",
      cls: "mouse",
      manufacturer: "Alps Alpine",
      hw: ["HID\\VEN_DLL&DEV_0B04&Col01", "HID\\DLL0B04&Col01", "HID\\*DLL0B04&Col01", "HID\\VID_044E&UP:0001_U:0002"],
      compat: ["HID_DEVICE_SYSTEM_MOUSE", "HID_DEVICE_UP:0001_U:0002", "HID_DEVICE"],
      driver: oem({
        n: 61,
        provider: "Alps Alpine",
        version: "10.3201.101.215",
        date: "2023-05-17",
        section: "ApMouse_Inst",
        description: "Dell Touchpad",
        rank: 0x00ff_0001,
        matched: "hid\\dll0b04&col01",
      }),
      parent: TOUCHPAD_PARENT,
    }),
    view({
      id: "HID\\DLL0B04&COL02\\5&3A2B1C4D&0&0001",
      name: "HID-compliant touch pad",
      cls: "hid",
      manufacturer: "Microsoft",
      hw: ["HID\\VEN_DLL&DEV_0B04&Col02", "HID\\DLL0B04&Col02", "HID\\*DLL0B04&Col02", "HID\\VID_044E&UP:000D_U:0005"],
      compat: ["HID_DEVICE_UP:000D_U:0005", "HID_DEVICE"],
      driver: inbox("input.inf", "HID_Raw_Inst.NT", "HID-compliant touch pad", 0x00ff_2000, "HID_DEVICE_UP:000D_U:0005"),
      parent: TOUCHPAD_PARENT,
    }),
    view({
      id: "HID\\DLL0B04&COL03\\5&3A2B1C4D&0&0002",
      name: "HID-compliant mouse",
      cls: "mouse",
      manufacturer: "Microsoft",
      hw: ["HID\\VEN_DLL&DEV_0B04&Col03", "HID\\DLL0B04&Col03", "HID\\*DLL0B04&Col03", "HID\\VID_044E&UP:0001_U:0002"],
      compat: ["HID_DEVICE_SYSTEM_MOUSE", "HID_DEVICE_UP:0001_U:0002", "HID_DEVICE"],
      driver: inbox("msmouse.inf", "HID_Mouse_Inst.NT", "HID-compliant mouse", 0x00ff_2000, "HID_DEVICE_SYSTEM_MOUSE"),
      parent: TOUCHPAD_PARENT,
    }),
    view({
      id: RECEIVER_MI_00,
      name: "USB Input Device",
      cls: "hid",
      manufacturer: "(Standard system devices)",
      hw: ["USB\\VID_046D&PID_C52B&REV_2410&MI_00", "USB\\VID_046D&PID_C52B&MI_00"],
      compat: usbClass("03", "01", "01"),
      driver: inbox("input.inf", "HID_Inst.NT", "USB Input Device", 0x00ff_2002, "USB\\Class_03"),
      location: "0000.0014.0000.002.000.000.000.000.000",
      parent: RECEIVER,
    }),

    // Bluetooth
    view({
      id: "USB\\VID_8087&PID_0033\\5&3B1C2D4E&0&10",
      name: "Intel(R) Wireless Bluetooth(R)",
      cls: "bluetooth",
      manufacturer: "Intel Corporation",
      hw: ["USB\\VID_8087&PID_0033&REV_0000", "USB\\VID_8087&PID_0033"],
      compat: usbClass("E0", "01", "01"),
      driver: oem({
        n: 34,
        provider: "Intel Corporation",
        version: "23.40.0.2",
        date: "2024-02-20",
        section: "ibtusb",
        description: "Intel(R) Wireless Bluetooth(R)",
        rank: 0x00ff_0001,
        matched: "usb\\vid_8087&pid_0033",
      }),
      location: "Port_#0010.Hub_#0001",
      parent: ROOT_HUB,
    }),
    view({
      id: "BTH\\MS_BTHBRB\\7&1F3B8E4D&0&1",
      name: "Microsoft Bluetooth Enumerator",
      cls: "bluetooth",
      manufacturer: "Microsoft",
      hw: ["BTH\\MS_BTHBRB"],
      driver: inbox("bth.inf", "BthEnum.NT", "Microsoft Bluetooth Enumerator", 0x00ff_0000, "BTH\\MS_BTHBRB"),
      parent: "USB\\VID_8087&PID_0033\\5&3B1C2D4E&0&10",
    }),
    view({
      // A Bluetooth service Windows has no profile driver for: it runs in raw mode.
      id: "BTHENUM\\{00001200-0000-1000-8000-00805F9B34FB}_VID&0001000F_PID&1200\\8&2B1C3D4E&0&A4C3F0123456_C00000000",
      name: "Device Identification Service",
      cls: null,
      hw: ["BTHENUM\\{00001200-0000-1000-8000-00805f9b34fb}_VID&0001000f_PID&1200"],
      compat: ["BTHENUM\\{00001200-0000-1000-8000-00805f9b34fb}"],
      driver: null,
      state: { rawDeviceOk: true },
      parent: "BTH\\MS_BTHBRB\\7&1F3B8E4D&0&1",
    }),

    // USB
    view({
      id: XHCI,
      name: "Intel(R) USB 3.20 eXtensible Host Controller - 1.20 (Microsoft)",
      cls: "usb",
      manufacturer: "Generic USB xHCI Host Controller",
      ...xhci,
      driver: inbox("usbxhci.inf", "Generic.Install.NT", "USB xHCI Compliant Host Controller", 0x00ff_2005, "PCI\\CC_0C0330"),
      location: "PCI bus 0, device 20, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: ROOT_HUB,
      name: "USB Root Hub (USB 3.0)",
      cls: "usb",
      manufacturer: "(Standard USB HUBs)",
      hw: ["USB\\ROOT_HUB30&VID8086&PID51ED&REV0001", "USB\\ROOT_HUB30&VID8086&PID51ED", "USB\\ROOT_HUB30"],
      driver: inbox("usbhub3.inf", "Generic.Install.NT", "USB Root Hub (USB 3.0)", 0x00ff_0002, "USB\\ROOT_HUB30"),
      parent: XHCI,
    }),
    view({
      id: WEBCAM,
      name: "USB Composite Device",
      cls: "usb",
      manufacturer: "(Standard USB Host Controller)",
      hw: ["USB\\VID_0BDA&PID_5634&REV_0005", "USB\\VID_0BDA&PID_5634"],
      compat: composite,
      driver: inbox("usb.inf", "Composite.Dev.NT", "USB Composite Device", 0x00ff_2003, "USB\\COMPOSITE"),
      location: "Port_#0006.Hub_#0001",
      parent: ROOT_HUB,
    }),

    // Camera, biometric
    view({
      id: "USB\\VID_0BDA&PID_5634&MI_00\\6&1A2B3C4D&0&0000",
      name: "Integrated Webcam",
      cls: "camera",
      manufacturer: "Realtek Semiconductor Corp.",
      hw: ["USB\\VID_0BDA&PID_5634&REV_0005&MI_00", "USB\\VID_0BDA&PID_5634&MI_00"],
      compat: usbClass("0E", "03", "00"),
      driver: oem({
        n: 52,
        provider: "Realtek Semiconductor Corp.",
        version: "10.0.22000.20322",
        date: "2023-06-15",
        section: "RtsUvc.Dell.NT",
        description: "Integrated Webcam",
        rank: 0x00ff_0001,
        matched: "usb\\vid_0bda&pid_5634&mi_00",
      }),
      location: "0000.0014.0000.006.000.000.000.000.000",
      parent: WEBCAM,
    }),
    view({
      id: "USB\\VID_27C6&PID_63AC\\UIDA2B1C3D4",
      name: "Goodix fingerprint",
      cls: "biometric",
      manufacturer: "Goodix",
      hw: ["USB\\VID_27C6&PID_63AC&REV_0100", "USB\\VID_27C6&PID_63AC"],
      compat: usbClass("FF", "00", "00"),
      driver: oem({
        n: 58,
        provider: "Goodix",
        version: "3.12804.0.240",
        date: "2023-09-26",
        section: "Goodix_Install.NT",
        description: "Goodix fingerprint",
        rank: 0x00ff_0001,
        matched: "usb\\vid_27c6&pid_63ac",
      }),
      location: "Port_#0009.Hub_#0001",
      parent: ROOT_HUB,
    }),

    // Printer, monitor, firmware, software
    view({
      id: "SWD\\PRINTENUM\\{084F01FA-E634-4D77-83EE-074817C03581}",
      name: "Microsoft Print to PDF",
      cls: "printQueue",
      manufacturer: "Microsoft",
      hw: ["PRINTENUM\\{084f01fa-e634-4d77-83ee-074817c03581}", "PRINTENUM\\LocalPrintQueue", "{084f01fa-e634-4d77-83ee-074817c03581}"],
      compat: ["PRINTENUM\\PrintQueue", "SWD\\PrintQueue", "SWD\\GenericRaw", "SWD\\Generic"],
      driver: inbox("printqueue.inf", "NO_DRV_LOCAL", "Local Print Queue", 0x00ff_0001, "PRINTENUM\\LocalPrintQueue"),
    }),
    view({
      id: "DISPLAY\\AUO2D9A\\4&2C1B3A5D&0&UID8388688",
      name: "Generic PnP Monitor",
      cls: "monitor",
      manufacturer: "(Standard monitor types)",
      hw: ["MONITOR\\AUO2D9A"],
      compat: ["*PNP09FF"],
      driver: inbox("monitor.inf", "PnPMonitor.Install", "Generic PnP Monitor", 0x00ff_2000, "*PNP09FF"),
      parent: IGPU,
    }),
    view({
      id: "UEFI\\RES_{6E2D3B1A-4C5F-4E8A-9B7C-1D2E3F4A5B6C}\\0",
      name: "System Firmware",
      cls: "firmware",
      manufacturer: "Dell Inc.",
      hw: ["UEFI\\RES_{6e2d3b1a-4c5f-4e8a-9b7c-1d2e3f4a5b6c}&REV_1150000", "UEFI\\RES_{6e2d3b1a-4c5f-4e8a-9b7c-1d2e3f4a5b6c}"],
      driver: oem({
        n: 5,
        provider: "Dell Inc.",
        version: "1.21.0.0",
        date: "2024-08-14",
        section: "Firmware_Install",
        description: "System Firmware",
        rank: 0x00ff_0000,
        matched: "UEFI\\RES_{6e2d3b1a-4c5f-4e8a-9b7c-1d2e3f4a5b6c}&REV_1150000",
      }),
      parent: ACPI_SYSTEM,
    }),
    view({
      id: "SWD\\DRIVERENUM\\{A7F3B2C1-0D4E-4F5A-8B6C-7D8E9F0A1B2C}#APO&1&4C2D1E3F&0",
      name: "Realtek Audio Effects Component",
      cls: "software",
      manufacturer: "Realtek",
      hw: ["SWC\\VEN_10EC&AID_0001"],
      driver: oem({
        n: 26,
        provider: "Realtek Semiconductor Corp.",
        version: "13.0.6000.1110",
        date: "2023-08-31",
        section: "RtkAPO.Install",
        description: "Realtek Audio Effects Component",
        rank: 0x00ff_0000,
        matched: "SWC\\VEN_10EC&AID_0001",
      }),
    }),
    view({
      id: "SWD\\DRIVERENUM\\{B1C2D3E4-F5A6-4B7C-8D9E-0F1A2B3C4D5E}#HSA&1&4C2D1E3F&0",
      name: "Realtek Hardware Support Application",
      cls: "software",
      manufacturer: "Realtek",
      hw: ["SWC\\VEN_10EC&HID_0001"],
      driver: oem({
        n: 27,
        provider: "Realtek Semiconductor Corp.",
        version: "11.0.6000.288",
        date: "2023-08-31",
        section: "RtkHSA.Install",
        description: "Realtek Hardware Support Application",
        rank: 0x00ff_0000,
        matched: "SWC\\VEN_10EC&HID_0001",
      }),
    }),

    // Other: a missing driver, a failing one, and system odds and ends
    view({
      id: "PCI\\VEN_8086&DEV_461D&SUBSYS_0B041028&REV_02\\3&11583659&0&20",
      name: "PCI Data Acquisition and Signal Processing Controller",
      cls: null,
      ...dtt,
      driver: null,
      state: { started: false, problem: 28, problemStatus: 0xc000_0490 },
      location: "PCI bus 0, device 4, function 0",
      parent: ROOT_COMPLEX,
    }),
    view({
      id: "PCI\\VEN_10EC&DEV_525A&SUBSYS_0B041028&REV_01\\4&3C2D1E0F&0&00E1",
      name: "Realtek PCIE CardReader",
      cls: "mtd",
      manufacturer: "Realtek Semiconductor Corp.",
      ...cardReader,
      driver: oem({
        n: 41,
        provider: "Realtek Semiconductor Corp.",
        version: "10.0.22000.21355",
        date: "2023-04-10",
        section: "RTSPER.NT",
        description: "Realtek PCIE CardReader",
        rank: 0x00ff_2001,
        matched: "pci\\ven_10ec&dev_525a",
      }),
      state: { started: false, problem: 10, problemStatus: 0xc000_0001 },
      location: "PCI bus 3, device 0, function 0",
      parent: ROOT_PORT_NVME,
    }),
    view({
      id: "ACPI\\MSFT0101\\1",
      name: "Trusted Platform Module 2.0",
      cls: "security",
      manufacturer: "(Standard)",
      hw: ["ACPI\\VEN_MSFT&DEV_0101", "ACPI\\MSFT0101", "*MSFT0101"],
      driver: inbox("tpm.inf", "Tpm2BaseInstall", "Trusted Platform Module 2.0", 0x00ff_0001, "ACPI\\MSFT0101"),
      parent: ACPI_SYSTEM,
    }),
    view({
      id: "ROOT\\ACPI_HAL\\0000",
      name: "ACPI x64-based PC",
      cls: "computer",
      manufacturer: "(Standard computers)",
      hw: ["acpiapic"],
      driver: inbox("hal.inf", "ACPI_AMD64_HAL", "ACPI x64-based PC", 0x00ff_0000, "acpiapic"),
      parent: "HTREE\\ROOT\\0",
    }),
  ];
}

/** Installed but not connected: returned only when the scan includes them. */
function disconnectedDevices(): DeviceView[] {
  return [
    view({
      // Windows has neither a friendly name nor a description for it, so the scan names it
      // by its instance ID; the UI shows the driver's description instead.
      id: "ACPI\\PNP0C0C\\2&DABA3FF&0",
      name: "ACPI\\PNP0C0C\\2&DABA3FF&0",
      cls: "system",
      manufacturer: "(Standard system devices)",
      hw: ["ACPI\\VEN_PNP&DEV_0C0C", "ACPI\\PNP0C0C", "*PNP0C0C"],
      driver: inbox("machine.inf", "NO_DRV", "ACPI Power Button", 0x00ff_0002, "*PNP0C0C"),
      state: { present: false, started: false, rawDeviceOk: true },
      parent: ACPI_SYSTEM,
    }),
    view({
      id: "USB\\VID_1050&PID_0407\\5&2A1B3C4D&0&3",
      name: "YubiKey OTP+FIDO+CCID",
      cls: "usb",
      manufacturer: "(Standard USB Host Controller)",
      hw: ["USB\\VID_1050&PID_0407&REV_0571", "USB\\VID_1050&PID_0407"],
      compat: [
        "USB\\DevClass_00&SubClass_00&Prot_00",
        "USB\\DevClass_00&SubClass_00",
        "USB\\DevClass_00",
        "USB\\COMPOSITE",
      ],
      driver: inbox("usb.inf", "Composite.Dev.NT", "USB Composite Device", 0x00ff_2003, "USB\\COMPOSITE"),
      state: { present: false, started: false },
      location: "Port_#0003.Hub_#0001",
      parent: ROOT_HUB,
    }),
    view({
      id: "USBSTOR\\DISK&VEN_SANDISK&PROD_ULTRA&REV_1.00\\4C530001230812116543&0",
      name: "SanDisk Ultra USB Device",
      cls: "diskDrive",
      manufacturer: "(Standard disk drives)",
      hw: [
        "USBSTOR\\DiskSanDisk_Ultra___________1.00",
        "USBSTOR\\DiskSanDisk_Ultra___________",
        "USBSTOR\\DiskSanDisk_",
        "USBSTOR\\SanDisk_Ultra___________1",
        "SanDisk_Ultra___________1",
        "USBSTOR\\GenDisk",
        "GenDisk",
      ],
      driver: inbox("disk.inf", "disk_install.NT", "Disk drive", 0x00ff_0006, "GenDisk"),
      state: { present: false, started: false },
    }),
  ];
}

/**
 * Every badge and marker at once, for reviewing the status colours. On the fixture it picks
 * named devices; on another inventory (the preview's local snapshot) the first three
 * third-party drivers that work.
 */
export function withEveryStatus(views: readonly DeviceView[]): DeviceView[] {
  if (!views.some((v) => v.device.name === "Goodix fingerprint")) {
    const picks = views.filter((v) => v.device.driver?.inbox === null && v.device.state.problem === null).slice(0, 3);
    return views.map((v) => {
      const pick = picks.indexOf(v);
      if (pick === 0) return { ...v, status: "updateAvailable" };
      if (pick === 1) return { ...v, status: "upToDate" };
      if (pick === 2) return { ...v, device: { ...v.device, state: { ...v.device.state, started: false, problem: 52 } } };
      return v;
    });
  }
  return views.map((v) => {
    switch (v.device.name) {
      case "Intel(R) Wi-Fi 6E AX211 160MHz":
        return { ...v, status: "updateAvailable" };
      case "Intel(R) Ethernet Connection (16) I219-LM":
        return { ...v, status: "upToDate" };
      case "Goodix fingerprint":
        return { ...v, device: { ...v.device, state: { ...v.device.state, started: false, problem: 52 } } };
      default:
        return v;
    }
  });
}

const DELL: SystemInfo = {
  manufacturer: "Dell Inc.",
  productName: "Latitude 5530",
  productVersion: null,
  sku: "0B04",
  family: "Latitude",
  baseboardManufacturer: "Dell Inc.",
  baseboardProduct: "0R6TKJ",
  biosVersion: "1.21.0",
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
};

export function fixtureSystem(state: FixtureState): SystemInfo {
  switch (state) {
    case "managed":
      return {
        ...DELL,
        os: { ...DELL.os, productName: "Windows 11 Enterprise" },
        policy: {
          excludeWuDrivers: true,
          wsusServer: "https://wsus.corp.example:8531",
          noInternetWu: true,
          driversFromWsus: true,
          searchOrderConfig: 0,
          deviceInstallRestricted: false,
          allowAttestationSigned: false,
        },
        managed: true,
      };
    case "readonly":
      return {
        ...DELL,
        productName: "Latitude 7455",
        sku: "0C9A",
        biosVersion: "1.4.0",
        os: { ...DELL.os, nativeArch: "arm64", processArch: "arm64" },
        readOnly: true,
      };
    default:
      return DELL;
  }
}

/** What `scan_devices` returns for a preview state. */
export function fixtureSnapshot(state: FixtureState, includeNotPresent: boolean): InventorySnapshot {
  const system = fixtureSystem(state);
  let devices: DeviceView[] = [];
  if (state !== "empty") {
    devices = presentDevices();
    if (includeNotPresent) devices = [...devices, ...disconnectedDevices()];
    if (state === "statuses") devices = withEveryStatus(devices);
  }
  return { takenAt: new Date().toISOString(), system, devices };
}
