// The assistant conversation as the UI shows it (D45), folded from the streamed
// `AssistantEvent`s, and the words for what each event means. The backend keeps the one
// conversation Claude sees; this mirrors it for display, in memory only. Pure: the App holds
// it in a reducer, so it survives closing and reopening the panel.
import type { AppError } from "../bindings/AppError";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantStop } from "../bindings/AssistantStop";
import type { AssistantSuggestion } from "../bindings/AssistantSuggestion";
import type { AssistantUsage } from "../bindings/AssistantUsage";
import type { DeviceId } from "../bindings/DeviceId";
import type { WebSource } from "../bindings/WebSource";
import { formatCount, tr } from "../i18n";
import type { PlanSpec } from "./plan";

const T = tr.assistant;

/** The longest message the backend accepts. */
export const MAX_MESSAGE = 8000;
/** From here on the box shows how many characters are left. */
export const COUNTER_FROM = 7000;

/** The device a message is about: shown as "Konu: <name>", sent as its ID. */
export interface AssistantContext {
  id: DeviceId;
  name: string;
}

/** One step of a reply, in the order it arrived. */
export type ReplyPart =
  | { kind: "text"; text: string }
  | { kind: "progress"; text: string }
  | { kind: "tool"; tool: string; detail: string }
  | { kind: "webSearch"; query: string }
  | { kind: "modelSwitched"; from: string; to: string };

export type ReplyPhase = "streaming" | "finished" | "failed";

export interface Reply {
  phase: ReplyPhase;
  parts: ReplyPart[];
  /** Pages read or cited, once each. */
  sources: WebSource[];
  suggestions: AssistantSuggestion[];
  /** From `finished`; `null` while streaming, after a failure, or if the reply ended without one. */
  stop: AssistantStop | null;
  usage: AssistantUsage | null;
  error: AppError | null;
  /** Stop was pressed and `assistant_cancel` sent. */
  stopping: boolean;
}

export type Turn =
  | { kind: "user"; id: number; text: string; about: AssistantContext | null }
  | { kind: "assistant"; id: number; reply: Reply };

export interface Conversation {
  turns: Turn[];
  /**
   * The send whose command has not returned yet, by its ID; `null` when none is. It outlives
   * the `finished` event until `assistant_send` returns, so a new message never meets a busy
   * backend.
   */
  active: number | null;
}

export const EMPTY_CONVERSATION: Conversation = { turns: [], active: null };

export type ConversationAction =
  /** A message goes out: its turn, and an empty reply that the events fill. */
  | { type: "send"; id: number; text: string; about: AssistantContext | null }
  | { type: "event"; id: number; event: AssistantEvent }
  /** `assistant_send` resolved. */
  | { type: "ended"; id: number }
  /** `assistant_send` rejected. */
  | { type: "failed"; id: number; error: AppError }
  | { type: "stopping"; id: number }
  /** A new conversation; the backend forgot the old one. */
  | { type: "reset" };

function emptyReply(): Reply {
  return { phase: "streaming", parts: [], sources: [], suggestions: [], stop: null, usage: null, error: null, stopping: false };
}

function withText(parts: readonly ReplyPart[], text: string): ReplyPart[] {
  const last = parts[parts.length - 1];
  if (last?.kind === "text") return [...parts.slice(0, -1), { kind: "text", text: last.text + text }];
  return [...parts, { kind: "text", text }];
}

function withSources(current: readonly WebSource[], added: readonly WebSource[]): WebSource[] {
  const out = [...current];
  for (const source of added) if (!out.some((s) => s.url === source.url)) out.push(source);
  return out;
}

/** The reply after one event. Events after its end change nothing. */
export function applyEvent(reply: Reply, event: AssistantEvent): Reply {
  if (reply.phase !== "streaming") return reply;
  switch (event.kind) {
    case "started":
      return reply;
    case "text":
      return event.data === "" ? reply : { ...reply, parts: withText(reply.parts, event.data) };
    case "progress":
      return { ...reply, parts: [...reply.parts, { kind: "progress", text: event.data }] };
    case "toolUsed":
      return { ...reply, parts: [...reply.parts, { kind: "tool", tool: event.data.tool, detail: event.data.detail }] };
    case "webSearch":
      return { ...reply, parts: [...reply.parts, { kind: "webSearch", query: event.data.query }] };
    case "sources":
      return { ...reply, sources: withSources(reply.sources, event.data) };
    case "suggestion":
      return { ...reply, suggestions: [...reply.suggestions, event.data] };
    case "modelSwitched":
      return { ...reply, parts: [...reply.parts, { kind: "modelSwitched", from: event.data.from, to: event.data.to }] };
    case "finished":
      return { ...reply, phase: "finished", stop: event.data.stop, usage: event.data.usage, stopping: false };
    case "failed":
      return { ...reply, phase: "failed", error: event.data, stopping: false };
  }
}

function updateReply(state: Conversation, id: number, update: (reply: Reply) => Reply): Conversation {
  let changed = false;
  const turns = state.turns.map((turn) => {
    if (turn.kind !== "assistant" || turn.id !== id) return turn;
    const reply = update(turn.reply);
    if (reply === turn.reply) return turn;
    changed = true;
    return { ...turn, reply };
  });
  return changed ? { ...state, turns } : state;
}

/** The command for `id` returned: no reply is being written any more. */
function settle(state: Conversation, id: number): Conversation {
  return state.active === id ? { ...state, active: null } : state;
}

export function conversationReducer(state: Conversation, action: ConversationAction): Conversation {
  switch (action.type) {
    case "send":
      return {
        turns: [
          ...state.turns,
          { kind: "user", id: action.id, text: action.text, about: action.about },
          { kind: "assistant", id: action.id, reply: emptyReply() },
        ],
        active: action.id,
      };
    case "event":
      return updateReply(state, action.id, (reply) => applyEvent(reply, action.event));
    case "ended":
      // The command returned without a `finished` event: the reply ends as it stands.
      return settle(
        updateReply(state, action.id, (reply) =>
          reply.phase === "streaming" ? { ...reply, phase: "finished", stopping: false } : reply,
        ),
        action.id,
      );
    case "failed":
      // The `failed` event and the rejection usually say the same; the first one stays.
      return settle(
        updateReply(state, action.id, (reply) =>
          reply.phase === "streaming" ? { ...reply, phase: "failed", error: action.error, stopping: false } : reply,
        ),
        action.id,
      );
    case "stopping":
      return updateReply(state, action.id, (reply) =>
        reply.phase === "streaming" && !reply.stopping ? { ...reply, stopping: true } : reply,
      );
    case "reset":
      return EMPTY_CONVERSATION;
  }
}

/** A reply is being written. */
export function isBusy(state: Conversation): boolean {
  return state.active !== null;
}

// What the panel says --------------------------------------------------------------------

/** The line under a reply that ended for a reason other than `done`. */
export function stopText(stop: AssistantStop | null): string | null {
  switch (stop) {
    case "refused":
      return T.stopRefused;
    case "tooLong":
      return T.stopTooLong;
    case "toolLimit":
      return T.stopToolLimit;
    case "cancelled":
      return T.stopCancelled;
    case "done":
    case null:
      return null;
  }
}

/** "Cihaz listesi okundu": the backend's description, or the tool's name when it sent none. */
export function toolText(tool: string, detail: string): string {
  const text = detail.trim();
  if (text !== "") return text;
  const name = tool.replace(/[_-]+/g, " ").trim();
  return name === "" ? T.toolUnnamed : T.toolUsed(name);
}

export function webSearchText(query: string): string {
  return T.searched(query);
}

export function modelSwitchText(from: string, to: string): string {
  return T.modelSwitched(from, to);
}

/** "12.400": Turkish digit grouping. */
export function groupDigits(n: number): string {
  return formatCount(n);
}

/** What the reply used, for the small line under it. Cached input counts as input. */
export function usageText(usage: AssistantUsage): string {
  const input = usage.inputTokens + usage.cacheReadTokens + usage.cacheWriteTokens;
  return T.usage(input, usage.cacheReadTokens, usage.outputTokens, usage.requests);
}

/** Shown near the limit: "250 karakter kaldı". */
export function remainingText(length: number): string | null {
  if (length < COUNTER_FROM) return null;
  const left = MAX_MESSAGE - length;
  if (left <= 0) return T.noCharactersLeft;
  return T.charactersLeft(left);
}

/** A message the backend will take: some text, within the limit. */
export function canSend(text: string): boolean {
  return text.trim() !== "" && text.length <= MAX_MESSAGE;
}

// Suggestions ----------------------------------------------------------------------------

export const SUGGESTION_LABELS = {
  install: T.reviewInstall,
  check: T.checkHere,
} as const;

/**
 * The confirmation a suggestion opens: the same request as "Install selected" (install) or a
 * candidate's Check button (check, a locked dry run). `ConfirmPlan` asks for the plan with
 * `plan_install`, which checks every candidate again, and nothing runs until the user
 * confirms there. `null` when it names no candidate.
 */
export function suggestionPlan(suggestion: AssistantSuggestion): PlanSpec | null {
  if (suggestion.candidateIds.length === 0) return null;
  return { kind: "install", candidates: [...suggestion.candidateIds], check: suggestion.kind === "check" };
}

// The Settings section -------------------------------------------------------------------

/**
 * What is wrong with a pasted key before it is sent, or `null`. The backend checks it again.
 * Anthropic keys start with `sk-ant-`; whitespace inside one is a copying mistake.
 */
export function keyProblem(key: string): string | null {
  const trimmed = key.trim();
  if (trimmed === "") return T.keyEmpty;
  if (/\s/.test(trimmed)) return T.keyWhitespace;
  if (!trimmed.startsWith("sk-ant-")) return T.keyPrefix;
  if (trimmed.length < 24) return T.keyShort;
  return null;
}

/** Why the assistant cannot answer yet, or `null` when it can. */
export function setupNeeded(enabled: boolean, keyConfigured: boolean): string | null {
  if (!enabled && !keyConfigured) return T.setupBoth;
  if (!enabled) return T.setupEnable;
  if (!keyConfigured) return T.setupKey;
  return null;
}
