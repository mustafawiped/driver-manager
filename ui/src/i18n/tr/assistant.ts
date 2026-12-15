// Turkish text: the assistant pane and its Settings section. See ./index.ts.
import { formatCount } from "../locale";

export const assistant = {
  // Frame: the header button, the device detail's button, the pane's name.
  name: "Asistan",
  headerTitle: "Bu bilgisayarın cihazları, sürücüleri, arama sonuçları ve geçmişi hakkında Claude'a sorun",
  askButton: "Asistana sor",

  // Screen-reader announcements.
  announceSent: "İleti gönderildi. Claude yanıtlıyor.",
  announceReplied: "Claude yanıtladı.",
  announceFailed: (message: string) => `Claude yanıt veremedi. ${message}`,
  announceReset: "Yeni sohbet başladı.",

  // The view.
  subBefore: "Claude",
  subAfter:
    " cihazları, sürücüleri, arama sonuçlarını, geçmişi ve günlükleri açıklar. Bir plan önerebilir; onu siz inceler ve onaylarsınız.",
  statusLoading: "Asistanın durumu okunuyor…",
  statusError: (message: string) => `Asistanın durumu okunamadı. ${message}`,
  tryAgain: "Yeniden dene",
  reset: "Yeni sohbet",
  resetTitle: "Bu sohbeti hem burada hem de uygulamanın belleğinde unut",
  resetBusy: "Yanıt bitince kullanılabilir.",
  resetEmpty: "Sohbet zaten boş.",
  resetError: (message: string) => `Sohbet temizlenemedi. ${message}`,

  setupIntro:
    "Asistan, Anthropic'in yapay zekâ modeli Claude'dur. Bir cihazın ne olduğunu, bir sürücünün neden sunulduğunu ya da sunulmadığını, bir günlük satırının ne anlama geldiğini veya web'de bir sorun hakkında ne yazıldığını sorabilirsiniz. Uygulamanın bildiklerini gerektiğinde okur ve bir kurulum ya da denetim önerebilir; bunu da diğerleri gibi siz inceler ve onaylarsınız.",
  setupPrivacy:
    "Kendi Anthropic API anahtarınızı kullanır ve okuduğu bilgiler Anthropic'e gönderilir. Tam olarak nelerin gönderildiği Ayarlar'da listelenir.",
  setupButton: "Asistanı ayarla",
  setupBoth: "Ayarlar'da asistanı açın ve Anthropic API anahtarınızı ekleyin.",
  setupEnable: "Ayarlar'da asistanı açın.",
  setupKey: "Ayarlar'da Anthropic API anahtarınızı ekleyin.",

  emptyLead: "Bir cihaz, sürücü, arama sonucu, geçmiş kaydı ya da günlük hakkında sorun. Örneğin:",
  examples: [
    "Dokunmatik yüzeyim için bilgisayar üreticisinden neden sürücü yok?",
    "Aramada bulunan yeni ağ sürücüsünü kurmaya değer mi?",
    "Son kurulumda ne ters gitti?",
  ],
  webOn: "Web araştırması açık: Claude web'de arama yapabilir.",
  forgotten:
    "Claude bu oturumdan, bu pencerenin artık göstermediği önceki bir sohbeti hâlâ hatırlıyor. Silmek için yeni bir sohbet başlatın.",

  conversation: "Sohbet",
  you: "Siz",
  claude: "Claude",
  about: (name: string) => `Konu: ${name}`,
  removeAboutTitle: (name: string) => `Bu iletiyi ${name} hakkında gönderme`,
  removeAboutLabel: (name: string) => `“Konu: ${name}” etiketini kaldır`,

  composeLabel: "Asistana ileti",
  inputLabel: "İleti",
  placeholder: "Claude'a bu bilgisayarın sürücüleri hakkında sorun",
  hint: "Enter gönderir. Shift+Enter yeni satır başlatır.",
  charactersLeft: (n: number) => `${formatCount(n)} karakter kaldı`,
  noCharactersLeft: "Hiç karakter kalmadı",
  send: "Gönder",
  sendBlocked: "Önce bir ileti yazın.",
  stop: "Durdur",
  stopping: "Durduruluyor…",
  working: "Claude üzerinde çalışıyor…",

  // A reply's steps and endings.
  toolUsed: (name: string) => `${name} kullanıldı`,
  toolUnnamed: "Bir araç kullanıldı",
  searched: (query: string) => `Arandı: ${query}`,
  modelSwitched: (from: string, to: string) => `Bu yanıt için model ${from} yerine ${to} olarak değişti.`,
  sources: "Kaynaklar",
  stopRefused: "Claude bunu yanıtlamayı reddetti. Farklı sözcüklerle deneyin.",
  stopTooLong: "Yanıt uzunluk sınırına ulaştı ve kesildi. Daha kısa bir yanıt ya da her seferinde bir bölüm isteyin.",
  stopToolLimit: "Claude tek bir yanıt için çok fazla kez bilgiye baktıktan sonra durdu. Daha dar kapsamlı bir soru sorun.",
  stopCancelled: "Bu yanıtı siz durdurdunuz.",
  usage: (input: number, cached: number, output: number, requests: number) =>
    `${formatCount(input)} girdi tokeni${cached > 0 ? ` (${formatCount(cached)} önbellekten)` : ""} ve ${formatCount(output)} çıktı tokeni${requests > 1 ? `, ${formatCount(requests)} istekte` : ""}.`,
  code: "Kod",
  codeIn: (language: string) => `Kod, ${language}`,

  // Suggestions.
  reviewInstall: "Kurulum planını incele",
  checkHere: "Bu bilgisayarda denetle",
  suggestionCheckNote: (count: number) =>
    `${formatCount(count)} sürücü için deneme çalıştırması: indirir ve denetler, hiçbir şeyi değiştirmez.`,
  suggestionInstallNote: (count: number) =>
    `${formatCount(count)} sürücü. Herhangi bir şey çalışmadan önce planın tamamını, risklerini ve geri yükleme noktasını görürsünüz.`,
  suggestionNoInstalls:
    "Bu bilgisayardaki sürücüleri kuruluşunuz yönetiyor ya da bilgisayar salt okunur; bu yüzden uygulama burada hiçbir şey kurmaz.",

  // The Settings section.
  settingsLeadBefore: "Anthropic'in yapay zekâ modeli Claude ile çalışan bir yardımcı",
  settingsLeadAfter:
    ". Cihazları, sürücüleri, arama sonuçlarını, geçmişi ve günlükleri açıklar; web'de araştırma yapabilir. Bir kurulum ya da denetim önerebilir, ancak bunu her zaman diğer planlarla aynı şekilde siz inceler ve onaylarsınız; Windows da ayrıca izin ister.",
  sentTitle: "Anthropic'e gönderilenler",
  sentItems: [
    "İletileriniz.",
    "Claude istediğinde: bilgisayarın üreticisi ve modeli ile Windows sürümü, cihaz adları, donanım kimlikleri, sürücü sürümleri, arama sonuçları, geçmiş kayıtları ve son günlük satırları.",
    "Asla gönderilmez: cihaz örnek kimlikleri, kullanıcı adınız ve bilgisayarın adı.",
    "Web araştırması açıkken Claude'un aramaları Anthropic'in web araması üzerinden yapılır.",
  ],
  terms:
    "Kullanım, Claude Opus fiyatlarıyla Anthropic hesabınıza faturalandırılır. Sohbetler yalnızca bellekte tutulur ve uygulama kapanınca silinir. Asistanı açmak, kullandığınızda bunların gönderilmesini kabul ettiğiniz anlamına gelir.",
  enable: "Asistanı kullan",
  keyTitle: "API anahtarı",
  keyLabel: "Anthropic API anahtarı",
  keyStored: "Bir anahtar kayıtlı",
  keyHelp:
    "Anthropic Console'da bir anahtar oluşturun: console.anthropic.com, ardından API Keys. Uygulama anahtarı saklar ve bir daha göstermez.",
  replace: "Değiştir",
  remove: "Kaldır",
  removing: "Kaldırılıyor…",
  removeError: (message: string) => `Anahtar kaldırılamadı. ${message}`,
  save: "Kaydet",
  saving: "Kaydediliyor…",
  cancel: "Vazgeç",
  keyEmpty: "Önce API anahtarınızı yapıştırın.",
  keyWhitespace: "Anahtarda boşluk ya da satır sonu var. Anthropic Console'dan yeniden kopyalayın.",
  keyPrefix: "Bu bir Anthropic API anahtarına benzemiyor. Bu anahtarlar “sk-ant-” ile başlar.",
  keyShort: "Bu anahtar çok kısa. Anahtarın tamamını Anthropic Console'dan kopyalayın.",
  webTitle: "Web araştırması",
  webLead:
    "Claude'un Anthropic üzerinden web'de arama yapmasına ve sayfaları okumasına izin verin; örneğin bir üreticinin sürüm notları. Bir sonraki sohbetten itibaren geçerlidir.",
  webSwitch: "Claude web'de araştırma yapabilsin",

  // The allow-list row of the assistant's host.
  hostPurpose: "Asistan",
  hostOff: ". Bağlanılmaz: asistan kapalı.",
} as const;
