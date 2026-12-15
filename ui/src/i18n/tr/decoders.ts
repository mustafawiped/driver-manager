// Turkish text: the hardware ID decoder, the driver rank decoder and the register map. See ./index.ts.
import { formatCount } from "../locale";

export const decoders = {
  registerBits: "Bit ",

  // The hardware ID decoder.
  hardwareIdFields: "Donanım kimliğinin alanları",
  hardwareIdCopy: "donanım kimliği",
  segment: {
    bus: "Veri yolu",
    enumerator: "Numaralandırıcı",
    id: "Kimlik",
    vendor: "Üretici",
    device: "Cihaz",
    product: "Ürün",
    subsystem: "Alt sistem",
    revision: "Revizyon",
    interface: "Arabirim",
    collection: "Koleksiyon",
    function: "İşlev",
    classCode: "Sınıf kodu",
  },
  /** HD Audio function group types (FUNC_xx). */
  functionAudio: "Ses",
  functionModem: "Modem",

  // The driver rank decoder.
  rankFields: "Sürücü derecesinin alanları",
  matchedId: "Eşleşen kimlik",
  notInLists: "Cihazın kimlik listelerinde yok",
  noIdList: "Bu eşleşme türü için kimlik listesi yok",
  signatureScore: "İmza puanı",
  featureScore: "Özellik puanı",
  matchType: "Eşleşme türü",
  idPosition: "Kimlik konumu",
  unsigned: "İmzasız ya da bilinmeyen imza",
  trustedSigner: "Güvenilir imzalayan",
  trustedSignerAlike: "Güvenilir imzalayan; Windows tüm güvenilir imzaları eşit sayar",
  featureNotSet: "INF'te ayarlanmamış",
  featureSet: "INF'te ayarlı; düşük olan tercih edilir",
  matchTypes: {
    hardwareToHardware: "Donanımdan donanıma",
    hardwareToCompatible: "Donanımdan uyumluya",
    compatibleToHardware: "Uyumludan donanıma",
    compatibleToCompatible: "Uyumludan uyumluya",
    undefined: "Tanımsız",
  },
  /** "2.": Turkish writes an ordinal as the number and a full stop. */
  ordinal: (n: number) => `${formatCount(n)}.`,
  /** "4 donanım kimliğinden 2.": where the matched ID sits in a list that has it. */
  positionOf: (list: "hardware" | "compatible", place: string, total: number) =>
    `${formatCount(total)} ${list === "hardware" ? "donanım kimliğinden" : "uyumlu kimlikten"} ${place}`,
  /** "6. donanım kimliği; cihazda yalnızca 2 tane var": past the end of the device's list. */
  positionPast: (list: "hardware" | "compatible", place: string, total: number) =>
    `${place} ${list === "hardware" ? "donanım kimliği" : "uyumlu kimlik"}; ${
      total === 0 ? "cihazda hiç yok" : `cihazda yalnızca ${formatCount(total)} tane var`
    }`,
  lowByte: (place: string) => `Düşük bayt: ${place}`,
  explain: {
    hardwareBest:
      "Windows bu sürücüyü cihazın en ayrıntılı donanım kimliğiyle eşleştirdi: en iyi eşleşme türü.",
    hardware:
      "Windows bu sürücüyü cihazın donanım kimliklerinden biriyle eşleştirdi, ancak en ayrıntılı olanla değil.",
    hardwareToCompatible:
      "Windows cihazın donanım kimliklerinden birini INF'teki bir uyumlu kimlikle eşleştirdi: donanım kimliğinin donanım kimliğiyle eşleşmesinden daha gevşek bir eşleşme.",
    compatibleToHardware:
      "Windows cihazın uyumlu kimliklerinden birini INF'teki bir donanım kimliğiyle eşleştirdi: imza ve özellik puanları aynı olan donanım kimliği eşleşmelerinin gerisinde kalan genel bir eşleşme.",
    compatibleToCompatible:
      "Windows cihazın uyumlu kimliklerinden birini INF'teki bir uyumlu kimlikle eşleştirdi: en genel eşleşme türü.",
    undefined:
      "Eşleşme türünün değeri belgelerde tanımlı değil; bu yüzden Windows'un bu eşleşmeyi neden yaptığı bilinmiyor.",
  },
} as const;
