// Turkish text: the "Bu bilgisayar" overview and the PC labels in lib/system.ts. See ./index.ts.
import { formatCount } from "../locale";

export const overview = {
  readingDevices: "Cihazlar Windows'tan okunuyor…",
  noSystem: "Windows bu bilgisayarın ayrıntılarını bildirmedi.",
  alsoReportedAs: "Şu adla da bildirildi: ",

  // Sections and their rows.
  system: "Sistem",
  board: "Anakart",
  firmware: "Ürün yazılımı",
  windows: "Windows",
  policy: "İlke",
  manufacturer: "Üretici",
  productName: "Ürün adı",
  version: "Sürüm",
  sku: "SKU",
  family: "Aile",
  formFactor: "Biçim",
  product: "Ürün",
  biosVersion: "BIOS sürümü",
  releaseDate: "Yayın tarihi",
  displayVersion: "Görünen sürüm",
  nativeArch: "Yerel mimari",
  processArch: "İşlem mimarisi",
  memoryIntegrity: "Bellek bütünlüğü",

  // Form factors.
  desktop: "Masaüstü",
  portable: "Taşınabilir",
  allInOne: "Hepsi bir arada",
  server: "Sunucu",

  // The Policy section. Labels fit the 200px label column on one line.
  managed: "Kuruluşunuz yönetiyor",
  wuDrivers: "Windows Update sürücüleri",
  wsusServer: "WSUS sunucusu",
  wuOnline: "Çevrimiçi Windows Update",
  driversFrom: "Sürücü güncelleme kaynağı",
  searchOrder: "Sürücü arama sırası",
  installRestrictions: "Cihaz kurulum kısıtlamaları",
  attestationSigned: "Attestation imzalı paketler",
  notSet: "Ayarlanmadı",
  set: "Ayarlandı",
  allowed: "İzinli",
  notAllowed: "İzin verilmiyor",
  excluded: "Hariç tutuldu",
  blocked: "Engellendi",
  adminOnly: "Salt okunur. Yalnızca bir yönetici değiştirebilir.",
  // The "Specify search order for device driver source locations" policy value.
  orderNever: "Windows Update hiç aranmaz",
  orderAlways: "Windows Update her zaman aranır",
  orderIfNeeded: "Windows Update yalnızca gerekirse aranır",
  orderValue: (value: number) => `Değer ${value}`,

  // The last search's report.
  lastSearch: "Son arama",
  lastSearchFor: (device: string) => `Son arama: ${device}`,
  noReport: "Rapor yok: arama, bu kaynak bitmeden sona erdi.",
  devices: "Cihazlar",
  results: "Sonuçlar",
  resultsFound: (results: number, candidates: number) =>
    `${formatCount(results)} sonuç bulundu, elemeden sonra ${formatCount(candidates)} aday kaldı`,
  catalogQueries: "Catalog sorguları",
  queriesSent: (n: number) => `${formatCount(n)} gönderildi`,
  queriesCached: (n: number) => `, ${formatCount(n)} tanesi önbellekten yanıtlandı`,
  queriesCapped: (n: number) => `, ${formatCount(n)} tanesi ${formatCount(1000)} satırla sınırlandı`,
  time: "Süre",
  dataAsOf: "Veri tarihi",
  notReported: "Bildirilmedi",
  wentBack: "Bu kaynağın daha önce verdiği verilerden daha eski. Sonuçlar kaynağın verdiği gibi gösteriliyor.",
  asked: (n: number) => `${formatCount(n)} cihaza soruldu`,
  allComplete: "tümü tamamlandı",
  newestOnly: (n: number) =>
    `${formatCount(n)} cihazda Catalog'un ${formatCount(1000)} sonuç sınırı aşıldı; en yeni sonuçlar incelendi`,
  countComplete: "tamamlandı",
  countIncomplete: "eksik",
  countFailed: "başarısız",
  countNotReached: "ulaşılamadı",
  countCheckedWhenOpened: "açılınca kontrol edilecek",
} as const;
