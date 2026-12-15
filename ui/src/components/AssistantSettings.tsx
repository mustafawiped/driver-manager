import { CircleExclamationPoint, KeyRound, LoaderCircle } from "lucide-react";
import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import type { AppError } from "../bindings/AppError";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { Settings } from "../bindings/Settings";
import { tr } from "../i18n";
import { api } from "../ipc/api";
import { keyProblem } from "../lib/assistant";
import { toAppError, type Remote } from "../lib/remote";
import { KeyValue, KeyValueList } from "./KeyValue";
import { Subsection } from "./Section";
import { Switch } from "./Switch";

const T = tr.assistant;

interface AssistantSettingsProps {
  settings: Settings | null;
  status: Remote<AssistantStatus>;
  /** A settings change is being saved. */
  saving: boolean;
  onChange(next: Settings): void;
  /** The key was stored or removed: the backend's new status. */
  onStatus(status: AssistantStatus): void;
  onRetryStatus(): void;
  /** Opened from the assistant panel: scroll here and focus the title. */
  focusOnMount: boolean;
}

/**
 * The assistant's section of Settings (D45): what it is, what it sends to Anthropic, the
 * switch that turns it on (the consent), the API key and web research. The key lives in the
 * password field until Save sends it; it is never held in React state, logged or shown again.
 */
export function AssistantSettings({ settings, status, saving, onChange, onStatus, onRetryStatus, focusOnMount }: AssistantSettingsProps) {
  const titleId = useId();
  const consentId = useId();
  const webNoteId = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const model = status.state === "ready" ? status.value.model : null;
  const assistant = settings?.assistant ?? null;
  const locked = saving || settings === null;

  useEffect(() => {
    if (!focusOnMount) return;
    title.current?.scrollIntoView({ block: "start" });
    title.current?.focus({ preventScroll: true });
  }, [focusOnMount]);

  return (
    <section className="section" aria-labelledby={titleId}>
      <h2 id={titleId} ref={title} tabIndex={-1} className="section-title">
        {T.name}
      </h2>
      <p className="section-lead">
        {T.settingsLeadBefore}
        {model === null ? null : (
          <>
            {" "}
            (<span className="mono">{model}</span>)
          </>
        )}
        {T.settingsLeadAfter}
      </p>

      <Subsection title={T.sentTitle}>
        <ul className="assistant-sends">
          {T.sentItems.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
        <p id={consentId} className="section-lead assistant-terms">
          {T.terms}
        </p>
        {assistant === null ? null : (
          <Switch
            checked={assistant.enabled}
            onChange={(enabled) => {
              if (settings !== null) onChange({ ...settings, assistant: { ...settings.assistant, enabled } });
            }}
            label={T.enable}
            disabled={locked}
            describedBy={consentId}
          />
        )}
      </Subsection>

      <Subsection title={T.keyTitle}>
        {status.state === "loading" ? (
          <p className="empty-note">{T.statusLoading}</p>
        ) : status.state === "error" ? (
          <div className="callout callout-error callout-flush" role="alert">
            <CircleExclamationPoint size={16} />
            <div className="callout-body">
              <p>{T.statusError(status.error.message)}</p>
              {status.error.detail ? <p className="callout-detail mono">{status.error.detail}</p> : null}
              <button type="button" className="button" onClick={onRetryStatus}>
                {T.tryAgain}
              </button>
            </div>
          </div>
        ) : (
          <KeyForm keyConfigured={status.value.keyConfigured} onStatus={onStatus} />
        )}
      </Subsection>

      <Subsection title={T.webTitle}>
        <p id={webNoteId} className="section-lead">
          {T.webLead}
        </p>
        {assistant === null ? null : (
          <Switch
            checked={assistant.webResearch}
            onChange={(webResearch) => {
              if (settings !== null) onChange({ ...settings, assistant: { ...settings.assistant, webResearch } });
            }}
            label={T.webSwitch}
            disabled={locked}
            describedBy={webNoteId}
          />
        )}
      </Subsection>
    </section>
  );
}

type KeyAction = "idle" | "saving" | "removing";

function KeyForm({ keyConfigured, onStatus }: { keyConfigured: boolean; onStatus(status: AssistantStatus): void }) {
  const inputId = useId();
  const helpId = useId();
  const errorId = useId();
  const field = useRef<HTMLInputElement>(null);
  const replaceButton = useRef<HTMLButtonElement>(null);
  const [replacing, setReplacing] = useState(false);
  const [action, setAction] = useState<KeyAction>("idle");
  const [problem, setProblem] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const editing = !keyConfigured || replacing;

  useEffect(() => {
    if (replacing) field.current?.focus();
  }, [replacing]);

  const save = (e: FormEvent) => {
    e.preventDefault();
    const element = field.current;
    if (element === null || action !== "idle") return;
    // Read from the field at the moment of saving; never copied into state.
    const found = keyProblem(element.value);
    setError(null);
    setProblem(found);
    if (found !== null) {
      element.focus();
      return;
    }
    setAction("saving");
    api.setAssistantKey(element.value.trim()).then(
      (next) => {
        if (field.current !== null) field.current.value = "";
        setAction("idle");
        setReplacing(false);
        onStatus(next);
      },
      (rejection: unknown) => {
        setAction("idle");
        setError(toAppError(rejection));
        field.current?.focus();
      },
    );
  };

  const remove = () => {
    if (action !== "idle") return;
    setAction("removing");
    setError(null);
    api.clearAssistantKey().then(
      (next) => {
        setAction("idle");
        onStatus(next);
      },
      (rejection: unknown) => {
        setAction("idle");
        setError(toAppError(rejection));
      },
    );
  };

  const errorText = problem ?? (error === null ? null : error.message);

  if (!editing) {
    return (
      <>
        <KeyValueList>
          <KeyValue label={T.keyLabel}>
            <span className="assistant-key-stored">
              <KeyRound size={14} />
              {T.keyStored}
            </span>
          </KeyValue>
        </KeyValueList>
        <div className="assistant-key-actions">
          <button
            ref={replaceButton}
            type="button"
            className="button"
            aria-disabled={action !== "idle" || undefined}
            onClick={() => {
              if (action !== "idle") return;
              setProblem(null);
              setError(null);
              setReplacing(true);
            }}
          >
            {T.replace}
          </button>
          <button type="button" className="button" aria-disabled={action !== "idle" || undefined} onClick={remove}>
            {action === "removing" ? <LoaderCircle className="spin" /> : null}
            {action === "removing" ? T.removing : T.remove}
          </button>
        </div>
        {error === null ? null : (
          <p className="notice-error" role="alert">
            {T.removeError(error.message)}
          </p>
        )}
      </>
    );
  }

  return (
    <form className="assistant-key-form" onSubmit={save} noValidate>
      <label htmlFor={inputId} className="assistant-key-label">
        {T.keyLabel}
      </label>
      <p id={helpId} className="assistant-key-help">
        {T.keyHelp}
      </p>
      <div className="assistant-key-row">
        <input
          ref={field}
          id={inputId}
          className="assistant-key-input mono"
          type="password"
          name="anthropic-api-key"
          autoComplete="off"
          spellCheck={false}
          placeholder="sk-ant-…"
          aria-describedby={errorText === null ? helpId : `${helpId} ${errorId}`}
          aria-invalid={errorText !== null || undefined}
          readOnly={action === "saving"}
          onInput={() => {
            if (problem !== null) setProblem(null);
          }}
        />
        <button type="submit" className="button button-primary" aria-disabled={action !== "idle" || undefined}>
          {action === "saving" ? <LoaderCircle className="spin" /> : null}
          {action === "saving" ? T.saving : T.save}
        </button>
        {replacing ? (
          <button
            type="button"
            className="button"
            onClick={() => {
              if (field.current !== null) field.current.value = "";
              setReplacing(false);
              setProblem(null);
              setError(null);
              // The Replace button comes back: focus it again.
              window.setTimeout(() => replaceButton.current?.focus());
            }}
          >
            {T.cancel}
          </button>
        ) : null}
      </div>
      {errorText === null ? null : (
        <p id={errorId} className="notice-error" role="alert">
          {errorText}
          {error?.detail ? <span className="callout-detail mono"> {error.detail}</span> : null}
        </p>
      )}
    </form>
  );
}
