use crate::canvas::Color;

/// WinKaroid'in kendi renk paleti.
pub const ACCENTS: [(&str, u32); 20] = [
    ("Çini", 0x1277a8), ("Boğaz", 0x0b8f98), ("Nane", 0x149a70), ("Zeytin", 0x6d8316), ("Çam", 0x2d7d46),
    ("Ayva", 0xb98310), ("Portakal", 0xd8620f), ("Kiremit", 0xb9452c), ("Nar", 0xb8213b), ("Gelincik", 0xdb3a34),
    ("Gül", 0xc93a78), ("Begonvil", 0xa92c93), ("Erguvan", 0x8a3ab0), ("Patlıcan", 0x5f3a8c), ("Lavanta", 0x6a62c9),
    ("Gece", 0x35529e), ("Duman", 0x5a6b7b), ("Toprak", 0x7d5a3c), ("Kahve", 0x5c463c), ("Kömür", 0x3c4146),
];

pub const ACCENTS_EN: [&str; 20] = [
    "Tile", "Bosphorus", "Mint", "Olive", "Pine", "Quince", "Orange", "Brick", "Pomegranate", "Poppy",
    "Rose", "Bougainvillea", "Judas", "Aubergine", "Lavender", "Night", "Smoke", "Earth", "Coffee", "Charcoal",
];

/// Arka plan türleri
pub const BG_PLAIN: u8 = 0;
pub const BG_AURORA: u8 = 1;
pub const BG_STARS: u8 = 2;
pub const BG_SHAPES: u8 = 3;
pub const BG_PHOTO: u8 = 4;
/// Fotoğraf yalnız kutucukların içinden görünür
pub const BG_WINDOW: u8 = 5;
pub const BG_WAVES: u8 = 6;
pub const BG_LIGHTS: u8 = 7;
pub const BG_CODE: u8 = 8;
pub const BG_ROAD: u8 = 9;
pub const BG_RAINBOW: u8 = 10;
/// Duran, dört köşeli renk geçişi
pub const BG_BLEND: u8 = 11;

/// Tek dokunuşluk hazır temalar: (ad, name, renk, koyu, arka plan, köşe, parlak, yoğunluk, renk düzeni)
pub type Preset = (&'static str, &'static str, usize, bool, u8, u8, u8, f32, u8);
pub const THEMES: [Preset; 15] = [
    ("Klasik", "Classic", 0, true, BG_AURORA, 0, 1, 0.8, 0),
    ("Gece yarısı", "Midnight", 15, true, BG_STARS, 0, 1, 0.65, 0),
    ("Sade siyah", "Pure black", 0, true, BG_PLAIN, 1, 0, 1.0, 0),
    ("Bahar", "Spring", 2, false, BG_AURORA, 2, 1, 0.9, 0),
    ("Mercan", "Coral", 9, true, BG_SHAPES, 0, 1, 0.75, 0),
    ("Lavanta", "Lavender", 14, false, BG_SHAPES, 2, 0, 0.88, 0),
    ("Orman", "Forest", 4, true, BG_AURORA, 2, 1, 0.7, 0),
    ("Bal", "Honey", 5, true, BG_STARS, 1, 1, 0.8, 0),
    ("Cam", "Glass", 16, true, BG_AURORA, 2, 0, 0.28, 0),
    ("Akşam", "Dusk", 8, true, BG_BLEND, 0, 1, 0.92, 1),
    ("Kıyı", "Coast", 1, true, BG_WAVES, 2, 1, 0.9, 2),
    ("Lunapark", "Funfair", 12, true, BG_PLAIN, 1, 0, 1.0, 3),
    ("Mor gece", "Violet night", 13, true, BG_LIGHTS, 0, 1, 0.85, 5),
    ("Kahveci", "Café", 18, false, BG_BLEND, 2, 0, 0.95, 6),
    ("Granit", "Granite", 16, true, BG_PLAIN, 1, 1, 1.0, 8),
];

macro_rules! settings {
    ($( $kind:ident $name:ident = $def:expr, $max:expr; )*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Settings { $( pub $name: $kind, )* }
        impl Default for Settings {
            fn default() -> Self { Settings { $( $name: $def, )* } }
        }
        impl Settings {
            pub fn save(&self) -> String {
                let mut s = String::from("ver=3\n");
                $( s += &format!("{}={}\n", stringify!($name), self.$name); )*
                s
            }
            fn put(&mut self, k: &str, v: &str) {
                match k {
                    $( stringify!($name) => if let Ok(x) = v.parse::<$kind>() {
                        if x.fits($max) { self.$name = x }
                    }, )*
                    _ => {}
                }
            }
        }
    };
}

trait Fits {
    fn fits(self, max: f32) -> bool;
}
impl Fits for bool {
    fn fits(self, _: f32) -> bool {
        true
    }
}
impl Fits for u8 {
    fn fits(self, max: f32) -> bool {
        self as f32 <= max
    }
}
impl Fits for usize {
    fn fits(self, max: f32) -> bool {
        self as f32 <= max
    }
}
impl Fits for f32 {
    fn fits(self, max: f32) -> bool {
        self.is_finite() && (0.0..=max).contains(&self)
    }
}

/// Palet dışı, kullanıcının kendi karıştırdığı renk
pub const CUSTOM: usize = ACCENTS.len();

settings! {
    // Dil: 0 = telefonun dili, 1 = Türkçe, 2 = İngilizce
    u8 lang = 0, 2.0;
    bool dark = true, 0.0;
    usize accent = 0, 20.0;
    f32 hue = 0.55, 1.0;
    f32 tone = 0.45, 1.0;
    // Her gün başka renk
    bool daily = false, 0.0;
    u8 bg = BG_AURORA, 11.0;
    // Fotoğraf arka planının karartılması
    f32 dim = 0.2, 1.0;
    // Renk düzeni: 0 tek renk, 1.. style::PALETTES; dağılım: 0 karışık, 1 yukarıdan aşağı
    u8 palette = 0, 8.0;
    u8 spread = 0, 1.0;
    // Kutucuk içinde iki renk arası geçiş
    bool blend = false, 0.0;
    // Alt tuşlar: zemin (0 koyu, 1 tema rengi, 2 saydam), orta işaret, sağ tuşun işi, boy
    u8 nav_style = 0, 3.0;
    u8 nav_mark = 0, 3.0;
    u8 nav_right = 0, 7.0;
    u8 nav_size = 1, 2.0;
    // Geri simgesi (0 ok, 1 açı, 2 üçgen), simge boyu, geri tuşu sağda, basılı tutunca (bars::holds)
    u8 nav_back = 0, 2.0;
    u8 nav_icon = 1, 2.0;
    bool nav_swap = false, 0.0;
    u8 hold_left = 1, 10.0;
    u8 hold_mid = 0, 10.0;
    u8 hold_right = 6, 10.0;
    // Üst çubuk: zemin (0 saydam, 1 sade, 2 tema rengi, 3 siyah), yazı boyu, bildirim simgeleri, alarm, ince saat,
    // üst kenarda pil çizgisi, Windows Phone gibi yalnız saat
    u8 bar_back = 0, 3.0;
    u8 bar_size = 1, 2.0;
    bool bar_notes = true, 0.0;
    bool bar_alarm = true, 0.0;
    bool bar_thin = false, 0.0;
    bool bar_line = false, 0.0;
    bool bar_hide = false, 0.0;
    // Bütün uygulamalarda: üst, alt; üst çubuk aşağı çekilince (0 Android'inki, 1 hızlı düğmeler)
    bool over_bar = false, 0.0;
    bool over_nav = false, 0.0;
    u8 over_pull = 0, 1.0;
    // Yazarken arama önerileri
    bool suggest = true, 0.0;
    // Üst çubukta saatin yeri: 0 sağ, 1 orta, 2 sol
    u8 clock_at = 0, 2.0;
    bool show_date = false, 0.0;
    // Kutucuk adının boyu
    u8 name_size = 1, 2.0;
    // Kutucukların arkasında uçuşanlar (fun::effects sırası) ve yoğunluğu
    u8 fx = 0, 8.0;
    u8 fx_many = 1, 2.0;
    bool fx_front = true, 0.0;
    // Uygulama kutularının canlandırması: 0 yok, 1 ara sıra, 2 sürekli
    u8 app_fx = 1, 2.0;
    // Dokununca: 0 yok, 1 halka, 2 kıvılcım, 3 kalp
    u8 tap_fx = 1, 3.0;
    f32 opacity = 0.8, 1.0;
    // Köşe: 0 = kesik, 1 = köşeli, 2 = yuvarlak
    u8 shape = 0, 2.0;
    u8 shine = 1, 1.0;
    u8 gap = 1, 2.0;
    // Sütun: 0 = 4, 1 = 6, 2 = 8
    u8 grid = 0, 2.0;
    // Arayüz ve simge boyu: 0 = küçük, 1 = normal, 2 = büyük
    u8 scale = 1, 2.0;
    u8 icon = 1, 2.0;
    bool labels = true, 0.0;
    bool bold = false, 0.0;
    bool outline = false, 0.0;
    bool mono = false, 0.0;
    bool live = true, 0.0;
    // Kutucuk hareketi: 0 = dönme, 1 = kayma, 2 = karışık
    // Efekt: 0 dönme, 1 kayma, 2 karışık, 3 göz kırpma, 4 küp, 5 yana dönme, 6 şerit
    u8 flip = 2, 6.0;
    // Kutucuklar ne sıklıkla dönsün: 0 az, 1 normal, 2 sık
    u8 tempo = 1, 2.0;
    // Bilgisi olmayan uygulamalar da büyük simgeli ikinci yüzüne dönsün
    bool back_big = true, 0.0;
    // Ana sayfaya dönünce kutucuklardan dalga geçsin
    bool wave = true, 0.0;
    // Kişiler kutucuğu küçük karelerden oluşsun
    bool mosaic = true, 0.0;
    // Tema: 0 elle, 1 güneş batınca koyu
    u8 auto = 0, 1.0;
    // Menünün sağında harf şeridi; gruplar klasör olarak görünsün
    bool strip = true, 0.0;
    bool folders = true, 0.0;
    // Sol sayfa: kart biçimi (0 renkli, 1 cam, 2 düz), haber dizilişi (0 karışık, 1 liste, 2 büyük, 3 ızgara)
    u8 feed_style = 0, 2.0;
    u8 news_look = 0, 3.0;
    // Haber sayısı: 0 on, 1 yirmi, 2 kırk
    u8 news_count = 1, 2.0;
    bool topics = true, 0.0;
    bool feed_title = true, 0.0;
    // Deprem kartında en küçük büyüklük: 0 3+, 1 4+, 2 5+
    u8 quake = 0, 2.0;
    // Canlılık: 0 = az (pil dostu), 1 = normal, 2 = çok
    u8 motion = 1, 2.0;
    // Pil %15'in altına inince animasyonlar dursun
    // Tasarruf modu: elle, şarj azalınca (power::LEVELS), telefonun tasarrufuyla, arka planı da sadeleştir
    bool eco = false, 0.0;
    bool eco_auto = true, 0.0;
    u8 eco_at = 1, 3.0;
    bool eco_sys = true, 0.0;
    bool eco_plain = true, 0.0;
    bool photos = false, 0.0;
    bool calendar = false, 0.0;
    bool haptic = true, 0.0;
    bool status = true, 0.0;
    bool percent = true, 0.0;
    bool nav = true, 0.0;
    bool hour12 = false, 0.0;
    bool fahrenheit = false, 0.0;
    // İzin varsa hava, bulunulan yere göre
    bool auto_place = true, 0.0;
    // Mağaza uygulamaları kendiliğinden güncellensin
    bool auto_apps = true, 0.0;
    // Kilit ekranı: açık, fotoğraf kaynağı (lock::sources), düzen (lock::looks), bildirim (0 açık, 1 içeriksiz, 2 yok)
    bool lock_on = true, 0.0;
    u8 lock_src = 0, 4.0;
    u8 lock_look = 0, 3.0;
    u8 lock_news = 0, 2.0;
    bool lock_music = true, 0.0;
    bool lock_cam = false, 0.0;
    bool lock_torch = false, 0.0;
    // Yeni sürüm çıkınca telefona bildirim
    bool update_note = true, 0.0;
    // Uygulama menüsü: 0 = liste, 1 = sık liste, 2 = ızgara, 3 = kartlar
    u8 menu = 0, 3.0;
    // Sıra: 0 = A-Z, 1 = gruplar, 2 = çok kullanılan, 3 = yeni
    u8 sort = 0, 3.0;
    // Klavye: 0 = WinKaroid'in, 1 = telefonun
    u8 ime = 0, 1.0;
    // Boşluklar kendiliğinden dolsun
    bool pack = false, 0.0;
    // Yeni sürüm günde iki kez GitHub'dan sorulsun
    bool updates = true, 0.0;
    // Ana sayfanın sonunda ekle ve menü düğmeleri
    bool ends = false, 0.0;
    // Çekmece: 0 = sağ sayfa, 1 = alttan yukarı (klasik Android)
    u8 drawer = 0, 1.0;
    // Sütun (ızgara tarzında): 0 = 4, 1 = 5, 2 = 6
    u8 columns = 0, 2.0;
    // Aşağı çekince / çift dokununca: 0 bildirim, 1 arama, 2 kutu ekle, 3 ayarlar, 4 fener, 5 hiçbir şey, 6 menü, 7 sol sayfa, 8 hızlı düğmeler, 9 tasarruf modu
    u8 pull = 0, 9.0;
    u8 double = 5, 9.0;
    // Kutucuk zemini: 0 tema, 1 uygulamanın kendi zemini, 2 beyaz, 3 siyah, 4 soluk, 5 akıllı
    u8 ground = 5, 5.0;
    // Menüdeki simge zemini: 0 kesik köşe, 1 daire, 2 yuvarlak köşeli
    u8 plate = 0, 2.0;
    // Telefon, mesaj gibi temel uygulamalarda WinKaroid simgeleri
    bool glyphs = true, 0.0;
    // Köşe büyüklüğü ve kenar boşluğu: 0 az, 1 orta, 2 çok
    u8 cut = 1, 2.0;
    u8 margin = 1, 2.0;
    // Kutucuk adının yeri: 0 sol, 1 orta
    u8 align = 0, 1.0;
    // Arka yüzde neler dönsün
    bool back_notif = true, 0.0;
    bool back_usage = false, 0.0;
    bool back_info = true, 0.0;
    bool badge = true, 0.0;
    // Animasyon hızı: 0 yavaş, 1 normal, 2 hızlı
    u8 speed = 1, 2.0;
    // Üst çubukta görünenler
    bool show_signal = true, 0.0;
    bool show_clock = true, 0.0;
    bool show_battery = true, 0.0;
    // Sol sayfa (akış)
    bool feed = true, 0.0;
    bool news_images = true, 0.0;
    // Arama motoru (feed::ENGINES sırası)
    u8 engine = 0, 9.0;
    // Yapay zekâ: 0 kurulu uygulamada aç, 1 Claude, 2 ChatGPT, 3 Gemini (kendi API anahtarınla)
    u8 ai = 0, 3.0;
}

impl Settings {
    pub fn cols(&self) -> i32 {
        [4, 6, 8][self.grid.min(2) as usize]
    }
    /// `day`: 1970'ten gün; "her gün başka renk" için
    pub fn accent(&self, day: i64) -> Color {
        if self.daily {
            return Color::hex(ACCENTS[(day * 7).rem_euclid(ACCENTS.len() as i64) as usize].1);
        }
        match ACCENTS.get(self.accent) {
            Some(c) => Color::hex(c.1),
            None => Color::hsl(self.hue, 0.68, 0.22 + self.tone * 0.42),
        }
    }
    pub fn moving_bg(&self) -> bool {
        !matches!(self.bg, BG_PLAIN | BG_PHOTO | BG_WINDOW | BG_BLEND)
    }
    pub fn photo_bg(&self) -> bool {
        self.bg == BG_PHOTO || self.bg == BG_WINDOW
    }
    pub fn load(s: &str) -> Settings {
        let mut c = Settings::default();
        let ver = |v: &str| s.lines().any(|l| l == v);
        let (v2, v3) = (ver("ver=2"), ver("ver=3"));
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')) {
            // 1.0 ayarlarından yalnız kişisel seçimler taşınır.
            if !v2 && !v3 && !matches!(k, "dark" | "accent" | "six" | "live" | "haptic") {
                continue;
            }
            match k {
                "six" => c.grid = (v == "true") as u8,
                // 2.0: "uygulamalar kendi renginde" kapalıysa tema rengi
                "own_color" => c.ground = if v == "true" { 5 } else { 0 },
                "own" => c.ground = if v == "true" { 5 } else { 0 },
                _ => c.put(k, v),
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_migration() {
        let c = Settings { lang: 2, bg: 3, shape: 2, nav: false, opacity: 0.4, menu: 3, accent: CUSTOM, ..Settings::default() };
        assert_eq!(Settings::load(&c.save()), c);
        let old = Settings::load("dark=false\naccent=5\nsix=true\nwall=true\nown=false\nmono=true\n");
        assert!(!old.dark && old.accent == 5 && old.ground == 5 && !old.mono && old.grid == 1);
        let v2 = Settings::load("ver=2\nown=false\nbg=3\nopacity=NaN\nshape=9\n");
        assert!(v2.ground == 0 && v2.bg == 3 && v2.opacity == 0.8 && v2.shape == 0);
    }
}
