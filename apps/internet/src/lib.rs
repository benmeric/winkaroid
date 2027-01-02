//! İnternet: Windows Phone'daki tarayıcının havasında, iz bırakmayan ve eklentili bir tarayıcı.
//! Sayfayı telefonun web motoru gösterir; sekmeler, menü, eklentiler ve silme bu uygulamadadır.
mod addons;
mod scene;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const ENGINES: [(&str, &str); 5] = [
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Startpage", "https://www.startpage.com/sp/search?query="),
    ("Ecosia", "https://www.ecosia.org/search?q="),
    ("Google", "https://www.google.com/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
];
/// Motorların WinKaroid'deki sırası (öneriler için)
const ORDER: [u32; 5] = [2, 6, 5, 0, 1];
const RED: Color = rgb(0xd13438);
const MAX_PINS: usize = 12;
const MAX_TABS: usize = 8;
const PAINT: [u32; 8] = [0x0078a8, 0x7a3e9d, 0xb8451f, 0x2d7d46, 0xa4262c, 0x006f6f, 0x4f52b2, 0x8a6100];
/// Resim yerleri: site simgeleri ve sekme önizlemeleri
const ICONS: u32 = 0;
const SHOTS: u32 = 20;

// Dokunma alanları (0: boşluk)
const ADDRESS: u32 = 1;
const ERASE: u32 = 2;
const FORWARD: u32 = 4;
const RELOAD: u32 = 5;
const DOTS: u32 = 6;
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
const COPY: u32 = 24;
const ADD: u32 = 28;
const HELD_TAB: u32 = 29;
const HELD_COPY: u32 = 30;
const HELD_SHARE: u32 = 31;
const HELD_SAVE: u32 = 32;
const SHIELD: u32 = 34;
const RECENT: u32 = 35;
const HOME: u32 = 36;
const ADDONS: u32 = 37;
const READ: u32 = 38;
const TRANSLATE: u32 = 39;
const VPN: u32 = 40;
const SCENE: u32 = 41;
const REOPEN: u32 = 42;
const SITE: u32 = 100;
const UNPIN: u32 = 200;
const ENGINE: u32 = 300;
const ZOOM: u32 = 320;
const OPEN: u32 = 400;
const CLOSE: u32 = 500;
const ADDON: u32 = 600;
/// Koyu sayfalar eklentisi listede ikincidir.
const DARK: u32 = ADDON + 2;
const PAST: u32 = 700;
// Yazı girişleri
const ASK_URL: u32 = 1;
const ASK_FIND: u32 = 2;
const ASK_PIN: u32 = 3;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Start,
    Page,
    Tabs,
    Recent,
    Addons,
    Settings,
}
/// Sayfanın önüne çıkan soru
#[derive(Clone, PartialEq)]
enum Sheet {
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
    reading: bool,
    icon: String,
    /// Önizlemenin boyu; yoksa 0
    shot: (f32, f32),
}
struct Pin {
    name: String,
    url: String,
    icon: String,
}
struct Net {
    view: View,
    from: View,
    bar: Bar,
    scroll: Scroll,
    sheet: Option<Sheet>,
    tabs: Vec<Tab>,
    cur: usize,
    ids: u32,
    find: Option<(String, u32)>,
    pins: Vec<Pin>,
    /// Simgesi resim yerine yüklenmiş olanlar: yer -> simge
    shown: Vec<String>,
    /// Bu oturumda gezilenler: (başlık, adres). Yalnız bellekte durur.
    past: Vec<(String, String)>,
    total: u32,
    engine: usize,
    js: bool,
    cookies: bool,
    desktop: bool,
    zoom: u32,
    /// Başlangıç arkasındaki manzara
    scene: bool,
    on: [bool; addons::LIST.len()],
    /// Telefon eski: koyu sayfayı betik yapar
    old_dark: bool,
    /// Kapatılan sekmeler (bu oturumda)
    closed: Vec<String>,
    wiped: f64,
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
/// Adresteki izleme ekleri (utm_, fbclid...) atılır.
fn clean(url: &str) -> String {
    let (head, tail) = url.split_once('#').map_or((url, None), |x| (x.0, Some(x.1)));
    let Some((path, query)) = head.split_once('?') else { return url.into() };
    let bad = ["fbclid", "gclid", "dclid", "msclkid", "igshid", "igsh", "yclid", "mc_eid", "mc_cid", "ref_src", "_hsenc", "_hsmi", "twclid", "ttclid", "si"];
    let v: Vec<&str> = query.split('&').filter(|p| {
        let k = p.split('=').next().unwrap_or("").to_lowercase();
        !k.starts_with("utm_") && !bad.contains(&k.as_str())
    }).collect();
    let mut s = path.to_string();
    if !v.is_empty() {
        s += "?";
        s += &v.join("&");
    }
    if let Some(t) = tail {
        s += "#";
        s += t;
    }
    s
}
/// Web motorunun hata kodunun anlaşılır hali
fn reason(e: &str) -> String {
    let s = [
        ("NOT_ENCRYPTED", "Bu site şifreli bağlantı sunmuyor. İnternet yalnız şifreli sayfaları açar.", "This site has no encrypted connection. Internet only opens encrypted pages."),
        ("CERT", "Sitenin güvenlik sertifikası geçersiz. Araya giren biri olabilir, bu yüzden açılmadı.", "The site's security certificate is not valid. Someone could be in between, so it was not opened."),
        ("NAME_NOT_RESOLVED", "Böyle bir site bulunamadı. Adresi ve bağlantını kontrol et.", "No such site. Check the address and your connection."),
        ("INTERNET_DISCONNECTED", "İnternet bağlantısı yok.", "No internet connection."),
        ("TIMED_OUT", "Site yanıt vermedi.", "The site did not answer."),
        ("OUT_OF_MEMORY", "Telefonun belleği doldu ve sayfa kapandı.", "The phone ran out of memory and the page closed."),
    ];
    s.iter().find(|x| e.contains(x.0)).map_or_else(|| e.to_string(), |x| lang(x.1, x.2).to_string())
}

fn eraser(ui: &mut Ui, x: f32, y: f32, k: f32, c: Color) {
    ui.line((x - 5.0 * k, y + 4.0 * k), (x + 5.0 * k, y - 5.0 * k), 9.0 * k, c);
    ui.line((x - 9.0 * k, y + 10.5 * k), (x + 10.0 * k, y + 10.5 * k), 2.0 * k, c);
}

/// Uygulamanın işareti: halkanın ortasında WinKaroid başı (üçgenler, alan 0..100)
const MARK: &str = include_str!("isaret.txt");
fn mark(ui: &mut Ui, x: f32, y: f32, size: f32, c: Color) {
    let k = size / 100.0;
    let v: Vec<f32> = MARK[1..].split_whitespace().filter_map(|n| n.parse().ok()).collect();
    for t in v.chunks_exact(6) {
        ui.poly(&[0, 2, 4].map(|i| [x + (t[i] - 50.0) * k, y + (t[i + 1] - 50.0) * k]), c);
    }
}
fn b64(s: &str) -> Vec<u8> {
    let (mut v, mut n, mut k) = (vec![], 0u32, 0);
    for b in s.bytes() {
        let d = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };
        (n, k) = (n << 6 | d as u32, k + 1);
        if k % 4 != 1 {
            v.push((n >> (6 - 2 * ((k - 1) % 4))) as u8);
        }
    }
    v
}

/// İki ucu yuvarlak alan; rengi saydam olmamalıdır.
fn pill(ui: &mut Ui, r: Rect, c: Color) {
    let q = r.h / 2.0;
    ui.disc(r.x + q, r.cy(), q, c);
    ui.disc(r.x + r.w - q, r.cy(), q, c);
    ui.fill(Rect::new(r.x + q, r.y, r.w - r.h, r.h), c);
}
fn app_name() -> &'static str {
    lang("İNTERNET", "INTERNET")
}
impl Net {
    fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.cur)
    }
    fn is(&self, k: &str) -> bool {
        addons::LIST.iter().position(|a| a.0 == k).is_some_and(|i| self.on[i])
    }
    fn options(&self) {
        let mut o = self.zoom.to_string();
        for (on, c) in [(self.js, 'j'), (self.cookies, 'c'), (self.is("reklam"), 't'), (self.desktop, 'd'), (self.is("veri"), 'i'), (self.is("koyu"), 'n')] {
            if on {
                o.push(c);
            }
        }
        web::options(&o);
    }
    fn save(&self) {
        let on: String = addons::LIST.iter().zip(self.on).filter(|x| x.1).map(|x| format!("{},", x.0 .0)).collect();
        store("ayar", &format!("{} {} {} {} {} {} {on}", self.engine, self.js as u8, self.cookies as u8, self.zoom, self.total, self.scene as u8));
        store("sik", &self.pins.iter().map(|p| format!("{}\t{}\t{}", p.name, p.url, p.icon)).collect::<Vec<_>>().join("\n"));
    }
    /// Açık eklentileri öndeki sayfada çalıştırır.
    fn run_addons(&self) {
        for (i, a) in addons::LIST.iter().enumerate() {
            if self.on[i] && !a.6.is_empty() && (a.0 != "koyu" || self.old_dark) {
                web::script(&addons::wrap(a.0, a.6));
            }
        }
    }
    /// Sekme görünümüne geçmeden önce sayfanın küçük resmini alır.
    fn shot(&self) {
        if self.view == View::Page {
            if let Some(t) = self.tab().filter(|t| t.failed.is_none()) {
                web::shot(SHOTS + t.id % 20);
            }
        }
    }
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
        let url = clean(&url);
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
            self.closed.push(t.url.clone());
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
        self.past.clear();
        self.closed.clear();
        (self.view, self.cur, self.sheet, self.find, self.desktop, self.wiped) = (View::Start, 0, None, None, false, now());
        haptic();
    }
    fn pinned(&self, url: &str) -> Option<usize> {
        self.pins.iter().position(|p| host(&p.url) == host(url))
    }
    fn pin(&mut self, url: &str, icon: String) {
        if self.pins.len() >= MAX_PINS {
            return toast(lang("En çok 12 site eklenebilir", "You can add up to 12 sites"));
        }
        let name = short(url);
        let u = format!("https://{}/", url.split_once("://").map_or(url, |x| x.1).split(['/', '?', '#']).next().unwrap_or(""));
        self.pins.push(Pin { name: first(&name) + name.get(first(&name).len()..).unwrap_or(""), url: u, icon });
        self.save();
        toast(lang("Sık kullanılanlara eklendi", "Added to frequent"));
    }
    /// Çıkılan sekmenin geçmişi yalnız bu oturum için tutulur.
    fn remember(&mut self, title: &str, url: &str) {
        self.past.retain(|p| p.1 != url);
        self.past.insert(0, (title.into(), url.into()));
        self.past.truncate(40);
    }

    // ---- çizim ---------------------------------------------------------------------

    /// Beyaz kare içinde site simgesi; simgesi yoksa baş harfi
    fn icon(&mut self, ui: &mut Ui, slot: u32, icon: &str, url: &str, r: Rect) {
        ui.fill(r, WHITE);
        let p = r.w * 0.11;
        if icon.is_empty() {
            return ui.center(&first(&short(url)), r.cx(), r.cy() + r.w * 0.27, r.w * 0.74, true, paint(url), r.w);
        }
        let k = slot as usize;
        if self.shown.len() <= k {
            self.shown.resize(k + 1, String::new());
        }
        if self.shown[k] != icon {
            ui.raw(ICONS + slot, 32, 32, &b64(icon));
            self.shown[k] = icon.into();
        }
        ui.image(ICONS + slot, Rect::new(r.x + p, r.y + p, r.w - 2.0 * p, r.h - 2.0 * p), [0.0, 0.0, 1.0, 1.0], 1.0);
    }
    fn count(&self, ui: &mut Ui, x: f32, y: f32) {
        let down = ui.hit(Rect::new(x - 22.0, y - 28.0, 44.0, 56.0), TABS);
        let r = Rect::new(x - 11.0, y - 11.0, 22.0, 22.0);
        if down {
            ui.fill(r, ui.fg);
        }
        ui.frame(r, 2.0, ui.fg);
        ui.center(&self.tabs.len().max(1).to_string(), x, y + 5.0, 14.0, true, if down { ui.bg } else { ui.fg }, 20.0);
    }
    /// Alttaki adres çubuğu; üst kenarını döndürür.
    fn foot(&mut self, ui: &mut Ui) -> f32 {
        let yes = |on: bool| if on { lang("açık", "on") } else { lang("kapalı", "off") };
        let page = self.view == View::Page;
        let url = self.tab().map(|t| t.url.clone()).unwrap_or_default();
        let fwd = self.tab().is_some_and(|t| t.nav & 2 > 0);
        let reading = self.tab().is_some_and(|t| t.reading);
        let blocked = format!("{}", self.tab().map_or(0, |t| t.blocked));
        let mut rows = vec![];
        if page {
            if fwd {
                rows.push((lang("ileri", "forward"), "", FORWARD));
            }
            rows.extend([
                (lang("sekmeler", "tabs"), "", TABS), (lang("yeni sekme", "new tab"), "", NEW),
                (if self.pinned(&url).is_some() { lang("sık kullanılanlardan çıkar", "remove from frequent") } else { lang("sık kullanılanlara ekle", "add to frequent") }, "", PIN),
                (lang("koyu sayfalar", "dark pages"), yes(self.is("koyu")), DARK), (lang("okuma görünümü", "reading view"), yes(reading), READ), (lang("sayfada bul", "find on page"), "", FIND),
                (lang("sayfayı çevir", "translate page"), "", TRANSLATE), (lang("sayfayı paylaş", "share page"), "", SHARE), (lang("bağlantıyı kopyala", "copy link"), "", COPY),
                (lang("masaüstü sürümü", "desktop version"), yes(self.desktop), DESKTOP), (lang("engellenenler", "blocked"), &blocked, SHIELD),
                (lang("son gezilenler", "recent"), "", RECENT), (lang("eklentiler", "extensions"), "", ADDONS),
                (lang("başka tarayıcıda aç", "open in another browser"), "", ELSEWHERE), (lang("ayarlar", "settings"), "", SETTINGS),
            ]);
        } else {
            rows.extend([(lang("sekmeler", "tabs"), "", TABS), (lang("son gezilenler", "recent"), "", RECENT), (lang("sık kullanılanlara ekle", "add to frequent"), "", ADD), (lang("yeni sekme", "new tab"), "", NEW), (lang("eklentiler", "extensions"), "", ADDONS), (lang("ayarlar", "settings"), "", SETTINGS)]);
        }
        let low = self.bar.draw(ui, &rows, DOTS);
        let cy = low + BAR / 2.0;
        if page {
            let r = Rect::new(10.0, low + 7.0, ui.w - 158.0, BAR - 14.0);
            let down = ui.hit(r, ADDRESS);
            let (c, press) = if ui.dark { (rgb(0x39393d), rgb(0x5a5a60)) } else { (WHITE, rgb(0xc4c4c8)) };
            pill(ui, r, if down { press } else { c });
            let t = &self.tabs[self.cur];
            let (busy, prog) = (t.busy, t.progress);
            let blocked = self.is("reklam");
            // Kalkan: bu sayfada engellenenler; adres ortada, yenile sağda
            if ui.hit(Rect::new(r.x, low, 40.0, BAR), if blocked { SHIELD } else { ADDRESS }) {
                ui.disc(r.x + 21.0, cy, 17.0, press);
            }
            ui.icon(if blocked { "shield" } else { "lock" }, r.x + 21.0, cy, 18.0, if blocked { ui.accent } else { ui.dim });
            ui.center(host(&url), r.cx(), cy + 5.5, 16.5, false, ui.fg, r.w - 86.0);
            if ui.hit(Rect::new(r.x + r.w - 42.0, low, 42.0, BAR), RELOAD) {
                ui.disc(r.x + r.w - 21.0, cy, 17.0, press);
            }
            ui.icon(if busy { "close" } else { "refresh" }, r.x + r.w - 21.0, cy, 20.0, ui.fg);
            if busy {
                wake(0.0);
                let w = r.w - 44.0;
                ui.fill(Rect::new(r.x + 22.0, r.y + r.h - 4.0, w * prog as f32 / 100.0, 2.2), ui.accent);
            }
        } else {
            // Başlangıçta arama alanı üsttedir; burada sık kullanılan düğmeler durur.
            wp::round(ui, 38.0, cy, "history", RECENT, !self.past.is_empty());
            wp::round(ui, 38.0 + (ui.w - 164.0) / 2.0, cy, "extension", ADDONS, true);
        }
        self.count(ui, ui.w - 126.0, cy);
        // Silgi: oturumdaki her şeyi siler
        let live = !self.tabs.is_empty();
        let down = live && ui.hit(Rect::new(ui.w - 102.0, low, 44.0, BAR), ERASE);
        ui.disc(ui.w - 80.0, cy, 17.0, if down { ui.fg } else if live { RED } else { fade(ui.fg, 0.14) });
        eraser(ui, ui.w - 80.0, cy - 1.5, 0.72, if down { ui.bg } else { fade(WHITE, if live { 1.0 } else { 0.5 }) });
        low
    }
    fn start(&mut self, ui: &mut Ui) {
        if self.scene {
            scene::draw(ui);
        }
        let ink = if self.scene { WHITE } else { ui.fg };
        let (m, g) = (19.0, 8.0);
        // Arama alanı
        let q = Rect::new(m, ui.top + 18.0, ui.w - 2.0 * m, 54.0);
        let down = ui.hit(q, ADDRESS);
        let (c, soft) = if self.scene || !ui.dark { (WHITE, rgb(0x5d6066)) } else { (rgb(0x2c2c30), rgb(0xb0b0b6)) };
        if !self.scene && !ui.dark {
            // Açık temada beyaz alan zeminden ayrılsın
            pill(ui, Rect::new(q.x - 1.2, q.y - 1.2, q.w + 2.4, q.h + 2.4), rgb(0xc9c9cf));
        }
        pill(ui, q, if down { mix(c, ui.accent, 0.22) } else { c });
        ui.disc(q.x + 27.0, q.cy(), 20.0, ui.accent);
        ui.icon("search", q.x + 27.0, q.cy(), 23.0, WHITE);
        let name = ENGINES[self.engine].0;
        let w = ui.measure(name, 13.0, true);
        ui.text(lang("Ara ya da adres yaz", "Search or type an address"), q.x + 57.0, q.cy() + 6.0, 17.5, false, soft, q.w - 86.0 - w);
        ui.text(name, q.x + q.w - 20.0 - w, q.cy() + 4.5, 13.0, true, ui.accent, w + 4.0);
        ui.text(lang("sık kullanılan", "frequent"), 18.0, ui.top + 114.0, 28.0, false, ink, ui.w - 20.0);
        let z = (ui.w - 2.0 * m - 2.0 * g) / 3.0;
        let y0 = ui.top + 130.0;
        let low = ui.h - ui.bottom - BAR;
        let pins: Vec<(String, String, String)> = self.pins.iter().map(|p| (p.name.clone(), p.url.clone(), p.icon.clone())).collect();
        let n = pins.len();
        // Çok site varsa kaydırılır.
        let rows = (n + (n < MAX_PINS) as usize).div_ceil(3) as f32;
        self.scroll.max = (rows * (z + g) + 74.0 - (low - y0)).max(0.0);
        ui.clip(Rect::new(0.0, y0 - 2.0, ui.w, low - y0 + 2.0));
        let y0 = y0 - self.scroll.step();
        for (i, (name, url, icon)) in pins.iter().enumerate() {
            let q = Rect::new(m + (i % 3) as f32 * (z + g), y0 + (i / 3) as f32 * (z + g), z, z);
            let down = ui.hit(q, SITE + i as u32);
            ui.fill(q, if down { mix(ui.accent, WHITE, 0.25) } else { fade(ui.accent, 0.90) });
            let b = z * 0.33;
            self.icon(ui, i as u32, icon, url, Rect::new(q.cx() - b / 2.0, q.y + z * 0.25, b, b));
            ui.text(name, q.x + 7.0, q.y + z - 9.0, 13.0, true, WHITE, z - 12.0);
        }
        if n < MAX_PINS {
            let q = Rect::new(m + (n % 3) as f32 * (z + g), y0 + (n / 3) as f32 * (z + g), z, z);
            let down = ui.hit(q, ADD);
            ui.fill(q, if self.scene { rgba(0, if down { 0.7 } else { 0.42 }) } else { fade(ui.fg, if down { 0.25 } else { 0.10 }) });
            ui.icon("add", q.cx(), q.cy(), 32.0, ink);
        }
        let y = y0 + rows * (z + g) + 8.0;
        let q = Rect::new(m, y, ui.w - 2.0 * m, 50.0);
        ui.fill(q, if self.scene { rgba(0, 0.42) } else { fade(ui.fg, 0.08) });
        ui.icon("shield", q.x + 26.0, q.cy(), 24.0, ink);
        let s = format!("{} {}", self.total, lang("reklam ve izleyici engellendi", "ads and trackers blocked"));
        ui.text(&s, q.x + 50.0, q.cy() + 5.5, 15.5, false, ink, q.w - 58.0);
        ui.unclip();
        self.foot(ui);
        self.sweep(ui);
    }
    /// Silme: kırmızı daire düğmeden açılıp söner
    fn sweep(&self, ui: &mut Ui) {
        let t = (now() - self.wiped) as f32;
        if t < 0.7 {
            wake(0.0);
            let g = (t / 0.32).min(1.0);
            let r = ui.w.hypot(ui.h) * (1.0 - (1.0 - g).powi(2));
            let a = 1.0 - ((t - 0.34) / 0.36).clamp(0.0, 1.0);
            ui.disc(ui.w - 80.0, ui.h - ui.bottom - BAR / 2.0, r, fade(RED, a));
            ui.center(lang("iz kalmadı", "no trace left"), ui.w / 2.0, ui.h * 0.48, 40.0, false, fade(WHITE, a * g), ui.w);
        }
    }
    fn page(&mut self, ui: &mut Ui) {
        if self.tabs.is_empty() {
            return;
        }
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.top), wp::chrome(ui));
        let opened = self.bar.open;
        let mut low = ui.h - ui.bottom - BAR;
        let body = Rect::new(0.0, ui.top, ui.w, low - ui.top);
        let failed = self.tabs[self.cur].failed.clone();
        if let Some(e) = &failed {
            web::hide();
            let url = self.tabs[self.cur].url.clone();
            let m = 19.0;
            ui.text(app_name(), m, body.y + 27.0, 14.0, true, ui.fg, 200.0);
            ui.text(lang("açılamadı", "can't open"), m - 2.0, body.y + 78.0, 50.0, false, ui.fg, ui.w - m);
            ui.text(host(&url), m, body.y + 120.0, 18.0, true, ui.fg, ui.w - 2.0 * m);
            ui.para(&reason(e), m, body.y + 148.0, 17.0, ui.dim, ui.w - 2.0 * m, 5);
            ui.button(Rect::new(m, body.y + 250.0, 190.0, 44.0), lang("yeniden dene", "try again"), RELOAD);
        }
        if let Some((q, n)) = self.find.clone() {
            ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), wp::chrome(ui));
            let cy = low + BAR / 2.0;
            ui.icon("search", 28.0, cy, 23.0, ui.dim);
            ui.text(&q, 52.0, cy + 6.5, 18.0, false, ui.fg, ui.w * 0.36);
            ui.text(&format!("{n} {}", lang("sonuç", "found")), ui.w * 0.54, cy + 5.5, 14.0, false, ui.dim, 70.0);
            wp::round(ui, ui.w - 86.0, cy, "arrow_forward", NEXT, true);
            wp::round(ui, ui.w - 34.0, cy, "close", FIND_END, true);
        } else {
            self.foot(ui);
        }
        // Menü ya da soru açıkken sayfa kısalır ama görünmeye devam eder.
        if let Some(s) = self.sheet.clone() {
            let h = if s == Sheet::Shield { 190.0 } else { 262.0 };
            low -= h;
            let q = Rect::new(0.0, low, ui.w, h);
            ui.fill(q, wp::chrome(ui));
            ui.hit(q, 0);
            self.sheet(ui, q, &s);
        } else if opened {
            low -= (14.0 * 50.0 + 16.0f32).min((low - ui.top) * 0.66);
        }
        if failed.is_none() {
            web::place(Rect { h: low - ui.top, ..body });
        }
    }
    fn row(&self, ui: &mut Ui, y: f32, s: &str, id: u32) {
        let q = Rect::new(0.0, y, ui.w, 46.0);
        if ui.hit(q, id) {
            ui.fill(q, fade(ui.fg, 0.14));
        }
        ui.text(s, 19.0, q.cy() + 8.0, 23.0, false, ui.fg, ui.w - 40.0);
    }
    fn sheet(&mut self, ui: &mut Ui, r: Rect, s: &Sheet) {
        let m = 19.0;
        match s {
            Sheet::Shield => {
                let n = self.tab().map_or(0, |t| t.blocked);
                ui.text(&format!("{n} {}", lang("istek engellendi", "requests blocked")), m, r.y + 42.0, 28.0, false, ui.fg, ui.w - 40.0);
                ui.para(lang("Bu sayfadaki reklam, ölçüm ve izleme istekleri. Site bozuk görünürse engelleyiciyi kapatabilirsin.", "Ad, analytics and tracking requests on this page. If the site looks broken you can turn the blocker off."), m, r.y + 70.0, 15.5, ui.dim, ui.w - 2.0 * m, 3);
                self.row(ui, r.y + 132.0, if self.is("reklam") { lang("engelleyiciyi kapat", "turn blocker off") } else { lang("engelleyiciyi aç", "turn blocker on") }, ADDON);
            }
            Sheet::Outside(u) | Sheet::File(u) => {
                let file = matches!(s, Sheet::File(_));
                ui.text(if file { lang("dosya insin mi?", "download the file?") } else { lang("dışarı çıkılsın mı?", "leave the browser?") }, m, r.y + 44.0, 28.0, false, ui.fg, ui.w - 2.0 * m);
                let q = if file { lang("İnen dosya, izlerini silsen de telefonda kalır. Kaynağına güveniyorsan indir.", "The file stays on the phone even after you erase. Download only if you trust it.") } else { lang("Sayfa bu adresi başka bir uygulamada açmak istiyor. Oradaki izin silinmez.", "The page wants another app to open this. Your trace there is not erased.") };
                ui.para(q, m, r.y + 72.0, 15.5, ui.dim, ui.w - 2.0 * m, 3);
                ui.para(u, m, r.y + 136.0, 14.0, ui.fg, ui.w - 2.0 * m, 3);
                let w = (ui.w - 2.0 * m - 10.0) / 2.0;
                ui.button(Rect::new(m, r.y + 202.0, w, 44.0), if file { lang("indir", "download") } else { lang("aç", "open") }, YES);
                ui.button(Rect::new(m + w + 10.0, r.y + 202.0, w, 44.0), lang("vazgeç", "cancel"), NO);
            }
            Sheet::Held(image, u) => {
                ui.para(u, m, r.y + 30.0, 14.5, ui.dim, ui.w - 2.0 * m, 2);
                let rows = [
                    (if *image { lang("resmi yeni sekmede aç", "open image in new tab") } else { lang("yeni sekmede aç", "open in new tab") }, HELD_TAB),
                    (lang("bağlantıyı kopyala", "copy link"), HELD_COPY), (lang("paylaş", "share"), HELD_SHARE), (lang("indir", "download"), HELD_SAVE),
                ];
                for (i, x) in rows.iter().enumerate() {
                    self.row(ui, r.y + 64.0 + i as f32 * 48.0, x.0, x.1);
                }
            }
        }
    }
    /// Başlığın altında kayan alan açar; (alan, içeriğin başladığı yer)
    fn list(&mut self, ui: &mut Ui, name: &str, foot: bool) -> (Rect, f32) {
        let y = ui.top + wp::title(ui, app_name(), name, ui.top);
        let r = Rect::new(0.0, y, ui.w, ui.h - ui.bottom - if foot { BAR } else { 0.0 } - y);
        ui.clip(r);
        (r, y - self.scroll.step())
    }
    fn tab_list(&mut self, ui: &mut Ui) {
        let (r, y0) = self.list(ui, lang("sekmeler", "tabs"), true);
        let (m, g) = (19.0, 14.0);
        let w = (ui.w - 2.0 * m - g) / 2.0;
        let h = w * 1.18;
        for (i, t) in self.tabs.iter().enumerate() {
            let q = Rect::new(m + (i % 2) as f32 * (w + g), y0 + (i / 2) as f32 * (h + 36.0), w, h);
            let down = ui.hit(q, OPEN + i as u32);
            if t.shot.0 > 0.0 {
                ui.fill(q, WHITE);
                ui.cover(SHOTS + t.id % 20, q, t.shot.0, t.shot.1, 1.0);
            } else {
                ui.fill(q, paint(&t.url));
                ui.center(&first(&short(&t.url)), q.cx(), q.cy() + 30.0, 84.0, false, WHITE, w);
            }
            ui.frame(q, 3.0, if i == self.cur || down { ui.accent } else { fade(ui.fg, 0.25) });
            ui.disc(q.x + w - 19.0, q.y + 19.0, 14.0, WHITE);
            ui.disc(q.x + w - 19.0, q.y + 19.0, 12.2, BLACK);
            ui.icon("close", q.x + w - 19.0, q.y + 19.0, 17.0, WHITE);
            ui.hit(Rect::new(q.x + w - 46.0, q.y, 46.0, 46.0), CLOSE + i as u32);
            ui.text(if t.title.is_empty() { host(&t.url) } else { &t.title }, q.x, q.y + h + 19.0, 15.0, true, ui.fg, w);
        }
        let end = y0 + self.tabs.len().div_ceil(2) as f32 * (h + 36.0);
        let s = if self.tabs.is_empty() { lang("Açık sekme yok.", "No open tabs.") } else { lang("En çok 8 sekme. İnternet'i kapatınca sekmeler, geçmiş ve çerezler silinir.", "Up to 8 tabs. Tabs, history and cookies are erased when you close Internet.") };
        ui.para(s, m, end + 18.0, 15.0, ui.dim, ui.w - 2.0 * m, 3);
        self.scroll.max = (end + 70.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
        let last = self.closed.last().map(|u| host(u).to_string()).unwrap_or_default();
        let mut rows = vec![(lang("hepsini sil", "erase everything"), "", ERASE)];
        if !last.is_empty() {
            rows.push((lang("kapatılanı aç", "reopen closed"), last.as_str(), REOPEN));
        }
        rows.extend([ (lang("son gezilenler", "recent"), "", RECENT), (lang("ayarlar", "settings"), "", SETTINGS)]);
        let low = self.bar.draw(ui, &rows, DOTS);
        wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", NEW, true);
    }
    fn recent(&mut self, ui: &mut Ui) {
        let (r, mut y) = self.list(ui, lang("son gezilenler", "recent"), false);
        for (i, (t, u)) in self.past.iter().enumerate() {
            let q = Rect::new(0.0, y, ui.w, 62.0);
            if ui.hit(q, PAST + i as u32) {
                ui.fill(q, fade(ui.fg, 0.12));
            }
            ui.text(if t.is_empty() { host(u) } else { t }, 19.0, y + 27.0, 21.0, false, ui.fg, ui.w - 40.0);
            ui.text(u, 19.0, y + 47.0, 13.5, false, ui.dim, ui.w - 40.0);
            y += 62.0;
        }
        ui.para(lang("Bu liste yalnız bellekte durur; silgiye basınca ya da İnternet'i kapatınca yok olur.", "This list lives only in memory and goes when you erase or close Internet."), 19.0, y + 22.0, 15.0, ui.dim, ui.w - 38.0, 3);
        self.scroll.max = (y + 90.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
    fn addon_list(&mut self, ui: &mut Ui) {
        let (r, mut y) = self.list(ui, lang("eklentiler", "extensions"), false);
        for (i, a) in addons::LIST.iter().enumerate() {
            y += wp::toggle(ui, y, a.1, lang(a.2, a.3), lang(a.4, a.5), self.on[i], ADDON + i as u32) + 8.0;
        }
        // VPN: telefonun kendi VPN'i
        let on = vpn();
        ui.text("VPN", 19.0, y + 32.0, 18.0, true, ui.accent, 200.0);
        ui.icon(if on { "vpn_lock" } else { "vpn_key" }, 34.0, y + 62.0, 26.0, if on { ui.accent } else { ui.dim });
        ui.text(if on { lang("VPN açık", "VPN is on") } else { lang("VPN kapalı", "VPN is off") }, 58.0, y + 68.0, 20.0, false, ui.fg, ui.w - 70.0);
        let n = ui.para(lang("VPN için uzakta bir sunucu gerekir; WinKaroid'in sunucusu yoktur ve sahte bir VPN sunmaz. Telefonuna kurduğun VPN açıksa İnternet de onun içinden geçer.", "A VPN needs a remote server; WinKaroid has none and will not pretend. If a VPN on your phone is on, Internet goes through it too."), 58.0, y + 90.0, 14.0, ui.dim, ui.w - 78.0, 6) as f32;
        y += 90.0 + n * 18.0;
        ui.button(Rect::new(58.0, y, 210.0, 42.0), lang("VPN ayarlarını aç", "open VPN settings"), VPN);
        y += 66.0;
        self.scroll.max = (y + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
    fn settings(&mut self, ui: &mut Ui) {
        let (r, mut y) = self.list(ui, lang("ayarlar", "settings"), false);
        let m = 19.0;
        y += wp::toggle(ui, y, "", lang("Başlangıçta manzara", "Scenery on the start page"), lang("Günün saatine göre değişir, internetten inmez", "Changes with the time of day, nothing is downloaded"), self.scene, SCENE) + 6.0;
        y += wp::toggle(ui, y, "", lang("Çerezlere izin ver", "Allow cookies"), lang("Yalnız girdiğin sitenin; çıkınca silinir", "Only for the site you visit; erased when you leave"), self.cookies, COOKIES) + 6.0;
        y += wp::toggle(ui, y, "", "JavaScript", lang("Kapatınca çoğu site bozulur", "Most sites break without it"), self.js, JS) + 6.0;
        y += wp::chips(ui, y, lang("Arama motoru", "Search engine"), &ENGINES.map(|e| e.0), self.engine, ENGINE);
        y += wp::chips(ui, y, lang("Yazı boyu", "Text size"), &[lang("%80", "80%"), lang("%100", "100%"), lang("%120", "120%"), lang("%140", "140%"), lang("%170", "170%")], self.zoom as usize - 1, ZOOM);
        ui.text(lang("Sık kullanılanlar", "Frequent sites"), m, y + 26.0, 16.0, true, ui.accent, ui.w);
        y += 38.0;
        let pins: Vec<(String, String, String)> = self.pins.iter().map(|p| (p.name.clone(), p.url.clone(), p.icon.clone())).collect();
        for (i, p) in pins.iter().enumerate() {
            self.icon(ui, i as u32, &p.2, &p.1, Rect::new(m, y + 7.0, 28.0, 28.0));
            ui.text(&p.0, m + 40.0, y + 28.0, 19.0, false, ui.fg, ui.w - 130.0);
            ui.icon("close", ui.w - 34.0, y + 21.0, 21.0, ui.dim);
            ui.hit(Rect::new(ui.w - 62.0, y, 62.0, 42.0), UNPIN + i as u32);
            y += 42.0;
        }
        y += 14.0;
        for s in [
            lang("Geçmiş, çerez ve önbellek saklanmaz: silgiye basınca ya da İnternet kapanınca hepsi silinir. İndirdiğin dosyalar kalır. Siteler ve internet sağlayıcın ziyaretini yine görebilir.", "No history, cookies or cache are kept: everything goes when you erase or close Internet. Files you download stay. The sites and your provider can still see your visit."),
            lang("Yalnız şifreli (https) sayfalar açılır. Siteler konumuna, kamerana ve mikrofonuna erişemez; bir dosyanı ancak sen seçersen görür. Google Güvenli Tarama tehlikeli adreslere karşı açıktır; bunun için adresin kısaltılmış izi Google'a sorulabilir.", "Only encrypted (https) pages open. Sites cannot reach your location, camera or microphone, and see a file only if you pick it. Google Safe Browsing guards against dangerous addresses; it may ask Google about a shortened hash of the address."),
        ] {
            y += ui.para(s, m, y + 14.0, 14.5, ui.dim, ui.w - 2.0 * m, 9) as f32 * 18.6 + 14.0;
        }
        let g = y + 46.0;
        mark(ui, m + 24.0, g, 56.0, ui.accent);
        ui.text(lang("İnternet", "Internet"), m + 62.0, g + 8.0, 22.0, false, ui.fg, 200.0);
        self.scroll.max = (g + 50.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
}
fn rgba(hex: u32, a: f32) -> Color {
    fade(rgb(hex), a)
}

impl App for Net {
    fn new() -> Net {
        let s = load("ayar").unwrap_or_default();
        let v: Vec<&str> = s.split(' ').collect();
        let at = |i: usize, or: u32| v.get(i).and_then(|x| x.parse().ok()).unwrap_or(or);
        let pins = match load("sik") {
            Some(s) => s.lines().filter_map(|x| {
                let mut p = x.split('\t');
                Some(Pin { name: p.next()?.into(), url: p.next()?.into(), icon: p.next().unwrap_or("").into() })
            }).take(MAX_PINS).collect(),
            None => [("Vikipedi", "Wikipedia", "https://www.wikipedia.org/"), ("YouTube", "YouTube", "https://m.youtube.com/"), ("GitHub", "GitHub", "https://github.com/"), ("Reddit", "Reddit", "https://www.reddit.com/"), ("Haritalar", "Maps", "https://www.openstreetmap.org/")]
                .map(|x| Pin { name: lang(x.0, x.1).into(), url: x.2.into(), icon: String::new() }).into(),
        };
        let chosen = v.get(6).copied();
        let on = std::array::from_fn(|i| chosen.map_or(addons::LIST[i].7, |c| c.split(',').any(|x| x == addons::LIST[i].0)));
        // Önceki oturum yarıda kaldıysa izleri şimdi silinir.
        web::erase();
        Net {
            view: View::Start, from: View::Start, bar: Bar::default(), scroll: Scroll::default(), sheet: None, tabs: vec![], cur: 0, ids: 0, find: None, pins, shown: vec![], past: vec![],
            total: at(4, 0), engine: (at(0, 0) as usize).min(ENGINES.len() - 1), js: at(1, 1) > 0, cookies: at(2, 1) > 0, desktop: false, zoom: at(3, 2).clamp(1, 5), scene: at(5, 1) > 0, on, old_dark: false, closed: vec![], wiped: -9.0,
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
            View::Recent => self.recent(ui),
            View::Addons => self.addon_list(ui),
            View::Settings => self.settings(ui),
        }
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if !self.bar.touch(k, dy) && self.view != View::Page {
            self.scroll.touch(k, dy);
        }
    }
    fn tap(&mut self, id: u32) {
        if id == 0 {
            return;
        }
        if id == DOTS {
            self.sheet = None;
            self.bar.open = !self.bar.open;
            return;
        }
        self.bar.close();
        let url = self.tab().map(|t| t.url.clone()).unwrap_or_default();
        let sheet = if id == ADDON { None } else { self.sheet.take() };
        let to = match id {
            TABS => Some(View::Tabs),
            NEW | HOME => Some(View::Start),
            RECENT => Some(View::Recent),
            ADDONS => Some(View::Addons),
            SETTINGS => Some(View::Settings),
            _ => None,
        };
        if let Some(v) = to {
            self.shot();
            if !matches!(self.view, View::Recent | View::Addons | View::Settings) {
                self.from = self.view;
            }
            self.view = v;
            self.scroll.top();
            return;
        }
        match id {
            ADDRESS => ask_web(ASK_URL, if self.view == View::Page { &url } else { "" }, ORDER[self.engine]),
            ADD => ask(ASK_PIN, true, "", lang("Eklenecek site", "Site to add")),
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
            SHIELD => self.sheet = Some(Sheet::Shield),
            SHARE => web::share(&clean(&url)),
            COPY => copy(&clean(&url)),
            TRANSLATE => self.go(format!("https://translate.google.com/translate?sl=auto&tl={}&u={}", lang("tr", "en"), encode(&url))),
            READ => {
                if let Some(t) = self.tabs.get_mut(self.cur) {
                    t.reading = !t.reading;
                    if t.reading { web::script(addons::READER) } else { web::reload() }
                }
            }
            PIN => match self.pinned(&url) {
                Some(i) => {
                    self.pins.remove(i);
                    self.save();
                }
                None => {
                    let icon = self.tab().map(|t| t.icon.clone()).unwrap_or_default();
                    self.pin(&url, icon)
                }
            },
            FIND => ask(ASK_FIND, false, "", lang("Sayfada bul", "Find on page")),
            NEXT => web::find("\n"),
            FIND_END => {
                self.find = None;
                web::find("");
            }
            ELSEWHERE => open(&url),
            VPN => open("vpn:"),
            REOPEN => {
                if let Some(u) = self.closed.pop() {
                    self.view = View::Start;
                    self.go(u);
                }
            }
            YES => match sheet {
                Some(Sheet::File(u)) => web::download(&u),
                Some(Sheet::Outside(u)) => open(&u),
                _ => {}
            },
            HELD_TAB | HELD_COPY | HELD_SHARE | HELD_SAVE => {
                if let Some(Sheet::Held(_, u)) = sheet {
                    match id {
                        HELD_TAB => {
                            self.shot();
                            self.view = View::Start;
                            self.go(u);
                        }
                        HELD_COPY => copy(&clean(&u)),
                        HELD_SHARE => web::share(&clean(&u)),
                        _ => web::download(&u),
                    }
                }
            }
            JS | COOKIES | DESKTOP | SCENE => {
                let f = match id {
                    JS => &mut self.js,
                    COOKIES => &mut self.cookies,
                    SCENE => &mut self.scene,
                    _ => &mut self.desktop,
                };
                *f = !*f;
                self.options();
                self.save();
                if self.view == View::Page {
                    web::reload();
                }
            }
            PAST.. => {
                if let Some(p) = self.past.get((id - PAST) as usize) {
                    let u = p.1.clone();
                    self.go(u);
                }
            }
            ADDON.. => {
                let i = (id - ADDON) as usize;
                if i < self.on.len() {
                    self.on[i] = !self.on[i];
                    self.options();
                    self.save();
                    if addons::LIST[i].0 == "koyu" {
                        // Sayfalar yeni temayla baştan kurulur, geri geçmişi sıfırlanır.
                        self.tabs.iter_mut().for_each(|t| t.nav = 0);
                    }
                    if !self.tabs.is_empty() {
                        web::reload();
                    }
                }
            }
            CLOSE.. => self.close_tab((id - CLOSE) as usize),
            OPEN.. => self.show((id - OPEN) as usize),
            ZOOM.. => {
                self.zoom = (id - ZOOM + 1).min(5);
                self.options();
                self.save();
            }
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
                    let u = p.url.clone();
                    self.go(u);
                }
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        if self.bar.close() {
            return true;
        }
        match self.view {
            View::Settings | View::Addons | View::Recent => {
                self.view = if self.from == View::Page && self.tabs.is_empty() { View::Start } else { self.from };
                self.scroll.top();
            }
            View::Tabs | View::Start if !self.tabs.is_empty() => self.show(self.cur),
            View::Tabs => self.view = View::Start,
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
            ASK_PIN => self.pin(&u, String::new()),
            _ => self.go(u),
        }
    }
    fn media(&mut self, e: Media) {
        if let Media::Image(slot, _, w, h) = e {
            if let Some(t) = self.tabs.iter_mut().find(|t| SHOTS + t.id % 20 == slot) {
                t.shot = (w, h);
            }
        }
    }
    fn web(&mut self, e: Web) {
        if let Web::Open(u) = e {
            self.shot();
            self.view = View::Start;
            return self.go(u);
        }
        let Some(t) = self.tabs.get_mut(self.cur) else { return };
        match e {
            Web::Start(u) => {
                (t.url, t.busy, t.progress, t.failed, t.reading) = (u, true, 5, None, false);
                t.title.clear();
                t.icon.clear();
                self.find = None;
            }
            Web::Done(u) => {
                if !u.is_empty() {
                    t.url = u;
                }
                let was = std::mem::take(&mut t.busy);
                if t.failed.is_none() && !t.url.is_empty() {
                    let (a, b) = (t.title.clone(), t.url.clone());
                    if was {
                        self.remember(&a, &b);
                    }
                    self.run_addons();
                }
            }
            Web::Ready(old) => {
                self.old_dark = old;
                self.run_addons()
            }
            Web::Url(u) => {
                if t.url != u {
                    (t.url, t.reading) = (u, false);
                    self.run_addons();
                }
            }
            Web::Progress(n) => t.progress = n,
            Web::Title(s) => {
                let u = t.url.clone();
                t.title = s.clone();
                if let Some(p) = self.past.iter_mut().find(|p| p.1 == u) {
                    p.0 = s;
                }
            }
            Web::Icon(s) if s.len() == 5464 => {
                let u = t.url.clone();
                t.icon = s.clone();
                if let Some(i) = self.pinned(&u).filter(|i| self.pins[*i].icon != s) {
                    self.pins[i].icon = s;
                    self.save();
                }
            }
            Web::Icon(_) => {}
            Web::Blocked(n) => t.blocked = n,
            Web::Nav(n) => t.nav = n,
            Web::Outside(u) => {
                if ["tel:", "mailto:", "geo:", "market:"].iter().any(|p| u.starts_with(p)) {
                    self.sheet = Some(Sheet::Outside(u));
                } else {
                    toast(lang("Sayfa başka bir uygulama açmak istedi, açılmadı", "The page tried to open another app; it was not opened"));
                }
            }
            Web::Download(u) => (t.busy, self.sheet) = (false, Some(Sheet::File(u))),
            Web::Failed(s) => (t.failed, t.busy) = (Some(s), false),
            Web::Held(image, u) if u.starts_with("https://") => {
                haptic();
                self.bar.close();
                self.sheet = Some(Sheet::Held(image, u));
            }
            Web::Held(..) | Web::Open(_) => {}
            Web::Found(n) => {
                if let Some(f) = &mut self.find {
                    f.1 = n;
                }
            }
        }
    }
}

karo_kit::app!(Net);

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
    #[test]
    fn tracking_parts_go() {
        for (u, want) in [
            ("https://a.b/c?utm_source=x&id=3&fbclid=9#k", "https://a.b/c?id=3#k"), ("https://a.b/?gclid=1", "https://a.b/"), ("https://a.b/c", "https://a.b/c"), ("https://a.b/?q=utm_x", "https://a.b/?q=utm_x"),
        ] {
            assert_eq!(clean(u), want);
        }
    }
    #[test]
    fn base64() {
        assert_eq!(b64("V2luS2Fyb2lk"), b"WinKaroid");
        assert_eq!(b64(&"A".repeat(5464)).len(), 4098);
    }
}
