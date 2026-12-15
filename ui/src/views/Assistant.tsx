import {
  BotMessageSquare,
  CircleExclamationPoint,
  Globe,
  Info,
  ListChecks,
  LoaderCircle,
  Search,
  SendHorizontal,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  SquarePen,
  Wrench,
  X,
} from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, type FormEvent, type KeyboardEvent } from "react";
import type { AppError } from "../bindings/AppError";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { AssistantSuggestion } from "../bindings/AssistantSuggestion";
import type { WebSource } from "../bindings/WebSource";
import { Markdown } from "../components/Markdown";
import { tr } from "../i18n";
import {
  MAX_MESSAGE,
  SUGGESTION_LABELS,
  canSend,
  isBusy,
  modelSwitchText,
  remainingText,
  setupNeeded,
  stopText,
  toolText,
  usageText,
  webSearchText,
  type AssistantContext,
  type Conversation,
  type Reply,
  type ReplyPart,
} from "../lib/assistant";
import { cx } from "../lib/cx";
import type { Remote } from "../lib/remote";

const T = tr.assistant;

/** What a suggestion's button may do on this PC. */
export interface SuggestionActions {
  /** Why the plan cannot open now (a job or a search runs); `null` when it can. */
  blocked: string | null;
  onReview(suggestion: AssistantSuggestion): void;
}

interface AssistantViewProps {
  status: Remote<AssistantStatus>;
  /** `Settings.assistant.enabled`; the status's value while the settings are not read. */
  enabled: boolean;
  conversation: Conversation;
  /** The message being written: kept by the App, so it survives closing the panel. */
  draft: string;
  onDraftChange(text: string): void;
  /** The device the next message is about. */
  context: AssistantContext | null;
  onRemoveContext(): void;
  onSend(text: string): void;
  onStop(): void;
  onReset(): void;
  resetting: boolean;
  resetError: AppError | null;
  onShowSettings(): void;
  onRetryStatus(): void;
  /** `null` when this PC offers no installs (managed or read-only): suggestions show no button. */
  suggestionActions: SuggestionActions | null;
}

/**
 * The assistant (D45): a conversation with Claude about this PC's devices, drivers, search
 * results, history and logs. It explains and suggests; a suggestion opens the same plan and
 * confirmation as "Install selected" or a Check, and nothing runs from here.
 */
export function AssistantView(props: AssistantViewProps) {
  const { status, enabled, onShowSettings, onRetryStatus } = props;
  const titleId = useId();
  const keyConfigured = status.state === "ready" && status.value.keyConfigured;
  const setup = status.state === "ready" ? setupNeeded(enabled, keyConfigured) : null;
  const model = status.state === "ready" ? status.value.model : null;

  return (
    <article className="assistant" aria-labelledby={titleId}>
      <header className="detail-head assistant-head">
        <span className="detail-icon">
          <BotMessageSquare size={20} />
        </span>
        <div>
          <h1 id={titleId} className="detail-title">
            {T.name}
          </h1>
          <p className="detail-sub">
            {T.subBefore}
            {model === null ? null : <span className="mono assistant-model"> {model}</span>}
            {T.subAfter}
          </p>
        </div>
        {status.state === "ready" && setup === null ? (
          <ResetButton conversation={props.conversation} status={status.value} resetting={props.resetting} onReset={props.onReset} />
        ) : null}
      </header>

      {status.state === "loading" ? (
        <p className="empty-note assistant-pad">{T.statusLoading}</p>
      ) : status.state === "error" ? (
        <div className="assistant-pad">
          <div className="callout callout-error" role="alert">
            <CircleExclamationPoint size={16} />
            <div className="callout-body">
              <p>{T.statusError(status.error.message)}</p>
              {status.error.detail ? <p className="callout-detail mono">{status.error.detail}</p> : null}
              <button type="button" className="button" onClick={onRetryStatus}>
                {T.tryAgain}
              </button>
            </div>
          </div>
        </div>
      ) : setup !== null ? (
        <SetupNeeded reason={setup} onShowSettings={onShowSettings} />
      ) : (
        <Chat {...props} status={status.value} />
      )}
    </article>
  );
}

function ResetButton({
  conversation,
  status,
  resetting,
  onReset,
}: {
  conversation: Conversation;
  status: AssistantStatus;
  resetting: boolean;
  onReset(): void;
}) {
  const busy = isBusy(conversation);
  const empty = conversation.turns.length === 0 && status.turns === 0;
  const blocked = busy ? T.resetBusy : empty ? T.resetEmpty : null;
  return (
    <button
      type="button"
      className="button assistant-reset"
      aria-disabled={blocked !== null || resetting || undefined}
      title={blocked ?? T.resetTitle}
      onClick={() => {
        if (blocked === null && !resetting) onReset();
      }}
    >
      {resetting ? <LoaderCircle className="spin" /> : <SquarePen />}
      {T.reset}
    </button>
  );
}

function SetupNeeded({ reason, onShowSettings }: { reason: string; onShowSettings(): void }) {
  return (
    <div className="assistant-pad assistant-setup">
      <p className="section-lead">{T.setupIntro}</p>
      <p className="section-lead">{T.setupPrivacy}</p>
      <p className="assistant-setup-reason">
        <Info size={16} />
        {reason}
      </p>
      <button type="button" className="button button-primary section-action" onClick={onShowSettings}>
        <SlidersHorizontal />
        {T.setupButton}
      </button>
    </div>
  );
}

type ChatProps = Omit<AssistantViewProps, "status"> & { status: AssistantStatus };

function Chat({
  status,
  conversation,
  draft,
  onDraftChange,
  context,
  onRemoveContext,
  onSend,
  onStop,
  resetError,
  suggestionActions,
}: ChatProps) {
  const log = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  // Follow new content while the user is at the bottom; stay put once they scroll up.
  const stick = useRef(true);
  const hintId = useId();
  const counterId = useId();
  const busy = isBusy(conversation);
  const activeReply = conversation.turns.find(
    (t): t is Extract<typeof t, { kind: "assistant" }> => t.kind === "assistant" && t.id === conversation.active,
  )?.reply;
  const remaining = remainingText(draft.length);
  const sendable = canSend(draft) && !busy;

  useEffect(() => {
    input.current?.focus();
  }, []);

  useLayoutEffect(() => {
    const element = log.current;
    if (element !== null && stick.current) element.scrollTop = element.scrollHeight;
  }, [conversation]);

  const onScroll = () => {
    const element = log.current;
    if (element !== null) stick.current = element.scrollHeight - element.scrollTop - element.clientHeight < 48;
  };

  const send = () => {
    if (!sendable) return;
    stick.current = true;
    onSend(draft);
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    send();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // Enter sends; Shift+Enter is a new line; Enter that confirms an IME composition is not a send.
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      send();
    }
  };

  const forgotten = status.turns > 0 && conversation.turns.length === 0;

  return (
    <>
      <div ref={log} className="assistant-log scroll" tabIndex={0} aria-label={T.conversation} onScroll={onScroll}>
        <div className="assistant-turns">
          {conversation.turns.length === 0 ? (
            <div className="assistant-empty">
              <p>{T.emptyLead}</p>
              <ul className="assistant-examples">
                {T.examples.map((example) => (
                  <li key={example}>{example}</li>
                ))}
              </ul>
              {status.webResearch ? (
                <p className="assistant-empty-note">
                  <Globe size={14} />
                  {T.webOn}
                </p>
              ) : null}
              {forgotten ? (
                <p className="assistant-empty-note">
                  <Info size={14} />
                  {T.forgotten}
                </p>
              ) : null}
            </div>
          ) : (
            conversation.turns.map((turn) =>
              turn.kind === "user" ? (
                <div key={`u${turn.id}`} className="turn turn-user">
                  <p className="turn-who">{T.you}</p>
                  {turn.about === null ? null : <span className="tag turn-about">{T.about(turn.about.name)}</span>}
                  <p className="turn-text">{turn.text}</p>
                </div>
              ) : (
                <ReplyView key={`a${turn.id}`} reply={turn.reply} suggestionActions={suggestionActions} />
              ),
            )
          )}
        </div>
      </div>

      <form className="assistant-compose" onSubmit={onSubmit} aria-label={T.composeLabel}>
        {resetError === null ? null : (
          <p className="assistant-compose-error" role="alert">
            {T.resetError(resetError.message)}
          </p>
        )}
        {context === null ? null : (
          <div className="assistant-context">
            <span className="tag">{T.about(context.name)}</span>
            <button
              type="button"
              className="icon-button assistant-context-remove"
              title={T.removeAboutTitle(context.name)}
              aria-label={T.removeAboutLabel(context.name)}
              onClick={onRemoveContext}
            >
              <X size={14} />
            </button>
          </div>
        )}
        <textarea
          ref={input}
          className="assistant-input"
          value={draft}
          rows={3}
          maxLength={MAX_MESSAGE}
          placeholder={T.placeholder}
          aria-label={T.inputLabel}
          aria-describedby={remaining === null ? hintId : `${hintId} ${counterId}`}
          aria-disabled={busy || undefined}
          readOnly={busy}
          spellCheck
          onChange={(e) => onDraftChange(e.target.value)}
          onKeyDown={onKeyDown}
        />
        <div className="assistant-compose-foot">
          <p id={hintId} className="assistant-hint">
            {T.hint}
          </p>
          {remaining === null ? null : (
            <p id={counterId} className={cx("assistant-counter num", draft.length >= MAX_MESSAGE && "is-full")} aria-live="polite">
              {remaining}
            </p>
          )}
          {busy ? (
            <button
              type="button"
              className="button"
              aria-disabled={activeReply?.stopping || undefined}
              onClick={() => {
                if (!activeReply?.stopping) onStop();
              }}
            >
              {activeReply?.stopping ? <LoaderCircle className="spin" /> : <Square />}
              {activeReply?.stopping ? T.stopping : T.stop}
            </button>
          ) : (
            <button
              type="submit"
              className="button button-primary"
              aria-disabled={!sendable || undefined}
              title={sendable ? undefined : T.sendBlocked}
            >
              <SendHorizontal />
              {T.send}
            </button>
          )}
        </div>
      </form>
    </>
  );
}

/** Consecutive tool and search steps share one row of chips. */
type Segment = { kind: "chips"; parts: ReplyPart[] } | { kind: "part"; part: ReplyPart };

function segments(parts: readonly ReplyPart[]): Segment[] {
  const out: Segment[] = [];
  for (const part of parts) {
    const chip = part.kind === "tool" || part.kind === "webSearch";
    const last = out[out.length - 1];
    if (chip && last?.kind === "chips") last.parts.push(part);
    else if (chip) out.push({ kind: "chips", parts: [part] });
    else out.push({ kind: "part", part });
  }
  return out;
}

function ReplyView({ reply, suggestionActions }: { reply: Reply; suggestionActions: SuggestionActions | null }) {
  const streaming = reply.phase === "streaming";
  const stop = stopText(reply.stop);
  const hasText = reply.parts.some((p) => p.kind === "text");
  return (
    <div className="turn turn-assistant" aria-busy={streaming}>
      <p className="turn-who">{T.claude}</p>
      {segments(reply.parts).map((segment, i) =>
        segment.kind === "chips" ? (
          <ul key={i} className="assistant-chips">
            {segment.parts.map((part, j) => (
              <li key={j} className="assistant-chip" title={part.kind === "tool" ? part.tool : undefined}>
                {part.kind === "webSearch" ? <Search size={14} /> : <Wrench size={14} />}
                <span>
                  {part.kind === "webSearch" ? webSearchText(part.query) : part.kind === "tool" ? toolText(part.tool, part.detail) : null}
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <PartView key={i} part={segment.part} />
        ),
      )}
      {streaming && !hasText ? (
        <p className="assistant-progress">
          <LoaderCircle size={14} className="spin" />
          {reply.stopping ? T.stopping : T.working}
        </p>
      ) : null}
      {reply.sources.length === 0 ? null : <Sources sources={reply.sources} />}
      {reply.suggestions.map((s, i) => (
        <SuggestionCard key={i} suggestion={s} actions={suggestionActions} />
      ))}
      {stop === null ? null : (
        <p className="assistant-stop">
          <Info size={14} />
          {stop}
        </p>
      )}
      {reply.error === null ? null : (
        <div className="callout callout-error assistant-error" role="alert">
          <CircleExclamationPoint size={16} />
          <div className="callout-body">
            <p>{reply.error.message}</p>
            {reply.error.detail ? <p className="callout-detail mono">{reply.error.detail}</p> : null}
          </div>
        </div>
      )}
      {reply.usage === null ? null : <p className="assistant-usage num">{usageText(reply.usage)}</p>}
    </div>
  );
}

function PartView({ part }: { part: ReplyPart }) {
  switch (part.kind) {
    case "text":
      return <Markdown text={part.text} />;
    case "progress":
      return <p className="assistant-progress">{part.text}</p>;
    case "modelSwitched":
      return <p className="assistant-note">{modelSwitchText(part.from, part.to)}</p>;
    case "tool":
    case "webSearch":
      return null;
  }
}

function Sources({ sources }: { sources: readonly WebSource[] }) {
  const titleId = useId();
  return (
    <section className="assistant-sources" aria-labelledby={titleId}>
      <h3 id={titleId} className="assistant-sources-title">
        {T.sources}
      </h3>
      <ul>
        {sources.map((source) => (
          <li key={source.url}>
            <span className="assistant-source-title">{source.title.trim() === "" ? source.url : source.title}</span>
            {source.title.trim() === "" ? null : <span className="md-url mono">{source.url}</span>}
          </li>
        ))}
      </ul>
    </section>
  );
}

function SuggestionCard({ suggestion, actions }: { suggestion: AssistantSuggestion; actions: SuggestionActions | null }) {
  const check = suggestion.kind === "check";
  const Icon = check ? ListChecks : ShieldCheck;
  const count = suggestion.candidateIds.length;
  return (
    <div className="assistant-suggestion">
      <p className="assistant-suggestion-reason">{suggestion.reason}</p>
      <p className="assistant-suggestion-note">
        {check ? T.suggestionCheckNote(count) : T.suggestionInstallNote(count)}
      </p>
      {actions === null ? (
        <p className="assistant-suggestion-note">{T.suggestionNoInstalls}</p>
      ) : count === 0 ? null : (
        <button
          type="button"
          className="button"
          aria-disabled={actions.blocked !== null || undefined}
          title={actions.blocked ?? undefined}
          onClick={() => {
            if (actions.blocked === null) actions.onReview(suggestion);
          }}
        >
          <Icon />
          {SUGGESTION_LABELS[suggestion.kind]}
        </button>
      )}
    </div>
  );
}
