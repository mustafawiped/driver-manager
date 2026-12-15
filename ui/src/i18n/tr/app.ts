// Turkish text: the app frame (header, banners, pane names, announcements, why an action
// waits). See ./index.ts.
import { common } from "./common";

export const app = {
  // Pane names (the detail pane's accessible label).
  paneSettings: "Ayarlar",
  paneHistory: "Geçmiş",
  paneJob: "İşlem durumu",
  paneOverview: common.thisPc,
  paneDevice: "Cihaz ayrıntıları",
  /** Stands in for the name of a device a deeper search is for, when it left the list. */
  aDevice: "bir cihaz",

  // Screen-reader announcements.
  searchStarted: "Arama başladı.",
  deeperStarted: "Daha derin arama başladı.",
  searchStopped: "Arama durdu.",
  checkStarted: "Denetim başladı.",
  jobStarted: "İşlem başladı.",

  // Why an action cannot run now (disabled controls' tooltips).
  readOnlySearch: "Bu bilgisayar x64 değil; bu yüzden uygulama yalnızca envanteri gösterir.",
  readOnlyChanges: "Bu bilgisayar x64 değil; bu yüzden uygulama hiçbir şeyi değiştirmez.",
  afterScan: "Başarılı bir taramadan sonra kullanılabilir.",
  catalogOff: "Daha derin aramak için Ayarlar'da Microsoft Update Catalog'u açın.",
  catalogChecking: "Bir cihaz Microsoft Update Catalog'da kontrol ediliyor.",

  /** Accepting the privacy notice when the settings could not be read. */
  settingsUnread: "Ayarlar okunamadı, bu yüzden yanıtınız kaydedilemiyor. Biraz sonra yeniden deneyin.",
  /** The IPC bridge itself failed (not an error from the backend). */
  requestFailed: "Uygulama bu isteği tamamlayamadı.",

  // Banners.
  managed: "Bu bilgisayardaki sürücü güncellemelerini kuruluşunuz yönetiyor. Bu uygulama yalnızca bulduklarını bildirir.",
  readOnly: "Bu bilgisayar x64 değil. Uygulama salt okunur çalışır ve yalnızca envanteri gösterir.",
  linkFailed: (message: string) => `Sayfa açılamadı. ${message}`,

  // Header.
  overviewTitle: "Bu bilgisayarın genel görünümünü göster",
  history: "Geçmiş",
  historyTitle: "Tüm sürücü değişiklikleri, geri alma ve günlük",
  settings: "Ayarlar",
  settingsTitle: "Kaynaklar, gizlilik, kurulumlar, izin listesi ve günlükler",
  scanning: "Taranıyor…",
  scanAgain: "Yeniden tara",
  searching: "Aranıyor…",
  quickCheck: "Hızlı kontrol",
  quickCheckTitle:
    "Yalnızca sık güncellenen cihazlara bakar (ekran kartı, ses, ağ, Bluetooth, kamera, üretici sistem sürücüleri); en çok 5 dakika. Microsoft Update Catalog'un yetişemediği cihazlar açılınca kontrol edilir. Hiçbir şey indirilmez veya kurulmaz.",
  detailedCheck: "Detaylı kontrol",
  detailedCheckTitle:
    "Her cihaza, Windows'un genel sürücüsünü kullananlara da bakar; bugün ya da dün kontrol edilenleri (sık güncellenenler dışında) yeniden sormaz. Süre sınırı yoktur; her kaynak bitene ya da siz durdurana kadar sürer. Hiçbir şey indirilmez veya kurulmaz.",
} as const;
