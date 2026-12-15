// Turkish text: the device list, its filter, summary and rows, and the small shared parts
// (copy buttons, ID lists, "Bildirilmedi"). See ./index.ts.
import { formatCount } from "../locale";

export const devices = {
  // The list pane.
  heading: "Cihazlar",
  scanAgain: "Yeniden tara",
  reading: "Cihazlar Windows'tan okunuyor…",
  noneReported: "Windows hiç cihaz bildirmedi.",
  onlyHidden: "Windows yalnızca gizli cihazlar bildirdi.",
  noMatch: (query: string) => `“${query}” ile eşleşen cihaz yok.`,
  clearFilter: "Filtreyi temizle",
  showDisconnected: "Bağlı olmayan cihazları göster",
  showHidden: "Gizli cihazları göster",
  showLeftOut: "Arama dışı cihazları göster",
  selected: (n: number) => `${formatCount(n)} seçili`,
  clearSelection: "Temizle",
  selectable: (n: number) => `${formatCount(n)} cihaz için kurulabilir güncelleme var`,
  selectAll: (n: number) => `Tümünü seç (${formatCount(n)})`,
  selectAllTitle: "Kurulabilir güncellemesi olan her cihazın en iyi adayını seçer",
  installSelected: "Seçilenleri kur",
  installSelectedTitle: "Kurulumu planlar ve onayınız için gösterir",

  // The filter field.
  filterLabel: "Cihazları filtrele",
  filterNoMatch: "Eşleşen cihaz yok.",
  filterMatches: (shown: number, total: number) => `${formatCount(total)} cihazdan eşleşen: ${formatCount(shown)}.`,
  filterCount: (shown: number, total: number) => `${formatCount(shown)} / ${formatCount(total)}`,
  filterKey: "Filtrelemek için / tuşuna basın",

  // Groups and rows.
  groupCount: " cihaz",
  otherDevices: "Diğer cihazlar",
  noDriverInstalled: "Sürücü kurulu değil",
  builtInClassDriver: "Yerleşik sınıf sürücüsü",
  basicDisplayDriver: "Temel görüntü sürücüsü",
  selectUpdate: (name: string) => `${name} için güncellemeyi seç`,

  // The inventory summary.
  showOnlyThese: "Yalnızca bu cihazları göster",
  summaryCount: (devices: number, classes: number) => `${formatCount(classes)} sınıfta ${formatCount(devices)} cihaz.`,
  summaryUpdates: (n: number) => `${formatCount(n)} cihaz için güncelleme var.`,
  summaryMissing: (n: number) => `${formatCount(n)} cihazın çalışan sürücüsü yok.`,
  summaryFailed: (n: number) => `${formatCount(n)} sürücü başlatılamadı.`,
  summaryThirdParty: (n: number) => `${formatCount(n)} cihaz üçüncü taraf sürücü kullanıyor.`,
  /** Filter text that lists the devices with a third-party driver (`status.originThirdParty`). */
  thirdPartyFilter: "Üçüncü taraf",
  summarySearching: "Güncellemeler aranıyor.",
  summaryNotChecked: (n: number) => `${formatCount(n)} cihaz denetlenmedi.`,
  summaryPartial: (n: number) => `${formatCount(n)} cihaz yalnızca kısmen denetlendi.`,
  summaryCatalogPending: (n: number) =>
    `${formatCount(n)} cihaza Microsoft Update Catalog'da henüz bakılmadı; birini açınca bakılır.`,
  noSearchYet: "Henüz güncelleme araması yapılmadı.",

  // Notes under a device's badge.
  noteRawMode: "Windows bu cihazı üst cihazının sürücüsüyle ham modda çalıştırır. Kurulacak bir şey yok.",
  noteInbox: "Windows ile gelen sürücüyle çalışır. Kurulacak bir şey yok.",
  noteToConfirm: "Olası bir güncelleme bulundu. Henüz doğrulanmadı.",
  noteTouchpad: (noDriverNeeded: string) =>
    `Sürücüsü bilgisayar üreticisinden gelebilen hassas dokunmatik yüzeyin parçası; bu yüzden “${noDriverNeeded}” olarak işaretlenmedi. Henüz güncelleme araması yapılmadı.`,
  noteFirmware: "Bellenim yalnızca bilgi için listelenir. Bu uygulama bellenimi hiçbir zaman güncellemez.",
  noteSoftware: "Yazılım bileşenleri listelenir ama güncellenmez.",

  // Shared small parts.
  none: "Yok",
  notReported: "Bildirilmedi",
  idsNone: "Windows hiçbir şey bildirmedi.",
  idMatched: "Kurulu sürücüyle eşleşti",
  copy: (what: string) => `Kopyala: ${what}`,
  copied: "Kopyalandı",
  copyFailed: "Kopyalanamadı",
} as const;
