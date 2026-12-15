import type { DriverRank } from "../bindings/DriverRank";
import type { SignatureKind } from "../bindings/SignatureKind";
import { tr } from "../i18n";
import { decodeRank, type RankFieldKey } from "../lib/rank";
import { KeyValue, KeyValueList } from "./KeyValue";
import { MachineText } from "./MachineText";
import { RegisterMap, type RegisterCell } from "./RegisterMap";

/** Width in bits and position of each field in the `0xSSGGTHHH` hex string. */
const LAYOUT: Readonly<Record<RankFieldKey, { width: 4 | 8 | 12; range: readonly [number, number] }>> = {
  signature: { width: 8, range: [2, 4] },
  feature: { width: 8, range: [4, 6] },
  matchType: { width: 4, range: [6, 7] },
  idPosition: { width: 12, range: [7, 10] },
};

interface RankDecoderProps {
  rank: DriverRank;
  hardwareIds: readonly string[];
  compatibleIds: readonly string[];
  /** The installed package's signature kind, which sets the signature cell's tone. */
  signatureKind: SignatureKind | null;
}

/**
 * The driver rank as a 32-bit register: each cell is as wide as its field's bits and holds
 * the value, the field name and what it means. One plain sentence follows, then the ID the
 * rank points to.
 */
export function RankDecoder({ rank, hardwareIds, compatibleIds, signatureKind }: RankDecoderProps) {
  const decoded = decodeRank(rank, hardwareIds, compatibleIds, signatureKind);
  const cells: RegisterCell[] = decoded.fields.map((field) => ({
    key: field.key,
    value: field.value,
    label: field.label,
    meaning: field.meaning,
    bits: field.bits,
    tone: field.tone === "neutral" ? undefined : field.tone,
    ...LAYOUT[field.key],
  }));

  return (
    <>
      <RegisterMap raw={decoded.hex} cells={cells} label={tr.decoders.rankFields} />
      <p className="rank-sentence">{decoded.sentence}</p>
      <KeyValueList className="rank-match">
        <KeyValue label={tr.decoders.matchedId}>
          {decoded.matchedId !== null ? (
            <span className="mono">
              <MachineText text={decoded.matchedId} />
            </span>
          ) : (
            <span className="kv-none">
              {decoded.list === null ? tr.decoders.noIdList : tr.decoders.notInLists}
            </span>
          )}
        </KeyValue>
      </KeyValueList>
    </>
  );
}
