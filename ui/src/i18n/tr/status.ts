// Turkish text: device status badges, driver origin, signatures, Aygıt Yöneticisi problem
// codes and the condition markers. See ./index.ts.

export const status = {
  // Status badges (DeviceStatus). The labels are also filter text, so no label may contain
  // another finding's filter ("Güncelleme var", "Sürücü eksik").
  noDriverNeeded: "Sürücü gerekmiyor",
  noDriverNeededDescription: "Kurulacak bir şey yok. Windows bu cihazı kendi sürücüsüyle ya da sürücüsüz çalıştırır.",
  updateAvailable: "Güncelleme var",
  missingDriver: "Sürücü eksik",
  missingDriverDescription: "Çalışan bir sürücü kurulu değil.",
  upToDate: "Güncel",
  upToDateInbox: "Güncel (Windows ile gelen sürücü)",
  unknown: "Bilinmiyor",
  unknownDescription: "Daha iyi bir sürücü olup olmadığı henüz bilinmiyor.",

  // Where the installed driver package came from (D31).
  originThirdParty: "Üçüncü taraf paketi",
  originDeviceSpecific: "Windows ile gelir",
  originGeneric: "Windows'un yerleşik sınıf sürücüsünü kullanır",
  originBasicDisplay: "Temel görüntü sürücüsü: sınırlı çözünürlük, hızlandırma yok",

  // Signature kinds.
  signatureInbox: "Windows ile gelir",
  signatureWhql: "WHQL, Microsoft imzalı",
  signatureAttestation: "Microsoft onay imzalı (attestation)",
  signatureTrustedPublisher: "Güvenilir yayımcı",
  signatureUntrusted: "Yayımcısı imzalamış, Microsoft değil",
  signatureUnsigned: "İmzasız",
  signatureUnknown: "Doğrulanamadı",
  signatureNotChecked: "Denetlenmedi",

  // Enhanced key usage names, as a Turkish Windows certificate dialog words them.
  ekuCodeSigning: "Kod imzalama",
  ekuDriverVerification: "Windows Donanım Sürücüsü Doğrulaması",
  ekuDriverAttestedVerification: "Windows Donanım Sürücüsü Onaylı Doğrulaması",
  ekuSystemComponent: "Windows Sistem Bileşeni Doğrulaması",
  ekuEvWhql: "EV WHQL imzalama",

  // Aygıt Yöneticisi problem codes: the short meaning after "Kod 10:".
  problems: {
    1: "Yapılandırılmamış",
    10: "Başlatılamıyor",
    18: "Yeniden kurulması gerekiyor",
    22: "Devre dışı",
    24: "Yok ya da çalışmıyor",
    28: "Sürücüler kurulu değil",
    31: "Çalışmıyor: Windows sürücüleri yükleyemiyor",
    37: "Sürücü başlatılamadı",
    39: "Sürücü bozuk ya da eksik",
    43: "Sorun bildirdikten sonra durduruldu",
    52: "İmza doğrulanamıyor",
  } as Readonly<Record<number, string>>,
  problemCode: (code: number, meaning: string) => `Kod ${code}: ${meaning}`,
  problemCodeBare: (code: number) => `Sorun kodu ${code}`,

  // Condition markers next to a row's badge; also the summary's filter text.
  conditionFailed: "Sürücü hatası",
  conditionSignature: "İmza sorunu",
  conditionDisabled: "Devre dışı",
  conditionDisconnected: "Bağlı değil",
  // The detail must not repeat its label.
  disabledDetail: "Aygıt Yöneticisi'nde ya da bir ilkeyle kapatılmış.",
  disconnectedDetail: "Kurulu, ancak şu anda takılı değil.",
} as const;
