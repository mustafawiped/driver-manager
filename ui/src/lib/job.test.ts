import { describe, expect, it } from "vitest";
import type { AppError } from "../bindings/AppError";
import type { ItemOutcome } from "../bindings/ItemOutcome";
import type { SignatureInfo } from "../bindings/SignatureInfo";
import type { JobEvent } from "../bindings/JobEvent";
import type { JobSummary } from "../bindings/JobSummary";
import {
  bytesText,
  canCancel,
  changedDrivers,
  downloadFraction,
  failureText,
  isSecurityBlock,
  itemAnnouncement,
  jobEnding,
  jobReducer,
  jobTitle,
  outcomeCounts,
  outcomeMeta,
  stageText,
  restartRequired,
  type JobRun,
} from "./job";
import type { PlanSpec } from "./plan";
import { plan, planItem } from "./testing";

const SPEC: PlanSpec = { kind: "install", candidates: ["cand-1", "cand-2"], check: false };
const PLAN = plan({ items: [planItem({ title: "Network" }), planItem({ title: "Audio", candidateId: "cand-2" })] });

function started(): JobRun {
  const job = jobReducer(null, { type: "start", id: 1, spec: SPEC, plan: PLAN, at: 1000 });
  if (job === null) throw new Error("no job");
  return job;
}

function feed(job: JobRun, ...events: JobEvent[]): JobRun {
  let next: JobRun | null = job;
  for (const event of events) next = jobReducer(next, { type: "event", id: job.id, event, at: 1500 });
  if (next === null) throw new Error("no job");
  return next;
}

const REPORT = { publishedInf: "oem57.inf", devicesUpdated: ["A"], alsoUpdated: [], rebootRequired: false };
const INSTALLED: ItemOutcome = { result: "installed", detail: REPORT };
const WHQL: SignatureInfo = { kind: "whql", signer: null, issuer: null, certSha256: null, signedAt: null, ekus: [] };
const HASH: AppError = { code: "hashMismatch", message: "The download does not match its published hash.", detail: null, retriable: false };

describe("jobReducer", () => {
  it("takes the job ID from Started and folds stages, bytes, log lines and outcomes per item", () => {
    const job = feed(
      started(),
      { kind: "started", data: { jobId: "job-7", dryRun: false } },
      { kind: "stage", data: { item: 0, stage: "downloading" } },
      { kind: "progress", data: { item: 0, doneBytes: 512, totalBytes: 1024 } },
      { kind: "log", data: { level: "info", message: "Downloaded." } },
      { kind: "stage", data: { item: null, stage: "awaitingElevation" } },
      { kind: "itemDone", data: { item: 0, candidate: "cand-1", outcome: INSTALLED } },
    );
    expect(job.jobId).toBe("job-7");
    expect(job.stage).toBe("awaitingElevation");
    expect(job.items[0]).toMatchObject({ stage: "downloading", doneBytes: 512, totalBytes: 1024, outcome: INSTALLED });
    expect(job.items[1]?.outcome).toBeNull();
    expect(job.log).toEqual([{ offsetMs: 500, level: "info", message: "Downloaded." }]);
    const first = job.items[0];
    expect(first === undefined ? null : downloadFraction(first)).toBe(0.5);
  });

  it("keeps the latest stage, job-wide or per item, as what the job does now", () => {
    const wide = feed(started(), { kind: "stage", data: { item: null, stage: "staging" } });
    expect(wide.current).toEqual({ item: null, stage: "staging" });
    const item = feed(wide, { kind: "stage", data: { item: 1, stage: "installing" } });
    expect(item.current).toEqual({ item: 1, stage: "installing" });
    expect(item.stage).toBe("staging");
  });

  it("ignores events for items the plan does not have, and events of an older job", () => {
    const job = feed(started(), { kind: "stage", data: { item: 9, stage: "installing" } });
    expect(job.items.map((i) => i.stage)).toEqual([null, null]);
    expect(jobReducer(job, { type: "event", id: 99, event: { kind: "started", data: { jobId: "x", dryRun: false } }, at: 0 })).toBe(job);
  });

  it("takes the outcomes from the summary, in the plan's order", () => {
    const summary: JobSummary = {
      jobId: "job-7",
      dryRun: false,
      outcomes: [INSTALLED, { result: "blocked", detail: HASH }],
      rebootRequired: true,
      restorePointSequence: 42,
      restorePointReused: false,
    };
    const job = jobReducer(started(), { type: "finished", id: 1, summary, at: 9000 });
    expect(job?.phase).toBe("finished");
    expect(job?.items.map((i) => i.outcome?.result)).toEqual(["installed", "blocked"]);
    expect(job === null ? "" : outcomeCounts(job)).toBe("1 kuruldu, 1 engellendi.");
    expect(job === null ? "" : jobEnding(job)).toBe("1 kuruldu, 1 engellendi. Önce #42 numaralı geri yükleme noktası oluşturuldu.");
    expect(job !== null && restartRequired(job)).toBe(true);
    expect(job !== null && changedDrivers(job)).toBe(true);
    expect(job === null ? null : itemAnnouncement(job, 1)).toBe("Audio: Engellendi.");
    expect(job === null ? "" : jobTitle(job)).toBe("Kurulum bitti");
  });

  it("records a rejection as a failed job that keeps the outcomes it got", () => {
    const job = feed(started(), { kind: "itemDone", data: { item: 0, candidate: "cand-1", outcome: { result: "cancelled" } } });
    const error: AppError = { code: "elevationDenied", message: "x", detail: null, retriable: false };
    const failed = jobReducer(job, { type: "failed", id: 1, error, at: 2000 });
    expect(failed?.phase).toBe("failed");
    expect(failed === null ? "" : jobEnding(failed)).toBe(
      "Windows değişiklik yapma izni alamadı, bu yüzden hiçbir şey değişmedi. 1 iptal edildi, 1 yapılmadı.",
    );
    expect(failed !== null && changedDrivers(failed)).toBe(false);
  });

  it("asks to cancel once and remembers whether the request went out", () => {
    let job: JobRun | null = started();
    expect(canCancel(job)).toBe(true);
    job = jobReducer(job, { type: "cancelRequested", id: 1 });
    expect(job?.cancel).toBe("requested");
    expect(job !== null && canCancel(job)).toBe(false);
    expect(jobReducer(job, { type: "cancelRequested", id: 1 })).toBe(job);
    job = jobReducer(job, { type: "cancelSent", id: 1, ok: false });
    expect(job?.cancel).toBe("failed");
    expect(job !== null && canCancel(job)).toBe(true);
  });

  it("closes only an ended job", () => {
    const job = started();
    expect(jobReducer(job, { type: "dismiss" })).toBe(job);
    const done = jobReducer(job, { type: "failed", id: 1, error: HASH, at: 2 });
    expect(jobReducer(done, { type: "dismiss" })).toBeNull();
  });
});

describe("outcomeMeta", () => {
  it("shows verification refusals as final", () => {
    expect(outcomeMeta({ result: "blocked", detail: HASH }, "install")).toMatchObject({ label: "Engellendi", final: true, tone: "problem" });
    expect(outcomeMeta({ result: "failed", detail: { ...HASH, code: "installFailed" } }, "install").final).toBe(false);
    expect(isSecurityBlock("rankNotBetter")).toBe(true);
    expect(isSecurityBlock("network")).toBe(false);
  });

  it("tells a passed check from one that found no update", () => {
    const signature = WHQL;
    const passed = outcomeMeta({ result: "wouldInstall", detail: { devices: ["A"], alsoAffected: ["B"], verdict: "betterRank", signature } }, "install");
    expect(passed.label).toBe("Denetim geçti");
    expect(passed.detail).toBe(
      "Kurulu sürücüden daha iyi derecede. İmza: WHQL, Microsoft imzalı. Ayrıca 1 cihazı daha güncellerdi.",
    );
    const kept = outcomeMeta({ result: "wouldInstall", detail: { devices: ["A"], alsoAffected: [], verdict: "lowerRank", signature } }, "install");
    expect(kept.label).toBe("Denetlendi: güncelleme değil");
  });

  it("names a removal and a reinstall", () => {
    expect(outcomeMeta(INSTALLED, "remove").label).toBe("Kaldırıldı");
    expect(outcomeMeta(INSTALLED, "remove").detail).toBeNull();
    expect(outcomeMeta({ result: "installed", detail: { ...REPORT, alsoUpdated: ["B"] } }, "remove").detail).toBe("1 cihaz daha değişti.");
    expect(outcomeMeta(INSTALLED, "reinstall").label).toBe("Yeniden yüklendi");
    expect(stageText("installing", "remove")).toBe("Kaldırılıyor");
    expect(stageText("installing", "reinstall")).toBe("Yeniden yükleniyor");
    expect(stageText("installing", "install")).toBe("Kuruluyor");
    expect(stageText("backingUp", "remove")).toBe("Geçerli sürücü kaydediliyor");
  });

  it("names a backup deletion and the devices an install moved", () => {
    expect(outcomeMeta(INSTALLED, "deleteBackup").label).toBe("Yedek silindi");
    const both = outcomeMeta({ result: "installed", detail: { ...REPORT, alsoUpdated: ["B", "C"] } }, "install");
    expect(both.detail).toBe("1 cihaz artık yeni sürücüyü kullanıyor. Windows 2 cihazı daha bu sürücüye geçirdi.");
  });
});

describe("text helpers", () => {
  it("formats bytes", () => {
    expect(bytesText(512, null)).toBe("512 B");
    expect(bytesText(5 * 1024 * 1024, 48 * 1024 * 1024)).toBe("5,0 MB / 48,0 MB");
  });

  it("explains job-wide failures by code and falls back to the backend's sentence", () => {
    expect(failureText({ code: "planChanged", message: "m", detail: null, retriable: false })).toContain("yeniden planlayın");
    expect(failureText({ code: "helperFailed", message: "The helper stopped.", detail: null, retriable: false })).toBe(
      "The helper stopped.",
    );
  });
});
