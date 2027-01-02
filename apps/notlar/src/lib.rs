//! Notlar: OneNote'un Lumia'daki sade hali. Yazı, yapılacak ve madde satırları; renk, sabitleme, arama.
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const DOTS: u32 = 1;
const ADD: u32 = 2;
const FIND: u32 = 3;
const PIN: u32 = 4;
const SHARE: u32 = 5;
const DELETE: u32 = 6;
const COPY: u32 = 7;
const LINE: u32 = 8;
const TODO: u32 = 9;
const BULLET: u32 = 10;
const TITLE: u32 = 11;
const CLEAR: u32 = 12;
const SORT: u32 = 13;
const RESTORE: u32 = 14;
const COLOR: u32 = 20;
const NOTE: u32 = 1000;
const BOX: u32 = 2000;
const TEXT: u32 = 3000;
const ASK_TITLE: u32 = 1;
const ASK_FIND: u32 = 2;
const ASK_NEW: u32 = 3;
const ASK_LINE: u32 = 100;
const MAX: usize = 400;
const PAPER: [u32; 6] = [0x80397b, 0x0a64a4, 0x2d7d46, 0xb8560f, 0xa4262c, 0x4a5459];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Todo(bool),
    Bullet,
}
#[derive(Clone)]
struct Note {
    title: String,
    color: usize,
    pin: bool,
    /// Son değişiklik (ms)
    at: f64,
    lines: Vec<(Kind, String)>,
}
struct Notes {
    all: Vec<Note>,
    open: Option<usize>,
    bar: Bar,
    scroll: Scroll,
    find: String,
    /// Yeni satırın türü
    kind: Kind,
    /// Son silinen, geri almak için
    gone: Option<Note>,
    by_name: bool,
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ").trim().to_string()
}
impl Note {
    fn write(&self) -> String {
        let mut s = format!("N\t{}\t{}\t{}\t{}\n", self.color, self.pin as u8, self.at, clean(&self.title));
        for (k, t) in &self.lines {
            let c = match k {
                Kind::Text => '-',
                Kind::Todo(false) => 'o',
                Kind::Todo(true) => 'x',
                Kind::Bullet => '*',
            };
            s += &format!("{c}\t{}\n", clean(t));
        }
        s
    }
    fn plain(&self) -> String {
        let mut s = format!("{}\n\n", self.name());
        for (k, t) in &self.lines {
            s += match k {
                Kind::Text => "",
                Kind::Todo(false) => "[ ] ",
                Kind::Todo(true) => "[x] ",
                Kind::Bullet => "• ",
            };
            s += t;
            s += "\n";
        }
        s
    }
    fn name(&self) -> &str {
        if !self.title.is_empty() {
            return &self.title;
        }
        self.lines.first().map_or(lang("adsız not", "untitled note"), |l| &l.1)
    }
    fn has(&self, q: &str) -> bool {
        self.title.to_lowercase().contains(q) || self.lines.iter().any(|l| l.1.to_lowercase().contains(q))
    }
}
fn read(s: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    for l in s.lines() {
        let Some((k, rest)) = l.split_once('\t') else { continue };
        if k == "N" {
            let p: Vec<&str> = rest.splitn(4, '\t').collect();
            if let [c, pin, at, title] = p[..] {
                v.push(Note { title: title.into(), color: c.parse::<usize>().unwrap_or(0) % PAPER.len(), pin: pin == "1", at: at.parse().unwrap_or(0.0), lines: vec![] });
            }
        } else if let Some(n) = v.last_mut() {
            let k = match k {
                "o" => Kind::Todo(false),
                "x" => Kind::Todo(true),
                "*" => Kind::Bullet,
                _ => Kind::Text,
            };
            n.lines.push((k, rest.into()));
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
    fn save(&self) {
        let s: String = self.all.iter().map(Note::write).collect();
        if s.len() > 230_000 {
            toast(lang("Notlar çok büyüdü, son değişiklik kaydedilemedi", "Notes are too large, the last change was not saved"));
        } else {
            store("not", &s);
        }
        store("ayar", if self.by_name { "1" } else { "0" });
    }
    fn touch_note(&mut self) {
        if let Some(n) = self.open.and_then(|i| self.all.get_mut(i)) {
            n.at = epoch();
        }
        self.save();
    }
    /// Boş bırakılan not saklanmaz.
    fn leave(&mut self) {
        if let Some(i) = self.open.take() {
            if self.all.get(i).is_some_and(|n| n.title.is_empty() && n.lines.is_empty()) {
                self.all.remove(i);
                self.save();
            }
        }
        self.scroll.top();
    }
    fn order(&self) -> Vec<usize> {
        let q = self.find.to_lowercase();
        let mut v: Vec<usize> = (0..self.all.len()).filter(|i| q.is_empty() || self.all[*i].has(&q)).collect();
        v.sort_by(|a, b| {
            let (x, y) = (&self.all[*a], &self.all[*b]);
            y.pin.cmp(&x.pin).then(if self.by_name { x.name().to_lowercase().cmp(&y.name().to_lowercase()) } else { y.at.total_cmp(&x.at) })
        });
        v
    }
    fn list(&mut self, ui: &mut Ui) {
        let app = lang("NOTLAR", "NOTES");
        let y = ui.top + wp::title(ui, app, if self.find.is_empty() { lang("notlarım", "my notes") } else { &self.find }, ui.top);
        let low = ui.h - ui.bottom - BAR;
        let r = Rect::new(0.0, y, ui.w, low - y);
        ui.clip(r);
        let y0 = y - self.scroll.step();
        let (m, g) = (19.0, 10.0);
        let w = (ui.w - 2.0 * m - g) / 2.0;
        // İki sütun: her not kısa olan sütuna girer.
        let mut col = [y0, y0];
        for i in self.order() {
            let n = self.all[i].clone();
            let k = (col[1] < col[0]) as usize;
            let rows = n.lines.iter().skip(n.title.is_empty() as usize).take(4).count() as f32;
            let h = 74.0 + rows * 20.0;
            let q = Rect::new(m + k as f32 * (w + g), col[k], w, h);
            col[k] += h + g;
            if q.y > low || q.y + q.h < r.y {
                continue;
            }
            let down = ui.hit(q, NOTE + i as u32);
            let c = rgb(PAPER[n.color]);
            ui.tile(q, 12.0, if down { mix(c, WHITE, 0.25) } else { c });
            ui.text(n.name(), q.x + 11.0, q.y + 30.0, 20.0, false, WHITE, w - 36.0);
            if n.pin {
                ui.icon("keep", q.x + w - 27.0, q.y + 24.0, 16.0, WHITE);
            }
            for (j, l) in n.lines.iter().skip(n.title.is_empty() as usize).take(4).enumerate() {
                let ly = q.y + 54.0 + j as f32 * 20.0;
                let x = match l.0 {
                    Kind::Text => q.x + 11.0,
                    Kind::Bullet => {
                        ui.disc(q.x + 15.0, ly - 5.0, 2.2, WHITE);
                        q.x + 25.0
                    }
                    Kind::Todo(on) => {
                        ui.icon(if on { "check_box" } else { "check_box_outline_blank" }, q.x + 18.0, ly - 5.0, 15.0, WHITE);
                        q.x + 30.0
                    }
                };
                ui.text(&l.1, x, ly, 14.0, false, fade(WHITE, if l.0 == Kind::Todo(true) { 0.55 } else { 0.92 }), q.x + w - 10.0 - x);
            }
            ui.text(&ago(n.at), q.x + 11.0, q.y + h - 10.0, 12.0, false, fade(WHITE, 0.7), w - 20.0);
        }
        let end = col[0].max(col[1]);
        if end == y0 {
            ui.para(if self.find.is_empty() { lang("Artıya dokun, ilk notunu yaz. Notların yalnız bu telefonda durur.", "Tap plus to write your first note. Notes stay only on this phone.") } else { lang("Bu sözü içeren not yok.", "No note contains that.") }, m, y0 + 26.0, 18.0, ui.dim, ui.w - 2.0 * m, 3);
        }
        self.scroll.max = (end + self.scroll.y - low + 10.0).max(0.0);
        ui.unclip();
        let sort = if self.by_name { lang("ada göre", "by name") } else { lang("son değişen", "last changed") };
        let mut rows = vec![(lang("sırala", "sort"), sort, SORT)];
        if self.gone.is_some() {
            rows.push((lang("son silineni geri al", "restore last deleted"), "", RESTORE));
        }
        let low = self.bar.draw(ui, &rows, DOTS);
        wp::round(ui, ui.w / 2.0 - 34.0, low + BAR / 2.0, "add", ADD, true);
        wp::round(ui, ui.w / 2.0 + 34.0, low + BAR / 2.0, if self.find.is_empty() { "search" } else { "close" }, if self.find.is_empty() { FIND } else { CLEAR }, true);
    }
    fn note(&mut self, ui: &mut Ui, i: usize) {
        let n = self.all[i].clone();
        let c = rgb(PAPER[n.color]);
        ui.fill(Rect::new(0.0, 0.0, 7.0, ui.h), c);
        ui.text(lang("NOTLAR", "NOTES"), 24.0, ui.top + 27.0, 14.0, true, ui.fg, 200.0);
        let y = ui.top + 98.0;
        ui.hit(Rect::new(0.0, ui.top + 34.0, ui.w, 60.0), TITLE);
        let mut z = 46.0;
        while z > 26.0 && ui.measure(&n.title, z, false) > ui.w - 44.0 {
            z -= 2.0;
        }
        let (t, ink) = if n.title.is_empty() { (lang("başlık yaz", "add a title"), ui.dim) } else { (n.title.as_str(), ui.fg) };
        ui.text(t, 22.0, ui.top + 77.0, z, false, ink, ui.w - 40.0);
        let low = ui.h - ui.bottom - BAR;
        let r = Rect::new(0.0, y, ui.w, low - y);
        ui.clip(r);
        let mut y = y - self.scroll.step();
        // Renkler
        for (k, p) in PAPER.iter().enumerate() {
            let q = Rect::new(24.0 + k as f32 * 34.0, y + 2.0, 24.0, 24.0);
            ui.fill(q, rgb(*p));
            if k == n.color {
                ui.frame(Rect::new(q.x - 3.0, q.y - 3.0, 30.0, 30.0), 2.0, ui.fg);
            }
            ui.hit(Rect::new(q.x - 5.0, y - 6.0, 34.0, 40.0), COLOR + k as u32);
        }
        let done = n.lines.iter().filter(|l| l.0 == Kind::Todo(true)).count();
        let all = n.lines.iter().filter(|l| matches!(l.0, Kind::Todo(_))).count();
        if all > 0 {
            let s = format!("{done} / {all}");
            let w = ui.measure(&s, 16.0, true);
            ui.text(&s, ui.w - 24.0 - w, y + 20.0, 16.0, true, if done == all { ui.accent } else { ui.dim }, 100.0);
        }
        y += 42.0;
        for (k, (kind, s)) in n.lines.iter().enumerate() {
            let x = if *kind == Kind::Text { 24.0 } else { 62.0 };
            let old = *kind == Kind::Todo(true);
            let rows = ui.para(s, x, y + 24.0, 19.0, if old { ui.dim } else { ui.fg }, ui.w - x - 20.0, 40) as f32;
            let h = rows.max(1.0) * 24.4 + 14.0;
            ui.hit(Rect::new(x - 8.0, y, ui.w - x + 8.0, h), TEXT + k as u32);
            match kind {
                Kind::Todo(on) => {
                    ui.icon(if *on { "check_box" } else { "check_box_outline_blank" }, 38.0, y + 18.0, 27.0, if *on { ui.accent } else { ui.fg });
                    ui.hit(Rect::new(14.0, y, 46.0, h), BOX + k as u32);
                }
                Kind::Bullet => ui.disc(42.0, y + 18.0, 3.2, ui.fg),
                Kind::Text => {}
            }
            y += h;
        }
        if n.lines.is_empty() {
            ui.para(lang("Aşağıdan yazı, yapılacak ya da madde ekle. Düzeltmek için satıra dokun, silmek için içini boşalt.", "Add text, a to-do or a bullet below. Tap a line to change it, empty it to delete."), 24.0, y + 22.0, 16.0, ui.dim, ui.w - 48.0, 4);
        }
        self.scroll.max = (y + self.scroll.y - low + 30.0).max(0.0);
        ui.unclip();
        let rows = [
            (if n.pin { lang("sabitlemeyi kaldır", "unpin") } else { lang("üste sabitle", "pin to top") }, "", PIN), (lang("paylaş", "share"), "", SHARE),
            (lang("kopyala", "copy"), "", COPY), (lang("notu sil", "delete note"), "", DELETE),
        ];
        let low = self.bar.draw(ui, &rows, DOTS);
        for (k, (icon, id)) in [("edit", LINE), ("check_box", TODO), ("view_list", BULLET)].into_iter().enumerate() {
            wp::round(ui, ui.w / 2.0 + (k as f32 - 1.0) * 64.0, low + BAR / 2.0, icon, id, true);
        }
    }
}
impl App for Notes {
    fn new() -> Notes {
        Notes { all: read(&load("not").unwrap_or_default()), open: None, bar: Bar::default(), scroll: Scroll::default(), find: String::new(), kind: Kind::Text, gone: None, by_name: load("ayar").as_deref() == Some("1") }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        match self.open.filter(|i| *i < self.all.len()) {
            Some(i) => self.note(ui, i),
            None => self.list(ui),
        }
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if !self.bar.touch(k, dy) {
            self.scroll.touch(k, dy);
        }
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
        let cur = self.open.filter(|i| *i < self.all.len());
        match id {
            ADD if self.all.len() < 500 => {
                self.all.push(Note { title: String::new(), color: self.all.len() % PAPER.len(), pin: false, at: epoch(), lines: vec![] });
                self.open = Some(self.all.len() - 1);
                self.scroll.top();
                ask(ASK_TITLE, false, "", lang("Başlık", "Title"));
            }
            FIND => ask(ASK_FIND, false, "", lang("Notlarda ara", "Search notes")),
            CLEAR => self.find.clear(),
            SORT => {
                self.by_name = !self.by_name;
                self.save();
            }
            RESTORE => {
                if let Some(n) = self.gone.take() {
                    self.all.push(n);
                    self.save();
                }
            }
            NOTE..BOX => {
                self.open = Some((id - NOTE) as usize);
                self.scroll.top();
            }
            _ => {
                let Some(i) = cur else { return };
                match id {
                    TITLE => ask(ASK_TITLE, false, &self.all[i].title, lang("Başlık", "Title")),
                    LINE | TODO | BULLET => {
                        self.kind = match id {
                            LINE => Kind::Text,
                            TODO => Kind::Todo(false),
                            _ => Kind::Bullet,
                        };
                        if self.all[i].lines.len() < MAX {
                            ask_long(ASK_NEW, "", match id {
                                TODO => lang("Yapılacak", "To-do"),
                                BULLET => lang("Madde", "Bullet"),
                                _ => lang("Yazı", "Text"),
                            });
                        }
                    }
                    PIN => {
                        self.all[i].pin = !self.all[i].pin;
                        self.save();
                    }
                    SHARE => share(&self.all[i].plain()),
                    COPY => copy(&self.all[i].plain()),
                    DELETE => {
                        self.gone = Some(self.all.remove(i));
                        self.open = None;
                        self.scroll.top();
                        self.save();
                        toast(lang("Silindi. Üç noktadan geri alabilirsin.", "Deleted. You can restore it from the menu."));
                    }
                    TEXT.. => {
                        if let Some(l) = self.all[i].lines.get((id - TEXT) as usize) {
                            ask_long(ASK_LINE + id - TEXT, &l.1, lang("Satırı düzenle", "Edit line"));
                        }
                    }
                    BOX.. => {
                        if let Some((Kind::Todo(on), _)) = self.all[i].lines.get_mut((id - BOX) as usize) {
                            *on = !*on;
                            haptic();
                            self.touch_note();
                        }
                    }
                    COLOR.. => {
                        self.all[i].color = ((id - COLOR) as usize).min(PAPER.len() - 1);
                        self.save();
                    }
                    _ => {}
                }
            }
        }
    }
    fn text(&mut self, id: u32, s: String) {
        let s = clean(&s);
        if id == ASK_FIND {
            self.find = s;
            self.scroll.top();
            return;
        }
        let Some(n) = self.open.and_then(|i| self.all.get_mut(i)) else { return };
        match id {
            ASK_TITLE => n.title = s.chars().take(80).collect(),
            ASK_NEW => {
                if s.is_empty() {
                    return;
                }
                n.lines.push((self.kind, s));
                // Liste yazarken sıradaki madde hemen sorulur.
                if self.kind != Kind::Text {
                    ask_long(ASK_NEW, "", lang("Sıradaki (bitince boş bırak)", "Next one (leave empty to finish)"));
                }
            }
            _ => {
                let k = (id - ASK_LINE) as usize;
                if k < n.lines.len() {
                    if s.is_empty() {
                        n.lines.remove(k);
                    } else {
                        n.lines[k].1 = s;
                    }
                }
            }
        }
        self.touch_note();
    }
    fn back(&mut self) -> bool {
        if self.bar.close() {
            return true;
        }
        if self.open.is_some() {
            self.leave();
            return true;
        }
        let had = !self.find.is_empty();
        self.find.clear();
        had
    }
}
karo_kit::app!(Notes);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_notes() {
        let n = Note { title: "Alış\tveriş".into(), color: 2, pin: true, at: 5.0, lines: vec![(Kind::Todo(true), "süt".into()), (Kind::Bullet, "a\nb".into()), (Kind::Text, "N".into())] };
        let v = read(&format!("{}bozuk\n{}", n.write(), n.write()));
        assert_eq!((v.len(), v[1].title.as_str(), v[1].pin, v[1].color, v[1].lines.len()), (2, "Alış veriş", true, 2, 3));
        assert!(v[0].lines[0] == (Kind::Todo(true), "süt".into()) && v[0].lines[1].1 == "a b");
    }
}
