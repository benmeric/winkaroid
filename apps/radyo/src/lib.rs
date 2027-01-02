//! Radyo: Lumia'nın FM radyosundaki kayan gösterge, içinde internet yayınları. İstasyon listesi topluluğun
//! tuttuğu Radio Browser'dan gelir.
use karo_kit::json::Json;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const DOTS: u32 = 1;
const PLAY: u32 = 2;
const LIKE: u32 = 3;
const PREV: u32 = 4;
const NEXT: u32 = 5;
const FIND: u32 = 6;
const AGAIN: u32 = 7;
const SLEEP: u32 = 8;
const LAND: u32 = 9;
const ORDER: u32 = 18;
const MORE: u32 = 19;
const TAB: u32 = 10;
const KIND: u32 = 20;
const LAND_AT: u32 = 100;
const ROW: u32 = 1000;
const PAST: u32 = 5000;
const MAX_LIKES: usize = 60;
/// Sırayla denenen sunucular
const HOSTS: [&str; 3] = ["all.api.radio-browser.info", "de1.api.radio-browser.info", "fi1.api.radio-browser.info"];
/// (etiket, tr, en)
const KINDS: [(&str, &str, &str); 20] = [
    ("", "çok dinlenen", "popular"), ("pop", "pop", "pop"), ("rock", "rock", "rock"), ("news", "haber", "news"), ("talk", "sohbet", "talk"), ("sports", "spor", "sports"), ("classical", "klasik", "classical"), ("jazz", "caz", "jazz"), ("folk", "halk", "folk"),
    ("dance", "dans", "dance"), ("electronic", "elektronik", "electronic"), ("hip hop", "hip hop", "hip hop"), ("metal", "metal", "metal"), ("chillout", "sakin", "chill"), ("lounge", "lounge", "lounge"), ("oldies", "nostalji", "oldies"), ("80s", "80'ler", "80s"), ("90s", "90'lar", "90s"), ("country", "country", "country"), ("latin", "latin", "latin"),
];
const LANDS: [(&str, &str, &str); 61] = [
    ("", "Bütün dünya", "Whole world"), ("US", "ABD", "United States"), ("DE", "Almanya", "Germany"), ("AR", "Arjantin", "Argentina"), ("AL", "Arnavutluk", "Albania"), ("AU", "Avustralya", "Australia"), ("AT", "Avusturya", "Austria"), ("AZ", "Azerbaycan", "Azerbaijan"), ("BE", "Belçika", "Belgium"),
    ("AE", "Birleşik Arap Emirlikleri", "United Arab Emirates"), ("GB", "Birleşik Krallık", "United Kingdom"), ("BA", "Bosna Hersek", "Bosnia"), ("BR", "Brezilya", "Brazil"), ("BG", "Bulgaristan", "Bulgaria"), ("CZ", "Çekya", "Czechia"), ("CN", "Çin", "China"), ("DK", "Danimarka", "Denmark"), ("ID", "Endonezya", "Indonesia"),
    ("EE", "Estonya", "Estonia"), ("MA", "Fas", "Morocco"), ("PH", "Filipinler", "Philippines"), ("FI", "Finlandiya", "Finland"), ("FR", "Fransa", "France"), ("ZA", "Güney Afrika", "South Africa"), ("KR", "Güney Kore", "South Korea"), ("GE", "Gürcistan", "Georgia"), ("HR", "Hırvatistan", "Croatia"), ("IN", "Hindistan", "India"),
    ("NL", "Hollanda", "Netherlands"), ("IE", "İrlanda", "Ireland"), ("ES", "İspanya", "Spain"), ("IL", "İsrail", "Israel"), ("SE", "İsveç", "Sweden"), ("CH", "İsviçre", "Switzerland"), ("IT", "İtalya", "Italy"), ("IS", "İzlanda", "Iceland"), ("JP", "Japonya", "Japan"), ("CA", "Kanada", "Canada"), ("KZ", "Kazakistan", "Kazakhstan"),
    ("CY", "Kıbrıs", "Cyprus"), ("CO", "Kolombiya", "Colombia"), ("XK", "Kosova", "Kosovo"), ("LV", "Letonya", "Latvia"), ("LT", "Litvanya", "Lithuania"), ("HU", "Macaristan", "Hungary"), ("MK", "Kuzey Makedonya", "North Macedonia"), ("MX", "Meksika", "Mexico"), ("EG", "Mısır", "Egypt"), ("NO", "Norveç", "Norway"), ("UZ", "Özbekistan", "Uzbekistan"),
    ("PK", "Pakistan", "Pakistan"), ("PL", "Polonya", "Poland"), ("PT", "Portekiz", "Portugal"), ("RO", "Romanya", "Romania"), ("RU", "Rusya", "Russia"), ("RS", "Sırbistan", "Serbia"), ("CL", "Şili", "Chile"), ("TR", "Türkiye", "Türkiye"), ("UA", "Ukrayna", "Ukraine"), ("NZ", "Yeni Zelanda", "New Zealand"), ("GR", "Yunanistan", "Greece"),
];
const ORDERS: [(&str, &str, &str); 4] = [("clickcount", "çok dinlenen", "most played"), ("votes", "çok beğenilen", "most liked"), ("clicktrend", "yükselen", "trending"), ("bitrate", "ses kalitesi", "sound quality")];
/// Bir seferde istenen istasyon
const PAGE: usize = 100;
/// Bulunulan ülke; bilinmiyorsa ya da listede yoksa bütün dünya
fn here_land() -> usize {
    country().and_then(|c| LANDS.iter().position(|l| l.0 == c)).unwrap_or(0)
}
#[derive(Clone, Default, PartialEq)]
struct Station {
    id: String,
    name: String,
    url: String,
    /// Açılmazsa denenecek ikinci adres
    spare: String,
    note: String,
}
struct Radio {
    tab: usize,
    bar: Bar,
    scroll: Scroll,
    likes: Vec<Station>,
    list: Vec<Station>,
    on: Option<Station>,
    kind: usize,
    land: usize,
    /// Ülkeyi kullanıcı seçti; seçmediyse bulunulan ülke
    fixed: bool,
    order: usize,
    recent: Vec<Station>,
    bad: Vec<String>,
    full: bool,
    lands: bool,
    query: String,
    wait: bool,
    err: String,
    asked: bool,
    host: usize,
    state: u32,
    /// Göstergenin yeri (istasyon sırası) ve hızı
    dial: f32,
    grab: bool,
    dial_y: (f32, f32),
    /// Sunucudan alınan satır sayısı (elenenlerle birlikte) ve eklenecek yer
    seen: usize,
    from: usize,
    /// Uyku zamanlayıcısı: kapanacağı an (ms)
    sleep: f64,
    side: wp::Swipe,
}
fn clean(s: &str, n: usize) -> String {
    s.replace(['\t', '\n', '\r'], " ").trim().chars().take(n).collect()
}
/// İstasyonlar ve yanıttaki satır sayısı
fn read(s: &str) -> Option<(Vec<Station>, usize)> {
    let j = Json::parse(s)?;
    let Json::List(v) = &j else { return None };
    let mut out: Vec<Station> = vec![];
    for x in v {
        let url = x.get("url_resolved").text();
        let name = clean(x.get("name").text(), 60);
        // Aynı yayın bir kez görünür.
        if name.is_empty() || !url.starts_with("http") || out.iter().any(|o| o.url == url || o.name == name) {
            continue;
        }
        let tags: Vec<&str> = x.get("tags").text().split(',').map(str::trim).filter(|t| !t.is_empty()).take(2).collect();
        let mut note = vec![];
        if !x.get("countrycode").text().is_empty() {
            note.push(x.get("countrycode").text().to_string());
        }
        if let Some(b) = x.get("bitrate").num().filter(|b| *b > 0.0) {
            note.push(format!("{b:.0} kbps"));
        }
        note.extend(tags.iter().map(|t| t.to_string()));
        out.push(Station { id: clean(x.get("stationuuid").text(), 40), name, url: url.to_string(), spare: Some(x.get("url").text()).filter(|u| *u != url && u.starts_with("http")).unwrap_or("").into(), note: clean(&note.join(" · "), 80) });
    }
    Some((out, v.len()))
}
fn code(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
impl Radio {
    fn save(&self) {
        let f = |s: &Station| format!("{}\t{}\t{}\t{}\t{}", s.id, s.name, s.url.replace(['\t', '\n'], ""), s.note, s.spare.replace(['\t', '\n'], ""));
        store("sevilen", &self.likes.iter().map(f).collect::<Vec<_>>().join("\n"));
        store("son", &self.on.as_ref().map(f).unwrap_or_default());
        store("gecmis", &self.recent.iter().map(f).collect::<Vec<_>>().join("\n"));
        store("secim", &format!("{} {} {}", if self.fixed { LANDS[self.land].0 } else { "-" }, self.order, self.sleep));
    }
    fn liked(&self) -> bool {
        self.on.as_ref().is_some_and(|o| self.likes.iter().any(|l| l.url == o.url))
    }
    /// Göstergede gezilen istasyonlar: sevilenler, yoksa liste
    fn band(&self) -> &Vec<Station> {
        if self.likes.is_empty() || self.on.as_ref().is_some_and(|o| !self.likes.iter().any(|l| l.url == o.url) && self.list.iter().any(|l| l.url == o.url)) { &self.list } else { &self.likes }
    }
    fn play(&mut self, s: Station) {
        station(&format!("{}\n{}", s.url, s.spare), &s.name);
        self.recent.retain(|x| x.url != s.url);
        self.recent.insert(0, s.clone());
        self.recent.truncate(20);
        self.state = 1;
        // Dinlenme sayısı topluluğa bildirilir; listeyi böyle sıralıyorlar.
        if !s.id.is_empty() && s.id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            fetch(2, &format!("https://{}/json/url/{}", HOSTS[self.host], s.id));
        }
        self.on = Some(s);
        if let Some(i) = self.band().iter().position(|b| Some(&b.url) == self.on.as_ref().map(|o| &o.url)) {
            self.dial = i as f32;
        }
        self.save();
    }
    fn ask(&mut self) {
        self.list.clear();
        self.seen = 0;
        self.more();
    }
    /// Listenin devamını ister.
    fn more(&mut self) {
        (self.wait, self.asked, self.full) = (true, true, false);
        self.err.clear();
        self.from = self.list.len();
        let mut u = format!("https://{}/json/stations/search?hidebroken=true&order={}&reverse=true&limit={PAGE}&offset={}", HOSTS[self.host], ORDERS[self.order].0, self.seen);
        if !self.query.is_empty() {
            u += &format!("&name={}", code(&self.query));
        } else {
            if !LANDS[self.land].0.is_empty() {
                u += &format!("&countrycode={}", LANDS[self.land].0);
            }
            if !KINDS[self.kind].0.is_empty() {
                u += &format!("&tag={}", code(KINDS[self.kind].0));
            }
        }
        fetch(1, &u);
    }
    fn step_station(&mut self, d: i64) {
        let v = self.band().clone();
        if !v.is_empty() {
            let i = (self.dial.round() as i64 + d).rem_euclid(v.len() as i64) as usize;
            self.play(v[i].clone());
        }
    }
    /// FM radyosunun kayan çizgileri; ortadaki kırmızı çizgi seçili istasyon
    fn dial(&mut self, ui: &mut Ui, y: f32, h: f32) {
        self.dial_y = (y, h);
        let mut v = self.band().clone();
        if v.is_empty() {
            v.extend(self.on.clone());
        }
        let n = v.len();
        ui.fill(Rect::new(0.0, y, ui.w, h), fade(ui.fg, 0.06));
        if n > 0 && !self.grab {
            let to = self.dial.round().clamp(0.0, n as f32 - 1.0);
            if (to - self.dial).abs() > 0.003 {
                self.dial += (to - self.dial) * 0.22;
                wake(0.0);
            } else {
                self.dial = to;
            }
        }
        let gap = 132.0;
        let x0 = ui.w / 2.0 - self.dial * gap;
        ui.clip(Rect::new(0.0, y, ui.w, h));
        let (a, b) = ((((0.0 - x0) / (gap / 10.0)).floor() as i32), ((ui.w - x0) / (gap / 10.0)).ceil() as i32);
        for i in a..=b {
            if i < 0 || i > (n as i32 - 1) * 10 {
                continue;
            }
            let x = x0 + i as f32 * gap / 10.0;
            let (t, big) = if i % 10 == 0 { (34.0, true) } else if i % 5 == 0 { (22.0, false) } else { (13.0, false) };
            ui.fill(Rect::new(x - 1.0, y, if big { 2.4 } else { 1.4 }, t), fade(ui.fg, if big { 0.95 } else { 0.5 }));
            if big {
                let s = &v[(i / 10) as usize];
                let near = (1.0 - ((x - ui.w / 2.0).abs() / gap)).clamp(0.0, 1.0);
                ui.center(&s.name, x, y + 60.0, 14.5, near > 0.5, mix(ui.dim, ui.fg, near), gap - 12.0);
            }
        }
        ui.unclip();
        ui.fill(Rect::new(ui.w / 2.0 - 1.5, y - 8.0, 3.0, 50.0), rgb(0xe51400));
    }
    fn live(&mut self, ui: &mut Ui, r: Rect) {
        let Some(s) = self.on.clone() else {
            let t = lang("Henüz bir radyo seçmedin. Keşfet'e geçip birine dokun.", "No station yet. Go to discover and tap one.");
            ui.para(t, 19.0, r.y + 30.0, 20.0, ui.dim, ui.w - 38.0, 4);
            return;
        };
        let mut z = 58.0;
        while z > 28.0 && ui.measure(&s.name, z, false) > ui.w - 38.0 {
            z -= 2.0;
        }
        ui.text(&s.name, 18.0, r.y + 66.0, z, false, ui.fg, ui.w - 36.0);
        let (t, c) = match self.state {
            1 => (lang("bağlanıyor…", "connecting…"), ui.accent),
            2 => (lang("canlı yayın", "on air"), ui.accent),
            3 => (lang("yayın açılamadı, başka birini dene", "could not open, try another one"), rgb(0xe05a4a)),
            _ => (lang("durdu", "stopped"), ui.dim),
        };
        ui.text(t, 19.0, r.y + 96.0, 18.0, true, c, ui.w - 38.0);
        ui.text(&s.note, 19.0, r.y + 120.0, 15.0, false, ui.dim, ui.w - 38.0);
        // Ses çubukları süstür: yayının gerçek sesini göstermez, yalnız çaldığını belli eder.
        let y = r.y + r.h * 0.46;
        let n = 24;
        let w = (ui.w - 38.0) / n as f32;
        for i in 0..n {
            let f = if self.state == 2 { let t = now() * 2.2; (((t + i as f64 * 0.7).sin() + (t * 1.7 + i as f64 * 1.9).sin()) * 0.25 + 0.5) as f32 } else { 0.04 };
            let h = 6.0 + f * 64.0;
            ui.fill(Rect::new(19.0 + i as f32 * w, y - h, w - 3.0, h), fade(ui.accent, 0.85));
        }
        if self.state == 2 {
            wake(0.08);
        }
        self.dial(ui, y + 26.0, 76.0);
        let y = y + 150.0;
        wp::round(ui, ui.w / 2.0 - 84.0, y, "skip_previous", PREV, true);
        wp::round(ui, ui.w / 2.0 + 84.0, y, "skip_next", NEXT, true);
        let down = ui.hit(Rect::new(ui.w / 2.0 - 38.0, y - 38.0, 76.0, 76.0), PLAY);
        ui.disc(ui.w / 2.0, y, 33.0, if down { ui.fg } else { ui.accent });
        ui.icon(if matches!(self.state, 1 | 2) { "pause" } else { "play_arrow" }, ui.w / 2.0, y, 42.0, if down { ui.bg } else { WHITE });
        if self.sleep > 0.0 {
            let m = ((self.sleep - epoch()) / 60_000.0).ceil().max(0.0);
            ui.center(&format!("{m:.0} {}", lang("dakika sonra susacak", "minutes until it stops")), ui.w / 2.0, y + 62.0, 15.0, false, ui.dim, ui.w);
        }
    }
    fn stations(&mut self, ui: &mut Ui, r: Rect, likes: bool) {
        let v = if likes { self.likes.clone() } else { self.list.clone() };
        ui.clip(r);
        let mut y = r.y - self.scroll.step();
        if !likes {
            let (mut x, m) = (19.0, 19.0);
            for (i, k) in KINDS.iter().enumerate() {
                let s = lang(k.1, k.2);
                let w = ui.measure(s, 17.0, true) + 16.0;
                if x + w > ui.w - 8.0 {
                    (x, y) = (m, y + 32.0);
                }
                let on = i == self.kind && self.query.is_empty();
                ui.hit(Rect::new(x - 7.0, y, w, 32.0), KIND + i as u32);
                ui.text(s, x, y + 22.0, 17.0, on, if on { ui.accent } else { ui.dim }, w);
                x += w;
            }
            y += 44.0;
        }
        for (i, s) in v.iter().enumerate() {
            let q = Rect::new(0.0, y, ui.w, 62.0);
            if q.y < r.y + r.h && q.y + q.h > r.y {
                if ui.hit(q, ROW + i as u32) {
                    ui.fill(q, fade(ui.fg, 0.12));
                }
                let on = self.on.as_ref().is_some_and(|o| o.url == s.url);
                ui.fill(Rect::new(19.0, y + 8.0, 46.0, 46.0), if on { ui.accent } else { fade(ui.fg, 0.14) });
                let bad = self.bad.contains(&s.url);
                ui.icon(if bad { "close" } else if on && self.state == 2 { "volume_up" } else { "radio" }, 42.0, y + 31.0, 25.0, if on { WHITE } else if bad { ui.dim } else { ui.fg });
                ui.text(&s.name, 78.0, y + 28.0, 20.0, false, if on { ui.accent } else { ui.fg }, ui.w - 96.0);
                ui.text(&s.note, 78.0, y + 48.0, 13.5, false, ui.dim, ui.w - 96.0);
            }
            y += 62.0;
        }
        let t = if likes && v.is_empty() {
            lang("Dinlerken kalbe dokun, radyo burada dursun.", "Tap the heart while listening to keep a station here.")
        } else if likes {
            ""
        } else if self.wait {
            lang("İstasyonlar alınıyor…", "Getting the stations…")
        } else if !self.err.is_empty() {
            &self.err
        } else if v.is_empty() {
            lang("Burada istasyon bulunamadı.", "No stations here.")
        } else if self.full {
            "radio-browser.info"
        } else {
            ""
        };
        ui.para(t, 19.0, y + 24.0, 16.0, ui.dim, ui.w - 38.0, 3);
        if !likes && !self.wait && !self.full && !v.is_empty() {
            ui.button(Rect::new(19.0, y + 8.0, ui.w - 38.0, 44.0), lang("daha fazla", "show more"), MORE);
        }
        // Sevilenlerin altında son dinlenenler
        if likes && !self.recent.is_empty() {
            y += if v.is_empty() { 54.0 } else { 6.0 };
            ui.text(lang("son dinlenenler", "recently played"), 19.0, y + 26.0, 17.0, true, ui.accent, ui.w - 38.0);
            y += 38.0;
            for (i, s) in self.recent.clone().iter().enumerate() {
                let q = Rect::new(0.0, y, ui.w, 46.0);
                if ui.hit(q, PAST + i as u32) {
                    ui.fill(q, fade(ui.fg, 0.12));
                }
                ui.icon("radio", 34.0, y + 23.0, 20.0, ui.dim);
                ui.text(&s.name, 58.0, y + 29.0, 18.0, false, ui.fg, ui.w - 76.0);
                y += 46.0;
            }
        }
        self.scroll.max = (y + 60.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
}
impl App for Radio {
    fn new() -> Radio {
        let one = |l: &str| {
            let p: Vec<&str> = l.split('\t').collect();
            (p.len() >= 4 && p[2].starts_with("http")).then(|| Station { id: p[0].into(), name: p[1].into(), url: p[2].into(), note: p[3].into(), spare: p.get(4).unwrap_or(&"").to_string() })
        };
        let likes: Vec<Station> = load("sevilen").unwrap_or_default().lines().filter_map(one).take(MAX_LIKES).collect();
        let on = load("son").and_then(|s| one(&s));
        let recent: Vec<Station> = load("gecmis").unwrap_or_default().lines().filter_map(one).take(20).collect();
        let a = load("secim").unwrap_or_default();
        let a: Vec<&str> = a.split(' ').collect();
        let chosen = a.first().filter(|c| !c.is_empty()).and_then(|c| LANDS.iter().position(|l| l.0 == *c)).or_else(|| (a.len() == 3 && a[0].is_empty()).then_some(0));
        let state = radio_state();
        let mut r = Radio {
            tab: if on.is_some() { 0 } else { 2 }, bar: Bar::default(), scroll: Scroll::default(), likes, list: vec![], on, kind: 0, land: chosen.unwrap_or_else(here_land), fixed: chosen.is_some(), order: a.get(1).and_then(|x| x.parse().ok()).filter(|o| *o < ORDERS.len()).unwrap_or(0), recent, bad: vec![], full: false, seen: 0, from: 0, lands: false, query: String::new(), wait: false, err: String::new(), asked: false, host: 0, state, dial: 0.0, grab: false,
            dial_y: (0.0, 0.0), sleep: a.get(2).and_then(|x| x.parse().ok()).filter(|_| state > 0).unwrap_or(0.0), side: wp::Swipe::default(),
        };
        if let Some(i) = r.band().iter().position(|b| r.on.as_ref().is_some_and(|o| o.url == b.url)) {
            r.dial = i as f32;
        }
        r
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        if self.sleep > 0.0 {
            if epoch() > self.sleep {
                self.sleep = 0.0;
                radio("");
                self.save();
            } else {
                wake(20.0);
            }
        }
        let app = lang("RADYO", "RADIO");
        if self.lands {
            let y = ui.top + wp::title(ui, app, lang("ülke", "country"), ui.top);
            let r = Rect::new(0.0, y, ui.w, ui.h - ui.bottom - y);
            ui.clip(r);
            let y0 = y - self.scroll.step();
            for (i, l) in LANDS.iter().enumerate() {
                let q = Rect::new(0.0, y0 + i as f32 * 52.0, ui.w, 52.0);
                if ui.hit(q, LAND_AT + i as u32) {
                    ui.fill(q, fade(ui.fg, 0.12));
                }
                ui.text(lang(l.1, l.2), 19.0, q.y + 34.0, 24.0, false, if i == self.land { ui.accent } else { ui.fg }, ui.w - 38.0);
                if i > 0 && i == here_land() {
                    ui.icon("public", ui.w - 32.0, q.y + 26.0, 20.0, ui.dim);
                }
            }
            self.scroll.max = (LANDS.len() as f32 * 52.0 - r.h).max(0.0);
            ui.unclip();
            return;
        }
        if self.tab == 2 && !self.asked {
            self.ask();
        }
        let low = ui.h - ui.bottom - BAR;
        let y = ui.top + wp::pivot(ui, app, &[lang("çalıyor", "playing"), lang("sevilenler", "favourites"), lang("keşfet", "discover")], self.tab, ui.top, TAB);
        let r = Rect::new(0.0, y, ui.w, low - y);
        match self.tab {
            0 => self.live(ui, r),
            1 => self.stations(ui, r, true),
            _ => self.stations(ui, r, false),
        }
        let land = lang(LANDS[self.land].1, LANDS[self.land].2);
        let order = lang(ORDERS[self.order].1, ORDERS[self.order].2);
        let nap = if self.sleep > 0.0 { lang("açık", "on") } else { lang("kapalı", "off") };
        let low = self.bar.draw(ui, &[(lang("ülke", "country"), land, LAND), (lang("sıralama", "order"), order, ORDER), (lang("30 dakika sonra sustur", "stop in 30 minutes"), nap, SLEEP), (lang("listeyi yenile", "refresh list"), "", AGAIN)], DOTS);
        let liked = self.liked();
        let x = ui.w / 2.0 - 34.0;
        if liked {
            ui.disc(x, low + BAR / 2.0, 20.0, ui.accent);
        }
        wp::round(ui, x, low + BAR / 2.0, "favorite", LIKE, self.on.is_some());
        wp::round(ui, ui.w / 2.0 + 34.0, low + BAR / 2.0, "search", FIND, true);
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, dx: f32, dy: f32) {
        if self.bar.touch(k, dy) {
            return;
        }
        let d = self.side.touch(k, x, y);
        if d != 0 && !self.lands && !self.grab {
            self.tab = (self.tab as i32 + d).rem_euclid(3) as usize;
            return self.scroll.top();
        }
        if self.tab == 0 && !self.lands {
            let n = self.band().len() as f32;
            match k {
                Touch::Down => self.grab = n > 1.0 && y > self.dial_y.0 - 10.0 && y < self.dial_y.0 + self.dial_y.1,
                Touch::Move if self.grab => self.dial = (self.dial - dx / 132.0).clamp(0.0, n - 1.0),
                _ => {
                    if std::mem::take(&mut self.grab) {
                        // Bırakılan yerdeki istasyona geçilir.
                        let i = self.dial.round() as usize;
                        if let Some(s) = self.band().get(i).cloned().filter(|s| self.on.as_ref().is_none_or(|o| o.url != s.url)) {
                            self.play(s);
                        }
                    }
                }
            }
            return;
        }
        self.scroll.touch(k, dy);
    }
    fn tap(&mut self, id: u32) {
        if id == DOTS {
            self.bar.open = !self.bar.open;
            return;
        }
        if id == 0 {
            return;
        }
        self.bar.close();
        match id {
            PLAY => match (self.state, self.on.clone()) {
                (1 | 2, _) => radio(""),
                (_, Some(s)) => self.play(s),
                _ => {}
            },
            PREV => self.step_station(-1),
            NEXT => self.step_station(1),
            LIKE => {
                if let Some(s) = self.on.clone() {
                    match self.likes.iter().position(|l| l.url == s.url) {
                        Some(i) => {
                            self.likes.remove(i);
                        }
                        None if self.likes.len() < MAX_LIKES => self.likes.push(s),
                        None => {}
                    }
                    if let Some(i) = self.band().iter().position(|b| self.on.as_ref().is_some_and(|o| o.url == b.url)) {
                        self.dial = i as f32;
                    }
                    haptic();
                    self.save();
                }
            }
            FIND => ask(1, false, &self.query, lang("Radyo adı", "Station name")),
            AGAIN => {
                self.tab = 2;
                self.ask();
            }
            SLEEP => {
                self.sleep = if self.sleep > 0.0 { 0.0 } else { epoch() + 1_800_000.0 };
                self.save();
            }
            LAND => {
                self.lands = true;
                self.scroll.top();
            }
            MORE => self.more(),
            ORDER => {
                self.order = (self.order + 1) % ORDERS.len();
                self.tab = 2;
                self.scroll.top();
                self.ask();
                self.save();
            }
            PAST.. => {
                if let Some(s) = self.recent.get((id - PAST) as usize).cloned() {
                    self.play(s);
                    self.tab = 0;
                    self.scroll.top();
                }
            }
            ROW.. => {
                let v = if self.tab == 1 { &self.likes } else { &self.list };
                if let Some(s) = v.get((id - ROW) as usize).cloned() {
                    self.play(s);
                    self.tab = 0;
                    self.scroll.top();
                }
            }
            LAND_AT.. => {
                self.fixed = true;
                (self.land, self.lands, self.tab) = (((id - LAND_AT) as usize).min(LANDS.len() - 1), false, 2);
                self.query.clear();
                self.scroll.top();
                self.ask();
                self.save();
            }
            KIND.. => {
                self.kind = ((id - KIND) as usize).min(KINDS.len() - 1);
                self.query.clear();
                self.scroll.top();
                self.ask();
            }
            TAB.. => {
                self.tab = ((id - TAB) as usize).min(2);
                self.scroll.top();
            }
            _ => {}
        }
    }
    fn text(&mut self, _: u32, s: String) {
        self.query = s.trim().to_string();
        self.tab = 2;
        self.scroll.top();
        self.ask();
    }
    fn radio(&mut self, n: u32) {
        self.state = n;
        if let (3, Some(o)) = (n, &self.on) {
            self.bad.push(o.url.clone());
        } else if let (2, Some(o)) = (n, &self.on) {
            self.bad.retain(|b| *b != o.url);
        }
    }
    fn got(&mut self, id: u32, r: Result<String, String>) {
        if id != 1 {
            return;
        }
        match r.map(|s| read(&s)) {
            Ok(Some((v, n))) => {
                self.wait = false;
                self.seen += n;
                self.full = n < PAGE || self.list.len() > 900;
                self.list.truncate(self.from);
                for x in v {
                    if !self.list.iter().any(|o| o.url == x.url || o.name == x.name) {
                        self.list.push(x);
                    }
                }
            }
            // Sunucu yanıt vermezse sıradaki denenir.
            _ if self.host + 1 < HOSTS.len() => {
                self.host += 1;
                self.more();
            }
            Err(e) if !e.is_empty() => (self.err, self.wait, self.host) = (e, false, 0),
            _ => (self.err, self.wait, self.host) = (lang("Liste alınamadı.", "Could not get the list.").into(), false, 0),
        }
    }
    fn back(&mut self) -> bool {
        if self.bar.close() || std::mem::take(&mut self.lands) {
            return true;
        }
        if matches!(self.state, 1 | 2) {
            toast(lang("Radyo çalıyor, susturmak için aç", "Still playing, open Radio to stop"));
        }
        false
    }
}
karo_kit::app!(Radio);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list() {
        let s = r#"[{"stationuuid":"01-ab","name":" A\tB ","url_resolved":"https://x/1","tags":"pop, rock,jazz","countrycode":"TR","bitrate":128},{"name":"http","url_resolved":"http://x"},{"name":"A B","url_resolved":"https://x/2"},{"name":"","url_resolved":"https://y"}]"#;
        let (v, n) = read(s).unwrap();
        assert_eq!((n, v.len(), v[0].name.as_str(), v[0].note.as_str(), v[1].url.as_str()), (4, 2, "A B", "TR · 128 kbps · pop · rock", "http://x"));
        assert!(LANDS.iter().enumerate().all(|(i, l)| LANDS[i + 1..].iter().all(|m| m.0 != l.0)));
        assert!(read("{}").is_none() && read("<html>").is_none());
    }
}
