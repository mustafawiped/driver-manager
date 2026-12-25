import { CircleExclamationPoint, Info, ListChecks, PackageMinus, RefreshCw, RotateCcw, ShieldCheck, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import type { AppError } from "../bindings/AppError";
import type { Confirmation } from "../bindings/Confirmation";
import type { DeviceId } from "../bindings/DeviceId";
import type { DriverSnapshot } from "../bindings/DriverSnapshot";
import type { InstallPlan } from "../bindings/InstallPlan";
import type { PlanItem } from "../bindings/PlanItem";
import type { RiskFlag } from "../bindings/RiskFlag";
import { tr } from "../i18n";
import { toAppError } from "../lib/remote";
import {
  INSTALL_METHOD_TEXT,
  ITEM_KIND_LABELS,
  RISK_TEXT,
  buildConfirmation,
  canConfirm,
  confirmBlocker,
  confirmLabel,
  deviceListTitles,
  dryRunChoice,
  itemNote,
  planLead,
  planRisks,
  planTitle,
  restartLikely,
  restoreConsentOffered,
  restoreConsentRequired,
  restorePointText,
  riskLabel,
  snapshotLine,
  type PlanSpec,
} from "../lib/plan";
import type { Remote } from "../lib/remote";
import { DeviceNames } from "./DeviceNames";
import { KeyValue, KeyValueList } from "./KeyValue";
import { SignatureLabel } from "./SignatureLabel";
import { Switch } from "./Switch";

interface ConfirmPlanProps {
  spec: PlanSpec;
  /** `Settings.default_dry_run`: where the dry-run switch starts. */
  defaultDryRun: boolean;
  /** Asks the backend for the plan: `plan_install`, `plan_rollback` or `plan_delete_backup`. */
  fetchPlan(spec: PlanSpec, dryRun: boolean): Promise<InstallPlan>;
  deviceName(id: DeviceId): string | null;
  onConfirm(spec: PlanSpec, plan: InstallPlan, confirmation: Confirmation): void;
  onClose(): void;
}

/**
 * The confirmation (ARCHITECTURE.md 12, 19): one entry per item with the driver before and
 * after, the devices it also changes, a checkbox per risk, the restore point and the consent
 * to continue without a new one, the dry-run switch, and what Windows and the helper ask
 * next. The button stays unavailable until every required box is ticked. A native modal
 * dialog: it traps focus, closes on Esc, and gives focus back to the control that opened it.
 * Mount it with a key per request, so each request starts with nothing ticked.
 */
export function ConfirmPlan({ spec, defaultDryRun, fetchPlan, deviceName, onConfirm, onClose }: ConfirmPlanProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const leadId = useId();
  const choice = dryRunChoice(spec, defaultDryRun);
  const [dryRun, setDryRun] = useState(choice.initial);
  const [attempt, setAttempt] = useState(0);
  const [plan, setPlan] = useState<Remote<InstallPlan>>({ state: "loading" });
  const [acknowledged, setAcknowledged] = useState<ReadonlySet<RiskFlag>>(new Set());
  const [proceed, setProceed] = useState(false);

  useEffect(() => {
    const element = dialog.current;
    if (element !== null && !element.open) element.showModal();
  }, []);

  // A new plan for every dry-run choice: its fingerprint covers `dry_run`, and its risks and
  // restore point can differ, so the ticks start over.
  useEffect(() => {
    let live = true;
    setPlan({ state: "loading" });
    setAcknowledged(new Set());
    setProceed(false);
    fetchPlan(spec, dryRun).then(
      (value) => live && setPlan({ state: "ready", value }),
      (error: unknown) => live && setPlan({ state: "error", error: toAppError(error) }),
    );
    return () => {
      live = false;
    };
  }, [fetchPlan, spec, dryRun, attempt]);

  const ready = plan.state === "ready" ? plan.value : null;
  const state = { acknowledged, proceedWithoutRestorePoint: proceed };
  const blocker = ready === null ? tr.plan.planning : confirmBlocker(ready, state);
  const allowed = ready !== null && canConfirm(ready, state);
  const Icon = { install: dryRun ? ListChecks : ShieldCheck, rollback: RotateCcw, deleteBackup: Trash2, remove: PackageMinus, reinstall: RefreshCw }[spec.kind];

  let title: string;
  if (ready !== null) title = planTitle(ready);
  else if (spec.kind === "rollback") title = tr.plan.titleRollbackPending;
  else if (spec.kind === "deleteBackup") title = tr.plan.titleDeleteBackup;
  else if (spec.kind === "remove") title = tr.plan.titleRemove;
  else if (spec.kind === "reinstall") title = tr.plan.titleReinstall;
  else title = dryRun ? tr.plan.titleCheckPending : tr.plan.titleInstallPending;

  return (
    <dialog ref={dialog} className="notice confirm" aria-labelledby={titleId} aria-describedby={leadId} onClose={onClose}>
      <div className="notice-head">
        <span className="notice-icon">
          <Icon size={20} />
        </span>
        <h2 id={titleId} className="notice-title">
          {title}
        </h2>
      </div>
      <p id={leadId} className="notice-lead">
        {ready === null ? tr.plan.asking : planLead(ready)}
      </p>

      {choice.shown ? (
        <div className="confirm-dryrun">
          <Switch
            checked={dryRun}
            onChange={setDryRun}
            label={spec.kind === "install" ? tr.plan.dryRunInstall : tr.plan.dryRunOther}
            disabled={choice.locked || plan.state === "loading"}
          />
          {choice.locked ? (
            <p className="confirm-note">
              {tr.plan.lockedNote}
            </p>
          ) : null}
        </div>
      ) : null}

      <div className="confirm-body" aria-busy={plan.state === "loading"}>
        {plan.state === "loading" ? <p className="empty-note">{tr.plan.planning}</p> : null}
        {plan.state === "error" ? <PlanError error={plan.error} onRetry={() => setAttempt((n) => n + 1)} /> : null}
        {ready === null ? null : (
          <PlanDetails
            plan={ready}
            deviceName={deviceName}
            acknowledged={acknowledged}
            onAcknowledge={(risk, on) =>
              setAcknowledged((prev) => {
                const next = new Set(prev);
                if (on) next.add(risk);
                else next.delete(risk);
                return next;
              })
            }
            proceed={proceed}
            onProceed={setProceed}
          />
        )}
      </div>

      {blocker === null || ready === null ? null : <p className="confirm-blocker">{blocker}</p>}
      <div className="notice-actions">
        <button type="button" className="button" onClick={() => dialog.current?.close()}>
          {tr.common.cancel}
        </button>
        {plan.state === "error" ? null : (
          <button
            type="button"
            className="button button-primary"
            data-action="confirm-plan"
            aria-disabled={!allowed || undefined}
            title={blocker ?? undefined}
            onClick={() => {
              if (ready !== null && allowed) onConfirm(spec, ready, buildConfirmation(ready, state));
            }}
          >
            {ready === null ? tr.plan.confirmContinue : confirmLabel(ready)}
          </button>
        )}
      </div>
    </dialog>
  );
}

function PlanError({ error, onRetry }: { error: AppError; onRetry(): void }) {
  // InvalidInput: the request itself was refused (a candidate no plan takes); asking again
  // gets the same answer. Transient errors get a retry (ARCHITECTURE.md 15).
  return (
    <div className="callout callout-error callout-flush" role="alert">
      <CircleExclamationPoint size={16} />
      <div className="callout-body">
        <p>{tr.plan.planError(error.message)}</p>
        {error.detail ? <p className="callout-detail mono">{error.detail}</p> : null}
        {error.retriable ? (
          <button type="button" className="button" onClick={onRetry}>
            {tr.common.tryAgain}
          </button>
        ) : null}
      </div>
    </div>
  );
}

interface PlanDetailsProps {
  plan: InstallPlan;
  deviceName(id: DeviceId): string | null;
  acknowledged: ReadonlySet<RiskFlag>;
  onAcknowledge(risk: RiskFlag, on: boolean): void;
  proceed: boolean;
  onProceed(on: boolean): void;
}

function PlanDetails({ plan, deviceName, acknowledged, onAcknowledge, proceed, onProceed }: PlanDetailsProps) {
  const risks = planRisks(plan);
  const restore = restorePointText(plan);
  const consentOffered = restoreConsentOffered(plan);
  const consentRequired = restoreConsentRequired(plan);

  if (plan.items.length === 0) return <p className="empty-note">{tr.plan.nothingToChange}</p>;

  return (
    <>
      <ol className="plan-items">
        {plan.items.map((item, i) => (
          <PlanItemView key={`${item.candidateId ?? item.historyId ?? ""}-${i}`} item={item} deviceName={deviceName} />
        ))}
      </ol>

      {risks.length === 0 ? null : plan.dryRun ? (
        <section className="confirm-section" aria-label={tr.plan.wouldInvolve}>
          <h3 className="confirm-section-title">{tr.plan.wouldInvolve}</h3>
          <ul className="cand-tags">
            {risks.map((r) => (
              <li key={r} className="tag tag-risk" title={RISK_TEXT[r]}>
                {riskLabel(r)}
              </li>
            ))}
          </ul>
        </section>
      ) : (
        <fieldset className="confirm-section">
          <legend className="confirm-section-title">{tr.plan.tickEach}</legend>
          <div className="choice-group">
            {risks.map((risk) => (
              <label key={risk} className="choice">
                <input
                  type="checkbox"
                  checked={acknowledged.has(risk)}
                  onChange={(e) => onAcknowledge(risk, e.target.checked)}
                />
                <span className="choice-text">
                  <span className="choice-label">{riskLabel(risk)}</span>
                  <span className="choice-note">{RISK_TEXT[risk]}</span>
                </span>
              </label>
            ))}
          </div>
        </fieldset>
      )}

      <section className="confirm-section" aria-label={tr.plan.restoreSection}>
        <h3 className="confirm-section-title">{restore.title}</h3>
        <p className="confirm-text">{restore.text}</p>
        {consentOffered && restore.consent !== null ? (
          <label className="choice confirm-consent">
            <input type="checkbox" checked={proceed} onChange={(e) => onProceed(e.target.checked)} />
            <span className="choice-text">
              <span className="choice-label">{restore.consent}</span>
              <span className="choice-note">
                {consentRequired
                  ? tr.plan.consentRequired
                  : tr.plan.consentOptional}
              </span>
            </span>
          </label>
        ) : null}
      </section>

      {restartLikely(plan) ? (
        <p className="callout callout-flush">
          <Info size={16} />
          {tr.plan.restartMay}
        </p>
      ) : null}
    </>
  );
}

function snapshotValue(snapshot: DriverSnapshot | null, none: string) {
  const line = snapshotLine(snapshot);
  if (snapshot === null || line === null) return <span className="kv-none">{none}</span>;
  return (
    <span className="kv-stack">
      <span>{line}</span>
      <SignatureLabel kind={snapshot.signature} />
    </span>
  );
}

function PlanItemView({ item, deviceName }: { item: PlanItem; deviceName(id: DeviceId): string | null }) {
  const titles = deviceListTitles(item);
  const method = itemNote(item) ?? INSTALL_METHOD_TEXT[item.installMethod];
  return (
    <li className="plan-item">
      <p className="plan-item-head">
        <span className="tag">{ITEM_KIND_LABELS[item.kind]}</span>
        <span className="plan-item-title">{item.title}</span>
      </p>
      <KeyValueList className="plan-kv">
        {item.kind === "deleteBackup" ? (
          <KeyValue label={tr.plan.backedUpDriver}>{snapshotValue(item.to, tr.plan.notRecorded)}</KeyValue>
        ) : item.kind === "reinstall" ? (
          <KeyValue label={tr.plan.sameDriver}>{snapshotValue(item.to, tr.plan.notRecorded)}</KeyValue>
        ) : item.kind === "remove" ? (
          <>
            <KeyValue label={tr.plan.removes}>{snapshotValue(item.from, tr.plan.notRecorded)}</KeyValue>
            <KeyValue label={tr.plan.replacedBy}>{snapshotValue(item.to, tr.plan.noOtherDriver)}</KeyValue>
          </>
        ) : (
          <>
            <KeyValue label={tr.plan.installedNow}>{snapshotValue(item.from, tr.plan.noDriverInstalled)}</KeyValue>
            <KeyValue label={item.kind === "rollback" ? tr.plan.returnsTo : tr.plan.installs}>{snapshotValue(item.to, tr.plan.notRecorded)}</KeyValue>
          </>
        )}
        <KeyValue label={titles.devices}>
          <DeviceNames ids={item.devices} deviceName={deviceName} />
        </KeyValue>
        {item.alsoAffected.length === 0 ? null : (
          <KeyValue label={titles.alsoAffected}>
            <DeviceNames ids={item.alsoAffected} deviceName={deviceName} />
          </KeyValue>
        )}
      </KeyValueList>
      {method === null ? null : <p className="confirm-note">{method}</p>}
    </li>
  );
}
