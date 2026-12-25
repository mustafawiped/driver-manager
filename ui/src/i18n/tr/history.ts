// Turkish text: the History view, its entries and the Log tab (lib/history.ts). See ./index.ts.

export const history = {
  // What an entry did.
  actionInstall: "Kuruldu",
  actionRollback: "Geri alındı",
  actionVendorInstall: "Üreticinin yükleyicisi çalıştırıldı",
  actionBackupDeleted: "Bir yedek silindi",
  actionRemove: "Sürücü kaldırıldı",
  actionReinstall: "Yeniden yüklendi",

  // Rollback availability, derived from later entries.
  onlyInstallRollsBack: "Yalnızca bir kurulum ya da kaldırma geri alınabilir.",
  rolledBackOn: (at: string) => `${at} tarihinde geri alındı.`,
  backupDeletedOn: (at: string) => `Yedeği ${at} tarihinde silindi.`,

  // The outcome written with an entry.
  outcomeDone: "Tamamlandı",
  outcomeSucceeded: "Başarılı",
  outcomeDryRun: "Deneme",
  outcomeBlocked: "Engellendi",
  outcomeFailed: "Başarısız",
  outcomeSkipped: "Atlandı",
  outcomeCancelled: "İptal edildi",

  // The Log tab's filters.
  latestJob: "Son işlem",
  jobChoice: (at: string, action: string, device: string) => `${at}: ${action}, ${device}`,
  levelInfo: "Bilgi",
  levelWarning: "Uyarı",
  levelError: "Hata",
  filterAll: "Tümü",
  filterWarn: "Uyarılar ve hatalar",
  filterError: "Hatalar",

  // System Protection.
  restoreNewest: (at: string) => `En yeni geri yükleme noktası ${at} tarihli.`,
  restoreOn: "Açık",
  restoreOff: "Kapalı",
  restoreOffNote:
    "Windows geri yükleme noktası oluşturamaz. Uygulama Sistem Koruması'nı hiçbir zaman açmaz; siz Sistem Özellikleri > Sistem Koruması'ndan açabilirsiniz.",
  restoreUnknownNote: "Uygulama yönetici hakları olmadan bunu bilemez; yardımcı program denediğinde öğrenir.",
  restorePoints: "Geri yükleme noktaları",

  // The view.
  title: "Geçmiş",
  sub: "Bu uygulamanın yaptığı her sürücü değişikliği ve bu sırada günlüğe yazdıkları.",
  tabChanges: "Değişiklikler",
  tabLog: "Günlük",
  systemProtection: "Sistem Koruması",
  reading: "Okunuyor…",
  restoreReadError: "Geri yükleme noktası durumu okunamadı.",
  changes: "Değişiklikler",
  readingHistory: "Geçmiş okunuyor…",
  historyReadError: "Geçmiş okunamadı.",
  empty: "Bu uygulama henüz hiçbir sürücüyü kurmadı ya da geri almadı.",
  lead: "En yenisi üstte. Geçmiş hiçbir zaman yeniden yazılmaz: bir geri alma ya da silinen bir yedek kendi başına bir kayıttır.",

  // The Log tab.
  job: "İşlem",
  everyJob: "Tüm işlemler",
  device: "Cihaz",
  everyDevice: "Tüm cihazlar",
  show: "Göster",
  logLead:
    "Uygulamanın ve yardımcı programın günlükleri, en yenisi üstte. İçlerindeki cihaz kimlikleri kısaltılır, böylece hiçbir seri numarası görünmez.",
  readingLog: "Günlük okunuyor…",
  logReadError: "Günlük okunamadı.",
  noRecords: "Günlükte bu seçim için kayıt yok.",
  noRecordsAtLevel: "Bu düzeyde kayıt yok. Geri kalanını görmek için “Tümü”nü seçin.",
  logRecords: "Günlük kayıtları",
  showOlder: "Daha eski kayıtları göster",
  openLogsFolder: "Günlük klasörünü aç",
  folderError: (message: string) => `Klasör açılamadı. ${message}`,

  // One entry.
  before: "Önce",
  after: "Sonra",
  noDriver: "Sürücü yok",
  notRecorded: "Kaydedilmedi",
  undid: "Geri alınan",
  backupOf: "Yedeği alınan",
  revertedOn: (action: string, at: string) => `${action}, ${at}`,
  source: "Kaynak",
  driverStoreName: "Driver Store (sürücü deposu) adı",
  restorePoint: "Geri yükleme noktası",
  why: "Neden",
  rollback: "Geri alma",
  available: "Kullanılabilir",
  backup: "Yedek",
  deleted: "Silindi",
  rollbackTitle: "Geri almayı planlar ve onayınız için gösterir",
  rollbackButton: "Geri al",
  deleteBackupTitle: "Önceki sürücünün kaydedilmiş kopyasını onayınızdan sonra siler",
  deleteBackupButton: "Yedeği sil",
  showLog: "Günlüğü göster",
} as const;
