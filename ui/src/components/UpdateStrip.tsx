import { CircleArrowUp, CircleExclamationPoint, LoaderCircle, X } from "lucide-react";
import { tr } from "../i18n";
import { type AppUpdate, updatePercent } from "../lib/appUpdate";

interface UpdateStripProps {
  update: AppUpdate;
  /** Why it cannot install now (a scan, a search or a job runs); `null` when it can. */
  blocked: string | null;
  /** The update installs on its own once nothing runs. */
  auto: boolean;
  onInstall(): void;
  onDismiss(): void;
}

/** A new version of the app under the header: found, downloading, installing or failed. */
export function UpdateStrip({ update, blocked, auto, onInstall, onDismiss }: UpdateStripProps) {
  if (update.phase !== "available" && update.phase !== "downloading" && update.phase !== "installing" && update.phase !== "failed") {
    return null;
  }
  const failed = update.phase === "failed";
  const busy = update.phase === "downloading" || update.phase === "installing";
  const percent = updatePercent(update);
  const version = update.info?.version ?? "";

  let title: string;
  if (update.phase === "available") title = tr.update.available(version);
  else if (update.phase === "downloading") title = tr.update.downloading(version);
  else if (update.phase === "installing") title = tr.update.installing;
  else title = tr.update.failed(update.error.message);

  const Icon = busy ? LoaderCircle : failed ? CircleExclamationPoint : CircleArrowUp;
  const canInstall = update.phase === "available" || failed;

  return (
    <section className={`search-strip${failed ? " is-failed" : ""}`} aria-label={tr.update.stripLabel}>
      <div className="search-strip-head">
        <Icon className={busy ? "spin search-strip-icon" : "search-strip-icon"} />
        <div className="search-strip-text">
          <p className="search-strip-title">
            {title}
            {percent === null ? null : <span className="search-strip-percent num">{tr.search.percent(percent)}</span>}
          </p>
          {update.phase === "available" && blocked !== null && auto ? (
            <p className="search-strip-detail">{tr.update.waiting}</p>
          ) : null}
        </div>
        {canInstall ? (
          <div className="search-strip-actions">
            <button
              type="button"
              className="button"
              data-action="install-update"
              aria-disabled={blocked !== null || undefined}
              title={blocked ?? undefined}
              onClick={() => {
                if (blocked === null) onInstall();
              }}
            >
              {failed ? tr.update.retry : tr.update.installNow}
            </button>
            <button type="button" className="icon-button" title={tr.common.close} aria-label={tr.update.close} onClick={onDismiss}>
              <X size={16} />
            </button>
          </div>
        ) : null}
      </div>
      {update.phase === "downloading" ? (
        <progress
          className="search-progress"
          max={100}
          value={percent ?? undefined}
          aria-label={tr.update.progressLabel}
        />
      ) : null}
    </section>
  );
}
