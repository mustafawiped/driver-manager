// Turkish text: the die, the PC drawn as a map of its devices. See ./index.ts.
import { formatCount } from "../locale";

export const die = {
  label: (n: number) => `Bu bilgisayardaki ${formatCount(n)} cihazın haritası. Aynı cihazlar listede.`,
  hint: "Her blok bir cihaz. Açmak için tıklayın, çevirmek için sürükleyin.",
  pcDetails: "Bilgisayar ayrıntıları",
  updates: (n: number) => `${formatCount(n)} güncelleme`,
  missing: (n: number) => `${formatCount(n)} eksik sürücü`,
  /** After a search: how many devices have the newest driver. */
  current: (n: number, total: number) => `${formatCount(total)} cihazdan ${formatCount(n)} tanesi güncel.`,
  unchecked: (total: number) => `${formatCount(total)} cihaz.`,
  failed: (n: number) => `${formatCount(n)} başlatılamayan sürücü`,
} as const;
