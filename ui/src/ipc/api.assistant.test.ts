// The assistant's command wrappers (D45): command names, argument keys (Tauri turns the Rust
// snake_case parameters into camelCase), the Channel that carries the events, and that the
// key only ever goes in, as the argument of `set_assistant_key`.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantStatus } from "../bindings/AssistantStatus";

const tauri = vi.hoisted(() => {
  class Channel<T> {
    onmessage: (message: T) => void = () => undefined;
  }
  return { invoke: vi.fn(), Channel };
});

vi.mock("@tauri-apps/api/core", () => tauri);

const { api } = await import("./api");

const STATUS: AssistantStatus = {
  keyConfigured: true,
  enabled: true,
  webResearch: false,
  model: "claude-opus",
  busy: false,
  turns: 0,
};

beforeEach(() => {
  tauri.invoke.mockReset();
  tauri.invoke.mockResolvedValue(STATUS);
});

function lastCall(): [string, Record<string, unknown> | undefined] {
  const call = tauri.invoke.mock.calls.at(-1);
  if (call === undefined) throw new Error("invoke was not called");
  return call as [string, Record<string, unknown> | undefined];
}

describe("assistant commands", () => {
  it("reads the status", async () => {
    await expect(api.getAssistantStatus()).resolves.toEqual(STATUS);
    expect(lastCall()).toEqual(["get_assistant_status"]);
  });

  it("sends the key once, as the argument, and gets back only the status", async () => {
    const key = "sk-ant-api03-test-0000000000000000";
    const status = await api.setAssistantKey(key);
    expect(lastCall()).toEqual(["set_assistant_key", { key }]);
    expect(JSON.stringify(status)).not.toContain(key);
  });

  it("removes the key, cancels and resets without arguments", async () => {
    await api.clearAssistantKey();
    expect(lastCall()).toEqual(["clear_assistant_key"]);
    tauri.invoke.mockResolvedValueOnce(null);
    await api.assistantCancel();
    expect(lastCall()).toEqual(["assistant_cancel"]);
    await expect(api.assistantReset()).resolves.toEqual(STATUS);
    expect(lastCall()).toEqual(["assistant_reset"]);
  });

  it("sends a message with a Channel that delivers each event to the callback", async () => {
    tauri.invoke.mockResolvedValueOnce(null);
    const received: AssistantEvent[] = [];
    await api.assistantSend({ message: "Why no driver?", deviceId: "PCI\\VEN_8086&DEV_15F3\\0" }, (e) => received.push(e));

    const [command, args] = lastCall();
    expect(command).toBe("assistant_send");
    expect(Object.keys(args ?? {}).sort()).toEqual(["onEvent", "request"]);
    expect(args?.request).toEqual({ message: "Why no driver?", deviceId: "PCI\\VEN_8086&DEV_15F3\\0" });

    const channel = args?.onEvent as InstanceType<typeof tauri.Channel<AssistantEvent>>;
    expect(channel).toBeInstanceOf(tauri.Channel);
    channel.onmessage({ kind: "started" });
    channel.onmessage({ kind: "text", data: "Hello" });
    expect(received).toEqual([{ kind: "started" }, { kind: "text", data: "Hello" }]);
  });

  it("rejects with the backend's AppError", async () => {
    const error = { code: "invalidInput", message: "Turn the assistant on first.", detail: null, retriable: false };
    tauri.invoke.mockRejectedValueOnce(error);
    await expect(api.assistantSend({ message: "Hi", deviceId: null }, () => undefined)).rejects.toEqual(error);
  });
});

describe("the plan a suggestion opens", () => {
  it("is plan_install with the candidate IDs and the dry-run flag, like Install selected", async () => {
    await api.planInstall({ candidates: ["cand-1", "cand-2"], dryRun: true });
    expect(lastCall()).toEqual(["plan_install", { request: { candidates: ["cand-1", "cand-2"], dryRun: true } }]);
  });
});
