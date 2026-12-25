import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
import { isThirdPartyInf, reinstallRefusal, removeRefusal } from "./driverActions";
import { driver, state, view } from "./testing";

const device = (overrides: Parameters<typeof view>[0]) => view(overrides).device;

describe("remove and reinstall", () => {
  it("tells installed packages from drivers that ship with Windows", () => {
    expect(isThirdPartyInf("oem12.inf")).toBe(true);
    expect(isThirdPartyInf("OEM3.INF")).toBe(true);
    for (const name of ["machine.inf", "oem.inf", "oemx.inf", "oem1.inf.bak"]) expect(isThirdPartyInf(name)).toBe(false);
  });

  it("removes only a third-party driver, and reinstalls either kind", () => {
    const own = device({ driver: driver({ infName: "oem12.inf", version: "1.0.0.0", date: "2024-01-01" }) });
    expect(removeRefusal(own)).toBeNull();
    expect(reinstallRefusal(own)).toBeNull();
    const inbox = device({ driver: driver({ infName: "machine.inf", version: "1.0.0.0", date: "2024-01-01" }) });
    expect(removeRefusal(inbox)).toBe(tr.detail.refusedInbox);
    expect(reinstallRefusal(inbox)).toBeNull();
  });

  it("refuses what the backend would refuse", () => {
    const own = driver({ infName: "oem12.inf", version: "1.0.0.0", date: "2024-01-01" });
    const gone = device({ driver: own, state: state({ present: false }) });
    expect(removeRefusal(gone)).toBe(tr.detail.refusedNotPresent);
    const firmware = device({ driver: own, category: "firmware" });
    expect(removeRefusal(firmware)).toBe(tr.detail.refusedFirmware);
    expect(reinstallRefusal(firmware)).toBe(tr.detail.refusedFirmware);
    const undated = device({ driver: { ...own, date: null } });
    expect(removeRefusal(undated)).toBeNull();
    expect(reinstallRefusal(undated)).toBe(tr.detail.refusedNoVersion);
    expect(removeRefusal(device({ driver: null }))).toBe(tr.detail.noDriver);
  });
});
