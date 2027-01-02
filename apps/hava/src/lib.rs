//! Hava durumu: seçilen şehirlerin anlık, saatlik ve 14 günlük tahmini, hava kalitesi, güneş ve ay. Veri Open-Meteo'dan gelir.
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
const HERE: u32 = 7;
const METRIC: u32 = 20;
const DAY: u32 = 400;
/// Hava kalitesi yanıtları
const AIR: u32 = 100;
/// Yanıt kimlikleri: 0.. şehir sırası, 1000 arama
const SEARCH: u32 = 1000;
const MAX: usize = 8;

#[derive(Clone, Default)]
struct Hour {
    /// Yerel saat (1970'ten beri saat)
    t: i64,
    temp: f32,
    feel: f32,
    code: i32,
    rain: f32,
    mm: f32,
    wind: f32,
    wet: f32,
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
    wind: f32,
    gust: f32,
    from: f32,
    sun: (String, String),
    /// Güneşli süre (saat)
    shine: f32,
    uv: f32,
}
#[derive(Clone, Default)]
struct Sky {
    temp: f32,
    feel: f32,
    wet: f32,
    dew: f32,
    wind: f32,
    gust: f32,
    from: f32,
    press: f32,
    cloud: f32,
    /// Görüş (m)
    sight: f32,
    code: i32,
    day: bool,
    /// Şu anki yerel saat ve dakika
    now: i64,
    min: i64,
    /// Bütün günlerin saatleri
    hours: Vec<Hour>,
    days: Vec<Day>,
}
impl Sky {
    fn ahead(&self) -> &[Hour] {
        let i = self.hours.iter().position(|h| h.t >= self.now).unwrap_or(0);
        &self.hours[i..]
    }
}
#[derive(Clone, Default)]
struct Air {
    aqi: f32,
    pm25: f32,
    pm10: f32,
    ozone: f32,
    /// Polen: kızılağaç, huş, çimen, zeytin, pelin (Avrupa dışında yok)
    pollen: [Option<f32>; 5],
}
struct Place {
    name: String,
    lat: f64,
    lon: f64,
    /// Bulunulan yer; konumla birlikte değişir
    here: bool,
    /// Alındığı an (ms)
    at: f64,
    sky: Option<Sky>,
    air: Option<Air>,
    wait: bool,
    err: String,
}
impl Place {
    fn new(name: String, lat: f64, lon: f64, here: bool) -> Place {
        Place { name, lat, lon, here, at: 0.0, sky: None, air: None, wait: false, err: String::new() }
    }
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
    /// 0 km/sa, 1 m/sn, 2 mil/sa
    speed: usize,
    metric: usize,
    /// Ayrıntısı açık gün
    day: Option<usize>,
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
    let v = |k: &str| n(c.get(k));
    let t = c.get("time").text();
    let now = stamp(t)?;
    let h = j.get("hourly");
    let hours = h.get("time").list().iter().enumerate().filter_map(|(i, t)| {
        let t = stamp(t.text())?;
        let f = |k: &str| n(h.get(k).at(i));
        Some(Hour {
            t: t.0 * 24 + t.1, temp: f("temperature_2m"), feel: f("apparent_temperature"), code: f("weather_code") as i32, rain: f("precipitation_probability"), mm: f("precipitation"), wind: f("wind_speed_10m"), wet: f("relative_humidity_2m"),
            day: f("is_day") > 0.0,
        })
    }).take(400).collect::<Vec<_>>();
    let d = j.get("daily");
    let hm = |j: &Json| j.text().get(11..16).unwrap_or("").to_string();
    let days = d.get("time").list().iter().enumerate().filter_map(|(i, t)| {
        let f = |k: &str| n(d.get(k).at(i));
        Some(Day {
            d: stamp(t.text())?.0, hi: f("temperature_2m_max"), lo: f("temperature_2m_min"), code: f("weather_code") as i32, rain: f("precipitation_probability_max"), mm: f("precipitation_sum"), wind: f("wind_speed_10m_max"), gust: f("wind_gusts_10m_max"),
            from: f("wind_direction_10m_dominant"), sun: (hm(d.get("sunrise").at(i)), hm(d.get("sunset").at(i))), shine: f("sunshine_duration") / 3600.0, uv: f("uv_index_max"),
        })
    }).take(14).collect::<Vec<_>>();
    if hours.is_empty() || days.is_empty() {
        return None;
    }
    Some(Sky {
        temp: v("temperature_2m"), feel: v("apparent_temperature"), wet: v("relative_humidity_2m"), dew: v("dew_point_2m"), wind: v("wind_speed_10m"), gust: v("wind_gusts_10m"), from: v("wind_direction_10m"), press: v("pressure_msl"),
        cloud: v("cloud_cover"), sight: v("visibility"), code: v("weather_code") as i32, day: v("is_day") > 0.0, now: now.0 * 24 + now.1, min: t.get(14..16).and_then(|m| m.parse().ok()).unwrap_or(0), hours, days,
    })
}
fn read_air(s: &str) -> Option<Air> {
    let j = Json::parse(s)?;
    let c = j.get("current");
    let f = |k: &str| c.get(k).num().map(|v| v as f32);
    Some(Air { aqi: f("european_aqi")?, pm25: f("pm2_5").unwrap_or(0.0), pm10: f("pm10").unwrap_or(0.0), ozone: f("ozone").unwrap_or(0.0), pollen: [f("alder_pollen"), f("birch_pollen"), f("grass_pollen"), f("olive_pollen"), f("ragweed_pollen")] })
}
/// Avrupa hava kalitesi ölçeği: (ad, renk)
fn grade(aqi: f32) -> (&'static str, Color) {
    match aqi as i32 {
        ..=20 => (lang("çok iyi", "good"), rgb(0x50c7a8)),
        21..=40 => (lang("iyi", "fair"), rgb(0x7ac74f)),
        41..=60 => (lang("orta", "moderate"), rgb(0xf0c419)),
        61..=80 => (lang("kötü", "poor"), rgb(0xf08a24)),
        81..=100 => (lang("çok kötü", "very poor"), rgb(0xd8443a)),
        _ => (lang("tehlikeli", "extremely poor"), rgb(0x8f3f97)),
    }
}
/// Ay evresi 0..1 (0 yeni ay, 0.5 dolunay)
fn moon(day: f64) -> f32 {
    ((day - 10_962.76) / 29.530_588).rem_euclid(1.0) as f32
}
fn wet(code: i32) -> bool {
    matches!(code, 51..=67 | 80..=82 | 95..=99)
}
fn snow(code: i32) -> bool {
    matches!(code, 71..=77 | 85 | 86)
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
        store("yer", &self.places.iter().map(|p| format!("{}\t{}\t{}\t{}", p.name.replace(['\t', '\n'], " "), p.lat, p.lon, p.here as u8)).collect::<Vec<_>>().join("\n"));
        store("ayar", &format!("{} {} {}", self.cur, self.fahr as u8, self.speed));
    }
    fn add(&mut self, name: String, lat: f64, lon: f64) {
        if let Some(i) = self.places.iter().position(|p| (p.lat - lat).abs() < 0.02 && (p.lon - lon).abs() < 0.02) {
            self.cur = i;
        } else if self.places.len() < MAX {
            self.places.push(Place::new(name, lat, lon, false));
            self.cur = self.places.len() - 1;
        } else {
            return toast(lang("En çok 8 şehir eklenebilir", "You can add up to 8 cities"));
        }
        self.save();
        self.ask_sky(self.cur);
    }
    /// Bulunulan yer listenin başında durur, yer değişince kendisi de değişir.
    fn set_here(&mut self, name: String, lat: f64, lon: f64) {
        match self.places.iter().position(|p| p.here) {
            Some(i) => {
                let p = &mut self.places[i];
                p.name = name;
                if (p.lat - lat).abs() > 0.04 || (p.lon - lon).abs() > 0.04 {
                    (p.lat, p.lon, p.at, p.sky, p.air) = (lat, lon, 0.0, None, None);
                }
            }
            None => {
                self.places.retain(|p| (p.lat - lat).abs() > 0.04 || (p.lon - lon).abs() > 0.04);
                self.places.insert(0, Place::new(name, lat, lon, true));
                self.places.truncate(MAX);
                self.cur = 0;
            }
        }
        self.save();
    }
    fn ask_sky(&mut self, i: usize) {
        let Some(p) = self.places.get_mut(i) else { return };
        if p.wait {
            return;
        }
        p.wait = true;
        p.err.clear();
let at = format!("latitude={:.3}&longitude={:.3}", p.lat, p.lon);
        fetch(i as u32, &format!("https://api.open-meteo.com/v1/forecast?{at}&current=temperature_2m,relative_humidity_2m,apparent_temperature,dew_point_2m,is_day,weather_code,cloud_cover,visibility,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m&hourly=temperature_2m,apparent_temperature,weather_code,precipitation_probability,precipitation,relative_humidity_2m,wind_speed_10m,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,sunshine_duration,uv_index_max,precipitation_sum,precipitation_probability_max,wind_speed_10m_max,wind_gusts_10m_max,wind_direction_10m_dominant&timezone=auto&forecast_days=14"));
        fetch(AIR + i as u32, &format!("https://air-quality-api.open-meteo.com/v1/air-quality?{at}&current=european_aqi,pm2_5,pm10,ozone,alder_pollen,birch_pollen,grass_pollen,olive_pollen,ragweed_pollen&timezone=auto"));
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
        match self.speed {
            1 => format!("{:.1} {}", k / 3.6, lang("m/sn", "m/s")),
            2 => format!("{:.0} {}", k / 1.609, lang("mil/sa", "mph")),
            _ => format!("{k:.0} {}", lang("km/sa", "km/h")),
        }
    }
    fn depth(&self, mm: f32) -> String {
        if self.fahr { format!("{:.2} in", mm / 25.4) } else { format!("{mm:.1} mm") }
    }
    fn clock(t: i64) -> String {
        let h = t.rem_euclid(24);
        if half_day() { format!("{} {}", (h + 11) % 12 + 1, if h < 12 { lang("öö", "am") } else { lang("ös", "pm") }) } else { format!("{h:02}:00") }
    }
    fn part(v: f32) -> String {
        format!("{}{v:.0}{}", lang("%", ""), lang("", "%"))
    }
    /// Önümüzdeki saatleri anlatan tek cümle
    fn story(&self, s: &Sky) -> String {
        let v = s.ahead();
        let bad = |h: &Hour| (wet(h.code) || snow(h.code)) && h.rain >= 35.0;
        let what = |h: &Hour| if snow(h.code) { lang("Kar", "Snow") } else if h.code >= 95 { lang("Fırtına", "Storms") } else { lang("Yağmur", "Rain") };
        let day: Vec<&Hour> = v.iter().take(18).collect();
        if let Some(h) = day.first().filter(|h| bad(h)) {
            return match day.iter().find(|x| !bad(x)) {
                Some(e) => format!("{} {} {}.", what(h), lang("şu saatte diniyor:", "stops around"), Self::clock(e.t)),
                None => format!("{} {}", what(h), lang("gün boyu sürecek.", "all day.")),
            };
        }
        if let Some(h) = day.iter().find(|h| bad(h)) {
            return format!("{} {} {}.", what(h), lang("bekleniyor, başlangıcı", "expected from"), Self::clock(h.t));
        }
        let (a, b) = (s.days[0].hi, s.days.get(1).map_or(s.days[0].hi, |d| d.hi));
        match (b - a).round() as i32 {
            3.. => lang("Yağış beklenmiyor. Yarın daha sıcak.", "No rain expected. Warmer tomorrow.").into(),
            ..=-3 => lang("Yağış beklenmiyor. Yarın daha soğuk.", "No rain expected. Colder tomorrow.").into(),
            _ => lang("Yağış beklenmiyor.", "No rain expected.").into(),
        }
    }
    /// Dikkat edilmesi gerekenler; resmî uyarı değil, tahminden çıkarılır.
    fn care(&self, s: &Sky) -> Vec<(&'static str, String)> {
        let mut v = vec![];
        let day: Vec<&Hour> = s.ahead().iter().take(24).collect();
        let low = day.iter().map(|h| h.feel).fold(f32::MAX, f32::min);
        let high = day.iter().map(|h| h.feel).fold(f32::MIN, f32::max);
        let d = &s.days[0];
        if d.gust.max(s.gust) >= 60.0 {
            v.push(("air", format!("{} {}", lang("Kuvvetli rüzgar, hamlesi", "Strong wind, gusts"), self.speed(d.gust.max(s.gust)))));
        }
        if day.iter().any(|h| h.code >= 95) {
            v.push(("thunderstorm", lang("24 saat içinde fırtına olabilir", "Thunderstorms possible within 24 hours").into()));
        }
        if day.iter().map(|h| h.mm).sum::<f32>() >= 25.0 {
            v.push(("rainy", lang("Çok yağış bekleniyor", "Heavy rain expected").into()));
        }
        if low <= -5.0 {
            v.push(("weather_snowy", format!("{} {}", lang("Don ve buzlanma, hissedilen", "Freezing, feels like"), self.deg(low))));
        } else if day.iter().map(|h| h.temp).fold(f32::MAX, f32::min) <= 0.0 {
            v.push(("weather_snowy", lang("Gece don olabilir", "Frost possible overnight").into()));
        }
        if high >= 36.0 {
            v.push(("thermostat", format!("{} {}", lang("Aşırı sıcak, hissedilen", "Extreme heat, feels like"), self.deg(high))));
        }
        if d.uv >= 8.0 {
            v.push(("wb_sunny", lang("UV çok yüksek, güneşten korun", "Very high UV, protect your skin").into()));
        }
        v
    }
    fn card(ui: &mut Ui, q: Rect, name: &str) {
        ui.fill(q, fade(BLACK, 0.18));
        ui.text(name, q.x + 12.0, q.y + 23.0, 14.0, true, fade(WHITE, 0.85), q.w - 24.0);
    }
    fn boxes(ui: &mut Ui, y: f32, v: &[(&str, String, String)]) -> f32 {
        let g = 8.0;
        let w = (ui.w - 38.0 - g) / 2.0;
        for (i, (a, b, c)) in v.iter().enumerate() {
            let q = Rect::new(19.0 + (i % 2) as f32 * (w + g), y + (i / 2) as f32 * 78.0, w, 70.0);
            ui.fill(q, fade(BLACK, 0.18));
            ui.text(a, q.x + 12.0, q.y + 22.0, 14.0, false, fade(WHITE, 0.8), w - 20.0);
            let e = ui.text(b, q.x + 11.0, q.y + 55.0, 27.0, false, WHITE, w - 20.0);
            ui.text(c, q.x + 18.0 + e, q.y + 55.0, 14.0, false, fade(WHITE, 0.8), w - e - 24.0);
        }
        y + v.len().div_ceil(2) as f32 * 78.0
    }
    fn wind_from(d: f32) -> &'static str {
        [lang("K", "N"), lang("KD", "NE"), lang("D", "E"), lang("GD", "SE"), lang("G", "S"), lang("GB", "SW"), lang("B", "W"), lang("KB", "NW")][((d + 22.5) / 45.0) as usize % 8]
    }
    fn uv_name(uv: f32) -> &'static str {
        match uv.round() as i32 {
            ..=2 => lang("düşük", "low"),
            3..=5 => lang("orta", "moderate"),
            6..=7 => lang("yüksek", "high"),
            _ => lang("çok yüksek", "very high"),
        }
    }
    /// 24 saatlik grafik: sıcaklık, yağış, rüzgar ya da nem
    fn chart(&self, ui: &mut Ui, y: f32, s: &Sky) {
        let q = Rect::new(19.0, y, ui.w - 38.0, 172.0);
        ui.fill(q, fade(BLACK, 0.18));
        let names = [lang("sıcaklık", "temperature"), lang("yağış", "rain"), lang("rüzgar", "wind"), lang("nem", "humidity")];
        let mut x = q.x + 12.0;
        for (i, n) in names.iter().enumerate() {
            let on = i == self.metric;
            let w = ui.text(n, x, q.y + 27.0, 15.5, on, if on { WHITE } else { fade(WHITE, 0.6) }, 110.0);
            ui.hit(Rect::new(x - 8.0, q.y, w + 16.0, 42.0), METRIC + i as u32);
            x += w + 16.0;
        }
        let v: Vec<&Hour> = s.ahead().iter().take(25).collect();
        if v.len() < 4 {
            return;
        }
        let val = |h: &Hour| [h.temp, h.rain, h.wind, h.wet][self.metric];
        let (mut lo, mut hi) = v.iter().fold((f32::MAX, f32::MIN), |a, h| (a.0.min(val(h)), a.1.max(val(h))));
        if self.metric != 0 {
            (lo, hi) = (0.0, if self.metric == 2 { hi.max(20.0) } else { 100.0 });
        }
        let (top, h) = (q.y + 68.0, 54.0);
        let at = |i: usize| (q.x + 20.0 + i as f32 * (q.w - 40.0) / (v.len() - 1) as f32, top + h - (val(v[i]) - lo) / (hi - lo).max(1.0) * h);
        for i in 0..v.len() - 1 {
            let (a, b) = (at(i), at(i + 1));
            // Çizginin altı hafif dolu
            ui.poly(&[[a.0, a.1], [b.0, b.1], [b.0, top + h + 6.0], [a.0, top + h + 6.0]], fade(WHITE, 0.16));
            ui.line(a, b, 2.2, WHITE);
        }
        for i in (0..v.len()).step_by(4) {
            let p = at(i);
            ui.disc(p.0, p.1, 3.3, WHITE);
            let t = match self.metric {
                0 => self.deg(v[i].temp),
                2 => self.speed(v[i].wind).split(' ').next().unwrap_or("").to_string(),
                _ => format!("{:.0}", val(v[i])),
            };
            ui.center(&t, p.0 + if self.metric == 0 { 2.0 } else { 0.0 }, p.1 - 9.0, 14.0, true, WHITE, 44.0);
            ui.icon(icon(v[i].code, v[i].day), p.0, q.y + 139.0, 17.0, fade(WHITE, 0.9));
            let c = Self::clock(v[i].t);
            ui.center(c.trim_end_matches(":00"), p.0, q.y + 164.0, 12.5, false, fade(WHITE, 0.8), 44.0);
        }
    }
    /// Güneşin yayı: doğuş, batış ve şimdiki yeri
    fn sun(ui: &mut Ui, y: f32, s: &Sky) -> f32 {
        let q = Rect::new(19.0, y, ui.w - 38.0, 132.0);
        Self::card(ui, q, lang("güneş", "sun"));
        let d = &s.days[0];
        let m = |t: &str| t.split_once(':').and_then(|(a, b)| Some(a.parse::<f32>().ok()? * 60.0 + b.parse::<f32>().ok()?)).unwrap_or(0.0);
        let (a, b) = (m(&d.sun.0), m(&d.sun.1));
        let now = s.now.rem_euclid(24) as f32 * 60.0 + s.min as f32;
        let (x0, x1, base) = (q.x + 36.0, q.x + q.w - 36.0, q.y + 100.0);
        let p = |f: f32| (x0 + (x1 - x0) * f, base - (f * std::f32::consts::PI).sin() * 62.0);
        let f = ((now - a) / (b - a).max(1.0)).clamp(0.0, 1.0);
        for i in 0..40 {
            let k = i as f32 / 40.0;
            ui.line(p(k), p(k + 0.025), 2.2, if k < f { rgb(0xffd23f) } else { fade(WHITE, 0.35) });
        }
        ui.line((q.x + 12.0, base), (q.x + q.w - 12.0, base), 1.2, fade(WHITE, 0.35));
        if now > a && now < b {
            let c = p(f);
            ui.disc(c.0, c.1, 11.0, fade(rgb(0xffd23f), 0.35));
            ui.disc(c.0, c.1, 7.0, rgb(0xffd23f));
        }
        ui.center(&d.sun.0, x0, base + 20.0, 15.0, false, WHITE, 70.0);
        ui.center(&d.sun.1, x1, base + 20.0, 15.0, false, WHITE, 70.0);
        let l = (b - a).max(0.0) as i32;
        ui.center(&format!("{} {} {} {}", l / 60, lang("sa", "h"), l % 60, lang("dk gündüz", "min of daylight")), q.cx(), base + 20.0, 14.0, false, fade(WHITE, 0.8), q.w - 140.0);
        y + 140.0
    }
    fn moon_card(ui: &mut Ui, y: f32, s: &Sky) -> f32 {
        let q = Rect::new(19.0, y, ui.w - 38.0, 92.0);
        Self::card(ui, q, lang("ay", "moon"));
        let f = moon(s.now as f64 / 24.0);
        let (x, cy, z) = (q.x + 48.0, q.y + 57.0, 25.0);
        ui.disc(x, cy, z, rgb(0x2b3350));
        // Aydınlık kısım yatay dilimlerle
        for i in -12..=12 {
            let yy = i as f32 * z / 12.5;
            let w = (z * z - yy * yy).max(0.0).sqrt();
            let k = (f * std::f32::consts::TAU).cos() * w;
            let (a, b) = if f < 0.5 { (k, w) } else { (-w, -k) };
            if b > a {
                ui.fill(Rect::new(x + a, cy + yy - 1.1, b - a, 2.3), rgb(0xf1efe2));
            }
        }
        let names = [lang("yeni ay", "new moon"), lang("büyüyen hilal", "waxing crescent"), lang("ilk dördün", "first quarter"), lang("büyüyen şişkin ay", "waxing gibbous"), lang("dolunay", "full moon"), lang("küçülen şişkin ay", "waning gibbous"), lang("son dördün", "last quarter"), lang("küçülen hilal", "waning crescent")];
        ui.text(names[((f * 8.0 + 0.5) as usize) % 8], q.x + 92.0, q.y + 54.0, 21.0, false, WHITE, q.w - 104.0);
        let full = (((0.5 - f).rem_euclid(1.0)) * 29.53).round() as i32;
        let s = if full == 0 { lang("bu gece dolunay", "full moon tonight").to_string() } else { format!("{} {} {}", lang("dolunaya", "full moon in"), full, lang("gün", "days")) };
        ui.text(&s, q.x + 92.0, q.y + 77.0, 14.5, false, fade(WHITE, 0.8), q.w - 104.0);
        y + 100.0
    }
    fn air_card(ui: &mut Ui, y: f32, a: &Air) -> f32 {
        let pollen: Vec<(&str, f32)> = [lang("kızılağaç", "alder"), lang("huş", "birch"), lang("çimen", "grass"), lang("zeytin", "olive"), lang("pelin", "ragweed")].into_iter().zip(a.pollen).filter_map(|(n, v)| Some((n, v.filter(|v| *v >= 1.0)?))).collect();
        let h = 112.0 + if pollen.is_empty() { 0.0 } else { 24.0 };
        let q = Rect::new(19.0, y, ui.w - 38.0, h);
        Self::card(ui, q, lang("hava kalitesi", "air quality"));
        let (n, _) = grade(a.aqi);
        let w = ui.text(&format!("{:.0}", a.aqi), q.x + 11.0, q.y + 58.0, 32.0, false, WHITE, 80.0);
        ui.text(n, q.x + 20.0 + w, q.y + 58.0, 20.0, false, WHITE, q.w - w - 30.0);
        let b = Rect::new(q.x + 12.0, q.y + 70.0, q.w - 24.0, 6.0);
        for i in 0..6 {
            ui.fill(Rect::new(b.x + i as f32 * b.w / 6.0, b.y, b.w / 6.0 - 1.5, b.h), grade(i as f32 * 20.0 + 10.0).1);
        }
        let k = (a.aqi / 120.0).clamp(0.0, 1.0);
        ui.disc(b.x + b.w * k, b.y + 3.0, 6.5, WHITE);
        ui.text(&format!("PM2.5 {:.0}   PM10 {:.0}   {} {:.0}", a.pm25, a.pm10, lang("ozon", "ozone"), a.ozone), q.x + 12.0, q.y + 99.0, 14.0, false, fade(WHITE, 0.85), q.w - 24.0);
        if !pollen.is_empty() {
            let s = pollen.iter().map(|p| format!("{} {:.0}", p.0, p.1)).collect::<Vec<_>>().join(", ");
            ui.text(&format!("{}: {s}", lang("polen", "pollen")), q.x + 12.0, q.y + 122.0, 14.0, false, fade(WHITE, 0.85), q.w - 24.0);
        }
        y + h + 8.0
    }
    fn today(&mut self, ui: &mut Ui, r: Rect, s: &Sky) {
        ui.clip(r);
        let y = r.y - self.scroll.step();
        let d = &s.days[0];
        ui.icon(icon(s.code, s.day), ui.w - 78.0, y + 62.0, 104.0, WHITE);
        ui.text(&self.deg(s.temp), 15.0, y + 98.0, 112.0, false, WHITE, ui.w - 150.0);
        ui.text(word(s.code), 19.0, y + 138.0, 28.0, false, WHITE, ui.w - 38.0);
        ui.text(&format!("{} {}   {} {}   {} {}", lang("en yüksek", "high"), self.deg(d.hi), lang("en düşük", "low"), self.deg(d.lo), lang("hissedilen", "feels"), self.deg(s.feel)), 19.0, y + 164.0, 16.0, false, fade(WHITE, 0.85), ui.w - 38.0);
        let n = ui.para(&self.story(s), 19.0, y + 192.0, 18.0, WHITE, ui.w - 38.0, 2) as f32;
        let mut y = y + 184.0 + n * 23.0 + 8.0;
        for (i, t) in self.care(s).into_iter().take(3) {
            let q = Rect::new(19.0, y, ui.w - 38.0, 40.0);
            ui.fill(q, fade(rgb(0xb3261e), 0.85));
            ui.icon(i, q.x + 22.0, q.cy(), 22.0, WHITE);
            ui.text(&t, q.x + 44.0, q.cy() + 6.0, 16.0, false, WHITE, q.w - 52.0);
            y += 46.0;
        }
        self.chart(ui, y, s);
        let y = y + 180.0;
        let sight = if s.sight >= 1000.0 { format!("{:.0} km", s.sight / 1000.0) } else { format!("{:.0} m", s.sight) };
        let y = Self::boxes(ui, y, &[
            (lang("rüzgar", "wind"), self.speed(s.wind), Self::wind_from(s.from).into()), (lang("rüzgar hamlesi", "gusts"), self.speed(s.gust), String::new()),
            (lang("yağış ihtimali", "chance of rain"), Self::part(d.rain), self.depth(d.mm)), (lang("nem", "humidity"), Self::part(s.wet), format!("{} {}", lang("çiy", "dew"), self.deg(s.dew))),
            ("UV", format!("{:.0}", d.uv), Self::uv_name(d.uv).into()), (lang("basınç", "pressure"), format!("{:.0}", s.press), "hPa".into()),
            (lang("görüş", "visibility"), sight, String::new()), (lang("bulut", "cloud cover"), Self::part(s.cloud), String::new()),
        ]);
        let y = match &self.places[self.cur].air {
            Some(a) => Self::air_card(ui, y, a),
            None => y,
        };
        let y = Self::sun(ui, y, s);
        let y = Self::moon_card(ui, y, s);
        ui.text("Open-Meteo.com (CC BY 4.0), CAMS", 19.0, y + 14.0, 12.5, false, fade(WHITE, 0.65), ui.w);
        self.scroll.max = (y + 28.0 + self.scroll.y - r.y - r.h).max(0.0);
        ui.unclip();
    }
    /// Saat satırı: saat, hava, hissedilen ve rüzgar, yağış, sıcaklık
    fn hour_row(&self, ui: &mut Ui, y: f32, h: &Hour) {
        ui.text(&Self::clock(h.t), 19.0, y + 32.0, 19.0, false, WHITE, 70.0);
        ui.icon(icon(h.code, h.day), 104.0, y + 25.0, 28.0, WHITE);
        ui.text(word(h.code), 128.0, y + 23.0, 15.5, false, WHITE, ui.w - 262.0);
        ui.text(&format!("{} {}, {}", lang("his.", "feels"), self.deg(h.feel), self.speed(h.wind)), 128.0, y + 42.0, 13.5, false, fade(WHITE, 0.75), ui.w - 262.0);
        if h.rain >= 5.0 {
            ui.icon("water_drop", ui.w - 124.0, y + 25.0, 15.0, fade(WHITE, 0.85));
            ui.text(&Self::part(h.rain), ui.w - 114.0, y + 30.0, 14.5, false, fade(WHITE, 0.85), 50.0);
        }
        let t = self.deg(h.temp);
        let w = ui.measure(&t, 26.0, false);
        ui.text(&t, ui.w - 19.0 - w, y + 34.0, 26.0, false, WHITE, 80.0);
    }
    fn hourly(&mut self, ui: &mut Ui, r: Rect, s: &Sky) {
        ui.clip(r);
        let mut y = r.y - self.scroll.step();
        let mut day = -1;
        for h in s.ahead().iter().take(72) {
            let d = h.t.div_euclid(24);
            if d != day {
                day = d;
                ui.text(if d == s.days[0].d { lang("bugün", "today") } else { week(d) }, 19.0, y + 28.0, 19.0, true, WHITE, ui.w);
                y += 38.0;
            }
            if y > r.y - 60.0 && y < r.y + r.h {
                self.hour_row(ui, y, h);
            }
            y += 54.0;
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
            if ui.hit(Rect::new(0.0, y, ui.w, 74.0), DAY + i as u32) {
                ui.fill(Rect::new(0.0, y, ui.w, 74.0), fade(BLACK, 0.18));
            }
            let name = match i {
                0 => lang("bugün", "today"),
                1 => lang("yarın", "tomorrow"),
                _ => week(d.d),
            };
            ui.text(name, 19.0, y + 32.0, 22.0, false, WHITE, 150.0);
            ui.text(word(d.code), 19.0, y + 54.0, 14.5, false, fade(WHITE, 0.85), 150.0);
            ui.icon(icon(d.code, true), 184.0, y + 32.0, 34.0, WHITE);
            ui.text(&if d.rain >= 5.0 { Self::part(d.rain) } else { String::new() }, 173.0, y + 65.0, 13.0, false, fade(WHITE, 0.85), 50.0);
            let (x0, w) = (ui.w - 142.0, 84.0);
            let f = |t: f32| (t - lo) / (hi - lo).max(1.0) * w;
            let n = self.deg(d.lo);
            let nw = ui.measure(&n, 18.0, false);
            ui.text(&n, x0 - 8.0 - nw, y + 42.0, 18.0, false, fade(WHITE, 0.75), 50.0);
            ui.fill(Rect::new(x0, y + 33.0, w, 5.0), fade(BLACK, 0.22));
            ui.fill(Rect::new(x0 + f(d.lo), y + 33.0, (f(d.hi) - f(d.lo)).max(5.0), 5.0), WHITE);
            ui.text(&self.deg(d.hi), x0 + w + 9.0, y + 42.0, 18.0, true, WHITE, 50.0);
        }
        self.scroll.max = (s.days.len() as f32 * 74.0 - r.h).max(0.0);
        ui.unclip();
    }
    /// Bir günün bütün ayrıntısı
    fn one_day(&mut self, ui: &mut Ui, r: Rect, s: &Sky, k: usize) {
        let Some(d) = s.days.get(k) else { return };
        ui.clip(r);
        let y = r.y - self.scroll.step();
        ui.icon(icon(d.code, true), ui.w - 66.0, y + 42.0, 72.0, WHITE);
        ui.text(&format!("{} / {}", self.deg(d.hi), self.deg(d.lo)), 17.0, y + 54.0, 50.0, false, WHITE, ui.w - 130.0);
        ui.text(word(d.code), 19.0, y + 84.0, 21.0, false, WHITE, ui.w - 130.0);
        let sun = format!("{:.0} {}", d.shine, lang("saat", "hours"));
        let y = Self::boxes(ui, y + 104.0, &[
            (lang("yağış ihtimali", "chance of rain"), Self::part(d.rain), self.depth(d.mm)), (lang("rüzgar", "wind"), self.speed(d.wind), Self::wind_from(d.from).into()),
            ("UV", format!("{:.0}", d.uv), Self::uv_name(d.uv).into()), (lang("güneşli süre", "sunshine"), sun, String::new()),
            (lang("gün doğumu", "sunrise"), d.sun.0.clone(), String::new()), (lang("gün batımı", "sunset"), d.sun.1.clone(), String::new()),
        ]) + 6.0;
        let v: Vec<&Hour> = s.hours.iter().filter(|h| h.t.div_euclid(24) == d.d).collect();
        for (i, h) in v.iter().enumerate() {
            let y = y + i as f32 * 54.0;
            if y > r.y - 60.0 && y < r.y + r.h {
                self.hour_row(ui, y, h);
            }
        }
        self.scroll.max = (y + v.len() as f32 * 54.0 + self.scroll.y - r.y - r.h + 10.0).max(0.0);
        ui.unclip();
    }
    /// Arkadaki canlı gökyüzü: yıldız, güneş, bulut, yağmur, kar
    fn scene(ui: &mut Ui, s: &Sky) {
        let still = saver();
        let t = if still { 0.0 } else { now() as f32 };
        let (w, h) = (ui.w, ui.h);
        let rnd = |i: u32, k: u32| {
            let x = (i.wrapping_mul(374_761_393) ^ k.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
            ((x ^ x >> 15) & 0xffff) as f32 / 65_535.0
        };
        let clear = matches!(s.code, 0..=2);
        if !s.day && clear {
            for i in 0..46 {
                let b = 0.35 + 0.35 * (t * 1.3 + i as f32 * 1.7).sin();
                ui.disc(rnd(i, 1) * w, rnd(i, 2) * h * 0.75, 0.8 + rnd(i, 3), fade(WHITE, b));
            }
        }
        if s.day && clear {
            for k in 0..4 {
                ui.disc(w - 40.0, 20.0, 90.0 + k as f32 * 52.0 + (t * 0.5 + k as f32).sin() * 6.0, fade(WHITE, 0.055));
            }
        }
        let clouds = match s.code {
            0 => 0,
            1 => 2,
            2 => 4,
            _ => 7,
        };
        for i in 0..clouds {
            let z = 34.0 + rnd(i, 4) * 40.0;
            let x = (rnd(i, 5) * (w + 240.0) + t * (3.0 + rnd(i, 6) * 5.0)).rem_euclid(w + 240.0) - 120.0;
            let y = 30.0 + rnd(i, 7) * h * 0.42;
            for (dx, dy, k) in [(-0.9, 0.25, 0.7), (0.0, 0.0, 1.0), (0.95, 0.2, 0.75)] {
                ui.disc(x + dx * z, y + dy * z, z * k, fade(WHITE, 0.05));
            }
        }
        if wet(s.code) {
            let n = if matches!(s.code, 51..=61 | 80) { 34 } else { 70 };
            for i in 0..n {
                let v = 420.0 + rnd(i, 8) * 260.0;
                let y = (rnd(i, 9) * h + t * v).rem_euclid(h + 30.0) - 20.0;
                let x = rnd(i, 10) * (w + 40.0) - y * 0.06;
                ui.line((x, y), (x - 1.6, y + 15.0), 1.2, fade(WHITE, 0.26));
            }
            if s.code >= 95 && (t * 0.37).fract() < 0.035 {
                ui.fill(Rect::new(0.0, 0.0, w, h), fade(WHITE, 0.22));
            }
        }
        if snow(s.code) {
            for i in 0..54 {
                let y = (rnd(i, 11) * h + t * (26.0 + rnd(i, 12) * 34.0)).rem_euclid(h + 10.0) - 5.0;
                ui.disc(rnd(i, 13) * w + (t * 0.8 + i as f32).sin() * 9.0, y, 1.3 + rnd(i, 14) * 2.2, fade(WHITE, 0.6));
            }
        }
        if !still && s.code != 0 || (!still && !s.day) {
            wake(if wet(s.code) || snow(s.code) { 0.03 } else { 0.06 });
        }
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
        if !here() {
            let q = Rect::new(19.0, y, ui.w - 38.0, 58.0);
            let down = ui.hit(q, HERE);
            ui.fill(q, if down { fade(ui.accent, 0.7) } else { ui.accent });
            ui.icon("public", q.x + 26.0, q.cy(), 24.0, WHITE);
            ui.text(lang("Bulunduğum yerin havasını göster", "Show the weather where I am"), q.x + 50.0, q.cy() + 6.0, 17.0, false, WHITE, q.w - 60.0);
            y += 68.0;
        }
        for (i, p) in self.places.iter().enumerate() {
            let q = Rect::new(19.0, y, ui.w - 38.0, 74.0);
            let down = ui.hit(q, CITY + i as u32);
            let (a, _) = p.sky.as_ref().map_or((fade(ui.fg, 0.14), BLACK), |s| tones(s.code, s.day));
            ui.fill(q, if down { ui.accent } else { a });
            let ink = if p.sky.is_some() || down { WHITE } else { ui.fg };
            ui.text(&p.name, q.x + 13.0, y + 32.0, 23.0, false, ink, q.w - 170.0);
            let s = p.sky.as_ref().map_or("…", |s| word(s.code));
            let s = if p.here { format!("{}, {s}", lang("bulunduğum yer", "my location")) } else { s.into() };
            ui.text(&s, q.x + 13.0, y + 56.0, 15.0, false, fade(ink, 0.85), q.w - 150.0);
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
        // Birimler ilk açılışta ülkeye göre gelir.
        let miles = country().is_some_and(|c| matches!(c.as_str(), "US" | "GB" | "LR"));
        let at = |i: usize| v.get(i).copied().unwrap_or(if i == 1 { fahrenheit() as u32 } else if i == 2 && miles { 2 } else { 0 });
        let places: Vec<Place> = load("yer").unwrap_or_default().lines().filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            Some(Place::new(p.first()?.to_string(), p.get(1)?.parse().ok()?, p.get(2)?.parse().ok()?, p.get(3) == Some(&"1")))
        }).take(MAX).collect();
        let cur = (at(0) as usize).min(places.len().saturating_sub(1));
        Weather { places, cur, tab: 0, bar: Bar::default(), scroll: Scroll::default(), list: false, found: vec![], seek: 0, fahr: at(1) > 0, speed: at(2).min(2) as usize, metric: 0, day: None, side: wp::Swipe::default() }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        // Bulunulan yer WinKaroid'den gelir; izin yoksa orada seçili şehir kullanılır.
        if here() {
            if let Some((n, a, b)) = city().filter(|c| !self.places.iter().any(|p| p.here && p.name == c.0 && (p.lat - c.1).abs() < 0.001)) {
                self.set_here(n, a, b);
            }
        } else if self.places.is_empty() && self.seek == 0 {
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
        if let Some(s) = &sky {
            Self::scene(ui, s);
        }
        (ui.fg, ui.dim, ui.bg, ui.dark) = (WHITE, fade(WHITE, 0.75), rgb(0x101820), true);
        let low = ui.h - ui.bottom - BAR;
        let names = [lang("şimdi", "now"), lang("saatlik", "hourly"), lang("14 gün", "14 days")];
        let head = format!("{}{}", upper(&name), if wait { "  …" } else { "" });
        let y = ui.top
            + match (self.day, &sky) {
                (Some(k), Some(s)) => wp::title(ui, &head, s.days.get(k).map_or("", |d| if k == 0 { lang("bugün", "today") } else { week(d.d) }), ui.top),
                _ => wp::pivot(ui, &head, &names, self.tab, ui.top, TAB),
            };
        let r = Rect::new(0.0, y, ui.w, low - y);
        match &sky {
            Some(s) if self.day.is_some() => {
                // Gün ayrıntısında büyük başlık günün adıdır.
                let k = self.day.unwrap_or(0);
                self.one_day(ui, r, s, k);
            }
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
        let w = [lang("km/sa", "km/h"), lang("m/sn", "m/s"), lang("mil/sa", "mph")][self.speed];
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
        if d != 0 && self.day.is_none() && !self.list && !self.places.is_empty() {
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
            WIND => self.speed = (self.speed + 1) % 3,
            HERE => locate(),
            DAY.. => {
                self.day = Some((id - DAY) as usize);
                self.scroll.top();
            }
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
            METRIC.. => self.metric = ((id - METRIC) as usize).min(3),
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
        if id >= AIR {
            if let (Some(p), Ok(s)) = (self.places.get_mut((id - AIR) as usize), &r) {
                p.air = read_air(s);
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
    fn live(&mut self, e: Live) {
        match e {
            Live::Place(Ok((n, a, b))) => {
                self.set_here(n, a, b);
                (self.list, self.seek) = (false, 0);
                self.cur = 0;
            }
            Live::Place(Err(2)) => toast(lang("Telefonun konumu kapalı", "Location is off on the phone")),
            Live::Place(Err(_)) => toast(lang("Konum izni verilmedi, şehir ekleyebilirsin", "No location permission, you can add a city")),
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        if self.bar.close() {
            return true;
        }
        if self.day.take().is_some() {
            self.scroll.top();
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
        assert_eq!((k.hours.len(), k.ahead().len(), k.ahead()[0].temp, k.ahead()[0].rain, k.days[0].d, k.days[0].sun.1.as_str()), (3, 2, 2.0, 0.0, 20_820, "17:31"));
        // 2027-01-22 dolunay
        assert!((moon(20_840.5) - 0.5).abs() < 0.03, "{}", moon(20_840.5));
        let a = read_air(r#"{"current":{"european_aqi":42,"pm10":20.5,"grass_pollen":null}}"#).unwrap();
        assert_eq!((a.aqi, a.pollen[2]), (42.0, None));
        for bad in ["{}", "", "[]", r#"{"current":{"time":"x"}}"#] {
            assert!(read(bad).is_none());
        }
        assert_eq!(code("İz mir"), "%C4%B0z%20mir");
    }
}
