// Turkish text: the update search (the strip under the header, each source's state, the
// summary), the sources as listed, and the privacy notice. See ./index.ts.
import { formatCount } from "../locale";

export const search = {
  // The strip.
  stripLabel: "Güncelleme araması",
  sourcesLabel: "Kaynaklar",
  titleRunning: { quick: "Hızlı kontrol sürüyor", detailed: "Detaylı kontrol sürüyor" },
  titleRunningDevice: (name: string) => `${name} için daha derin aranıyor`,
  titleFailed: "Arama durdu",
  titleFinished: { quick: "Hızlı kontrol tamamlandı", detailed: "Detaylı kontrol tamamlandı" },
  titleFinishedDevice: (name: string) => `${name} için daha derin arama tamamlandı`,
  // Not "finished": some answers are not final (D40).
  titleEnded: { quick: "Hızlı kontrol sona erdi", detailed: "Detaylı kontrol sona erdi" },
  quickHint: "Hızlı kontrol sık güncellenen cihazlara baktı; her cihaz için Detaylı kontrolü çalıştırın.",
  titleEndedDevice: (name: string) => `${name} için daha derin arama sona erdi`,
  waiting: "İlk sonuçlar bekleniyor. Hiçbir şey indirilmez veya kurulmaz.",
  soFar: (n: number) => `Şimdiye kadar ${formatCount(n)} cihaz için sonuç geldi. Hiçbir şey indirilmez veya kurulmaz.`,
  showReport: "Raporu göster",
  stop: "Durdur",
  stopping: "Durduruluyor…",
  restart: "Yeniden başlat",
  titleStopped: "Arama durduruldu",
  percent: (n: number) => `%${n}`,
  progressLabel: "Arama ilerlemesi",
  closeSummary: "Arama özetini kapat",

  // One source's state.
  running: "Aranıyor…",
  failed: "Başarısız",
  failedWith: (detail: string) => `Başarısız: ${detail}`,
  skipped: "Atlandı",
  skippedWith: (detail: string) => `Atlandı: ${detail}`,
  didNotFinish: "Bitmedi",
  cancelled: "iptal edildi",
  outOfTime: "süre doldu",
  stopped: (why: string) => `Durdu, ${why}`,
  stoppedMissed: (why: string, n: number) => `Durdu, ${why}: ${formatCount(n)} cihaza ulaşılamadı`,
  quickCatalog: (done: number, left: number) =>
    `${formatCount(done)} cihaz kontrol edildi; kalan ${formatCount(left)} cihaz açılınca kontrol edilir`,
  incomplete: "Eksik",
  incompleteFor: (n: number) => `${formatCount(n)} cihaz için eksik`,
  done: "Tamamlandı",
  doneFor: (n: number) => `Tamamlandı, ${formatCount(n)} cihaz`,
  doneNewestOnly: (n: number, newest: number) =>
    `Tamamlandı, ${formatCount(n)} cihaz; ${formatCount(newest)} cihazda yalnızca en yeni sonuçlar`,

  // The sentence once the search has ended.
  took: (duration: string) => `${duration} sürdü. `,
  searchFailed: "Arama başarısız oldu.",
  keptBefore: (n: number) => `Arama durmadan önce ${formatCount(n)} cihaz için sonuç geldi.`,
  noSource: "Hiçbir kaynağa sorulmadı: uygun kaynakların hepsi kapalı.",
  complete: "Her kaynak, sorulduğu her cihaz için tamamlandı.",
  completeQuickCatalog: (n: number) =>
    `Sık güncellenen cihazlar kontrol edildi. Microsoft Update Catalog'un yetişemediği ${formatCount(n)} cihaz, açılınca Catalog'da kontrol edilir.`,
  finishedNames: (names: string) => `${names} tamamlandı. `,
  shortNames: (names: string) => `${names} her cihaz için tamamlanmadı; bu yüzden bazı yanıtlar kesin değil.`,
  /** The last word of a list of names: "Dell, HP ve Lenovo". */
  and: "ve",

  // Sources.
  localFolder: "Seçtiğiniz bir klasör",
  kindNetwork: "Ağ üzerinden aranır",
  kindLinkOut: "Üretici sayfaları",
  kindLocal: "Bu bilgisayarda",
  purposeMetadata: "Arama verileri",
  purposeDownload: "İndirmeler",
  purposeLinkOut: "Üretici sayfası",

  // The privacy notice.
  noticeTitleAccepted: "Bir arama neler gönderir",
  noticeTitleFirst: "İlk aramadan önce",
  noticeLead:
    "Bir arama, açık olan kaynaklara cihazlarınız için daha yeni sürücü olup olmadığını sorar. Hiçbir şey indirmez veya kurmaz. Her kaynağın aldığı bilgiler şunlardır:",
  noticeEmpty: "Tüm kaynaklar kapalı; bu yüzden bir arama hiçbir şey sormaz. Ayarlar'da bir kaynak açın.",
  noticeFootBefore: "Herhangi bir kaynağı ",
  noticeFootLink: "Ayarlar",
  noticeFootAfter: "'dan kapatabilir, uygulamanın bağlanabileceği tüm adresleri de orada görebilirsiniz.",
  notNow: "Şimdi değil",
  saving: "Kaydediliyor…",
  acceptAndSearch: "Kabul et ve ara",
  accept: "Kabul et",
} as const;
