import { useId, type ReactNode } from "react";
import type { InventorySnapshot } from "../bindings/InventorySnapshot";
import type { SystemInfo } from "../bindings/SystemInfo";
import { FormFactorIcon } from "../components/FormFactorIcon";
import { InventorySummary } from "../components/InventorySummary";
import { KeyValue, KeyValueList, MonoOrNone, NotReported, TextOrNone } from "../components/KeyValue";
import { Section } from "../components/Section";
import { inventorySummary } from "../lib/devices";
import { formatBiosDate } from "../lib/format";
import type { Remote } from "../lib/remote";
import { archLabel, formFactorLabel, pcModel, policyRows, windowsVersion } from "../lib/system";

interface SystemOverviewProps {
  system: SystemInfo | null;
  /** `get_system_info` failed and no scan has brought the information yet. */
  systemFailed: boolean;
  scan: Remote<InventorySnapshot>;
  scanning: boolean;
}

/** "This PC": shown when no device is selected. */
export function SystemOverview({ system, systemFailed, scan, scanning }: SystemOverviewProps) {
  const titleId = useId();

  let summary: ReactNode = null;
  if (scan.state === "loading" || scanning) summary = "Reading devices from Windows…";
  else if (scan.state === "ready") summary = <InventorySummary sentences={inventorySummary(scan.value.devices)} />;

  if (system === null) {
    return (
      <div className="detail-scroll scroll">
        <article className="detail-content" aria-labelledby={titleId}>
          <h1 id={titleId} className="sr-only">
            This PC
          </h1>
          {systemFailed ? (
            <p className="empty-note">Windows did not report this PC's details.</p>
          ) : (
            <div className="overview-skeleton overview-loading" aria-hidden="true">
              <span className="bone bone-title" />
              <span className="bone bone-meta" />
            </div>
          )}
        </article>
      </div>
    );
  }

  const model = pcModel(system);
  const lenovo = system.oem === "lenovo";
  const { os } = system;

  return (
    <div className="detail-scroll scroll">
      <article className="detail-content" aria-labelledby={titleId}>
        <header className="detail-head">
          <span className="detail-icon">
            <FormFactorIcon formFactor={system.formFactor} size={20} />
          </span>
          <div>
            <h1 id={titleId} className="overview-title">
              {model.title ?? "This PC"}
            </h1>
            {system.manufacturer === null ? null : <p className="overview-sub">{system.manufacturer}</p>}
            {model.alternate === null ? null : (
              <p className="overview-alt">
                Also reported as <span className="mono">{model.alternate}</span>
              </p>
            )}
            {summary === null ? null : <p className="overview-summary">{summary}</p>}
          </div>
        </header>

        <Section title="System">
          <KeyValueList>
            <KeyValue label="Manufacturer">
              <TextOrNone value={system.manufacturer} />
            </KeyValue>
            {/* The machine string of the two, in mono here as in the header: Lenovo's product
                name is a machine type (20XWCTO1WW) and its version the marketing name;
                elsewhere the version is a revision such as REV:1.0. */}
            <KeyValue label="Product name">
              {lenovo ? <MonoOrNone value={system.productName} /> : <TextOrNone value={system.productName} />}
            </KeyValue>
            <KeyValue label="Version">
              {lenovo ? <TextOrNone value={system.productVersion} /> : <MonoOrNone value={system.productVersion} />}
            </KeyValue>
            <KeyValue label="SKU">
              <MonoOrNone value={system.sku} />
            </KeyValue>
            <KeyValue label="Family">
              <TextOrNone value={system.family} />
            </KeyValue>
            <KeyValue label="Form factor">{formFactorLabel(system.formFactor)}</KeyValue>
          </KeyValueList>
        </Section>

        <Section title="Board">
          <KeyValueList>
            <KeyValue label="Manufacturer">
              <TextOrNone value={system.baseboardManufacturer} />
            </KeyValue>
            <KeyValue label="Product">
              <MonoOrNone value={system.baseboardProduct} />
            </KeyValue>
          </KeyValueList>
        </Section>

        <Section title="Firmware">
          <KeyValueList>
            <KeyValue label="BIOS version">
              <MonoOrNone value={system.biosVersion} />
            </KeyValue>
            <KeyValue label="Release date">
              {system.biosReleaseDate === null ? <NotReported /> : formatBiosDate(system.biosReleaseDate)}
            </KeyValue>
          </KeyValueList>
        </Section>

        <Section title="Windows">
          <KeyValueList>
            <KeyValue label="Product">{os.productName}</KeyValue>
            <KeyValue label="Display version">
              <TextOrNone value={os.displayVersion} />
            </KeyValue>
            <KeyValue label="Version">
              <span className="mono">{windowsVersion(os)}</span>
            </KeyValue>
            <KeyValue label="Native architecture">{archLabel(os.nativeArch)}</KeyValue>
            <KeyValue label="Process architecture">{archLabel(os.processArch)}</KeyValue>
          </KeyValueList>
        </Section>

        <Section title="Policy">
          <KeyValueList>
            {policyRows(system.policy, system.managed).map((row) => (
              <KeyValue key={row.label} label={row.label}>
                {row.mono ? <span className="mono">{row.value}</span> : row.value}
                {row.note === undefined ? null : <span className="kv-aside">{row.note}</span>}
              </KeyValue>
            ))}
          </KeyValueList>
        </Section>
      </article>
    </div>
  );
}
