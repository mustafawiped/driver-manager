// Turkish text: a device's driver search results, the verdicts, trust tiers, risks and the
// reasons no driver is offered (lib/search.ts, components/SearchResults.tsx). See ./index.ts.
import { formatCount, formatDecimal } from "../locale";

export const results = {
  // How far the search got for a device (D37).
  check: {
    notSearchedDetail: "Henüz güncelleme araması yapılmadı.",
    notCheckedYet: "Henüz denetlenmedi",
    notCheckedYetDetail: "Arama bu cihaza henüz ulaşmadı.",
    catalogPendingDetail:
      "Hızlı kontrolde Microsoft Update Catalog bu cihaza yetişemedi; cihazı açınca yalnızca Catalog'da kontrol edilir.",
    leftOut: "Arama dışı",
    leftOutDetail:
      "Aramanın dışında bırakıldı: sürücü gerektirmiyor, bir yazılım cihazı ya da açık kaynakların hiçbiri onu kapsamıyor.",
    leftOutWhy: {
      root: "Windows'un kendi oluşturduğu sanal bir cihaz; üreticiden sürücüsü olmaz.",
      software: "Windows'un oluşturduğu bir yazılım cihazı; sürücüsü Windows ile gelir ve güncellemesi Windows Update'ten gelir.",
      hid: "Klavye, fare, dokunmatik yüzey gibi bir giriş (HID) cihazı; Windows'un kendi sürücüsü yeterlidir, üreticiler ayrı sürücü yayımlamaz.",
      noDriverNeeded: "Bu cihaz sürücü gerektirmiyor; Windows onu sürücüsüz çalıştırır.",
      noSource: "Açık kaynakların hiçbiri bu cihazı kapsamıyor. Kapalı kaynakları Ayarlar'dan açabilirsiniz.",
    },
    partial: "Kısmen denetlendi",
    partialDetail: "Bu cihaz için her kaynak işini bitirmedi; bu yüzden bu kesin bir yanıt değil.",
    completeDetail: "Bu cihaz için planlanan her kaynak işini bitirdi.",
  },

  windowsUpdateOnly: "Windows Update üzerinden alınabilir",
  windowsUpdateInstruction: "Herkese açık bir indirme bağlantısı yok. Ayarlar > Windows Update'ten kurun.",
  windowsUpdateOptionalInstruction:
    "Herkese açık bir indirme bağlantısı yok. Ayarlar > Windows Update > Gelişmiş seçenekler > İsteğe bağlı güncelleştirmeler'den kurun.",
  optionalUpdate: "Windows Update'ten isteğe bağlı güncelleme",

  verdict: {
    fillsMissing: "Eksik sürücüyü tamamlar",
    betterRank: "Kurulu sürücüden daha iyi derecede",
    newer: "Kurulu sürücüden daha yeni",
    needsPackage: "Olası güncelleme, doğrulanacak",
    same: "Kurulu sürücüyle aynı",
    older: "Kurulu sürücüden daha eski",
    lowerRank: "Windows kurulu sürücüyü korur",
    notApplicable: "Bu cihaz için geçerli değil",
  },

  certainty: {
    definitive: "Derecesini bu bilgisayarda Windows belirledi.",
    checked: "Bu bilgisayarda denetlendi: indirilen paketin derecesini Windows belirledi.",
    estimate: "Kaynağın verilerinden tahmin edildi; paket denetlenince doğrulanacak.",
    pending: "Kaynağın verileri bunu söylemiyor. Paketi denetlemek gösterecek.",
  },

  trust: {
    officialApi: "Resmî hizmet",
    officialCatalog: "Resmî katalog",
    fragileScrape: "Belgelenmemiş bir kaynaktan",
    linkOnly: "Üreticinin sayfasına bağlantı",
    localCopy: "Bu bilgisayarda zaten var",
  },

  risk: {
    bootCritical: "Windows'un açılması için gerekli",
    displayFlicker: "Ekran titreyebilir",
    networkDrop: "Ağ bağlantısı kısa süre kesilir",
    affectsOtherDevices: "Başka cihazları da günceller",
    rebootLikely: "Büyük olasılıkla yeniden başlatma gerekir",
    runsVendorCode: "Üreticinin kurulum programını çalıştırır",
    attestationSigned: "Attestation imzalı",
    notOfferedByWindowsUpdate: "Windows Update sunmuyor",
    replacesOemDriver: "Bilgisayar üreticisinin sürücüsünün yerine geçer",
    builtForOlderWindows: "Eski Windows için yapılmış",
    possiblyWithdrawn: "Geri çekilmiş olabilir",
    madeForOtherMaker: "Büyük olasılıkla başka bir üreticinin bilgisayarları için yapılmış",
    noOtherDriver: "Cihaz sürücüsüz kalır",
    mayLoseInput: "Klavye ya da fare çalışmayabilir",
    mayLoseNetwork: "Ağ bağlantısı gidebilir",
  },

  olderWindows:
    "Windows 7/8.1 için yapılmış, Microsoft tarafından imzalanmış. Windows Update bunu bu Windows sürümü için sunmuyor.",
  possiblyWithdrawn:
    "Windows Update bu sürücüyü daha önce sunuyordu, artık sunmuyor; Microsoft geri çekmiş olabilir.",

  osLabel: {
    current: "Windows 10 veya 11",
    smode: "S modunda Windows 10 veya 11",
    legacy81: "Windows 8.1",
    legacy7: "Windows 7 veya 8",
    preVista: "Windows XP veya daha eski",
    excluded: "Uygulamanın hiç sunmadığı bir yayın",
  },

  notApplicable: {
    infClass: "Bir üretici yazılımı (firmware), uzantı ya da yazılım bileşeni paketi; bu uygulama bunları kurmaz.",
    architecture: "x64 için derlenmemiş.",
    osLabel: "Yalnızca bu uygulamanın hiç sunmadığı Windows sürümleri için yayımlanmış.",
    detailsGate: "Catalog ayrıntıları bu cihazın kimliklerini listelemiyor ya da dilleri uymuyor.",
    noMatch: "Windows paketle bu cihaz arasında eşleşme bulamadı.",
    noX64Package: "Pakette x64 sürücüsü yok.",
    noX64Binary: "Paketteki bir sürücü dosyası x64 kodu değil.",
    osExcluded: "Paket bu Windows sürümünü dışarıda bırakıyor.",
    driverModelRemoved: "Windows'un artık desteklemediği bir sürücü modeli kullanıyor.",
    packageDefective: "Paket kusurlu.",
  },

  // Why no driver is offered (D30).
  noDriver: {
    inboxIsBest: "Bulunanların en iyisi Windows ile gelen sürücü.",
    noX64Package: "Bulunan paketlerin hiçbirinde x64 sürücüsü yok.",
    osExcluded: "Bulunan her paket bu Windows sürümünü dışarıda bırakıyor.",
    driverModelRemoved: "Bulunan paketler Windows'un artık desteklemediği bir sürücü modeli kullanıyor.",
    signatureNotAccepted: "Bulunan paketlerin hiçbirinde bu uygulamanın kabul ettiği bir imza yok.",
    blockedVulnerable: "Bulunan paketler, güvenlik açığı bilinen sürücüler.",
    blockedHvci: "Bulunan paketler bellek bütünlüğü açıkken yüklenmez.",
    managedByPolicy: "Bu bilgisayarda sürücü güncellemelerini kuruluşunuz yönetiyor.",
    oemTargetedOnly: "Bulunan paketler büyük olasılıkla yalnızca başka bir üreticinin bilgisayarları için yapılmış.",
    vendorArchiveGone: "Üretici bu cihaz için artık sürücü yayımlamıyor.",
    noOfficialSource: "Bu uygulamanın kullandığı resmî kaynakların hiçbirinde bu cihaz için sürücü yok.",
    packageDefective: "Bulunan tek paket kusurlu.",
    unidentified: "Windows bu cihaz için kullanılabilir bir kimlik bildirmiyor; bu yüzden hiçbir kaynağa sorulamıyor.",
  },
  noDriverProvisional: {
    osExcluded: "Yalnızca bu uygulamanın hiç sunmadığı Windows sürümleri için etiketlenmiş paketler bulundu.",
  },
  officialOnly: "Bu uygulama yalnızca resmî kaynakları kullanır. Resmî olmayan indirme sitelerini kullanmaz.",

  screenStep: {
    infClass: "Paket türü",
    osLabel: "Windows sürümü etiketi",
    detailsGate: "Catalog ayrıntıları",
    architecture: "Mimari",
    possiblyWithdrawn: "Geri çekilmiş olabilir",
    olderWindows: "Eski Windows için yapılmış",
    rank: "Windows'un derecelendirmesi",
    package: "Paket denetimi",
    signature: "İmza",
    vulnerable: "Güvenlik açığı bilinen sürücü",
    memoryIntegrity: "Bellek bütünlüğü",
  },

  coverage: {
    complete: "Tamamlandı",
    partial: "Eksik",
    failed: "Başarısız",
    notReached: "Ulaşılmadı",
  },

  idLevel: {
    mostSpecific: "En ayrıntılı kimlik",
    withoutRevision: "Revizyonsuz",
    vendorDevice: "Üretici ve cihaz",
    printQueue: "Yazdırma kuyruğu",
  },

  stop: {
    cancelled: "Durduruldu: arama iptal edildi.",
    outOfTime: "Durduruldu: süre doldu.",
  },

  driverPolicy2026: "Sürücü ilkesi notu",
  driverPolicy2026Text:
    "Bir çekirdek sürücüsü içeriyorsa Windows'un 2026 sürücü ilkesi altında yüklenmeyi bırakabilir.",

  memoryIntegrityOn: "Açık",
  memoryIntegrityOff: "Kapalı",
  memoryIntegrityUnknownNote: "Windows açık olup olmadığını bildirmedi.",

  /** "13 Aralık 2026 14:02", as tr-TR writes a date and time. */
  dateTime: (date: string, time: string) => `${date} ${time}`,
  /** "41 sn", "2 dk 5 sn". */
  seconds: (s: number) => `${formatCount(s)} sn`,
  minutes: (m: number) => `${formatCount(m)} dk`,
  minutesSeconds: (m: number, s: number) => `${formatCount(m)} dk ${formatCount(s)} sn`,

  // The results section of the detail panel.
  title: "Sürücü araması",
  reading: "Sonuçlar okunuyor…",
  best: "En iyi aday",
  candidates: "Adaylar",
  otherCandidates: "Diğer adaylar",
  noOther: "Arama bu cihaz için başka sürücü bulmadı.",
  showOlder: (n: number) => `Eski Windows için yapılmış sürücüleri göster (${formatCount(n)})`,
  showAll: (n: number) => `Tüm adayları göster (${formatCount(n)})`,
  olderTitle: "Eski Windows için yapılmış",
  notOffered: "Sunulmayanlar",
  notOfferedLead: "Eksiksiz olsun diye listelendi; her birinin neden elendiği yanında yazıyor.",
  coverageTitle: "Her kaynağın kapsadığı",
  tooManyResults:
    "Catalog bu cihaz için 1000'den fazla sonuç veriyor; Windows sürümüne göre daraltınca da öyle ve fazlasını göstermiyor. Catalog en son güncellenen paketleri başta listeler: uygulama bunları inceledi, daha eski paketleri okuyamadı.",
  deeperText:
    "Daha derin arama, Microsoft Update Catalog'a bu cihazı her kimlik düzeyinde ve her Windows sürümü için sorar; normal aramanın durduğu yerin ötesine geçer. Daha uzun sürer.",
  deeper: "Daha derin ara",
  deeperRunning: "Daha derin aranıyor…",
  catalogChecking: "Microsoft Update Catalog'da kontrol ediliyor…",

  selected: "Kurulum için seçildi",
  notes: "Notlar",
  source: "Kaynak",
  provider: "Sağlayıcı",
  version: "Sürüm",
  date: "Tarih",
  signature: "İmza",
  matchedId: "Eşleşen kimlik",
  catalogLabel: "Catalog etiketi",
  package: "Paket",
  dataAsOf: "Veri tarihi",
  notReported: "Bildirilmedi",
  toBeConfirmed: "Doğrulanacak",
  /** "Donanım kimliği, cihazın listesinde 2. sırada". */
  matchedWhere: (hardware: boolean, position: number) =>
    `${hardware ? "Donanım kimliği" : "Uyumlu kimlik"}, cihazın listesinde ${formatCount(position)}. sırada`,
  why: "Neden bu sürücü",

  select: "Kurulum için seç",
  selectedNote: "Soldaki listenin altındaki düğmeyle kurun.",
  selectNote: "Her cihaz için bir sürücü seçilebilir.",
  checkAction: "Denetle",
  checkNote: "Paketi indirip doğrular ve Windows'a paketi nasıl derecelendirdiğini sorar. Hiçbir şey değişmez.",
  kilobytes: (kb: number) => `${formatCount(kb)} KB`,
  megabytes: (mb: number) => `${formatDecimal(mb, 1)} MB`,

  searchIncomplete: "Arama tamamlanmadı",
  whyNoDriver: "Neden sürücü sunulmuyor",
  soFar: (text: string) => `Şimdilik: ${text}`,
  provisionalNote: "Bu, kaynakların verilerine dayanıyor. Bir paketi denetlemek bunu değiştirebilir.",
  evidenceTitle: (n: number) => `Bulunan ve elenenler (${formatCount(n)})`,

  beforeScreening: (n: number) => `Elemeden önce ${formatCount(n)} sonuç.`,
  checkedAt: (when: string) => ` Denetlendi: ${when}.`,
  dataAsOfAt: (when: string) => ` Veri tarihi: ${when}.`,
  showQueries: (n: number) => `${formatCount(n)} Catalog sorgusunu göster`,
  hideQueries: (n: number) => `${formatCount(n)} Catalog sorgusunu gizle`,
  capped: (n: number) =>
    `${formatCount(n)} yanıt ${formatCount(1000)} satırla sınırlandı; bu yüzden bazı satırlar okunmadı.`,
  rows: (n: number) => `${formatCount(n)} satır`,
  rowsOf: (n: number, total: number) => `${formatCount(n)} / ${formatCount(total)} satır`,
  cappedTag: ", sınırlandı",
  fromCache: ", önbellekten",
} as const;
