import { ShieldCheck } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import type { AppError } from "../bindings/AppError";
import type { Settings } from "../bindings/Settings";
import type { SourceInfo } from "../bindings/SourceInfo";
import { tr } from "../i18n";
import { joinNames, noticeEntries } from "../lib/sources";

interface PrivacyNoticeProps {
  open: boolean;
  sources: readonly SourceInfo[];
  settings: Settings | null;
  /** Saving the acceptance is under way. */
  saving: boolean;
  /** Saving the acceptance failed. */
  error: AppError | null;
  /** `true` when it opened from Search: accepting also starts the search. */
  startsSearch: boolean;
  onAccept(): void;
  onClose(): void;
  onReviewSources(): void;
}

/**
 * The first-run notice (D14): what each enabled source receives, in the backend's own words
 * (`SourceInfo.sends`). No search runs until it is accepted (`Settings.privacy_notice_accepted`,
 * which `search_updates` also enforces). A native modal dialog: it traps focus, closes on Esc,
 * and gives focus back to the control that opened it.
 */
export function PrivacyNotice({
  open,
  sources,
  settings,
  saving,
  error,
  startsSearch,
  onAccept,
  onClose,
  onReviewSources,
}: PrivacyNoticeProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const accepted = settings?.privacyNoticeAccepted ?? false;
  const entries = noticeEntries(sources, settings);

  useEffect(() => {
    const element = dialog.current;
    if (element === null) return;
    if (open && !element.open) element.showModal();
    if (!open && element.open) element.close();
  }, [open]);

  return (
    <dialog
      ref={dialog}
      className="notice"
      aria-labelledby={titleId}
      onClose={onClose}
      onCancel={(e) => {
        // Esc while saving would leave the answer in flight with no dialog to show it.
        if (saving) e.preventDefault();
      }}
    >
      <div className="notice-head">
        <span className="notice-icon">
          <ShieldCheck size={20} />
        </span>
        <h2 id={titleId} className="notice-title">
          {accepted ? tr.search.noticeTitleAccepted : tr.search.noticeTitleFirst}
        </h2>
      </div>
      <p className="notice-lead">
        {tr.search.noticeLead}
      </p>
      {entries.length === 0 ? (
        <p className="notice-empty">{tr.search.noticeEmpty}</p>
      ) : (
        <ul className="notice-list">
          {entries.map((entry) => (
            <li key={entry.sends}>
              <span className="notice-source">{joinNames(entry.names)}</span>
              <span className="notice-sends">{entry.sends}</span>
            </li>
          ))}
        </ul>
      )}
      <p className="notice-foot">
        {tr.search.noticeFootBefore}
        <button type="button" className="link-button" onClick={onReviewSources}>
          {tr.search.noticeFootLink}
        </button>
        {tr.search.noticeFootAfter}
      </p>
      {error === null ? null : (
        <p className="notice-error" role="alert">
          {error.message}
        </p>
      )}
      <div className="notice-actions">
        <button
          type="button"
          className="button"
          aria-disabled={saving || undefined}
          onClick={() => {
            if (!saving) onClose();
          }}
        >
          {accepted ? tr.common.close : tr.search.notNow}
        </button>
        {accepted ? null : (
          <button
            type="button"
            className="button button-primary"
            aria-disabled={saving || undefined}
            onClick={() => {
              if (!saving) onAccept();
            }}
          >
            {saving ? tr.search.saving : startsSearch ? tr.search.acceptAndSearch : tr.search.accept}
          </button>
        )}
      </div>
    </dialog>
  );
}
