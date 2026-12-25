// Turkish text: the device detail panel (views/DeviceDetail.tsx). The search results in it are
// in ./results, the decoders in ./decoders. See ./index.ts.

export const detail = {
  paneLabel: "Cihaz ayrıntıları",
  changedByWindows: "Windows tarafından değiştirildi: cihaz artık bu uygulamanın kurduğu sürücüyü kullanmıyor.",
  showHistory: "Geçmişi göster",
  scanAgain: "Yeniden tara",

  hardwareId: "Donanım kimliği",
  noHardwareIds: "Windows bu cihaz için donanım kimliği bildirmedi.",
  hardwareIds: "Donanım kimlikleri",
  hardwareIdNoun: "donanım kimliği",
  compatibleIds: "Uyumlu kimlikler",
  compatibleIdNoun: "uyumlu kimlik",

  driver: "Sürücü",
  noDriver: "Kurulu sürücü yok.",
  provider: "Sağlayıcı",
  version: "Sürüm",
  date: "Tarih",
  infFile: "INF dosyası",
  infSection: "INF bölümü",
  description: "Açıklama",
  signature: "İmza",
  rank: "Sürücü derecesi",
  noRank: "Windows bu sürücü için bir derece bildirmedi.",

  removeDriver: "Sürücüyü kaldır",
  removeTitle: "Kaldırmayı planlar ve onayınız için gösterir",
  reinstallDriver: "Sürücüyü yeniden yükle",
  reinstallTitle: "Aynı sürücünün yeniden yüklenmesini planlar ve onayınız için gösterir",
  refusedNotPresent: "Cihaz bağlı değil, bu yüzden sürücüsü değiştirilemez.",
  refusedFirmware: "Uygulama donanım yazılımını değiştirmez.",
  refusedInbox: "Bu sürücü Windows'un bir parçası, bu yüzden kaldırılamaz.",
  refusedNoVersion: "Windows bu sürücünün sürümünü ve tarihini bildirmiyor, bu yüzden yeniden yüklenemez.",

  signatureType: "Tür",
  signer: "İmzalayan",
  issuer: "Veren",
  certSha256: "Sertifika SHA-256",
  certSha256Copy: "sertifika SHA-256 değeri",
  timestamp: "Zaman damgası",
  eku: "Gelişmiş anahtar kullanımı",

  vendorPages: "Üretici sayfaları",
  notAllowed: "İzin listesinde değil, bu yüzden uygulama bunu açmaz.",
  companionSoftware: "İsteğe bağlı yardımcı yazılım.",
  driverPage: "Üreticinin sürücü sayfası.",

  changesByApp: "Bu uygulamanın yaptığı değişiklikler",
  showAllHistory: "Tüm geçmişi göster",

  location: "Konum",
  parent: "Üst cihaz",
  none: "Yok",
  instanceId: "Cihaz örnek kimliği",
  instanceIdCopy: "cihaz örnek kimliği",
  classGuid: "Sınıf GUID'i",

  state: "Durum",
  connected: "Bağlı",
  started: "Başlatıldı",
  disabled: "Devre dışı",
  hiddenByDeviceManager: "Aygıt Yöneticisi'nde gizli",
  problem: "Sorun",
  problemStatus: "Sorun durumu",
} as const;
