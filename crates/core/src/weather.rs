//! Hava durumu (Open-Meteo) ve döviz (Frankfurter) yanıtlarını okur. Ağ erişimi platform katmanındadır.
use crate::tr::l;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
    depth: u8,
}

impl Json {
    pub fn parse(s: &str) -> Option<Json> {
        let mut r = Reader { b: s.as_bytes(), i: 0, depth: 0 };
        let v = r.value()?;
        r.space();
        (r.i == r.b.len()).then_some(v)
    }
    pub fn get(&self, k: &str) -> Option<&Json> {
        match self {
            Json::Obj(v) => v.iter().find(|x| x.0 == k).map(|x| &x.1),
            _ => None,
        }
    }
    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    pub fn text(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    pub fn list(&self) -> &[Json] {
        if let Json::Arr(v) = self { v } else { &[] }
    }
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        self.space();
        (self.b.get(self.i) == Some(&c)).then(|| self.i += 1)
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn value(&mut self) -> Option<Json> {
        self.space();
        if self.depth > 30 {
            return None;
        }
        self.depth += 1;
        let v = match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut v = vec![];
                if self.eat(b'}').is_none() {
                    loop {
                        self.space();
                        let k = self.string()?;
                        self.eat(b':')?;
                        v.push((k, self.value()?));
                        if self.eat(b',').is_none() {
                            self.eat(b'}')?;
                            break;
                        }
                    }
                }
                Json::Obj(v)
            }
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                if self.eat(b']').is_none() {
                    loop {
                        v.push(self.value()?);
                        if self.eat(b',').is_none() {
                            self.eat(b']')?;
                            break;
                        }
                    }
                }
                Json::Arr(v)
            }
            b'"' => Json::Str(self.string()?),
            b't' => self.word("true", Json::Bool(true))?,
            b'f' => self.word("false", Json::Bool(false))?,
            b'n' => self.word("null", Json::Null)?,
            _ => {
                let a = self.i;
                while self.b.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.i += 1;
                }
                Json::Num(std::str::from_utf8(&self.b[a..self.i]).ok()?.parse().ok()?)
            }
        };
        self.depth -= 1;
        Some(v)
    }
    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut out = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'u' => {
                            let hex = |r: &Self, i: usize| u32::from_str_radix(std::str::from_utf8(r.b.get(i..i + 4)?).ok()?, 16).ok();
                            let mut c = hex(self, self.i)?;
                            self.i += 4;
                            // Emoji gibi karakterler iki parça hâlinde gelir.
                            if (0xd800..0xdc00).contains(&c) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                if let Some(d) = hex(self, self.i + 2).filter(|d| (0xdc00..0xe000).contains(d)) {
                                    self.i += 6;
                                    c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00);
                                }
                            }
                            char::from_u32(c).unwrap_or(' ')
                        }
                        b'r' | b'b' | b'f' => ' ',
                        c => c as char,
                    };
                    out.extend(ch.to_string().as_bytes());
                }
                c => out.push(c),
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sky {
    Clear,
    Partly,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
}

/// WMO hava kodu
pub fn sky(code: u8) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        3 => Sky::Cloud,
        45 | 48 => Sky::Fog,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        51..=67 | 80..=82 => Sky::Rain,
        _ => Sky::Cloud,
    }
}

pub fn describe(code: u8) -> &'static str {
    match code {
        0 => l("Açık", "Clear"),
        1 => l("Az bulutlu", "Mostly clear"),
        2 => l("Parçalı bulutlu", "Partly cloudy"),
        3 => l("Kapalı", "Overcast"),
        45 | 48 => l("Sisli", "Fog"),
        51..=57 => l("Çisenti", "Drizzle"),
        61 | 80 => l("Hafif yağmur", "Light rain"),
        63 | 81 => l("Yağmurlu", "Rain"),
        65 | 82 => l("Kuvvetli yağmur", "Heavy rain"),
        66 | 67 => l("Donan yağmur", "Freezing rain"),
        71 | 85 => l("Hafif kar", "Light snow"),
        73..=77 => l("Karlı", "Snow"),
        86 => l("Yoğun kar", "Heavy snow"),
        95..=99 => l("Fırtına", "Thunderstorm"),
        _ => l("Bulutlu", "Cloudy"),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub humidity: u8,
    pub wind: f32,
    pub code: u8,
    pub day: bool,
    pub uv: f32,
    /// (saat, sıcaklık, kod, yağış %)
    pub hours: Vec<(u8, f32, u8, u8)>,
    /// (1970'ten gün, kod, en yüksek, en düşük, yağış %)
    pub days: Vec<(i64, u8, f32, f32, u8)>,
    /// Gece yarısından dakika
    pub sunrise: u32,
    pub sunset: u32,
}

pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day\
         &hourly=temperature_2m,weather_code,precipitation_probability\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset,uv_index_max\
         &timezone=auto&forecast_days=7"
    )
}

pub fn city_url(name: &str) -> String {
    let q: String = name
        .trim()
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("https://geocoding-api.open-meteo.com/v1/search?name={q}&count=8&format=json&language={}", l("tr", "en"))
}

pub const RATES_URL: &str = "https://api.frankfurter.dev/v1/latest?base=EUR";

fn date(s: &str) -> Option<i64> {
    let mut p = s.get(..10)?.split('-').map(|x| x.parse::<i64>().ok());
    Some(days_from(p.next()??, p.next()??, p.next()??))
}
fn minutes(s: &str) -> Option<u32> {
    let (h, m) = s.split_once('T')?.1.split_once(':')?;
    Some(h.parse::<u32>().ok()? * 60 + m.get(..2)?.parse::<u32>().ok()?)
}

impl Weather {
    pub fn parse(s: &str) -> Option<Weather> {
        let j = Json::parse(s)?;
        let c = j.get("current")?;
        let n = |k: &str| c.get(k).and_then(Json::num);
        let mut w = Weather {
            temp: n("temperature_2m")? as f32,
            feels: n("apparent_temperature").unwrap_or(n("temperature_2m")?) as f32,
            humidity: n("relative_humidity_2m").unwrap_or(0.0) as u8,
            wind: n("wind_speed_10m").unwrap_or(0.0) as f32,
            code: n("weather_code")? as u8,
            day: n("is_day").unwrap_or(1.0) > 0.5,
            ..Weather::default()
        };
        let now = c.get("time")?.text()?;
        let (h, d) = (j.get("hourly")?, j.get("daily")?);
        let at = |o: &Json, k: &str, i: usize| o.get(k).and_then(|x| x.list().get(i)).and_then(Json::num);
        for (i, t) in h.get("time")?.list().iter().enumerate() {
            let t = t.text()?;
            // Aynı biçimdeki ISO tarihleri sözlük sırasıyla karşılaştırılabilir.
            if t.get(..13)? >= now.get(..13)? && w.hours.len() < 24 {
                let hour = (minutes(t)? / 60) as u8;
                let pop = at(h, "precipitation_probability", i).unwrap_or(0.0) as u8;
                // Uçtaki saatler boş (null) gelebilir; bir eksik değer bütün havayı düşürmesin.
                if let (Some(t), Some(c)) = (at(h, "temperature_2m", i), at(h, "weather_code", i)) {
                    w.hours.push((hour, t as f32, c as u8, pop));
                }
            }
        }
        for (i, t) in d.get("time")?.list().iter().enumerate() {
            let pop = at(d, "precipitation_probability_max", i).unwrap_or(0.0) as u8;
            let get = |k| at(d, k, i);
            if let (Some(hi), Some(lo), Some(c), Some(k)) = (get("temperature_2m_max"), get("temperature_2m_min"), get("weather_code"), t.text().and_then(date)) {
                w.days.push((k, c as u8, hi as f32, lo as f32, pop));
            }
        }
        w.uv = at(d, "uv_index_max", 0).unwrap_or(0.0) as f32;
        let sun = |k: &str| d.get(k).and_then(|x| x.list().first()).and_then(Json::text).and_then(minutes);
        w.sunrise = sun("sunrise").unwrap_or(0);
        w.sunset = sun("sunset").unwrap_or(0);
        Some(w)
    }

    /// Yedek servis (MET Norway, locationforecast/2.0). `offset`: yerel saat farkı (sn)
    pub fn parse_met(s: &str, now_ms: i64, offset: i32, lat: f64, lon: f64) -> Option<Weather> {
        let j = Json::parse(s)?;
        let list = j.get("properties")?.get("timeseries")?.list();
        let now = now_ms / 1000;
        let mut w = Weather::default();
        let mut first = true;
        for x in list {
            let t = x.get("time").and_then(Json::text).and_then(|t| Some(date(t)? * 86_400 + minutes(t)? as i64 * 60));
            let (Some(t), Some(d)) = (t, x.get("data")) else { continue };
            if t < now - 3600 {
                continue;
            }
            let Some(i) = d.get("instant").and_then(|x| x.get("details")) else { continue };
            let n = |k: &str| i.get(k).and_then(Json::num);
            let Some(temp) = n("air_temperature") else { continue };
            let next = d.get("next_1_hours").or(d.get("next_6_hours")).or(d.get("next_12_hours"));
            let code = next.and_then(|x| x.get("summary")?.get("symbol_code")?.text()).map_or(3, met_code);
            let mm = next.and_then(|x| x.get("details")?.get("precipitation_amount")?.num()).unwrap_or(0.0);
            let pop = if mm >= 0.5 { 80 } else if mm > 0.0 { 40 } else { 0 };
            let local = t + offset as i64;
            if std::mem::take(&mut first) {
                w.temp = temp as f32;
                w.humidity = n("relative_humidity").unwrap_or(0.0) as u8;
                w.wind = n("wind_speed").unwrap_or(0.0) as f32 * 3.6;
                w.code = code;
                w.uv = n("ultraviolet_index_clear_sky").unwrap_or(0.0) as f32;
                // Rüzgârla hissedilen sıcaklık (soğukta)
                let v = w.wind.max(4.8).powf(0.16);
                w.feels = if temp < 10.0 { 13.12 + 0.6215 * w.temp + (0.3965 * w.temp - 11.37) * v } else { w.temp };
                (w.sunrise, w.sunset) = sun(local.div_euclid(86_400), lat, lon, offset);
                let m = (local.rem_euclid(86_400) / 60) as u32;
                w.day = m >= w.sunrise && m < w.sunset;
            }
            if w.hours.len() < 24 {
                w.hours.push(((local.rem_euclid(86_400) / 3600) as u8, temp as f32, code, pop));
            }
            let (day, hour) = (local.div_euclid(86_400), local.rem_euclid(86_400) / 3600);
            let room = w.days.len() < 7;
            match w.days.iter_mut().find(|d| d.0 == day) {
                Some(d) => {
                    d.2 = d.2.max(temp as f32);
                    d.3 = d.3.min(temp as f32);
                    d.4 = d.4.max(pop);
                    if (11..=15).contains(&hour) {
                        d.1 = code;
                    }
                }
                None if room => w.days.push((day, code, temp as f32, temp as f32, pop)),
                None => {}
            }
        }
        (!first).then_some(w)
    }
}

fn met_code(s: &str) -> u8 {
    let has = |x: &str| s.contains(x);
    match () {
        _ if has("thunder") => 95,
        _ if has("sleet") => 66,
        _ if has("snow") => if has("light") { 71 } else { 73 },
        _ if has("rain") => if has("heavy") { 65 } else if has("light") { 61 } else { 63 },
        _ if has("fog") => 45,
        _ if has("clearsky") => 0,
        _ if has("fair") => 1,
        _ if has("partly") => 2,
        _ => 3,
    }
}
pub fn met_url(lat: f64, lon: f64) -> String {
    format!("https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={lat:.3}&lon={lon:.3}")
}

/// Güneşin doğuşu ve batışı (gece yarısından dakika, yerel saat)
pub fn sun(day: i64, lat: f64, lon: f64, offset: i32) -> (u32, u32) {
    let (y, ..) = civil(day);
    let n = (day - days_from(y, 1, 1)) as f64;
    let g = std::f64::consts::TAU / 365.0 * (n + 0.5);
    let eq = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin();
    let la = lat.to_radians();
    let ha = ((90.833f64.to_radians().cos() / (la.cos() * dec.cos())) - la.tan() * dec.tan()).clamp(-1.0, 1.0).acos().to_degrees();
    let f = |h: f64| ((720.0 - 4.0 * (lon + h) - eq + offset as f64 / 60.0).rem_euclid(1440.0)) as u32;
    (f(ha), f(-ha))
}

/// Arama sonucu şehirler: (görünen ad, enlem, boylam)
pub fn cities(s: &str) -> Vec<(String, f64, f64)> {
    let Some(j) = Json::parse(s) else { return vec![] };
    let list = j.get("results").map(Json::list).unwrap_or(&[]);
    list.iter()
        .filter_map(|c| {
            let t = |k: &str| c.get(k).and_then(Json::text);
            let mut name = t("name")?.to_string();
            for x in [t("admin1"), t("country")].into_iter().flatten().filter(|x| Some(*x) != t("name")) {
                name = format!("{name}, {x}");
            }
            Some((name, c.get("latitude")?.num()?, c.get("longitude")?.num()?))
        })
        .collect()
}

/// 1 EUR karşılığı kurlar ve tarihi
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rates {
    pub date: String,
    pub per_eur: Vec<(String, f64)>,
}
impl Rates {
    pub fn parse(s: &str) -> Option<Rates> {
        let j = Json::parse(s)?;
        let Json::Obj(v) = j.get("rates")? else { return None };
        let per_eur = v.iter().filter_map(|(k, x)| Some((k.clone(), x.num()?))).collect();
        Some(Rates { date: j.get("date")?.text()?.into(), per_eur })
    }
    pub fn rate(&self, from: &str, to: &str) -> Option<f64> {
        let e = |c: &str| if c == "EUR" { Some(1.0) } else { self.per_eur.iter().find(|x| x.0 == c).map(|x| x.1) };
        Some(e(to)? / e(from)?)
    }
}

/// 1970-01-01'den bu yana gün (miladi takvim)
pub fn days_from(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn civil(z: i64) -> (i64, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as u8, (doy - (153 * mp + 2) / 5 + 1) as u8)
}
/// 0 = Pazar
pub fn weekday(days: i64) -> u8 {
    (days + 4).rem_euclid(7) as u8
}

#[cfg(test)]
pub const SAMPLE: &str = r#"{"current":{"time":"2026-12-30T09:30","temperature_2m":7.4,"apparent_temperature":4.1,"relative_humidity_2m":81,"wind_speed_10m":14.2,"weather_code":61,"is_day":1},
"hourly":{"time":["2026-12-30T08:00","2026-12-30T09:00","2026-12-30T10:00"],"temperature_2m":[6,7,-2.5],"weather_code":[3,61,80],"precipitation_probability":[10,60,null]},
"daily":{"time":["2026-12-30","2026-12-31"],"weather_code":[61,3],"temperature_2m_max":[9.1,8],"temperature_2m_min":[3,-1],"precipitation_probability_max":[70,5],"sunrise":["2026-12-30T08:21","x"],"sunset":["2026-12-30T17:44","x"],"uv_index_max":[1.2,1.0]}}"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weather() {
        let w = Weather::parse(SAMPLE).unwrap();
        assert_eq!((w.temp, w.humidity, w.code, w.sunrise, w.sunset), (7.4, 81, 61, 501, 1064));
        assert_eq!(w.hours, vec![(9, 7.0, 61, 60), (10, -2.5, 80, 0)]);
        assert_eq!((w.days.len(), weekday(w.days[0].0)), (2, 3));
        // Boş değerler havayı bozmaz
        let holes = SAMPLE.replace("[6,7,-2.5]", "[6,null,-2.5]").replace("[9.1,8]", "[9.1,null]");
        let w = Weather::parse(&holes).unwrap();
        assert_eq!((w.hours.len(), w.days.len()), (1, 1));
        assert!(Weather::parse("{\"error\":true}").is_none() && Weather::parse("<html>").is_none());
    }
    #[test]
    fn backup_service() {
        let s = r#"{"properties":{"timeseries":[
            {"time":"2026-12-30T06:00:00Z","data":{"instant":{"details":{"air_temperature":4.0,"relative_humidity":80.0,"wind_speed":5.0}},"next_1_hours":{"summary":{"symbol_code":"lightrain"},"details":{"precipitation_amount":0.3}}}},
            {"time":"2026-12-30T10:00:00Z","data":{"instant":{"details":{"air_temperature":9.0}},"next_1_hours":{"summary":{"symbol_code":"partlycloudy_day"}}}},
            {"time":"2026-12-31T10:00:00Z","data":{"instant":{"details":{"air_temperature":2.0}}}}]}}"#;
        let now = (days_from(2026, 12, 30) * 86_400 + 6 * 3600) * 1000;
        let w = Weather::parse_met(s, now, 10_800, 41.01, 28.98).unwrap();
        assert_eq!((w.temp, w.code, w.hours[0], w.hours[1].0), (4.0, 61, (9, 4.0, 61, 40), 13));
        assert_eq!((w.days.len(), w.days[0].1, w.days[0].2, w.days[0].3), (2, 2, 9.0, 4.0));
        // İstanbul, 30 Aralık: yaklaşık 08.28 - 17.45
        assert!((500..=516).contains(&w.sunrise) && (1056..=1074).contains(&w.sunset), "{} {}", w.sunrise, w.sunset);
        assert!(w.day);
    }
    #[test]
    fn json_and_dates() {
        let r = Rates::parse(r#"{"amount":1.0,"base":"EUR","date":"2026-12-29","rates":{"TRY":50.0,"USD":1.25}}"#).unwrap();
        assert_eq!(r.rate("USD", "TRY"), Some(40.0));
        assert_eq!(cities(r#"{"results":[{"name":"\u0130zmir","latitude":38.4,"longitude":27.1,"country":"Türkiye","admin1":"İzmir"}]}"#)[0].0, "İzmir, Türkiye");
        assert!(Json::parse(&"[".repeat(5000)).is_none());
        for d in [-800_000, -1, 0, 59, 20_817, 999_999] {
            let (y, m, k) = civil(d);
            assert_eq!(days_from(y, m as i64, k as i64), d);
        }
        assert_eq!(days_from(2026, 12, 30), 20_817);
        assert_eq!(city_url("Şanlı urfa").split("name=").nth(1).unwrap().split('&').next(), Some("%C5%9Eanl%C4%B1%20urfa"));
    }
}
