import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
import {
  RISK_TEXT,
  buildConfirmation,
  canConfirm,
  confirmBlocker,
  confirmLabel,
  dryRunChoice,
  itemNote,
  missingConsent,
  planDevices,
  planLead,
  planRisks,
  planTitle,
  restartLikely,
  restoreConsentOffered,
  restoreConsentRequired,
  restorePointText,
  riskLabel,
  snapshotLine,
  type ConfirmState,
} from "./plan";
import { plan, planItem, snapshot } from "./testing";

const NONE: ConfirmState = { acknowledged: new Set(), proceedWithoutRestorePoint: false };

describe("dryRunChoice", () => {
  it("starts from the default dry-run setting for installs and rollbacks", () => {
    expect(dryRunChoice({ kind: "install", candidates: ["c"], check: false }, true)).toEqual({ initial: true, locked: false, shown: true });
    expect(dryRunChoice({ kind: "install", candidates: ["c"], check: false }, false).initial).toBe(false);
    expect(dryRunChoice({ kind: "rollback", historyId: "h" }, true).initial).toBe(true);
    expect(dryRunChoice({ kind: "remove", device: "d" }, true)).toEqual({ initial: true, locked: false, shown: true });
    expect(dryRunChoice({ kind: "reinstall", device: "d" }, false).initial).toBe(false);
  });

  it("keeps a Check a dry run, and shows no switch for a backup deletion", () => {
    expect(dryRunChoice({ kind: "install", candidates: ["c"], check: true }, false)).toEqual({ initial: true, locked: true, shown: true });
    expect(dryRunChoice({ kind: "deleteBackup", historyId: "h" }, true)).toEqual({ initial: false, locked: true, shown: false });
  });
});

describe("planRisks", () => {
  it("lists every flag once, in the order the items first carry them", () => {
    const p = plan({
      items: [
        planItem({ risks: ["networkDrop", "rebootLikely"] }),
        planItem({ risks: ["rebootLikely", "bootCritical"] }),
      ],
    });
    expect(planRisks(p)).toEqual(["networkDrop", "rebootLikely", "bootCritical"]);
  });

  it("has a label and a sentence for every flag", () => {
    expect(riskLabel("fragileSource")).toBe(tr.plan.riskFallback);
    expect(riskLabel("bootCritical")).toBe(tr.results.risk.bootCritical);
    for (const text of Object.values(RISK_TEXT)) expect(text.length).toBeGreaterThan(10);
  });
});

describe("confirmation", () => {
  it("stays unavailable until every risk is ticked", () => {
    const p = plan({ items: [planItem({ risks: ["displayFlicker", "affectsOtherDevices"] })] });
    expect(canConfirm(p, NONE)).toBe(false);
    expect(confirmBlocker(p, NONE)).toBe(tr.plan.blockerRisks);
    const one: ConfirmState = { acknowledged: new Set(["displayFlicker"]), proceedWithoutRestorePoint: false };
    expect(missingConsent(p, one).risks).toEqual(["affectsOtherDevices"]);
    expect(confirmBlocker(p, one)).toBe(tr.plan.blockerRisk);
    const all: ConfirmState = { acknowledged: new Set(["displayFlicker", "affectsOtherDevices"]), proceedWithoutRestorePoint: false };
    expect(canConfirm(p, all)).toBe(true);
    expect(confirmBlocker(p, all)).toBeNull();
  });

  it("needs the restore-point consent when System Protection is off or a point may be reused", () => {
    for (const restorePoint of [{ state: "disabled" }, { state: "mayBeSkipped", since: "2026-12-13T08:00:00Z" }] as const) {
      const p = plan({ restorePoint });
      expect(restoreConsentRequired(p)).toBe(true);
      expect(canConfirm(p, NONE)).toBe(false);
      expect(confirmBlocker(p, NONE)).toBe(tr.plan.blockerRestore);
      expect(canConfirm(p, { ...NONE, proceedWithoutRestorePoint: true })).toBe(true);
    }
  });

  it("offers the consent as optional when the app cannot tell, and never for a dry run", () => {
    const unknown = plan({ restorePoint: { state: "unknown" } });
    expect(restoreConsentRequired(unknown)).toBe(false);
    expect(restoreConsentOffered(unknown)).toBe(true);
    expect(canConfirm(unknown, NONE)).toBe(true);
    const dry = plan({ dryRun: true, restorePoint: { state: "disabled" } });
    expect(restoreConsentRequired(dry)).toBe(false);
    expect(restoreConsentOffered(dry)).toBe(false);
  });

  it("echoes the plan and sends only the ticked risks and the consent offered", () => {
    const p = plan({ items: [planItem({ risks: ["networkDrop"] })], restorePoint: { state: "willCreate" } });
    const c = buildConfirmation(p, { acknowledged: new Set(["networkDrop"]), proceedWithoutRestorePoint: true });
    expect(c).toEqual({ planId: "plan-1", fingerprint: p.fingerprint, acknowledgedRisks: ["networkDrop"], proceedWithoutRestorePoint: false });
  });

  it("acknowledges a dry run's risks without ticks, since nothing changes", () => {
    const p = plan({ dryRun: true, restorePoint: { state: "notNeeded" }, items: [planItem({ risks: ["fragileSource"] })] });
    expect(canConfirm(p, NONE)).toBe(true);
    expect(buildConfirmation(p, NONE).acknowledgedRisks).toEqual(["fragileSource"]);
  });

  it("refuses an empty plan", () => {
    const p = plan({ items: [] });
    expect(canConfirm(p, NONE)).toBe(false);
    expect(confirmBlocker(p, NONE)).toBe(tr.plan.blockerEmpty);
  });
});

describe("wording", () => {
  it("names the plan by what it does", () => {
    expect(planTitle(plan())).toBe("1 sürücüyü kur");
    expect(planTitle(plan({ items: [planItem(), planItem()] }))).toBe("2 sürücüyü kur");
    expect(planTitle(plan({ dryRun: true }))).toBe("1 sürücüyü denetle");
    expect(planTitle(plan({ items: [planItem({ kind: "rollback" })] }))).toBe("1 sürücüyü geri al");
    expect(planTitle(plan({ items: [planItem({ kind: "deleteBackup" })] }))).toBe(tr.plan.titleDeleteBackup);
    expect(confirmLabel(plan())).toBe(tr.plan.confirmInstall);
    expect(confirmLabel(plan({ dryRun: true }))).toBe(tr.plan.confirmCheck);
    expect(confirmLabel(plan({ items: [planItem({ kind: "deleteBackup" })] }))).toBe(tr.plan.confirmDeleteBackup);
  });

  it("names a removal and a reinstall, and never promises a download in their dry run", () => {
    const remove = plan({ items: [planItem({ kind: "remove" })] });
    expect(planTitle(remove)).toBe("Sürücüyü kaldır");
    expect(confirmLabel(remove)).toBe("Kaldır");
    expect(itemNote(planItem({ kind: "remove" }))).toContain("Windows Update");
    const reinstall = plan({ items: [planItem({ kind: "reinstall" })] });
    expect(planTitle(reinstall)).toBe("Sürücüyü yeniden yükle");
    expect(confirmLabel(reinstall)).toBe("Yeniden yükle");
    expect(itemNote(planItem())).toBeNull();
    const dry = plan({ dryRun: true, items: [planItem({ kind: "remove" })] });
    expect(planTitle(dry)).toBe(tr.plan.titleCheckRemove);
    expect(planLead(dry)).toBe(tr.plan.leadDryRunShow);
    expect(planLead(plan({ dryRun: true }))).toBe(tr.plan.leadDryRun);
  });

  it("says when Windows may reuse a restore point", () => {
    const text = restorePointText(plan({ restorePoint: { state: "mayBeSkipped", since: "2026-12-13T08:00:00Z" } }));
    expect(text.text).toContain("13 Aralık 2026");
    expect(text.consent).not.toBeNull();
    expect(restorePointText(plan({ restorePoint: { state: "willCreate" } })).consent).toBeNull();
    expect(restorePointText(plan({ dryRun: true })).title).toBe(tr.plan.restoreDryTitle);
  });

  it("writes a driver snapshot from the parts that are known", () => {
    expect(snapshotLine(snapshot())).toBe("Intel, 1.0.0.0, 1 Mart 2024");
    expect(snapshotLine(snapshot({ provider: null, date: null }))).toBe("1.0.0.0");
    expect(snapshotLine(snapshot({ provider: null, version: null, date: null }))).toBe("oem42.inf");
    expect(snapshotLine(null)).toBeNull();
  });

  it("collects every device the plan changes and whether a restart is likely", () => {
    const p = plan({
      items: [planItem({ devices: ["A"], alsoAffected: ["B"], risks: ["rebootLikely"] }), planItem({ devices: ["B", "C"] })],
    });
    expect(planDevices(p)).toEqual(["A", "B", "C"]);
    expect(restartLikely(p)).toBe(true);
    expect(restartLikely({ ...p, dryRun: true })).toBe(false);
  });
});
