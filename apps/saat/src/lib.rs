//! Saat: alarmlar, dünya saatleri, kronometre ve geri sayımlar. Alarmı WinKaroid kendisi çalar; telefon uyurken,
//! kilitliyken ve yeniden başladıktan sonra da.
mod zones;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;
use zones::{local, CITIES};

const DOTS: u32 = 1;
const GO: u32 = 2;
const LAP: u32 = 3;
const ADD: u32 = 4;
const SAVE: u32 = 5;
const TONE: u32 = 6;
const NAME: u32 = 7;
const FORMAT: u32 = 8;
const BUZZ: u32 = 9;
const ALLOW: u32 = 20;
const DEL: u32 = 21;
const TAB: u32 = 10;
const QUICK: u32 = 30;
const DROP: u32 = 100;
const PICK: u32 = 200;
const DAY: u32 = 40;
const ROW: u32 = 300;
const FLIP: u32 = 400;
const STOP: u32 = 500;
const PAUSE: u32 = 600;
const MAX: usize = 30;
/// Tam ekran ve vaktinde çalmak için gerekenler
const NEED: [u32; 4] = [need::NOTIFY, need::OVERLAY, need::EXACT, need::FULL];

#[derive(Clone, Debug, PartialEq)]
struct Alarm {
    id: u32,
    on: bool,
    h: u32,
    m: u32,
    /// 1: pazartesi … 64: pazar; 0: bir kez
    days: u32,
    at: f64,
    name: String,
    tone: String,
    tone_name: String,
    buzz: bool,
}
impl Alarm {
    fn line(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t0\t{}\n", self.id, self.on as u8, self.h, self.m, self.days, self.at, self.name, self.tone, self.buzz as u8, self.tone_name)
    }
    fn read(l: &str) -> Option<Alarm> {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 11 {
            return None;
        }
        Some(Alarm { id: p[0].parse().ok()?, on: p[1] == "1", h: p[2].parse().ok()?, m: p[3].parse().ok()?, days: p[4].parse().ok()?, at: p[5].parse().ok()?, name: p[6].into(), tone: p[7].into(), buzz: p[8] == "1", tone_name: p[10].into() })
    }
    fn when(&self) -> String {
        let names = [lang("pzt", "mon"), lang("sal", "tue"), lang("çar", "wed"), lang("per", "thu"), lang("cum", "fri"), lang("cmt", "sat"), lang("paz", "sun")];
        match self.days {
            0 => lang("bir kez", "once").into(),
            127 => lang("her gün", "every day").into(),
            31 => lang("hafta içi", "weekdays").into(),
            96 => lang("hafta sonu", "weekends").into(),
            d => (0..7).filter(|i| d >> i & 1 == 1).map(|i| names[i as usize]).collect::<Vec<_>>().join(" "),
        }
    }
}
/// Geri sayım; duraklatıldıysa `end` 0, kalanı `left`
#[derive(Clone, Debug, PartialEq)]
struct Count {
    id: u32,
    long: f64,
    end: f64,
    left: f64,
}
/// Şu andan saat `h:m`'ye kadar dakika; 1..=1440
fn until(now: i32, h: u32, m: u32) -> i32 {
    let d = (h as i32 * 60 + m as i32 - now).rem_euclid(1440);
    if d == 0 { 1440 } else { d }
}

struct Clock {
    tab: usize,
    bar: Bar,
    scroll: Scroll,
    /// Saat ve dakika tekerleri; alarm için
    wheel: [f32; 2],
    /// Geri sayım: saat, dakika, saniye
    span: [f32; 3],
    grip: Option<usize>,
    spin: [f32; 5],
    alarms: Vec<Alarm>,
    /// Düzenlenen alarm; kimliği 0 ise yeni
    edit: Option<Alarm>,
    counts: Vec<Count>,
    cities: Vec<usize>,
    choose: bool,
    half: bool,
    // Kronometre (epoch ms; kapansa da sürer)
    from: f64,
    gone: f64,
    laps: Vec<f64>,
    /// Tekerlerin ekrandaki yeri
    area: (f32, f32, f32, usize),
    side: wp::Swipe,
}
fn dur(ms: f64, cents: bool) -> String {
    let t = ms.max(0.0) as u64;
    let (h, m, s) = (t / 3_600_000, t / 60_000 % 60, t / 1000 % 60);
    let mut o = if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") };
    if cents {
        o += &format!("{}{:02}", if cfg!(test) { "," } else { lang(",", ".") }, t / 10 % 100);
    }
    o
}
impl Clock {
    fn save(&self) {
        store("sehir", &self.cities.iter().map(|c| CITIES[*c].1).collect::<Vec<_>>().join(";"));
        store("ayar", &format!("{} {} {} {} 0 0 {} {}", self.tab, self.half as u8, self.from, self.gone, self.wheel[0], self.wheel[1]));
        store("tur", &self.laps.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" "));
    }
    /// Alarmları saklar ve WinKaroid'e kurdurur.
    fn arm(&self) {
        let s: String = self.alarms.iter().map(Alarm::line).collect();
        store("alarm", &s);
        store("sayim", &self.counts.iter().map(|c| format!("{} {} {} {}", c.id, c.long, c.end, c.left)).collect::<Vec<_>>().join("\n"));
        let t: String = self.counts.iter().filter(|c| c.end > 0.0).map(|c| format!("{}\t1\t0\t0\t0\t{}\t{}\t\t1\t1\n", 1000 + c.id, c.end, dur(c.long, false))).collect();
        alarms(&(s + &t));
    }
    fn fresh(&self) -> u32 {
        self.alarms.iter().map(|a| a.id).chain(self.counts.iter().map(|c| c.id)).max().unwrap_or(0) + 1
    }
    fn next_at(a: &mut Alarm) {
        let now = (hour() * 60.0).floor() as i32;
        a.at = (epoch() / 60_000.0).floor() * 60_000.0 + until(now, a.h, a.m) as f64 * 60_000.0;
    }
    fn wait(min: i32) -> String {
        let (h, m) = (min / 60, min % 60);
        let mut v = vec![];
        if h > 0 {
            v.push(format!("{h} {}", lang("saat", "h")));
        }
        if m > 0 || h == 0 {
            v.push(format!("{m} {}", lang("dakika", "min")));
        }
        format!("{} {}", v.join(" "), lang("sonra", "from now"))
    }
    fn missing() -> Option<u32> {
        NEED.into_iter().find(|b| !allowed(*b))
    }
    fn time(&self, h: u32, m: u32) -> String {
        if self.half { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { lang("öö", "am") } else { lang("ös", "pm") }) } else { format!("{h:02}:{m:02}") }
    }
    /// Lumia'nın sayı tekerleri: ortadaki seçili, üstü ve altı soluk
    fn wheels(&mut self, ui: &mut Ui, y: f32, h: f32, n: &[(f32, &str)], base: usize) {
        let g = 8.0;
        let w = ((ui.w - 38.0 - g * (n.len() - 1) as f32) / n.len() as f32).min(118.0);
        let x0 = (ui.w - w * n.len() as f32 - g * (n.len() - 1) as f32) / 2.0;
        let cell = 78.0;
        self.area = (x0, w + g, y, base);
        for (k, (max, name)) in n.iter().enumerate() {
            let x = x0 + k as f32 * (w + g);
            let v = if base == 0 { self.wheel[k] } else { self.span[k] };
            // Bırakılan teker en yakın sayıya oturur.
            let slot = base + k;
            if self.grip != Some(slot) {
                let sp = self.spin[slot];
                let mut v2 = v + sp * 0.016;
                self.spin[slot] *= 0.94;
                if self.spin[slot].abs() < 1.2 {
                    self.spin[slot] = 0.0;
                    let to = v2.round();
                    v2 += (to - v2) * 0.28;
                    if (to - v2).abs() < 0.004 {
                        v2 = to;
                    }
                }
                let v2 = v2.rem_euclid(*max);
                if v2 != v {
                    wake(0.0);
                }
                if base == 0 { self.wheel[k] = v2 } else { self.span[k] = v2 }
            }
            let v = if base == 0 { self.wheel[k] } else { self.span[k] };
            let r = Rect::new(x, y, w, h);
            ui.clip(r);
            let mid = y + h / 2.0;
            ui.fill(Rect::new(x, mid - cell / 2.0 + 3.0, w, cell - 6.0), ui.accent);
            for d in -3..=3 {
                let i = v.round() as i32 + d;
                let cy = mid + (i as f32 - v) * cell;
                let near = (1.0 - ((cy - mid).abs() / cell)).clamp(0.0, 1.0);
                let n = i.rem_euclid(*max as i32);
                let q = Rect::new(x, cy - cell / 2.0 + 3.0, w, cell - 6.0);
                if near < 0.5 {
                    ui.frame(q, 1.6, fade(ui.fg, 0.25));
                }
                ui.text(&format!("{n:02}"), x + 9.0, cy + 15.0, 44.0, false, if near > 0.5 { WHITE } else { fade(ui.fg, 0.4) }, w);
                if near > 0.6 {
                    ui.text(name, x + 62.0, cy + 15.0, 14.0, false, WHITE, w - 62.0);
                }
            }
            ui.unclip();
        }
    }
    fn alarm_page(&mut self, ui: &mut Ui, r: Rect) {
        ui.clip(r);
        let mut y = r.y - self.scroll.step();
        if Self::missing().is_some() {
            let q = Rect::new(19.0, y, ui.w - 38.0, 74.0);
            let down = ui.hit(q, ALLOW);
            ui.fill(q, if down { ui.accent } else { rgb(0xa4262c) });
            ui.icon("info", q.x + 26.0, q.cy(), 26.0, WHITE);
            ui.text(lang("Alarm için izin gerekiyor", "Alarms need permission"), q.x + 52.0, q.y + 30.0, 18.0, true, WHITE, q.w - 60.0);
            ui.text(lang("Dokun, çıkan pencerede izin ver", "Tap and allow it in the next window"), q.x + 52.0, q.y + 54.0, 15.0, false, WHITE, q.w - 60.0);
            y += 86.0;
        }
        let now = epoch();
        let mut v: Vec<usize> = (0..self.alarms.len()).collect();
        v.sort_by_key(|i| (self.alarms[*i].h, self.alarms[*i].m));
        for i in v {
            let a = self.alarms[i].clone();
            let on = a.on && (a.days > 0 || a.at > now);
            let q = Rect::new(0.0, y, ui.w, 92.0);
            y += 92.0;
            if q.y > r.y + r.h || q.y + q.h < r.y {
                continue;
            }
            if ui.hit(q, ROW + i as u32) {
                ui.fill(q, fade(ui.fg, 0.1));
            }
            let c = if on { ui.fg } else { ui.dim };
            ui.text(&self.time(a.h, a.m), 18.0, q.y + 46.0, 46.0, false, c, ui.w - 110.0);
            let mut s = a.when();
            if !a.name.is_empty() {
                s = format!("{}, {s}", a.name);
            }
            if on && a.days == 0 {
                s = format!("{s}, {}", Self::wait(((a.at - now) / 60_000.0).ceil() as i32));
            }
            ui.text(&s, 20.0, q.y + 72.0, 16.0, false, if on { ui.accent } else { ui.dim }, ui.w - 110.0);
            let b = Rect::new(ui.w - 74.0, q.y + 26.0, 54.0, 24.0);
            ui.hit(Rect::new(ui.w - 92.0, q.y, 92.0, 92.0), FLIP + i as u32);
            ui.frame(b, 1.9, if on { ui.accent } else { ui.dim });
            if on {
                ui.fill(Rect::new(b.x + 4.0, b.y + 4.0, b.w - 8.0, b.h - 8.0), ui.accent);
            }
            ui.fill(Rect::new(if on { b.x + b.w - 11.0 } else { b.x - 1.0 }, b.y - 3.0, 12.0, b.h + 6.0), ui.fg);
        }
        if self.alarms.is_empty() {
            ui.para(lang("Henüz alarm yok. Artıya dokun, saatini seç. Telefon kilitliyken de çalar.", "No alarms yet. Tap plus and pick a time. It rings even when the phone is locked."), 19.0, y + 26.0, 19.0, ui.dim, ui.w - 38.0, 4);
        } else {
            wake(60.0 - (epoch() / 1000.0 % 60.0) as f32);
        }
        self.scroll.max = (y + self.scroll.y - r.y - r.h + 10.0).max(0.0);
        ui.unclip();
    }
    /// Alarm düzenleme sayfası
    fn editor(&mut self, ui: &mut Ui) {
        let Some(a) = self.edit.clone() else { return };
        let y = ui.top + wp::title(ui, lang("SAAT", "CLOCK"), if a.id == 0 { lang("yeni alarm", "new alarm") } else { lang("alarm", "alarm") }, ui.top);
        let low = ui.h - ui.bottom - BAR;
        let h = (low - y - 322.0).clamp(130.0, 290.0);
        self.wheels(ui, y + 4.0, h, &[(24.0, lang("saat", "hour")), (60.0, lang("dakika", "min"))], 0);
        let (ah, am) = (self.wheel[0].round() as u32 % 24, self.wheel[1].round() as u32 % 60);
        let mut y = y + h + 28.0;
        ui.center(&Self::wait(until((hour() * 60.0) as i32, ah, am)), ui.w / 2.0, y, 16.0, false, ui.dim, ui.w);
        y += 14.0;
        // Günler
        let names = [lang("Pt", "Mo"), lang("Sa", "Tu"), lang("Ça", "We"), lang("Pe", "Th"), lang("Cu", "Fr"), lang("Ct", "Sa"), lang("Pz", "Su")];
        let w = (ui.w - 38.0 - 36.0) / 7.0;
        for (i, n) in names.iter().enumerate() {
            let q = Rect::new(19.0 + i as f32 * (w + 6.0), y, w, 42.0);
            ui.hit(q, DAY + i as u32);
            let on = a.days >> i & 1 == 1;
            if on {
                ui.fill(q, ui.accent);
            } else {
                ui.frame(q, 1.4, fade(ui.fg, 0.35));
            }
            ui.center(n, q.cx(), q.cy() + 6.0, 16.0, on, if on { WHITE } else { ui.fg }, w);
        }
        y += 50.0;
        let row = |ui: &mut Ui, y: f32, icon: &str, s: &str, note: &str, id: u32| {
            let q = Rect::new(0.0, y, ui.w, 54.0);
            if ui.hit(q, id) {
                ui.fill(q, fade(ui.fg, 0.1));
            }
            ui.icon(icon, 34.0, y + 27.0, 24.0, ui.accent);
            ui.text(s, 58.0, y + 24.0, 18.0, false, ui.fg, ui.w - 76.0);
            ui.text(note, 58.0, y + 44.0, 14.0, false, ui.dim, ui.w - 76.0);
        };
        row(ui, y, "edit", lang("Ad", "Name"), if a.name.is_empty() { lang("boş", "none") } else { &a.name }, NAME);
        let tone = match a.tone.as_str() {
            "" => lang("telefonun alarm sesi", "phone's alarm sound"),
            "-" => lang("sessiz", "silent"),
            _ => &a.tone_name,
        };
        row(ui, y + 54.0, "music_note", lang("Ses", "Sound"), tone, TONE);
        wp::toggle(ui, y + 110.0, "notifications", lang("Titreşim", "Vibration"), "", a.buzz, BUZZ);
        let low = self.bar.draw(ui, &[], 0);
        ui.fill(Rect::new(ui.w - 56.0, low, 56.0, BAR), wp::chrome(ui));
        wp::round(ui, ui.w / 2.0 - if a.id > 0 { 34.0 } else { 0.0 }, low + BAR / 2.0, "check", SAVE, true);
        if a.id > 0 {
            wp::round(ui, ui.w / 2.0 + 34.0, low + BAR / 2.0, "delete", DEL, true);
        }
        WIDTH.with(|w| w.set(h));
    }
    fn world(&mut self, ui: &mut Ui, r: Rect) {
        ui.clip(r);
        let y0 = r.y - self.scroll.step();
        let here = (hour() * 60.0) as i64;
        let t = epoch();
        let list = self.cities.clone();
        for (i, c) in list.iter().enumerate() {
            let q = Rect::new(0.0, y0 + i as f32 * 92.0, ui.w, 92.0);
            if q.y > r.y + r.h || q.y + q.h < r.y {
                continue;
            }
            let m = local(*c, t);
            let day = m.rem_euclid(1440);
            // Yerel güne göre dün, bugün, yarın
            let diff = {
                let utc = (t / 60_000.0) as i64;
                let off = (here - utc.rem_euclid(1440) + 720).rem_euclid(1440) - 720;
                m - (utc + off)
            };
            let (h, mi) = ((day / 60) as u32, (day % 60) as u32);
            let night = !(6..20).contains(&h);
            let (x, y, z) = (53.0, q.y + 44.0, 32.0);
            ui.disc(x, y, z, if night { rgb(0x1d2a4d) } else { rgb(0xf2f2f2) });
            let ink = if night { WHITE } else { rgb(0x222222) };
            for k in 0..12 {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                ui.disc(x + a.sin() * z * 0.83, y - a.cos() * z * 0.83, if k % 3 == 0 { 1.8 } else { 1.0 }, ink);
            }
            let (ha, ma) = ((day as f32 / 720.0) * std::f32::consts::TAU, (mi as f32 / 60.0) * std::f32::consts::TAU);
            ui.line((x, y), (x + ha.sin() * z * 0.48, y - ha.cos() * z * 0.48), 3.0, ink);
            ui.line((x, y), (x + ma.sin() * z * 0.72, y - ma.cos() * z * 0.72), 2.0, ui.accent);
            ui.text(lang(CITIES[*c].0, CITIES[*c].1), 102.0, q.y + 38.0, 24.0, false, ui.fg, ui.w - 260.0);
            let (dh, dm) = (diff.abs() / 60, diff.abs() % 60);
            let gap = if dm > 0 { format!("{dh}:{dm:02}") } else { dh.to_string() };
            let day_name = if (m.div_euclid(1440)) > ((m - diff).div_euclid(1440)) { lang("yarın", "tomorrow") } else if m.div_euclid(1440) < (m - diff).div_euclid(1440) { lang("dün", "yesterday") } else { lang("bugün", "today") };
            let s = if diff == 0 { format!("{day_name}, {}", lang("aynı saat", "same time")) } else { format!("{day_name}, {gap} {}", if diff > 0 { lang("saat ileri", "h ahead") } else { lang("saat geri", "h behind") }) };
            ui.text(&s, 102.0, q.y + 60.0, 14.5, false, ui.dim, ui.w - 130.0);
            let s = self.time(h, mi);
            let w = ui.measure(&s, 34.0, false);
            ui.text(&s, ui.w - 58.0 - w, q.y + 42.0, 34.0, false, ui.fg, 180.0);
            ui.icon("close", ui.w - 26.0, q.y + 32.0, 19.0, ui.dim);
            ui.hit(Rect::new(ui.w - 52.0, q.y, 52.0, 70.0), DROP + i as u32);
        }
        if list.is_empty() {
            ui.para(lang("Artıya dokunup şehir ekle.", "Tap plus to add a city."), 19.0, r.y + 26.0, 18.0, ui.dim, ui.w - 38.0, 2);
        }
        self.scroll.max = (list.len() as f32 * 92.0 - r.h).max(0.0);
        ui.unclip();
        wake(60.0 - (epoch() / 1000.0 % 60.0) as f32);
    }
    fn elapsed(&self) -> f64 {
        self.gone + if self.from > 0.0 { epoch() - self.from } else { 0.0 }
    }
    fn watch(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.elapsed();
        if self.from > 0.0 {
            wake(0.03);
        }
        ui.center(&dur(t, true), ui.w / 2.0, r.y + 82.0, if t > 3_600_000.0 { 56.0 } else { 74.0 }, false, ui.fg, ui.w);
        let last = self.laps.last().copied().unwrap_or(0.0);
        if !self.laps.is_empty() {
            ui.center(&dur(t - last, true), ui.w / 2.0, r.y + 118.0, 26.0, false, ui.accent, ui.w);
        }
        let w = (ui.w - 46.0) / 2.0;
        let y = r.y + 140.0;
        let on = self.from > 0.0;
        ui.button(Rect::new(19.0, y, w, 50.0), if on { lang("durdur", "stop") } else { lang("başlat", "start") }, GO);
        ui.button(Rect::new(27.0 + w, y, w, 50.0), if on { lang("tur", "lap") } else { lang("sıfırla", "reset") }, LAP);
        let r = Rect::new(0.0, y + 66.0, ui.w, r.y + r.h - y - 66.0);
        ui.clip(r);
        let y0 = r.y - self.scroll.step();
        let n = self.laps.len();
        let part = |i: usize| self.laps[i] - if i > 0 { self.laps[i - 1] } else { 0.0 };
        let best = (0..n).min_by(|a, b| part(*a).total_cmp(&part(*b)));
        for k in 0..n {
            let i = n - 1 - k;
            let y = y0 + k as f32 * 40.0;
            let c = if n > 1 && best == Some(i) { ui.accent } else { ui.fg };
            ui.text(&format!("{}", i + 1), 19.0, y + 27.0, 19.0, false, ui.dim, 50.0);
            ui.text(&dur(part(i), true), 76.0, y + 27.0, 21.0, false, c, 150.0);
            let s = dur(self.laps[i], true);
            let w = ui.measure(&s, 19.0, false);
            ui.text(&s, ui.w - 19.0 - w, y + 27.0, 19.0, false, ui.dim, 150.0);
        }
        self.scroll.max = (n as f32 * 40.0 - r.h).max(0.0);
        ui.unclip();
    }
    fn timer(&mut self, ui: &mut Ui, r: Rect) {
        let now = epoch();
        if self.counts.is_empty() {
            let h = (r.h - 190.0).clamp(150.0, 290.0);
            self.wheels(ui, r.y + 6.0, h, &[(24.0, lang("sa", "h")), (60.0, lang("dk", "min")), (60.0, lang("sn", "sec"))], 2);
            WIDTH.with(|w| w.set(h));
            let y = r.y + h + 20.0;
            let w = (ui.w - 38.0 - 18.0) / 4.0;
            for (i, s) in ["1", "5", "10", "30"].iter().enumerate() {
                let q = Rect::new(19.0 + i as f32 * (w + 6.0), y, w, 42.0);
                let down = ui.hit(q, QUICK + i as u32);
                ui.fill(q, if down { ui.accent } else { fade(ui.fg, 0.12) });
                ui.center(&format!("{s} {}", lang("dk", "min")), q.cx(), q.cy() + 6.0, 16.0, false, ui.fg, w);
            }
            ui.button(Rect::new(19.0, y + 54.0, ui.w - 38.0, 48.0), lang("başlat", "start"), GO);
            return;
        }
        // Birden çok sayım aynı anda yürür.
        ui.clip(r);
        let mut y = r.y - self.scroll.step();
        let v = self.counts.clone();
        let one = v.len() == 1;
        for (i, c) in v.iter().enumerate() {
            let left = if c.end > 0.0 { c.end - now } else { c.left };
            let z = if one { (ui.w * 0.34).min(r.h * 0.32) } else { 52.0 };
            let (x, cy) = if one { (ui.w / 2.0, y + z + 16.0) } else { (19.0 + z, y + z + 8.0) };
            let f = (left / c.long.max(1.0)).clamp(0.0, 1.0) as f32;
            let t = if one { 9.0 } else { 6.0 };
            ui.ring(x, cy, z, t, fade(ui.fg, 0.14));
            let n = (f * 72.0).ceil() as i32;
            let at = |i: i32| {
                let a = (i as f32 / 72.0).min(f) * std::f32::consts::TAU;
                (x + a.sin() * (z - t / 2.0), cy - a.cos() * (z - t / 2.0))
            };
            for i in 0..n {
                ui.line(at(i), at(i + 1), t, ui.accent);
            }
            let s = if left > 0.0 { dur(left + 999.0, false) } else { lang("bitti", "done").into() };
            let (pause, stop) = if one { (Rect::new(19.0, cy + z + 26.0, (ui.w - 46.0) / 2.0, 48.0), Rect::new(ui.w / 2.0 + 4.0, cy + z + 26.0, (ui.w - 46.0) / 2.0, 48.0)) } else { (Rect::new(144.0, y + 62.0, 92.0, 42.0), Rect::new(244.0, y + 62.0, 92.0, 42.0)) };
            if one {
                ui.center(&s, x, cy + 20.0, 54.0, false, ui.fg, z * 2.0);
            } else {
                ui.text(&s, 143.0, y + 44.0, 40.0, false, ui.fg, ui.w - 160.0);
            }
            if left > 0.0 {
                ui.button(pause, if c.end > 0.0 { lang("duraklat", "pause") } else { lang("sürdür", "resume") }, PAUSE + i as u32);
                ui.button(stop, lang("sil", "delete"), STOP + i as u32);
                if c.end > 0.0 {
                    wake(0.25);
                }
            } else {
                ui.button(Rect::new(pause.x, pause.y, stop.x + stop.w - pause.x, pause.h), lang("tamam", "ok"), STOP + i as u32);
            }
            y += if one { 2.0 * z + 100.0 } else { 128.0 };
        }
        self.scroll.max = (y + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
    fn start_count(&mut self, secs: u32) {
        if secs == 0 || self.counts.len() >= 8 {
            return;
        }
        let long = secs as f64 * 1000.0;
        let id = self.fresh();
        self.counts.push(Count { id, long, end: epoch() + long, left: 0.0 });
        self.arm();
        if let Some(b) = Self::missing() {
            permit(b);
        }
    }
}
impl App for Clock {
    fn new() -> Clock {
        let v: Vec<f64> = load("ayar").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: f64| v.get(i).copied().unwrap_or(or);
        let cities = load("sehir").unwrap_or_else(|| "London;New York;Tokyo".into()).split(';').filter_map(|n| CITIES.iter().position(|c| c.1 == n)).collect();
        Clock {
            tab: (at(0, 0.0) as usize).min(3), bar: Bar::default(), scroll: Scroll::default(), wheel: [at(6, 7.0) as f32, at(7, 30.0) as f32], span: [0.0, 5.0, 0.0], grip: None, spin: [0.0; 5], alarms: load("alarm").unwrap_or_default().lines().filter_map(Alarm::read).take(MAX).collect(), edit: None,
            counts: load("sayim").unwrap_or_default().lines().filter_map(|l| {
                let p: Vec<f64> = l.split(' ').filter_map(|x| x.parse().ok()).collect();
                (p.len() == 4).then(|| Count { id: p[0] as u32, long: p[1], end: p[2], left: p[3] })
            }).collect(),
            cities, choose: false,
            half: v.get(1).map_or(half_day(), |h| *h > 0.0), from: at(2, 0.0), gone: at(3, 0.0), laps: load("tur").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect(), area: (0.0, 1.0, 0.0, 0), side: wp::Swipe::default(),
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        let app = lang("SAAT", "CLOCK");
        let low = ui.h - ui.bottom - BAR;
        if self.choose {
            let y = ui.top + wp::title(ui, app, lang("şehir ekle", "add a city"), ui.top);
            let r = Rect::new(0.0, y, ui.w, ui.h - ui.bottom - y);
            ui.clip(r);
            let y0 = y - self.scroll.step();
            for (i, c) in CITIES.iter().enumerate() {
                let q = Rect::new(0.0, y0 + i as f32 * 50.0, ui.w, 50.0);
                if q.y > r.y + r.h || q.y + q.h < r.y {
                    continue;
                }
                if ui.hit(q, PICK + i as u32) {
                    ui.fill(q, fade(ui.fg, 0.12));
                }
                let m = local(i, epoch()).rem_euclid(1440);
                ui.text(lang(c.0, c.1), 19.0, q.y + 33.0, 23.0, false, if self.cities.contains(&i) { ui.accent } else { ui.fg }, ui.w - 130.0);
                let s = self.time((m / 60) as u32, (m % 60) as u32);
                let w = ui.measure(&s, 18.0, false);
                ui.text(&s, ui.w - 19.0 - w, q.y + 32.0, 18.0, false, ui.dim, 110.0);
            }
            self.scroll.max = (CITIES.len() as f32 * 50.0 - r.h).max(0.0);
            ui.unclip();
            return;
        }
        if self.edit.is_some() {
            return self.editor(ui);
        }
        let names = [lang("alarm", "alarms"), lang("dünya", "world"), lang("kronometre", "stopwatch"), lang("geri sayım", "timer")];
        let y = ui.top + wp::pivot(ui, app, &names, self.tab, ui.top, TAB);
        let r = Rect::new(0.0, y, ui.w, low - y);
        match self.tab {
            0 => self.alarm_page(ui, r),
            1 => self.world(ui, r),
            2 => self.watch(ui, r),
            _ => self.timer(ui, r),
        }
        let f = if self.half { lang("12 saat", "12 hours") } else { lang("24 saat", "24 hours") };
        let low = self.bar.draw(ui, &[(lang("saat biçimi", "time format"), f, FORMAT)], DOTS);
        match self.tab {
            0 => wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", ADD, self.alarms.len() < MAX),
            1 => wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", ADD, self.cities.len() < 20),
            3 if !self.counts.is_empty() => wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", ADD, self.counts.len() < 8),
            _ => {}
        }
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, _: f32, dy: f32) {
        if self.bar.touch(k, dy) {
            return;
        }
        let d = self.side.touch(k, x, y);
        if d != 0 && !self.choose && self.edit.is_none() {
            self.grip = None;
            self.tab = (self.tab as i32 + d).rem_euclid(4) as usize;
            return self.scroll.top();
        }
        let wheels = self.edit.is_some() || !self.choose && self.tab == 3 && self.counts.is_empty();
        if !wheels {
            return self.scroll.touch(k, dy);
        }
        match k {
            Touch::Down => {
                let (x0, step, y0, base) = self.area;
                let n = if base == 0 { 2 } else { 3 };
                let i = ((x - x0) / step).floor();
                let h = WIDTH.with(|w| w.get());
                if i >= 0.0 && (i as usize) < n && y > y0 && y < y0 + h {
                    let s = base + i as usize;
                    (self.grip, self.spin[s]) = (Some(s), 0.0);
                }
            }
            Touch::Move => {
                if let Some(s) = self.grip {
                    let d = -dy / 78.0;
                    self.spin[s] = self.spin[s] * 0.5 + d / 0.016 * 0.5;
                    let (v, max) = if s < 2 { (&mut self.wheel[s], [24.0, 60.0][s]) } else { (&mut self.span[s - 2], [24.0, 60.0, 60.0][s - 2]) };
                    *v = (*v + d).rem_euclid(max);
                }
            }
            _ => {
                if let Some(s) = self.grip.take() {
                    self.spin[s] = self.spin[s].clamp(-45.0, 45.0);
                }
            }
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
        match id {
            ALLOW => {
                if let Some(b) = Self::missing() {
                    permit(b);
                }
            }
            NAME => {
                if let Some(a) = &self.edit {
                    ask(1, false, &a.name, lang("Alarmın adı", "Alarm name"));
                }
            }
            TONE => {
                if let Some(a) = &self.edit {
                    pick_tone(&a.tone);
                }
            }
            BUZZ => {
                if let Some(a) = &mut self.edit {
                    a.buzz = !a.buzz;
                }
            }
            DEL => {
                if let Some(a) = self.edit.take() {
                    self.alarms.retain(|x| x.id != a.id);
                    self.arm();
                }
            }
            FORMAT => self.half = !self.half,
            SAVE => {
                if let Some(mut a) = self.edit.take() {
                    (a.h, a.m, a.on) = (self.wheel[0].round() as u32 % 24, self.wheel[1].round() as u32 % 60, true);
                    Self::next_at(&mut a);
                    if a.id == 0 {
                        a.id = self.fresh();
                    }
                    self.alarms.retain(|x| x.id != a.id);
                    let left = until((hour() * 60.0) as i32, a.h, a.m);
                    if a.days == 0 || a.days == 127 {
                        toast(&Self::wait(left));
                    }
                    self.alarms.push(a);
                    self.arm();
                    if let Some(b) = Self::missing() {
                        permit(b);
                    }
                }
            }
            ADD if self.tab == 0 => {
                self.edit = Some(Alarm { id: 0, on: true, h: 7, m: 30, days: 0, at: 0.0, name: String::new(), tone: String::new(), tone_name: String::new(), buzz: true });
            }
            ADD if self.tab == 3 => self.start_count(300),
            ADD => {
                self.choose = true;
                self.scroll.top();
            }
            GO if self.tab == 2 => {
                if self.from > 0.0 {
                    (self.gone, self.from) = (self.elapsed(), 0.0);
                } else {
                    self.from = epoch();
                }
                haptic();
            }
            LAP => {
                if self.from > 0.0 {
                    if self.laps.len() < 200 {
                        self.laps.push(self.elapsed());
                    }
                } else {
                    self.gone = 0.0;
                    self.laps.clear();
                }
                haptic();
            }
            GO => {
                let s = self.span[0].round() as u32 % 24 * 3600 + self.span[1].round() as u32 % 60 * 60 + self.span[2].round() as u32 % 60;
                self.start_count(s);
            }
            PAUSE.. => {
                let now = epoch();
                if let Some(c) = self.counts.get_mut((id - PAUSE) as usize) {
                    (c.end, c.left) = if c.end > 0.0 { (0.0, (c.end - now).max(0.0)) } else { (now + c.left, 0.0) };
                }
                self.arm();
            }
            STOP.. => {
                if ((id - STOP) as usize) < self.counts.len() {
                    self.counts.remove((id - STOP) as usize);
                }
                self.arm();
            }
            FLIP.. => {
                let now = epoch();
                if let Some(a) = self.alarms.get_mut((id - FLIP) as usize) {
                    a.on = !(a.on && (a.days > 0 || a.at > now));
                    Self::next_at(a);
                    haptic();
                }
                self.arm();
            }
            ROW.. => {
                if let Some(a) = self.alarms.get((id - ROW) as usize).cloned() {
                    self.wheel = [a.h as f32, a.m as f32];
                    self.edit = Some(a);
                }
            }
            PICK.. => {
                let i = (id - PICK) as usize;
                if i < CITIES.len() && !self.cities.contains(&i) {
                    self.cities.push(i);
                }
                self.choose = false;
                self.scroll.top();
            }
            DROP.. => {
                if ((id - DROP) as usize) < self.cities.len() {
                    self.cities.remove((id - DROP) as usize);
                }
            }
            DAY.. => {
                if let Some(a) = &mut self.edit {
                    a.days ^= 1 << (id - DAY).min(6);
                }
            }
            QUICK.. => self.span = [0.0, [1.0, 5.0, 10.0, 30.0][((id - QUICK) as usize).min(3)], 0.0],
            TAB.. => {
                self.tab = ((id - TAB) as usize).min(3);
                self.scroll.top();
            }
            _ => {}
        }
        self.save();
    }
    fn text(&mut self, _: u32, s: String) {
        if let Some(a) = &mut self.edit {
            a.name = s.replace(['\t', '\n'], " ").trim().chars().take(40).collect();
        }
    }
    fn live(&mut self, e: Live) {
        match e {
            Live::Tone(u, n) => {
                if let Some(a) = &mut self.edit {
                    (a.tone, a.tone_name) = (u.replace('\t', ""), n.replace('\t', " "));
                }
            }
            // Süresi dolup kapatılan sayım listeden çıkar.
            Live::Ring(false) => {
                let now = epoch();
                let n = self.counts.len();
                self.counts.retain(|c| c.end <= 0.0 || c.end > now);
                if n != self.counts.len() {
                    self.arm();
                }
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        self.bar.close() || std::mem::take(&mut self.choose) || self.edit.take().is_some()
    }
}
thread_local! {
    /// Sayfa alanının yüksekliği; tekerlerin dokunma alanı için
    static WIDTH: std::cell::Cell<f32> = const { std::cell::Cell::new(500.0) };
}
karo_kit::app!(Clock);

#[cfg(test)]
mod tests {
    #[test]
    fn alarm_lines() {
        let a = super::Alarm { id: 3, on: true, h: 7, m: 5, days: 31, at: 9.0, name: "iş".into(), tone: "u".into(), tone_name: "Zil".into(), buzz: true };
        assert_eq!(super::Alarm::read(a.line().trim_end()), Some(a.clone()));
        // WinKaroid de aynı satırı okuyabilmeli
        assert_eq!(karo_core::alarms::parse(&a.line())[0].name, "iş");
        assert_eq!((super::until(600, 10, 0), super::until(600, 9, 59), super::until(0, 0, 1)), (1440, 1439, 1));
    }
    #[test]
    fn lengths() {
        assert_eq!((super::dur(61_234.0, true), super::dur(3_600_000.0, false), super::dur(-5.0, false)), ("01:01,23".into(), "1:00:00".into(), "00:00".into()));
    }
}
