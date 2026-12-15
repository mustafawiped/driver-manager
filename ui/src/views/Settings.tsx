import { CircleExclamationPoint, SlidersHorizontal } from "lucide-react";
import { useId } from "react";
import type { AllowedHost } from "../bindings/AllowedHost";
import type { AppError } from "../bindings/AppError";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { Settings } from "../bindings/Settings";
import type { SourceInfo } from "../bindings/SourceInfo";
import type { SystemInfo } from "../bindings/SystemInfo";
import { AssistantSettings } from "../components/AssistantSettings";
import { KeyValue, KeyValueList } from "../components/KeyValue";
import { OpenLogsFolder } from "../components/OpenLogsFolder";
import { RestoreStatusList } from "../components/RestoreStatusList";
import { Section, Subsection } from "../components/Section";
import { Switch } from "../components/Switch";
import { tr } from "../i18n";
import { api } from "../ipc/api";
import { useRemote } from "../ipc/useRemote";
import type { AppUpdate } from "../lib/appUpdate";
import { restoreStatusText } from "../lib/history";
import { LANGUAGE_CHOICES, languageChoice, languageLabel, withLanguageChoice } from "../lib/language";
import type { Remote } from "../lib/remote";
import { TRUST_LABELS } from "../lib/search";
import {
  CATALOG_CONCURRENCY,
  PURPOSE_LABELS,
  SOURCE_KIND_TITLES,
  groupSources,
  isSourceEnabled,
  sourceName,
  withSource,
} from "../lib/sources";

interface SettingsViewProps {
  sources: Remote<SourceInfo[]>;
  settings: Remote<Settings>;
  allowlist: Remote<AllowedHost[]>;
  system: SystemInfo | null;
  /** A search runs: settings wait until it ends, so it never changes under it. */
  searching: boolean;
  /** A change is being saved. */
  saving: boolean;
  /** Why the language cannot change now (it reloads the app), or null. */
  languageBlocked: string | null;
  /** The last save failed; the shown settings are the ones still in force. */
  saveError: AppError | null;
  onChange(next: Settings): void;
  onShowNotice(): void;
  assistantStatus: Remote<AssistantStatus>;
  onAssistantStatus(status: AssistantStatus): void;
  onRetryAssistantStatus(): void;
  /** Opened from the assistant panel: show its section first. */
  focusAssistant: boolean;
  /** The app's own update. */
  appUpdate: AppUpdate;
  /** Why an update cannot install now; `null` when it can. */
  updateBlocked: string | null;
  onCheckUpdate(): void;
  onInstallUpdate(): void;
}

/**
 * Settings (ARCHITECTURE.md 19): sources on or off with what each receives, the Catalog's pace,
 * the default dry run and the restore-point state, the privacy notice, the assistant (D45),
 * the attestation policy (read-only), the allow-list (read-only) and the logs folder.
 */
export function SettingsView({
  sources,
  settings,
  allowlist,
  system,
  searching,
  saving,
  languageBlocked,
  saveError,
  onChange,
  onShowNotice,
  assistantStatus,
  onAssistantStatus,
  onRetryAssistantStatus,
  focusAssistant,
  appUpdate,
  updateBlocked,
  onCheckUpdate,
  onInstallUpdate,
}: SettingsViewProps) {
  const titleId = useId();
  const dryRunNoteId = useId();
  const autoUpdateNoteId = useId();
  const [restore] = useRemote(() => api.getRestoreStatus(), "restore");
  const current = settings.state === "ready" ? settings.value : null;
  const listed = sources.state === "ready" ? sources.value : [];
  const locked = searching || saving || current === null;
  const lockedNote = searching ? tr.settings.locked : null;

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId}>
        <header className="detail-head">
          <span className="detail-icon">
            <SlidersHorizontal size={20} />
          </span>
          <div>
            <h1 id={titleId} className="detail-title">
              {tr.settings.title}
            </h1>
            <p className="detail-sub">
              {tr.settings.sub}
            </p>
          </div>
        </header>

        {saveError === null ? null : (
          <div className="callout callout-error" role="alert">
            <CircleExclamationPoint size={16} />
            <div className="callout-body">
              <p>{tr.settings.saveFailed(saveError.message)}</p>
              {saveError.detail ? <p className="callout-detail mono">{saveError.detail}</p> : null}
            </div>
          </div>
        )}

        <Section title={tr.settings.language}>
          <p className="section-lead">
            {tr.settings.languageLead}{languageBlocked === null ? null : ` ${languageBlocked}`}
          </p>
          {current === null ? null : (
            <fieldset className="choice-group">
              <legend className="sr-only">{tr.settings.languageLegend}</legend>
              {LANGUAGE_CHOICES.map((choice) => (
                <label key={choice} className="choice">
                  <input
                    type="radio"
                    name="language"
                    value={choice}
                    checked={languageChoice(current) === choice}
                    aria-disabled={saving || languageBlocked !== null || undefined}
                    onChange={() => {
                      if (!saving && languageBlocked === null) onChange(withLanguageChoice(current, choice));
                    }}
                  />
                  <span className="choice-text">
                    {choice === "windows" ? (
                      <>
                        <span className="choice-label">{tr.settings.languageWindows}</span>
                        <span className="choice-note">{tr.settings.languageWindowsNote}</span>
                      </>
                    ) : (
                      <span className="choice-label" lang={choice}>
                        {languageLabel(choice)}
                      </span>
                    )}
                  </span>
                </label>
              ))}
            </fieldset>
          )}
        </Section>

        <Section title={tr.settings.sources}>
          {sources.state === "error" ? (
            <p className="empty-note">{sources.error.message}</p>
          ) : sources.state === "loading" || settings.state === "loading" ? (
            <p className="empty-note">{tr.settings.readingSources}</p>
          ) : settings.state === "error" ? (
            <p className="empty-note">{settings.error.message}</p>
          ) : (
            <>
              <p className="section-lead">
                {tr.settings.sourcesLead}{lockedNote === null ? null : ` ${lockedNote}`}
              </p>
              {groupSources(listed).map((group) => (
                <Subsection key={group.kind} title={SOURCE_KIND_TITLES[group.kind]}>
                  <ul className="source-list">
                    {group.sources.map((source) => (
                      <SourceRow
                        key={source.id}
                        source={source}
                        enabled={isSourceEnabled(source.id, current, listed)}
                        disabled={locked}
                        onChange={(enabled) => {
                          if (current !== null) onChange(withSource(current, source.id, enabled));
                        }}
                      />
                    ))}
                  </ul>
                </Subsection>
              ))}
            </>
          )}
        </Section>

        <Section title={tr.settings.catalog}>
          <p className="section-lead">
            {tr.settings.catalogLead}
          </p>
          {current === null ? null : (
            <fieldset className="choice-group">
              <legend className="sr-only">{tr.settings.catalogLegend}</legend>
              {CATALOG_CONCURRENCY.map((n) => (
                <label key={n} className="choice">
                  <input
                    type="radio"
                    name="catalog-concurrency"
                    value={n}
                    checked={current.catalogConcurrency === n}
                    aria-disabled={locked || undefined}
                    onChange={() => {
                      if (!locked) onChange({ ...current, catalogConcurrency: n });
                    }}
                  />
                  <span className="choice-text">
                    <span className="choice-label">{n === 1 ? tr.settings.one : tr.settings.two}</span>
                    <span className="choice-note">
                      {n === 1
                        ? tr.settings.oneNote
                        : tr.settings.twoNote}
                    </span>
                  </span>
                </label>
              ))}
            </fieldset>
          )}
        </Section>

        <Section title={tr.settings.installing}>
          <p className="section-lead" id={dryRunNoteId}>
            {tr.settings.dryRunLead}
          </p>
          {current === null ? null : (
            <Switch
              checked={current.defaultDryRun}
              onChange={(on) => onChange({ ...current, defaultDryRun: on })}
              label={tr.settings.dryRunSwitch}
              disabled={saving}
              describedBy={dryRunNoteId}
            />
          )}
          <div className="settings-restore">
            {restore.state === "loading" ? (
              <p className="empty-note">{tr.settings.readingRestore}</p>
            ) : restore.state === "error" ? (
              <p className="empty-note">{tr.settings.restoreFailed(restore.error.message)}</p>
            ) : (
              <RestoreStatusList value={restoreStatusText(restore.value)} />
            )}
          </div>
        </Section>

        <Section title={tr.settings.privacy}>
          <KeyValueList>
            <KeyValue label={tr.settings.status}>
              {current === null ? (
                <span className="kv-none">{tr.settings.notRead}</span>
              ) : current.privacyNoticeAccepted ? (
                tr.settings.accepted
              ) : (
                <>
                  {tr.settings.notAccepted}
                  <span className="kv-aside">{tr.settings.shownBefore}</span>
                </>
              )}
            </KeyValue>
          </KeyValueList>
          <button type="button" className="button section-action" onClick={onShowNotice}>
            {tr.settings.showNotice}
          </button>
        </Section>

        <AssistantSettings
          settings={current}
          status={assistantStatus}
          saving={saving}
          onChange={onChange}
          onStatus={onAssistantStatus}
          onRetryStatus={onRetryAssistantStatus}
          focusOnMount={focusAssistant}
        />

        {system === null ? null : (
          <Section title={tr.settings.signaturePolicy}>
            <KeyValueList>
              <KeyValue label={tr.overview.attestationSigned}>
                {system.policy.allowAttestationSigned ? tr.overview.allowed : tr.overview.notAllowed}
                <span className="kv-aside">{tr.settings.attestationAdmin}</span>
              </KeyValue>
            </KeyValueList>
          </Section>
        )}

        <Section title={tr.settings.allowlist}>
          <p className="section-lead">
            {tr.settings.allowlistLead}
          </p>
          {allowlist.state === "loading" ? (
            <p className="empty-note">{tr.settings.readingAllowlist}</p>
          ) : allowlist.state === "error" ? (
            <p className="empty-note">{allowlist.error.message}</p>
          ) : (
            <ul className="host-list">
              {allowlist.value.map((host) => (
                <li key={`${host.host}/${host.purpose}`}>
                  <span className="host-name mono">{host.host}</span>
                  <span className="host-use">
                    {PURPOSE_LABELS[host.purpose]}
                    {host.purpose === "assistant"
                      ? null
                      : host.source === null
                        ? tr.settings.companion
                        : tr.settings.forSource(sourceName(host.source, listed))}
                    {current !== null && host.source !== null && !isSourceEnabled(host.source, current, listed)
                      ? tr.settings.sourceOff
                      : null}
                    {current !== null && host.purpose === "assistant" && !current.assistant.enabled
                      ? tr.assistant.hostOff
                      : null}
                  </span>
                  {host.verified ? null : <span className="tag">{tr.settings.notConfirmed}</span>}
                </li>
              ))}
            </ul>
          )}
        </Section>

        <Section title={tr.update.section}>
          <p className="section-lead">{tr.update.lead}</p>
          <KeyValueList>
            <KeyValue label={tr.update.version}>
              <span className="num">{__APP_VERSION__}</span>
              {appUpdate.phase === "upToDate" ? <span className="kv-aside">{tr.update.upToDate}</span> : null}
              {appUpdate.phase === "available" ? <span className="kv-aside">{tr.update.available(appUpdate.info.version)}</span> : null}
              {appUpdate.phase === "downloading" ? <span className="kv-aside">{tr.update.downloading(appUpdate.info.version)}</span> : null}
              {appUpdate.phase === "installing" ? <span className="kv-aside">{tr.update.installing}</span> : null}
              {appUpdate.phase === "failed" ? <span className="kv-aside">{tr.update.failed(appUpdate.error.message)}</span> : null}
            </KeyValue>
          </KeyValueList>
          {current === null ? null : (
            <Switch
              checked={current.autoUpdate}
              onChange={(on) => onChange({ ...current, autoUpdate: on })}
              label={tr.update.autoSwitch}
              disabled={saving}
              describedBy={autoUpdateNoteId}
            />
          )}
          <p className="section-lead" id={autoUpdateNoteId}>
            {tr.update.autoNote}
          </p>
          {appUpdate.phase === "available" || (appUpdate.phase === "failed" && appUpdate.info !== null) ? (
            <button
              type="button"
              className="button section-action"
              data-action="install-update"
              aria-disabled={updateBlocked !== null || undefined}
              title={updateBlocked ?? undefined}
              onClick={() => {
                if (updateBlocked === null) onInstallUpdate();
              }}
            >
              {tr.update.installNow}
            </button>
          ) : (
            <button
              type="button"
              className="button section-action"
              data-action="check-update"
              aria-disabled={appUpdate.phase === "checking" || appUpdate.phase === "downloading" || appUpdate.phase === "installing" || undefined}
              onClick={() => {
                if (appUpdate.phase !== "checking" && appUpdate.phase !== "downloading" && appUpdate.phase !== "installing") onCheckUpdate();
              }}
            >
              {appUpdate.phase === "checking" ? tr.update.checking : tr.update.check}
            </button>
          )}
        </Section>

        <Section title={tr.settings.logs}>
          <p className="section-lead">
            {tr.settings.logsLead}
          </p>
          <OpenLogsFolder />
        </Section>
      </article>
    </div>
  );
}

interface SourceRowProps {
  source: SourceInfo;
  enabled: boolean;
  disabled: boolean;
  onChange(enabled: boolean): void;
}

function SourceRow({ source, enabled, disabled, onChange }: SourceRowProps) {
  const sendsId = useId();
  return (
    <li className="source-row">
      <div className="source-row-head">
        <Switch checked={enabled} onChange={onChange} label={source.name} disabled={disabled} describedBy={sendsId} />
        <span className="tag">{TRUST_LABELS[source.tier]}</span>
      </div>
      <p id={sendsId} className="source-sends">
        <span className="source-sends-label">{tr.settings.receives}</span>
        {source.sends}
      </p>
    </li>
  );
}
