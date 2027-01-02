//! Notlar: karo karo not listesi ve tam sayfa düzenleyici. Düzenleyici `page.html` içindedir; ağa bağlanamaz,
//! her değişikliği buraya geri verir. Notlar yalnız telefonda durur.
use karo_kit::json::Json;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const PAGE: &str = include_str!("page.html");
const DOTS: u32 = 1;
const ADD: u32 = 2;
const FIND: u32 = 3;
const CLEAR: u32 = 4;
const SORT: u32 = 5;
const VIEW: u32 = 6;
const BIN: u32 = 7;
const EMPTY: u32 = 8;
const PINS: u32 = 9;
const FOLDER: u32 = 100;
const NOTE: u32 = 1000;
const ASK_FIND: u32 = 2;
const ASK_FOLDER: u32 = 3;
/// Kağıtlar: (zemin, yazı)
const PAPER: [(u32, u32); 16] = [
    (0x000000, 0xffffff), (0x23272b, 0xffffff), (0xffffff, 0x1a1a1a), (0xfff3c4, 0x1a1a1a), (0xffe0cc, 0x1a1a1a), (0xffd6e0, 0x1a1a1a), (0xe3f4d7, 0x1a1a1a), (0xd6ecff, 0x1a1a1a),
    (0xe9dcff, 0x1a1a1a), (0x80397b, 0xffffff), (0x0a5a92, 0xffffff), (0x1f6b3a, 0xffffff), (0xa04a0c, 0xffffff), (0x8f1f27, 0xffffff), (0x0d6b73, 0xffffff), (0x4a3f8f, 0xffffff),
];
/// Çöpte en çok
const GONE: usize = 30;

#[derive(Clone, Debug, Default, PartialEq)]
struct Note {
    id: u32,
    title: String,
    color: usize,
    paper: u32,
    font: u32,
    size: u32,
    pin: bool,
    /// Ana sayfada karosu var
    home: bool,
    gone: bool,
    /// Son değişiklik (ms)
    at: f64,
    folder: String,
    /// "2/5": biten ve bütün işler
    done: String,
    /// Düz yazının başı, satır sonları \n
    text: String,
    html: String,
}
struct Notes {
    all: Vec<Note>,
    open: Option<u32>,
    /// Düzenleyici kapanıyor: son kaydı bekleniyor
    closing: f64,
    /// Sayfadan son alış
    pulled: f64,
    bar: Bar,
    scroll: Scroll,
    find: String,
    by_name: bool,
    rows: bool,
    bin: bool,
    folder: String,
    /// Yeni notun kağıdı
    last: (usize, u32, u32, u32),
}
fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ").trim().to_string()
}
fn hex(c: u32) -> String {
    format!("#{c:06x}")
}
/// Sayfaya gömülecek metin: betiği kapatamaz
fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 16);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' | '<' | '>' | '\u{2028}' | '\u{2029}' => o += &format!("\\u{:04x}", c as u32),
            '\n' => o += "\\n",
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
impl Note {
    fn write(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n{}",
            clean(&self.title), self.color, self.paper, self.font, self.size, self.pin as u8, self.home as u8, self.gone as u8, self.at, clean(&self.folder), self.done, self.text.replace('\t', " ").replace('\n', "\u{2028}"), self.html
        )
    }
    fn read(id: u32, s: &str) -> Option<Note> {
        let (head, html) = s.split_once('\n')?;
        let p: Vec<&str> = head.split('\t').collect();
        let n = |i: usize| p.get(i).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
        (p.len() >= 12).then(|| Note {
            id, title: p[0].into(), color: n(1) as usize % PAPER.len(), paper: n(2) % 4, font: n(3) % 4, size: n(4).clamp(12, 40), pin: n(5) > 0, home: n(6) > 0, gone: n(7) > 0, at: p[8].parse().unwrap_or(0.0), folder: p[9].into(), done: p[10].into(),
            text: p[11].replace('\u{2028}', "\n"), html: html.into(),
        })
    }
    fn name(&self) -> &str {
        if !self.title.is_empty() {
            return &self.title;
        }
        self.text.lines().find(|l| !l.trim().is_empty()).unwrap_or_else(|| lang("adsız not", "untitled note"))
    }
    /// Başlıkta görünmeyen yazı
    fn body(&self) -> String {
        // Başlıksız notta ilk satır başlık yerine geçer; uzunsa ayrıca yazının içinde de görünür.
        let first = self.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let skip = (self.title.is_empty() && first.chars().count() < 24) as usize;
        self.text.lines().filter(|l| !l.trim().is_empty()).skip(skip).collect::<Vec<_>>().join("\n")
    }
    fn has(&self, q: &str) -> bool {
        if self.title.to_lowercase().contains(q) || self.folder.to_lowercase().contains(q) || self.text.to_lowercase().contains(q) {
            return true;
        }
        // Uzun notun gerisi: etiketler ve resimler atlanır.
        let (mut t, mut tag) = (String::new(), false);
        for c in self.html.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                c if !tag => t.push(c),
                _ => {}
            }
        }
        t.to_lowercase().contains(q)
    }
    fn is_blank(&self) -> bool {
        self.title.trim().is_empty() && self.html.trim().is_empty()
    }
}
/// 1.0'ın satır satır notlarını yeni biçime çevirir.
fn old(s: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    let mut kind = ' ';
    for l in s.lines() {
        let Some((k, rest)) = l.split_once('\t') else { continue };
        if k == "N" {
            let p: Vec<&str> = rest.splitn(4, '\t').collect();
            if let [c, pin, at, title] = p[..] {
                v.push(Note { id: v.len() as u32 + 1, title: title.into(), color: [9, 10, 11, 12, 13, 1][c.parse::<usize>().unwrap_or(0) % 6], size: 19, pin: pin == "1", at: at.parse().unwrap_or(0.0), ..Note::default() });
                kind = ' ';
            }
            continue;
        }
        let Some(n) = v.last_mut() else { continue };
        let now = match k {
            "o" | "x" => 'c',
            "*" => 'u',
            _ => 'p',
        };
        if now != kind {
            n.html += if matches!(kind, 'c' | 'u') { "</ul>" } else { "" };
            n.html += match now {
                'c' => "<ul class=\"ck\">",
                'u' => "<ul>",
                _ => "",
            };
            kind = now;
        }
        let t = escape(rest);
        n.html += &match k {
            "x" => format!("<li class=\"on\">{t}</li>"),
            "o" | "*" => format!("<li>{t}</li>"),
            _ => format!("<p>{t}</p>"),
        };
        n.text += rest;
        n.text.push('\n');
    }
    for n in &mut v {
        if n.html.ends_with("</li>") {
            n.html += "</ul>";
        }
    }
    v
}
fn ago(ms: f64) -> String {
    let m = ((epoch() - ms) / 60_000.0).max(0.0) as u64;
    match m {
        0 => lang("şimdi", "now").into(),
        1..=59 => format!("{m} {}", lang("dk önce", "min ago")),
        60..=1439 => format!("{} {}", m / 60, lang("sa önce", "h ago")),
        _ => format!("{} {}", m / 1440, lang("gün önce", "days ago")),
    }
}

impl Notes {
    fn keep(&self, id: u32) {
        let Some(n) = self.all.iter().find(|n| n.id == id) else { return };
        let s = n.write();
        store(&format!("n{id}"), &s);
        if load(&format!("n{id}")).as_deref() != Some(&s) {
            toast(lang("Yer kalmadı: son değişiklik kaydedilemedi. Resimli notlardan sil.", "Out of space: the last change was not saved. Delete notes with pictures."));
        }
        if n.home {
            let text = if n.done.is_empty() { n.body() } else { format!("{} {}\n{}", lang("biten", "done"), n.done, n.body()) };
            board(&id.to_string(), rgb(PAPER[n.color].0), n.name(), &text);
        }
    }
    fn index(&self) {
        store("liste", &self.all.iter().map(|n| n.id.to_string()).collect::<Vec<_>>().join(" "));
        store("gorunum", &format!("{} {} {} {} {} {}", self.by_name as u8, self.rows as u8, self.last.0, self.last.1, self.last.2, self.last.3));
        // Ana sayfadaki "Notlarım" kutusu ve uygulamanın karosu
        let v: Vec<String> = self.order("", "", false).iter().take(8).map(|i| format!("• {}", self.all[*i].name())).collect();
        if v.is_empty() {
            board("", 0, "", "");
        } else {
            board("", 0, lang("Notlar", "Notes"), &v.join("\n"));
        }
    }
    fn note(&mut self) -> Option<&mut Note> {
        let id = self.open?;
        self.all.iter_mut().find(|n| n.id == id)
    }
    fn order(&self, q: &str, folder: &str, bin: bool) -> Vec<usize> {
        let q = q.to_lowercase();
        let mut v: Vec<usize> = (0..self.all.len()).filter(|i| self.all[*i].gone == bin && (folder.is_empty() || self.all[*i].folder == folder) && (q.is_empty() || self.all[*i].has(&q))).collect();
        v.sort_by(|a, b| {
            let (x, y) = (&self.all[*a], &self.all[*b]);
            y.pin.cmp(&x.pin).then(if self.by_name { x.name().to_lowercase().cmp(&y.name().to_lowercase()) } else { y.at.total_cmp(&x.at) })
        });
        v
    }
    fn folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self.all.iter().filter(|n| !n.gone && !n.folder.is_empty()).map(|n| n.folder.clone()).collect();
        v.sort_by_key(|s| s.to_lowercase());
        v.dedup();
        v
    }
    fn drop_note(&mut self, id: u32) {
        self.all.retain(|n| n.id != id);
        store(&format!("n{id}"), "");
        board(&id.to_string(), 0, "", "");
    }
    fn edit(&mut self, id: u32, fresh: bool) {
        self.open = Some(id);
        self.closing = 0.0;
        self.bar.close();
        let Some(n) = self.note() else { return };
        let j = format!(
            "{{title:{},html:{},color:{},paper:{},font:{},size:{},pin:{},folder:{},fresh:{},en:{},acc:'{}'}}",
            quote(&n.title), quote(&n.html), n.color, n.paper, n.font, n.size, n.pin as u8, quote(&n.folder), fresh as u8, (lang("t", "e") == "e") as u8, hex(ACCENT.with(|a| a.get()) >> 8)
        );
        let c = PAPER.iter().map(|p| format!("['{}','{}']", hex(p.0), hex(p.1))).collect::<Vec<_>>().join(",");
        // Önce renkler: notun içinde geçen hiçbir söz işaret sanılmasın.
        web::edit(&fill(&fill(PAGE, "/*COLORS*/", &format!("[{c}]")), "/*NOTE*/", &j));
    }
    /// Düzenleyiciyi kapatır; boş bırakılan not saklanmaz.
    fn leave(&mut self) {
        self.closing = 0.0;
        web::hide();
        if let Some(id) = self.open.take() {
            if self.all.iter().any(|n| n.id == id && n.is_blank()) {
                self.drop_note(id);
            }
        }
        self.index();
    }
    fn create(&mut self) {
        let id = self.all.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let (color, paper, font, size) = self.last;
        self.all.push(Note { id, color, paper, font, size, at: epoch(), folder: self.folder.clone(), ..Note::default() });
        self.edit(id, true);
    }
}
/// Sayfadaki işaretle "END" arasını değiştirir.
fn fill(s: &str, mark: &str, v: &str) -> String {
    let i = s.find(mark).unwrap_or(0);
    let j = s[i..].find("/*END*/").map_or(i, |k| i + k);
    format!("{}{v}{}", &s[..i], &s[j..])
}
impl App for Notes {
    fn new() -> Notes {
        let mut all: Vec<Note> = load("liste").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).filter_map(|id| Note::read(id, &load(&format!("n{id}"))?)).collect();
        let first = load("liste").is_none();
        if first {
            all = old(&load("not").unwrap_or_default());
        }
        let v: Vec<u32> = load("gorunum").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: u32| v.get(i).copied().unwrap_or(or);
        let n = Notes {
            all, open: None, closing: 0.0, pulled: 0.0, bar: Bar::default(), scroll: Scroll::default(), find: String::new(), by_name: at(0, 0) > 0, rows: at(1, 0) > 0, bin: false, folder: String::new(),
            last: (at(2, 3) as usize % PAPER.len(), at(3, 0) % 4, at(4, 0) % 4, at(5, 19).clamp(12, 40)),
        };
        if first {
            n.all.iter().for_each(|x| n.keep(x.id));
            n.index();
            store("not", "");
        }
        n
    }
    fn draw(&mut self, ui: &mut Ui) {
        ACCENT.with(|a| a.set(ui.accent));
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        if self.open.is_some() {
            if self.closing > 0.0 {
                // Sayfa yanıt vermezse de kapanır.
                if now() - self.closing > 1.5 {
                    self.leave();
                }
                wake(0.1);
            }
            if let Some(n) = self.note() {
                let c = rgb(PAPER[n.color].0);
                ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), c);
                // Durum çubuğunun yazıları açık kağıtta kaybolmasın.
                ui.fill(Rect::new(0.0, 0.0, ui.w, ui.top), ui.bg);
                web::place(Rect::new(0.0, ui.top, ui.w, ui.h - ui.top - ui.bottom));
                // Sayfa haber veremese bile yazılanlar saniyede bir alınıp saklanır.
                let t = now();
                if t - self.pulled > 0.95 {
                    self.pulled = t;
                    web::pull("now()");
                }
                wake(1.0);
                return;
            }
        }
        let app = lang("NOTLAR", "NOTES");
        let name = if self.bin { lang("silinenler", "deleted") } else if self.find.is_empty() { lang("notlarım", "my notes") } else { &self.find };
        let mut y = ui.top + wp::title(ui, app, name, ui.top);
        let low = ui.h - ui.bottom - BAR;
        // Klasörler
        let dirs = if self.bin { vec![] } else { self.folders() };
        if !dirs.is_empty() {
            let mut x = 19.0;
            for (i, d) in std::iter::once(lang("hepsi", "all").to_string()).chain(dirs.iter().cloned()).enumerate() {
                let on = if i == 0 { self.folder.is_empty() } else { self.folder == d };
                let w = ui.measure(&d, 17.0, on);
                ui.hit(Rect::new(x - 8.0, y - 6.0, w + 16.0, 38.0), FOLDER + i as u32);
                ui.text(&d, x, y + 18.0, 17.0, on, if on { ui.accent } else { ui.dim }, ui.w - x);
                x += w + 20.0;
            }
            y += 34.0;
        }
        let r = Rect::new(0.0, y, ui.w, low - y);
        ui.clip(r);
        let y0 = y - self.scroll.step();
        let (m, g) = (19.0, 10.0);
        let cols = if self.rows { 1 } else { 2 };
        let w = (ui.w - 2.0 * m - g * (cols - 1) as f32) / cols as f32;
        let mut col = [y0, if self.rows { f32::MAX } else { y0 }];
        for i in self.order(&self.find, &self.folder, self.bin) {
            let n = self.all[i].clone();
            let k = (col[1] < col[0]) as usize;
            let body = n.body();
            let (z, room) = (15.0, w - 22.0);
            // Kaç satır tutacağı: kabaca, sonra çizimde kırpılır
            let rows = if self.rows { (!body.is_empty()) as u32 } else { body.lines().take(7).map(|l| ((l.chars().count() as f32 * 7.4 / room).ceil() as u32).max(1)).sum::<u32>().min(7) };
            let h = 62.0 + rows as f32 * 19.5;
            let q = Rect::new(m + k as f32 * (w + g), col[k], w, h);
            col[k] += h + g;
            if q.y > low || q.y + q.h < r.y {
                continue;
            }
            let down = ui.hit(q, NOTE + n.id);
            let (c, ink) = (rgb(PAPER[n.color].0), rgb(PAPER[n.color].1));
            ui.tile(q, 12.0, if down { mix(c, ui.accent, 0.35) } else { c });
            // Zeminle aynı renkteki kağıt kaybolmasın.
            if c == ui.bg {
                ui.frame(q, 1.4, fade(ui.fg, 0.35));
            }
            ui.text(n.name(), q.x + 11.0, q.y + 29.0, 20.0, false, ink, room - if n.pin { 20.0 } else { 0.0 });
            if n.pin {
                ui.icon("keep", q.x + w - 19.0, q.y + 22.0, 16.0, ink);
            }
            if rows > 0 {
                let (mut ly, mut left) = (q.y + 51.0, rows);
                for l in body.lines() {
                    if left == 0 {
                        break;
                    }
                    let n = ui.para(l, q.x + 11.0, ly, z, fade(ink, 0.85), room, left).max(1);
                    left = left.saturating_sub(n);
                    ly += n as f32 * z * 1.28;
                }
            }
            let mut s = ago(n.at);
            if !n.done.is_empty() {
                s = format!("{}  ·  {s}", n.done);
            }
            if !n.folder.is_empty() && self.folder.is_empty() {
                s = format!("{}  ·  {s}", n.folder);
            }
            ui.text(&s, q.x + 11.0, q.y + h - 9.0, 12.5, false, fade(ink, 0.65), room);
        }
        let end = col[0].max(if self.rows { y0 } else { col[1] });
        if end == y0 {
            let s = if self.bin {
                lang("Silinen not yok.", "Nothing deleted.")
            } else if self.find.is_empty() {
                lang("Artıya dokun, ilk notunu yaz. Notların yalnız bu telefonda durur.", "Tap plus to write your first note. Notes stay only on this phone.")
            } else {
                lang("Bu sözü içeren not yok.", "No note contains that.")
            };
            ui.para(s, m, y0 + 26.0, 18.0, ui.dim, ui.w - 2.0 * m, 3);
        } else if self.bin {
            ui.para(lang("Geri almak için dokun.", "Tap a note to restore it."), m, end + 20.0, 15.0, ui.dim, ui.w - 2.0 * m, 2);
        }
        self.scroll.max = (end + self.scroll.y - low + 40.0).max(0.0);
        ui.unclip();
        if self.bin {
            let low = self.bar.draw(ui, &[(lang("silinenleri boşalt", "empty deleted"), "", EMPTY)], DOTS);
            wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "undo", BIN, true);
            return;
        }
        let sort = if self.by_name { lang("ada göre", "by name") } else { lang("son değişen", "last changed") };
        let view = if self.rows { lang("liste", "list") } else { lang("karolar", "tiles") };
        let low = self.bar.draw(ui, &[(lang("sırala", "sort"), sort, SORT), (lang("görünüm", "view"), view, VIEW), (lang("uygulamayı ana ekrana ekle", "pin app to home"), "", PINS), (lang("silinenler", "deleted"), "", BIN)], DOTS);
        wp::round(ui, ui.w / 2.0 - 34.0, low + BAR / 2.0, "add", ADD, true);
        wp::round(ui, ui.w / 2.0 + 34.0, low + BAR / 2.0, if self.find.is_empty() { "search" } else { "close" }, if self.find.is_empty() { FIND } else { CLEAR }, true);
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if !self.bar.touch(k, dy) && self.open.is_none() {
            self.scroll.touch(k, dy);
        }
    }
    fn tap(&mut self, id: u32) {
        if id == DOTS {
            self.bar.open = !self.bar.open;
            return;
        }
        if id == 0 || self.open.is_some() {
            return;
        }
        self.bar.close();
        match id {
            ADD => self.create(),
            FIND => ask(ASK_FIND, false, "", lang("Notlarda ara", "Search notes")),
            CLEAR => self.find.clear(),
            SORT => self.by_name = !self.by_name,
            VIEW => self.rows = !self.rows,
            PINS => pin(""),
            BIN => {
                self.bin = !self.bin;
                self.scroll.top();
            }
            EMPTY => {
                let v: Vec<u32> = self.all.iter().filter(|n| n.gone).map(|n| n.id).collect();
                v.into_iter().for_each(|i| self.drop_note(i));
                self.bin = false;
            }
            NOTE.. if self.bin => {
                if let Some(n) = self.all.iter_mut().find(|n| n.id == id - NOTE) {
                    n.gone = false;
                }
                self.keep(id - NOTE);
            }
            NOTE.. => self.edit(id - NOTE, false),
            FOLDER.. => {
                self.folder = (id - FOLDER).checked_sub(1).and_then(|i| self.folders().get(i as usize).cloned()).unwrap_or_default();
                self.scroll.top();
            }
            _ => {}
        }
        self.index();
    }
    fn text(&mut self, id: u32, s: String) {
        match id {
            ASK_FOLDER => {
                let f = clean(&s).chars().take(24).collect::<String>();
                if let Some(n) = self.note() {
                    n.folder = f.clone();
                    let i = n.id;
                    self.keep(i);
                    web::script(&format!("N.folder={};sheet(1)", quote(&f)));
                }
            }
            _ => self.find = clean(&s),
        }
        self.scroll.top();
    }
    fn live(&mut self, e: Live) {
        match e {
            Live::Open(k) => {
                if let Some(id) = k.parse().ok().filter(|id| self.all.iter().any(|n| n.id == *id && !n.gone)) {
                    if self.open != Some(id) {
                        self.edit(id, false);
                    }
                }
            }
            Live::Lost => {
                if let Some(id) = self.open {
                    self.edit(id, false);
                }
            }
            // "Gel al" işareti: sırada bekleyen haberler istenir.
            Live::Page(k, _) if !k.is_empty() => web::pull("pull()"),
            Live::Page(_, v) => {
                let Some(Json::List(list)) = Json::parse(&v) else { return };
                for x in &list {
                    self.said(x.at(0).text(), x.at(1).text().to_string());
                }
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        if self.open.is_some() {
            if self.closing == 0.0 {
                self.closing = now();
                web::pull("bye()");
            } else {
                self.leave();
            }
            return true;
        }
        if self.bar.close() || std::mem::take(&mut self.bin) {
            return true;
        }
        if !self.find.is_empty() || !self.folder.is_empty() {
            self.find.clear();
            self.folder.clear();
            return true;
        }
        false
    }
}
impl Notes {
    /// Düzenleyiciden gelen tek haber
    fn said(&mut self, k: &str, v: String) {
                let Some(id) = self.open else { return };
                match k {
                    "save" => {
                        let mut p = v.splitn(4, '\n');
                        let (t, d, x, h) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
                        if let Some(n) = self.note() {
                            (n.title, n.done, n.text, n.html, n.at) = (clean(t), d.into(), x.replace('\u{2028}', "\n"), h.into(), epoch());
                        }
                        self.keep(id);
                        self.index();
                    }
                    "style" => {
                        let c: Vec<u32> = v.split(' ').filter_map(|x| x.parse().ok()).collect();
                        if let (&[a, b, c, d], Some(n)) = (&c[..], self.note()) {
                            (n.color, n.paper, n.font, n.size) = (a as usize % PAPER.len(), b % 4, c % 4, d.clamp(12, 40));
                            self.last = (a as usize % PAPER.len(), b % 4, c % 4, d.clamp(12, 40));
                        }
                        self.keep(id);
                        self.index();
                    }
                    "pin" => {
                        if let Some(n) = self.note() {
                            n.pin = !n.pin;
                        }
                        self.keep(id);
                    }
                    "home" => {
                        if let Some(n) = self.note().filter(|n| !n.is_blank()) {
                            n.home = true;
                            self.keep(id);
                            pin(&id.to_string());
                        }
                    }
                    "folder" => {
                        let f = self.note().map(|n| n.folder.clone()).unwrap_or_default();
                        ask(ASK_FOLDER, false, &f, lang("Klasör adı (boş: klasörsüz)", "Folder name (empty: none)"));
                    }
                    "share" => share(&v),
                    "copy" => copy(&v),
                    "keys" => web::keys(),
                    "delete" => {
                        if let Some(n) = self.note() {
                            (n.gone, n.pin, n.home, n.at) = (true, false, false, epoch());
                        }
                        self.keep(id);
                        board(&id.to_string(), 0, "", "");
                        // Çöp dolunca en eskisi gider.
                        let mut g: Vec<(f64, u32)> = self.all.iter().filter(|n| n.gone).map(|n| (n.at, n.id)).collect();
                        g.sort_by(|a, b| b.0.total_cmp(&a.0));
                        g.iter().skip(GONE).for_each(|x| self.drop_note(x.1));
                        toast(lang("Silindi, silinenlerden geri alınabilir", "Deleted, you can restore it"));
                        self.leave();
                    }
                    "bye" => self.leave(),
                    _ => {}
                }
    }
}
thread_local! {
    static ACCENT: std::cell::Cell<u32> = const { std::cell::Cell::new(0x1277a8ff) };
}
karo_kit::app!(Notes);

#[cfg(test)]
mod tests {
    use super::*;
    #[no_mangle]
    extern "C" fn num(_: u32) -> f64 {
        0.0
    }
    #[test]
    fn keeps_notes() {
        let n = Note { id: 4, title: "a\tb".into(), color: 3, size: 19, pin: true, at: 7.0, folder: "iş".into(), done: "1/2".into(), text: "x\ny".into(), html: "<p>x</p>".into(), ..Note::default() };
        let m = Note::read(4, &n.write()).unwrap();
        assert_eq!((m.title.as_str(), m.text.as_str(), m.html.as_str(), m.done.as_str()), ("a b", "x\ny", "<p>x</p>", "1/2"));
        assert!(n.has("x") && Note { html: "<b>Uzun</b>".into(), ..Note::default() }.has("uzun") && !n.has("zz"));
    }
    #[test]
    fn upgrades_old_notes() {
        let v = old("N\t1\t1\t5\tPazar\no\tSüt\nx\tÇay <b>\n-\tson\nN\t0\t0\t1\t\n*\ta\n");
        assert_eq!(v[0].html, "<ul class=\"ck\"><li>Süt</li><li class=\"on\">Çay &lt;b&gt;</li></ul><p>son</p>");
        assert_eq!((v.len(), v[1].html.as_str(), v[1].name()), (2, "<ul><li>a</li></ul>", "a"));
    }
    #[test]
    fn page_is_filled() {
        let s = fill(PAGE, "/*NOTE*/", "{title:1}");
        assert!(s.contains("var N={title:1}/*END*/;") && PAGE.contains("/*COLORS*/"));
        assert_eq!(quote("a\"</script>\n"), "\"a\\u0022\\u003c/script\\u003e\\n\"");
    }
}
