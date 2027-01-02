<p align="center">
  <a href="https://github.com/benmeric/winkaroid/releases/latest"><img src="docs/cover.png" alt="WinKaroid" width="100%"></a>
</p>

<h1 align="center">WinKaroid</h1>

<p align="center"><b>Canlı karolu ana ekran, Android telefonunda.</b></p>

<p align="center">
  <a href="https://github.com/benmeric/winkaroid/releases/latest"><b>İndir</b></a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="https://github.com/benmeric/winkaroid/releases">Yenilikler</a> ·
  <a href="https://github.com/benmeric/winkaroid/issues">Sorun bildir</a> ·
  <a href="README.md">English</a>
</p>

Windows Phone'un karolarını çok seviyordum ama Android'den de vazgeçemiyordum, ikisini birleştirdim. WinKaroid, Rust ile yazılmış bir
ana ekran: dönen ve olan biteni gösteren karolar, bir kaydırma uzakta uygulama listesi ve tek karoya kadar değiştirilebilen
bir görünüm. Uygulamanın tamamı yaklaşık 7,3 MB. Reklam yok, hesap yok, kilitli özellik yok.

<p align="center"><img src="docs/demo.webp" alt="Dönen karolar, değişen temalar, uygulama listesi ve sol sayfa" width="300"></p>

<img src="docs/tiles.jpg" alt="Farklı temalarda dört ana ekran" width="100%">
<img src="docs/customise.jpg" alt="Karo düzenleme, galeri ve renk düzenleri" width="100%">

## Kilit ekranı

<img src="docs/lock.jpg" alt="Dört kilit ekranı düzeni" width="100%">

Windows Phone'un kilit ekranı: fotoğrafın üstünde büyük saat, gün, tarih, seçtiğin uygulamanın ayrıntılı durumu ve beş uygulamanın bildirim sayısı.
Yukarı kaydırınca sayfa parmağınla birlikte kalkar. Arkasında her gün yeni bir fotoğraf, saate ve havaya göre değişen manzara ya da kendi
fotoğrafların durur. Dört düzen, müzik tuşları, kilitliyken gelen bildirimler, kamera ve fener kısayolu var.
Hazır açık gelir, Android'in *Diğer uygulamaların üstünde göster* iznini ister; **Ayarlar > kilit ekranı** ile kapatılır. PIN, desen ve parmak izi Android'de kalır, WinKaroid bunları görmez.

## Üst ve alt çubuk

<img src="docs/bars.jpg" alt="Dört çubuk görünümü" width="100%">

Zemin, boy, saatin yeri, bildirim simgeleri, pil çizgisi, geri simgesi, tuşların sırası ve basılı tutunca ne yapacakları ayarlanır.
**Bütün uygulamalarda** açılırsa telefonun kendi çubuklarının yerini alır, tam ekran video ve oyunda gizlenir. Bunun için Android'in
erişilebilirlik izni gerekir; yalnız çubukları göstermek ve geri, ana ekran, son uygulamalar tuşlarına basmak için kullanılır, ekranı okuma
yetkisi istenmez. Alt tuşlar için telefonda üç tuşlu gezinme seçili olmalıdır. **Google arama çubuğu** kutusu yazıyla ve sesle arar.

## Mağaza
<img src="docs/store.jpg" alt="Mağaza, Hava Durumu, Notlar ve Radyo" width="100%">

Lumia günlerindeki mağaza geri döndü; içinde Rust ile yazılmış küçük uygulamalar var. Bunlar **APK değildir**: her biri imzalı bir
WebAssembly paketidir ve WinKaroid'in içinde çalışır. Dosyalarını, kişilerini ve bildirimlerini göremez; internete ve fotoğraflarına ancak mağaza
sayfasında yazıyorsa erişir.

- **İnternet**: Windows Phone havasında, iz bırakmayan tarayıcı. Sık kullanılan siteler karolarda, adres çubuğu altta, 8 sekmeye kadar küçük resimli sekmeler. Eklentileri içindedir: reklam engelleyici, çerez sorularını gizleme, koyu sayfalar, veri tasarrufu ve diğerleri; ayrıca okuma görünümü ve çeviri. Kırmızı düğme her şeyi siler. Sayfaları Android'in WebView'i çizer. Yerleşik VPN yoktur: WinKaroid'in sunucusu olmadığından telefonun kendi VPN'ini gösterir ve ayarını açar.
- **Fotoğraflar**: aylara ve albümlere ayrılmış karolar, iki parmakla büyütme, kopya üzerinde kırpma, çevirme, ışık, renk ve filtreler. İzni ilk açılışta Android sorar. İnternete çıkamaz.
- **Hesap Makinesi**: standart, bilimsel ve programcı tuşları, geçmiş, birim ve para çevirici.
- **Hava Durumu**: bulunduğun yerde açılır; 14 gün saat saat, hava kalitesi, polen, güneş ve ay. Hava kutuları bunu açar.
- **Radyo**: ülkenin radyolarıyla başlar; Lumia'nın FM göstergesi, 60 ülke, 20 tür, sevilenler. Ekran kapalıyken de çalar.
- **Saat**: kendi alarmını çalar; tam ekran, kilit ekranının üstünde, tekrar günleri ve istediğin sesle. Dünya saatleri, turlu kronometre, birden çok geri sayım.
- **Notlar**: uzunluk sınırı olmayan tam sayfa düzenleyici; başlık, yapılacak, resim, 16 kağıt, klasör. Her not ana ekranda karo olabilir. Notlar telefonda kalır.

Yüklenince telefonun kendi uygulamalarının yerine geçerler; **Ayarlar > uygulamalarım** sayfasından değişir. İzinler hepsi için bir kez,
**Ayarlar > izinler ve sistem** sayfasından verilir.

## Pil
WinKaroid yalnız bir şey hareket ederken çizer. **Tasarruf modunda** karolar durur, efektler ve arka plan yenilemeleri kapanır, saatlerde
saniye gizlenir. Bir kutuyla açılır ya da şarj azalınca kendiliğinden başlar.

Gerçek bir telefonda, ana ekran açıkken uygulamanın kendi testiyle ölçüldü:

| | Bütün efektler açık | Tasarruf modu |
|---|---|---|
| Bütün telefonun akımı | 283 mA | **146 mA** |
| İşlemci, tek çekirdek | %33,7 | **%1,1** |
| Saniyede kare | 42 | **1,1** |
| RAM | 110 MB | 107 MB |

*Her durum için 20 saniyelik tek ölçüm, ekran dahil; "bütün efektler" varsayılan ayarlardan daha hareketlidir. Sonuç telefona göre
değişir.* Kendin dene: *Ayarlar > pil ve performans > ölçümü başlat*.

## Kurulum
1. `WinKaroid.apk` dosyasını telefona atın ve açın ("bilinmeyen kaynaklara" izin verin).
   USB ile: `adb install -r WinKaroid.apk`.
2. Ana ekran tuşuna basın, **WinKaroid**'i seçin. Telefon sormazsa: Ayarlar > Uygulamalar > Varsayılan uygulamalar > Ana ekran.
3. WinKaroid ayarları > **bildirim erişimi**: canlı kutucuklar için açın.
   Android 13 ve üstü bunu mağaza dışından kurulan uygulamalarda kilitler. *Kısıtlanmış ayar* ya da *Uygulamanın erişimi reddedildi* yazarsa telefonun *Ayarlar > Uygulamalar > WinKaroid* sayfasında üç noktaya dokunup **Kısıtlanmış ayarlara izin ver** deyin ve yeniden deneyin. Üç nokta çıkmazsa bilgisayarda `izin-ver.bat` dosyasını açın.
4. Telefon arka planda kapatırsa: uygulama bilgisi > Pil tasarrufu > "Kısıtlama yok" ve varsa Otomatik başlatma açık.

## Güncelleme
Yeni sürüm çıkınca ana sayfada haber görünür. **Ayarlar > hakkında > şimdi güncelle** yeni sürümü bu depodan indirir;
son onayı Android'in kendi penceresi ister. Ayarların ve düzenin kalır. Denetleme aynı sayfadan kapatılabilir.

## Özelleştirme
Hazır temalar ve düzenler, çok renkli kutular, renk geçişleri, arka planlar, efektler, alt ve üst çubuk ayarları, kendi temanı saklama ve
her şeyi metin olarak yedekleme (ayarlar > hazır düzenler > yedek).

## Kullanım
| Hareket | Sonuç |
|---|---|
| Ayarlar > kutu ekle | Widget galerisi (onlarca kutu ve diğer uygulamaların widget'ları) |
| Kutuya basılı tut | Taşı, boyutlandır, kaldır; kalem ile adını, rengini, uygulamasını değiştir |
| Kutuyu başka birinin ortasına bırak | Klasör |
| Sola kaydır | Uygulama menüsü; sağ üstteki iki düğme sırayı ve tarzı değiştirir |
| Menüde uygulamaya basılı tut | Sabitle, gruba taşı, gizle, kaldır |
| Başlangıcı en üstteyken aşağı çek | Bildirim paneli (ayarlardan değişir) |
| Menüde uygulamaya basılı tutup başka uygulamanın üstüne sürükle | Klasör (grup) yapar |
| Menünün sağındaki harflerde parmağını gezdir | O harfe gider |
| Sağa kaydır | Sol sayfa: arama, yapay zekâ, hava, haberler |
| Düzenlerken sağ alt köşeden çek | Kutucuğu istediğin boya getirir |
| Düzenlerken bir kutucuğun ortasında yarım saniye bekle | Klasör yapar |

## İnternet
WinKaroid'in kendi sunucusu yoktur. Bağlandığı yerler:

- Hava ve şehir arama: `api.open-meteo.com`, `geocoding-api.open-meteo.com`; yanıt vermezse `api.met.no`. Yalnız koordinat gider: seçilen şehrinki ya da izin verirsen yaklaşık konumun (1 km'ye yuvarlanır). Yer adı Android'den gelir.
- Kilit ekranının günlük fotoğrafı: `tr.wikipedia.org` ya da `en.wikipedia.org`, resim `thumb.wikimedia.org` ya da `upload.wikimedia.org`; günde bir, ilkinden sonra yalnız Wi-Fi'de
- Yazarken arama önerileri: Google'da ararken `suggestqueries.google.com`, diğer motorlarda `duckduckgo.com`; sol sayfa ayarından kapanır
- Güncelleme: `api.github.com` (yaklaşık 12 saatte bir, bildirim için arka planda da; hakkında sayfasından kapanır) ve yalnız sen istersen `github.com` indirmesi; hakkında sayfası açılınca bağış adresi için `raw.githubusercontent.com`
- Mağaza: liste ve paketler bu depodan, `raw.githubusercontent.com` üzerinden; yalnız mağazayı açınca ya da uygulama yükleyince
- İnternet: açtığın sayfalar, istersen Google Çeviri, ve seçtiğin arama motoru (değiştirmezsen DuckDuckGo). Android'in WebView'i adresleri Google Güvenli Tarama ile denetleyebilir
- Radyo: liste `*.api.radio-browser.info` adresinden gelir, açtığın istasyonun dinlenme sayısı da oraya bildirilir. Ses doğrudan istasyondan gelir; bazı yayınlar şifresizdir. Şifresiz olan tek trafik budur.
- Kurlar: `api.frankfurter.dev`
- Haberler: sol sayfa açılınca ya da manşet kutusu eklenmişse, ayarlarda açık olan kaynakların RSS adresleri ve haber resimleri
- Depremler: `servisnet.afad.gov.tr` (sol sayfadaki kart ya da deprem kutusu açıksa)
- Yapay zekâ: yalnız kendi API anahtarınızı girip soru sorduğunuzda, seçtiğiniz servis (Anthropic, OpenAI ya da Google). Anahtar telefonda, WinKaroid'in özel klasöründe durur.
- Ücretsiz oyunlar ve Steam fırsatları: `store-site-backend-static.ak.epicgames.com`, `store.steampowered.com` (yalnız bu kutular eklenmişse)
- Altın ve gümüş: `api.gold-api.com` · Hava kalitesi: `air-quality-api.open-meteo.com` · Tarihte bugün ve merak edilenler: `tr.wikipedia.org` (yalnız bu kutular eklenmişse)
- Kripto: `api.coingecko.com` · YouTube abone sayacı: `www.youtube.com` (yalnız yazdığın kanalın herkese açık sayfası)
- Namaz vakitleri ve özel günler internetsiz, telefonda hesaplanır

Bildirimlerin içeriği hiçbir yere gönderilmez.

Hava verisi: Open-Meteo.com (CC BY 4.0) ve MET Norway.

## Bildirim izni açılmıyorsa
WinKaroid ayarları > izinler ve sistem sayfasındaki üç adımı izleyin. Olmazsa telefonu USB ile bağlayıp `izin-ver.bat` çalıştırın.

## Derleme
Android SDK, NDK, Gradle ve Java gerekmez:

    rustup target add aarch64-linux-android armv7-linux-androideabi
    cargo run --release -p karo-pack

İlk derlemede `anahtar/` klasöründe size özel bir imza anahtarı üretilir. Klasörü saklayın ve paylaşmayın: güncellemeler ancak aynı
anahtarla eski sürümün üstüne kurulur. Kendi derlemeniz bu yüzden buradaki APK'nın üstüne kurulmaz.

Projeyi çatallıyorsanız `crates/core/src/update.rs` içindeki `REPO` satırını kendi deponuzla değiştirin.

## Yapı
- `crates/core` düzen, dokunma, animasyon, çizim listesi (platformdan bağımsız)
- `crates/gl` OpenGL ES 3 çizici
- `crates/android` etkinlik, JNI ile sistem servisleri
- `crates/pack` manifest, dex, imza ve apk üretimi
- `crates/kit` mağaza uygulaması yazma kiti · `apps` uygulamalar · `store` imzalı paketleri ve listesi (`cargo run --release -p karo-pack -- magaza`)
- `crates/preview` telefonsuz ekran görüntüsü ve dayanıklılık testi (Linux + Mesa)
- `stubs` bağlama için boş kütüphaneler (`build.sh` ile yeniden üretilir)

## Sorun olursa
`adb logcat -s WinKaroid` günlüğü gösterir. Art arda üç açılış çökerse WinKaroid düzeni sıfırlayarak açılır.
Kaldırmak ya da eski ana ekrana dönmek her zaman Android ayarlarından yapılabilir.

## İnternet gelmiyorsa

Bazı telefonlarda Wi-Fi ve mobil veri her uygulama için ayrı kapatılabilir. WinKaroid ayarları > İnternet sayfası doğru yeri açar ve bağlantıyı sınar.

## Yeni sürüm yayımlama (geliştirici için)
1. `Cargo.toml` içindeki sürümü yükseltin ve derleyin.
2. GitHub'da **Releases > Draft a new release**: etiket `v4.3.0` gibi, sürümle aynı olsun.
3. `WinKaroid.apk` dosyasını adını değiştirmeden ekleyin, yenilikleri yazın, **Publish release** deyin.

Taslak ve "pre-release" işaretli sürümler kullanıcılara haber verilmez.

## Lisans
© 2026 Meriç Yüzaklı. WinKaroid [GPL-3.0](LICENSE) ile lisanslıdır: kullanabilir, inceleyebilir, değiştirebilir ve aynı lisansla
paylaşabilirsiniz. Yazı tipi Open Sans (OFL 1.1), simgeler Material Symbols (Apache 2.0); metinleri `crates/core/assets` içindedir.

Bağımsız bir projedir; Microsoft ya da Google ile bağlantısı yoktur. Windows ve Android, sahiplerinin markalarıdır.
