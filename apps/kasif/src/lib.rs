//! Kaşif: sekmeli, iz bırakmayan tarayıcı. Sayfaları telefonun web motoru gösterir; sekmeler, çubuklar,
//! menü, ayarlar ve silme bu uygulamadadır. Adres çubuğu Lumia'daki gibi alttadır.
use karo_kit::*;

const ENGINES: [(&str, &str); 5] = [
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Startpage", "https://www.startpage.com/sp/search?query="),
    ("Ecosia", "https://www.ecosia.org/search?q="),
    ("Google", "https://www.google.com/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
];
const RED: Color = rgb(0xd13438);
const BLUE: Color = rgb(0x1557c0);
const MAX_PINS: usize = 11;
const MAX_TABS: usize = 8;
const BAR: f32 = 58.0;
/// Site karolarının renkleri; adres hep aynı rengi alır
const PAINT: [u32; 8] = [0x0078a8, 0x7a3e9d, 0xb8451f, 0x2d7d46, 0xa4262c, 0x006f6f, 0x4f52b2, 0x8a6100];

// Dokunma alanları
const ADDRESS: u32 = 1;
const ERASE: u32 = 2;
const FORWARD: u32 = 4;
const RELOAD: u32 = 5;
const MENU: u32 = 6;
const SETTINGS: u32 = 7;
const PIN: u32 = 8;
const FIND: u32 = 9;
const DESKTOP: u32 = 10;
const ELSEWHERE: u32 = 11;
const YES: u32 = 13;
const NO: u32 = 14;
const NEXT: u32 = 15;
const FIND_END: u32 = 16;
const TABS: u32 = 17;
const NEW: u32 = 18;
const SHARE: u32 = 19;
const JS: u32 = 20;
const COOKIES: u32 = 21;
const TRACKERS: u32 = 22;
const COPY: u32 = 24;
const NIGHT: u32 = 25;
const LESS: u32 = 26;
const MORE: u32 = 27;
const ADD: u32 = 28;
const HELD_TAB: u32 = 29;
const HELD_COPY: u32 = 30;
const HELD_SHARE: u32 = 31;
const HELD_SAVE: u32 = 32;
const NOTHING: u32 = 33;
const SHIELD: u32 = 34;
const SITE: u32 = 100;
const UNPIN: u32 = 200;
const ENGINE: u32 = 300;
const OPEN: u32 = 400;
const CLOSE: u32 = 500;
// Yazı girişleri
const ASK_URL: u32 = 1;
const ASK_FIND: u32 = 2;
const ASK_PIN: u32 = 3;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Start,
    Page,
    Tabs,
    Settings,
}
/// Sayfanın önüne çıkan soru
#[derive(Clone, PartialEq)]
enum Sheet {
    Menu,
    Shield,
    Outside(String),
    File(String),
    Held(bool, String),
}
#[derive(Default)]
struct Tab {
    id: u32,
    url: String,
    title: String,
    progress: u32,
    busy: bool,
    nav: u32,
    blocked: u32,
    failed: Option<String>,
}
struct Kasif {
    view: View,
    /// Ayarlardan dönülecek yer
    from: View,
    sheet: Option<Sheet>,
    tabs: Vec<Tab>,
    cur: usize,
    ids: u32,
    find: Option<(String, u32)>,
    pins: Vec<(String, String)>,
    total: u32,
    engine: usize,
    js: bool,
    cookies: bool,
    trackers: bool,
    night: bool,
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
/// Sitenin adı: "tr.wikipedia.org" -> "wikipedia"
fn short(url: &str) -> String {
    let v: Vec<&str> = host(url).split(':').next().unwrap_or("").split('.').collect();
    let n = v.len();
    let i = if n >= 3 && v[n - 2].len() <= 3 && v[n - 1].len() == 2 { n - 3 } else { n.saturating_sub(2) };
    v.get(i).unwrap_or(&"").to_string()
}
fn paint(url: &str) -> Color {
    rgb(PAINT[(short(url).bytes().fold(6u32, |a, b| a.wrapping_mul(371).wrapping_add(b as u32)) as usize >> 7) % PAINT.len()])
}
fn first(s: &str) -> String {
    s.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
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
/// Web motorunun hata kodunun anlaşılır hali
fn reason(e: &str) -> String {
    let s = [
        ("NOT_ENCRYPTED", "Bu site şifreli bağlantı sunmuyor. Kaşif yalnız şifreli sayfaları açar.", "This site has no encrypted connection. Kaşif only opens encrypted pages."),
        ("CERT", "Sitenin güvenlik sertifikası geçersiz. Araya giren biri olabilir, bu yüzden açılmadı.", "The site's security certificate is not valid. Someone could be in between, so it was not opened."),
        ("NAME_NOT_RESOLVED", "Böyle bir site bulunamadı. Adresi ve bağlantını kontrol et.", "No such site. Check the address and your connection."),
        ("INTERNET_DISCONNECTED", "İnternet bağlantısı yok.", "No internet connection."),
        ("TIMED_OUT", "Site yanıt vermedi.", "The site did not answer."),
        ("OUT_OF_MEMORY", "Telefonun belleği doldu ve sayfa kapandı.", "The phone ran out of memory and the page closed."),
    ];
    s.iter().find(|x| e.contains(x.0)).map_or_else(|| e.to_string(), |x| lang(x.1, x.2).to_string())
}

/// Dörde bölünmüş dünya; sağ alt çeyreği imleçtir (WinKaroid logosunun akrabası).
fn globe(ui: &mut Ui, x: f32, y: f32, r: f32, c: Color, back: Color) {
    let g = r * 0.085;
    for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0)] {
        let mut v = vec![[x + dx * g, y + dy * g]];
        let a0 = (g / r).asin();
        for i in 0..=18 {
            let a = a0 + (std::f32::consts::FRAC_PI_2 - 2.0 * a0) * i as f32 / 18.0;
            v.push([x + dx * r * a.cos(), y + dy * r * a.sin()]);
        }
        ui.poly(&v, c);
        // Boylam çizgisi
        let p = |i: u32| {
            let a = i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            (x + dx * r * 0.54 * a.cos(), y + dy * r * 1.01 * a.sin())
        };
        for i in 0..12 {
            ui.line(p(i), p(i + 1), r * 0.09, back);
        }
    }
    let p = |a: f32, b: f32| [x + a * r, y + b * r];
    ui.poly(&[p(0.13, 0.13), p(1.06, 0.46), p(0.62, 0.62)], c);
    ui.poly(&[p(0.13, 0.13), p(0.62, 0.62), p(0.46, 1.06)], c);
}
fn eraser(ui: &mut Ui, x: f32, y: f32, k: f32, c: Color) {
    ui.line((x - 5.0 * k, y + 4.0 * k), (x + 5.0 * k, y - 5.0 * k), 9.0 * k, c);
    ui.line((x - 9.0 * k, y + 10.5 * k), (x + 10.0 * k, y + 10.5 * k), 2.0 * k, c);
}

impl Kasif {
    fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.cur)
    }
    fn options(&self) {
        let mut o = self.zoom.to_string();
        for (on, c) in [(self.js, 'j'), (self.cookies, 'c'), (self.trackers, 't'), (self.desktop, 'd'), (self.night, 'n')] {
            if on {
                o.push(c);
            }
        }
        web::options(&o);
    }
    fn save(&self) {
        store("ayar", &[self.engine as u32, self.js as u32, self.cookies as u32, self.trackers as u32, self.zoom, self.total, self.night as u32].map(|v| v.to_string()).join(" "));
        store("sik", &self.pins.iter().map(|p| format!("{}\t{}", p.0, p.1)).collect::<Vec<_>>().join("\n"));
    }
    /// Başlangıçtaysa yeni sekmede, sayfadaysa aynı sekmede açar.
    fn go(&mut self, url: String) {
        if self.view != View::Page || self.tabs.is_empty() {
            if self.tabs.len() >= MAX_TABS {
                return toast(lang("En çok 8 sekme açılabilir, birini kapat", "Up to 8 tabs; close one first"));
            }
            self.ids += 1;
            self.tabs.push(Tab { id: self.ids, ..Tab::default() });
            self.cur = self.tabs.len() - 1;
            web::tab(self.ids);
        }
        self.options();
        web::load(&url);
        let t = &mut self.tabs[self.cur];
        *t = Tab { id: t.id, url, progress: 5, busy: true, ..Tab::default() };
        (self.view, self.sheet, self.find) = (View::Page, None, None);
    }
    fn show(&mut self, i: usize) {
        if let Some(t) = self.tabs.get(i) {
            web::tab(t.id);
            (self.cur, self.view, self.sheet, self.find) = (i, View::Page, None, None);
        }
    }
    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 {
            return self.erase();
        }
        if i < self.tabs.len() {
            let t = self.tabs.remove(i);
            self.total = self.total.saturating_add(t.blocked);
            self.save();
            web::close_tab(t.id);
            if self.cur >= i {
                self.cur = self.cur.saturating_sub(1);
            }
            web::tab(self.tabs[self.cur].id);
        }
    }
    fn erase(&mut self) {
        web::hide();
        web::erase();
        self.total = self.tabs.iter().fold(self.total, |a, t| a.saturating_add(t.blocked));
        self.save();
        self.tabs.clear();
        (self.view, self.cur, self.sheet, self.find, self.desktop, self.wiped) = (View::Start, 0, None, None, false, now());
        haptic();
    }
    fn pinned(&self, url: &str) -> Option<usize> {
        self.pins.iter().position(|p| host(&p.1) == host(url))
    }
    fn pin(&mut self, url: &str) {
        if self.pins.len() >= MAX_PINS {
            return toast(lang("En çok 11 site eklenebilir", "You can pin up to 11 sites"));
        }
        let name = short(url);
        let u = format!("https://{}/", url.split_once("://").map_or(url, |x| x.1).split(['/', '?', '#']).next().unwrap_or(""));
        self.pins.push((first(&name) + name.get(first(&name).len()..).unwrap_or(""), u));
        self.save();
    }

    // ---- çizim ---------------------------------------------------------------------

    /// Yuvarlak çerçeveli düğme, Lumia'daki uygulama çubuğu gibi
    fn round(&self, ui: &mut Ui, x: f32, y: f32, icon: &str, id: u32, on: bool) {
        let down = ui.hit(Rect::new(x - 26.0, y - 27.0, 52.0, 54.0), id);
        let c = if on { ui.fg } else { fade(ui.fg, 0.3) };
        if down {
            ui.disc(x, y, 20.0, c);
        } else {
            ui.ring(x, y, 20.0, 1.8, c);
        }
        ui.icon(icon, x, y, 22.0, if down { ui.bg } else { c });
    }
    fn count(&self, ui: &mut Ui, x: f32, y: f32) {
        let down = ui.hit(Rect::new(x - 24.0, y - 27.0, 48.0, 54.0), TABS);
        let r = Rect::new(x - 12.0, y - 12.0, 24.0, 24.0);
        if down {
            ui.fill(r, ui.fg);
        }
        ui.frame(r, 1.8, ui.fg);
        ui.center(&self.tabs.len().to_string(), x, y + 5.5, 15.0, true, if down { ui.bg } else { ui.fg }, 22.0);
    }
    fn start(&mut self, ui: &mut Ui) {
        // Üstten alta koyulaşan zemin
        let (top, n) = (mix(BLUE, ui.bg, if ui.dark { 0.35 } else { 0.0 }), 56);
        let h = ui.h * 0.56;
        for i in 0..n {
            let f = i as f32 / n as f32;
            ui.fill(Rect::new(0.0, h * f, ui.w, h / n as f32 + 0.6), mix(top, ui.bg, f * f * (3.0 - 2.0 * f)));
        }
        let m = 22.0;
        let logo = ui.top + 92.0;
        globe(ui, ui.w / 2.0, logo, 46.0, WHITE, mix(top, ui.bg, 0.10));
        ui.center(lang("kaşif", "kaşif"), ui.w / 2.0, logo + 92.0, 42.0, false, WHITE, ui.w);
        // Arama kutusu
        let r = Rect::new(m, logo + 120.0, ui.w - 2.0 * m, 56.0);
        let down = ui.hit(r, ADDRESS);
        ui.fill(r, if down { rgb(0xd8e6ff) } else { WHITE });
        ui.icon("search", r.x + 28.0, r.cy(), 24.0, BLUE);
        ui.text(lang("Ara ya da adres yaz", "Search or type an address"), r.x + 54.0, r.cy() + 6.5, 18.5, false, rgb(0x505050), r.w - 66.0);
        // Site karoları
        let mut y = r.y + r.h + 26.0;
        let g = 8.0;
        let z = (ui.w - 2.0 * m - 3.0 * g) / 4.0;
        for i in 0..=self.pins.len().min(MAX_PINS) {
            let q = Rect::new(m + (i % 4) as f32 * (z + g), y + (i / 4) as f32 * (z + g), z, z);
            let Some((name, url)) = self.pins.get(i) else {
                let down = ui.hit(q, ADD);
                ui.fill(q, fade(ui.fg, if down { 0.25 } else { 0.10 }));
                ui.icon("add", q.cx(), q.cy(), 30.0, ui.fg);
                break;
            };
            let down = ui.hit(q, SITE + i as u32);
            let c = paint(url);
            ui.fill(q, if down { mix(c, WHITE, 0.3) } else { c });
            ui.center(&first(name), q.cx(), q.y + z * 0.56, z * 0.46, false, WHITE, z);
            ui.text(name, q.x + 7.0, q.y + z - 8.0, 12.0, false, WHITE, z - 12.0);
        }
        y += (self.pins.len() / 4 + 1) as f32 * (z + g) + 16.0;
        // Engellenenler
        let q = Rect::new(m, y, ui.w - 2.0 * m, 62.0);
        let low = ui.h - ui.bottom - BAR;
        if q.y + q.h < low - 6.0 {
            ui.fill(q, fade(ui.fg, 0.08));
            ui.icon("shield", q.x + 32.0, q.cy(), 30.0, if ui.dark { rgb(0x6fb1ff) } else { BLUE });
            ui.text(&self.total.to_string(), q.x + 62.0, q.y + 28.0, 23.0, false, ui.fg, 200.0);
            ui.text(lang("izleyici ve reklam engellendi", "trackers and ads blocked"), q.x + 62.0, q.y + 48.0, 14.0, false, ui.dim, q.w - 70.0);
        }
        // Alt çubuk
        ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), self.chrome(ui));
        let cy = low + BAR / 2.0;
        if !self.tabs.is_empty() {
            self.wipe(ui, 34.0, cy);
            self.count(ui, ui.w / 2.0, cy);
        }
        self.round(ui, ui.w - 34.0, cy, "settings", SETTINGS, true);
        self.sweep(ui);
    }
    fn chrome(&self, ui: &Ui) -> Color {
        if ui.dark { rgb(0x1b1b1f) } else { rgb(0xececf0) }
    }
    fn wipe(&self, ui: &mut Ui, x: f32, y: f32) {
        let down = ui.hit(Rect::new(x - 28.0, y - 28.0, 56.0, 56.0), ERASE);
        ui.disc(x, y, 20.0, if down { ui.fg } else { RED });
        eraser(ui, x, y - 1.5, 0.85, if down { ui.bg } else { WHITE });
    }
    /// Silme: kırmızı daire düğmeden açılıp söner
    fn sweep(&self, ui: &mut Ui) {
        let t = (now() - self.wiped) as f32;
        if t < 0.7 {
            wake(0.0);
            let g = (t / 0.32).min(1.0);
            let r = ui.w.hypot(ui.h) * (1.0 - (1.0 - g).powi(2));
            let a = 1.0 - ((t - 0.34) / 0.36).clamp(0.0, 1.0);
            ui.disc(34.0, ui.h - ui.bottom - BAR / 2.0, r, fade(RED, a));
            let done = lang("iz kalmadı", "no trace left");
            ui.center(done, ui.w / 2.0, ui.h * 0.48, 40.0, false, fade(WHITE, a * g), ui.w);
        }
    }
    fn page(&mut self, ui: &mut Ui) {
        let Some(t) = self.tab() else { return };
        let bar = self.chrome(ui);
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.top), bar);
        let low = ui.h - ui.bottom - BAR;
        ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), bar);
        let cy = low + BAR / 2.0;
        if let Some((q, n)) = &self.find {
            ui.icon("search", 28.0, cy, 23.0, ui.dim);
            ui.text(q, 52.0, cy + 6.5, 18.0, false, ui.fg, ui.w * 0.36);
            ui.text(&format!("{n} {}", lang("sonuç", "found")), ui.w * 0.54, cy + 5.5, 14.0, false, ui.dim, 70.0);
            self.round(ui, ui.w - 86.0, cy, "arrow_forward", NEXT, true);
            self.round(ui, ui.w - 34.0, cy, "close", FIND_END, true);
        } else {
            self.wipe(ui, 34.0, cy);
            let r = Rect::new(66.0, low + 8.0, ui.w - 66.0 - 104.0, BAR - 16.0);
            ui.hit(r, ADDRESS);
            ui.fill(r, if ui.dark { rgb(0x2e2e34) } else { WHITE });
            ui.icon("shield", r.x + 19.0, cy, 21.0, if self.trackers { rgb(0x4f9cf5) } else { ui.dim });
            ui.text(&t.blocked.min(999).to_string(), r.x + 32.0, cy + 4.5, 12.5, true, ui.dim, 26.0);
            ui.hit(Rect::new(r.x, r.y, 52.0, r.h), SHIELD);
            ui.text(host(&t.url), r.x + 58.0, cy + 6.0, 17.5, false, ui.fg, r.w - 98.0);
            ui.icon(if t.busy { "close" } else { "refresh" }, r.x + r.w - 20.0, cy, 21.0, ui.fg);
            ui.hit(Rect::new(r.x + r.w - 42.0, low, 42.0, BAR), RELOAD);
            self.count(ui, ui.w - 78.0, cy);
            let on = ui.hit(Rect::new(ui.w - 54.0, low, 54.0, BAR), MENU);
            ui.icon("more_horiz", ui.w - 28.0, cy, 27.0, if on { ui.accent } else { ui.fg });
        }
        // Yüklenirken Windows Phone'un akan noktaları
        let mut body = Rect::new(0.0, ui.top, ui.w, low - ui.top);
        if t.busy {
            wake(0.0);
            ui.fill(Rect::new(0.0, low, ui.w * t.progress as f32 / 100.0, 2.0), fade(ui.accent, 0.5));
            for i in 0..5 {
                let f = ((now() * 0.45 - i as f64 * 0.045).rem_euclid(1.0)) as f32 * 2.0 - 1.0;
                ui.disc(ui.w * (0.5 + f * f * f * 0.42 + f * 0.1), low + 4.0, 2.2, fade(ui.accent, (1.0 - f.abs()).min(0.2) * 5.0));
            }
        }
        if let Some(e) = &t.failed {
            web::hide();
            let m = 24.0;
            globe(ui, m + 34.0, body.y + 74.0, 34.0, fade(ui.fg, 0.35), ui.bg);
            ui.text(lang("açılamadı", "can't open"), m, body.y + 166.0, 44.0, false, ui.fg, ui.w - m);
            ui.text(host(&t.url), m, body.y + 194.0, 17.0, true, ui.fg, ui.w - 2.0 * m);
            ui.para(&reason(e), m, body.y + 222.0, 16.0, ui.dim, ui.w - 2.0 * m, 5);
            ui.button(Rect::new(m, body.y + 310.0, ui.w - 2.0 * m, 46.0), lang("yeniden dene", "try again"), RELOAD);
            if self.sheet.is_none() {
                return;
            }
        }
        // Menü alttan açılır; sayfa üstte görünmeye devam eder.
        if let Some(s) = self.sheet.clone() {
            let h = match s {
                Sheet::Menu => 404.0,
                Sheet::Shield => 236.0,
                _ => 268.0,
            };
            let q = Rect::new(0.0, low - h, ui.w, h);
            body.h -= h;
            ui.fill(q, bar);
            ui.fill(Rect::new(0.0, q.y, ui.w, 3.0), ui.accent);
            ui.hit(q, NOTHING);
            self.sheet(ui, q, &s);
        }
        if self.tab().is_some_and(|t| t.failed.is_none()) {
            web::place(body);
        }
    }
    fn row(&self, ui: &mut Ui, y: f32, icon: &str, s: &str, note: &str, id: u32) {
        let q = Rect::new(0.0, y, ui.w, 46.0);
        if ui.hit(q, id) {
            ui.fill(q, fade(ui.fg, 0.12));
        }
        ui.icon(icon, 36.0, q.cy(), 23.0, ui.accent);
        ui.text(s, 66.0, q.cy() + 7.0, 20.0, false, ui.fg, ui.w - 150.0);
        let w = ui.measure(note, 15.0, false);
        ui.text(note, ui.w - 24.0 - w, q.cy() + 5.5, 15.0, false, ui.dim, 90.0);
    }
    fn sheet(&mut self, ui: &mut Ui, r: Rect, s: &Sheet) {
        let Some(t) = self.tab() else { return };
        let m = 24.0;
        let yes = |on: bool| if on { lang("açık", "on") } else { lang("kapalı", "off") };
        match s {
            Sheet::Menu => {
                let pin = self.pinned(&t.url).is_some();
                for (i, (icon, name, id, on)) in [
                    ("arrow_forward", lang("ileri", "forward"), FORWARD, t.nav & 2 > 0), ("share", lang("paylaş", "share"), SHARE, true),
                    (if pin { "check" } else { "keep" }, if pin { lang("ekli", "pinned") } else { lang("başa ekle", "pin") }, PIN, true), ("add", lang("yeni sekme", "new tab"), NEW, true),
                ].into_iter().enumerate() {
                    let x = ui.w / 4.0 * (i as f32 + 0.5);
                    self.round(ui, x, r.y + 38.0, icon, id, on);
                    ui.center(name, x, r.y + 76.0, 13.0, false, ui.dim, ui.w / 4.0 - 4.0);
                }
                let mut y = r.y + 90.0;
                self.row(ui, y, "search", lang("sayfada bul", "find in page"), "", FIND);
                y += 44.0;
                self.row(ui, y, "dark_mode", lang("gece görünümü", "night view"), yes(self.night), NIGHT);
                y += 44.0;
                self.row(ui, y, "computer", lang("masaüstü görünümü", "desktop site"), yes(self.desktop), DESKTOP);
                y += 44.0;
                // Yazı boyu: eksi ve artı
                ui.icon("text_fields", 36.0, y + 23.0, 23.0, ui.accent);
                ui.text(lang("yazı boyu", "text size"), 66.0, y + 30.0, 20.0, false, ui.fg, 200.0);
                for (x, c, id) in [(ui.w - 130.0, "remove", LESS), (ui.w - 44.0, "add", MORE)] {
                    let down = ui.hit(Rect::new(x - 24.0, y, 48.0, 46.0), id);
                    ui.icon(c, x, y + 23.0, 24.0, if down { ui.accent } else { ui.fg });
                }
                ui.center(&{
                    let n = [80, 100, 120, 140, 170][self.zoom as usize - 1];
                    if lang("", "e").is_empty() { format!("%{n}") } else { format!("{n}%") }
                }, ui.w - 87.0, y + 29.0, 15.0, false, ui.dim, 50.0);
                y += 44.0;
                self.row(ui, y, "content_copy", lang("bağlantıyı kopyala", "copy link"), "", COPY);
                y += 44.0;
                self.row(ui, y, "open_in_new", lang("başka tarayıcıda aç", "open in another browser"), "", ELSEWHERE);
                y += 44.0;
                self.row(ui, y, "settings", lang("ayarlar", "settings"), "", SETTINGS);
            }
            Sheet::Shield => {
                ui.icon("shield", m + 18.0, r.y + 44.0, 40.0, if self.trackers { rgb(0x4f9cf5) } else { ui.dim });
                ui.text(&format!("{} {}", t.blocked, lang("engellendi", "blocked")), m + 52.0, r.y + 42.0, 25.0, false, ui.fg, ui.w - 90.0);
                ui.text(host(&t.url), m + 52.0, r.y + 64.0, 15.0, false, ui.dim, ui.w - 90.0);
                ui.para(lang("Bu sayfada durdurulan reklam, ölçüm ve izleme istekleri. Site bozuk görünüyorsa korumayı kapatıp yenileyebilirsin.", "Ad, analytics and tracking requests stopped on this page. If the site looks broken, turn protection off and reload."), m, r.y + 98.0, 15.0, ui.dim, ui.w - 2.0 * m, 4);
                self.row(ui, r.y + 172.0, "security", lang("koruma", "protection"), yes(self.trackers), TRACKERS);
            }
            Sheet::Outside(u) | Sheet::File(u) => {
                let file = matches!(s, Sheet::File(_));
                ui.text(if file { lang("dosya insin mi?", "download the file?") } else { lang("dışarı çıkılsın mı?", "leave the browser?") }, m, r.y + 46.0, 28.0, false, ui.fg, ui.w - 2.0 * m);
                let q = if file { lang("İnen dosya, izlerini silsen de telefonda kalır. Kaynağına güveniyorsan indir.", "The file stays on the phone even after you erase. Download only if you trust it.") } else { lang("Sayfa bu adresi başka bir uygulamada açmak istiyor. Kaşif oradaki izini silemez.", "The page wants another app to open this. Kaşif cannot erase your trace there.") };
                ui.para(q, m, r.y + 76.0, 15.5, ui.dim, ui.w - 2.0 * m, 3);
                ui.para(u, m, r.y + 142.0, 14.0, ui.fg, ui.w - 2.0 * m, 3);
                let w = (ui.w - 2.0 * m - 10.0) / 2.0;
                ui.button(Rect::new(m, r.y + 206.0, w, 46.0), if file { lang("indir", "download") } else { lang("aç", "open") }, YES);
                ui.button(Rect::new(m + w + 10.0, r.y + 206.0, w, 46.0), lang("vazgeç", "cancel"), NO);
            }
            Sheet::Held(image, u) => {
                ui.para(u, m, r.y + 32.0, 14.5, ui.dim, ui.w - 2.0 * m, 2);
                let mut y = r.y + 68.0;
                self.row(ui, y, "add", if *image { lang("resmi yeni sekmede aç", "open image in new tab") } else { lang("yeni sekmede aç", "open in new tab") }, "", HELD_TAB);
                y += 48.0;
                self.row(ui, y, "content_copy", lang("bağlantıyı kopyala", "copy link"), "", HELD_COPY);
                y += 48.0;
                self.row(ui, y, "share", lang("paylaş", "share"), "", HELD_SHARE);
                y += 48.0;
                self.row(ui, y, "download", lang("indir", "download"), "", HELD_SAVE);
            }
        }
    }
    fn head(&self, ui: &mut Ui, name: &str, y: f32) {
        globe(ui, 31.0, y + 22.0, 11.0, ui.accent, ui.bg);
        ui.text("KAŞİF", 50.0, y + 27.0, 14.0, true, ui.fg, 200.0);
        ui.text(name, 18.0, y + 78.0, 48.0, false, ui.fg, ui.w - 20.0);
    }
    fn tab_list(&mut self, ui: &mut Ui) {
        self.head(ui, lang("sekmeler", "tabs"), ui.top);
        let (m, g) = (20.0, 10.0);
        let w = (ui.w - 2.0 * m - g) / 2.0;
        let y0 = ui.top + 100.0;
        let low = ui.h - ui.bottom - BAR;
        let h = ((low - y0 - 4.0 * g) / 4.0).min(w * 0.82);
        for (i, t) in self.tabs.iter().enumerate() {
            let r = Rect::new(m + (i % 2) as f32 * (w + g), y0 + (i / 2) as f32 * (h + g), w, h);
            let down = ui.hit(r, OPEN + i as u32);
            let c = paint(&t.url);
            ui.fill(r, if down { mix(c, WHITE, 0.25) } else { c });
            ui.text(&first(&short(&t.url)), r.x + 12.0, r.y + h * 0.5, h * 0.42, false, WHITE, w - 60.0);
            ui.text(if t.title.is_empty() { host(&t.url) } else { &t.title }, r.x + 12.0, r.y + h - 28.0, 15.5, true, WHITE, w - 22.0);
            ui.text(host(&t.url), r.x + 12.0, r.y + h - 10.0, 13.0, false, fade(WHITE, 0.8), w - 22.0);
            if i == self.cur {
                ui.frame(r, 3.0, ui.fg);
            }
            ui.icon("close", r.x + w - 22.0, r.y + 22.0, 21.0, WHITE);
            ui.hit(Rect::new(r.x + w - 48.0, r.y, 48.0, 46.0), CLOSE + i as u32);
        }
        ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), self.chrome(ui));
        let cy = low + BAR / 2.0;
        self.wipe(ui, 34.0, cy);
        ui.text(lang("hepsini sil", "erase all"), 64.0, cy + 6.0, 17.0, false, ui.fg, 120.0);
        ui.hit(Rect::new(60.0, low, 120.0, BAR), ERASE);
        self.round(ui, ui.w - 34.0, cy, "add", NEW, true);
    }
    fn settings(&mut self, ui: &mut Ui) {
        let m = 20.0;
        let full = Rect::new(0.0, ui.top, ui.w, ui.h - ui.top - ui.bottom);
        ui.clip(full);
        let mut y = ui.top - self.scroll;
        self.head(ui, lang("ayarlar", "settings"), y);
        y += 104.0;
        for (s, note, on, id) in [
            (lang("İzleyicileri engelle", "Block trackers"), lang("Reklam, ölçüm ve sosyal medya izleyicileri yüklenmez", "Ad, analytics and social trackers do not load"), self.trackers, TRACKERS),
            (lang("Çerezlere izin ver", "Allow cookies"), lang("Yalnız girdiğin sitenin; silince gider", "Only for the site you visit; erased with the rest"), self.cookies, COOKIES),
            (lang("Gece görünümü", "Night view"), lang("Açık renkli sayfaları koyulaştırır", "Darkens bright pages"), self.night, NIGHT),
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
        ui.text(lang("Arama motoru", "Search engine"), m, y + 28.0, 16.0, true, ui.accent, ui.w - 2.0 * m);
        y += 42.0;
        for (i, e) in ENGINES.iter().enumerate() {
            let r = Rect::new(m + (i % 3) as f32 * (w + g), y + (i / 3) as f32 * 46.0, w, 40.0);
            ui.hit(r, ENGINE + i as u32);
            if i == self.engine {
                ui.fill(r, ui.accent);
            } else {
                ui.frame(r, 1.4, fade(ui.fg, 0.3));
            }
            ui.center(e.0, r.cx(), r.cy() + 5.5, 15.0, false, if i == self.engine { WHITE } else { ui.fg }, w - 6.0);
        }
        y += 100.0;
        ui.text(lang("Başlangıçtaki siteler", "Sites on the start page"), m, y + 28.0, 16.0, true, ui.accent, ui.w);
        y += 40.0;
        for (i, p) in self.pins.iter().enumerate() {
            ui.fill(Rect::new(m, y + 8.0, 26.0, 26.0), paint(&p.1));
            ui.center(&first(&p.0), m + 13.0, y + 27.0, 16.0, false, WHITE, 24.0);
            ui.text(&p.0, m + 38.0, y + 27.0, 18.0, false, ui.fg, ui.w - 130.0);
            ui.icon("close", ui.w - 34.0, y + 21.0, 21.0, ui.dim);
            ui.hit(Rect::new(ui.w - 62.0, y, 62.0, 42.0), UNPIN + i as u32);
            y += 42.0;
        }
        y += 14.0;
        let n = ui.para(lang("Geçmiş, çerez ve önbellek saklanmaz: kırmızı düğmeye basınca ya da Kaşif kapanınca hepsi silinir. İndirdiğin dosyalar kalır. Siteler ve internet sağlayıcın ziyaretini yine görebilir.\n", "No history, cookies or cache are kept: everything goes when you press the red button or close Kaşif. Files you download stay. The sites and your provider can still see your visit."), m, y + 14.0, 14.0, ui.dim, ui.w - 2.0 * m, 9) as f32;
        y += n * 18.5 + 14.0;
        let n = ui.para(lang("Yalnız şifreli (https) sayfalar açılır. Siteler konumuna, kamerana ve mikrofonuna erişemez; bir dosyanı ancak sen seçersen görür. Google Güvenli Tarama tehlikeli adreslere karşı açıktır; bunun için adresin kısaltılmış izi Google'a sorulabilir.", "Only encrypted (https) pages open. Sites cannot reach your location, camera or microphone, and see a file only if you pick it. Google Safe Browsing guards against dangerous addresses; it may ask Google about a shortened hash of the address."), m, y + 14.0, 14.0, ui.dim, ui.w - 2.0 * m, 9) as f32;
        y += n * 18.5 + 30.0;
        self.reach = (y + self.scroll - ui.top - full.h).max(0.0);
        ui.unclip();
    }
}

impl App for Kasif {
    fn new() -> Kasif {
        let v: Vec<u32> = load("ayar").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: u32| v.get(i).copied().unwrap_or(or);
        let pins = match load("sik") {
            Some(s) => s.lines().filter_map(|x| x.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).take(MAX_PINS).collect(),
            None => [("Vikipedi", "Wikipedia", "https://www.wikipedia.org/"), ("YouTube", "YouTube", "https://m.youtube.com/"), ("GitHub", "GitHub", "https://github.com/")]
                .map(|x| (lang(x.0, x.1).to_string(), x.2.to_string())).to_vec(),
        };
        // Önceki oturum yarıda kaldıysa izleri şimdi silinir.
        web::erase();
        Kasif {
            view: View::Start, from: View::Start, sheet: None, tabs: vec![], cur: 0, ids: 0, find: None, pins, total: at(5, 0),
            engine: (at(0, 0) as usize).min(ENGINES.len() - 1), js: at(1, 1) > 0, cookies: at(2, 1) > 0, trackers: at(3, 1) > 0, night: at(6, 0) > 0,
            desktop: false, zoom: at(4, 2).clamp(1, 5), wiped: -9.0, scroll: 0.0, reach: 0.0,
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        if self.view != View::Page {
            web::hide();
        }
        match self.view {
            View::Page => self.page(ui),
            View::Start => self.start(ui),
            View::Tabs => self.tab_list(ui),
            View::Settings => self.settings(ui),
        }
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if k == Touch::Move && self.view == View::Settings {
            self.scroll = (self.scroll - dy).clamp(0.0, self.reach);
        }
    }
    fn tap(&mut self, id: u32) {
        let url = self.tab().map(|t| t.url.clone()).unwrap_or_default();
        let keep = matches!(id, NOTHING | LESS | MORE | NIGHT | DESKTOP | TRACKERS | MENU | SHIELD);
        let sheet = if keep { self.sheet.clone() } else { self.sheet.take() };
        match id {
            ADDRESS => ask(ASK_URL, true, if self.view == View::Page { &url } else { "" }, lang("Ara ya da adres yaz", "Search or type an address")),
            ADD => ask(ASK_PIN, true, "", lang("Başa eklenecek site", "Site to add")),
            ERASE => self.erase(),
            FORWARD => web::forward(),
            RELOAD => match self.tabs.get_mut(self.cur) {
                Some(t) if t.failed.is_some() => self.go(url),
                Some(t) if t.busy => {
                    t.busy = false;
                    web::stop()
                }
                _ => web::reload(),
            },
            MENU => self.sheet = if self.sheet == Some(Sheet::Menu) { None } else { Some(Sheet::Menu) },
            SHIELD => self.sheet = if self.sheet == Some(Sheet::Shield) { None } else { Some(Sheet::Shield) },
            TABS => self.view = View::Tabs,
            NEW => self.view = View::Start,
            SHARE => web::share(&url),
            COPY => web::copy(&url),
            SETTINGS => (self.from, self.view, self.scroll) = (self.view, View::Settings, 0.0),
            PIN => {
                match self.pinned(&url) {
                    Some(i) => {
                        self.pins.remove(i);
                        self.save();
                    }
                    None => self.pin(&url),
                }
                self.sheet = Some(Sheet::Menu);
            }
            FIND => ask(ASK_FIND, false, "", lang("Sayfada ara", "Find in page")),
            NEXT => web::find("\n"),
            FIND_END => {
                self.find = None;
                web::find("");
            }
            LESS | MORE => {
                self.zoom = (self.zoom + 2 * (id == MORE) as u32 - 1).clamp(1, 5);
                self.options();
                self.save();
            }
            ELSEWHERE => open(&url),
            YES => match sheet {
                Some(Sheet::File(u)) => web::download(&u),
                Some(Sheet::Outside(u)) => open(&u),
                _ => {}
            },
            HELD_TAB | HELD_COPY | HELD_SHARE | HELD_SAVE => {
                if let Some(Sheet::Held(_, u)) = sheet {
                    match id {
                        HELD_TAB => {
                            self.view = View::Start;
                            self.go(u);
                        }
                        HELD_COPY => web::copy(&u),
                        HELD_SHARE => web::share(&u),
                        _ => web::download(&u),
                    }
                }
            }
            JS | COOKIES | TRACKERS | NIGHT | DESKTOP => {
                let f = match id {
                    JS => &mut self.js,
                    COOKIES => &mut self.cookies,
                    NIGHT => &mut self.night,
                    DESKTOP => &mut self.desktop,
                    _ => &mut self.trackers,
                };
                *f = !*f;
                self.options();
                self.save();
                if self.view == View::Page && id != NIGHT {
                    web::reload();
                }
            }
            CLOSE.. => self.close_tab((id - CLOSE) as usize),
            OPEN.. => self.show((id - OPEN) as usize),
            ENGINE.. => {
                self.engine = ((id - ENGINE) as usize).min(ENGINES.len() - 1);
                self.save();
            }
            UNPIN.. => {
                if self.pins.len() > (id - UNPIN) as usize {
                    self.pins.remove((id - UNPIN) as usize);
                    self.save();
                }
            }
            SITE.. => {
                if let Some(p) = self.pins.get((id - SITE) as usize) {
                    self.go(p.1.clone());
                }
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        match self.view {
            View::Settings => self.view = self.from,
            View::Tabs | View::Start if !self.tabs.is_empty() => self.show(self.cur),
            View::Page if self.sheet.take().is_some() => {}
            View::Page if self.find.take().is_some() => web::find(""),
            View::Page if self.tab().is_some_and(|t| t.nav & 1 > 0) => {
                self.tabs[self.cur].failed = None;
                web::back();
            }
            View::Page => {
                // İlk sayfadan geri dönmek sekmeyi kapatır; son sekmeyse oturumu siler.
                if self.tabs.len() > 1 {
                    self.close_tab(self.cur);
                    self.view = View::Tabs;
                } else {
                    self.erase();
                }
            }
            _ => return false,
        }
        true
    }
    fn text(&mut self, id: u32, s: String) {
        let Some(u) = target(&s, ENGINES[self.engine].1) else { return };
        match id {
            ASK_FIND => {
                web::find(s.trim());
                self.find = Some((s.trim().to_string(), 0));
            }
            ASK_PIN if u.starts_with(ENGINES[self.engine].1) => toast(lang("Bu bir site adresi değil", "That is not a site address")),
            ASK_PIN => self.pin(&u),
            _ => self.go(u),
        }
    }
    fn web(&mut self, e: Web) {
        let Some(t) = self.tabs.get_mut(self.cur) else { return };
        match e {
            Web::Start(u) => {
                (t.url, t.busy, t.progress, t.failed) = (u, true, 5, None);
                t.title.clear();
                self.find = None;
            }
            Web::Done(u) => (t.url, t.busy) = (if u.is_empty() { std::mem::take(&mut t.url) } else { u }, false),
            Web::Progress(n) => t.progress = n,
            Web::Title(s) => t.title = s,
            Web::Blocked(n) => t.blocked = n,
            Web::Nav(n) => t.nav = n,
            Web::Outside(u) => self.sheet = Some(Sheet::Outside(u)),
            Web::Download(u) => (t.busy, self.sheet) = (false, Some(Sheet::File(u))),
            Web::Failed(s) => (t.failed, t.busy) = (Some(s), false),
            Web::Held(image, u) if u.starts_with("https://") => {
                haptic();
                self.sheet = Some(Sheet::Held(image, u));
            }
            Web::Held(..) => {}
            Web::Found(n) => {
                if let Some(f) = &mut self.find {
                    f.1 = n;
                }
            }
        }
    }
}

karo_kit::app!(Kasif);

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
    #[test]
    fn names() {
        for (u, want) in [("https://tr.wikipedia.org/x", "wikipedia"), ("https://www.trt.net.tr", "trt"), ("https://github.com", "github"), ("https://m.youtube.com/", "youtube"), ("https://t.co", "t")] {
            assert_eq!(short(u), want);
        }
    }
}
