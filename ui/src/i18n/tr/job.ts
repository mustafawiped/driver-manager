// Turkish text: a running or ended job (lib/job.ts, Progress, JobStrip). See ./index.ts.
import { formatCount, formatDecimal } from "../locale";

export const job = {
  // Each stage as a plain phrase.
  stage: {
    downloading: "İndiriliyor",
    verifying: "İndirilenin boyutu, karma değeri ve imzası denetleniyor",
    extracting: "Paket açılıyor",
    verifyingCatalog: "Sürücünün katalog imzası denetleniyor",
    ranking: "Windows'a sürücüyü nasıl sıraladığı soruluyor",
    awaitingElevation: "Windows isteminde izniniz bekleniyor",
    staging: "Yardımcı program paketi kopyalıyor ve yeniden denetliyor",
    creatingRestorePoint: "Geri yükleme noktası oluşturuluyor",
    backingUp: "Geçerli sürücü kaydediliyor",
    installing: "Kuruluyor",
    finalizing: "Tamamlanıyor",
  },
  // "installing", for a removal and a reinstall.
  stageRemoving: "Kaldırılıyor",
  stageReinstalling: "Yeniden yükleniyor",
  stageNoteElevation:
    "Windows, uygulamanın yardımcı programının değişiklik yapıp yapamayacağını sorar. Ardından yardımcı program değişiklikleri kendi penceresinde gösterir. Orada da onaylayana kadar hiçbir şey değişmez.",
  stageNoteStaging: "Sırada yardımcı programın kendi onayı var. Orada vazgeçerseniz hiçbir şey değişmez.",

  // Outcomes.
  usesNewDriver: (n: number) => `${formatCount(n)} cihaz artık yeni sürücüyü kullanıyor.`,
  alsoMoved: (n: number) => `Windows ${formatCount(n)} cihazı daha bu sürücüye geçirdi.`,
  otherChanged: (n: number) => `${formatCount(n)} cihaz daha değişti.`,
  wouldAlsoUpdate: (n: number) => `Ayrıca ${formatCount(n)} cihazı daha güncellerdi.`,
  checkDetail: (verdict: string, signature: string) => `${verdict}. İmza: ${signature}.`,
  outcomeBackupDeleted: "Yedek silindi",
  outcomeInstalled: "Kuruldu",
  outcomeRolledBack: "Geri alındı",
  outcomeRemoved: "Kaldırıldı",
  outcomeReinstalled: "Yeniden yüklendi",
  outcomeCheckPassed: "Denetim geçti",
  outcomeCheckedNoUpdate: "Denetlendi: güncelleme değil",
  outcomeBlocked: "Engellendi",
  outcomeFailed: "Başarısız",
  outcomeSkipped: "Atlandı",
  outcomeCancelled: "İptal edildi",
  cancelledDetail: "Bu öğe için hiçbir şey değişmedi.",
  /** "2 kuruldu": an outcome label, counted. */
  counted: (n: number, label: string) => `${formatCount(n)} ${label}`,
  notDoneCount: (n: number) => `${formatCount(n)} yapılmadı`,

  // The view's title.
  titleChecking: (n: number) => `${formatCount(n)} sürücü denetleniyor`,
  titleCheckEnded: "Denetim bitti",
  titleInstalling: (n: number) => `${formatCount(n)} sürücü kuruluyor`,
  titleInstallEnded: "Kurulum bitti",
  titleRollingBack: "Geri alınıyor",
  titleRollbackEnded: "Geri alma bitti",
  titleDeletingBackup: "Yedek siliniyor",
  titleDeleteEnded: "Yedek silme bitti",
  titleRemoving: "Sürücü kaldırılıyor",
  titleRemoveEnded: "Kaldırma bitti",
  titleReinstalling: "Sürücü yeniden yükleniyor",
  titleReinstallEnded: "Yeniden yükleme bitti",

  // The ending.
  stopped: "İşlem durdu.",
  restoreReused: (n: number) => `Windows yeni bir geri yükleme noktası oluşturmak yerine yakın tarihli #${n} numaralı noktayı korudu.`,
  restoreCreated: (n: number) => `Önce #${n} numaralı geri yükleme noktası oluşturuldu.`,
  nothingChanged: "Bu bilgisayarda hiçbir şey değişmedi.",

  // Job-wide failures.
  failElevationDenied: "Windows değişiklik yapma izni alamadı, bu yüzden hiçbir şey değişmedi.",
  failCancelled: "İşlem, aşağıda listelenmeyen herhangi bir şey değişmeden önce iptal edildi.",
  failPlanChanged:
    "Plan gösterildikten sonra bir şey değişti, bu yüzden uygulama hiçbir şeyi değiştirmeden durdu. Güncel değişiklikleri görmek için yeniden planlayın.",
  failBusy: "Başka bir işlem çalışıyor. Bittiğinde yeniden deneyin.",
  failRestoreDisabled:
    "Windows geri yükleme noktası oluşturamadı ve geri yükleme noktası olmadan devam etmeye izin vermediniz, bu yüzden hiçbir şey değişmedi.",
  failRestoreFailed:
    "Geri yükleme noktası oluşturulamadı ve geri yükleme noktası olmadan devam etmeye izin vermediniz, bu yüzden hiçbir şey değişmedi.",

  // Sizes: "12,4 MB / 48,0 MB".
  bytesOf: (done: string, total: string) => `${done} / ${total}`,
  bytes: (n: number) => `${formatCount(n)} B`,
  kilobytes: (n: number) => `${formatCount(n)} KB`,
  megabytes: (n: number) => `${formatDecimal(n, 1)} MB`,
  gigabytes: (n: number) => `${formatDecimal(n, 2)} GB`,

  // The Progress view.
  paneLabel: "İşlem durumu",
  subDryRun: "Deneme: paketler indirilir ve denetlenir. Bu bilgisayarda hiçbir şey değişmez.",
  subRunning: "İşlem sırasında Windows'un izin istemi ve yardımcı programın kendi penceresi açılır.",
  subEnded: "İşlem bitti.",
  took: (duration: string) => `İşlem ${duration} sürdü.`,
  cancellingNote: "İptal ediliyor… İşlem bir sonraki değişiklikten önce durur.",
  starting: "Başlatılıyor…",
  working: "Çalışıyor…",
  cancelFailed: "İptal isteği işleme ulaşmadı. Yeniden deneyin.",
  cancelTitle: "Bu bilgisayarı değiştiren bir sonraki adımdan önce durdurur",
  cancelling: "İptal ediliyor…",
  cancel: "İptal et",
  planAgain: "Yeniden planla",
  showHistory: "Geçmişi göster",
  restart: "Tamamlamak için Windows'u yeniden başlatın. Uygulama onu sizin yerinize hiçbir zaman yeniden başlatmaz.",
  itemsOne: "Öğe",
  items: (n: number) => `Öğeler (${formatCount(n)})`,
  messages: "İletiler",
  noMessagesYet: "Henüz ileti yok.",
  noMessages: "İşlem hiç ileti göndermedi.",
  levelWarning: "Uyarı",
  levelError: "Hata",
  logFoot: "Tüm iletiler Geçmiş'in Günlük sekmesinde de bulunur.",
  itemNotDone: "Yapılmadı",
  itemWaiting: "Bekliyor",
  itemFinal: "Bir güvenlik denetimi bunu reddetti. Bu karar geçersiz kılınamaz.",
  downloadOf: (title: string) => `${title} indirmesi`,

  // The strip under the header.
  stripWorking: "Çalışıyor",
  stripDetail: (stage: string, done: number, total: number) =>
    `${stage}. ${formatCount(done)} / ${formatCount(total)} tamamlandı.`,
  stripLabel: "Kurulum işlemi",
  showProgress: "İlerlemeyi göster",
  closeSummary: "İşlem özetini kapat",
} as const;
