//! Silgi: geçmiş tutmayan, izleyicileri engelleyen tarayıcı. Sayfayı telefonun web motoru gösterir;
//! geri kalan her şey (adres, çubuklar, ayarlar, silme) bu uygulamadadır.
use karo_kit::*;

const ENGINES: [(&str, &str); 5] = [
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Startpage", "https://www.startpage.com/sp/search?query="),
    ("Ecosia", "https://www.ecosia.org/search?q="),
    ("Google", "https://www.google.com/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
];
const RED: Color = rgb(0xc0392b);
const MAX_PINS: usize = 8;

// Dokunma alanları
const ADDRESS: u32 = 1;
const ERASE: u32 = 2;
const BACK: u32 = 3;
const FORWARD: u32 = 4;
const RELOAD: u32 = 5;
const MENU: u32 = 6;
const SETTINGS: u32 = 7;
const PIN: u32 = 8;
const FIND: u32 = 9;
const DESKTOP: u32 = 10;
const ELSEWHERE: u32 = 11;
const SHUT: u32 = 12;
const YES: u32 = 13;
const NO: u32 = 14;
const NEXT: u32 = 15;
const FIND_END: u32 = 16;
const JS: u32 = 20;
const COOKIES: u32 = 21;
const TRACKERS: u32 = 22;
const WIPE_PINS: u32 = 23;
const SITE: u32 = 100;
const UNPIN: u32 = 200;
const ENGINE: u32 = 300;
const ZOOM: u32 = 320;
// Yazı girişleri
const ASK_URL: u32 = 1;
const ASK_FIND: u32 = 2;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Start,
    Page,
    Settings,
}

struct Silgi {
    view: View,
    menu: bool,
    url: String,
    title: String,
    progress: u32,
    busy: bool,
    nav: u32,
    blocked: u32,
    total: u32,
    failed: Option<String>,
    /// Sayfanın açmak istediği başka uygulama ya da indirmek istediği dosya
    offer: Option<(bool, String)>,
    find: Option<(String, u32)>,
    pins: Vec<(String, String)>,
    engine: usize,
    js: bool,
    cookies: bool,
    trackers: bool,
    desktop: bool,
    zoom: u32,
    wiped: f64,
    scroll: f32,
    reach: f32,
}

fn host(url: &str) -> &str {
    let h = url.split_once("://").map_or(url, |x| x.1).split(['/', '?', '#']).next().unwrap_or("");
    let h = h.rsplit('@').next().unwrap_or(h);
    h.strip_prefix("www.").unwrap_or(h)
}
fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Adres mi, arama mı? Adresler hep https ile açılır.
fn target(s: &str, engine: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let low = s.to_lowercase();
    for p in ["https://", "http://"] {
        if let Some(rest) = low.strip_prefix(p) {
            return (!rest.is_empty()).then(|| format!("https://{}", &s[p.len()..]));
        }
    }
    let h = host(s);
    let name = h.split(':').next().unwrap_or("");
    let end = name.rsplit('.').next().unwrap_or("");
    let site = !s.contains(char::is_whitespace) && name.contains('.') && !name.starts_with('.') && end.len() > 1
        && end.chars().all(|c| c.is_alphabetic()) && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-'));
    Some(if site { format!("https://{s}") } else { format!("{engine}{}", encode(s)) })
}

impl Silgi {
    fn options(&self) {
        let mut o = self.zoom.to_string();
        for (on, c) in [(self.js, 'j'), (self.cookies, 'c'), (self.trackers, 't'), (self.desktop, 'd')] {
            if on {
                o.push(c);
            }
        }
        web::options(&o);
    }
    fn save(&self) {
        store("ayar", &format!("{} {} {} {} {} {}", self.engine, self.js as u8, self.cookies as u8, self.trackers as u8, self.zoom, self.total));
        store("sik", &self.pins.iter().map(|p| format!("{}\t{}", p.0, p.1)).collect::<Vec<_>>().join("\n"));
    }
    fn go(&mut self, url: String) {
        self.options();
        web::load(&url);
        (self.view, self.menu, self.url, self.failed, self.find) = (View::Page, false, url, None, None);
        (self.title, self.progress, self.busy, self.nav) = (String::new(), 5, true, 0);
    }
    fn erase(&mut self) {
        web::hide();
        web::erase();
        self.total = self.total.saturating_add(self.blocked);
        self.save();
        (self.view, self.menu, self.blocked, self.nav, self.desktop) = (View::Start, false, 0, 0, false);
        (self.url, self.title, self.failed, self.offer, self.find, self.busy) = Default::default();
        self.wiped = now();
        haptic();
    }
    fn pinned(&self) -> Option<usize> {
        self.pins.iter().position(|p| host(&p.1) == host(&self.url))
    }

    fn field(&self, ui: &mut Ui, r: Rect, s: &str) {
        ui.tile(r, 9.0, if ui.dark { rgb(0x262626) } else { rgb(0xe9e9e9) });
        ui.hit(r, ADDRESS);
        ui.icon("search", r.x + 26.0, r.cy(), 22.0, ui.dim);
        ui.text(s, r.x + 50.0, r.cy() + 6.0, 17.0, false, ui.dim, r.w - 60.0);
    }
    fn start(&mut self, ui: &mut Ui) {
        let m = 20.0;
        ui.text("SİLGİ", m, ui.top + 28.0, 14.0, true, ui.accent, 200.0);
        ui.text(lang("iz bırakma", "no trace"), m - 2.0, ui.top + 78.0, 48.0, false, ui.fg, ui.w - m);
        ui.icon("settings", ui.w - 34.0, ui.top + 24.0, 23.0, ui.dim);
        ui.hit(Rect::new(ui.w - 62.0, ui.top, 62.0, 52.0), SETTINGS);
        let mut y = ui.top + 104.0;
        self.field(ui, Rect::new(m, y, ui.w - 2.0 * m, 54.0), lang("Ara ya da adres yaz", "Search or type an address"));
        y += 78.0;
        // Sık girilenler: dörtlü karolar
        let g = 7.0;
        let z = (ui.w - 2.0 * m - 3.0 * g) / 4.0;
        for (i, (name, url)) in self.pins.iter().enumerate() {
            let r = Rect::new(m + (i % 4) as f32 * (z + g), y + (i / 4) as f32 * (z + g), z, z);
            let on = ui.hit(r, SITE + i as u32);
            ui.tile(r, 9.0, if on { ui.fg } else { ui.accent });
            let ink = if on { ui.bg } else { WHITE };
            let first: String = host(url).chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            ui.center(&first, r.cx(), r.y + z * 0.56, z * 0.44, false, ink, z);
            ui.center(name, r.cx(), r.y + z - 9.0, 12.0, false, ink, z - 8.0);
        }
        y += self.pins.len().div_ceil(4) as f32 * (z + g);
        if self.pins.is_empty() {
            y += 18.0 * ui.para(lang("Bir sitedeyken menüden \"başlangıca ekle\" dersen karosu burada durur.", "While on a site, choose \"pin to start\" in the menu to keep its tile here."), m, y + 14.0, 15.0, ui.dim, ui.w - 2.0 * m, 3) as f32;
        }
        y += 26.0;
        ui.icon("shield", m + 13.0, y + 16.0, 27.0, ui.accent);
        let n = self.total;
        ui.text(&format!("{n}"), m + 38.0, y + 17.0, 24.0, false, ui.fg, 200.0);
        ui.text(lang("izleyici ve reklam isteği engellendi", "trackers and ad requests blocked"), m + 38.0, y + 37.0, 14.0, false, ui.dim, ui.w - 80.0);
        y += 62.0;
        ui.para(lang("Geçmiş, çerez ve önbellek saklanmaz: kırmızı silgiye bastığında ya da uygulama kapandığında hepsi silinir. İndirdiğin dosyalar telefonda kalır. İnternet sağlayıcın ve siteler ziyaretini yine görebilir.", "No history, cookies or cache are kept: everything goes when you press the red eraser or the app closes. Files you download stay. Your provider and the sites can still see your visit."), m, y + 14.0, 14.0, ui.dim, ui.w - 2.0 * m, 7);

        // Silme hareketi: kırmızı karolar ekranı süpürür
        let t = (now() - self.wiped) as f32 / 0.55;
        if t < 1.0 {
            wake(0.0);
            let c = ui.w / 5.0;
            for i in 0..5 {
                for k in 0..(ui.h / c) as usize + 1 {
                    let d = (t * 1.9 - (i + k) as f32 * 0.07).clamp(0.0, 1.0);
                    let s = c * (1.0 - d);
                    ui.fill(Rect::new(i as f32 * c + (c - s), k as f32 * c, s, c), RED);
                }
            }
        }
    }
    fn page(&mut self, ui: &mut Ui) {
        // Üst çubuk
        let bar = Rect::new(0.0, 0.0, ui.w, ui.top + 54.0);
        ui.fill(bar, if ui.dark { rgb(0x181818) } else { rgb(0xf0f0f0) });
        let y = ui.top + 27.0;
        ui.icon(if self.trackers { "shield" } else { "info" }, 26.0, y, 23.0, if self.trackers { ui.accent } else { RED });
        ui.text(&self.blocked.to_string(), 42.0, y + 5.0, 14.0, true, ui.dim, 40.0);
        let x = if self.blocked > 99 { 76.0 } else { 66.0 };
        ui.hit(Rect::new(0.0, ui.top, x, 54.0), SETTINGS);
        ui.text(host(&self.url), x, y + 6.0, 18.0, false, ui.fg, ui.w - x - 56.0);
        ui.hit(Rect::new(x, ui.top, ui.w - x - 54.0, 54.0), ADDRESS);
        ui.icon(if self.busy { "close" } else { "refresh" }, ui.w - 28.0, y, 23.0, ui.fg);
        ui.hit(Rect::new(ui.w - 54.0, ui.top, 54.0, 54.0), RELOAD);
        if self.busy {
            ui.fill(Rect::new(0.0, bar.h - 3.0, ui.w * self.progress as f32 / 100.0, 3.0), ui.accent);
        }
        // Alt çubuk
        let low = ui.h - ui.bottom - 56.0;
        ui.fill(Rect::new(0.0, low, ui.w, 56.0 + ui.bottom), if ui.dark { rgb(0x181818) } else { rgb(0xf0f0f0) });
        let cy = low + 28.0;
        if let Some((q, n)) = &self.find {
            ui.text(q, 18.0, cy + 6.0, 17.0, false, ui.fg, ui.w * 0.42);
            ui.text(&format!("{n} {}", lang("sonuç", "found")), ui.w * 0.48, cy + 5.0, 14.0, false, ui.dim, 80.0);
            ui.icon("arrow_forward", ui.w - 84.0, cy, 24.0, ui.fg);
            ui.hit(Rect::new(ui.w - 112.0, low, 56.0, 56.0), NEXT);
            ui.icon("close", ui.w - 28.0, cy, 24.0, ui.fg);
            ui.hit(Rect::new(ui.w - 56.0, low, 56.0, 56.0), FIND_END);
        } else {
            let w = ui.w / 5.0;
            let star = if self.pinned().is_some() { "check" } else { "keep" };
            for (i, (icon, id, on)) in [("arrow_back", BACK, self.nav & 1 > 0), ("arrow_forward", FORWARD, self.nav & 2 > 0), ("", ERASE, true), (star, PIN, true), ("more_horiz", MENU, true)].into_iter().enumerate() {
                let r = Rect::new(i as f32 * w, low, w, 56.0);
                let down = ui.hit(r, id);
                if id == ERASE {
                    let q = Rect::new(r.cx() - 27.0, cy - 21.0, 54.0, 42.0);
                    ui.tile(q, 9.0, if down { ui.fg } else { RED });
                    eraser(ui, q.cx(), q.cy(), 1.0, if down { ui.bg } else { WHITE });
                } else {
                    ui.icon(icon, r.cx(), cy, 25.0, if on { ui.fg } else { fade(ui.fg, 0.28) });
                }
            }
        }
        let body = Rect::new(0.0, bar.h, ui.w, low - bar.h);
        if let Some(e) = &self.failed {
            web::hide();
            let m = 24.0;
            ui.text(lang("açılamadı", "can't open"), m, body.y + 80.0, 44.0, false, ui.fg, ui.w - m);
            ui.para(&reason(e), m, body.y + 118.0, 16.0, ui.dim, ui.w - 2.0 * m, 5);
            ui.button(Rect::new(m, body.y + 210.0, ui.w - 2.0 * m, 46.0), lang("yeniden dene", "try again"), RELOAD);
        } else if self.menu {
            web::hide();
            self.sheet(ui, body);
        } else if let Some((file, u)) = self.offer.clone() {
            web::hide();
            let m = 24.0;
            ui.text(if file { lang("indir", "download") } else { lang("dışarı çık", "leave") }, m, body.y + 80.0, 44.0, false, ui.fg, ui.w - m);
            let q = if file { lang("Site bu dosyayı indirmek istiyor. Kaynağına güveniyorsan indir:", "The site wants to download this file. Only accept if you trust it:") } else { lang("Sayfa bu adresi başka bir uygulamada açmak istiyor. Orada izin silinmez:", "The page wants to open this in another app. Silgi cannot erase your trace there:") };
            let n = ui.para(q, m, body.y + 118.0, 16.0, ui.dim, ui.w - 2.0 * m, 4) as f32;
            ui.para(&u, m, body.y + 130.0 + n * 21.0, 15.0, ui.fg, ui.w - 2.0 * m, 4);
            let w = (ui.w - 2.0 * m - 10.0) / 2.0;
            ui.button(Rect::new(m, body.y + 260.0, w, 46.0), if file { lang("indir", "download") } else { lang("aç", "open") }, YES);
            ui.button(Rect::new(m + w + 10.0, body.y + 260.0, w, 46.0), lang("vazgeç", "cancel"), NO);
        } else {
            web::place(body);
        }
    }
    fn sheet(&mut self, ui: &mut Ui, r: Rect) {
        ui.hit(r, SHUT);
        let m = 24.0;
        ui.text(if self.title.is_empty() { host(&self.url) } else { &self.title }, m, r.y + 40.0, 21.0, false, ui.fg, ui.w - 2.0 * m);
        ui.para(&self.url, m, r.y + 64.0, 13.5, ui.dim, ui.w - 2.0 * m, 2);
        let pin = if self.pinned().is_some() { lang("başlangıçtan kaldır", "unpin from start") } else { lang("başlangıca ekle", "pin to start") };
        let view = if self.desktop { lang("mobil görünüm", "mobile site") } else { lang("masaüstü görünümü", "desktop site") };
        let rows = [
            ("keep", pin, PIN), ("search", lang("sayfada bul", "find in page"), FIND), ("computer", view, DESKTOP),
            ("open_in_new", lang("başka tarayıcıda aç", "open in another browser"), ELSEWHERE), ("settings", lang("ayarlar", "settings"), SETTINGS),
        ];
        for (i, (icon, s, id)) in rows.into_iter().enumerate() {
            let q = Rect::new(0.0, r.y + 96.0 + i as f32 * 56.0, ui.w, 56.0);
            if ui.hit(q, id) {
                ui.fill(q, fade(ui.fg, 0.1));
            }
            ui.icon(icon, m + 12.0, q.cy(), 24.0, ui.accent);
            ui.text(s, m + 42.0, q.cy() + 8.0, 23.0, false, ui.fg, ui.w - 90.0);
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        let m = 20.0;
        let full = Rect::new(0.0, ui.top, ui.w, ui.h - ui.top - ui.bottom);
        ui.clip(full);
        let mut y = ui.top - self.scroll;
        ui.text("SİLGİ", m, y + 28.0, 14.0, true, ui.accent, 200.0);
        ui.text(lang("ayarlar", "settings"), m - 2.0, y + 78.0, 48.0, false, ui.fg, ui.w - m);
        y += 104.0;
        for (s, note, on, id) in [
            (lang("İzleyicileri engelle", "Block trackers"), lang("Reklam, ölçüm ve sosyal medya izleyicileri yüklenmez", "Ad, analytics and social trackers do not load"), self.trackers, TRACKERS),
            (lang("Çerezlere izin ver", "Allow cookies"), lang("Yalnız girdiğin sitenin; silgiyle birlikte gider", "Only for the site you visit; erased with the rest"), self.cookies, COOKIES),
            ("JavaScript", lang("Kapatınca çoğu site bozulur", "Most sites break without it"), self.js, JS),
        ] {
            let r = Rect::new(0.0, y, ui.w, 68.0);
            ui.hit(r, id);
            ui.text(s, m, y + 27.0, 19.0, false, ui.fg, ui.w - 120.0);
            ui.text(note, m, y + 48.0, 13.5, false, ui.dim, ui.w - 110.0);
            let b = Rect::new(ui.w - m - 54.0, y + 17.0, 54.0, 24.0);
            ui.frame(b, 1.8, if on { ui.accent } else { ui.dim });
            if on {
                ui.fill(Rect::new(b.x + 4.0, b.y + 4.0, b.w - 8.0, b.h - 8.0), ui.accent);
            }
            ui.fill(Rect::new(if on { b.x + b.w - 11.0 } else { b.x - 1.0 }, b.y - 3.0, 12.0, b.h + 6.0), ui.fg);
            y += 68.0;
        }
        let g = 6.0;
        let w = (ui.w - 2.0 * m - 2.0 * g) / 3.0;
        let chips = |ui: &mut Ui, y: &mut f32, head: &str, v: &[&str], sel: usize, id: u32| {
            ui.text(head, m, *y + 28.0, 16.0, true, ui.accent, ui.w - 2.0 * m);
            *y += 42.0;
            for (i, s) in v.iter().enumerate() {
                let r = Rect::new(m + (i % 3) as f32 * (w + g), *y + (i / 3) as f32 * 46.0, w, 40.0);
                ui.hit(r, id + i as u32);
                if i == sel {
                    ui.fill(r, ui.accent);
                } else {
                    ui.frame(r, 1.4, fade(ui.fg, 0.3));
                }
                ui.center(s, r.cx(), r.cy() + 5.5, 15.0, false, if i == sel { WHITE } else { ui.fg }, w - 6.0);
            }
            *y += v.len().div_ceil(3) as f32 * 46.0 + 8.0;
        };
        chips(ui, &mut y, lang("Arama motoru", "Search engine"), &ENGINES.map(|e| e.0), self.engine, ENGINE);
        chips(ui, &mut y, lang("Sayfa yazısı", "Page text"), &[lang("Küçük", "Small"), lang("Orta", "Medium"), lang("Büyük", "Large")], self.zoom as usize - 1, ZOOM);
        ui.text(lang("Başlangıçtaki siteler", "Pinned sites"), m, y + 28.0, 16.0, true, ui.accent, ui.w);
        y += 40.0;
        for (i, p) in self.pins.iter().enumerate() {
            ui.text(&p.0, m, y + 27.0, 18.0, false, ui.fg, ui.w - 90.0);
            ui.icon("close", ui.w - 34.0, y + 21.0, 21.0, ui.dim);
            ui.hit(Rect::new(ui.w - 62.0, y, 62.0, 42.0), UNPIN + i as u32);
            y += 42.0;
        }
        if self.pins.is_empty() {
            ui.text(lang("Henüz yok", "None yet"), m, y + 16.0, 15.0, false, ui.dim, ui.w);
            y += 30.0;
        } else {
            ui.button(Rect::new(m, y + 8.0, ui.w - 2.0 * m, 42.0), lang("hepsini kaldır", "remove all"), WIPE_PINS);
            y += 62.0;
        }
        y += 12.0;
        let n = ui.para(lang("Yalnız güvenli (https) siteler açılır. Siteler konumuna, kamerana, mikrofonuna ve dosyalarına erişemez. Google Güvenli Tarama, tehlikeli adreslere karşı açıktır; bunun için adresin kısaltılmış izi Google'a sorulabilir.", "Only secure (https) sites open. Sites cannot reach your location, camera, microphone or files. Google Safe Browsing guards against dangerous addresses; it may ask Google about a shortened hash of the address."), m, y + 14.0, 14.0, ui.dim, ui.w - 2.0 * m, 9);
        y += n as f32 * 18.5 + 30.0;
        self.reach = (y + self.scroll - ui.top - full.h).max(0.0);
        ui.unclip();
    }
}

/// Eğik silgi simgesi
/// Web motorunun hata kodunun anlaşılır hali
fn reason(e: &str) -> String {
    let s = [
        ("NOT_ENCRYPTED", "Bu site şifreli bağlantı sunmuyor. Silgi yalnız şifreli sayfaları açar.", "This site has no encrypted connection. Silgi only opens encrypted pages."),
        ("CERT", "Sitenin güvenlik sertifikası geçersiz. Araya giren biri olabilir, bu yüzden açılmadı.", "The site's security certificate is not valid. Someone could be in between, so it was not opened."),
        ("NAME_NOT_RESOLVED", "Böyle bir site bulunamadı. Adresi ve bağlantını kontrol et.", "No such site. Check the address and your connection."),
        ("INTERNET_DISCONNECTED", "İnternet bağlantısı yok.", "No internet connection."),
        ("TIMED_OUT", "Site yanıt vermedi.", "The site did not answer."),
        ("OUT_OF_MEMORY", "Telefonun belleği doldu ve sayfa kapandı.", "The phone ran out of memory and the page closed."),
    ];
    s.iter().find(|x| e.contains(x.0)).map_or_else(|| e.to_string(), |x| lang(x.1, x.2).to_string())
}
fn eraser(ui: &mut Ui, x: f32, y: f32, k: f32, c: Color) {
    ui.line((x - 6.0 * k, y + 5.0 * k), (x + 6.0 * k, y - 6.0 * k), 11.0 * k, c);
    ui.line((x - 11.0 * k, y + 12.5 * k), (x + 12.0 * k, y + 12.5 * k), 2.4 * k, c);
}

impl App for Silgi {
    fn new() -> Silgi {
        let v: Vec<u32> = load("ayar").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: u32| v.get(i).copied().unwrap_or(or);
        let pins = load("sik").unwrap_or_default().lines().filter_map(|x| x.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).take(MAX_PINS).collect();
        // Önceki oturum yarıda kaldıysa izleri şimdi silinir.
        web::erase();
        Silgi {
            view: View::Start, menu: false, url: String::new(), title: String::new(), progress: 0, busy: false, nav: 0, blocked: 0, total: at(5, 0),
            failed: None, offer: None, find: None, pins, engine: (at(0, 0) as usize).min(ENGINES.len() - 1), js: at(1, 1) > 0, cookies: at(2, 1) > 0,
            trackers: at(3, 1) > 0, desktop: false, zoom: at(4, 2).clamp(1, 3), wiped: -9.0, scroll: 0.0, reach: 0.0,
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        match self.view {
            View::Page => self.page(ui),
            View::Start => {
                web::hide();
                self.start(ui)
            }
            View::Settings => {
                web::hide();
                self.settings(ui)
            }
        }
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if k == Touch::Move && self.view == View::Settings {
            self.scroll = (self.scroll - dy).clamp(0.0, self.reach);
        }
    }
    fn tap(&mut self, id: u32) {
        match id {
            ADDRESS => ask(ASK_URL, true, if self.view == View::Page { &self.url } else { "" }, lang("Ara ya da adres yaz", "Search or type an address")),
            ERASE => self.erase(),
            BACK => web::back(),
            FORWARD => web::forward(),
            RELOAD if self.failed.take().is_some() => self.go(self.url.clone()),
            RELOAD if self.busy => web::stop(),
            RELOAD => web::reload(),
            MENU => self.menu = !self.menu,
            SHUT => self.menu = false,
            SETTINGS => (self.view, self.menu, self.scroll) = (View::Settings, false, 0.0),
            PIN => {
                self.menu = false;
                match self.pinned() {
                    Some(i) => {
                        self.pins.remove(i);
                    }
                    None if self.pins.len() < MAX_PINS => {
                        let u = format!("https://{}/", self.url.split_once("://").map_or("", |x| x.1).split(['/', '?', '#']).next().unwrap_or(""));
                        self.pins.push((host(&self.url).to_string(), u));
                        toast(lang("Başlangıca eklendi", "Pinned to start"));
                    }
                    None => toast(lang("En çok 8 site eklenebilir", "You can pin up to 8 sites")),
                }
                self.save();
            }
            FIND => {
                self.menu = false;
                ask(ASK_FIND, false, "", lang("Sayfada ara", "Find in page"));
            }
            NEXT => web::find("\n"),
            FIND_END => {
                self.find = None;
                web::find("");
            }
            DESKTOP => {
                (self.desktop, self.menu) = (!self.desktop, false);
                self.options();
                web::reload();
            }
            ELSEWHERE => {
                self.menu = false;
                open(&self.url);
            }
            YES => {
                if let Some((file, u)) = self.offer.take() {
                    if file { web::download(&u) } else { open(&u) }
                }
            }
            NO => self.offer = None,
            JS | COOKIES | TRACKERS => {
                let f = match id {
                    JS => &mut self.js,
                    COOKIES => &mut self.cookies,
                    _ => &mut self.trackers,
                };
                *f = !*f;
                self.options();
                self.save();
            }
            WIPE_PINS => {
                self.pins.clear();
                self.save();
            }
            _ if id >= ZOOM => {
                self.zoom = id - ZOOM + 1;
                self.options();
                self.save();
            }
            _ if id >= ENGINE => {
                self.engine = (id - ENGINE) as usize;
                self.save();
            }
            _ if id >= UNPIN => {
                if self.pins.len() > (id - UNPIN) as usize {
                    self.pins.remove((id - UNPIN) as usize);
                    self.save();
                }
            }
            _ => {
                if let Some(p) = self.pins.get((id.wrapping_sub(SITE)) as usize) {
                    self.go(p.1.clone());
                }
            }
        }
    }
    fn back(&mut self) -> bool {
        match self.view {
            View::Settings => self.view = if self.url.is_empty() { View::Start } else { View::Page },
            View::Page if self.menu => self.menu = false,
            View::Page if self.offer.take().is_some() => {}
            View::Page if self.find.take().is_some() => web::find(""),
            View::Page if self.nav & 1 > 0 => {
                self.failed = None;
                web::back();
            }
            // İlk sayfadan geri dönmek oturumu siler.
            View::Page => self.erase(),
            View::Start => return false,
        }
        true
    }
    fn text(&mut self, id: u32, s: String) {
        if id == ASK_FIND {
            if !s.trim().is_empty() {
                web::find(s.trim());
                self.find = Some((s.trim().to_string(), 0));
            }
        } else if let Some(u) = target(&s, ENGINES[self.engine].1) {
            self.go(u);
        }
    }
    fn web(&mut self, e: Web) {
        if self.url.is_empty() {
            return;
        }
        match e {
            Web::Start(u) => (self.url, self.busy, self.progress, self.failed, self.find) = (u, true, 5, None, None),
            Web::Done(u) => (self.url, self.busy) = (u, false),
            Web::Progress(n) => self.progress = n,
            Web::Title(t) => self.title = t,
            Web::Blocked(n) => self.blocked = n,
            Web::Nav(n) => self.nav = n,
            Web::Outside(u) => self.offer = Some((false, u)),
            Web::Download(u) => self.offer = Some((true, u)),
            Web::Failed(s) => (self.failed, self.busy) = (Some(s), false),
            Web::Found(n) => {
                if let Some(f) = &mut self.find {
                    f.1 = n;
                }
            }
        }
    }
}

karo_kit::app!(Silgi);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let e = "https://a.b/?q=";
        for (s, want) in [
            ("ornek.com", "https://ornek.com"), (" http://Ornek.com/Yol ", "https://Ornek.com/Yol"), ("türkçe.com.tr/a?b=c", "https://türkçe.com.tr/a?b=c"),
            ("hava durumu", "https://a.b/?q=hava%20durumu"), ("3.14", "https://a.b/?q=3.14"), ("rust", "https://a.b/?q=rust"), ("javascript:alert(1)", "https://a.b/?q=javascript%3Aalert%281%29"),
            ("file:///etc/passwd", "https://a.b/?q=file%3A%2F%2F%2Fetc%2Fpasswd"), ("a.b c", "https://a.b/?q=a.b%20c"), ("localhost:80", "https://a.b/?q=localhost%3A80"),
        ] {
            assert_eq!(target(s, e).as_deref(), Some(want), "{s}");
        }
        assert_eq!((target("  ", e), target("https://", e)), (None, None));
        assert_eq!(host("https://www.ornek.com:8/x"), "ornek.com:8");
        assert_eq!(host("https://iyi.com@kotu.com/"), "kotu.com");
    }
}
