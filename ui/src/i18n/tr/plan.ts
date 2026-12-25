// Turkish text: install plans and the confirmation dialog (lib/plan.ts, ConfirmPlan). See ./index.ts.
import { formatCount } from "../locale";

export const plan = {
  // Risks: the fallback label, and one sentence under each risk's checkbox.
  riskFallback: "Belgelenmemiş bir kaynaktan",
  riskText: {
    bootCritical:
      "Windows'un başlaması için bu cihaz gerekir. Yeni sürücü çalışmazsa Windows başlamayabilir; o zaman geri yükleme noktasına ya da Windows'un kurtarma seçeneklerine başvurmanız gerekir.",
    displayFlicker: "Görüntü sürücüsü kurulurken ekran birkaç saniye kararabilir ya da titreyebilir.",
    networkDrop: "Ağ sürücüsü kurulurken ağ bağlantısı kısa bir süre kesilir.",
    affectsOtherDevices: "Bu, seçmediğiniz cihazları da değiştirir. Bunlar “Ayrıca değişenler” altında listelenir.",
    rebootLikely:
      "Tamamlamak için büyük olasılıkla Windows'u yeniden başlatmanız gerekecek. Uygulama Windows'u hiçbir zaman kendisi yeniden başlatmaz.",
    fragileSource:
      "Ayrıntıları, haber vermeden değişebilen belgelenmemiş bir kaynaktan geliyor. Paket yine de herhangi bir şey kurulmadan önce doğrulanır.",
    runsVendorCode: "Üreticinin kendi programı bu bilgisayarda görünür şekilde çalışır: bir paket açıcı ya da bir yükleyici.",
    attestationSigned: "Microsoft bunu uyumluluk testlerini çalıştırmadan imzaladı (attestation imzası).",
    notOfferedByWindowsUpdate:
      "Yalnızca Microsoft Update Catalog'da bulundu. Windows Update bunu bu bilgisayara sunmuyor ve Catalog paketleri başka üreticilerin bilgisayarları için olabilir.",
    replacesOemDriver: "Bir yonga üreticisinin genel sürücüsü, bilgisayarınızın üreticisinin sağladığı sürücünün yerini alır.",
    madeForOtherMaker: "Catalog, ne bilgisayarınızın ne de yonganın üreticisi olan bir şirketin adını veriyor.",
    noOtherDriver:
      "Windows'ta en az bir cihaz için başka uygun sürücü yok. O cihaz, yeni bir sürücü kurulana ya da bu değişiklik Geçmiş'ten geri alınana kadar çalışmaz.",
    mayLoseInput:
      "Klavyeniz, fareniz ya da dokunmatik yüzeyiniz bu cihaza bağlı olabilir. Çalışmazlarsa değişikliği geri almak için başka bir giriş aygıtı gerekir.",
    mayLoseNetwork:
      "Yerine geçecek sürücü çalışmazsa internet bağlantınız gider ve yeni sürücü indirilemez. Yedekten geri almak internet gerektirmez.",
  },

  // Restore point.
  restoreDryTitle: "Geri yükleme noktası yok",
  restoreDryText: "Deneme hiçbir şeyi değiştirmez, bu yüzden geri yükleme noktası oluşturulmaz.",
  restoreCreateTitle: "Önce bir geri yükleme noktası oluşturulur",
  restoreCreateText: "İlk değişiklikten önce Windows, geri dönebileceğiniz bir geri yükleme noktası oluşturur.",
  restoreDisabledTitle: "Sistem Koruması kapalı",
  restoreDisabledText:
    "Sistem sürücüsünde Sistem Koruması kapalı olduğu için (Windows 11'de varsayılan) Windows geri yükleme noktası oluşturamaz. Uygulama onu hiçbir zaman açmaz. Siz Sistem Özellikleri > Sistem Koruması'ndan açıp yeniden planlayabilirsiniz.",
  restoreDisabledConsent: "Yeni bir geri yükleme noktası olmadan devam et",
  restoreReuseTitle: "Windows yakın tarihli bir geri yükleme noktasını yeniden kullanabilir",
  restoreReuseText: (since: string) =>
    `Windows ${since} tarihinde bir geri yükleme noktası oluşturdu ve günde en fazla bir tane oluşturur; bu yüzden yenisini oluşturmak yerine onu koruyabilir.`,
  restoreReuseConsent: "Windows yeni bir geri yükleme noktası oluşturmazsa da devam et",
  restoreUnknownTitle: "Geri yükleme noktası henüz bilinmiyor",
  restoreUnknownText:
    "Uygulama, Windows'un geri yükleme noktası oluşturup oluşturamayacağını bilemiyor; yardımcı program bunu denediğinde öğrenir. Oluşturamazsa, burada izin vermediğiniz sürece hiçbir şey değişmez.",
  restoreUnknownConsent: "Windows yeni bir geri yükleme noktası oluşturamazsa da devam et",
  restoreNotNeededTitle: "Geri yükleme noktası gerekmiyor",
  restoreNotNeededText: "Yedeği silmek hiçbir sürücüyü değiştirmez, bu yüzden geri yükleme noktası oluşturulmaz.",

  // Why the button is unavailable.
  blockerEmpty: "Planda yapılacak bir şey yok.",
  blockerRisksAndRestore: "Devam etmek için her riski ve geri yükleme noktası seçimini işaretleyin.",
  blockerRisk: "Devam etmek için yukarıdaki riski işaretleyin.",
  blockerRisks: "Devam etmek için yukarıdaki her riski işaretleyin.",
  blockerRestore: "Yeni bir geri yükleme noktası olmadan devam edilip edilmeyeceğini seçin.",

  // An item's kind, as its tag.
  kindInstall: "Kurulum",
  kindRollback: "Geri alma",
  kindDeleteBackup: "Yedek silme",
  kindRemove: "Kaldırma",
  kindReinstall: "Yeniden yükleme",

  // The dialog's title.
  titleCheckRollback: "Geri almayı denetle",
  titleCheckRemove: "Kaldırmayı denetle",
  titleCheckReinstall: "Yeniden yüklemeyi denetle",
  titleRemove: "Sürücüyü kaldır",
  titleReinstall: "Sürücüyü yeniden yükle",
  titleCheck: (n: number) => `${formatCount(n)} sürücüyü denetle`,
  titleInstall: (n: number) => `${formatCount(n)} sürücüyü kur`,
  titleRollback: (n: number) => `${formatCount(n)} sürücüyü geri al`,
  titleDeleteBackup: "Bir yedeği sil",
  titleDeleteBackups: (n: number) => `${formatCount(n)} yedeği sil`,
  titleMixed: (n: number) => `${formatCount(n)} değişiklik yap`,
  // Before the plan arrives.
  titleRollbackPending: "Bir sürücüyü geri al",
  titleCheckPending: "Sürücüleri denetle",
  titleInstallPending: "Sürücüleri kur",

  // The dialog's primary button.
  confirmCheck: "Denetimi çalıştır",
  confirmInstall: "Kur",
  confirmRollback: "Geri al",
  confirmDeleteBackup: "Yedeği sil",
  confirmDeleteBackups: "Yedekleri sil",
  confirmRemove: "Kaldır",
  confirmReinstall: "Yeniden yükle",
  confirmContinue: "Devam et",

  // The sentence under the title.
  leadDryRun:
    "Uygulama her paketi indirip doğrular ve Windows'a onu nasıl sıraladığını sorar. Bu bilgisayarda hiçbir şey değişmez ve Windows izin istemez.",
  leadDryRunShow:
    "Uygulama yalnızca nelerin değişeceğini gösterir. Bu bilgisayarda hiçbir şey değişmez ve Windows izin istemez.",
  leadNothingYet: "Henüz hiçbir şey değişmedi.",
  leadReview: "Aşağıdaki değişiklikleri gözden geçirin.",
  leadElevation:
    "Bundan sonra Windows yönetici izni ister, ardından uygulamanın yardımcı programı aynı değişiklikleri kendi penceresinde gösterir. Orada da onaylayana kadar hiçbir şey değişmez.",

  // How an item installs.
  methodExtracted: "Üreticinin paketi önce üreticinin kendi paket açıcısıyla açılır.",
  methodVendorInstaller: "Üreticinin yükleyicisi kendi pencereleriyle, görünür şekilde çalışır.",
  methodLocal: "Bu bilgisayarda zaten bulunan bir kopyadan.",

  // What to know before a removal or a reinstall.
  removeNote:
    "Önce sürücünün yedeği alınır; Geçmiş'ten geri dönebilirsiniz. Windows Update bu sürücüyü daha sonra kendiliğinden yeniden kurabilir.",
  reinstallNote: "Sürüm değişmez ve hiçbir şey indirilmez. Cihaz kısa bir süre çalışmayabilir.",

  // An item's device lists.
  devicesFor: "Hedef",
  devicesDevice: "Cihaz",
  devicesBackupOf: "Yedeği alınan",
  alsoChanges: "Ayrıca değişenler",
  alsoChangesSamePackage: "Aynı paketi kullandıkları için ayrıca değişenler",

  // The dialog.
  planning: "Planlanıyor…",
  asking: "Uygulamaya nelerin değişeceği soruluyor…",
  dryRunInstall: "Deneme: yalnızca indir ve denetle, hiçbir şeyi değiştirme",
  dryRunOther: "Deneme: yalnızca denetle, hiçbir şeyi değiştirme",
  lockedNote: "Bu adayın kurulabilmesi için önce paketinin denetlenmesi gerekiyor, bu yüzden deneme olarak çalışır.",
  planError: (message: string) => `Uygulama bir plan oluşturamadı. ${message}`,
  nothingToChange: "Değiştirilecek bir şey yok.",
  wouldInvolve: "Gerçek işlemde olacaklar",
  tickEach: "Devam etmeden önce her birini işaretleyin",
  restoreSection: "Geri yükleme noktası",
  consentRequired: "Devam etmek için gerekli. Yardımcı programın kendi penceresi bu seçimi yeniden gösterir.",
  consentOptional:
    "İsteğe bağlı. Bu seçilmezse ve geri yükleme noktası oluşturulamazsa yardımcı program herhangi bir değişiklikten önce durur.",
  restartMay: "Tamamlamak için yeniden başlatma gerekebilir. Uygulama Windows'u hiçbir zaman kendisi yeniden başlatmaz.",
  backedUpDriver: "Yedeklenen sürücü",
  notRecorded: "Kaydedilmedi",
  installedNow: "Şu an kurulu",
  noDriverInstalled: "Kurulu sürücü yok",
  returnsTo: "Dönülecek sürücü",
  installs: "Kurulacak sürücü",
  removes: "Kaldırılacak sürücü",
  replacedBy: "Yerine geçecek sürücü",
  noOtherDriver: "Başka uygun sürücü yok",
  sameDriver: "Yeniden yüklenecek sürücü",
} as const;
