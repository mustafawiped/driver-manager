# Driver Manager

[![ci](https://github.com/mustafawiped/driver-manager/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/mustafawiped/driver-manager/actions/workflows/ci.yml)

[English](README.md) · **Türkçe**

**Windows bilgisayarındaki bütün sürücüleri gör, yenilerini yalnızca resmî kaynaklarda ara ve
hiçbir şey değişmeden önce tam olarak neyin değişeceğini öğren.**

Driver Manager, Windows 10 ve 11 (x64) için Rust, Tauri 2 ve React ile yazılmış bir masaüstü
uygulamasıdır. Kendi sürücü veritabanı ya da aynası yoktur; Microsoft'a ve bilgisayarın üreticisine
sorar. Kurduğu her paketin Microsoft onaylı (WHQL) olması ve Windows'un onu kurulu sürücüden üstün
tutması gerekir.

> [!WARNING]
> **Erken aşamada bir yazılım. Bugün denenecek kısım tarama, arama ve deneme çalıştırması.** Sürücü
> kurma, kaldırma ve geri alma otomatik testlerden geçiyor, ama gerçek donanımda henüz
> kanıtlanmadı. Bunları her gün kullandığın bilgisayarda değil, silip atabileceğin bir sanal
> makinede dene. Kurulum dosyası kod imzalı değil, bu yüzden Windows SmartScreen uyarır.
> [Sanal makine listesiyle](docs/VM_CHECKLIST.md) (İngilizce) yardım edebilirsin.

## Ne yapar

- **Elindekini gösterir.** Her cihazın sürücü sürümü, tarihi, sağlayıcısı, imzası ve sorun kodu;
  donanım kimliğinin ve sürücü sıralamasının okunur açıklaması.
- **Yalnızca resmî kaynaklarda arar.** Bağlanabileceği adresler
  [uygulamaya gömülü, sabit bir listedir](crates/dm-sources/allowlist.json) ve yalnızca HTTPS
  kullanılır. Kaynakları kapatabilirsin, ama kimse yeni kaynak ekleyemez.
- **Nedenini söyler.** Her aday için neden uyduğu, sürücü önerilmiyorsa bunun nedeni yazar.
- **Deneme çalıştırması.** Paketi indirir, özetini ve imzalarını denetler, Windows'a nasıl
  sıraladığını sorar ve hiçbir şey kurmaz.
- **Dönüş yolu bırakır.** Kurulumdan önce geri yükleme noktası oluşturur (Windows oluşturamazsa
  durup sana sorar) ve değişecek üçüncü taraf sürücüyü yedekler. Geçmiş her değişikliği listeler ve
  geri almayı sunar.
- **Sürücüyü kaldırır ya da yeniden yükler**, cihazın kendi sayfasından (0.1.5'ten itibaren).
- **Türkçe ve İngilizce**, Windows'un diline göre.

Reklam, yanında gelen başka program, ücretli sürüm ve telemetri yok.

## Kurulum

1. `.msi` dosyasını [son sürümden](https://github.com/mustafawiped/driver-manager/releases/latest) indir.
2. Çalıştır. Dosya imzasız olduğu için SmartScreen "Windows bilgisayarınızı korudu" der. İmzasız
   dosya çalıştırmak istemezsen [kendin derleyebilirsin](CONTRIBUTING.md#build) (İngilizce).
3. **Hızlı kontrol** ile başla, karar vermeden önce **deneme çalıştırması** yap.

Windows 10 ya da 11 x64 ve WebView2 Runtime gerekir. ARM64'te yalnızca cihazları gösterir. Sürücü
güncellemelerini bir kuruluşun yönettiği bilgisayarda yalnızca rapor verir, kurulum yapmaz.

Uygulama kendini bu deponun sürümlerinden günceller ve her güncellemeyi içine gömülü açık anahtarla
doğrular. Bu özellik açık gelir, Ayarlar'dan kapatabilirsin.

## Sürücüler nereden geliyor

| Kaynak | Uygulama ne yapar |
| --- | --- |
| Microsoft Update Catalog | Donanım kimliğiyle arar, indirir, doğrular ve kurar |
| Bu bilgisayardaki sürücü deposu | Windows'ta zaten bulunan daha iyi sürücüleri bulur ve kurar |
| Windows Update | Windows Update'in önerdiğini gösterir. Catalog'da kopyası olmayanlar Windows Ayarları'ndan kurulur |
| Dell, HP, Lenovo | Modelinin üretici kataloğunu okur ve listelenenleri gösterir. **`.exe` paketleri henüz uygulamadan kurulamaz** |
| NVIDIA | Kapalı gelir. En yeni sürücüyü gösterir, kurmaz |
| ASUS, Acer, MSI, Surface, AMD, Intel, Realtek | Resmî sayfaya bağlantı verir |

Catalog, Lenovo ve NVIDIA'nın bunun için belgelenmiş açık bir API'si yok. Site değişince bu kaynaklar
bozulabilir, kodda da bu yüzden ayrı tutulurlar.

## Kurulumda ne olur

1. Sürücüyü seçersin. Uygulama neyin değişeceğini ve riskleri bir planda gösterir.
2. Onaylarsın. Paket iner; özeti, imzası ve Windows'un sıralaması denetlenir.
3. UAC izni verirsin ve yardımcı program açılır. Dosyaları yalnızca yöneticinin yazabildiği bir
   klasöre kopyalar ve baştan denetler.
4. Yardımcı program kendi onay penceresini gösterir.
5. Geri yükleme noktası ve yedek alınır, sürücüyü Windows kurar.
6. Cihaz yeniden denetlenir ve değişiklik Geçmiş'e yazılır.

- **Uygulama hiçbir zaman yönetici olarak çalışmaz.** Yalnızca `dm-helper.exe` çalışır, tek bir iş
  yapar ve kapanır. Arka planda servis yoktur.
- **Yardımcı program uygulamaya güvenmez.** Paketi kendisi yeniden denetler, penceresinde yalnızca
  kendi bulduğu bilgiyi gösterir.
- **İmza:** Paketin kataloğu sabitlenmiş bir Microsoft kök sertifikasına bağlanmalı ve WHQL kullanımı
  taşımalıdır. INF'in adını verdiği her dosya o katalogda olmalı, iptal durumu denetlenebilmelidir.
  Attestation imzalı paketler, yönetici ilkeyle izin vermedikçe reddedilir.
- **Hiçbir şey zorlanmaz.** Kararı Windows'un kendi sıralaması verir.

Karşılanan ve karşılanmayan tehditler [ARCHITECTURE.md, bölüm 13](docs/ARCHITECTURE.md#13-security)
içinde. Güvenlik açığı bildirmek için: [SECURITY.md](SECURITY.md).

## Gizlilik

İlk aramadan önce uygulama her kaynağa ne gittiğini gösterir ve sen kabul etmeden aramaz. Catalog'a
donanım kimlikleri, Dell'e modelinin kataloğu için istek, HP ve Lenovo'ya platform ya da makine türü
ile Windows sürümü gider. Windows Update kendi cihaz verisini Microsoft'a gönderir. Uygulama
açılışta GitHub'a yeni sürümü olup olmadığını sorar; bunu kapatabilirsin.

**İsteğe bağlı asistan.** Kendi Anthropic API anahtarınla Claude'a bir cihazı ya da günlüğü
sorabilirsin. Kapalı gelir, ücretini Anthropic senden alır, yalnızca okur ve önerir. Her değişiklik
yine yukarıdaki plan ve onaylardan geçer. Ne gönderdiği Ayarlar'da yazar.

## Bilinen sınırlar

- Kurma, kaldırma ve geri alma gerçek donanımda henüz kanıtlanmadı.
- MSI ve iki program da imzasız.
- Yalnızca `.cab` paketleri ve bilgisayarda zaten bulunan sürücüler kurulabilir.
- Onaylı bir sürücü yine de kötü olabilir. Uygulama paketleri, açığı bilinen sürücüler listesiyle
  karşılaştırmaz.
- Donanım yazılımı ve BIOS güncellemesi, ARM64 kurulumu ve çevrimdışı sürücü paketi yok.

Tam liste: [ARCHITECTURE.md, bölüm 24](docs/ARCHITECTURE.md#24-known-limitations).

**Başka bir şey mi arıyorsun?** Ağ sürücüsü olmayan bir bilgisayar için sürücü paketleriyle
çevrimdışı çalışan
[Snappy Driver Installer Origin](https://www.glenn.delahoy.com/snappy-driver-installer-origin/),
sürücü deposundaki eski paketleri temizlemek için
[Driver Store Explorer](https://github.com/lostindark/DriverStoreExplorer) var.

## Katkı

Şu an en çok işe yarayanlar hata bildirimleri, "yanlış sürücü buldu" bildirimleri ve sanal makine
test sonuçları. Türkçe yazabilirsin. Kurulum, denetimler ve kod düzeni
[CONTRIBUTING.md](CONTRIBUTING.md) içinde (İngilizce).

Kodun büyük bölümü bir yapay zekâ kodlama asistanıyla (Claude) yazıldı; bu, commit'lerde de yazıyor.

## Lisans

[MIT](LICENSE). `ui/src/assets/fonts` içindeki Archivo yazı tipi
[kendi lisansını](ui/src/assets/fonts/ARCHIVO-LICENSE.txt), SIL Open Font License'ı korur.
