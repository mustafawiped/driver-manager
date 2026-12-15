// English text: the hardware ID decoder, the driver rank decoder and the register map. See ./index.ts.
import { formatCount } from "../locale";

function ordinalSuffix(n: number): string {
  const tens = n % 100;
  if (tens >= 11 && tens <= 13) return "th";
  return ["th", "st", "nd", "rd"][n % 10] ?? "th";
}

export const decoders = {
  registerBits: "Bits ",

  // The hardware ID decoder.
  hardwareIdFields: "The hardware ID's fields",
  hardwareIdCopy: "hardware ID",
  segment: {
    bus: "Bus",
    enumerator: "Enumerator",
    id: "ID",
    vendor: "Vendor",
    device: "Device",
    product: "Product",
    subsystem: "Subsystem",
    revision: "Revision",
    interface: "Interface",
    collection: "Collection",
    function: "Function",
    classCode: "Class code",
  },
  /** HD Audio function group types (FUNC_xx). */
  functionAudio: "Audio",
  functionModem: "Modem",

  // The driver rank decoder.
  rankFields: "The driver rank's fields",
  matchedId: "Matched ID",
  notInLists: "Not in the device's ID lists",
  noIdList: "No ID list for this match type",
  signatureScore: "Signature score",
  featureScore: "Feature score",
  matchType: "Match type",
  idPosition: "ID position",
  unsigned: "Unsigned or unknown signature",
  trustedSigner: "Trusted signer",
  trustedSignerAlike: "Trusted signer; Windows counts all trusted signatures as equal",
  featureNotSet: "Not set in the INF",
  featureSet: "Set in the INF; lower is preferred",
  matchTypes: {
    hardwareToHardware: "Hardware to hardware",
    hardwareToCompatible: "Hardware to compatible",
    compatibleToHardware: "Compatible to hardware",
    compatibleToCompatible: "Compatible to compatible",
    undefined: "Undefined",
  },
  /** "2nd". */
  ordinal: (n: number) => `${formatCount(n)}${ordinalSuffix(Math.round(n))}`,
  /** "2nd of 4 hardware IDs": where the matched ID sits in a list that has it. */
  positionOf: (list: "hardware" | "compatible", place: string, total: number) =>
    `${place} of ${formatCount(total)} ${list === "hardware" ? "hardware" : "compatible"} ID${total === 1 ? "" : "s"}`,
  /** "6th hardware ID; the device has only 2": past the end of the device's list. */
  positionPast: (list: "hardware" | "compatible", place: string, total: number) =>
    `${place} ${list === "hardware" ? "hardware ID" : "compatible ID"}; ${
      total === 0 ? "the device has none" : `the device has only ${formatCount(total)}`
    }`,
  lowByte: (place: string) => `Low byte: ${place}`,
  explain: {
    hardwareBest:
      "Windows matched this driver to the device's most specific hardware ID: the best match type.",
    hardware:
      "Windows matched this driver to one of the device's hardware IDs, but not the most specific one.",
    hardwareToCompatible:
      "Windows matched one of the device's hardware IDs to a compatible ID in the INF: a looser match than a hardware ID matching a hardware ID.",
    compatibleToHardware:
      "Windows matched one of the device's compatible IDs to a hardware ID in the INF: a generic match that ranks behind hardware ID matches with the same signature and feature scores.",
    compatibleToCompatible:
      "Windows matched one of the device's compatible IDs to a compatible ID in the INF: the most generic match type.",
    undefined:
      "The match type's value is not defined in the documentation, so why Windows made this match is not known.",
  },
} as const;
