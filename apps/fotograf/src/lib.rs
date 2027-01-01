//! Fotoğraflar: Lumia'daki gibi büyük başlıklar ve sık karolar; yakınlaştırma, albümler, düzenleme, çöp kutusu.
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;
use std::collections::HashMap;

/// Resim yerleri: küçükler, tam ekran (önceki, şimdiki, sonraki) ve düzenleme
const THUMBS: u32 = 58;
const FULL: u32 = 58;
const EDIT: u32 = 61;
const DOTS: u32 = 1;
const SHARE: u32 = 2;
const CHANGE: u32 = 3;
const LIKE: u32 = 4;
const BIN: u32 = 5;
const ATTACH: u32 = 6;
const INFO: u32 = 7;
const SHOW: u32 = 8;
const ELSE: u32 = 9;
const PERMIT: u32 = 10;
const SAVE: u32 = 11;
const UNDO: u32 = 12;
const PLAY: u32 = 13;
const COLS: u32 = 14;
const SORT: u32 = 15;
const ONLY: u32 = 16;
const RELOAD: u32 = 17;
const TAB: u32 = 20;
const TOOL: u32 = 30;
const ACT: u32 = 40;
const ALBUM: u32 = 1000;
const PHOTO: u32 = 10_000;
const G: f32 = 4.0;

#[derive(Clone, Default)]
struct Item {
    id: i64,
    video: bool,
    /// Yerel saniye
    date: i64,
    w: f32,
    h: f32,
    ms: u32,
    bytes: f64,
    album: u32,
    name: String,
}
#[derive(Clone, Copy, PartialEq)]
enum View {
    Grid,
    Album(u32),
    Full,
    Edit,
}
/// Düzenleme ayarları
#[derive(Clone, PartialEq, Default)]
struct Look {
    turn: i32,
    flip: bool,
    crop: [f32; 4],
    filter: usize,
    /// Işık, kontrast, doygunluk, sıcaklık (-100..100)
    tone: [f32; 4],
}
struct Photos {
    view: View,
    /// Tam ekrandan dönülecek yer
    from: View,
    tab: usize,
    all: Vec<Item>,
    albums: Vec<(String, u32, i64)>,
    likes: Vec<i64>,
    /// Ekrandaki sıralama: `all` içindeki yerler
    list: Vec<usize>,
    access: Option<u32>,
    ready: bool,
    scroll: Scroll,
    bar: Bar,
    four: bool,
    old_first: bool,
    /// 0: hepsi, 1: fotoğraf, 2: video
    only: u32,
    // Küçük resimler: kimlik -> yer, yer -> (kimlik, son görüldüğü kare, boy)
    slots: HashMap<i64, u32>,
    held: Vec<(i64, u64, f32, f32)>,
    wait: u32,
    frame: u64,
    // Tam ekran
    at: usize,
    full: [(i64, f32, f32, bool); 3],
    zoom: f32,
    pan: (f32, f32),
    drag: f32,
    slide: f32,
    down: Option<(f32, f32, f64)>,
    moved: bool,
    pinched: bool,
    tapped: f64,
    chrome: bool,
    info: bool,
    show: f64,
    // Düzenleme
    look: Look,
    past: Vec<Look>,
    tool: usize,
    size: (f32, f32),
    shown: String,
    asked: bool,
    saving: bool,
    grip: Option<usize>,
    knob: Option<usize>,
    area: Rect,
}

const TOOLS: [(&str, &str, &str); 4] = [("crop", "kırp", "crop"), ("rotate_right", "çevir", "rotate"), ("tune", "ışık", "light"), ("filter_vintage", "filtre", "filter")];
const FILTERS: [(&str, &str, &str); 8] = [
    ("özgün", "original", ""), ("canlı", "vivid", "s35 k12"), ("siyah beyaz", "mono", "g k14"), ("eski", "vintage", "e"), ("sıcak", "warm", "w38 s10"),
    ("soğuk", "cool", "w-38 s5"), ("soluk", "faded", "s-35 k-22 b10"), ("dramatik", "drama", "k38 s-18 b-6"),
];
const MONTHS: [(&str, &str); 12] = [
    ("ocak", "january"), ("şubat", "february"), ("mart", "march"), ("nisan", "april"), ("mayıs", "may"), ("haziran", "june"), ("temmuz", "july"), ("ağustos", "august"),
    ("eylül", "september"), ("ekim", "october"), ("kasım", "november"), ("aralık", "december"),
];

/// 1970'ten beri geçen gün -> (yıl, ay, gün)
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
fn month(date: i64) -> String {
    let (y, m, _) = civil(date.div_euclid(86_400));
    let n = MONTHS[(m - 1).min(11) as usize];
    format!("{} {y}", lang(n.0, n.1))
}
fn full_date(date: i64) -> String {
    let (y, m, d) = civil(date.div_euclid(86_400));
    let n = MONTHS[(m - 1).min(11) as usize];
    let t = date.rem_euclid(86_400);
    format!("{d} {} {y}, {:02}:{:02}", lang(n.0, n.1), t / 3600, t / 60 % 60)
}
fn length(ms: u32) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
impl Look {
    fn new() -> Look {
        Look { crop: [0.0, 0.0, 1.0, 1.0], ..Look::default() }
    }
    fn ops(&self, crop: bool) -> String {
        let mut s = String::new();
        if self.flip {
            s += "fh ";
        }
        if self.turn != 0 {
            s += &format!("r{} ", self.turn);
        }
        let c = self.crop;
        if crop && c != [0.0, 0.0, 1.0, 1.0] {
            s += &format!("c{:.4},{:.4},{:.4},{:.4} ", c[0], c[1], c[2], c[3]);
        }
        for (k, v) in ["b", "k", "s", "w"].iter().zip(self.tone) {
            if v.abs() >= 1.0 {
                s += &format!("{k}{} ", v.round());
            }
        }
        s += FILTERS[self.filter].2;
        s.trim().to_string()
    }
}

impl Photos {
    fn item(&self, k: usize) -> Option<&Item> {
        self.list.get(k).and_then(|i| self.all.get(*i))
    }
    fn save(&self) {
        store("ayar", &format!("{} {} {}", self.four as u8, self.old_first as u8, self.only));
        store("sevilen", &self.likes.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    }
    /// Görünüme göre sıralı listeyi kurar.
    fn sort(&mut self) {
        let album = if let View::Album(a) = self.view { Some(a) } else { None };
        let liked = album.is_none() && self.tab == 2;
        self.list = (0..self.all.len())
            .filter(|&i| {
                let x = &self.all[i];
                album.is_none_or(|a| a == x.album) && (!liked || self.likes.contains(&x.id)) && match self.only {
                    1 => !x.video,
                    2 => x.video,
                    _ => true,
                }
            })
            .collect();
        if self.old_first {
            self.list.reverse();
        }
    }
    fn parse(&mut self, s: &str) {
        let open = self.item(self.at).map(|i| i.id);
        self.all.clear();
        self.albums.clear();
        let mut names: HashMap<String, u32> = HashMap::new();
        for l in s.lines() {
            let v: Vec<&str> = l.split('\t').collect();
            let [id, kind, date, w, h, ms, bytes, album, name] = v[..] else { continue };
            let Ok(id) = id.parse::<i64>() else { continue };
            let n = names.len() as u32;
            let a = *names.entry(album.to_string()).or_insert(n);
            if a == n {
                self.albums.push((album.to_string(), 0, id));
            }
            self.albums[a as usize].1 += 1;
            self.all.push(Item {
                id, video: kind == "3", date: date.parse().unwrap_or(0), w: w.parse().unwrap_or(0.0), h: h.parse().unwrap_or(0.0), ms: ms.parse().unwrap_or(0),
                bytes: bytes.parse().unwrap_or(0.0), album: a, name: name.to_string(),
            });
        }
        if let View::Album(a) = self.view {
            if a as usize >= self.albums.len() {
                self.view = View::Grid;
            }
        }
        let was = self.view;
        if matches!(self.view, View::Full | View::Edit) {
            self.view = self.from;
        }
        self.sort();
        self.view = was;
        // Açık resim silindiyse yerine kayan gösterilir; liste boşaldıysa geri dönülür.
        if matches!(self.view, View::Full | View::Edit) {
            if let Some(p) = open.and_then(|o| self.list.iter().position(|i| self.all[*i].id == o)) {
                self.at = p;
            } else if self.list.is_empty() {
                self.view = self.from;
            } else {
                self.at = self.at.min(self.list.len() - 1);
                self.view = View::Full;
                self.aim();
            }
        }
    }

    // ---- küçük resimler ------------------------------------------------------------

    /// Küçük resmi çizer; yoksa ister. Aynı anda en çok altı istek bekler.
    fn thumb(&mut self, ui: &mut Ui, id: i64, r: Rect) {
        ui.fill(r, fade(ui.fg, 0.10));
        if let Some(&k) = self.slots.get(&id) {
            let h = &mut self.held[k as usize];
            h.1 = self.frame;
            if h.2 > 0.0 {
                ui.cover(k, r, h.2, h.3, 1.0);
            }
            return;
        }
        if self.wait >= 6 || self.scroll.moving() {
            return;
        }
        // En uzun süredir görünmeyen yer boşaltılır.
        let k = if self.held.len() < THUMBS as usize {
            self.held.push((0, 0, 0.0, 0.0));
            self.held.len() - 1
        } else {
            let Some(k) = (0..self.held.len()).filter(|k| self.held[*k].1 + 2 < self.frame).min_by_key(|k| self.held[*k].1) else { return };
            self.slots.remove(&self.held[k].0);
            k
        };
        self.held[k] = (id, self.frame, 0.0, 0.0);
        self.slots.insert(id, k as u32);
        self.wait += 1;
        media::load(k as u32, id, 256, "");
    }
    fn photo(&mut self, ui: &mut Ui, k: usize, r: Rect) {
        let Some(x) = self.item(k).cloned() else { return };
        self.thumb(ui, x.id, r);
        if x.video {
            ui.fill(Rect::new(r.x, r.y + r.h - 22.0, r.w, 22.0), fade(BLACK, 0.5));
            ui.icon("play_arrow", r.x + 12.0, r.y + r.h - 11.0, 17.0, WHITE);
            ui.text(&length(x.ms), r.x + 24.0, r.y + r.h - 6.0, 13.0, true, WHITE, r.w - 26.0);
        } else if self.likes.contains(&x.id) {
            ui.icon("favorite", r.x + r.w - 13.0, r.y + r.h - 13.0, 16.0, WHITE);
        }
        if ui.hit(r, PHOTO + k as u32) {
            ui.fill(r, fade(WHITE, 0.25));
        }
    }

    // ---- ekranlar ------------------------------------------------------------------

    /// Aylara bölünmüş karolar
    fn grid(&mut self, ui: &mut Ui, r: Rect) {
        let n = if self.four { 4 } else { 3 };
        let (m, top) = (12.0, r.y);
        let z = (ui.w - 2.0 * m - G * (n - 1) as f32) / n as f32;
        ui.clip(r);
        let mut y = top - self.scroll.step();
        let mut i = 0;
        while i < self.list.len() {
            let name = month(self.all[self.list[i]].date);
            let mut j = i + 1;
            while j < self.list.len() && same_month(self.all[self.list[i]].date, self.all[self.list[j]].date) {
                j += 1;
            }
            if y > r.y - 50.0 && y < r.y + r.h {
                ui.text(&name, m + 2.0, y + 32.0, 22.0, false, ui.fg, ui.w - 120.0);
                let c = (j - i).to_string();
                let w = ui.measure(&c, 15.0, false);
                ui.text(&c, ui.w - m - w - 2.0, y + 32.0, 15.0, false, ui.dim, 80.0);
            }
            y += 44.0;
            for k in i..j {
                let q = Rect::new(m + ((k - i) % n) as f32 * (z + G), y + ((k - i) / n) as f32 * (z + G), z, z);
                if q.y + q.h > r.y && q.y < r.y + r.h {
                    self.photo(ui, k, q);
                }
            }
            y += (j - i).div_ceil(n) as f32 * (z + G) + 10.0;
            i = j;
        }
        if self.list.is_empty() {
            let s = if !self.ready {
                lang("Yükleniyor…", "Loading…")
            } else if self.tab == 2 && self.view == View::Grid {
                lang("Bir fotoğrafı açıp kalbe dokun, burada dursun.", "Open a photo and tap the heart to keep it here.")
            } else {
                lang("Burada henüz bir şey yok.", "Nothing here yet.")
            };
            ui.para(s, 19.0, top + 28.0, 18.0, ui.dim, ui.w - 40.0, 3);
        }
        self.scroll.max = (y + self.scroll.y - r.y - r.h + 10.0).max(0.0);
        ui.unclip();
    }
    fn album_list(&mut self, ui: &mut Ui, r: Rect) {
        let (m, g) = (19.0, 14.0);
        let w = (ui.w - 2.0 * m - g) / 2.0;
        ui.clip(r);
        let y0 = r.y + 8.0 - self.scroll.step();
        let list = self.albums.clone();
        for (i, (name, n, cover)) in list.iter().enumerate() {
            let q = Rect::new(m + (i % 2) as f32 * (w + g), y0 + (i / 2) as f32 * (w + 56.0), w, w);
            if q.y > r.y + r.h || q.y + q.h + 50.0 < r.y {
                continue;
            }
            self.thumb(ui, *cover, q);
            if ui.hit(Rect::new(q.x, q.y, w, w + 46.0), ALBUM + i as u32) {
                ui.fill(q, fade(WHITE, 0.25));
            }
            ui.text(if name.is_empty() { lang("diğer", "other") } else { name }, q.x, q.y + w + 21.0, 18.0, false, ui.fg, w);
            ui.text(&n.to_string(), q.x, q.y + w + 39.0, 13.5, false, ui.dim, w);
        }
        self.scroll.max = (list.len().div_ceil(2) as f32 * (w + 56.0) + 10.0 - r.h).max(0.0);
        ui.unclip();
    }
    fn home(&mut self, ui: &mut Ui) {
        let app = lang("FOTOĞRAFLAR", "PHOTOS");
        let album = if let View::Album(a) = self.view { self.albums.get(a as usize).map(|x| x.0.clone()) } else { None };
        let y = ui.top + match &album {
            Some(a) => wp::title(ui, app, if a.is_empty() { lang("diğer", "other") } else { a }, ui.top),
            None => wp::pivot(ui, app, &[lang("tümü", "all"), lang("albümler", "albums"), lang("sevilenler", "favourites")], self.tab, ui.top, TAB),
        };
        let low = ui.h - ui.bottom - BAR;
        let r = Rect::new(0.0, y, ui.w, low - y);
        if self.access == Some(0) {
            let n = ui.para(lang("Fotoğraflarını göstermek için Android'den izin gerekir. Fotoğrafların telefonda kalır, hiçbir yere gönderilmez.", "Android has to allow access to show your photos. They stay on your phone and are not sent anywhere."), 19.0, y + 26.0, 18.0, ui.fg, ui.w - 38.0, 6) as f32;
            ui.button(Rect::new(19.0, y + 44.0 + n * 23.0, ui.w - 38.0, 46.0), lang("izin ver", "allow"), PERMIT);
        } else if album.is_none() && self.tab == 1 {
            self.album_list(ui, r);
        } else {
            self.grid(ui, r);
        }
        let cols = if self.four { "4" } else { "3" };
        let sort = if self.old_first { lang("önce eski", "oldest first") } else { lang("önce yeni", "newest first") };
        let only = [lang("hepsi", "everything"), lang("fotoğraf", "photos"), lang("video", "videos")][self.only as usize % 3];
        let mut rows = vec![(lang("göster", "show"), only, ONLY), (lang("sırala", "sort"), sort, SORT), (lang("yan yana", "columns"), cols, COLS), (lang("yenile", "refresh"), "", RELOAD)];
        if self.access == Some(2) {
            rows.push((lang("başka fotoğraf seç", "choose more photos"), "", PERMIT));
        }
        let low = self.bar.draw(ui, &rows, DOTS);
        wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "slideshow", SHOW, !self.list.is_empty());
    }

    // ---- tam ekran -----------------------------------------------------------------

    /// Öndeki resmi ve yanındakileri yükler.
    fn aim(&mut self) {
        (self.zoom, self.pan, self.drag, self.slide, self.info) = (1.0, (0.0, 0.0), 0.0, 0.0, false);
        for d in [0i64, 1, -1] {
            let k = self.at as i64 + d;
            let Some(x) = usize::try_from(k).ok().and_then(|k| self.item(k)).cloned() else { continue };
            let s = (k.rem_euclid(3)) as usize;
            if self.full[s].0 != x.id {
                self.full[s] = (x.id, 0.0, 0.0, false);
                media::load(FULL + s as u32, x.id, if x.video { 900 } else { 1600 }, "");
            }
        }
    }
    fn fit(w: f32, h: f32, r: Rect) -> Rect {
        let k = (r.w / w.max(1.0)).min(r.h / h.max(1.0));
        Rect::new(r.cx() - w * k / 2.0, r.cy() - h * k / 2.0, w * k, h * k)
    }
    fn one(&mut self, ui: &mut Ui, k: usize, dx: f32, zoomed: bool) {
        let Some(x) = self.item(k).cloned() else { return };
        let all = Rect::new(dx, 0.0, ui.w, ui.h);
        let f = self.full[k % 3];
        let (slot, w, h) = if f.0 == x.id && f.1 > 0.0 {
            (FULL + (k % 3) as u32, f.1, f.2)
        } else if let Some(t) = self.slots.get(&x.id).copied().filter(|t| self.held[*t as usize].2 > 0.0) {
            // Büyüğü gelene kadar küçüğü gösterilir.
            let t2 = self.held[t as usize];
            (t, t2.2, t2.3)
        } else {
            if f.0 == x.id && f.3 {
                ui.center(lang("açılamadı", "could not open"), all.cx(), all.cy(), 24.0, false, fade(WHITE, 0.6), ui.w);
            }
            return;
        };
        let mut r = Self::fit(w, h, all);
        if zoomed {
            let z = self.zoom;
            let (bw, bh) = (r.w * z, r.h * z);
            let (mx, my) = (((bw - ui.w) / 2.0).max(0.0), ((bh - ui.h) / 2.0).max(0.0));
            self.pan = (self.pan.0.clamp(-mx, mx), self.pan.1.clamp(-my, my));
            r = Rect::new(all.cx() - bw / 2.0 + self.pan.0, all.cy() - bh / 2.0 + self.pan.1, bw, bh);
        }
        ui.image(slot, r, [0.0, 0.0, 1.0, 1.0], 1.0);
        if x.video {
            ui.disc(all.cx(), all.cy(), 37.0, fade(BLACK, 0.45));
            ui.ring(all.cx(), all.cy(), 37.0, 2.4, WHITE);
            ui.icon("play_arrow", all.cx() + 1.0, all.cy(), 46.0, WHITE);
        }
    }
    fn full(&mut self, ui: &mut Ui) {
        // Fotoğrafta zemin her temada siyahtır.
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), BLACK);
        (ui.fg, ui.bg, ui.dim, ui.dark) = (WHITE, BLACK, fade(WHITE, 0.62), true);
        if self.show > 0.0 && now() > self.show {
            self.show = now() + 3.5;
            self.at = (self.at + 1) % self.list.len().max(1);
            self.aim();
        }
        if self.show > 0.0 {
            wake((self.show - now()).max(0.0) as f32);
        }
        // Bırakınca yerine süzülür.
        if self.down.is_none() && self.slide != 0.0 {
            self.slide *= 0.72;
            if self.slide.abs() < 0.5 {
                self.slide = 0.0;
            }
            wake(0.0);
        }
        let dx = self.slide + self.drag;
        if dx > 0.5 && self.at > 0 {
            self.one(ui, self.at - 1, dx - ui.w - 12.0, false);
        }
        if dx < -0.5 {
            self.one(ui, self.at + 1, dx + ui.w + 12.0, false);
        }
        self.one(ui, self.at, dx, true);
        let Some(x) = self.item(self.at).cloned() else { return };
        if x.video && self.zoom == 1.0 {
            ui.hit(Rect::new(ui.w / 2.0 - 45.0, ui.h / 2.0 - 45.0, 90.0, 90.0), PLAY);
        }
        if !self.chrome || self.show > 0.0 {
            return;
        }
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.top + 58.0), fade(BLACK, 0.5));
        ui.text(&full_date(x.date), 19.0, ui.top + 26.0, 17.0, true, WHITE, ui.w - 130.0);
        ui.text(&self.albums.get(x.album as usize).map_or(String::new(), |a| a.0.clone()), 19.0, ui.top + 46.0, 14.0, false, ui.dim, ui.w - 130.0);
        let n = format!("{} / {}", self.at + 1, self.list.len());
        let w = ui.measure(&n, 14.0, false);
        ui.text(&n, ui.w - 19.0 - w, ui.top + 26.0, 14.0, false, ui.dim, 110.0);
        if self.info {
            let rows = [
                (lang("Ad", "Name"), x.name.clone()), (lang("Tarih", "Date"), full_date(x.date)),
                (lang("Boyut", "Dimensions"), if x.w > 0.0 { format!("{:.0} x {:.0}{}", x.w, x.h, if x.video { String::new() } else { format!(" · {:.1} MP", x.w * x.h / 1e6) }) } else { "—".into() }),
                (lang("Dosya", "File"), if x.bytes > 1e6 { format!("{:.1} MB", x.bytes / 1e6) } else { format!("{:.0} KB", x.bytes / 1e3) }),
            ];
            let low = ui.h - ui.bottom - BAR;
            let r = Rect::new(0.0, low - 142.0, ui.w, 142.0);
            ui.fill(r, rgb(0x1f1f1f));
            for (i, (k, v)) in rows.iter().enumerate() {
                let y = r.y + 32.0 + i as f32 * 29.0;
                ui.text(k, 19.0, y, 16.0, false, ui.dim, 90.0);
                ui.text(v, 112.0, y, 16.0, false, WHITE, ui.w - 130.0);
            }
        }
        let rows = [(lang("bilgiler", "details"), "", INFO), (lang("duvar kağıdı yap", "set as wallpaper"), "", ATTACH), (lang("slayt gösterisi", "slideshow"), "", SHOW), (lang("başka uygulamada aç", "open in another app"), "", ELSE)];
        let rows = if x.video { &rows[..1] } else { &rows[..] };
        let low = self.bar.draw(ui, rows, DOTS);
        let cy = low + BAR / 2.0;
        let liked = self.likes.contains(&x.id);
        for (i, (icon, id, on)) in [("share", SHARE, true), ("edit", CHANGE, !x.video), ("favorite", LIKE, true), ("delete", BIN, true)].into_iter().enumerate() {
            let cx = ui.w / 2.0 + (i as f32 - 1.5) * 64.0 - 10.0;
            if id == LIKE && liked {
                ui.disc(cx, cy, 20.0, ui.accent);
            }
            wp::round(ui, cx, cy, icon, id, on);
        }
    }

    // ---- düzenleme -----------------------------------------------------------------

    /// Ayar değiştiyse yeni önizleme ister; biri gelmeden ikincisi istenmez.
    fn refresh(&mut self) {
        let ops = self.look.ops(false);
        if !self.asked && ops != self.shown {
            if let Some(x) = self.item(self.at) {
                media::load(EDIT, x.id, 900, &ops);
                (self.asked, self.shown) = (true, ops);
            }
        }
    }
    fn push(&mut self) {
        if self.past.last() != Some(&self.look) {
            self.past.push(self.look.clone());
        }
    }
    fn edit(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), BLACK);
        (ui.fg, ui.bg, ui.dim, ui.dark) = (WHITE, BLACK, fade(WHITE, 0.62), true);
        self.refresh();
        ui.text(lang("FOTOĞRAFLAR", "PHOTOS"), 19.0, ui.top + 27.0, 14.0, true, WHITE, 200.0);
        ui.text(lang("düzenle", "edit"), 17.0, ui.top + 68.0, 38.0, false, WHITE, 240.0);
        let low = ui.h - ui.bottom - BAR;
        let panel = 132.0;
        let all = Rect::new(18.0, ui.top + 88.0, ui.w - 36.0, low - panel - ui.top - 100.0);
        if self.size.0 > 0.0 {
            let r = Self::fit(self.size.0, self.size.1, all);
            let c = self.look.crop;
            let cut = Rect::new(r.x + c[0] * r.w, r.y + c[1] * r.h, c[2] * r.w, c[3] * r.h);
            if self.tool == 0 {
                ui.image(EDIT, r, [0.0, 0.0, 1.0, 1.0], 0.35);
                ui.image(EDIT, cut, [c[0], c[1], c[0] + c[2], c[1] + c[3]], 1.0);
                ui.frame(cut, 1.5, WHITE);
                for i in 1..3 {
                    let f = i as f32 / 3.0;
                    ui.fill(Rect::new(cut.x + cut.w * f, cut.y, 1.0, cut.h), fade(WHITE, 0.35));
                    ui.fill(Rect::new(cut.x, cut.y + cut.h * f, cut.w, 1.0), fade(WHITE, 0.35));
                }
                for (x, y) in [(cut.x, cut.y), (cut.x + cut.w, cut.y), (cut.x, cut.y + cut.h), (cut.x + cut.w, cut.y + cut.h)] {
                    ui.disc(x, y, 9.0, WHITE);
                }
                self.area = r;
            } else {
                // Kırpılmış hali
                let q = Self::fit(self.size.0 * c[2], self.size.1 * c[3], all);
                ui.image(EDIT, q, [c[0], c[1], c[0] + c[2], c[1] + c[3]], 1.0);
            }
        }
        let y = low - panel;
        let chips = |ui: &mut Ui, v: &[&str], sel: Option<usize>, n: usize| {
            let w = (ui.w - 38.0 - 6.0 * (n - 1) as f32) / n as f32;
            for (i, s) in v.iter().enumerate() {
                let r = Rect::new(19.0 + (i % n) as f32 * (w + 6.0), y + 2.0 + (i / n) as f32 * 42.0, w, 36.0);
                let down = ui.hit(r, ACT + i as u32);
                if sel == Some(i) || down {
                    ui.fill(r, ui.accent);
                } else {
                    ui.frame(r, 1.4, fade(WHITE, 0.4));
                }
                ui.center(s, r.cx(), r.cy() + 5.0, 14.5, false, WHITE, w - 4.0);
            }
        };
        match self.tool {
            0 => chips(ui, &[lang("serbest", "free"), "1:1", "4:3", "3:4", "16:9", "9:16"], None, 3),
            1 => chips(ui, &[lang("sola", "left"), lang("sağa", "right"), lang("aynala", "mirror")], None, 3),
            2 => {
                let names = [lang("ışık", "brightness"), lang("kontrast", "contrast"), lang("renk", "colour"), lang("sıcaklık", "warmth")];
                for i in 0..4 {
                    let cy = y + 14.0 + i as f32 * 24.0;
                    ui.text(names[i], 19.0, cy + 5.0, 14.5, false, WHITE, 90.0);
                    let (x0, w) = (118.0, ui.w - 118.0 - 64.0);
                    let f = (self.look.tone[i] + 100.0) / 200.0;
                    ui.fill(Rect::new(x0, cy - 1.0, w, 2.0), fade(WHITE, 0.35));
                    ui.fill(Rect::new(x0 + w * f.min(0.5), cy - 1.5, w * (f - 0.5).abs(), 3.0), ui.accent);
                    ui.fill(Rect::new(x0 + w * f - 5.0, cy - 9.0, 10.0, 18.0), WHITE);
                    ui.text(&format!("{}", self.look.tone[i].round()).replace('-', "−"), ui.w - 50.0, cy + 5.0, 14.0, false, ui.dim, 46.0);
                }
            }
            _ => chips(ui, &FILTERS.map(|f| lang(f.0, f.1)), Some(self.look.filter), 4),
        }
        // Araçlar
        let w = ui.w / 4.0;
        for (i, t) in TOOLS.iter().enumerate() {
            let q = Rect::new(i as f32 * w, low - 36.0, w, 36.0);
            ui.hit(q, TOOL + i as u32);
            let c = if i == self.tool { ui.accent } else { WHITE };
            let name = lang(t.1, t.2);
            let z = ui.measure(name, 16.0, false) + 24.0;
            ui.icon(t.0, q.cx() - z / 2.0 + 9.0, q.cy(), 19.0, c);
            ui.text(name, q.cx() - z / 2.0 + 24.0, q.cy() + 5.5, 16.0, i == self.tool, c, w);
        }
        ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), rgb(0x1f1f1f));
        let cy = low + BAR / 2.0;
        let dirty = self.look != Look::new();
        wp::round(ui, ui.w / 2.0 - 36.0, cy, "undo", UNDO, !self.past.is_empty());
        wp::round(ui, ui.w / 2.0 + 36.0, cy, "check", SAVE, dirty && !self.saving);
        if self.saving {
            ui.center(lang("kaydediliyor…", "saving…"), ui.w / 2.0, ui.h * 0.45, 28.0, false, WHITE, ui.w);
        }
    }
    /// Kırpma kutusunu orana göre ortalar.
    fn ratio(&mut self, k: usize) {
        let want = [0.0, 1.0, 4.0 / 3.0, 0.75, 16.0 / 9.0, 9.0 / 16.0][k];
        if want == 0.0 || self.size.0 <= 0.0 {
            self.look.crop = [0.0, 0.0, 1.0, 1.0];
            return;
        }
        let a = self.size.0 / self.size.1 / want;
        let (w, h) = if a > 1.0 { (1.0 / a, 1.0) } else { (1.0, a) };
        self.look.crop = [(1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h];
    }
    fn edit_touch(&mut self, k: Touch, x: f32, y: f32, w: f32, low: f32) {
        match self.tool {
            0 => {
                let r = self.area;
                let c = self.look.crop;
                let (fx, fy) = ((x - r.x) / r.w.max(1.0), (y - r.y) / r.h.max(1.0));
                match k {
                    Touch::Down if y > r.y - 24.0 && y < r.y + r.h + 24.0 => {
                        let d = |a: f32, b: f32| ((a - fx) * r.w).hypot((b - fy) * r.h);
                        let v = [d(c[0], c[1]), d(c[0] + c[2], c[1]), d(c[0], c[1] + c[3]), d(c[0] + c[2], c[1] + c[3])];
                        let i = (0..4).min_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
                        self.push();
                        self.grip = Some(if v[i] < 44.0 { i } else { 4 });
                    }
                    Touch::Move => match self.grip {
                        Some(4) => {
                            if let Some((px, py, _)) = self.down {
                                self.look.crop[0] = (c[0] + (x - px) / r.w).clamp(0.0, 1.0 - c[2]);
                                self.look.crop[1] = (c[1] + (y - py) / r.h).clamp(0.0, 1.0 - c[3]);
                            }
                        }
                        Some(i) => {
                            let (x1, y1) = (c[0] + c[2], c[1] + c[3]);
                            let (l, r1) = if i % 2 == 0 { (fx.clamp(0.0, x1 - 0.08), x1) } else { (c[0], fx.clamp(c[0] + 0.08, 1.0)) };
                            let (t, b) = if i < 2 { (fy.clamp(0.0, y1 - 0.08), y1) } else { (c[1], fy.clamp(c[1] + 0.08, 1.0)) };
                            self.look.crop = [l, t, r1 - l, b - t];
                        }
                        None => {}
                    },
                    Touch::Up | Touch::Cancel => self.grip = None,
                    _ => {}
                }
            }
            2 => {
                let y0 = low - 132.0;
                match k {
                    Touch::Down if y > y0 && y < y0 + 98.0 => {
                        self.push();
                        self.knob = Some((((y - y0 - 2.0) / 24.0) as usize).min(3));
                    }
                    Touch::Up | Touch::Cancel => self.knob = None,
                    _ => {}
                }
                if let Some(i) = self.knob {
                    let v = ((x - 118.0) / (w - 182.0) * 200.0 - 100.0).clamp(-100.0, 100.0);
                    self.look.tone[i] = if v.abs() < 6.0 { 0.0 } else { v };
                }
            }
            _ => {}
        }
    }
}
fn same_month(a: i64, b: i64) -> bool {
    let (x, y) = (civil(a.div_euclid(86_400)), civil(b.div_euclid(86_400)));
    (x.0, x.1) == (y.0, y.1)
}

impl App for Photos {
    fn new() -> Photos {
        let s = load("ayar").unwrap_or_default();
        let v: Vec<u32> = s.split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: u32| v.get(i).copied().unwrap_or(or);
        media::list();
        Photos {
            view: View::Grid, from: View::Grid, tab: 0, all: vec![], albums: vec![], likes: load("sevilen").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect(), list: vec![],
            access: None, ready: false, scroll: Scroll::default(), bar: Bar::default(), four: at(0, 1) > 0, old_first: at(1, 0) > 0, only: at(2, 0) % 3, slots: HashMap::new(), held: vec![], wait: 0, frame: 0,
            at: 0, full: [(0, 0.0, 0.0, false); 3], zoom: 1.0, pan: (0.0, 0.0), drag: 0.0, slide: 0.0, down: None, moved: false, pinched: false, tapped: -9.0, chrome: true, info: false, show: 0.0,
            look: Look::new(), past: vec![], tool: 0, size: (0.0, 0.0), shown: "?".into(), asked: false, saving: false, grip: None, knob: None, area: Rect::default(),
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        self.frame += 1;
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        match self.view {
            View::Full => self.full(ui),
            View::Edit => self.edit(ui),
            _ => self.home(ui),
        }
        SIZE.with(|s| s.set((ui.w, ui.h - ui.bottom - BAR)));
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, dx: f32, dy: f32) {
        let (w, low) = SIZE.with(|s| s.get());
        if self.bar.touch(k, dy) {
            return;
        }
        match self.view {
            View::Grid | View::Album(_) => self.scroll.touch(k, dy),
            View::Edit => {
                self.edit_touch(k, x, y, w, low);
                self.down = (k != Touch::Up).then_some((x, y, now()));
            }
            View::Full => match k {
                Touch::Down => {
                    (self.down, self.moved, self.pinched) = (Some((x, y, now())), false, false);
                    self.show = 0.0;
                }
                Touch::Move => {
                    let Some((x0, y0, _)) = self.down else { return };
                    self.moved |= (x - x0).hypot(y - y0) > 10.0;
                    if self.pinched {
                    } else if self.zoom > 1.01 {
                        self.pan = (self.pan.0 + dx, self.pan.1 + dy);
                    } else if self.moved {
                        self.drag = x - x0;
                        // Uçlarda direnir.
                        if (self.at == 0 && self.drag > 0.0) || (self.at + 1 >= self.list.len() && self.drag < 0.0) {
                            self.drag *= 0.3;
                        }
                    }
                }
                _ => {
                    let Some((x0, _, t0)) = self.down.take() else { return };
                    let fast = (x - x0).abs() > 30.0 && now() - t0 < 0.25;
                    let go = if k == Touch::Up && self.zoom <= 1.01 && !self.pinched && (self.drag.abs() > w * 0.3 || fast && self.drag.abs() > 20.0) { self.drag.signum() as i64 } else { 0 };
                    let to = self.at as i64 - go;
                    if go != 0 && to >= 0 && (to as usize) < self.list.len() {
                        let left = self.drag;
                        self.at = to as usize;
                        self.aim();
                        self.slide = left - go as f32 * (w + 12.0);
                    } else {
                        self.slide = self.drag;
                        self.drag = 0.0;
                    }
                    if self.zoom < 1.0 {
                        self.zoom = 1.0;
                    }
                    // Çift dokunuş büyütür, tek dokunuş çubukları gizler.
                    if k == Touch::Up && !self.moved && !self.pinched && y < low && y > 90.0 {
                        if now() - self.tapped < 0.32 {
                            self.tapped = -9.0;
                            self.chrome = !self.chrome;
                            if self.zoom > 1.01 {
                                (self.zoom, self.pan) = (1.0, (0.0, 0.0));
                            } else {
                                self.zoom = 2.6;
                                self.pan = ((w / 2.0 - x) * 1.6, (low / 2.0 + 50.0 - y) * 1.6);
                            }
                        } else {
                            self.tapped = now();
                            self.chrome = !self.chrome;
                            self.info = false;
                        }
                    }
                }
            },
        }
    }
    fn pinch(&mut self, k: f32) {
        if self.view == View::Full && k.is_finite() {
            self.pinched = true;
            self.drag = 0.0;
            let z = (self.zoom * k).clamp(0.8, 8.0);
            let f = z / self.zoom;
            (self.zoom, self.pan) = (z, (self.pan.0 * f, self.pan.1 * f));
        }
    }
    fn tap(&mut self, id: u32) {
        if id == 0 || (self.scroll.moving() && id >= ALBUM) {
            return;
        }
        if id == DOTS {
            self.info = false;
            self.bar.open = !self.bar.open;
            return;
        }
        self.bar.close();
        let cur = self.item(self.at).map_or(0, |i| i.id);
        match id {
            SHARE => media::share(cur),
            BIN => media::delete(cur),
            ATTACH => media::attach(cur),
            ELSE | PLAY => media::open(cur),
            INFO => self.info = !self.info,
            LIKE => {
                match self.likes.iter().position(|i| *i == cur) {
                    Some(i) => {
                        self.likes.remove(i);
                    }
                    None => self.likes.insert(0, cur),
                }
                haptic();
                self.save();
            }
            PERMIT => media::permit(),
            RELOAD => media::list(),
            COLS => {
                self.four = !self.four;
                self.save();
            }
            SORT | ONLY => {
                if id == SORT { self.old_first = !self.old_first } else { self.only = (self.only + 1) % 3 }
                self.sort();
                self.scroll.top();
                self.save();
            }
            SHOW if !self.list.is_empty() => {
                if self.view != View::Full {
                    (self.from, self.view, self.at) = (self.view, View::Full, 0);
                }
                self.aim();
                self.show = now() + 3.5;
            }
            CHANGE => {
                (self.view, self.look, self.size, self.tool, self.saving) = (View::Edit, Look::new(), (0.0, 0.0), 0, false);
                (self.shown, self.asked) = ("?".into(), false);
                self.past.clear();
            }
            UNDO => {
                if let Some(l) = self.past.pop() {
                    self.look = l;
                }
            }
            SAVE => {
                self.saving = true;
                media::save(cur, &self.look.ops(true));
            }
            PHOTO.. => {
                (self.from, self.view, self.at, self.chrome) = (self.view, View::Full, (id - PHOTO) as usize, true);
                self.aim();
            }
            ALBUM.. => {
                self.view = View::Album(id - ALBUM);
                self.sort();
                self.scroll.top();
            }
            ACT.. => {
                let i = (id - ACT) as usize;
                self.push();
                match self.tool {
                    0 => self.ratio(i.min(5)),
                    1 if i == 2 => {
                        // Aynalama çevirmeden önce uygulanır; ekranda yine sağ sol değişsin diye yönü düzeltilir.
                        self.look.flip = !self.look.flip;
                        self.look.turn = (360 - self.look.turn) % 360;
                        self.look.crop[0] = 1.0 - self.look.crop[0] - self.look.crop[2];
                    }
                    1 => {
                        self.look.turn = (self.look.turn + if i == 0 { 270 } else { 90 }) % 360;
                        let c = self.look.crop;
                        self.look.crop = if i == 0 { [c[1], 1.0 - c[0] - c[2], c[3], c[2]] } else { [1.0 - c[1] - c[3], c[0], c[3], c[2]] };
                    }
                    _ => self.look.filter = i.min(FILTERS.len() - 1),
                }
            }
            TOOL.. => self.tool = (id - TOOL).min(3) as usize,
            TAB.. => {
                self.tab = (id - TAB).min(2) as usize;
                self.sort();
                self.scroll.top();
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        if self.bar.close() || std::mem::take(&mut self.info) {
            return true;
        }
        match self.view {
            View::Edit => {
                self.view = View::Full;
                self.aim();
            }
            View::Full if self.zoom > 1.01 => (self.zoom, self.pan) = (1.0, (0.0, 0.0)),
            View::Full => (self.view, self.show) = (self.from, 0.0),
            View::Album(_) => {
                (self.view, self.tab) = (View::Grid, 1);
                self.sort();
                self.scroll.top();
            }
            View::Grid if self.tab != 0 => {
                self.tab = 0;
                self.sort();
                self.scroll.top();
            }
            View::Grid => return false,
        }
        true
    }
    fn media(&mut self, e: Media) {
        match e {
            Media::List(s) => {
                self.ready = true;
                self.parse(&s);
            }
            Media::Access(n) => self.access = Some(n),
            Media::Image(slot, id, w, h) if slot < THUMBS => {
                self.wait = self.wait.saturating_sub(1);
                if let Some(x) = self.held.get_mut(slot as usize).filter(|x| x.0 == id) {
                    (x.2, x.3) = (w, h);
                }
            }
            Media::Image(EDIT, _, w, h) => {
                self.asked = false;
                if w > 0.0 {
                    self.size = (w, h);
                }
            }
            Media::Image(slot, id, w, h) => {
                if let Some(x) = self.full.get_mut((slot - FULL) as usize).filter(|x| x.0 == id) {
                    (x.1, x.2, x.3) = (w, h, w == 0.0);
                }
            }
            Media::Saved(ok) => {
                self.saving = false;
                if ok {
                    toast(lang("Kopyası kaydedildi: Pictures/WinKaroid", "A copy was saved: Pictures/WinKaroid"));
                    self.view = View::Full;
                    media::list();
                } else {
                    toast(lang("Kaydedilemedi", "Could not save"));
                }
            }
        }
    }
}
thread_local! {
    /// Son çizimdeki en ve çubuğun üstü; dokunuş hesapları için
    static SIZE: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((360.0, 600.0)) };
}

karo_kit::app!(Photos);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        for (d, want) in [(0, (1970, 1, 1)), (20_819, (2027, 1, 1)), (11_016, (2000, 2, 29)), (-1, (1969, 12, 31)), (20_818, (2026, 12, 31))] {
            assert_eq!(civil(d), want);
        }
        assert_eq!((length(5_000), length(75_000), length(3_725_000)), ("0:05".into(), "1:15".into(), "1:02:05".into()));
    }
    #[test]
    fn edits() {
        let mut l = Look::new();
        assert_eq!(l.ops(true), "");
        (l.flip, l.turn, l.filter) = (true, 90, 2);
        l.crop = [0.1, 0.0, 0.5, 1.0];
        l.tone[0] = 20.4;
        assert_eq!((l.ops(true).as_str(), l.ops(false).as_str()), ("fh r90 c0.1000,0.0000,0.5000,1.0000 b20 g k14", "fh r90 b20 g k14"));
    }
}
