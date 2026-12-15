import { describe, expect, it } from "vitest";
import type { AppError } from "../bindings/AppError";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantSuggestion } from "../bindings/AssistantSuggestion";
import type { AssistantUsage } from "../bindings/AssistantUsage";
import {
  COUNTER_FROM,
  EMPTY_CONVERSATION,
  MAX_MESSAGE,
  SUGGESTION_LABELS,
  canSend,
  conversationReducer,
  groupDigits,
  isBusy,
  keyProblem,
  remainingText,
  setupNeeded,
  stopText,
  suggestionPlan,
  toolText,
  usageText,
  type Conversation,
  type ConversationAction,
  type Reply,
} from "./assistant";
import { dryRunChoice } from "./plan";

const USAGE: AssistantUsage = { inputTokens: 1200, outputTokens: 340, cacheReadTokens: 9800, cacheWriteTokens: 0, requests: 3 };
const NETWORK: AppError = { code: "network", message: "The assistant could not reach Anthropic.", detail: "api.anthropic.com", retriable: true };
const INSTALL: AssistantSuggestion = { kind: "install", candidateIds: ["cand-1", "cand-2"], reason: "Both are newer." };
const CHECK: AssistantSuggestion = { kind: "check", candidateIds: ["cand-3"], reason: "Check the package first." };

function run(...actions: ConversationAction[]): Conversation {
  return actions.reduce(conversationReducer, EMPTY_CONVERSATION);
}

function sent(id = 1): ConversationAction {
  return { type: "send", id, text: `Message ${id}`, about: null };
}

function events(id: number, ...list: AssistantEvent[]): ConversationAction[] {
  return list.map((event) => ({ type: "event", id, event }));
}

function reply(state: Conversation, id = 1): Reply {
  const turn = state.turns.find((t) => t.kind === "assistant" && t.id === id);
  if (turn?.kind !== "assistant") throw new Error(`no reply ${id}`);
  return turn.reply;
}

describe("conversationReducer", () => {
  it("adds the message and an empty reply, and is busy until the command returns", () => {
    const about = { id: "PCI\\VEN_8086&DEV_15F3\\0", name: "Intel Ethernet I225-V" };
    const state = run({ type: "send", id: 1, text: "Why no driver?", about });
    expect(state.turns).toEqual([
      { kind: "user", id: 1, text: "Why no driver?", about },
      { kind: "assistant", id: 1, reply: expect.objectContaining({ phase: "streaming", parts: [] }) },
    ]);
    expect(isBusy(state)).toBe(true);

    const finished = conversationReducer(state, events(1, { kind: "finished", data: { stop: "done", usage: USAGE } })[0]!);
    expect(reply(finished).phase).toBe("finished");
    // The finished event ends the reply; the command's return ends the busy state.
    expect(isBusy(finished)).toBe(true);
    expect(isBusy(conversationReducer(finished, { type: "ended", id: 1 }))).toBe(false);
  });

  it("appends text pieces into one part, and starts a new one after another step", () => {
    const state = run(
      sent(),
      ...events(
        1,
        { kind: "started" },
        { kind: "text", data: "Your " },
        { kind: "text", data: "adapter " },
        { kind: "text", data: "" },
        { kind: "text", data: "is fine." },
        { kind: "progress", data: "Reading the log" },
        { kind: "text", data: "Also, " },
        { kind: "text", data: "the log is clean." },
      ),
    );
    expect(reply(state).parts).toEqual([
      { kind: "text", text: "Your adapter is fine." },
      { kind: "progress", text: "Reading the log" },
      { kind: "text", text: "Also, the log is clean." },
    ]);
  });

  it("folds every event kind in order", () => {
    const state = run(
      sent(),
      ...events(
        1,
        { kind: "started" },
        { kind: "progress", data: "Looking at the device" },
        { kind: "toolUsed", data: { tool: "list_devices", detail: "Cihaz listesi okundu" } },
        { kind: "webSearch", data: { query: "I225-V driver" } },
        { kind: "sources", data: [{ title: "Intel", url: "https://www.intel.com/a" }] },
        { kind: "sources", data: [{ title: "Intel again", url: "https://www.intel.com/a" }, { title: "Notes", url: "https://www.intel.com/b" }] },
        { kind: "modelSwitched", data: { from: "claude-opus", to: "claude-sonnet" } },
        { kind: "text", data: "Done." },
        { kind: "suggestion", data: INSTALL },
        { kind: "suggestion", data: CHECK },
        { kind: "finished", data: { stop: "done", usage: USAGE } },
      ),
    );
    const r = reply(state);
    expect(r.parts).toEqual([
      { kind: "progress", text: "Looking at the device" },
      { kind: "tool", tool: "list_devices", detail: "Cihaz listesi okundu" },
      { kind: "webSearch", query: "I225-V driver" },
      { kind: "modelSwitched", from: "claude-opus", to: "claude-sonnet" },
      { kind: "text", text: "Done." },
    ]);
    // Sources are listed once each, by URL.
    expect(r.sources).toEqual([
      { title: "Intel", url: "https://www.intel.com/a" },
      { title: "Notes", url: "https://www.intel.com/b" },
    ]);
    expect(r.suggestions).toEqual([INSTALL, CHECK]);
    expect(r).toMatchObject({ phase: "finished", stop: "done", usage: USAGE, error: null });
  });

  it("ignores events after the end, and events of a reply it does not hold", () => {
    const ended = run(sent(), ...events(1, { kind: "text", data: "Hi" }, { kind: "finished", data: { stop: "refused", usage: USAGE } }));
    const after = run(sent(), ...events(1, { kind: "text", data: "Hi" }, { kind: "finished", data: { stop: "refused", usage: USAGE } }, { kind: "text", data: " more" }));
    expect(reply(after)).toEqual(reply(ended));
    expect(conversationReducer(ended, events(7, { kind: "text", data: "stale" })[0]!)).toBe(ended);
  });

  it("fails on the failed event, keeps that error over the rejection, and stops being busy", () => {
    const other: AppError = { ...NETWORK, message: "Rejected." };
    const state = run(
      sent(),
      ...events(1, { kind: "progress", data: "Reading" }, { kind: "failed", data: NETWORK }),
      { type: "failed", id: 1, error: other },
    );
    expect(reply(state)).toMatchObject({ phase: "failed", error: NETWORK, stop: null });
    expect(reply(state).parts).toEqual([{ kind: "progress", text: "Reading" }]);
    expect(isBusy(state)).toBe(false);
  });

  it("fails on a rejection without a failed event", () => {
    const state = run(sent(), ...events(1, { kind: "started" }), { type: "failed", id: 1, error: NETWORK });
    expect(reply(state)).toMatchObject({ phase: "failed", error: NETWORK });
    expect(isBusy(state)).toBe(false);
  });

  it("ends a reply whose command returned without a finished event", () => {
    const state = run(sent(), ...events(1, { kind: "text", data: "Partial" }), { type: "ended", id: 1 });
    expect(reply(state)).toMatchObject({ phase: "finished", stop: null, usage: null });
    expect(isBusy(state)).toBe(false);
  });

  it("marks Stop, then ends as cancelled", () => {
    const stopping = run(sent(), { type: "stopping", id: 1 });
    expect(reply(stopping).stopping).toBe(true);
    const done = run(sent(), { type: "stopping", id: 1 }, ...events(1, { kind: "finished", data: { stop: "cancelled", usage: USAGE } }), { type: "ended", id: 1 });
    expect(reply(done)).toMatchObject({ phase: "finished", stop: "cancelled", stopping: false });
    expect(isBusy(done)).toBe(false);
  });

  it("keeps earlier turns as new messages go out, and clears everything on reset", () => {
    const state = run(sent(1), ...events(1, { kind: "text", data: "One" }), { type: "ended", id: 1 }, sent(2), ...events(2, { kind: "text", data: "Two" }));
    expect(state.turns.map((t) => t.kind)).toEqual(["user", "assistant", "user", "assistant"]);
    expect(reply(state, 1).parts).toEqual([{ kind: "text", text: "One" }]);
    expect(reply(state, 2).parts).toEqual([{ kind: "text", text: "Two" }]);
    expect(conversationReducer(state, { type: "reset" })).toEqual(EMPTY_CONVERSATION);
  });
});

describe("what the panel says", () => {
  it("names every stop reason except done", () => {
    expect(stopText("done")).toBeNull();
    expect(stopText(null)).toBeNull();
    expect(stopText("refused")).toBe("Claude bunu yanıtlamayı reddetti. Farklı sözcüklerle deneyin.");
    expect(stopText("cancelled")).toBe("Bu yanıtı siz durdurdunuz.");
    const others = (["tooLong", "toolLimit", "cancelled"] as const).map(stopText);
    for (const text of others) expect(text).toMatch(/\.$/);
    expect(new Set(others).size).toBe(3);
  });

  it("uses the tool's description, or its name", () => {
    expect(toolText("list_devices", "Cihaz listesi okundu")).toBe("Cihaz listesi okundu");
    expect(toolText("list_devices", " ")).toBe("list devices kullanıldı");
    expect(toolText("", "")).toBe("Bir araç kullanıldı");
  });

  it("counts tokens with cached input as input, grouped the Turkish way", () => {
    expect(groupDigits(1234567)).toBe("1.234.567");
    expect(groupDigits(999)).toBe("999");
    expect(usageText(USAGE)).toBe("11.000 girdi tokeni (9.800 önbellekten) ve 340 çıktı tokeni, 3 istekte.");
    expect(usageText({ ...USAGE, cacheReadTokens: 0, requests: 1 })).toBe("1.200 girdi tokeni ve 340 çıktı tokeni.");
  });

  it("shows the counter only near the limit, and takes only messages within it", () => {
    expect(remainingText(COUNTER_FROM - 1)).toBeNull();
    expect(remainingText(COUNTER_FROM)).toBe("1.000 karakter kaldı");
    expect(remainingText(MAX_MESSAGE - 1)).toBe("1 karakter kaldı");
    expect(remainingText(MAX_MESSAGE)).toBe("Hiç karakter kalmadı");
    expect(canSend("  \n ")).toBe(false);
    expect(canSend("Hi")).toBe(true);
    expect(canSend("x".repeat(MAX_MESSAGE))).toBe(true);
    expect(canSend("x".repeat(MAX_MESSAGE + 1))).toBe(false);
  });

  it("checks a pasted key's shape before it is sent", () => {
    expect(keyProblem("")).toBe("Önce API anahtarınızı yapıştırın.");
    expect(keyProblem("sk-ant-api03-abc def-0123456789")).toMatch(/boşluk/);
    expect(keyProblem("sk-proj-0123456789abcdefghijklmnop")).toMatch(/sk-ant-/);
    expect(keyProblem("sk-ant-123")).toMatch(/kısa/);
    expect(keyProblem("  sk-ant-api03-0123456789abcdefghijklmnop \n")).toBeNull();
  });

  it("says what is missing before the assistant can answer", () => {
    expect(setupNeeded(true, true)).toBeNull();
    expect(setupNeeded(false, true)).toBe("Ayarlar'da asistanı açın.");
    expect(setupNeeded(true, false)).toBe("Ayarlar'da Anthropic API anahtarınızı ekleyin.");
    expect(setupNeeded(false, false)).toBe("Ayarlar'da asistanı açın ve Anthropic API anahtarınızı ekleyin.");
  });
});

describe("suggestions open the existing plan and confirmation", () => {
  it("an install suggestion is the request of Install selected: its candidates, the default dry-run choice", () => {
    const spec = suggestionPlan(INSTALL);
    expect(spec).toEqual({ kind: "install", candidates: ["cand-1", "cand-2"], check: false });
    if (spec === null) throw new Error("no plan");
    // ConfirmPlan starts its switch here and plans with plan_install({ candidates, dryRun }).
    expect(dryRunChoice(spec, false)).toEqual({ initial: false, locked: false, shown: true });
    expect(dryRunChoice(spec, true)).toEqual({ initial: true, locked: false, shown: true });
    expect(SUGGESTION_LABELS[INSTALL.kind]).toBe("Kurulum planını incele");
  });

  it("a check suggestion is the request of a Check button: a locked dry run", () => {
    const spec = suggestionPlan(CHECK);
    expect(spec).toEqual({ kind: "install", candidates: ["cand-3"], check: true });
    if (spec === null) throw new Error("no plan");
    expect(dryRunChoice(spec, false)).toEqual({ initial: true, locked: true, shown: true });
    expect(SUGGESTION_LABELS[CHECK.kind]).toBe("Bu bilgisayarda denetle");
  });

  it("a suggestion without candidates opens nothing, and the plan does not share its list", () => {
    expect(suggestionPlan({ ...INSTALL, candidateIds: [] })).toBeNull();
    const spec = suggestionPlan(INSTALL);
    if (spec?.kind !== "install") throw new Error("no plan");
    spec.candidates.push("cand-9");
    expect(INSTALL.candidateIds).toEqual(["cand-1", "cand-2"]);
  });
});
