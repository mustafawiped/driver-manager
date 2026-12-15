// Mirrors crates/dm-core/src/rank.rs: a Windows driver rank is a DWORD `0xSSGGTHHH`,
// lower is better. SS = signature score, GG = INF FeatureScore (0xFF when absent),
// T = match type, HHH = position of the matched ID in the device's own list.
import type { DriverRank } from "../bindings/DriverRank";
import type { MatchType } from "../bindings/MatchType";
import type { SignatureKind } from "../bindings/SignatureKind";
import { tr } from "../i18n";
import { formatHex32 } from "./format";
import { isMicrosoftSigned } from "./status";

/** `SIGNERSCORE_SIGNED_MASK`: any of these bits set means unsigned or unknown signature. */
export const SIGNED_MASK = 0xf000_0000;

/** `SS`. 0x00 for trusted signers under AllSigningEqual; 0x80 and up for unsigned. */
export function signatureScore(rank: DriverRank): number {
  return (rank >>> 24) & 0xff;
}

/** `GG`, from the INF `FeatureScore` directive; 0xFF when the INF sets none. */
export function featureScore(rank: DriverRank): number {
  return (rank >>> 16) & 0xff;
}

/** The `T` nibble. */
export function matchType(rank: DriverRank): MatchType {
  switch ((rank >>> 12) & 0xf) {
    case 0:
      return "hardwareToHardware";
    case 1:
      return "hardwareToCompatible";
    case 2:
      return "compatibleToHardware";
    case 3:
      return "compatibleToCompatible";
    default:
      return "undefined";
  }
}

/** `HHH`. For compatible-to-compatible matches it packs two indexes; use `deviceIdIndex`. */
export function idScore(rank: DriverRank): number {
  return rank & 0xfff;
}

/**
 * Index into the device's hardware-ID list (T=0, 1) or compatible-ID list (T=2, 3).
 * 0 is the most specific ID.
 */
export function deviceIdIndex(rank: DriverRank): number {
  return matchType(rank) === "compatibleToCompatible" ? idScore(rank) & 0xff : idScore(rank);
}

/** Which of the device's two ID lists the rank points into; `null` for an undefined match type. */
export function matchedList(rank: DriverRank): "hardware" | "compatible" | null {
  switch (matchType(rank)) {
    case "hardwareToHardware":
    case "hardwareToCompatible":
      return "hardware";
    case "compatibleToHardware":
    case "compatibleToCompatible":
      return "compatible";
    case "undefined":
      return null;
  }
}

/** The device's own ID string this rank says matched. */
export function matchedId(
  rank: DriverRank,
  hardwareIds: readonly string[],
  compatibleIds: readonly string[],
): string | null {
  const list = matchedList(rank);
  if (list === null) return null;
  return (list === "hardware" ? hardwareIds : compatibleIds)[deviceIdIndex(rank)] ?? null;
}

/** Windows treats the package as signed (`rank & SIGNERSCORE_SIGNED_MASK == 0`). */
export function isSigned(rank: DriverRank): boolean {
  return (rank & SIGNED_MASK) === 0;
}

/** Which of the device's IDs matched which kind of INF ID, short enough for the 4-bit cell. */
const MATCH_TYPE_TEXT: Readonly<Record<MatchType, string>> = tr.decoders.matchTypes;

/** "1.", "2.", "11.": the Turkish ordinal, the number and a full stop. */
export function ordinal(n: number): string {
  return tr.decoders.ordinal(n);
}

/**
 * Where the matched ID sits in the device's own list, counted from 1 like the ID lists
 * the detail panel shows: "4 donanım kimliğinden 2.".
 */
function positionMeaning(type: MatchType, list: "hardware" | "compatible" | null, index: number, total: number): string {
  if (list === null) return tr.decoders.noIdList;
  const n = ordinal(index + 1);
  const place = index < total ? tr.decoders.positionOf(list, n, total) : tr.decoders.positionPast(list, n, total);
  // For compatible-to-compatible matches only the low byte of HHH is the device's index.
  return type === "compatibleToCompatible" ? tr.decoders.lowByte(place) : place;
}

export type RankFieldKey = "signature" | "feature" | "matchType" | "idPosition";

export interface RankField {
  key: RankFieldKey;
  label: string;
  /** Most and least significant bit of the field. */
  bits: readonly [number, number];
  /** The field's raw value in hex, zero-padded to the field width. */
  value: string;
  /** What the value means, short enough to sit inside the field's cell. */
  meaning: string;
  /** Status hue for the parts of the decoder that carry one. */
  tone: "ok" | "problem" | "neutral";
}

export interface DecodedRank {
  hex: string;
  fields: RankField[];
  list: "hardware" | "compatible" | null;
  index: number;
  matchedId: string | null;
  sentence: string;
}

const hexField = (value: number, digits: number) => value.toString(16).toUpperCase().padStart(digits, "0");

/** One plain sentence about how Windows matched the installed driver. */
export function explainRank(rank: DriverRank): string {
  switch (matchType(rank)) {
    case "hardwareToHardware":
      return deviceIdIndex(rank) === 0 ? tr.decoders.explain.hardwareBest : tr.decoders.explain.hardware;
    case "hardwareToCompatible":
      return tr.decoders.explain.hardwareToCompatible;
    case "compatibleToHardware":
      return tr.decoders.explain.compatibleToHardware;
    case "compatibleToCompatible":
      return tr.decoders.explain.compatibleToCompatible;
    case "undefined":
      return tr.decoders.explain.undefined;
  }
}

/**
 * The signature score as Windows sees it. Windows ranks every trusted signature alike, so
 * the cell is green only when Microsoft signed the package itself (`signatureKind` inbox or
 * WHQL). For any other trusted signer it says that this is Windows' view, in a neutral tone,
 * and leaves the verdict to the signature's own label.
 */
function signatureMeaning(signed: boolean, signatureKind: SignatureKind | null): Pick<RankField, "meaning" | "tone"> {
  if (!signed) return { meaning: tr.decoders.unsigned, tone: "problem" };
  if (isMicrosoftSigned(signatureKind)) return { meaning: tr.decoders.trustedSigner, tone: "ok" };
  return { meaning: tr.decoders.trustedSignerAlike, tone: "neutral" };
}

/** Splits a rank into the four register fields the detail panel draws. */
export function decodeRank(
  rank: DriverRank,
  hardwareIds: readonly string[],
  compatibleIds: readonly string[],
  signatureKind: SignatureKind | null = null,
): DecodedRank {
  const signed = isSigned(rank);
  const feature = featureScore(rank);
  const type = matchType(rank);
  const list = matchedList(rank);
  const index = deviceIdIndex(rank);
  const total = list === "compatible" ? compatibleIds.length : hardwareIds.length;
  return {
    hex: formatHex32(rank),
    list,
    index,
    matchedId: matchedId(rank, hardwareIds, compatibleIds),
    sentence: explainRank(rank),
    fields: [
      {
        key: "signature",
        label: tr.decoders.signatureScore,
        bits: [31, 24],
        value: hexField(signatureScore(rank), 2),
        ...signatureMeaning(signed, signatureKind),
      },
      {
        key: "feature",
        label: tr.decoders.featureScore,
        bits: [23, 16],
        value: hexField(feature, 2),
        // The value above is hex; the meaning does not repeat it in another base.
        meaning: feature === 0xff ? tr.decoders.featureNotSet : tr.decoders.featureSet,
        tone: "neutral",
      },
      {
        key: "matchType",
        label: tr.decoders.matchType,
        bits: [15, 12],
        value: hexField((rank >>> 12) & 0xf, 1),
        meaning: MATCH_TYPE_TEXT[type],
        tone: type === "hardwareToHardware" ? "ok" : "neutral",
      },
      {
        key: "idPosition",
        label: tr.decoders.idPosition,
        bits: [11, 0],
        value: hexField(idScore(rank), 3),
        meaning: positionMeaning(type, list, index, total),
        tone: "neutral",
      },
    ],
  };
}
