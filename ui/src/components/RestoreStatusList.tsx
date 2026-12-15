import { tr } from "../i18n";
import { KeyValue, KeyValueList } from "./KeyValue";

/** System Protection as `get_restore_status` reports it (`restoreStatusText`). */
export function RestoreStatusList({ value }: { value: { value: string; note: string | null } }) {
  return (
    <KeyValueList>
      <KeyValue label={tr.history.restorePoints}>
        {value.value}
        {value.note === null ? null : <span className="kv-aside">{value.note}</span>}
      </KeyValue>
    </KeyValueList>
  );
}
