// Mirrors crates/dm-core/src/rank.rs: a Windows driver rank is a DWORD `0xSSGGTHHH`,
// lower is better. SS = signature score, GG = INF FeatureScore (0xFF when absent),
// T = match type, HHH = position of the matched ID in the device's own list.
import type { DriverRank } from "../bindings/DriverRank";
import type { MatchType } from "../bindings/MatchType";
import type { SignatureKind } from "../bindings/SignatureKind";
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
const MATCH_TYPE_TEXT: Record<MatchType, string> = {
  hardwareToHardware: "Hardware to hardware",
  hardwareToCompatible: "Hardware to compatible",
  compatibleToHardware: "Compatible to hardware",
  compatibleToCompatible: "Compatible to compatible",
  undefined: "Not defined",
};

/** "1st", "2nd", "3rd", "4th", "11th", "21st", ... */
export function ordinal(n: number): string {
  const tens = n % 100;
  if (tens >= 11 && tens <= 13) return `${n}th`;
  switch (n % 10) {
    case 1:
      return `${n}st`;
    case 2:
      return `${n}nd`;
    case 3:
      return `${n}rd`;
    default:
      return `${n}th`;
  }
}

/**
 * Where the matched ID sits in the device's own list, counted from 1 like the ID lists
 * the detail panel shows: "2nd of 4 hardware IDs".
 */
function positionMeaning(type: MatchType, list: "hardware" | "compatible" | null, index: number, total: number): string {
  if (list === null) return "No ID list for this match type";
  const noun = `${list} ID`;
  const place =
    index < total
      ? `${ordinal(index + 1)} of ${total} ${total === 1 ? noun : `${noun}s`}`
      : `${ordinal(index + 1)} ${noun}; the device lists ${total === 0 ? "none" : `only ${total}`}`;
  // For compatible-to-compatible matches only the low byte of HHH is the device's index.
  return type === "compatibleToCompatible" ? `Low byte: ${place}` : place;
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
      return deviceIdIndex(rank) === 0
        ? "Windows matched this driver to the device's most specific hardware ID: the best kind of match."
        : "Windows matched this driver to one of the device's hardware IDs, though not the most specific one.";
    case "hardwareToCompatible":
      return "Windows matched one of the device's hardware IDs to a compatible ID in the INF: a looser match than hardware ID to hardware ID.";
    case "compatibleToHardware":
      return "Windows matched one of the device's compatible IDs to a hardware ID in the INF: a generic match that ranks below hardware ID matches with the same signature and feature scores.";
    case "compatibleToCompatible":
      return "Windows matched one of the device's compatible IDs to a compatible ID in the INF: the most generic kind of match.";
    case "undefined":
      return "The match type has a value the documentation does not define, so Windows' reason for this match is unknown.";
  }
}

/**
 * The signature score as Windows sees it. Windows ranks every trusted signature alike, so
 * the cell is green only when Microsoft signed the package itself (`signatureKind` inbox or
 * WHQL). For any other trusted signer it says that this is Windows' view, in a neutral tone,
 * and leaves the verdict to the signature's own label.
 */
function signatureMeaning(signed: boolean, signatureKind: SignatureKind | null): Pick<RankField, "meaning" | "tone"> {
  if (!signed) return { meaning: "Unsigned or unknown signature", tone: "problem" };
  if (isMicrosoftSigned(signatureKind)) return { meaning: "Trusted signer", tone: "ok" };
  return { meaning: "Trusted signer; Windows ranks all trusted signatures alike", tone: "neutral" };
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
        label: "Signature score",
        bits: [31, 24],
        value: hexField(signatureScore(rank), 2),
        ...signatureMeaning(signed, signatureKind),
      },
      {
        key: "feature",
        label: "Feature score",
        bits: [23, 16],
        value: hexField(feature, 2),
        // The value above is hex; the meaning does not repeat it in another base.
        meaning: feature === 0xff ? "Not set by the INF" : "Set by the INF; lower is preferred",
        tone: "neutral",
      },
      {
        key: "matchType",
        label: "Match type",
        bits: [15, 12],
        value: hexField((rank >>> 12) & 0xf, 1),
        meaning: MATCH_TYPE_TEXT[type],
        tone: type === "hardwareToHardware" ? "ok" : "neutral",
      },
      {
        key: "idPosition",
        label: "ID position",
        bits: [11, 0],
        value: hexField(idScore(rank), 3),
        meaning: positionMeaning(type, list, index, total),
        tone: "neutral",
      },
    ],
  };
}
