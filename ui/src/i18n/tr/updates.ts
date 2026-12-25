// Turkish text: the Updates page, where the app opens. See ./index.ts.
import { formatCount } from "../locale";

export const updates = {
  name: "Güncellemeler",
  /** The tab's number, for screen readers. */
  tabCount: (n: number) => `, ${formatCount(n)} sürücü`,

  // The page's title, by what is known so far.
  titleReading: "Cihazlar okunuyor",
  titleIdle: "Sürücüler henüz kontrol edilmedi",
  titleSearching: "Güncellemeler aranıyor",
  titleFound: (n: number) => `${formatCount(n)} sürücü güncellenebilir`,
  titleNone: "Yeni sürücü bulunmadı",
  titleReadOnly: "Bu bilgisayarda yalnızca cihaz listesi kullanılabilir",

  leadIdle: (n: number) =>
    `Bu bilgisayardaki ${formatCount(n)} cihaz için daha yeni sürücü olup olmadığına bakın. Kontrol hiçbir şey indirmez veya kurmaz.`,
  quickNote: "Ekran kartı, ses, ağ, Bluetooth, kamera ve üretici sistem sürücüleri. En çok 5 dakika sürer.",
  detailedNote: "Bütün cihazlar. Süre sınırı yoktur; istediğiniz an durdurabilirsiniz.",
  startQuick: "Hızlı kontrolü başlat",
  startDetailed: "Detaylı kontrolü başlat",
  showDevices: "Cihazları göster",

  // The table.
  listLabel: "Kurulabilecek sürücüler",
  selectAll: "Tümünü seç",
  device: "Cihaz",
  installed: "Kurulu",
  available: "Yeni",
  installedVersion: "Kurulu sürüm: ",
  newVersion: "Yeni sürüm: ",
  noDriver: "Sürücü yok",
  versionUnknown: "Sürüm bildirilmedi",

  windowsUpdateTitle: "Windows Update ile kurulur",
  windowsUpdateLead: "Bu sürücülerin herkese açık indirme bağlantısı yok. Ayarlar > Windows Update sayfasından kurun.",
  troubleTitle: "Sürücüsü çalışmayan cihazlar",
  troubleLead: "Bu cihazların sürücüsü eksik ya da başlatılamıyor. Nedenini görmek için cihazı açın.",

  // The footer.
  selected: (n: number) => `${formatCount(n)} sürücü seçili`,
  noneSelected: "Seçili sürücü yok",
  reviewFirst: "Önce kurulum planını görürsünüz, sonra onaylarsınız.",
  selectFirst: "Kurmak için listeden sürücü seçin.",
  install: (n: number) => `${formatCount(n)} sürücüyü kur`,
  installNone: "Sürücü kur",
} as const;
