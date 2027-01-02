//! Hava durumu: seçilen şehirlerin anlık, saatlik ve on günlük tahmini. Veri Open-Meteo'dan gelir.
use karo_kit::json::Json;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const DOTS: u32 = 1;
const RELOAD: u32 = 2;
const PLACES: u32 = 3;
const ADD: u32 = 4;
const UNIT: u32 = 5;
const WIND: u32 = 6;
const TAB: u32 = 10;
const CITY: u32 = 100;
const DROP: u32 = 200;
const FOUND: u32 = 300;
/// Yanıt kimlikleri: 0.. şehir sırası, 1000 arama
const SEARCH: u32 = 1000;
const MAX: usize = 8;

#[derive(Clone, Default)]
struct Hour {
    /// Yerel saat (1970'ten beri saat)
    t: i64,
    temp: f32,
    code: i32,
    rain: f32,
    day: bool,
}
#[derive(Clone, Default)]
struct Day {
    /// 1970'ten beri gün
    d: i64,
    hi: f32,
    lo: f32,
    code: i32,
    rain: f32,
    mm: f32,
    sun: (String, String),
    uv: f32,
}
#[derive(Clone, Default)]
struct Sky {
    temp: f32,
    feel: f32,
    wet: f32,
    wind: f32,
    from: f32,
    press: f32,
    code: i32,
    day: bool,
    hours: Vec<Hour>,
    days: Vec<Day>,
}
struct Place {
    name: String,
    lat: f64,
    lon: f64,
    /// Alındığı an (ms)
    at: f64,
    sky: Option<Sky>,
    wait: bool,
    err: String,
}
struct Weather {
    places: Vec<Place>,
    cur: usize,
    tab: usize,
    bar: Bar,
    scroll: Scroll,
    list: bool,
    found: Vec<(String, String, f64, f64)>,
    seek: u8,
    fahr: bool,
    ms: bool,
    side: wp::Swipe,
}

/// "2027-01-02T14:00" -> (gün, saat)
fn stamp(s: &str) -> Option<(i64, i64)> {
    let (y, m, d): (i64, i64, i64) = (s.get(..4)?.parse().ok()?, s.get(5..7)?.parse().ok()?, s.get(8..10)?.parse().ok()?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let day = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some((day, s.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(0)))
}
fn read(s: &str) -> Option<Sky> {
    let j = Json::parse(s)?;
    let c = j.get("current");
    let n = |j: &Json| j.num().unwrap_or(0.0) as f32;
    let now = stamp(c.get("time").text())?;
    let now = now.0 * 24 + now.1;
    let h = j.get("hourly");
    let hours = h.get("time").list().iter().enumerate().filter_map(|(i, t)| {
        let t = stamp(t.text())?;
        Some(Hour { t: t.0 * 24 + t.1, temp: n(h.get("temperature_2m").at(i)), code: n(h.get("weather_code").at(i)) as i32, rain: n(h.get("precipitation_probability").at(i)), day: n(h.get("is_day").at(i)) > 0.0 })
    }).filter(|h| h.t >= now).take(36).collect::<Vec<_>>();
    let d = j.get("daily");
    let hm = |j: &Json| j.text().get(11..16).unwrap_or("").to_string();
    let days = d.get("time").list().iter().enumerate().filter_map(|(i, t)| {
        let f = |k: &str| n(d.get(k).at(i));
        Some(Day {
            d: stamp(t.text())?.0, hi: f("temperature_2m_max"), lo: f("temperature_2m_min"), code: f("weather_code") as i32, rain: f("precipitation_probability_max"), mm: f("precipitation_sum"),
            sun: (hm(d.get("sunrise").at(i)), hm(d.get("sunset").at(i))), uv: f("uv_index_max"),
        })
    }).take(10).collect::<Vec<_>>();
    if hours.is_empty() || days.is_empty() {
        return None;
    }
    Some(Sky {
        temp: n(c.get("temperature_2m")), feel: n(c.get("apparent_temperature")), wet: n(c.get("relative_humidity_2m")), wind: n(c.get("wind_speed_10m")), from: n(c.get("wind_direction_10m")), press: n(c.get("surface_pressure")),
        code: n(c.get("weather_code")) as i32, day: n(c.get("is_day")) > 0.0, hours, days,
    })
}
fn word(code: i32) -> &'static str {
    match code {
        0 => lang("açık", "clear"),
        1 => lang("çoğunlukla açık", "mostly clear"),
        2 => lang("parçalı bulutlu", "partly cloudy"),
        3 => lang("kapalı", "overcast"),
        45 | 48 => lang("sisli", "foggy"),
        51..=57 => lang("çisenti", "drizzle"),
        61 | 80 => lang("hafif yağmur", "light rain"),
        63 | 81 => lang("yağmurlu", "rain"),
        65..=67 | 82 => lang("kuvvetli yağmur", "heavy rain"),
        71 | 85 => lang("hafif kar", "light snow"),
        73 => lang("karlı", "snow"),
        75 | 77 | 86 => lang("yoğun kar", "heavy snow"),
        95..=99 => lang("fırtına", "thunderstorm"),
        _ => "—",
    }
}
fn icon(code: i32, day: bool) -> &'static str {
    match code {
        0 | 1 => if day { "wb_sunny" } else { "bedtime" },
        2 => if day { "partly_cloudy_day" } else { "cloud" },
        45 | 48 => "foggy",
        51..=67 | 80..=82 => "rainy",
        71..=77 | 85 | 86 => "weather_snowy",
        95..=99 => "thunderstorm",
        _ => "cloud",
    }
}
/// Gökyüzünün üst ve alt rengi
fn tones(code: i32, day: bool) -> (Color, Color) {
    let (a, b) = match (code, day) {
        (0..=1, true) => (0x1673c4, 0x74b9ea),
        (2, true) => (0x2b6ea8, 0x8fb7d3),
        (0..=2, false) => (0x0a1230, 0x2b3d73),
        (45 | 48, _) => (0x59646e, 0x98a3ab),
        (71..=77 | 85 | 86, _) => (0x566f8c, 0xa9bccd),
        (95..=99, _) => (0x1f2233, 0x4c4a6b),
        (51..=82, true) => (0x35506b, 0x6f8ca3),
        (51..=82, false) => (0x141f30, 0x33475c),
        (_, true) => (0x4d6377, 0x8ea2b2),
        _ => (0x182230, 0x3a4b5e),
    };
    (rgb(a), rgb(b))
}
fn week(d: i64) -> &'static str {
    let n = (d + 3).rem_euclid(7) as usize;
    [lang("pazartesi", "monday"), lang("salı", "tuesday"), lang("çarşamba", "wednesday"), lang("perşembe", "thursday"), lang("cuma", "friday"), lang("cumartesi", "saturday"), lang("pazar", "sunday")][n]
}
fn code(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

impl Weather {
    fn save(&self) {
        store("yer", &self.places.iter().map(|p| format!("{}\t{}\t{}", p.name.replace(['\t', '\n'], " "), p.lat, p.lon)).collect::<Vec<_>>().join("\n"));
        store("ayar", &format!("{} {} {}", self.cur, self.fahr as u8, self.ms as u8));
    }
    fn add(&mut self, name: String, lat: f64, lon: f64) {
        if let Some(i) = self.places.iter().position(|p| (p.lat - lat).abs() < 0.02 && (p.lon - lon).abs() < 0.02) {
            self.cur = i;
        } else if self.places.len() < MAX {
            self.places.push(Place { name, lat, lon, at: 0.0, sky: None, wait: false, err: String::new() });
            self.cur = self.places.len() - 1;
        } else {
            return toast(lang("En çok 8 şehir eklenebilir", "You can add up to 8 cities"));
        }
        self.save();
        self.ask_sky(self.cur);
    }
    fn ask_sky(&mut self, i: usize) {
        let Some(p) = self.places.get_mut(i) else { return };
        if p.wait {
            return;
        }
        p.wait = true;
        p.err.clear();
        fetch(i as u32, &format!("https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max,precipitation_sum,precipitation_probability_max&timezone=auto&forecast_days=10", p.lat, p.lon));
    }
    /// Yarım saatten eski tahmin yenilenir.
    fn fresh(&mut self) {
        if self.places.get(self.cur).is_some_and(|p| epoch() - p.at > 1_800_000.0 && !p.wait && p.err.is_empty()) {
            self.ask_sky(self.cur);
        }
    }
    fn deg(&self, c: f32) -> String {
        let v = (if self.fahr { c * 1.8 + 32.0 } else { c }).round() as i32;
        if v < 0 { format!("−{}°", -v) } else { format!("{v}°") }
    }
    fn speed(&self, k: f32) -> String {
        if self.ms { format!("{:.1} {}", k / 3.6, lang("m/sn", "m/s")) } else { format!("{:.0} {}", k, lang("km/sa", "km/h")) }
    }
    fn today(&mut self, ui: &mut Ui, r: Rect, s: &Sky) {
        ui.clip(r);
        let y = r.y - self.scroll.step();
        let d = &s.days[0];
        ui.icon(icon(s.code, s.day), ui.w - 78.0, y + 62.0, 104.0, WHITE);
        ui.text(&self.deg(s.temp), 15.0, y + 98.0, 112.0, false, WHITE, ui.w - 150.0);
        ui.text(word(s.code), 19.0, y + 138.0, 28.0, false, WHITE, ui.w - 38.0);
        ui.text(&format!("{} {}   {} {}", lang("en yüksek", "high"), self.deg(d.hi), lang("en düşük", "low"), self.deg(d.lo)), 19.0, y + 164.0, 17.0, false, fade(WHITE, 0.85), ui.w - 38.0);
        let y = y + 184.0;
        // Gelecek saatlerin sıcaklık eğrisi
        let q = Rect::new(19.0, y, ui.w - 38.0, 124.0);
        ui.fill(q, fade(BLACK, 0.18));
        let v: Vec<&Hour> = s.hours.iter().step_by(3).take(8).collect();
        let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |a, h| (a.0.min(h.temp), a.1.max(h.temp)));
        let at = |i: usize| {
            let f = (v[i].temp - lo) / (hi - lo).max(1.0);
            (q.x + 24.0 + i as f32 * (q.w - 48.0) / (v.len() - 1).max(1) as f32, q.y + 66.0 - f * 26.0)
        };
        for i in 0..v.len() {
            let p = at(i);
            if i + 1 < v.len() {
                ui.line(p, at(i + 1), 2.2, WHITE);
            }
            ui.disc(p.0, p.1, 3.4, WHITE);
            ui.center(&self.deg(v[i].temp), p.0 + 2.0, p.1 - 11.0, 14.0, true, WHITE, 40.0);
            ui.icon(icon(v[i].code, v[i].day), p.0, q.y + 88.0, 18.0, fade(WHITE, 0.9));
            ui.center(&format!("{:02}", v[i].t.rem_euclid(24)), p.0, q.y + 116.0, 12.5, false, fade(WHITE, 0.8), 30.0);
        }
        // Bilgi kutuları
        let dirs = [lang("K", "N"), lang("KD", "NE"), lang("D", "E"), lang("GD", "SE"), lang("G", "S"), lang("GB", "SW"), lang("B", "W"), lang("KB", "NW")];
        let uv = d.uv.round() as i32;
        let uv_name = match uv {
            ..=2 => lang("düşük", "low"),
            3..=5 => lang("orta", "moderate"),
            6..=7 => lang("yüksek", "high"),
            _ => lang("çok yüksek", "very high"),
        };
        let boxes = [
            (lang("hissedilen", "feels like"), self.deg(s.feel), String::new()), (lang("nem", "humidity"), format!("{}{:.0}", lang("%", ""), s.wet) + lang("", "%"), String::new()),
            (lang("rüzgar", "wind"), self.speed(s.wind), dirs[((s.from + 22.5) / 45.0) as usize % 8].into()), (lang("yağış", "rain"), format!("{}{:.0}", lang("%", ""), d.rain) + lang("", "%"), format!("{:.1} mm", d.mm)),
            ("UV", uv.to_string(), uv_name.into()), (lang("basınç", "pressure"), format!("{:.0}", s.press), "hPa".into()),
            (lang("gün doğumu", "sunrise"), d.sun.0.clone(), String::new()), (lang("gün batımı", "sunset"), d.sun.1.clone(), String::new()),
        ];
        let g = 8.0;
        let w = (ui.w - 38.0 - g) / 2.0;
        let y = y + 124.0 + g;
        for (i, (a, b, c)) in boxes.iter().enumerate() {
            let q = Rect::new(19.0 + (i % 2) as f32 * (w + g), y + (i / 2) as f32 * 78.0, w, 70.0);
            ui.fill(q, fade(BLACK, 0.18));
            ui.text(a, q.x + 12.0, q.y + 22.0, 14.0, false, fade(WHITE, 0.8), w - 20.0);
            let e = ui.text(b, q.x + 11.0, q.y + 55.0, 29.0, false, WHITE, w - 20.0);
            ui.text(c, q.x + 19.0 + e, q.y + 55.0, 14.0, false, fade(WHITE, 0.8), w - e - 26.0);
        }
        let end = y + 4.0 * 78.0;
        ui.text("Open-Meteo.com (CC BY 4.0)", 19.0, end + 14.0, 12.5, false, fade(WHITE, 0.65), ui.w);
        self.scroll.max = (end + 28.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
    fn hourly(&mut self, ui: &mut Ui, r: Rect, s: &Sky) {
        ui.clip(r);
        let mut y = r.y - self.scroll.step();
        let mut day = -1;
        for h in &s.hours {
            let d = h.t.div_euclid(24);
            if d != day {
                day = d;
                ui.text(if d == s.days[0].d { lang("bugün", "today") } else { week(d) }, 19.0, y + 28.0, 19.0, true, WHITE, ui.w);
                y += 38.0;
            }
            if y > r.y - 50.0 && y < r.y + r.h {
                ui.text(&format!("{:02}:00", h.t.rem_euclid(24)), 19.0, y + 32.0, 21.0, false, WHITE, 90.0);
                ui.icon(icon(h.code, h.day), 118.0, y + 24.0, 29.0, WHITE);
                ui.text(word(h.code), 142.0, y + 30.0, 15.0, false, fade(WHITE, 0.9), ui.w - 276.0);
                if h.rain >= 5.0 {
                    ui.icon("water_drop", ui.w - 126.0, y + 25.0, 15.0, fade(WHITE, 0.85));
                    ui.text(&format!("{}{:.0}{}", lang("%", ""), h.rain, lang("", "%")), ui.w - 116.0, y + 30.0, 14.5, false, fade(WHITE, 0.85), 50.0);
                }
                let t = self.deg(h.temp);
                let w = ui.measure(&t, 26.0, false);
                ui.text(&t, ui.w - 19.0 - w, y + 33.0, 26.0, false, WHITE, 80.0);
            }
            y += 48.0;
        }
        self.scroll.max = (y + self.scroll.y - r.y - r.h + 10.0).max(0.0);
        ui.unclip();
    }
    fn daily(&mut self, ui: &mut Ui, r: Rect, s: &Sky) {
        ui.clip(r);
        let y0 = r.y - self.scroll.step();
        let (lo, hi) = s.days.iter().fold((f32::MAX, f32::MIN), |a, d| (a.0.min(d.lo), a.1.max(d.hi)));
        for (i, d) in s.days.iter().enumerate() {
            let y = y0 + i as f32 * 74.0;
            let name = match i {
                0 => lang("bugün", "today"),
                1 => lang("yarın", "tomorrow"),
                _ => week(d.d),
            };
            ui.text(name, 19.0, y + 28.0, 22.0, false, WHITE, 150.0);
            ui.text(word(d.code), 19.0, y + 50.0, 14.5, false, fade(WHITE, 0.85), 150.0);
            ui.icon(icon(d.code, true), 184.0, y + 32.0, 34.0, WHITE);
            ui.text(&if d.rain >= 5.0 { format!("{}{:.0}{}", lang("%", ""), d.rain, lang("", "%")) } else { String::new() }, 173.0, y + 64.0, 13.0, false, fade(WHITE, 0.85), 50.0);
            // En düşük ile en yüksek arası çubuk
            let (x0, w) = (ui.w - 142.0, 84.0);
            let f = |t: f32| (t - lo) / (hi - lo).max(1.0) * w;
            let n = self.deg(d.lo);
            let nw = ui.measure(&n, 18.0, false);
            ui.text(&n, x0 - 8.0 - nw, y + 38.0, 18.0, false, fade(WHITE, 0.75), 50.0);
            ui.fill(Rect::new(x0, y + 29.0, w, 5.0), fade(BLACK, 0.22));
            ui.fill(Rect::new(x0 + f(d.lo), y + 29.0, (f(d.hi) - f(d.lo)).max(5.0), 5.0), WHITE);
            ui.text(&self.deg(d.hi), x0 + w + 9.0, y + 38.0, 18.0, true, WHITE, 50.0);
        }
        self.scroll.max = (s.days.len() as f32 * 74.0 - r.h).max(0.0);
        ui.unclip();
    }
    fn cities(&mut self, ui: &mut Ui) {
        let y = ui.top + wp::title(ui, lang("HAVA DURUMU", "WEATHER"), lang("şehirler", "cities"), ui.top);
        let low = ui.h - ui.bottom - BAR;
        let r = Rect::new(0.0, y, ui.w, low - y);
        ui.clip(r);
        let mut y = y - self.scroll.step();
        if self.seek > 0 {
            let s = match self.seek {
                1 => lang("Aranıyor…", "Searching…"),
                2 if self.found.is_empty() => lang("Böyle bir yer bulunamadı.", "No such place."),
                3 => lang("Aranamadı, bağlantını kontrol et.", "Could not search, check your connection."),
                _ => lang("Hangisi?", "Which one?"),
            };
            ui.text(s, 19.0, y + 24.0, 17.0, true, ui.accent, ui.w - 38.0);
            y += 38.0;
            for (i, f) in self.found.iter().enumerate() {
                let q = Rect::new(0.0, y, ui.w, 58.0);
                if ui.hit(q, FOUND + i as u32) {
                    ui.fill(q, fade(ui.fg, 0.12));
                }
                ui.text(&f.0, 19.0, y + 27.0, 22.0, false, ui.fg, ui.w - 38.0);
                ui.text(&f.1, 19.0, y + 47.0, 14.0, false, ui.dim, ui.w - 38.0);
                y += 58.0;
            }
            y += 14.0;
        }
        for (i, p) in self.places.iter().enumerate() {
            let q = Rect::new(19.0, y, ui.w - 38.0, 74.0);
            let down = ui.hit(q, CITY + i as u32);
            let (a, _) = p.sky.as_ref().map_or((fade(ui.fg, 0.14), BLACK), |s| tones(s.code, s.day));
            ui.fill(q, if down { ui.accent } else { a });
            let ink = if p.sky.is_some() || down { WHITE } else { ui.fg };
            ui.text(&p.name, q.x + 13.0, y + 32.0, 23.0, false, ink, q.w - 170.0);
            ui.text(p.sky.as_ref().map_or("…", |s| word(s.code)), q.x + 13.0, y + 56.0, 15.0, false, fade(ink, 0.85), q.w - 170.0);
            if let Some(s) = &p.sky {
                let t = self.deg(s.temp);
                let w = ui.measure(&t, 40.0, false);
                ui.text(&t, q.x + q.w - 48.0 - w, y + 51.0, 40.0, false, WHITE, 110.0);
            }
            ui.icon("close", q.x + q.w - 22.0, y + 22.0, 19.0, fade(ink, 0.8));
            ui.hit(Rect::new(q.x + q.w - 46.0, y, 46.0, 74.0), DROP + i as u32);
            y += 82.0;
        }
        self.scroll.max = (y + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
        let low = self.bar.draw(ui, &[(lang("yenile", "refresh"), "", RELOAD)], DOTS);
        wp::round(ui, ui.w / 2.0, low + BAR / 2.0, "add", ADD, true);
    }
}
impl App for Weather {
    fn new() -> Weather {
        let v: Vec<u32> = load("ayar").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize| v.get(i).copied().unwrap_or(0);
        let places: Vec<Place> = load("yer").unwrap_or_default().lines().filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            Some(Place { name: p.first()?.to_string(), lat: p.get(1)?.parse().ok()?, lon: p.get(2)?.parse().ok()?, at: 0.0, sky: None, wait: false, err: String::new() })
        }).take(MAX).collect();
        let cur = (at(0) as usize).min(places.len().saturating_sub(1));
        Weather { places, cur, tab: 0, bar: Bar::default(), scroll: Scroll::default(), list: false, found: vec![], seek: 0, fahr: at(1) > 0, ms: at(2) > 0, side: wp::Swipe::default() }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        // İlk açılışta WinKaroid'de seçili şehir kullanılır.
        if self.places.is_empty() && self.seek == 0 {
            match city() {
                Some((n, a, b)) => self.add(n, a, b),
                None => self.list = true,
            }
        }
        if self.list || self.places.is_empty() {
            return self.cities(ui);
        }
        self.fresh();
        let p = &self.places[self.cur];
        let (sky, name, err, wait) = (p.sky.clone(), p.name.clone(), p.err.clone(), p.wait);
        let (a, b) = sky.as_ref().map_or((rgb(0x2b4a66), rgb(0x5f8099)), |s| tones(s.code, s.day));
        let n = 48;
        for i in 0..n {
            let f = i as f32 / n as f32;
            ui.fill(Rect::new(0.0, ui.h * f, ui.w, ui.h / n as f32 + 0.6), mix(a, b, f));
        }
        (ui.fg, ui.dim, ui.bg, ui.dark) = (WHITE, fade(WHITE, 0.75), rgb(0x101820), true);
        let low = ui.h - ui.bottom - BAR;
        let names = [lang("şimdi", "now"), lang("saatlik", "hourly"), lang("10 gün", "10 days")];
        let y = ui.top + wp::pivot(ui, &format!("{}{}", upper(&name), if wait { "  …" } else { "" }), &names, self.tab, ui.top, TAB);
        let r = Rect::new(0.0, y, ui.w, low - y);
        match &sky {
            Some(s) => match self.tab {
                0 => self.today(ui, r, s),
                1 => self.hourly(ui, r, s),
                _ => self.daily(ui, r, s),
            },
            None if !err.is_empty() => {
                ui.para(&err, 19.0, y + 30.0, 19.0, WHITE, ui.w - 38.0, 4);
                ui.button(Rect::new(19.0, y + 110.0, ui.w - 38.0, 46.0), lang("yeniden dene", "try again"), RELOAD);
            }
            None => {
                ui.text(lang("Tahmin alınıyor…", "Getting the forecast…"), 19.0, y + 30.0, 20.0, false, WHITE, ui.w);
            }
        }
        // Birden çok şehir varsa noktalar
        if self.places.len() > 1 && self.tab == 0 {
            for i in 0..self.places.len() {
                ui.disc(ui.w - 24.0 - (self.places.len() - 1 - i) as f32 * 12.0, ui.top + 22.0, 3.2, fade(WHITE, if i == self.cur { 1.0 } else { 0.4 }));
            }
        }
        let t = if self.fahr { "°F" } else { "°C" };
        let w = if self.ms { lang("m/sn", "m/s") } else { lang("km/sa", "km/h") };
        let low = self.bar.draw(ui, &[(lang("sıcaklık", "temperature"), t, UNIT), (lang("rüzgar hızı", "wind speed"), w, WIND)], DOTS);
        wp::round(ui, ui.w / 2.0 - 34.0, low + BAR / 2.0, "view_list", PLACES, true);
        wp::round(ui, ui.w / 2.0 + 34.0, low + BAR / 2.0, "refresh", RELOAD, !wait);
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, _: f32, dy: f32) {
        if self.bar.touch(k, dy) {
            return;
        }
        self.scroll.touch(k, dy);
        let d = self.side.touch(k, x, y);
        if d != 0 && !self.list && !self.places.is_empty() {
            self.tab = (self.tab as i32 + d).rem_euclid(3) as usize;
            self.scroll.top();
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
            RELOAD => {
                for i in 0..self.places.len().min(if self.list { 4 } else { MAX }) {
                    if self.list || i == self.cur {
                        self.ask_sky(i);
                    }
                }
            }
            PLACES => {
                self.list = true;
                self.scroll.top();
                // Aynı anda dört istek yapılabilir; gerisi açılınca gelir.
                let v: Vec<usize> = (0..self.places.len()).filter(|i| self.places[*i].sky.is_none()).take(3).collect();
                v.into_iter().for_each(|i| self.ask_sky(i));
            }
            ADD => ask(1, false, "", lang("Şehir ya da ilçe adı", "City or town")),
            UNIT => self.fahr = !self.fahr,
            WIND => self.ms = !self.ms,
            FOUND.. => {
                if let Some(f) = self.found.get((id - FOUND) as usize).cloned() {
                    self.add(f.0, f.2, f.3);
                    (self.list, self.seek, self.tab) = (false, 0, 0);
                    self.found.clear();
                    self.scroll.top();
                }
            }
            DROP.. => {
                let i = (id - DROP) as usize;
                // Yanıt bekleyen şehir varken sıra değişmesin.
                if i < self.places.len() && self.places.iter().all(|p| !p.wait) {
                    self.places.remove(i);
                    self.cur = self.cur.min(self.places.len().saturating_sub(1));
                    self.seek = self.places.is_empty() as u8 * 4;
                }
            }
            CITY.. => {
                (self.cur, self.list, self.seek) = (((id - CITY) as usize).min(self.places.len().saturating_sub(1)), false, 0);
                self.scroll.top();
            }
            TAB.. => {
                self.tab = ((id - TAB) as usize).min(2);
                self.scroll.top();
            }
            _ => {}
        }
        self.save();
    }
    fn text(&mut self, _: u32, s: String) {
        if s.trim().len() > 1 {
            self.seek = 1;
            self.found.clear();
            fetch(SEARCH, &format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&format=json&language={}", code(s.trim()), lang("tr", "en")));
        }
    }
    fn got(&mut self, id: u32, r: Result<String, String>) {
        if id == SEARCH {
            self.seek = if r.is_ok() { 2 } else { 3 };
            if let Some(j) = r.ok().and_then(|s| Json::parse(&s)) {
                self.found = j.get("results").list().iter().filter_map(|x| {
                    let more = [x.get("admin1").text(), x.get("country").text()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
                    Some((x.get("name").text().to_string(), more, x.get("latitude").num()?, x.get("longitude").num()?))
                }).collect();
            }
            return;
        }
        let Some(p) = self.places.get_mut(id as usize) else { return };
        p.wait = false;
        match r.map(|s| read(&s)) {
            Ok(Some(s)) => (p.sky, p.at) = (Some(s), epoch()),
            Ok(None) => p.err = lang("Yanıt okunamadı.", "Unreadable answer.").into(),
            Err(e) => p.err = if e.is_empty() { lang("Tahmin alınamadı.", "Could not get the forecast.").into() } else { e },
        }
    }
    fn back(&mut self) -> bool {
        if self.bar.close() {
            return true;
        }
        if self.list && !self.places.is_empty() {
            (self.list, self.seek) = (false, 0);
            return true;
        }
        false
    }
}
fn upper(s: &str) -> String {
    s.chars().flat_map(|c| if c == 'i' && lang("t", "e") == "t" { vec!['İ'] } else { c.to_uppercase().collect() }).collect()
}
karo_kit::app!(Weather);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answer() {
        let s = r#"{"current":{"time":"2027-01-02T14:15","temperature_2m":-3.2,"relative_humidity_2m":80,"apparent_temperature":-7,"is_day":1,"weather_code":73,"surface_pressure":1012.4,"wind_speed_10m":12,"wind_direction_10m":350},
        "hourly":{"time":["2027-01-02T13:00","2027-01-02T14:00","2027-01-02T15:00"],"temperature_2m":[1,2,3],"weather_code":[0,3,61],"precipitation_probability":[0,null,40],"is_day":[1,1,0]},
        "daily":{"time":["2027-01-02"],"weather_code":[73],"temperature_2m_max":[4],"temperature_2m_min":[-5],"sunrise":["2027-01-02T08:12"],"sunset":["2027-01-02T17:31"],"uv_index_max":[1.2],"precipitation_sum":[3.4],"precipitation_probability_max":[90],"wind_speed_10m_max":[20]}}"#;
        let k = read(s).unwrap();
        assert_eq!((k.hours.len(), k.hours[0].temp, k.hours[0].rain, k.days[0].d, k.days[0].sun.1.as_str()), (2, 2.0, 0.0, 20_820, "17:31"));
        for bad in ["{}", "", "[]", r#"{"current":{"time":"x"}}"#] {
            assert!(read(bad).is_none());
        }
        assert_eq!(code("İz mir"), "%C4%B0z%20mir");
    }
}
