# WinKaroid

**[English](README.md)** · Türkçe

Rust ile yazılmış, canlı kutucuklu, hızlı bir Android ana ekranı. **Ücretsiz, reklamsız ve açık kaynak (GPL-3.0).**
Uygulama Türkçe ve İngilizcedir. Android 8.0 ve üstü, 64 ve 32 bit ARM telefonlarda çalışır.

**[Son sürümü indir](https://github.com/benmeric/winkaroid/releases/latest)** · [Ekran görüntüleri](README.md)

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
| Ayarlar > kutu ekle | Widget galerisi (87 kutu ve diğer uygulamaların widget'ları) |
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

- Hava ve şehir arama: `api.open-meteo.com`, `geocoding-api.open-meteo.com`; yanıt vermezse `api.met.no`. Yalnız seçilen şehrin koordinatı gider.
- Güncelleme: `api.github.com` (yaklaşık 12 saatte bir) ve yalnız sen istersen `github.com` indirmesi; hakkında sayfası açılınca bağış adresi için `raw.githubusercontent.com`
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
