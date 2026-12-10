// Browser preview (development only): answers the Phase 2 commands from a fixture through
// Tauri's IPC mock, then starts the real app. Open /preview.html, optionally with
// ?state=managed|readonly|error|empty|loading|statuses.
//
// If src/dev/snapshot.local.json exists (a real InventorySnapshot, gitignored), it replaces
// the synthetic PC and device list, and the states apply to it: managed and readonly set
// those flags (with the fixture's managed policy), empty returns no devices, and statuses
// gives three of its third-party drivers the badges and marker a search would.
import { mockIPC } from "@tauri-apps/api/mocks";
import type { AppError } from "../bindings/AppError";
import type { DeviceDetail } from "../bindings/DeviceDetail";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { ScanOptions } from "../bindings/ScanOptions";
import type { SystemInfo } from "../bindings/SystemInfo";
import { fixtureSnapshot, fixtureState, fixtureSystem, withEveryStatus } from "./fixture";

/** Time a real scan takes on a laptop, so the loading state is visible. */
const SCAN_LATENCY_MS = 600;

const state = fixtureState(new URLSearchParams(window.location.search).get("state"));

const local = Object.values(
  import.meta.glob<InventorySnapshot>("./*.local.json", { eager: true, import: "default" }),
)[0];

const SCAN_ERROR: AppError = {
  code: "platform",
  message: "Windows did not return the device list.",
  detail: "CM_Get_Device_ID_List_SizeW returned CR_FAILURE (0x00000013)",
  retriable: true,
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** The local snapshot's devices; for ?state=statuses, picked among the connected ones once. */
const localDevices =
  local === undefined || state !== "statuses"
    ? (local?.devices ?? [])
    : [
        ...withEveryStatus(local.devices.filter((v) => v.device.state.present)),
        ...local.devices.filter((v) => !v.device.state.present),
      ];

function system(): SystemInfo {
  if (local === undefined) return fixtureSystem(state);
  switch (state) {
    case "managed":
      return { ...local.system, policy: fixtureSystem("managed").policy, managed: true };
    case "readonly": {
      const os = { ...local.system.os, nativeArch: "arm64", processArch: "arm64" } as const;
      return { ...local.system, os, readOnly: true };
    }
    default:
      return local.system;
  }
}

function snapshot(includeNotPresent: boolean): InventorySnapshot {
  if (local === undefined) return fixtureSnapshot(state, includeNotPresent);
  let devices = includeNotPresent ? localDevices : localDevices.filter((v) => v.device.state.present);
  if (state === "empty") devices = [];
  return { ...local, takenAt: new Date().toISOString(), system: system(), devices };
}

mockIPC(async (cmd, payload) => {
  const args = (payload ?? {}) as Record<string, unknown>;
  switch (cmd) {
    case "get_system_info":
      await wait(40);
      return system();
    case "scan_devices": {
      const options = args.options as ScanOptions;
      if (state === "loading") return new Promise(() => {});
      await wait(SCAN_LATENCY_MS);
      if (state === "error") throw SCAN_ERROR;
      return snapshot(options.includeNotPresent);
    }
    case "get_device_detail": {
      await wait(60);
      const id = args.deviceId as string;
      const view = snapshot(true).devices.find((v) => v.device.id === id);
      if (view === undefined) {
        throw { code: "notFound", message: "This device is no longer present.", detail: id, retriable: false } satisfies AppError;
      }
      return { view, candidates: [], history: [] } satisfies DeviceDetail;
    }
    default:
      throw {
        code: "notSupported",
        message: `The preview does not answer "${cmd}".`,
        detail: null,
        retriable: false,
      } satisfies AppError;
  }
});

await import("../main");
