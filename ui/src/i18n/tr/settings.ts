// Turkish text: the Settings view (not its assistant section, which is in tr.assistant).
// See ./index.ts.

export const settings = {
  title: "Ayarlar",
  sub: "Bir aramanın nereye baktığı, her kaynağın ne aldığı, kurulumların nasıl başladığı ve uygulamanın bağlanabileceği tüm adresler.",
  saveFailed: (message: string) => `${message} Gösterilen ayarlar, geçerli olan ayarlardır.`,

  // The language. The title names it in both languages, so it can be found in either.
  language: "Dil (Language)",
  languageLead: "Uygulamanın dili. Değiştirdiğinizde uygulama yeni dille yeniden yüklenir.",
  languageLegend: "Uygulamanın dili",
  languageWindows: "Windows'un diline göre",
  languageWindowsNote: "Windows Türkçe ise Türkçe, değilse İngilizce.",

  sources: "Kaynaklar",
  readingSources: "Kaynaklar okunuyor…",
  sourcesLead:
    "Bir kaynağı kapattığınızda uygulama ona artık hiçbir şey sormaz. Kaynakları daraltabilirsiniz, ancak yeni kaynak ekleyemezsiniz.",
  locked: "Değişiklikler arama bitince yapılabilir.",
  receives: "Aldığı bilgiler: ",

  catalog: "Microsoft Update Catalog istekleri",
  catalogLead:
    "Catalog, otomatik istekler için bir sınır yayımlamıyor; bu yüzden siz iki seçmedikçe uygulama aynı anda tek istek gönderir.",
  catalogLegend: "Aynı anda gönderilen Catalog istekleri",
  one: "Tek tek",
  oneNote: "Varsayılan. Catalog'u yormaz; tam bir arama daha uzun sürer.",
  two: "Aynı anda iki",
  twoNote: "Daha çabuk biter ve Catalog'a iki kat hızlı sorar.",

  installing: "Kurulum",
  dryRunLead:
    "Deneme (kurmadan), her paketi indirip denetler ve Windows'a paketi nasıl derecelendireceğini sorar; hiçbir şeyi değiştirmez. Bu açıkken her onay deneme olarak başlar; onay penceresinde yine de kapatabilirsiniz.",
  dryRunSwitch: "Her kurulumu deneme olarak başlat",
  readingRestore: "Geri yükleme noktası durumu okunuyor…",
  restoreFailed: (message: string) => `Geri yükleme noktası durumu okunamadı. ${message}`,

  privacy: "Gizlilik bildirimi",
  status: "Durum",
  notRead: "Henüz okunmadı",
  accepted: "Kabul edildi",
  notAccepted: "Kabul edilmedi",
  shownBefore: "İlk aramadan önce gösterilir.",
  showNotice: "Bir aramanın ne gönderdiğini göster",

  signaturePolicy: "İmza ilkesi",
  attestationAdmin: "Bunu yalnızca bir yönetici, makine ilkesiyle değiştirebilir.",

  allowlist: "İzin listesi",
  allowlistLead:
    "Uygulamanın bağlanabileceği adresler yalnızca bunlardır; her biri yalnızca belirtilen amaçlar için ve HTTPS üzerinden kullanılır. Bir kaynağı kapatmak adreslerini de kaldırır. Liste uygulamaya yerleşiktir ve genişletilemez.",
  readingAllowlist: "İzin listesi okunuyor…",
  companion: ": yardımcı yazılım",
  forSource: (name: string) => `: ${name}`,
  sourceOff: ". Bağlanılmaz: kaynak kapalı.",
  notConfirmed: "Üretici tarafından doğrulanmadı",

  logs: "Günlükler",
  logsLead:
    "Uygulama her aramanın, indirmenin, denetimin ve değişikliğin günlüğünü tutar: günde bir dosya, en yeni 14 gün. Yardımcı süreç kendi günlüğünü 30 gün saklar. Geçmiş'teki Günlük sekmesi ikisini de okur.",
} as const;
