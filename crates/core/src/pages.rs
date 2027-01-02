//! Ayar sayfaları, widget galerisi, kutucuk düzenleyici, seçim listesi ve yazı girişi.
use crate::app::*;
use crate::canvas::{Canvas, Color, Mat, Rect, WHITE};
use crate::extra::{fit, host_id, sample};
use crate::ground;
use crate::layouts;
use crate::grid::{Size, Tile};
use crate::icons as ic;
use crate::kinds::{role, ROLE, ROLES};
use crate::settings::*;
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::view::{app_icon, ease_out, pose, Theme};
use crate::weather as wx;
use crate::widgets::{self, W};

#[path = "shop.rs"]
pub mod shop;

struct Ui<'a> {
    a: &'a App,
    t: &'a Theme,
    s: f32,
    m: f32,
    y: f32,
}

impl Ui<'_> {
    fn off(&self, h: f32) -> bool {
        self.y > self.a.h || self.y + h < 0.0
    }
    fn wide(&self) -> f32 {
        self.a.w - 2.0 * self.m
    }
    fn head(&mut self, cv: &mut Canvas, txt: &str) {
        cv.text(txt, self.m, self.y + 32.0 * self.s, Bold, 16.0 * self.s, self.t.acc);
        self.y += 44.0 * self.s;
    }
    fn text(&mut self, cv: &mut Canvas, txt: &str) {
        let s = self.s;
        let n = cv.paragraph(txt, self.m, self.y + 18.0 * s, Light, 15.0 * s, self.t.dim, self.wide(), 9);
        self.y += (n as f32 * 19.2 + 12.0) * s;
    }
    fn toggle(&mut self, cv: &mut Canvas, label: &str, on: bool, f: Flag) {
        let (s, t, m) = (self.s, self.t, self.m);
        let r = Rect::new(0.0, self.y, self.a.w, 62.0 * s);
        let skip = self.off(r.h);
        self.y += r.h;
        if skip {
            return;
        }
        let hit = Hit::Set(Set::Flag(f));
        pose(self.a, cv, r, hit);
        cv.text_fit(label, m, r.y + 26.0 * s, Light, 19.0 * s, t.fg, r.w - 2.0 * m - 74.0 * s);
        cv.text(if on { l("Açık", "On") } else { l("Kapalı", "Off") }, m, r.y + 46.0 * s, Light, 14.0 * s, t.dim);
        let b = Rect::new(r.w - m - 56.0 * s, r.y + 17.0 * s, 56.0 * s, 25.0 * s);
        cv.frame(b, 1.8 * s, if on { t.acc } else { t.dim });
        if on {
            cv.rect(b.inset(4.0 * s), t.acc);
        }
        let kx = if on { b.x + b.w - 11.0 * s } else { b.x - 1.0 * s };
        cv.rect(Rect::new(kx, b.y - 3.0 * s, 12.0 * s, b.h + 6.0 * s), t.fg);
        cv.hit(r, hit);
        cv.restore();
    }
    /// Yan yana seçenekler; satıra en fazla üç tane sığar.
    fn chips(&mut self, cv: &mut Canvas, label: &str, items: &[&str], sel: usize, id: impl Fn(usize) -> Set) {
        let (s, t) = (self.s, self.t);
        if !label.is_empty() {
            cv.text(label, self.m, self.y + 20.0 * s, Light, 15.0 * s, t.dim);
            self.y += 30.0 * s;
        }
        let (g, h) = (6.0 * s, 40.0 * s);
        let n = items.len().clamp(1, 3);
        let w = (self.wide() - (n - 1) as f32 * g) / n as f32;
        for (i, txt) in items.iter().enumerate() {
            let r = Rect::new(self.m + (i % n) as f32 * (w + g), self.y + (i / n) as f32 * (h + g), w, h);
            let hit = Hit::Set(id(i));
            pose(self.a, cv, r, hit);
            if i == sel {
                cv.rect(r, t.acc);
            } else {
                cv.frame(r, 1.4 * s, t.line);
            }
            let tw = cv.measure(txt, Light, 15.5 * s).min(w - 6.0 * s);
            cv.text_fit(txt, r.cx() - tw / 2.0, r.cy() + 5.5 * s, Light, 15.5 * s, if i == sel { WHITE } else { t.fg }, w - 4.0 * s);
            cv.hit(r, hit);
            cv.restore();
        }
        self.y += items.len().div_ceil(n) as f32 * (h + g) + 10.0 * s;
    }
    fn pick(&mut self, cv: &mut Canvas, label: &str, items: &[&str], sel: u8, p: Pick) {
        self.chips(cv, label, items, sel as usize, |i| Set::Pick(p, i as u8));
    }
    fn button(&mut self, cv: &mut Canvas, label: &str, note: &str, id: Set) {
        let (s, t) = (self.s, self.t);
        let r = Rect::new(self.m, self.y + 6.0 * s, self.wide(), 42.0 * s);
        pose(self.a, cv, r, Hit::Set(id));
        cv.frame(r, 1.8 * s, t.fg);
        let w = cv.measure(label, Light, 17.0 * s).min(r.w - 10.0 * s);
        cv.text_fit(label, r.cx() - w / 2.0, r.cy() + 6.0 * s, Light, 17.0 * s, t.fg, r.w - 8.0 * s);
        cv.hit(r, Hit::Set(id));
        cv.restore();
        let n = if note.is_empty() { 0 } else { cv.paragraph(note, self.m, r.y + r.h + 18.0 * s, Light, 13.5 * s, t.dim, self.wide(), 8) };
        self.y += (58.0 + n as f32 * 17.6) * s;
    }
    fn slider(&mut self, cv: &mut Canvas, label: &str, v: f32, k: Slide, hue: bool) {
        let (s, t) = (self.s, self.t);
        cv.text(label, self.m, self.y + 16.0 * s, Light, 15.0 * s, t.dim);
        let b = Rect::new(self.m, self.y + 36.0 * s, self.wide(), 12.0 * s);
        if hue {
            for i in 0..24 {
                let w = b.w / 24.0;
                cv.rect(Rect::new(b.x + i as f32 * w, b.y, w + 1.0, b.h), Color::hsl(i as f32 / 24.0, 0.7, 0.48));
            }
        } else {
            let b = Rect::new(b.x, b.cy() - 2.5 * s, b.w, 5.0 * s);
            cv.rect(b, t.line);
            cv.rect(Rect::new(b.x, b.y, b.w * v, b.h), t.acc);
        }
        cv.rect(Rect::new(b.x + b.w * v - 6.0 * s, b.cy() - 13.0 * s, 12.0 * s, 26.0 * s), t.fg);
        cv.hit(Rect::new(b.x, b.y - 16.0 * s, b.w, 44.0 * s), Hit::Set(Set::Slide(k)));
        self.y += 74.0 * s;
    }
    /// Alt sayfaya ya da seçime giden satır
    fn go(&mut self, cv: &mut Canvas, icon: char, label: &str, note: &str, id: Set) {
        let (s, t, m) = (self.s, self.t, self.m);
        let r = Rect::new(0.0, self.y, self.a.w, 64.0 * s);
        self.y += r.h;
        pose(self.a, cv, r, Hit::Set(id));
        let b = Rect::new(m, r.y + 9.0 * s, 46.0 * s, 46.0 * s);
        cv.tile(b, 8.0 * s, t.acc, None);
        cv.icon(icon, b.cx(), b.cy(), 26.0 * s, WHITE);
        let x = b.x + b.w + 14.0 * s;
        cv.text_fit(label, x, r.y + 30.0 * s, Light, 20.0 * s, t.fg, r.w - x - 14.0 * s);
        cv.text_fit(note, x, r.y + 50.0 * s, Light, 13.5 * s, t.dim, r.w - x - 14.0 * s);
        cv.hit(r, Hit::Set(id));
        cv.restore();
    }
    /// Ayar listesi satırı: simge, ad ve sağda şimdiki değer
    fn item(&mut self, cv: &mut Canvas, icon: char, label: &str, note: &str, p: Page, warn: bool) {
        let (s, t, m) = (self.s, self.t, self.m);
        let r = Rect::new(m, self.y, self.wide(), 50.0 * s);
        let skip = self.off(r.h);
        self.y += r.h + 2.0 * s;
        if skip {
            return;
        }
        let hit = Hit::Set(Set::Go(p));
        pose(self.a, cv, r, hit);
        cv.rect(r, if warn { Color::hex(0xc2410c) } else { t.fg.a(0.07) });
        let ink = if warn { WHITE } else { t.fg };
        cv.icon(icon, r.x + 25.0 * s, r.cy(), 23.0 * s, if warn { WHITE } else { t.acc.mix(t.fg, 0.2) });
        let nw = cv.measure(note, Light, 14.0 * s).min(r.w * 0.36);
        cv.text_fit(label, r.x + 50.0 * s, r.cy() + 6.5 * s, Light, 18.0 * s, ink, r.w - nw - 92.0 * s);
        cv.text_fit(note, r.x + r.w - nw - 30.0 * s, r.cy() + 5.0 * s, Light, 14.0 * s, if warn { WHITE } else { t.dim }, nw + 1.0);
        cv.icon(ic::CHEVRON_RIGHT, r.x + r.w - 15.0 * s, r.cy(), 19.0 * s, if warn { WHITE } else { t.dim });
        cv.hit(r, hit);
        cv.restore();
    }
    /// Açılıp kapanan, isteğe bağlı yukarı oklu satır
    fn line(&mut self, cv: &mut Canvas, icon: char, label: &str, on: bool, id: Set, up: Option<Set>) {
        let (s, t, m) = (self.s, self.t, self.m);
        let r = Rect::new(0.0, self.y, self.a.w, 50.0 * s);
        self.y += r.h;
        pose(self.a, cv, r, Hit::Set(id));
        let b = Rect::new(m, r.cy() - 11.0 * s, 22.0 * s, 22.0 * s);
        cv.frame(b, 1.8 * s, if on { t.acc } else { t.dim });
        if on {
            cv.rect(b, t.acc);
            cv.icon(ic::CHECK, b.cx(), b.cy(), 20.0 * s, WHITE);
        }
        cv.icon(icon, m + 48.0 * s, r.cy(), 23.0 * s, if on { t.fg } else { t.dim });
        cv.text_fit(label, m + 72.0 * s, r.cy() + 6.5 * s, Light, 18.0 * s, if on { t.fg } else { t.dim }, r.w - 2.0 * m - 126.0 * s);
        cv.hit(r, Hit::Set(id));
        cv.restore();
        if let Some(u) = up {
            let q = Rect::new(r.w - m - 44.0 * s, r.y, 60.0 * s, r.h);
            pose(self.a, cv, q, Hit::Set(u));
            cv.icon(ic::ARROW_UPWARD, r.w - m - 14.0 * s, r.cy(), 23.0 * s, t.fg);
            cv.hit(q, Hit::Set(u));
            cv.restore();
        }
    }
    fn swatches(&mut self, cv: &mut Canvas, sel: Option<usize>, extra: bool, id: impl Fn(usize) -> Set) {
        let (s, t) = (self.s, self.t);
        let gap = 7.0 * s;
        let z = (self.wide() - 4.0 * gap) / 5.0;
        let zh = 54.0 * s;
        let n = ACCENTS.len() + extra as usize;
        for i in 0..n {
            let r = Rect::new(self.m + (i % 5) as f32 * (z + gap), self.y + (i / 5) as f32 * (zh + gap), z, zh);
            let (name, c) = match ACCENTS.get(i) {
                Some(c) => (l(c.0, ACCENTS_EN[i]), Color::hex(c.1)),
                None => (l("Kendi rengim", "My own"), Settings { accent: CUSTOM, daily: false, ..self.a.cfg.clone() }.accent(0)),
            };
            let hit = Hit::Set(id(i));
            pose(self.a, cv, r, hit);
            cv.tile(r, 9.0 * s, c, None);
            cv.text_fit(name, r.x + 6.0 * s, r.y + r.h - 7.0 * s, Light, 11.0 * s, WHITE, r.w - 8.0 * s);
            if sel == Some(i) {
                cv.icon(ic::CHECK, r.x + 16.0 * s, r.y + 17.0 * s, 20.0 * s, WHITE);
                cv.frame(r, 2.0 * s, t.fg);
            }
            cv.hit(r, hit);
            cv.restore();
        }
        self.y += n.div_ceil(5) as f32 * (zh + gap) + 8.0 * s;
    }
}

pub(crate) fn title(a: &App, p: Page) -> String {
    match p {
        Page::Index => l("ayarlar", "settings"),
        Page::About => l("hakkında", "about"),
        Page::Store | Page::Goods => l("mağaza", "store"),
        Page::Run => "",
        Page::Power => l("pil ve performans", "battery and speed"),
        Page::Center => l("hızlı düğmeler", "quick actions"),
        Page::Lock => l("kilit ekranı", "lock screen"),
        Page::Look => l("tema ve renk", "theme and colour"),
        Page::Icons => l("zemin ve simge", "backgrounds and icons"),
        Page::Faces => l("canlı kutucuklar", "live tiles"),
        Page::Weather => l("hava durumu", "weather"),
        Page::Net => l("internet", "internet"),
        Page::Back => l("arka plan", "background"),
        Page::Tiles => l("kutucuk biçimi", "tile shape"),
        Page::Menu => l("uygulama menüsü", "app menu"),
        Page::Roles => l("uygulamalarım", "my apps"),
        Page::Bars => l("üst ve alt çubuk", "bars"),
        Page::Typing => l("dil ve klavye", "language and keyboard"),
        Page::System => l("izinler ve sistem", "permissions and system"),
        Page::Layouts => l("hazır düzenler", "ready layouts"),
        Page::Gallery => l("kutu ekle", "add a tile"),
        Page::Feed => l("sol sayfa", "left page"),
        Page::Ai => l("yapay zekâ", "AI"),
        Page::Moves => l("hareketler", "gestures"),
        Page::Choose => return a.items_title.clone(),
        Page::Tile(_) => l("kutucuğu düzenle", "edit tile"),
    }
    .into()
}

pub(crate) fn page_icon(p: Page) -> char {
    match p {
        Page::Lock => ic::LOCK,
        Page::Look => ic::PALETTE,
        Page::Back => ic::WALLPAPER,
        Page::Tiles => ic::VIEW_MODULE,
        Page::Icons => ic::STYLE,
        Page::Faces => ic::ANIMATION,
        Page::Layouts => ic::DASHBOARD,
        Page::Gallery => ic::WIDGETS,
        Page::Menu => ic::APPS,
        Page::Feed => ic::NEWSPAPER,
        Page::Bars => ic::VIEW_AGENDA,
        Page::Ai => ic::AUTO_AWESOME,
        Page::Weather => ic::PARTLY_CLOUDY_DAY,
        Page::Roles => ic::STAR,
        Page::Moves => ic::TOUCH_APP,
        Page::Typing => ic::KEYBOARD,
        Page::Net => ic::WIFI,
        Page::System => ic::SECURITY,
        Page::About => ic::INFO,
        Page::Store | Page::Goods => ic::STOREFRONT,
        Page::Power => ic::ENERGY_SAVINGS_LEAF,
        Page::Center => ic::TOUCH_APP,
        _ => ic::SETTINGS,
    }
}

/// Ayarlarda arama: (sayfa, Türkçe, İngilizce)
const FIND: [(Page, &str, &str); 107] = [
    (Page::Power, "Tasarruf modu, pil, şarj azalınca", "Battery saver, low battery"), (Page::Power, "RAM, işlemci ve pil ölçümü, hız testi", "RAM, CPU and battery test, speed"), (Page::Moves, "Hızlı düğmeler, eylem merkezi", "Quick actions, action center"),
    (Page::Look, "Renk düzeni, çok renkli kutular", "Colour scheme, multicolour tiles"), (Page::Look, "Benim temalarım, tema sakla", "My themes, save theme"), (Page::Look, "Renk geçişi", "Colour blend"), (Page::Back, "Fotoğrafı karart", "Dim photo"), (Page::Bars, "Orta tuş, sağ tuş, alt çubuk rengi", "Middle key, right key, bottom bar colour"), (Page::Bars, "Saatin yeri, tarih", "Clock position, date"), (Page::Layouts, "Yedek al, geri yükle", "Back up, restore"), (Page::Tiles, "Ad boyu", "Name size"),
    (Page::About, "Güncelleme, yeni sürüm", "Update, new version"), (Page::About, "Hakkında, GitHub, açık kaynak", "About, GitHub, open source"), (Page::About, "Bağış, kahve ısmarla", "Donate, buy a coffee"),
    (Page::Gallery, "Altın fiyatı, tarihte bugün", "Gold price, on this day"), (Page::Gallery, "Pil grafiği, hava grafiği", "Battery graph, weather graph"), (Page::Gallery, "Yapraklı saat, fotoğraflı saat", "Flip clock, photo clock"),
    (Page::Back, "Kar, yağmur, havai fişek efekti", "Snow, rain, fireworks effect"), (Page::Back, "Dokunma efekti", "Touch effect"), (Page::Faces, "Uygulama animasyonları", "App animations"),
    (Page::Gallery, "Namaz vakitleri", "Prayer times"), (Page::Gallery, "Ücretsiz oyunlar, YouTube abone sayacı", "Free games, YouTube subscribers"),
    (Page::Net, "İnternet izni ve bağlantı sınama", "Internet permission and test"),
    (Page::Look, "Hazır temalar", "Themes"), (Page::Look, "Vurgu rengi", "Accent colour"), (Page::Look, "Koyu tema", "Dark theme"),
    (Page::Look, "Gün batınca koyu tema", "Dark after sunset"), (Page::Look, "Her gün başka renk", "New colour every day"), (Page::Look, "Rengi fotoğraftan al", "Colour from photo"),
    (Page::Back, "Hareketli arka plan", "Moving background"), (Page::Back, "Fotoğraf arka planı", "Photo background"), (Page::Back, "Kutucuk saydamlığı", "Tile opacity"),
    (Page::Tiles, "Köşe biçimi", "Corners"), (Page::Tiles, "Satırdaki kutu sayısı", "Tiles per row"), (Page::Tiles, "Aralık ve kenar boşluğu", "Spacing and margins"),
    (Page::Tiles, "Yazı boyu", "Text size"), (Page::Tiles, "Simge boyu", "Icon size"), (Page::Tiles, "Kutucuk adları", "Tile names"), (Page::Tiles, "Boşlukları doldur", "Fill gaps"),
    (Page::Icons, "Uygulama zemini: beyaz, siyah, kendi rengi", "App background: white, black, own colour"), (Page::Icons, "WinKaroid simgeleri", "WinKaroid icons"), (Page::Icons, "Tek renk simgeler", "One-colour icons"),
    (Page::Icons, "Menüdeki simge biçimi: daire, yuvarlak", "Menu icon shape: circle, rounded"),
    (Page::Faces, "Dönme efekti: küp, şerit, göz kırpma", "Turn effect: cube, strips, peek"), (Page::Faces, "Efekt sıklığı", "Effect frequency"), (Page::Faces, "Kaç kez açıldı", "Times opened"),
    (Page::Faces, "Bildirim metni ve sayısı", "Notification text and count"), (Page::Faces, "Dalga efekti", "Wave effect"), (Page::Faces, "Kişiler mozaiği", "People mosaic"), (Page::Faces, "Hareket miktarı ve pil", "Motion amount and battery"),
    (Page::Faces, "Galeri kutusunda fotoğraflar", "Photos on Gallery tile"), (Page::Faces, "Takvim etkinliği", "Calendar event"),
    (Page::Layouts, "Hazır düzenler", "Ready layouts"), (Page::Layouts, "Önceki düzene dön", "Previous layout"),
    (Page::Gallery, "Widget ekle", "Add a widget"), (Page::Gallery, "Başka uygulamanın widget'ı", "Another app's widget"),
    (Page::Menu, "Klasik Android menüsü", "Classic Android menu"), (Page::Menu, "Harf şeridi (alfabe)", "Letter strip (alphabet)"), (Page::Menu, "Gruplar ve klasörler", "Groups and folders"),
    (Page::Menu, "Liste, ızgara, kart görünümü", "List, grid, cards"), (Page::Menu, "Sıralama", "Order"), (Page::Menu, "Gizli uygulamalar", "Hidden apps"),
    (Page::Feed, "Arama motoru", "Search engine"), (Page::Feed, "Haber kaynakları", "News sources"), (Page::Feed, "Haber görünümü ve sayısı", "News look and count"), (Page::Feed, "Kart sırası", "Card order"),
    (Page::Feed, "Son depremler", "Earthquakes"), (Page::Feed, "Sık girdiğim siteler", "My sites"), (Page::Feed, "Sol sayfayı kapat", "Turn off left page"), (Page::Feed, "Haber konuları", "News topics"),
    (Page::Bars, "Durum çubuğu: saat, pil, şebeke", "Status bar: clock, battery, signal"), (Page::Bars, "Alt tuşlar", "Bottom keys"), (Page::Bars, "Pil yüzdesi", "Battery percentage"),
    (Page::Ai, "Claude, ChatGPT, Gemini", "Claude, ChatGPT, Gemini"), (Page::Ai, "API anahtarı", "API key"),
    (Page::Weather, "Şehir", "City"), (Page::Weather, "Fahrenhayt", "Fahrenheit"), (Page::Typing, "12 saat düzeni", "12-hour clock"),
    (Page::Roles, "Telefon, galeri, tarayıcı uygulaması", "Phone, gallery, browser app"), (Page::Roles, "Varsayılan müzik ve harita", "Default music and maps"),
    (Page::Moves, "Aşağı çekme", "Pull down"), (Page::Moves, "Çift dokunma", "Double tap"), (Page::Moves, "Animasyon hızı", "Animation speed"), (Page::Moves, "Titreşim", "Vibration"),
    (Page::Typing, "Dil", "Language"), (Page::Typing, "Klavye: Gboard, SwiftKey", "Keyboard: Gboard, SwiftKey"),
    (Page::Bars, "Çubukları bütün uygulamalarda kullan, telefonun çubuklarını gizle", "Use the bars in every app, hide the phone's bars"), (Page::Bars, "Tuşu basılı tutunca", "Hold a key"), (Page::Bars, "Bildirim simgeleri, pil çizgisi", "Notification icons, battery line"), (Page::Bars, "Geri simgesi, tuşların yeri", "Back icon, key order"), (Page::Feed, "Arama önerileri", "Search suggestions"),
    (Page::Lock, "Kilit ekranı, Windows Phone kilidi", "Lock screen, Windows Phone lock"), (Page::Lock, "Kilit ekranı fotoğrafı, günün fotoğrafı, manzara", "Lock screen photo, daily photo, scenery"), (Page::Lock, "Ayrıntılı durum, hızlı durum", "Detailed status, quick status"), (Page::About, "Güncelleme bildirimi", "Update notification"),
    (Page::System, "Bildirim izni", "Notification access"), (Page::System, "Uygulama izinleri: alarm, konum, üstte gösterme", "App permissions: alarm, location, overlay"), (Page::Weather, "Konumuma göre hava", "Weather by location"), (Page::System, "Varsayılan ana ekran", "Default home app"), (Page::System, "Sıfırla", "Reset"), (Page::System, "Uygulama bilgisi", "App info"),
    (Page::Net, "Veri kullanımını kısıtla", "Restrict data usage"), (Page::Weather, "Hava gelmiyor", "Weather missing"), (Page::Menu, "Alttan açılan menü", "Menu from the bottom"),
    (Page::Menu, "Sütun sayısı", "Columns"), (Page::Feed, "Kart biçimi: renkli, cam, düz", "Card style: colour, glass, plain"), (Page::Faces, "Büyük simgeli arka yüz", "Big icon back face"),
];
pub(crate) fn find(q: &str) -> Vec<(Page, &'static str)> {
    let q = tr::fold(q.trim());
    let words: Vec<&str> = q.split_whitespace().collect();
    FIND.iter()
        .filter(|f| {
            // İki dilde de aranabilir.
            let hay = format!("{} {}", tr::fold(f.1), tr::fold(f.2));
            words.iter().all(|w| hay.contains(w))
        })
        .map(|f| (f.0, l(f.1, f.2)))
        .take(14)
        .collect()
}

pub(crate) fn draw(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let f = ease_out(a.settings_a);
    cv.save();
    cv.fade(f);
    cv.transform(Mat::rotate3d(0.0, -(1.0 - f) * 0.8, 0.0, a.h / 2.0, a.w / 2.0, a.h / 2.0, a.w * 2.4));
    cv.rect(Rect::new(-a.w, -a.h, a.w * 3.0, a.h * 3.0), t.bg);
    if !a.stack.is_empty() {
        cv.hit(Rect::new(0.0, 0.0, a.w, a.h), Hit::Page);
    }
    // Sayfa değişince içerik yandan kayarak girer.
    let turn = ease_out(a.turn);
    cv.save();
    if turn < 1.0 {
        cv.transform(Mat::translate((1.0 - turn) * a.w * 0.25, 0.0));
        cv.fade(turn);
    }
    if a.shown == Page::Run {
        a.draw_mini(cv);
        cv.restore();
        cv.restore();
        return;
    }
    let sc = a.set.shown();
    let m = 20.0 * s;
    let mut u = Ui { a, t, s, m, y: a.top - sc };
    let shop = matches!(a.shown, Page::Store | Page::Goods);
    if !shop {
    cv.text("WINKAROID", m, u.y + 30.0 * s, Bold, 14.0 * s, t.acc);
    let name = title(a, a.shown);
    let mut z = 46.0 * s;
    while z > 22.0 * s && cv.measure(&name, Light, z) > a.w - 2.0 * m {
        z -= 2.0 * s;
    }
    cv.text_fit(&name, m - 2.0 * s, u.y + 76.0 * s + sc.max(0.0) * 0.25, Light, z, t.fg.a(1.0 - sc / (90.0 * s)), a.w - m);
    u.y += 100.0 * s;
    }
    let c = &a.cfg;
    match a.shown {
        Page::Index => {
            // Ayarlarda ara
            let b = Rect::new(m, u.y, u.wide(), 48.0 * s);
            pose(a, cv, b, Hit::Set(Set::Find));
            cv.rect(b, t.fg.a(0.10));
            cv.icon(ic::SEARCH, b.x + 25.0 * s, b.cy(), 22.0 * s, t.dim);
            cv.text_fit(l("Ayarlarda ara", "Search settings"), b.x + 48.0 * s, b.cy() + 6.0 * s, Light, 17.5 * s, t.dim, b.w - 60.0 * s);
            cv.hit(b, Hit::Set(Set::Find));
            cv.restore();
            u.y += 62.0 * s;
            let ready;
            let mut need: Vec<(Page, &str)> = vec![];
            if a.cut_off() || (!a.live.net.up && !a.live.err.is_empty()) {
                need.push((Page::Net, if a.cut_off() { l("WinKaroid'in internet izni kapalı", "Internet is blocked for WinKaroid") } else { l("Bağlantı yok", "No connection") }));
            }
            if !a.notif_access {
                need.push((Page::System, l("Bildirim erişimi verilmemiş", "Notification access is off")));
            }
            if !a.shop.have.is_empty() && a.perms != 0 && a.perms & 7 != 7 {
                need.push((Page::System, l("Alarm ve radyo için izin eksik", "Alarm and radio need permissions")));
            }
            if !a.is_default {
                need.push((Page::System, l("WinKaroid varsayılan ana ekran değil", "WinKaroid is not the default home")));
            }
            if let Some(r) = &a.update.found {
                ready = format!("{} {}", l("Yeni sürüm hazır:", "New version:"), crate::update::name(r.version));
                need.insert(0, (Page::About, &ready));
            }
            if !need.is_empty() {
                u.head(cv, l("İlgini bekleyenler", "Needs attention"));
                for (p, x) in need {
                    u.item(cv, match p { Page::Net => ic::WIFI_OFF, Page::About => ic::DOWNLOAD, _ => ic::INFO }, x, if p == Page::About { l("güncelle", "update") } else { l("düzelt", "fix") }, p, true);
                }
                u.y += 14.0 * s;
            }
            let theme = THEMES.iter().find(|p| p.2 == c.accent && p.3 == c.dark && p.4 == c.bg && p.8 == c.palette).map_or("", |p| l(p.0, p.1)).to_string();
            let color = ACCENTS.get(c.accent).map_or(l("Kendi rengim", "My own"), |x| l(x.0, ACCENTS_EN[c.accent]));
            let look = if theme.is_empty() { color.to_string() } else { theme };
            let bg = backgrounds()[c.bg.min(11) as usize];
            let effect = effects()[c.flip.min(6) as usize];
            let menu = if c.drawer == 1 { l("Alttan", "Bottom") } else { l("Sağda", "Right") };
            let engine = crate::feed::ENGINES[(c.engine as usize).min(crate::feed::ENGINES.len() - 1)].0;
            let city = a.city.as_ref().map_or(l("Şehir seç", "Choose city"), |x| x.0.split(',').next().unwrap_or(""));
            let net = if a.cut_off() { l("Kapalı", "Blocked") } else if a.live.net.up { l("Çalışıyor", "Working") } else { l("Yok", "None") };
            type Group<'a> = (&'a str, Vec<(Page, &'a str)>);
            let groups: [Group; 4] = [
                (l("Görünüm", "Look"), vec![(Page::Look, look.as_str()), (Page::Lock, if c.lock_on { crate::lock::looks()[c.lock_look.min(3) as usize] } else { l("Kapalı", "Off") }), (Page::Back, bg), (Page::Tiles, ["4", "6", "8"][c.grid.min(2) as usize]), (Page::Icons, ground::names()[c.ground.min(5) as usize]), (Page::Faces, effect)]),
                (l("Sayfalar", "Pages"), vec![(Page::Store, ""), (Page::Layouts, ""), (Page::Gallery, ""), (Page::Menu, menu), (Page::Feed, if c.feed { engine } else { l("Kapalı", "Off") }), (Page::Bars, "")]),
                (l("Akıllı", "Smart"), vec![(Page::Ai, a.service().map_or("", |x| x.1.name)), (Page::Weather, city), (Page::Roles, "")]),
                (l("Telefon", "Phone"), vec![(Page::Moves, ""), (Page::Typing, if tr::english() { "English" } else { "Türkçe" }), (Page::Net, net), (Page::Power, if a.saving() { l("Tasarruf açık", "Saver on") } else { "" }), (Page::System, ""), (Page::About, env!("CARGO_PKG_VERSION"))]),
            ];
            for (name, v) in groups {
                u.head(cv, name);
                for (p, note) in v {
                    let x = title(a, p);
                    let mut ch = x.chars();
                    let x = ch.next().map(|f| tr::upper(f).to_string() + ch.as_str()).unwrap_or_default();
                    u.item(cv, page_icon(p), &x, note, p, false);
                }
                u.y += 14.0 * s;
            }
        }
        Page::Store | Page::Goods => shop::draw(&mut u, cv),
        Page::Run => {}
        Page::Net => net(&mut u, cv),
        Page::About => about(&mut u, cv),
        Page::Power => power(&mut u, cv),
        Page::Center => center(&mut u, cv),
        Page::Layouts => {
            u.text(cv, l("Düzen seçince şimdiki ana sayfan saklanır; aşağıdan geri alabilirsin.", "Your current home page is kept when you pick a layout; undo it below."));
            let (g, w) = (12.0 * s, (u.wide() - 12.0 * s) / 2.0);
            let h = w * 1.62;
            for i in 0..layouts::COUNT {
                let r = Rect::new(m + (i % 2) as f32 * (w + g), u.y + (i / 2) as f32 * (h + g), w, h);
                if r.y > a.h || r.y + r.h < 0.0 {
                    continue;
                }
                let hit = Hit::Set(Set::Layout(i as u8));
                pose(a, cv, r, hit);
                cv.rect(r, t.fg.a(0.08));
                thumb(a, cv, t, i, Rect::new(r.x + 10.0 * s, r.y + 10.0 * s, w - 20.0 * s, h - 66.0 * s));
                let (n, d) = layouts::name(i);
                cv.text_fit(n, r.x + 10.0 * s, r.y + h - 31.0 * s, Light, 18.0 * s, t.fg, w - 16.0 * s);
                cv.text_fit(d, r.x + 10.0 * s, r.y + h - 12.0 * s, Light, 12.0 * s, t.dim, w - 16.0 * s);
                cv.hit(r, hit);
                cv.restore();
            }
            u.y += layouts::COUNT.div_ceil(2) as f32 * (h + g);
            if a.undo.is_some() {
                u.y += 10.0 * s;
                u.button(cv, l("önceki düzene dön", "bring back previous layout"), "", Set::Undo);
            }
            u.y += 10.0 * s;
            u.head(cv, l("Yedek", "Backup"));
            u.button(cv, l("yedeği panoya kopyala", "copy a backup"), l("Ana sayfan, notların, ayarların, grupların ve temaların tek bir metin olur. Kendine mesaj at ya da bir nota yapıştır. API anahtarın ve bildirimlerin içinde yoktur.", "Your home page, notes, settings, groups and themes become one text. Send it to yourself or paste it into a note. It has no API keys and no notifications."), Set::Backup);
            u.button(cv, l("panodaki yedeği geri yükle", "restore from clipboard"), l("Önce yedek metninin tamamını kopyala. Şimdiki düzen \"önceki düzene dön\" ile geri gelir.", "Copy the whole backup text first. \"Bring back previous layout\" undoes the home page."), Set::Unpack);
        }
        Page::Look => {
            u.head(cv, l("Hazır temalar", "Themes"));
            let (g, w) = (8.0 * s, (u.wide() - 16.0 * s) / 3.0);
            let h = w * 0.72;
            for (i, p) in THEMES.iter().enumerate() {
                let r = Rect::new(m + (i % 3) as f32 * (w + g), u.y + (i / 3) as f32 * (h + g), w, h);
                let hit = Hit::Set(Set::Theme(i));
                pose(a, cv, r, hit);
                let acc = Color::hex(ACCENTS[p.2].1);
                let bg = if p.3 { Color::hex(0x101010) } else { Color::hex(0xf4f4f4) };
                cv.rect(r, if p.4 == BG_PLAIN { bg } else { bg.mix(acc, 0.32) });
                let was = (cv.shape, cv.shine);
                (cv.shape, cv.shine) = (p.5, p.6 == 1);
                let k = (h - 34.0 * s) / 2.0;
                let many = (p.8 as usize).checked_sub(1).map(|k| crate::style::PALETTES[k].2.map(Color::hex));
                for (n, (x, y, z)) in [(0.0, 0.0, 2.0), (2.2, 0.0, 1.0), (2.2, 1.1, 1.0), (3.3, 0.0, 2.0)].into_iter().enumerate() {
                    let acc = many.map_or(acc, |m| m[n]);
                    let q = Rect::new(r.x + 8.0 * s + x * k * 0.52, r.y + 8.0 * s + y * k * 0.52, z * k * 0.52, z * k * 0.52);
                    cv.tile(q, 4.0 * s, acc.a(p.7), None);
                }
                (cv.shape, cv.shine) = was;
                cv.text_fit(l(p.0, p.1), r.x + 8.0 * s, r.y + h - 8.0 * s, Light, 13.0 * s, if p.3 { WHITE } else { Color::hex(0x111111) }, w - 12.0 * s);
                cv.hit(r, hit);
                cv.restore();
            }
            u.y += THEMES.len().div_ceil(3) as f32 * (h + g) + 10.0 * s;
            u.head(cv, l("Benim temalarım", "My themes"));
            for i in 0..crate::style::SLOTS {
                let r = Rect::new(m + i as f32 * (w + g), u.y, w, 62.0 * s);
                let hit = Hit::Set(Set::Mine(i, false));
                pose(a, cv, r, hit);
                match &a.mine[i] {
                    Some(v) => {
                        let z = crate::style::dress(c, v);
                        let acc = z.accent(a.today());
                        cv.rect(r, if z.dark { Color::hex(0x101010) } else { Color::hex(0xf4f4f4) }.mix(acc, 0.25));
                        let p = crate::style::palette(&z).unwrap_or([acc; 5]);
                        for (k, c) in p.iter().enumerate() {
                            let q = (r.w - 16.0 * s) / 5.0;
                            cv.rect(Rect::new(r.x + 8.0 * s + k as f32 * q, r.y + 8.0 * s, q - 2.0 * s, 22.0 * s), *c);
                        }
                        cv.text_fit(&format!("{} {}", l("Temam", "Mine"), i + 1), r.x + 8.0 * s, r.y + 52.0 * s, Light, 14.0 * s, if z.dark { WHITE } else { Color::hex(0x111111) }, w - 12.0 * s);
                    }
                    None => {
                        cv.frame(r, 1.4 * s, t.line);
                        cv.icon(ic::ADD, r.cx(), r.y + 23.0 * s, 24.0 * s, t.dim);
                        let x = l("sakla", "save");
                        let tw = cv.measure(x, Light, 14.0 * s);
                        cv.text(x, r.cx() - tw / 2.0, r.y + 52.0 * s, Light, 14.0 * s, t.dim);
                    }
                }
                cv.hit(r, hit);
                cv.restore();
            }
            u.y += 72.0 * s;
            if a.mine.iter().any(|x| x.is_some()) {
                u.chips(cv, l("Şimdiki görünümü üstüne yaz", "Overwrite with the current look"), &["1", "2", "3"], 9, |i| Set::Mine(i, true));
            } else {
                u.text(cv, l("Boş bir kutuya dokun: şimdiki renk, arka plan ve biçim orada saklanır.", "Tap an empty box to keep the current colours, background and shapes there."));
            }
            u.head(cv, l("Renk düzeni", "Colour scheme"));
            let mut names = vec![l("Tek renk", "One colour")];
            names.extend(crate::style::PALETTES.iter().map(|p| l(p.0, p.1)));
            u.pick(cv, "", &names, c.palette, Pick::Palette);
            // Örnek: seçilen düzenle bir sıra kutu
            let z = (u.wide() - 20.0 * s) / 5.0;
            for i in 0..5 {
                let mut x = Tile::new(0, crate::grid::What::App("karo:w:tarih".into()), Size::Small);
                (x.uid, x.col, x.row) = (0, if c.spread == 0 { i } else { 0 }, if c.spread == 0 { 0 } else { i * 3 });
                let g = crate::view::ground(a, &x, t.acc);
                cv.tile4(Rect::new(m + i as f32 * (z + 5.0 * s), u.y, z, z * 0.7), 9.0 * s, g.c, None);
            }
            u.y += z * 0.7 + 14.0 * s;
            if c.palette > 0 {
                u.pick(cv, l("Dağılım", "Arrangement"), &[l("Karışık", "Mixed"), l("Yukarıdan aşağı", "Top to bottom")], c.spread, Pick::Spread);
            }
            u.toggle(cv, l("Kutucuk içinde renk geçişi", "Blend colours inside tiles"), c.blend, Flag::Blend);
            u.text(cv, l("Tema rengindeki kutularda görünür. Bütün uygulamalara yaymak için zemin ve simge sayfasında \"Tema rengi\"ni seç.", "Shows on tiles that use the theme colour. To cover every app, choose \"Theme colour\" on the backgrounds and icons page."));
            u.head(cv, l("Vurgu rengi", "Accent colour"));
            u.swatches(cv, (!c.daily).then_some(c.accent), true, Set::Accent);
            if c.accent == CUSTOM {
                u.slider(cv, l("Renk", "Hue"), c.hue, Slide::Hue, true);
                u.slider(cv, l("Açıklık", "Lightness"), c.tone, Slide::Tone, false);
            }
            u.toggle(cv, l("Her gün başka renk", "A new colour every day"), c.daily, Flag::Daily);
            u.button(cv, l("rengi fotoğraftan al", "take colour from photo"), l("Arka plan fotoğrafının en canlı rengi kullanılır; fotoğraf yoksa önce seçtirir.", "Uses the liveliest colour of your background photo; asks for one first if needed."), Set::FromPhoto);
            u.pick(cv, l("Koyu ve açık", "Dark and light"), &[l("Ben seçerim", "I choose"), l("Gün batınca koyu", "Dark after sunset")], c.auto, Pick::Auto);
            if c.auto == 0 {
                u.toggle(cv, l("Koyu tema", "Dark theme"), c.dark, Flag::Dark);
            }

        }
        Page::Back => {
            u.pick(cv, l("Kutucukların arkasında", "Behind the tiles"), &backgrounds(), c.bg, Pick::Bg);
            if c.photo_bg() {
                u.button(cv, l("fotoğraf seç", "choose photo"), l("İzin istemez; WinKaroid yalnız seçtiğin resmi görür.", "No permission needed; WinKaroid only sees the picture you pick."), Set::PickWall);
                if c.bg == crate::settings::BG_PHOTO {
                    u.slider(cv, l("Fotoğrafı karart", "Dim the photo"), c.dim, Slide::Dim, false);
                }
            }
            u.pick(cv, l("Uçuşan efekt", "Floating effect"), &crate::fun::effects(), c.fx, Pick::Fx);
            if c.fx > 0 {
                u.pick(cv, l("Efekt yoğunluğu", "Effect amount"), &[l("Az", "Low"), l("Normal", "Normal"), l("Çok", "High")], c.fx_many, Pick::FxMany);
            }
            if c.fx > 0 {
                u.toggle(cv, l("Kutuların önünden geçsin", "Pass in front of tiles"), c.fx_front, Flag::FxFront);
            }
            u.pick(cv, l("Dokununca", "When you touch"), &[l("Yok", "None"), l("Halka", "Ring"), l("Kıvılcım", "Sparks"), l("Kalp", "Hearts")], c.tap_fx, Pick::TapFx);
            if c.bg != BG_PLAIN {
                u.slider(cv, l("Kutucuk yoğunluğu", "Tile opacity"), c.opacity, Slide::Opacity, false);
            }
        }
        Page::Icons => {
            u.pick(cv, l("Uygulama kutularının zemini", "Background of app tiles"), &ground::names(), c.ground, Pick::Ground);
            // Örnek: seçilen zeminle ilk dört uygulama
            let ids: Vec<&str> = a.apps.iter().filter(|x| a.glyph(&x.id).is_none() && a.icons.contains_key(&x.id)).take(4).map(|x| x.id.as_str()).collect();
            let z = (u.wide() - 18.0 * s) / 4.0;
            for (i, id) in ids.iter().enumerate() {
                let mut x = Tile::new(0, crate::grid::What::App((*id).into()), Size::Medium);
                x.uid = 0;
                preview(a, cv, t, &x, Rect::new(m + i as f32 * (z + 6.0 * s), u.y, z, z));
            }
            u.y += if ids.is_empty() { 0.0 } else { z + 10.0 * s };
            u.text(cv, l("Akıllı: tek renkli simgeler renkli olarak beyaz zeminde, geçişli zeminler olduğu gibi, temel uygulamalar tema renginde. Tek bir kutucuğun zeminini de ayrıca seçebilirsin.", "Smart: single-colour icons are coloured on white, gradients stay as they are, basic apps use the theme. You can also set each tile on its own."));
            u.toggle(cv, l("WinKaroid simgeleri (telefon, mesaj...)", "WinKaroid icons for basic apps"), c.glyphs, Flag::Glyphs);
            u.toggle(cv, l("Bütün simgeler tek renk", "All icons in one colour"), c.mono, Flag::Mono);
            u.pick(cv, l("Menüde ve klasörlerde simge biçimi", "Icon shape in menu and folders"), &[l("Kesik köşe", "Cut corner"), l("Daire", "Circle"), l("Yuvarlak köşe", "Rounded")], c.plate, Pick::Plate);
        }
        Page::Tiles => {
            u.head(cv, l("Biçim", "Shape"));
            u.pick(cv, l("Köşe", "Corner"), &[l("Kesik", "Cut"), l("Köşeli", "Square"), l("Yuvarlak", "Round")], c.shape, Pick::Shape);
            u.pick(cv, l("Köşe büyüklüğü", "Corner size"), &[l("Az", "Small"), l("Orta", "Medium"), l("Çok", "Large")], c.cut, Pick::Cut);
            u.pick(cv, l("Yüzey", "Surface"), &[l("Düz", "Flat"), l("Parlak", "Glossy")], c.shine, Pick::Shine);
            u.pick(cv, l("Satırdaki kutu sayısı", "Tiles per row"), &["4", "6", "8"], c.grid, Pick::Grid);
            u.pick(cv, l("Aralık", "Spacing"), &[l("Dar", "Tight"), l("Orta", "Medium"), l("Geniş", "Wide")], c.gap, Pick::Gap);
            u.pick(cv, l("Kenar boşluğu", "Side margin"), &[l("Dar", "Tight"), l("Orta", "Medium"), l("Geniş", "Wide")], c.margin, Pick::Margin);
            u.toggle(cv, l("Boşluklar kendiliğinden dolsun", "Fill gaps automatically"), c.pack, Flag::Pack);
            u.head(cv, l("Yazı ve simge boyu", "Text and icon size"));
            u.pick(cv, l("Simge boyu", "Icon size"), &[l("Küçük", "Small"), l("Orta", "Medium"), l("Büyük", "Large")], c.icon, Pick::Icon);
            u.pick(cv, l("Yazı ve arayüz boyu", "Text and interface size"), &[l("Küçük", "Small"), l("Orta", "Medium"), l("Büyük", "Large")], c.scale, Pick::Scale);
            u.toggle(cv, l("Kutucuk adları", "Tile names"), c.labels, Flag::Labels);
            if c.labels {
                u.pick(cv, l("Ad boyu", "Name size"), &[l("Küçük", "Small"), l("Orta", "Medium"), l("Büyük", "Large")], c.name_size, Pick::NameSize);
            }
            u.toggle(cv, l("Sayfa sonunda ok ve artı", "Arrow and plus at the end"), c.ends, Flag::Ends);
            u.text(cv, l("Kapalıyken: menü için kaydır, kutu eklemek için boş yere basılı tut.", "When off: swipe for the menu, hold an empty spot to add tiles."));
            u.pick(cv, l("Adın yeri", "Name position"), &[l("Sol", "Left"), l("Orta", "Centre")], c.align, Pick::Align);
            u.toggle(cv, l("Kalın adlar", "Bold names"), c.bold, Flag::Bold);
            u.toggle(cv, l("Çerçeve", "Outline"), c.outline, Flag::Outline);
            u.text(cv, l("Tek bir kutucuğun adını, rengini ve boyunu değiştirmek için ana sayfada ona basılı tutup kaleme dokun.", "To change one tile's name, colour or size, hold it on the home page and tap the pencil."));
        }
        Page::Menu => {
            u.pick(cv, l("Nereden açılsın", "Opens from"), &[l("Sağ sayfa", "Right page"), l("Alttan yukarı", "Bottom, swipe up")], c.drawer, Pick::Drawer);
            u.button(cv, l("klasik Android görünümü", "classic Android look"), l("Tek dokunuşla: alttan açılan, dört sütunlu, yuvarlak simgeli menü.", "One tap: a menu from the bottom with four columns and round icons."), Set::Classic);
            u.pick(cv, l("Görünüm", "Style"), &[l("Liste", "List"), l("Sık liste", "Compact"), l("Izgara", "Grid"), l("Kartlar", "Cards")], c.menu, Pick::Menu);
            if c.menu == 2 {
                u.pick(cv, l("Sütun", "Columns"), &["4", "5", "6"], c.columns, Pick::Columns);
            }
            u.pick(cv, l("Simge biçimi", "Icon shape"), &[l("Kesik köşe", "Cut corner"), l("Daire", "Circle"), l("Yuvarlak köşe", "Rounded")], c.plate, Pick::Plate);
            u.toggle(cv, l("Sağda harf şeridi", "Letter strip on the right"), c.strip, Flag::Strip);
            u.toggle(cv, l("Gruplar klasör olarak görünsün", "Show groups as folders"), c.folders, Flag::Folders);
            u.pick(cv, l("Sıralama", "Order"), &["A - Z", l("Gruplar", "Groups"), l("Çok açılan", "Most used"), l("Yeniler", "Newest")], c.sort, Pick::Sort);
            u.text(cv, l("Grup yapmak için bir uygulamaya basılı tut ve başka bir uygulamanın üstüne sürükle. Üstte çıkan alanlara bırakırsan ana sayfaya eklenir ya da gizlenir. Harf şeridi A - Z sırasında çıkar.", "To make a group, hold an app and drag it onto another. Drop it on the areas at the top to add it to home or hide it. The letter strip shows in A - Z order."));
            u.button(cv, &format!("{} ({})", l("gizli uygulamalar", "hidden apps"), a.hidden.len()), "", Set::Hidden);
        }
        Page::Lock => lock(&mut u, cv),
        Page::Roles => {
            u.text(cv, l("Her iş için kendi uygulamanı seç. Ana sayfadaki kutucuk da ona göre değişir.", "Pick your own app for each job. The home tile follows your choice."));
            for (k, r) in ROLES.iter().enumerate() {
                let id = format!("{ROLE}{}", r.1);
                let app = a.app(a.real(&id));
                let now = app.map_or(l("seçmek için dokun", "tap to choose").to_string(), |x| x.label.clone());
                let own = if a.roles.get(&k).is_some_and(|x| x != "-") || app.is_none_or(|x| x.id.starts_with("karo:")) { now } else { format!("{now} · {}", l("telefonun varsayılanı", "phone default")) };
                u.go(cv, r.0.glyph().unwrap_or(ic::PUBLIC), l(r.2, r.3), &own, Set::Role(k));
            }
        }
        Page::Faces => {
            u.toggle(cv, l("Kutucuklar canlı olsun", "Live tiles"), c.live, Flag::Live);
            // Örnek: seçilen efekti sürekli gösteren üç kutu
            let z = (u.wide() - 20.0 * s) / 3.0;
            let ids: Vec<&str> = a.apps.iter().filter(|x| a.glyph(&x.id).is_none() && a.icons.contains_key(&x.id)).take(2).map(|x| x.id.as_str()).chain(["karo:w:tarih"]).collect();
            if c.live {
                for (i, id) in ids.iter().enumerate() {
                    let mut x = Tile::new(0, crate::grid::What::App((*id).into()), Size::Medium);
                    x.uid = i as u32 * 8;
                    let f = ((a.now * 0.42 + i as f64 * 0.23).rem_euclid(2.0)) as f32;
                    x.flip = ((if f > 1.0 { 2.0 - f } else { f }) * 2.2 - 0.6).clamp(0.0, 1.0);
                    let r = Rect::new(m + i as f32 * (z + 10.0 * s), u.y, z, z);
                    let (full, k) = fit(a, x.size, r);
                    cv.save();
                    cv.transform(Mat::scale(k, r.cx(), r.cy()));
                    crate::view::turn(a, cv, t, &x, full);
                    cv.restore();
                }
                u.y += z + 14.0 * s;
            }
            u.pick(cv, l("Efekt", "Effect"), &effects(), c.flip, Pick::Flip);
            u.pick(cv, l("Sıklık", "How often"), &[l("Az", "Rarely"), l("Normal", "Normal"), l("Sık", "Often")], c.tempo, Pick::Tempo);
            u.pick(cv, l("Uygulama animasyonları", "App animations"), &[l("Yok", "None"), l("Ara sıra", "Sometimes"), l("Sürekli", "Always")], c.app_fx, Pick::AppFx);
            u.text(cv, l("WhatsApp'ta konuşma balonu, Instagram'da kalpler, YouTube'da oynatma çubuğu gibi. Süstür, gerçek beğeni sayısı değildir.", "Speech bubbles on WhatsApp, hearts on Instagram, a play bar on YouTube. Decoration only, not real like counts."));
            u.toggle(cv, l("Dönüşte dalga efekti", "Wave when returning home"), c.wave, Flag::Wave);
            u.toggle(cv, l("Kişiler kutusu mozaik olsun", "People tile as a mosaic"), c.mosaic, Flag::Mosaic);
            u.head(cv, l("Arka yüzde görünenler", "Shown on the back"));
            u.toggle(cv, l("Bildirim metni", "Notification text"), c.back_notif, Flag::BackNotif);
            u.toggle(cv, l("Büyük simge ve ad", "Big icon and name"), c.back_big, Flag::BackBig);
            u.toggle(cv, l("Pil ve takvim yüzleri", "Battery and calendar faces"), c.back_info, Flag::BackInfo);
            u.toggle(cv, l("Bugün kaç kez açıldı", "Times opened today"), c.back_usage, Flag::BackUsage);
            u.toggle(cv, l("Bildirim sayısı", "Notification count"), c.badge, Flag::Badge);
            u.head(cv, l("Fotoğraf ve takvim", "Photos and calendar"));
            u.toggle(cv, l("Galeri kutusunda fotoğraflarım", "My photos on Gallery tile"), c.photos, Flag::Photos);
            u.button(cv, l("fotoğrafları seç", "choose photos"), l("Kişiler mozaiğinde de görünürler.", "They also appear in the people mosaic."), Set::PickPhotos);
            u.toggle(cv, l("Takvimde sıradaki etkinlik", "Next event on Calendar tile"), c.calendar, Flag::Calendar);
            u.head(cv, l("Hareket ve pil", "Motion and battery"));
            u.pick(cv, l("Arka plan hareketi", "Background motion"), &[l("Az", "Low"), l("Normal", "Normal"), l("Çok", "High")], c.motion, Pick::Motion);
            u.item(cv, ic::ENERGY_SAVINGS_LEAF, l("Tasarruf modu ve ölçüm", "Battery saver and measurements"), "", Page::Power, false);
            u.text(cv, l("Arka plan hareketi, ekrana bir süre dokunmayınca durur, dokununca sürer. Kutucuklar dönmeye devam eder.", "Background motion rests when you have not touched the screen for a while. Tiles keep turning."));
        }
        Page::Weather => {
            let city = a.city.as_ref().map_or(l("şehir seç", "choose city").to_string(), |x| x.0.clone());
            u.toggle(cv, l("Bulunduğum yere göre", "Use my location"), c.auto_place && a.can(crate::app::perm::PLACE), Flag::AutoPlace);
            u.button(cv, &city, l("Başka şehir seçmek için dokun. Yalnız seçtiğin şehrin koordinatı Open-Meteo'ya (yanıt vermezse MET Norway'e) gönderilir.", "Tap to pick another city. Only the city's coordinates are sent to Open-Meteo (or MET Norway if it does not answer)."), Set::City);
            if a.city.is_some() {
                let now = match (&a.weather, a.live.err.contains_key(&NET_WEATHER)) {
                    (Some(w), false) => format!("{} {}, {}", l("Şu an", "Now"), widgets::deg(a, w.temp), wx::describe(w.code)),
                    _ => widgets::no_weather(a),
                };
                u.text(cv, &now);
            }
            u.toggle(cv, l("Fahrenhayt", "Fahrenheit"), c.fahrenheit, Flag::Fahrenheit);
            u.item(cv, ic::WIFI, l("İnternet izni ve sınama", "Internet permission and test"), "", Page::Net, a.cut_off());
        }
        Page::Bars => bars(&mut u, cv),
        Page::Typing => {
            u.pick(cv, "Dil / Language", &[l("Otomatik", "Automatic"), "Türkçe", "English"], c.lang, Pick::Lang);
            u.pick(cv, l("WinKaroid'de yazarken", "When typing in WinKaroid"), &[l("WinKaroid klavyesi", "WinKaroid keyboard"), l("Kendi klavyem", "My keyboard")], c.ime, Pick::Ime);
            u.text(cv, l("Kendi klavyem: telefonda seçili klavye (Gboard, SwiftKey...) açılır.", "My keyboard: opens the keyboard selected on the phone (Gboard, SwiftKey...)."));
            u.toggle(cv, l("12 saat düzeni", "12-hour clock"), c.hour12, Flag::Hour12);
        }
        Page::System => {
            permits(&mut u, cv);
            u.head(cv, l("Bildirim erişimi", "Notification access"));
            if a.notif_access {
                u.button(cv, l("izin verildi", "allowed"), "", Set::Notifs);
            } else {
                u.text(cv, l("Android 13 ve üstü, mağaza dışından kurulan uygulamalarda bu izni kilitler. Üç adımda açılır; sıradaki adım » işaretli.", "Android 13 and later lock this for apps installed outside the store. Three steps; the current one is marked with »."));
                let now = match a.notif_lock {
                    Some(0) => 3,
                    Some(1) => 2,
                    _ => 1,
                };
                let step = |n: u8, tr: &str| if n == now { format!("» {tr} «") } else { tr.to_string() };
                u.button(cv, &step(1, l("1. izni açmayı dene", "1. try to turn it on")), l("Açılan listeden WinKaroid'i seç, anahtara dokun. \"Kısıtlanmış ayar\" uyarısı çıkacak: Tamam de, geri gel. Uyarı çıkmayıp izin açıldıysa işin bitti.", "Pick WinKaroid in the list and tap the switch. A \"Restricted setting\" message appears: press OK and come back. If it simply turns on, you are done."), Set::NotifList);
                u.button(cv, &step(2, l("2. kilidi kaldır", "2. remove the lock")), l("Açılan listede (Ayarlar > Uygulamalar > Tüm uygulamalar) WinKaroid'i KENDİN bul ve dokun. Sağ üstteki üç nokta > \"Kısıtlanmış ayarlara izin ver\". Başka yoldan girince üç nokta çıkmaz.", "In that list (Settings > Apps > See all apps) find and tap WinKaroid YOURSELF. Three dots at the top right > \"Allow restricted settings\". The dots do not show if you get there another way."), Set::AppList);
                u.button(cv, &step(3, l("3. izni aç", "3. turn it on")), l("Şimdi anahtar açılır.", "Now the switch works."), Set::Notifs);
                u.text(cv, l("\"Uygulamanın erişimi reddedildi\" yazısı da aynı kilittir: 2. adım onu kaldırır. Bu kilidi WinKaroid kendisi açamaz.", "\"App was denied access\" is the same lock: step 2 removes it. WinKaroid cannot open this lock by itself."));
                u.text(cv, l("Uygulama bilgisindeki \"Bildirimler\" satırı başka bir şeydir, WinKaroid için kapalı görünmesi normal. Üç nokta hiç çıkmıyorsa bilgisayardan izin-ver.bat dosyası izni tek seferde verir.", "The \"Notifications\" row in app info is something else; it is normal that it looks off. If the dots never appear, izin-ver.bat on the computer grants it in one go."));
            }
            u.head(cv, l("Ana ekran", "Home screen"));
            let home = if a.is_default { l("WinKaroid şu an varsayılan ana ekran.", "WinKaroid is your default home screen.") } else { l("WinKaroid varsayılan değil. Seçmek için dokun.", "WinKaroid is not the default. Tap to choose it.") };
            u.button(cv, l("ana ekran uygulaması", "home app"), home, Set::Home);
            u.button(cv, l("uygulama bilgisi", "app info"), "", Set::OwnInfo);
            let r = if a.reset_armed { l("sıfırlamak için tekrar dokun", "tap again to reset") } else { l("başlangıcı sıfırla", "reset start screen") };
            u.button(cv, r, l("Ana sayfa ilk düzenine döner.", "The home page returns to its first layout."), Set::Reset);
        }
        Page::Feed => {
            u.toggle(cv, l("Sağa kaydırınca açılsın", "Open by swiping right"), c.feed, Flag::Feed);
            let names: Vec<&str> = crate::feed::ENGINES.iter().map(|e| e.0).collect();
            u.pick(cv, l("Arama motoru", "Search engine"), &names, c.engine, Pick::Engine);
            u.toggle(cv, l("Yazarken öneri göster", "Suggest as I type"), c.suggest, Flag::Suggest);
            u.head(cv, l("Kartlar", "Cards"));
            u.text(cv, l("Dokununca açılır ya da kapanır; ok kartı bir sıra yukarı taşır.", "Tap to turn on or off; the arrow moves a card up."));
            for (i, (k, on)) in a.live.cards.iter().enumerate() {
                let (name, icon) = crate::feed::card_name(*k);
                u.line(cv, icon, name, *on, Set::CardOn(i), (i > 0).then_some(Set::CardUp(i)));
            }
            u.head(cv, l("Görünüm", "Look"));
            u.pick(cv, l("Kart biçimi", "Card style"), &[l("Renkli", "Colour"), l("Cam", "Glass"), l("Düz", "Plain")], c.feed_style, Pick::FeedStyle);
            u.toggle(cv, l("Büyük başlık", "Large title"), c.feed_title, Flag::FeedTitle);
            u.head(cv, l("Haberler", "News"));
            u.pick(cv, l("Diziliş", "Arrangement"), &[l("Karışık", "Mixed"), l("Liste", "List"), l("Büyük", "Large"), l("Izgara", "Grid")], c.news_look, Pick::NewsLook);
            u.pick(cv, l("Haber sayısı", "How many"), &["10", "20", "40"], c.news_count, Pick::NewsCount);
            u.toggle(cv, l("Konu sekmeleri", "Topic tabs"), c.topics, Flag::Topics);
            u.toggle(cv, l("Haber resimleri", "News pictures"), c.news_images, Flag::NewsImages);
            u.head(cv, l("Haber kaynakları", "News sources"));
            for (i, x) in a.live.sources.iter().enumerate() {
                u.line(cv, ic::RSS_FEED, &format!("{}  ·  {}", x.name, crate::feed::topics()[x.topic.min(5) as usize]), x.on, Set::Source(i), None);
            }
            u.button(cv, l("kaynak ekle", "add a source"), l("Sevdiğin sitenin RSS adresini yaz (ör. site.com/rss).", "Type the RSS address of a site you like (e.g. site.com/rss)."), Set::AddSource);
            u.head(cv, l("Deprem kartı", "Earthquake card"));
            u.pick(cv, l("En küçük büyüklük", "Smallest magnitude"), &["3+", "4+", "5+"], c.quake, Pick::Quake);
            u.head(cv, l("Sık girdiğim siteler", "My sites"));
            for (i, x) in a.live.sites.iter().enumerate() {
                u.line(cv, ic::CLOSE, &format!("{}  ·  {}", x.0, x.1.trim_start_matches("https://")), true, Set::Site(i), None);
            }
            u.button(cv, l("site ekle", "add a site"), l("Listedeki bir siteye dokununca kaldırılır.", "Tap a site above to remove it."), Set::AddSite);
            u.text(cv, l("Haberler ve resimler doğrudan sitelerin kendi adresinden, yalnız sol sayfa açıkken alınır. WinKaroid'in bir sunucusu yoktur.", "News and pictures come straight from each site, only while the left page is open. WinKaroid has no server."));
        }
        Page::Ai => {
            u.pick(cv, l("Asistan", "Assistant"), &[l("Seçilmedi", "None"), "Claude", "ChatGPT", "Gemini"], c.ai, Pick::Ai);
            match a.service() {
                None => u.text(cv, l("Birini seç. Anahtarın yoksa sorun, seçtiğin asistanın kendi uygulamasında ya da sitesinde açılır.", "Pick one. Without a key, your question opens in that assistant's own app or site.")),
                Some((_, x)) => {
                    u.button(cv, &format!("{} {}", x.name, l("aç", "open")), "", Set::Assistant);
                    u.head(cv, l("Yanıt kutucukta dursun", "Answers inside the tile"));
                    u.text(cv, &format!("{} {}. {}", l("Bunun için kendi API anahtarın gerekir. Alındığı yer:", "This needs your own API key, from:"), x.keys, l("Ücreti servis kendi hesabından alır.", "The service bills your own account.")));
                    let key = a.ai_key();
                    let tail: String = key.map(|k| k.1.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect()).unwrap_or_default();
                    let label = if key.is_some() { format!("{} …{tail}", l("anahtar kayıtlı", "key saved")) } else { l("anahtar gir", "enter key").into() };
                    u.button(cv, &label, l("Anahtar yalnız bu telefonda, WinKaroid'in kendi klasöründe durur ve yalnız seçtiğin servise gönderilir. Boş bırakıp tamam dersen silinir.", "The key stays only on this phone in WinKaroid's private folder and is sent only to the chosen service. Leave empty to delete."), Set::AiKey);
                    if let Some(k) = key {
                        u.button(cv, &format!("{} {}", l("model:", "model:"), if k.0.is_empty() { x.model } else { &k.0 }), "", Set::AiModel);
                    }
                    if let Some(e) = a.live.err.get(&NET_AI) {
                        u.text(cv, &format!("{} {e}", l("Son hata:", "Last error:")));
                    }
                }
            }
            u.text(cv, l("Yazdığın soru seçtiğin servise gider. Günün özeti kutusuna dokunursan hava, sıradaki etkinlik, ilk işin ve bildirim sayın da gönderilir; bildirimlerin içeriği hiçbir zaman gönderilmez.", "What you type goes to the chosen service. Tapping the daily brief also sends the weather, next event, first task and the number of notifications; notification contents are never sent."));
        }
        Page::Moves => {
            let v = [l("Bildirimler", "Notifications"), l("Uygulama ara", "Search apps"), l("Kutu ekle", "Add a tile"), l("Ayarlar", "Settings"), l("Fener", "Torch"), l("Hiçbir şey", "Nothing"), l("Uygulamalar", "All apps"), l("Sol sayfa", "Left page"), l("Hızlı düğmeler", "Quick actions"), l("Tasarruf modu", "Battery saver")];
            u.pick(cv, l("Ana sayfayı aşağı çekince", "Pull the home page down"), &v, c.pull, Pick::Pull);
            u.pick(cv, l("Boş yere çift dokununca", "Double tap an empty spot"), &v, c.double, Pick::Double);
            u.pick(cv, l("Animasyon hızı", "Animation speed"), &[l("Yavaş", "Slow"), l("Normal", "Normal"), l("Hızlı", "Fast")], c.speed, Pick::Speed);
            u.toggle(cv, l("Dokunma titreşimi", "Touch vibration"), c.haptic, Flag::Haptic);
        }
        Page::Gallery => gallery(&mut u, cv),
        Page::Choose => {
            if a.items.is_empty() {
                u.text(cv, l("Gösterilecek bir şey yok.", "Nothing to show."));
            }
            for (i, it) in a.items.iter().enumerate() {
                let r = Rect::new(0.0, u.y, a.w, 56.0 * s);
                let skip = u.off(r.h);
                u.y += r.h;
                if skip {
                    continue;
                }
                let hit = Hit::Set(Set::Item(i));
                pose(a, cv, r, hit);
                let mut x = m;
                if let Some(id) = &it.app {
                    let b = Rect::new(m, r.y + 7.0 * s, 42.0 * s, 42.0 * s);
                    app_plate(a, cv, t, id, b);
                    x += 56.0 * s;
                }
                cv.text_fit(&it.label, x, r.cy() + 7.0 * s, Light, 19.0 * s, if it.on { t.acc } else { t.fg }, a.w - x - 50.0 * s);
                if it.on {
                    cv.icon(ic::CHECK, a.w - m - 12.0 * s, r.cy(), 24.0 * s, t.acc);
                }
                cv.hit(r, hit);
                cv.restore();
            }
        }
        Page::Tile(uid) => {
            if let Some(x) = a.find(uid) {
                editor(&mut u, cv, x);
            }
        }
    }
    cv.extent = u.y + 30.0 * s + sc + a.bottom;
    cv.restore();
    cv.rect(Rect::new(0.0, 0.0, a.w, a.top), t.bg.a(0.92));
    cv.restore();
}

/// Kendi zeminiyle uygulama simgesi (menü, seçim listesi, klasör)
pub(crate) fn app_plate(a: &App, cv: &mut Canvas, t: &Theme, id: &str, b: Rect) {
    let g = ground::of(a, id, a.cfg.ground as usize, t.acc);
    let was = cv.shape;
    let (cut, k) = match a.cfg.plate {
        1 => {
            cv.shape = 2;
            (b.w * 0.56, 0.56)
        }
        2 => {
            cv.shape = 2;
            (b.w * 0.28, 0.6)
        }
        _ => (b.w * 0.15, 0.6),
    };
    match a.icons.get(a.real(id)).filter(|i| i.full && a.glyph(id).is_none()) {
        // Zemini desenli simge olduğu gibi, tam boy durur.
        Some(i) => {
            let (tex, uv) = i.tex();
            cv.tile(b, cut, WHITE, Some((tex, uv)));
        }
        None => {
            cv.tile4(b, cut, g.c, None);
            app_icon(a, cv, id, b.cx(), b.cy(), b.w * k, &g, g.ink());
        }
    }
    cv.shape = was;
}

pub(crate) fn backgrounds() -> [&'static str; 12] {
    [
        l("Düz", "Plain"), l("Kutup ışığı", "Aurora"), l("Yıldızlar", "Stars"), l("Karolar", "Shapes"), l("Fotoğraf", "Photo"), l("Kutucuk içi", "In tiles"),
        l("Dalgalar", "Waves"), l("Işıklar", "Lights"), l("Akan harfler", "Falling code"), l("Gün batımı", "Sunset road"), l("Gökkuşağı", "Rainbow"),
        l("Renk geçişi", "Colour blend"),
    ]
}
pub(crate) fn effects() -> [&'static str; 7] {
    [
        l("Dönme", "Flip"), l("Kayma", "Slide"), l("Karışık", "Mixed"), l("Göz kırpma", "Peek"), l("Küp", "Cube"), l("Yana dönme", "Side flip"), l("Şeritler", "Strips"),
    ]
}

/// Büyük aç/kapat düğmesi
fn eco_card(u: &mut Ui, cv: &mut Canvas) {
    use crate::power::Why;
    let (a, t, s) = (u.a, u.t, u.s);
    let why = a.eco();
    let on = why != Why::Off;
    let r = Rect::new(u.m, u.y, u.wide(), 92.0 * s);
    let hit = Hit::Set(Set::Eco);
    pose(a, cv, r, hit);
    cv.tile(r, 14.0 * s, if on { Color::hex(0x1f7a4d) } else { t.fg.a(0.10) }, None);
    let ink = if on { WHITE } else { t.fg };
    cv.icon(ic::ENERGY_SAVINGS_LEAF, r.x + 42.0 * s, r.cy(), 42.0 * s, ink);
    let room = r.w - 96.0 * s;
    cv.text_fit(if on { l("Tasarruf modu açık", "Battery saver is on") } else { l("Tasarruf modu kapalı", "Battery saver is off") }, r.x + 82.0 * s, r.y + 41.0 * s, Light, 23.0 * s, ink, room);
    let note = match why {
        Why::Off => l("Açmak için dokun", "Tap to turn on"),
        Why::Manual => l("Sen açtın. Kapatmak için dokun", "You turned it on. Tap to turn off"),
        Why::Low => l("Şarj azaldığı için açıldı", "On because the charge is low"),
        Why::Android => l("Telefonun pil tasarrufu açık", "Your phone's own saver is on"),
    };
    cv.text_fit(note, r.x + 82.0 * s, r.y + 66.0 * s, Light, 14.5 * s, ink.a(0.85), room);
    cv.hit(r, hit);
    cv.restore();
    u.y += r.h + 14.0 * s;
}

/// Tasarruf modu ve ölçüm
fn power(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s) = (u.a, u.t, u.s);
    let c = &a.cfg;
    eco_card(u, cv);
    u.text(cv, l("Kutucuklar dönmez, efektler ve arka plan durur, saatlerde saniye gizlenir, kutular internetten kendiliğinden tazelenmez. Aramalar, mesajlar ve bildirim sayıları çalışmaya devam eder.", "Tiles stop turning, effects and the background rest, clocks hide seconds and tiles do not refresh from the internet by themselves. Calls, messages and notification counts keep working."));
    u.toggle(cv, l("Şarj azalınca kendiliğinden aç", "Turn on when the battery is low"), c.eco_auto, Flag::Saver);
    if c.eco_auto {
        let v = crate::power::LEVELS.map(|x| if tr::english() { format!("{x}%") } else { format!("%{x}") });
        u.pick(cv, l("Şu şarjın altında", "Below this charge"), &[&v[0], &v[1], &v[2], &v[3]], c.eco_at, Pick::EcoAt);
    }
    u.toggle(cv, l("Telefonun pil tasarrufuna uy", "Follow the phone's own saver"), c.eco_sys, Flag::EcoSys);
    u.toggle(cv, l("Arka planı da sadeleştir", "Plain background too"), c.eco_plain, Flag::EcoPlain);
    u.text(cv, l("Ana sayfaya \"Tasarruf modu\" kutusunu ekleyip tek dokunuşla geçebilirsin: ayarlar > kutu ekle.", "Add the \"Battery saver\" tile to switch with one tap: settings > add a tile."));

    u.head(cv, l("Ne kadar harcıyor?", "What does it use?"));
    u.button(cv, l("ölçümü başlat", "start measuring"), l("Ana sayfayı 20 saniye bütün efektlerle, 20 saniye tasarruf modunda çalıştırıp karşılaştırır. Kabloyu çıkar ve ekrana dokunma.", "Runs the home page for 20 seconds with every effect and 20 seconds in battery saver, then compares. Unplug the phone and do not touch the screen."), Set::Lab);
    if let [Some(x), Some(y)] = a.lab.rows {
        let w = u.wide();
        let (c1, c2) = (u.m + w * 0.48, u.m + w * 0.76);
        cv.text_fit(l("Efektli", "Effects"), c1, u.y + 16.0 * s, Bold, 14.0 * s, t.acc, w * 0.27);
        cv.text_fit(l("Tasarruf", "Saver"), c2, u.y + 16.0 * s, Bold, 14.0 * s, t.acc, w * 0.24);
        u.y += 26.0 * s;
        let mb = |k: u64| format!("{:.0} MB", k as f32 / 1024.0);
        let ma = |v: u32| if v == 0 || a.lab.plugged { "—".to_string() } else { format!("{v} mA") };
        for (name, p, q) in [
            (l("İşlemci", "Processor"), format!("%{:.1}", x.cpu()), format!("%{:.1}", y.cpu())),
            (l("Çizim", "Drawing"), format!("{:.0} {}", x.fps(), l("kare/sn", "fps")), format!("{:.1} {}", y.fps(), l("kare/sn", "fps"))),
            ("RAM", mb(x.p.ram), mb(y.p.ram)),
            (l("Bunun grafiği", "Graphics part"), mb(x.p.gpu), mb(y.p.gpu)),
            (l("Telefonun akımı", "Phone current"), ma(x.p.ma), ma(y.p.ma)),
        ] {
            cv.rect(Rect::new(u.m, u.y, w, 1.0 * s), t.line);
            cv.text_fit(name, u.m, u.y + 24.0 * s, Light, 16.5 * s, t.fg, w * 0.46);
            cv.text_fit(&p, c1, u.y + 24.0 * s, Light, 16.5 * s, t.fg, w * 0.27);
            cv.text_fit(&q, c2, u.y + 24.0 * s, Light, 16.5 * s, t.fg, w * 0.24);
            u.y += 36.0 * s;
        }
        u.y += 6.0 * s;
        u.text(cv, &format!("{} {:.1} MB, {} {:.1} MB", l("Kapladığı yer: uygulama", "Storage: app"), x.p.app as f32 / 1024.0, l("veri", "data"), x.p.data as f32 / 1024.0));
        u.text(cv, if a.lab.plugged {
            l("Telefon şarjdayken akım ölçülemez. Kabloyu çıkarıp yeniden dene.", "Current cannot be measured while charging. Unplug and try again.")
        } else {
            l("İşlemci: bir çekirdeğin yüzdesi. Akım: ekranla birlikte bütün telefonun çektiği; WinKaroid'in payı iki sütun arasındaki farktan anlaşılır. Telefon bildirmiyorsa çizgi görünür.", "Processor: percent of one core. Current: the whole phone including the screen; the difference between the columns shows WinKaroid's part. A dash means the phone does not report it.")
        });
    }
}

/// Hızlı düğmeler: (simge, ad, açık mı)
pub(crate) const QUICK: usize = 12;
fn quick_item(a: &App, k: usize) -> (char, &'static str, bool) {
    match k {
        0 => (ic::ENERGY_SAVINGS_LEAF, l("Tasarruf", "Saver"), a.saving()),
        1 => (ic::FLASHLIGHT_ON, l("Fener", "Torch"), a.device.torch),
        2 => (ic::WIFI, "Wi-Fi", a.phone.wifi.is_some()),
        3 => (ic::BLUETOOTH, "Bluetooth", false),
        4 => (ic::CELL_TOWER, l("Mobil veri", "Mobile data"), false),
        5 => (ic::FLIGHT, l("Uçak modu", "Airplane"), false),
        6 => (ic::EXPLORE, l("Konum", "Location"), false),
        7 => (ic::BRIGHTNESS_MEDIUM, l("Ekran", "Display"), false),
        8 => (ic::VOLUME_UP, l("Ses", "Sound"), false),
        9 => (ic::DARK_MODE, l("Koyu tema", "Dark theme"), a.cfg.dark),
        10 => (ic::SETTINGS, l("Telefon ayarı", "System"), false),
        _ => (ic::TUNE, "WinKaroid", false),
    }
}

/// Hızlı düğmeler ve bildirimler
fn center(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s) = (u.a, u.t, u.s);
    let g = 6.0 * s;
    let z = (u.wide() - 3.0 * g) / 4.0;
    let n = if a.quick_all { QUICK } else { 4 };
    for k in 0..n {
        let r = Rect::new(u.m + (k % 4) as f32 * (z + g), u.y + (k / 4) as f32 * (z * 0.86 + g), z, z * 0.86);
        let (icon, name, on) = quick_item(a, k);
        let hit = Hit::Set(Set::Quick(k as u8));
        pose(a, cv, r, hit);
        let back = if on { t.acc } else { t.fg.a(0.13) };
        let ink = if on { crate::ground::ink(t.acc) } else { t.fg };
        cv.tile(r, 8.0 * s, back, None);
        cv.icon(icon, r.cx(), r.y + r.h * 0.40, 27.0 * s, ink);
        let w = cv.measure(name, Light, 13.0 * s).min(z - 8.0 * s);
        cv.text_fit(name, r.cx() - w / 2.0, r.y + r.h - 11.0 * s, Light, 13.0 * s, ink, z - 8.0 * s);
        cv.hit(r, hit);
        cv.restore();
    }
    u.y += n.div_ceil(4) as f32 * (z * 0.86 + g) + 6.0 * s;
    u.chips(cv, "", &[if a.quick_all { l("Daha az", "Collapse") } else { l("Tüm düğmeler", "Expand") }, l("Android paneli", "Android panel")], 9, |i| if i == 0 { Set::More } else { Set::Quick(99) });
    u.head(cv, l("Bildirimler", "Notifications"));
    let v = a.news_list();
    if !a.notif_access {
        u.button(cv, l("bildirim erişimini aç", "allow notification access"), l("Bildirimlerin burada ve kutularda görünmesi için gerekir.", "Needed to show notifications here and on tiles."), Set::Go(Page::System));
    } else if v.is_empty() {
        u.text(cv, l("Yeni bildirim yok.", "Nothing new."));
    }
    for (i, (p, n)) in v.iter().take(20).enumerate() {
        let r = Rect::new(u.m, u.y, u.wide(), 66.0 * s);
        let skip = u.off(r.h);
        u.y += r.h + 5.0 * s;
        if skip {
            continue;
        }
        let hit = Hit::Set(Set::Notif(i));
        pose(a, cv, r, hit);
        cv.rect(r, t.fg.a(0.08));
        let id = a.apps.iter().find(|x| crate::kinds::package(&x.id) == p.as_str()).map(|x| x.id.as_str()).unwrap_or(p.as_str());
        let b = Rect::new(r.x + 9.0 * s, r.y + 11.0 * s, 44.0 * s, 44.0 * s);
        let mut x = Tile::new(0, crate::grid::What::App(id.to_string()), Size::Small);
        x.uid = 0;
        let gr = crate::view::ground(a, &x, t.acc);
        cv.tile4(b, 7.0 * s, gr.c, None);
        crate::view::app_icon(a, cv, id, b.cx(), b.cy(), b.w, &gr, gr.ink());
        let x = b.x + b.w + 12.0 * s;
        let room = r.x + r.w - x - 10.0 * s;
        let more = if n.count > 1 { format!("  ({})", n.count) } else { String::new() };
        cv.text_fit(&format!("{}{more}", n.title), x, r.y + 28.0 * s, Bold, 16.0 * s, t.fg, room);
        cv.text_fit(&n.text, x, r.y + 50.0 * s, Light, 15.0 * s, t.dim, room);
        cv.hit(r, hit);
        cv.restore();
    }
}

impl App {
    /// Yeniden eskiye, paketiyle birlikte
    pub(crate) fn news_list(&self) -> Vec<(String, crate::app::Notif)> {
        let mut v: Vec<_> = self.notifs.iter().filter(|n| !n.1.title.is_empty()).map(|(p, n)| (p.clone(), n.clone())).collect();
        v.sort_by_key(|n| (std::cmp::Reverse(n.1.when), n.0.clone()));
        v
    }
    pub(crate) fn quick(&mut self, k: u8) {
        use crate::app::Action;
        let go = match k {
            0 => return self.eco_toggle(),
            1 => return self.actions.push(Action::Torch(!self.device.torch)),
            2 => "android.settings.WIFI_SETTINGS",
            3 => "android.settings.BLUETOOTH_SETTINGS",
            4 => "android.settings.DATA_ROAMING_SETTINGS",
            5 => "android.settings.AIRPLANE_MODE_SETTINGS",
            6 => "android.settings.LOCATION_SOURCE_SETTINGS",
            7 => "android.settings.DISPLAY_SETTINGS",
            8 => "android.settings.SOUND_SETTINGS",
            9 => {
                self.cfg.dark = !self.cfg.dark;
                self.cfg.auto = 0;
                self.bars();
                return self.save_cfg();
            }
            10 => "android.settings.SETTINGS",
            11 => return self.open(Page::Index),
            _ => return self.actions.push(Action::ExpandShade),
        };
        self.actions.push(Action::Open(go));
    }
}

/// Üst ve alt çubuk: görünüm, tuşların işi ve bütün uygulamalarda kullanma
fn bars(u: &mut Ui, cv: &mut Canvas) {
    use crate::app::perm;
    let (a, c) = (u.a, &u.a.cfg);
    u.text(cv, l("Değişiklikler üstteki ve alttaki çubukta hemen görünür.", "Changes show on the bars above and below right away."));
    u.head(cv, l("Üst çubuk", "Top bar"));
    u.toggle(cv, l("WinKaroid üst çubuğu", "WinKaroid top bar"), c.status, Flag::Status);
    if c.status || c.over_bar {
        u.pick(cv, l("Zemin", "Background"), &[l("Saydam", "Clear"), l("Sade", "Plain"), l("Tema rengi", "Theme colour"), l("Siyah", "Black")], c.bar_back, Pick::BarBack);
        u.pick(cv, l("Yazı ve simge boyu", "Text and icon size"), &[l("Küçük", "Small"), l("Orta", "Medium"), l("Büyük", "Large")], c.bar_size, Pick::BarSize);
        u.toggle(cv, l("Windows Phone gibi yalnız saat", "Clock only, like Windows Phone"), c.bar_hide, Flag::BarHide);
        if c.bar_hide {
            u.text(cv, l("Üst çubuğa dokununca simgeler yukarıdan iner, 6 saniye sonra gizlenir.", "Tap the top bar and the icons drop down for 6 seconds."));
        }
        u.toggle(cv, l("Saat", "Clock"), c.show_clock, Flag::ShowClock);
        u.toggle(cv, l("Tarih ve gün", "Date and day"), c.show_date, Flag::ShowDate);
        u.toggle(cv, l("İnce yazı", "Thin text"), c.bar_thin, Flag::BarThin);
        u.pick(cv, l("Saatin yeri", "Clock position"), &[l("Sağ", "Right"), l("Orta", "Centre"), l("Sol", "Left")], c.clock_at, Pick::ClockAt);
        u.toggle(cv, l("Bildirim simgeleri", "Notification icons"), c.bar_notes, Flag::BarNotes);
        u.toggle(cv, l("Şebeke ve Wi-Fi", "Signal and Wi-Fi"), c.show_signal, Flag::ShowSignal);
        u.toggle(cv, l("Pil", "Battery"), c.show_battery, Flag::ShowBattery);
        u.toggle(cv, l("Pil yüzdesi", "Battery percentage"), c.percent, Flag::Percent);
        u.toggle(cv, l("Üst kenarda pil çizgisi", "Battery line along the top edge"), c.bar_line, Flag::BarLine);
        u.toggle(cv, l("Kurulu alarm simgesi", "Alarm icon"), c.bar_alarm, Flag::BarAlarm);
    }
    u.head(cv, l("Alt çubuk", "Bottom bar"));
    u.toggle(cv, l("WinKaroid alt tuşları", "WinKaroid bottom keys"), c.nav, Flag::Nav);
    if c.nav || c.over_nav {
        u.pick(cv, l("Zemin", "Background"), &[l("Sade", "Plain"), l("Tema rengi", "Theme colour"), l("Saydam", "Clear"), l("Siyah", "Black")], c.nav_style, Pick::NavStyle);
        u.pick(cv, l("Çubuk boyu", "Bar height"), &[l("İnce", "Slim"), l("Orta", "Medium"), l("Kalın", "Tall")], c.nav_size, Pick::NavSize);
        u.pick(cv, l("Simge boyu", "Icon size"), &[l("Küçük", "Small"), l("Orta", "Medium"), l("Büyük", "Large")], c.nav_icon, Pick::NavIcon);
        u.pick(cv, l("Geri simgesi", "Back icon"), &[l("Ok", "Arrow"), l("Açı", "Chevron"), l("Üçgen", "Triangle")], c.nav_back, Pick::NavBackIcon);
        u.pick(cv, l("Orta tuş", "Middle key"), &["WinKaroid", l("Daire", "Circle"), l("Kare", "Square"), l("Ev", "House")], c.nav_mark, Pick::NavMark);
        u.toggle(cv, l("Geri tuşu sağda olsun", "Back key on the right"), c.nav_swap, Flag::NavSwap);
        u.pick(cv, l("Arama tuşu ne yapsın", "Search key"), &[l("Arama", "Search"), l("Uygulamalar", "Apps"), l("Sol sayfa", "Left page"), l("Bildirimler", "Notifications"), l("Ayarlar", "Settings"), l("Fener", "Torch"), l("Hızlı düğmeler", "Quick actions"), l("Tasarruf modu", "Battery saver")], c.nav_right, Pick::NavRight);
        let v = crate::bars::holds();
        u.pick(cv, l("Geri tuşunu basılı tutunca", "Hold the back key"), &v, c.hold_left, Pick::HoldLeft);
        u.pick(cv, l("Orta tuşu basılı tutunca", "Hold the middle key"), &v, c.hold_mid, Pick::HoldMid);
        u.pick(cv, l("Arama tuşunu basılı tutunca", "Hold the search key"), &v, c.hold_right, Pick::HoldRight);
    }
    if !c.status || !c.nav {
        u.text(cv, l("Kapattığın çubuğun yerinde telefonunki görünür.", "Where a bar is off, the phone's own is shown."));
    }
    u.head(cv, l("Bütün uygulamalarda", "In every app"));
    u.text(cv, l("Telefonun kendi çubuklarının yerine bunlar geçer: WhatsApp'ta da, YouTube'da da WinKaroid'in çubukları durur. Tam ekran video ve oyunda kendiliğinden gizlenir.", "These replace the phone's own bars, so WinKaroid's bars stay in WhatsApp, YouTube and everywhere else. They hide in full-screen videos and games."));
    u.toggle(cv, l("Üst çubuk her yerde", "Top bar everywhere"), c.over_bar, Flag::OverBar);
    u.toggle(cv, l("Alt tuşlar her yerde", "Bottom keys everywhere"), c.over_nav, Flag::OverNav);
    if c.over_bar {
        u.pick(cv, l("Üst çubuğu aşağı çekince", "Pull the top bar down"), &[l("Android paneli", "Android panel"), l("Hızlı düğmeler", "Quick actions")], c.over_pull, Pick::OverPull);
    }
    if c.over_nav && a.can(perm::SWIPES) {
        u.button(cv, l("üç tuşlu gezinmeye geç", "switch to 3-button navigation"), l("Telefonun kaydırma hareketleriyle çalışıyor, o yüzden altta tuş çubuğuna yer yok. Açılan sayfada üç tuşu seç; yerini WinKaroid'in tuşları alır.", "Your phone uses swipe gestures, so there is no room for a key bar. Pick 3 buttons on the next page; WinKaroid's keys take their place."), Set::NavMode);
    }
    if (c.over_bar || c.over_nav) && a.perms != 0 && !a.can(perm::KEYS) {
        u.button(cv, l("gereken izni ver", "grant the permission it needs"), l("Açılan Erişilebilirlik sayfasında WinKaroid'i bul ve aç. Android başka uygulamaların üstünde tuş çalıştırmaya yalnız bu yolla izin veriyor. WinKaroid ekrandaki yazıları okumaz, okuma yetkisi de istemez.", "Find WinKaroid on the Accessibility page that opens and turn it on. Android allows keys over other apps only this way. WinKaroid does not read your screen and does not ask for that right."), Set::Keys);
        u.button(cv, l("\"kısıtlı ayar\" diyorsa", "if it says \"restricted setting\""), l("Açılan sayfada sağ üstteki üç noktaya dokun, \"Kısıtlı ayarlara izin ver\"i seç, sonra yeniden dene.", "On the next page tap the three dots at the top right, choose \"Allow restricted settings\", then try again."), Set::AppInfo);
    }
}

/// Kilit ekranı ayarları: üstte küçük örnek, altında Windows Phone'daki sırayla seçenekler
fn lock(u: &mut Ui, cv: &mut Canvas) {
    use crate::app::perm;
    use crate::lock as k;
    let (a, t, s, c) = (u.a, u.t, u.s, &u.a.cfg);
    // Örnek
    let w = u.wide() * 0.44;
    let r = Rect::new(u.m, u.y, w, w * a.h / a.w);
    if !u.off(r.h) {
        let hit = Hit::Set(Set::LockTry);
        pose(a, cv, r, hit);
        if c.lock_on {
            a.lock_preview(cv, r);
        } else {
            cv.rect(r, t.fg.a(0.08));
            cv.icon(ic::LOCK, r.cx(), r.cy(), 44.0 * s, t.dim);
        }
        cv.frame(r, 1.4 * s, t.fg.a(0.35));
        cv.hit(r, hit);
        cv.restore();
        let (x, room) = (r.x + r.w + 18.0 * s, u.wide() - r.w - 18.0 * s);
        let n = cv.paragraph(l("Ekran açılınca Windows Phone'daki gibi bu sayfa karşılar. Yukarı kaydır, kilit açılır.", "This page greets you when the screen turns on, as on Windows Phone. Swipe up to unlock."), x, r.y + 16.0 * s, Light, 16.0 * s, t.fg, room, 8);
        let y = r.y + (n as f32 * 20.5 + 26.0) * s;
        let m = cv.paragraph(l("PIN ve parmak izin Android'de kalır, güvenliğin değişmez.", "Your PIN and fingerprint stay with Android, so your security does not change."), x, y, Light, 14.0 * s, t.dim, room, 6);
        let b = Rect::new(x, (y + (m as f32 * 18.0 + 6.0) * s).min(r.y + r.h - 42.0 * s), room, 42.0 * s);
        let hit = Hit::Set(Set::LockTry);
        if c.lock_on {
            pose(a, cv, b, hit);
            cv.frame(b, 1.8 * s, t.fg);
            let txt = l("şimdi dene", "try it now");
            let tw = cv.measure(txt, Light, 17.0 * s);
            cv.text(txt, b.cx() - tw / 2.0, b.cy() + 6.0 * s, Light, 17.0 * s, t.fg);
            cv.hit(b, hit);
            cv.restore();
        }
    }
    u.y += r.h + 14.0 * s;
    u.toggle(cv, l("WinKaroid kilit ekranı", "WinKaroid lock screen"), c.lock_on, Flag::LockOn);
    if !c.lock_on {
        u.text(cv, l("Kapalıyken telefonun kendi kilit ekranı görünür.", "When off, the phone's own lock screen is shown."));
        return;
    }
    if a.perms != 0 && !a.can(perm::OVERLAY) {
        u.button(cv, l("gereken izni ver", "grant the permission it needs"), l("\"Ekranın üstünde görünmek\" izni olmadan ekran açılınca çıkamaz. Açılan sayfada WinKaroid'in anahtarını aç.", "Without \"Appear on top\" it cannot show when the screen turns on. Turn on the switch for WinKaroid on the next page."), Set::Perm(perm::OVERLAY));
    }
    u.head(cv, l("Arka plan", "Background"));
    u.pick(cv, "", &k::sources(), c.lock_src, Pick::LockSrc);
    match c.lock_src {
        k::DAILY => {
            let g = &a.guard.credit;
            if g.day > 0 {
                u.text(cv, &if g.title.is_empty() { g.by.clone() } else { format!("{}\n{}", g.title, g.by) });
            }
            u.text(cv, l("Her gün Wikimedia Commons'ın seçtiği özgür lisanslı fotoğraf, yalnız Wi-Fi'de indirilir. İlk fotoğraf gelene dek canlı manzara görünür.", "A freely licensed photo chosen by Wikimedia Commons every day, downloaded only on Wi-Fi. Until the first one arrives you see the living scenery."));
        }
        k::SCENE => u.text(cv, l("Dağların üstündeki gökyüzü saate, gün doğumuna ve havaya göre değişir; yağmur, kar ve yıldızlar gerçek zamanlıdır.", "The sky over the mountains follows the time, the sunrise and the weather, with live rain, snow and stars.")),
        k::MINE => {
            let n = a.guard.photos;
            let note = if n == 0 { l("En çok 8 fotoğraf; her kilitlenişte sıradaki görünür.", "Up to 8 photos; each lock shows the next one.").to_string() } else { format!("{n} {}", l("fotoğraf, her kilitlenişte sıradaki görünür", "photos, each lock shows the next one")) };
            u.button(cv, l("fotoğraf seç", "choose photos"), &note, Set::LockPhotos);
        }
        k::HOME if a.wall.is_none() => u.button(cv, l("ana ekran fotoğrafı seç", "choose a home wallpaper"), "", Set::PickWall),
        _ => {}
    }
    u.head(cv, l("Düzen", "Layout"));
    u.pick(cv, "", &k::looks(), c.lock_look, Pick::LockLook);
    u.head(cv, l("Ayrıntılı durum gösterecek uygulama", "Choose an app to show detailed status"));
    let d = a.guard.detail.as_str();
    let app = a.apps.iter().find(|x| crate::kinds::package(&x.id) == d);
    let (i, name) = match d {
        "" => (ic::AUTO_AWESOME, l("Kendiliğinden", "Automatic")),
        "-" => (ic::REMOVE, l("Hiçbiri", "None")),
        "takvim" => (ic::CALENDAR_MONTH, l("Takvim", "Calendar")),
        "hava" => (ic::PARTLY_CLOUDY_DAY, l("Hava durumu", "Weather")),
        _ => (ic::NOTIFICATIONS, app.map_or("?", |x| x.label.as_str())),
    };
    u.go(cv, i, name, l("Tarihin altındaki üç satır", "The three lines under the date"), Set::LockDetail);
    u.head(cv, l("Hızlı durum gösterecek uygulamalar", "Choose apps to show quick status"));
    // Windows Phone'un ayar sayfasındaki beş kare
    let v = a.quick_apps();
    let g = 8.0 * s;
    let z = (u.wide() - 4.0 * g) / 5.0;
    for i in 0..5usize {
        let r = Rect::new(u.m + i as f32 * (z + g), u.y, z, z);
        let hit = Hit::Set(Set::LockSlot(i as u8));
        pose(a, cv, r, hit);
        match v.get(i).filter(|p| *p != "-") {
            Some(p) => {
                cv.rect(r, t.acc);
                a.lock_icon(cv, p, r.cx(), r.cy(), z * 0.5);
            }
            None => {
                cv.frame(r, 1.6 * s, t.dim);
                cv.icon(ic::ADD, r.cx(), r.cy(), z * 0.42, t.dim);
            }
        }
        cv.hit(r, hit);
        cv.restore();
    }
    u.y += z + 14.0 * s;
    u.text(cv, l("Bildirimi olan uygulamanın simgesi ve sayısı en altta görünür.", "Apps with notifications show their icon and count at the bottom."));
    if !a.notif_access {
        u.button(cv, l("bildirim erişimini aç", "allow notification access"), l("Sayılar, gelen bildirimler ve çalan müzik için gerekir.", "Needed for counts, new notifications and the playing song."), Set::Go(Page::System));
    }
    u.head(cv, l("Gösterilecekler", "Show"));
    u.pick(cv, l("Kilitliyken gelen bildirimler", "Notifications that arrive while locked"), &[l("Açık", "On"), l("İçeriği gizle", "Hide content"), l("Kapalı", "Off")], c.lock_news, Pick::LockNews);
    u.toggle(cv, l("Çalan müzik ve tuşları", "Playing music and its keys"), c.lock_music, Flag::LockMusic);
    u.toggle(cv, l("Kamera kısayolu", "Camera shortcut"), c.lock_cam, Flag::LockCam);
    u.toggle(cv, l("Fener kısayolu", "Torch shortcut"), c.lock_torch, Flag::LockTorch);
    u.head(cv, l("Telefonun kendi kilidi", "The phone's own lock"));
    if a.can(perm::SECURE) {
        u.text(cv, l("Telefonunda PIN, desen ya da şifre var. Android bunu hiçbir uygulamanın kaldırmasına izin vermez; o yüzden yukarı kaydırınca PIN ekranı gelir, parmak izi doğrudan açar. Tek kilit ekranı kalsın istersen Android'in ekran kilidini \"Yok\" yap. O zaman telefonunu eline alan herkes açabilir ve parmak izi de kapanır.", "Your phone has a PIN, pattern or password. Android lets no app remove it, so the PIN appears after you swipe up and a fingerprint unlocks right away. To keep a single lock screen set Android's screen lock to \"None\". Anyone holding the phone can then open it, and fingerprint unlock turns off."));
        u.button(cv, l("Android'in ekran kilidi ayarı", "Android's screen lock setting"), "", Set::LockAndroid);
    } else {
        u.text(cv, l("Telefonunda PIN yok, bu yüzden Android'in kendi kilit ekranı kapatılır ve yalnız bu kalır. Bu ekranı kapatırsan Android'inki geri gelir.", "Your phone has no PIN, so Android's own lock screen is turned off and only this one remains. Turn this off and Android's comes back."));
    }
}

/// Mağaza uygulamaları WinKaroid'in içinde çalıştığı için izinler bir kez, buradan verilir.
fn permits(u: &mut Ui, cv: &mut Canvas) {
    use crate::live::NEEDS;
    let (a, t, s) = (u.a, u.t, u.s);
    u.head(cv, l("Uygulama izinleri", "App permissions"));
    u.text(cv, l("Alarm, radyo, hava ve fotoğraflar WinKaroid'in izinlerini kullanır; her birine ayrı ayrı izin vermen gerekmez.", "Alarm, radio, weather and photos use WinKaroid's permissions, so you grant each one only once."));
    let left: Vec<_> = NEEDS.iter().filter(|n| !a.can(n.0)).collect();
    // Android'in penceresiyle sorulanlar tek seferde, kalanlar sırayla açılır.
    const TOGETHER: u32 = crate::app::perm::NOTIFY | crate::app::perm::PLACE | crate::app::perm::PHOTOS | crate::app::perm::CALENDAR;
    if let Some(n) = left.first() {
        let many = left.iter().filter(|n| n.0 & TOGETHER != 0).count() > 1;
        let (name, bits) = if many { (l("hepsine izin ver", "allow all").to_string(), crate::app::perm::ALL) } else { (format!("{}: {}", l("sıradaki izin", "next"), l(n.2, n.3)), n.0) };
        u.button(cv, &name, &format!("{} / {} {}", NEEDS.len() - left.len(), NEEDS.len(), l("izin verildi", "allowed")), Set::Perm(bits));
    }
    for n in &NEEDS {
        let r = Rect::new(0.0, u.y, a.w, 56.0 * s);
        u.y += r.h;
        if r.y > a.h || r.y + r.h < 0.0 {
            continue;
        }
        let on = a.can(n.0);
        let hit = Hit::Set(Set::Perm(n.0));
        pose(a, cv, r, hit);
        cv.icon(n.1, u.m + 13.0 * s, r.cy(), 24.0 * s, if on { t.acc } else { t.fg });
        let w = r.w - 2.0 * u.m - 80.0 * s;
        cv.text_fit(l(n.2, n.3), u.m + 40.0 * s, r.y + 24.0 * s, Light, 18.0 * s, t.fg, w);
        cv.text_fit(l(n.4, n.5), u.m + 40.0 * s, r.y + 44.0 * s, Light, 13.5 * s, t.dim, w);
        cv.icon(if on { ic::CHECK } else { ic::CHEVRON_RIGHT }, r.w - u.m - 12.0 * s, r.cy(), 22.0 * s, if on { t.acc } else { t.dim });
        cv.hit(r, hit);
        cv.restore();
    }
    u.y += 10.0 * s;
}

/// Hakkında: sürüm, güncelleme, kaynak kodu ve destek
fn about(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s) = (u.a, u.t, u.s);
    // Üst kart: logo, ad, sürüm
    let r = Rect::new(u.m, u.y, u.wide(), 138.0 * s);
    let (c0, c1) = (Color::hex(0x101a33), Color::hex(0x173a63));
    cv.tile4(r, 16.0 * s, [c0, c1, c0.mix(c1, 0.4), Color::hex(0x14504f)], None);
    crate::view::logo(cv, r.x + 62.0 * s, r.cy() + 5.0 * s, 36.0 * s, [Color::hex(0x1b8cf0), Color::hex(0x00bcf5), Color::hex(0x40dc84)]);
    let x = r.x + 118.0 * s;
    let room = r.w - 130.0 * s;
    cv.text_fit("WinKaroid", x, r.y + 56.0 * s, Light, 33.0 * s, WHITE, room);
    cv.text_fit(&format!("{} {}", l("Sürüm", "Version"), env!("CARGO_PKG_VERSION")), x + 1.0 * s, r.y + 80.0 * s, Bold, 14.5 * s, WHITE, room);
    cv.text_fit(l("Canlı kutucuklu Android ana ekranı", "A live tile home screen for Android"), x + 1.0 * s, r.y + 103.0 * s, Light, 14.0 * s, WHITE.a(0.8), room);
    u.y += r.h + 14.0 * s;

    // Güncelleme kartı
    use crate::update::Stage;
    let up = &a.update;
    let busy = matches!(up.stage, Stage::Checking | Stage::Downloading);
    let new = up.found.is_some();
    let (big, small) = a.update_text();
    let (ink, sub) = if new { (WHITE, WHITE.a(0.85)) } else { (t.fg, t.dim) };
    let notes = up.found.as_ref().map_or("", |r| r.notes.as_str());
    let room = u.wide() - 84.0 * s;
    let n = cv.lines(&small, Light, 14.5 * s, room).min(4);
    let r = Rect::new(u.m, u.y, u.wide(), (62.0 + n as f32 * 18.6) * s);
    let hit = Hit::Set(if new { Set::Update } else { Set::UpdateCheck });
    pose(a, cv, r, hit);
    cv.tile(r, 12.0 * s, if new { Color::hex(0x1f7a4d) } else { t.fg.a(0.10) }, None);
    cv.icon(if new || busy { ic::DOWNLOAD } else if up.known { ic::CHECK } else { ic::REFRESH }, r.x + 34.0 * s, r.cy(), 31.0 * s, ink);
    cv.text_fit(&big, r.x + 66.0 * s, r.y + 34.0 * s, Bold, 17.5 * s, ink, room);
    cv.paragraph(&small, r.x + 66.0 * s, r.y + 57.0 * s, Light, 14.5 * s, sub, room, 4);
    if busy {
        crate::feed::dots(a, cv, Rect::new(r.x, r.y + r.h - 9.0 * s, r.w, 5.0 * s), ink);
    }
    cv.hit(r, hit);
    cv.restore();
    u.y += r.h + 10.0 * s;
    if new {
        let label = match up.stage {
            Stage::Downloading => l("indiriliyor…", "downloading…"),
            Stage::Failed(_) | Stage::Allow | Stage::Installing => l("yeniden dene", "try again"),
            _ => l("şimdi güncelle", "update now"),
        };
        u.button(cv, label, "", Set::Update);
        if !notes.is_empty() {
            u.head(cv, l("Bu sürümde", "In this version"));
            for x in notes.lines() {
                let n = cv.paragraph(x, u.m, u.y + 18.0 * s, Light, 15.5 * s, t.fg, u.wide(), 5);
                u.y += (n as f32 * 19.8 + 5.0) * s;
            }
            u.y += 10.0 * s;
        }
        u.button(cv, l("tarayıcıdan indir", "download in browser"), l("Güncelleme buradan kurulmazsa GitHub sayfasındaki WinKaroid.apk dosyasını indirip aç.", "If it cannot install from here, download WinKaroid.apk from the GitHub page and open it."), Set::Web(2));
    }
    u.toggle(cv, l("Güncellemeleri denetle", "Check for updates"), a.cfg.updates, Flag::Updates);
    if a.cfg.updates {
        u.toggle(cv, l("Yeni sürüm çıkınca bildirim gönder", "Notify me about new versions"), a.cfg.update_note, Flag::UpdateNote);
        if a.cfg.update_note && a.perms != 0 && !a.can(crate::app::perm::NOTIFY) {
            u.button(cv, l("bildirim iznini ver", "allow notifications"), "", Set::Perm(crate::app::perm::NOTIFY));
        }
    }

    u.head(cv, l("Proje", "Project"));
    if up.fund.is_some() {
        u.go(cv, ic::COFFEE, l("Bir kahve ısmarla", "Buy me a coffee"), l("isteğe bağlı; her özellik zaten ücretsiz", "optional; every feature is free anyway"), Set::Web(3));
    }
    u.go(cv, ic::CODE, "GitHub", crate::update::REPO, Set::Web(0));
    u.go(cv, ic::BUG_REPORT, l("Sorun bildir, fikir ver", "Report a problem or idea"), l("GitHub'da yeni bir konu açar", "opens an issue on GitHub"), Set::Web(1));
    u.go(cv, ic::HISTORY, l("Tüm sürümler", "All versions"), l("nelerin değiştiği", "what changed"), Set::Web(2));
    u.y += 8.0 * s;
    u.head(cv, l("Ücretsiz ve açık kaynak", "Free and open source"));
    u.text(cv, l("WinKaroid tamamen ücretsizdir; reklam yoktur, kilitli özellik yoktur. Kodu GPL-3.0 lisansıyla açıktır: herkes inceleyebilir, değiştirebilir ve aynı lisansla paylaşabilir.", "WinKaroid is completely free, with no ads and no locked features. The code is open under GPL-3.0: anyone can read it, change it and share it under the same licence."));
    u.go(cv, ic::SHIELD, l("Lisans", "Licence"), "GPL-3.0", Set::Web(4));
    u.head(cv, l("Gizlilik", "Privacy"));
    u.text(cv, l("Hesap yok, takip yok, WinKaroid'in bir sunucusu yok. Bildirimlerin ve kullanım kaydın telefonda kalır. Hava, haber gibi bilgiler doğrudan kaynağından alınır; sürüm denetimi yalnız GitHub'a sorar.", "No account, no tracking, no WinKaroid server. Notifications and usage stay on the phone. Weather, news and the like come straight from their sources; the version check only asks GitHub."));
    u.head(cv, l("Emeği geçenler", "Credits"));
    u.text(cv, l("Yazı tipi Open Sans (OFL), simgeler Material Symbols (Apache 2.0). Hava: Open-Meteo (CC BY 4.0) ve MET Norway. Deprem: AFAD. Kur: Frankfurter. Kripto: CoinGecko. Altın: gold-api.com. Bilgi: Vikipedi (CC BY-SA).", "Font: Open Sans (OFL). Icons: Material Symbols (Apache 2.0). Weather: Open-Meteo (CC BY 4.0) and MET Norway. Earthquakes: AFAD. Rates: Frankfurter. Crypto: CoinGecko. Gold: gold-api.com. Facts: Wikipedia (CC BY-SA)."));
    u.text(cv, l("Bağımsız bir projedir; Microsoft ya da Google ile bir bağlantısı yoktur.", "An independent project, not affiliated with Microsoft or Google."));
}

/// İnternet izni: durum, telefonun kapattığı yeri açma adımları ve sınama
fn net(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s) = (u.a, u.t, u.s);
    let n = &a.live.net;
    let (icon, txt, col) = if a.cut_off() {
        (ic::WIFI_OFF, l("Telefonda internet var ama WinKaroid'e kapalı.", "The phone is online but WinKaroid is blocked."), Color::hex(0xc2410c))
    } else if !n.up {
        (ic::WIFI_OFF, l("Telefon şu an bir ağa bağlı değil.", "The phone is not on a network right now."), Color::hex(0x8a6d1a))
    } else if a.live.err.is_empty() {
        (ic::CHECK, l("WinKaroid internete çıkabiliyor.", "WinKaroid can reach the internet."), Color::hex(0x1f7a4d))
    } else {
        (ic::INFO, l("Ağ var ama bazı adresler yanıt vermiyor.", "Online, but some addresses do not answer."), Color::hex(0x8a6d1a))
    };
    let r = Rect::new(u.m, u.y, u.wide(), 72.0 * s);
    cv.tile(r, 12.0 * s, col, None);
    cv.icon(icon, r.x + 34.0 * s, r.cy(), 31.0 * s, WHITE);
    cv.paragraph(txt, r.x + 64.0 * s, r.y + 32.0 * s, Light, 17.5 * s, WHITE, r.w - 78.0 * s, 2);
    u.y += r.h + 14.0 * s;
    u.head(cv, l("İnternet izni verme", "Allowing internet access"));
    u.text(cv, l("Bazı telefonlarda her uygulamanın Wi-Fi ve mobil veri izni ayrı ayrı kapatılabiliyor. WinKaroid bunu kendi açamaz, sayfayı senin için açar:", "Some phones can block Wi-Fi and mobile data per app. WinKaroid cannot change that itself, but it opens the page for you:"));
    u.button(cv, l("1. WinKaroid'in sayfasını aç", "1. open WinKaroid's page"), l("Açılan sayfada \"Veri kullanımını kısıtla\" satırına dokun. Wi-Fi, SIM 1 ve SIM 2 kutularının hepsini işaretle, Tamam de ve buraya dön.", "Tap \"Restrict data usage\", tick Wi-Fi, SIM 1 and SIM 2, press OK and come back."), Set::NetInfo);
    u.button(cv, l("2. veri tasarrufundan muaf tut", "2. exempt from data saver"), if n.saver { l("Veri tasarrufu şu an açık: WinKaroid'i serbest bırak.", "Data saver is on now: let WinKaroid through.") } else { l("Veri tasarrufu kullanıyorsan WinKaroid'in yanındaki anahtarı aç.", "If you use data saver, turn on the switch next to WinKaroid.") }, Set::NetFree);
    u.button(cv, if a.live.testing { l("sınanıyor…", "testing…") } else { l("3. bağlantıyı sına", "3. test the connection") }, "", Set::NetTest);
    if a.live.testing {
        crate::feed::dots(a, cv, Rect::new(u.m, u.y, u.wide(), 5.0 * s), t.acc);
        u.y += 18.0 * s;
    }
    if let Some(v) = &a.live.test {
        for (name, bad) in v {
            let c = if bad.is_none() { Color::hex(0x2fa36b) } else { Color::hex(0xe5633a) };
            cv.icon(if bad.is_none() { ic::CHECK } else { ic::CLOSE }, u.m + 12.0 * s, u.y + 15.0 * s, 22.0 * s, c);
            cv.text_fit(name, u.m + 32.0 * s, u.y + 21.0 * s, Light, 16.5 * s, t.fg, u.wide() - 34.0 * s);
            u.y += 30.0 * s;
            if let Some(e) = bad {
                let n = cv.paragraph(e, u.m + 32.0 * s, u.y + 11.0 * s, Light, 13.0 * s, t.dim, u.wide() - 34.0 * s, 4);
                u.y += (n as f32 * 17.0 + 6.0) * s;
            }
        }
        u.y += 8.0 * s;
        u.text(cv, l("Yine olmazsa bu sayfanın ekran görüntüsünü al; sorunun yeri burada yazıyor.", "If it still fails, take a screenshot of this page; it shows where the problem is."));
    }
    u.text(cv, l("Reklam engelleyen bir DNS ya da VPN kullanıyorsan onu da kapatıp dene.", "If you use an ad-blocking DNS or a VPN, try turning it off too."));
}

/// Hazır düzenin küçük resmi: gerçek kutuların yeri, zemini ve simgesi
fn thumb(a: &App, cv: &mut Canvas, t: &Theme, k: usize, r: Rect) {
    let s = a.s;
    let apps: Vec<String> = a.apps.iter().filter(|x| !x.system).take(8).map(|x| x.id.clone()).collect();
    let v = layouts::build(k, &apps, 4, &mut 0);
    let g = 2.0 * s;
    let z = (r.w + g) / 4.0;
    cv.save();
    cv.clip(r);
    for x in &v {
        let (w, h) = x.size.span();
        let q = Rect::new(r.x + x.col as f32 * z, r.y + x.row as f32 * z, w as f32 * z - g, h as f32 * z - g);
        if q.y > r.y + r.h {
            continue;
        }
        let gr = crate::view::ground(a, x, t.acc);
        cv.tile4(q, 3.5 * s, gr.c, None);
        let id = x.app().unwrap_or("");
        let i = q.w.min(q.h) * 0.5;
        match W::parse(id) {
            Some(w) => cv.icon(w.icon(), q.cx(), q.cy(), i.min(22.0 * s), gr.ink().a(0.9)),
            None => app_icon(a, cv, id, q.cx(), q.cy(), i.min(20.0 * s), &gr, gr.ink()),
        }
    }
    cv.restore();
}

/// Canlı önizleme: gerçek boyda çizilip küçültülür.
fn preview(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, r: Rect) {
    let (full, k) = fit(a, x.size, r);
    cv.save();
    cv.transform(Mat::scale(k, r.cx(), r.cy()));
    crate::view::face(a, cv, t, x, full, true);
    cv.restore();
}

fn gallery(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s) = (u.a, u.t, u.s);
    u.text(cv, l("Dokunduğun kutu ana sayfanın sonuna eklenir. Boyunu ve yerini orada değiştirebilirsin.", "The tile you tap is added at the end of the home page, where you can move and resize it."));
    u.go(cv, ic::WIDGETS, l("uygulamaların widget'ları", "widgets from your apps"), l("telefondaki diğer uygulamalardan ekle", "add from other apps on the phone"), Set::Hosts);
    let names = widgets::categories();
    let (g, w) = (10.0 * s, (u.wide() - 10.0 * s) / 2.0);
    let (ph, h) = (w * 0.72, w * 0.72 + 32.0 * s);
    for (c, name) in names.iter().enumerate() {
        u.head(cv, name);
        let v: Vec<(usize, W)> = W::ALL.iter().copied().enumerate().filter(|x| x.1.cat() as usize == c && !widgets::retired(x.1)).collect();
        for (k, (i, wd)) in v.iter().enumerate() {
            let r = Rect::new(u.m + (k % 2) as f32 * (w + g), u.y + (k / 2) as f32 * (h + g), w, h);
            if r.y > a.h || r.y + r.h < 0.0 {
                continue;
            }
            let hit = Hit::Set(Set::Add(*i));
            pose(a, cv, r, hit);
            cv.rect(r, t.fg.a(0.07));
            let size = if wd.size() == Size::Small { Size::Medium } else { wd.size() };
            preview(a, cv, t, &sample(*wd, size), Rect::new(r.x + 8.0 * s, r.y + 8.0 * s, w - 16.0 * s, ph - 12.0 * s));
            cv.text_fit(wd.name(), r.x + 8.0 * s, r.y + h - 10.0 * s, Light, 14.5 * s, t.fg, w - 40.0 * s);
            cv.icon(ic::ADD, r.x + w - 16.0 * s, r.y + h - 15.0 * s, 20.0 * s, t.acc);
            cv.hit(r, hit);
            cv.restore();
        }
        u.y += v.len().div_ceil(2) as f32 * (h + g);
    }
}

fn editor(u: &mut Ui, cv: &mut Canvas, x: &Tile) {
    let (a, s) = (u.a, u.s);
    let area = Rect::new(u.m, u.y, u.wide(), 150.0 * s);
    let mut copy = x.clone();
    copy.uid = 0;
    preview(a, cv, u.t, &copy, area);
    u.y += 162.0 * s;
    let w = x.app().and_then(W::parse);
    match w {
        Some(W::World) => {
            u.text(cv, l("Şehirleri değiştirmek için dokun.", "Tap to change the cities."));
            u.chips(cv, "", &["1", "2", "3"], 9, |i| Set::Tune(i as i8 + 1));
        }
        Some(W::Until) => {
            let d = widgets::numbers(&x.data).first().copied().unwrap_or(a.today());
            let (y, m, day) = wx::civil(d);
            u.head(cv, &format!("{day} {} {y}", tr::month(m - 1)));
            u.chips(cv, "", &[l("- gün", "- day"), l("- ay", "- month"), l("- yıl", "- year")], 9, |i| Set::Tune(-(i as i8 + 1)));
            u.chips(cv, "", &[l("+ gün", "+ day"), l("+ ay", "+ month"), l("+ yıl", "+ year")], 9, |i| Set::Tune(i as i8 + 1));
        }
        Some(W::Todo) => u.button(cv, l("bitenleri sil", "remove finished"), "", Set::Tune(1)),
        Some(W::Contact) => u.button(cv, l("kişi seç", "pick a contact"), l("Rehber izni istemez; yalnız seçtiğin kişi okunur.", "No contacts permission; only the person you pick is read."), Set::Tune(1)),
        Some(W::Tube) => u.button(cv, l("kanalı değiştir", "change channel"), l("YouTube adresindeki @ad. Sayı herkese açık kanal sayfasından okunur; YouTube onu yuvarlayarak yazar.", "The @name in the YouTube address. The number comes from the public channel page, which rounds it."), Set::Tune(1)),
        Some(W::Prayer | W::PrayerLeft) => {
            let city = a.city.as_ref().map_or(l("şehir seç", "choose city"), |x| &x.0);
            u.button(cv, city, l("Vakitler telefonda, Diyanet'in ölçüleriyle hesaplanır; ilçeye göre 1-2 dakika oynayabilir.", "Calculated on the phone with the Diyanet method; may differ by 1-2 minutes."), Set::Tune(1));
        }
        Some(W::Link) => u.button(cv, l("adresi değiştir", "change address"), &x.data, Set::Tune(1)),
        Some(W::Photo | W::PhotoClock) => u.button(cv, l("fotoğraf seç", "choose photos"), "", Set::Tune(1)),
        Some(W::Counter | W::Habit | W::Water) => u.button(cv, l("sıfırla", "reset"), "", Set::Tune(1)),
        _ => {
            if x.app().and_then(role).is_some() {
                let now = x.app().map_or("", |i| a.label(i));
                u.button(cv, l("hangi uygulama açılsın", "which app opens"), now, Set::Tune(1));
            }
        }
    }
    if x.kids().is_none() {
        let own = x.app().map_or("", |i| a.label(i));
        u.button(cv, l("ad ver", "rename"), if x.name.is_empty() { own } else { &x.name }, Set::Name);
    }
    if host_id(x).is_some() {
        let on = x.data.starts_with('1');
        u.head(cv, l("Görünüm", "Look"));
        u.chips(cv, "", &[l("Olduğu gibi", "As it is"), l("Temaya uyarla", "Match my theme")], on as usize, |i| if (i == 1) == on { Set::Go(Page::Tile(x.uid)) } else { Set::Tune(1) });
        u.text(cv, l("Uyarlanınca widget'ın düz zemini kalkar, yazıları tema rengine döner. Resimli widget'larda olduğu gibi bırakmak daha iyi durur.", "Matching removes the widget's flat background and recolours its text. Widgets with pictures look better as they are."));
    }
    u.head(cv, l("Boy", "Size"));
    let sizes: Vec<String> = Size::ALL.iter().map(|z| format!("{} x {}", z.0, z.1)).collect();
    let names: Vec<&str> = sizes.iter().map(String::as_str).collect();
    let now = Size::ALL.iter().position(|z| *z == x.size).unwrap_or(99);
    u.chips(cv, "", &names, now, |i| Set::Size(Size::ALL[i]));
    u.text(cv, l("Ana sayfada kutucuğun sağ alt köşesinden çekerek istediğin boyu verebilirsin.", "On the home page, drag the tile's bottom right corner for any size."));
    u.head(cv, l("Zemin", "Background"));
    let mut v = vec![l("Genel ayar", "Same as all")];
    v.extend(ground::names());
    let sel = match x.color {
        None => 0,
        Some(c) if c >= ground::OWN => c - ground::OWN + 1,
        _ => 99,
    };
    u.chips(cv, "", &v, sel, |i| Set::Color(i.checked_sub(1).map(|k| ground::OWN + k)));
    u.swatches(cv, x.color.filter(|c| *c < ACCENTS.len()), false, |i| Set::Color(Some(i)));
    if host_id(x).is_none() {
        u.head(cv, l("Bu kutunun görünümü", "This tile's look"));
        let any = l("Genel", "Default");
        u.chips(cv, l("Zemin biçimi", "Background style"), &[any, l("Saydam", "None"), l("Cam", "Glass"), l("Çerçeve", "Outline"), l("Dolu", "Solid")], x.look[0] as usize, |i| Set::Look(0, i as u8));
        u.chips(cv, l("Yazı ve simge rengi", "Text and icon colour"), &[any, l("Beyaz", "White"), l("Siyah", "Black"), l("Tema rengi", "Accent")], x.look[1] as usize, |i| Set::Look(1, i as u8));
        u.chips(cv, l("Köşeler", "Corners"), &[any, l("Kesik", "Cut"), l("Köşeli", "Square"), l("Yuvarlak", "Round")], x.look[2] as usize, |i| Set::Look(2, i as u8));
        u.chips(cv, l("Yazı kalınlığı", "Text weight"), &[l("İnce", "Light"), l("Kalın", "Bold")], x.look[3] as usize, |i| Set::Look(3, i as u8));
        u.chips(cv, l("Canlı dönüş", "Live flip"), &[any, l("Dönmesin", "Stay still")], x.look[4] as usize, |i| Set::Look(4, i as u8));
    }
    u.button(cv, l("ana sayfadan kaldır", "remove from home"), "", Set::Remove);
}
