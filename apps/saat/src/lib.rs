//! Saat: alarm, dünya saatleri, kronometre ve geri sayım. Alarmı telefonun kendi saat uygulaması çalar;
//! böylece WinKaroid kapalıyken de kaçmaz.
mod zones;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;
use zones::{local, CITIES};

const DOTS: u32 = 1;
const GO: u32 = 2;
const LAP: u32 = 3;
const ADD: u32 = 4;
const SET: u32 = 5;
const SHOW: u32 = 6;
const NAME: u32 = 7;
const FORMAT: u32 = 8;
const TAB: u32 = 10;
const QUICK: u32 = 30;
const DROP: u32 = 100;
const PICK: u32 = 200;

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
    name: String,
    cities: Vec<usize>,
    choose: bool,
    half: bool,
    // Kronometre (epoch ms; kapansa da sürer)
    from: f64,
    gone: f64,
    laps: Vec<f64>,
    /// Geri sayımın bitişi ve uzunluğu (ms)
    end: f64,
    long: f64,
    rang: bool,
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
        store("ayar", &format!("{} {} {} {} {} {} {} {} {}", self.tab, self.half as u8, self.from, self.gone, self.end, self.long, self.wheel[0], self.wheel[1], self.rang as u8));
        store("tur", &self.laps.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" "));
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
        let h = (r.h - 210.0).clamp(150.0, 290.0);
        self.wheels(ui, r.y + 6.0, h, &[(24.0, lang("saat", "hour")), (60.0, lang("dakika", "min"))], 0);
        let (ah, am) = (self.wheel[0].round() as u32 % 24, self.wheel[1].round() as u32 % 60);
        // Ne kadar kaldığı
        let now = (hour() * 60.0) as i32;
        let left = (ah as i32 * 60 + am as i32 - now).rem_euclid(1440);
        let y = r.y + h + 34.0;
        ui.center(&format!("{}{} {} {}", if left < 60 { String::new() } else { format!("{} {} ", left / 60, lang("saat", "h")) }, left % 60, lang("dakika", "min"), lang("sonra", "from now")), ui.w / 2.0, y, 17.0, false, ui.dim, ui.w);
        let q = Rect::new(19.0, y + 16.0, ui.w - 38.0, 42.0);
        ui.frame(q, 1.4, fade(ui.fg, 0.35));
        ui.hit(q, NAME);
        ui.text(if self.name.is_empty() { lang("adı (istersen)", "name (optional)") } else { &self.name }, q.x + 12.0, q.y + 27.0, 17.0, false, if self.name.is_empty() { ui.dim } else { ui.fg }, q.w - 20.0);
        ui.button(Rect::new(19.0, q.y + 54.0, ui.w - 38.0, 46.0), &format!("{} {}", self.time(ah, am), lang("için alarm kur", "set alarm")), SET);
        ui.para(lang("Alarm telefonunun kendi saat uygulamasına kurulur; WinKaroid kapalıyken de çalar.", "The alarm is set in your phone's own clock app, so it rings even when WinKaroid is closed."), 19.0, q.y + 122.0, 14.0, ui.dim, ui.w - 38.0, 3);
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
        let left = self.end - epoch();
        if self.end > 0.0 && left <= 0.0 && !self.rang {
            self.rang = true;
            haptic();
            self.save();
        }
        if self.end > 0.0 {
            let z = (ui.w * 0.34).min(r.h * 0.3);
            let (x, y) = (ui.w / 2.0, r.y + z + 20.0);
            let f = if self.long > 0.0 { (left / self.long).clamp(0.0, 1.0) as f32 } else { 0.0 };
            ui.ring(x, y, z, 9.0, fade(ui.fg, 0.14));
            let n = (f * 90.0).ceil() as i32;
            let at = |i: i32| {
                let a = (i as f32 / 90.0).min(f) * std::f32::consts::TAU;
                (x + a.sin() * (z - 4.5), y - a.cos() * (z - 4.5))
            };
            for i in 0..n {
                ui.line(at(i), at(i + 1), 9.0, ui.accent);
            }
            ui.center(&if left > 0.0 { dur(left + 999.0, false) } else { lang("bitti", "done").into() }, x, y + 20.0, 54.0, false, ui.fg, z * 2.0);
            if left > 0.0 {
                wake(0.25);
            }
            ui.button(Rect::new(19.0, y + z + 34.0, ui.w - 38.0, 48.0), if left > 0.0 { lang("ekrandan kaldır", "remove from screen") } else { lang("tamam", "ok") }, GO);
            ui.para(lang("Uyarıyı telefonunun saat uygulaması çalar. Erken durdurmak istersen oradan da kapat.", "Your phone's clock app rings. To stop it early, cancel it there too."), 19.0, y + z + 106.0, 14.0, ui.dim, ui.w - 38.0, 3);
            return;
        }
        let h = (r.h - 190.0).clamp(150.0, 290.0);
        self.wheels(ui, r.y + 6.0, h, &[(24.0, lang("sa", "h")), (60.0, lang("dk", "min")), (60.0, lang("sn", "sec"))], 2);
        let y = r.y + h + 20.0;
        let w = (ui.w - 38.0 - 18.0) / 4.0;
        for (i, s) in ["1", "5", "10", "30"].iter().enumerate() {
            let q = Rect::new(19.0 + i as f32 * (w + 6.0), y, w, 42.0);
            let down = ui.hit(q, QUICK + i as u32);
            ui.fill(q, if down { ui.accent } else { fade(ui.fg, 0.12) });
            ui.center(&format!("{s} {}", lang("dk", "min")), q.cx(), q.cy() + 6.0, 16.0, false, ui.fg, w);
        }
        ui.button(Rect::new(19.0, y + 54.0, ui.w - 38.0, 48.0), lang("başlat", "start"), GO);
    }
}
impl App for Clock {
    fn new() -> Clock {
        let v: Vec<f64> = load("ayar").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize, or: f64| v.get(i).copied().unwrap_or(or);
        let cities = load("sehir").unwrap_or_else(|| "London;New York;Tokyo".into()).split(';').filter_map(|n| CITIES.iter().position(|c| c.1 == n)).collect();
        Clock {
            tab: (at(0, 0.0) as usize).min(3), bar: Bar::default(), scroll: Scroll::default(), wheel: [at(6, 7.0) as f32, at(7, 30.0) as f32], span: [0.0, 5.0, 0.0], grip: None, spin: [0.0; 5], name: String::new(), cities, choose: false,
            half: at(1, 0.0) > 0.0, from: at(2, 0.0), gone: at(3, 0.0), laps: load("tur").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect(), end: at(4, 0.0), long: at(5, 0.0), rang: at(8, 0.0) > 0.0, area: (0.0, 1.0, 0.0, 0), side: wp::Swipe::default(),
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
        let names = [lang("alarm", "alarm"), lang("dünya", "world"), lang("kronometre", "stopwatch"), lang("geri sayım", "timer")];
        let y = ui.top + wp::pivot(ui, app, &names, self.tab, ui.top, TAB);
        let r = Rect::new(0.0, y, ui.w, low - y);
        match self.tab {
            0 => self.alarm_page(ui, r),
            1 => self.world(ui, r),
            2 => self.watch(ui, r),
            _ => self.timer(ui, r),
        }
        let f = if self.half { lang("12 saat", "12 hours") } else { lang("24 saat", "24 hours") };
        let low = self.bar.draw(ui, &[(lang("telefonun alarmları", "phone's alarms"), "", SHOW), (lang("saat biçimi", "time format"), f, FORMAT)], DOTS);
        if self.tab == 1 {
            wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", ADD, self.cities.len() < 20);
        } else {
            wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "alarm", SHOW, true);
        }
        WIDTH.with(|w| w.set(r.h));
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, _: f32, dy: f32) {
        if self.bar.touch(k, dy) {
            return;
        }
        let d = self.side.touch(k, x, y);
        if d != 0 && !self.choose {
            self.grip = None;
            self.tab = (self.tab as i32 + d).rem_euclid(4) as usize;
            return self.scroll.top();
        }
        let wheels = !self.choose && (self.tab == 0 || self.tab == 3 && self.end <= 0.0);
        if !wheels {
            return self.scroll.touch(k, dy);
        }
        match k {
            Touch::Down => {
                let (x0, step, y0, base) = self.area;
                let n = if base == 0 { 2 } else { 3 };
                let i = ((x - x0) / step).floor();
                let h = (WIDTH.with(|w| w.get()) - 190.0).clamp(150.0, 290.0);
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
            SHOW => show_alarms(),
            NAME => ask(1, false, &self.name, lang("Alarmın adı", "Alarm name")),
            FORMAT => self.half = !self.half,
            SET => {
                let (h, m) = (self.wheel[0].round() as u32 % 24, self.wheel[1].round() as u32 % 60);
                alarm(h, m, &self.name);
                toast(lang("Alarm telefonun saatine gönderildi", "Alarm sent to your phone's clock"));
            }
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
            GO if self.end > 0.0 => (self.end, self.rang) = (0.0, false),
            GO => {
                let s = self.span[0].round() as u32 % 24 * 3600 + self.span[1].round() as u32 % 60 * 60 + self.span[2].round() as u32 % 60;
                if s > 0 {
                    countdown(s, "WinKaroid");
                    (self.long, self.end, self.rang) = (s as f64 * 1000.0, epoch() + s as f64 * 1000.0, false);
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
        self.name = s.trim().chars().take(40).collect();
    }
    fn back(&mut self) -> bool {
        self.bar.close() || std::mem::take(&mut self.choose)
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
    fn lengths() {
        assert_eq!((super::dur(61_234.0, true), super::dur(3_600_000.0, false), super::dur(-5.0, false)), ("01:01,23".into(), "1:00:00".into(), "00:00".into()));
    }
}
