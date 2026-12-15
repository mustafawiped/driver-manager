import { describe, expect, it } from "vitest";
import type { DevNodeState } from "../bindings/DevNodeState";
import { tr } from "../i18n";
import { describeProblem, deviceConditions, isFailingDriver } from "./conditions";

const state = (overrides: Partial<DevNodeState> = {}): DevNodeState => ({
  present: true,
  started: true,
  disabled: false,
  problem: null,
  problemStatus: null,
  hidden: false,
  rawDeviceOk: false,
  ...overrides,
});

const kinds = (s: DevNodeState) => deviceConditions(s).map((c) => c.kind);

describe("deviceConditions", () => {
  it("marks codes 10, 31, 37, 39 and 43 as a failed driver", () => {
    for (const problem of [10, 31, 37, 39, 43]) {
      expect(kinds(state({ problem, started: false })), String(problem)).toEqual(["failed"]);
    }
  });

  it("marks code 52 as a signature problem, 22 as disabled", () => {
    expect(kinds(state({ problem: 52 }))).toEqual(["signature"]);
    expect(kinds(state({ problem: 22, disabled: true, started: false }))).toEqual(["disabled"]);
  });

  it("marks a device that is not present as disconnected", () => {
    expect(kinds(state({ present: false, started: false }))).toEqual(["disconnected"]);
    expect(kinds(state({ present: false, problem: 22 }))).toEqual(["disabled", "disconnected"]);
  });

  it("explains a disabled device without repeating its label", () => {
    const [disabled] = deviceConditions(state({ problem: 22, disabled: true, started: false }));
    expect(disabled?.label).toBe(tr.status.conditionDisabled);
    expect(disabled?.detail).toBe(tr.status.disabledDetail);
    expect(disabled?.detail.toLocaleLowerCase("tr-TR")).not.toContain(tr.status.conditionDisabled.toLocaleLowerCase("tr-TR"));
  });

  it("adds no marker for a missing driver or a healthy device", () => {
    expect(kinds(state({ problem: 28 }))).toEqual([]);
    expect(kinds(state())).toEqual([]);
  });
});

describe("describeProblem", () => {
  it("uses the Device Manager meaning, else the bare code", () => {
    expect(describeProblem(10)).toBe("Kod 10: Başlatılamıyor");
    expect(describeProblem(28)).toBe("Kod 28: Sürücüler kurulu değil");
    expect(describeProblem(52)).toBe("Kod 52: İmza doğrulanamıyor");
    expect(describeProblem(7)).toBe("Sorun kodu 7");
  });

  it("knows which codes mean a failing driver", () => {
    expect(isFailingDriver(43)).toBe(true);
    expect(isFailingDriver(28)).toBe(false);
    expect(isFailingDriver(null)).toBe(false);
  });
});
