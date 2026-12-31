//! 4.1'in kutuları: grafikler, saatler ve bir bakışta özetler. Süs yok; her biri bir soruya yanıt verir.
use super::*;

/// 0..1 arası noktalardan yumuşak eğri (Catmull-Rom)
fn smooth_line(p: &[f32], n: usize) -> Vec<f32> {
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    (0..=n)
        .map(|k| {
            let x = k as f32 / n as f32 * (p.len() - 1) as f32;
            let (i, f) = (x.floor() as isize, x.fract());
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let y = 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
            y.clamp(b.min(c) - 0.03, b.max(c) + 0.03)
        })
        .collect()
}

/// Altı aşağı doğru solan eğri. `v`: 0 (alt) - 1 (üst); alan tasarım birimiyle verilir.
fn area(q: &Q, cv: &mut Canvas, v: &[f32], (x, y, w, h): (f32, f32, f32, f32)) {
    if v.len() < 2 {
        return;
    }
    let n = ((w / 5.0) as usize).clamp(12, 96);
    let line = smooth_line(v, n);
    let at = |i: usize| q.p(x + w * i as f32 / n as f32, y + h * (1.0 - line[i]));
    let low = q.p(0.0, y + h).1;
    const B: usize = 16;
    for i in 0..n {
        let (a, b) = (at(i), at(i + 1));
        for k in 0..B {
            let (f, g) = (k as f32 / B as f32, (k + 1) as f32 / B as f32);
            let m = |p: (f32, f32), f: f32| (p.0, p.1 + (low - p.1) * f);
            cv.poly(&[m(a, f), m(b, f), m(b, g), m(a, g)], q.ink.a(0.30 * (1.0 - (f + g) / 2.0)));
        }
    }
    let z = 2.6 * q.u;
    for i in 0..n {
        cv.line(at(i), at(i + 1), z, q.ink);
        cv.disc(at(i).0, at(i).1, z / 2.0, q.ink);
    }
}
fn dot(q: &Q, cv: &mut Canvas, x: f32, y: f32) {
    let (px, py) = q.p(x, y);
    cv.disc(px, py, 9.0 * q.u, q.ink.a(0.28));
    cv.disc(px, py, 4.8 * q.u, q.ink);
}
/// Yuvarlak uçlu dik çubuk
fn pill(q: &Q, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, k: f32) {
    let (px, py) = q.p(x, y);
    let was = cv.shape;
    cv.shape = 2;
    let r = Rect::new(px, py, w * q.u, h.max(w) * q.u);
    cv.tile(r, (w * 0.5 * q.u).min(r.w / 2.0), q.ink.a(k), None);
    cv.shape = was;
}
/// Soluk yazı
fn dim<'a>(q: &Q<'a>, k: f32) -> Q<'a> {
    Q { a: q.a, t: q.t, r: q.r, u: q.u, w: q.w, h: q.h, ink: q.ink.a(k), on: q.on }
}

/// Avrupa hava kalitesi endeksi: (ad, renk)
fn air_name(v: f64) -> (&'static str, u32) {
    match v {
        v if v < 20.0 => (l("Çok iyi", "Very good"), 0x50e0c8),
        v if v < 40.0 => (l("İyi", "Good"), 0x62d26f),
        v if v < 60.0 => (l("Orta", "Moderate"), 0xf5d547),
        v if v < 80.0 => (l("Kötü", "Poor"), 0xf58a3c),
        v if v < 100.0 => (l("Çok kötü", "Very poor"), 0xe5484d),
        _ => (l("Tehlikeli", "Extremely poor"), 0xa34fd1),
    }
}

/// Önümüzdeki `n` saatte ilk yağış
fn next_rain(x: &wx::Weather, n: usize) -> Option<(u8, u8)> {
    x.hours.iter().take(n).find(|h| h.3 >= 45).map(|h| (h.0, h.3))
}

/// Pilin 24 saatlik kaydından kalan süre (dk): son şarjdan beri düşüş hızına göre
fn battery_left(a: &App) -> Option<i64> {
    if a.phone.charging {
        return None;
    }
    let v = &a.live.battery;
    let from = v.iter().rposition(|x| x.2).map_or(0, |i| i + 1);
    let (first, last) = (v.get(from)?, v.last()?);
    let (min, drop) = ((a.clock.epoch_ms - first.0) / 60_000, first.1 as i64 - last.1 as i64);
    (drop >= 3 && min >= 20).then(|| min * a.phone.battery as i64 / drop)
}
/// Günün saatlerine göre toplam açma sayısı
fn rhythm(a: &App) -> [u32; 24] {
    let mut v = [0; 24];
    for h in a.live.hours.values() {
        h.iter().enumerate().for_each(|(i, x)| v[i] += *x as u32);
    }
    v
}
fn gram(a: &App, ounce: f64) -> Option<f64> {
    Some(ounce / 31.103_476_8 * a.rates.as_ref()?.rate("USD", "TRY")?)
}
fn long(min: i64) -> String {
    if min >= 60 { format!("{} {} {} {}", min / 60, l("sa", "h"), min % 60, l("dk", "min")) } else { format!("{min} {}", l("dk", "min")) }
}
fn part(free: u64, all: u64) -> f32 {
    1.0 - free as f32 / all.max(1) as f32
}

pub(super) fn brief(a: &App, w: W, t: &Tile) -> (char, String, String) {
    let i = w.icon();
    let need = |s: &str| (i, String::new(), s.to_string());
    let c = &a.clock;
    match w {
        W::FlipClock | W::StackClock | W::PhotoClock => (i, a.hhmm(c.hour, c.min), format!("{} {}", c.day, tr::month(c.month))),
        W::DayLine => (i, percent((day_part(a) * 100.0).floor()), l("gün geçti", "of the day").into()),
        W::YearDots => (i, percent((year_part(a) * 100.0).floor()), l("yıl geçti", "of the year").into()),
        W::ClockWeather | W::Panorama | W::TempCurve => match &a.weather {
            Some(x) => (weather_icon(x.code, x.day), deg(a, x.temp), if w == W::TempCurve { wx::describe(x.code).into() } else { a.hhmm(c.hour, c.min) }),
            None => need(&no_weather(a)),
        },
        W::RainBars => match &a.weather {
            Some(x) => match next_rain(x, 12) {
                Some((h, p)) => (i, a.hhmm(h, 0), format!("{} {}", percent(p as f32), l("yağış", "rain"))),
                None => need(l("Yağış yok", "No rain")),
            },
            None => need(&no_weather(a)),
        },
        W::AirQ => match a.live.more.air {
            Some(x) => (i, format!("{:.0}", x.0), air_name(x.0).0.into()),
            None => need(w.name()),
        },
        W::BatteryGraph => (i, percent(a.phone.battery as f32), battery_left(a).map_or(l("pil", "battery").into(), |m| format!("~{}", long(m)))),
        W::Hub => (i, percent(a.phone.battery as f32), l("pil", "battery").into()),
        W::Rhythm => {
            let v = rhythm(a);
            let k = (0..24).max_by_key(|&k| v[k]).unwrap_or(0);
            if v[k] == 0 { need(w.name()) } else { (i, a.hhmm(k as u8, 0), l("en yoğun saatin", "your busiest hour").into()) }
        }
        W::Gold => match a.live.more.gold.and_then(|g| gram(a, g)) {
            Some(v) => (i, format!("{} TL", info::money(v.round())), l("gram altın", "gold / g").into()),
            None => need(w.name()),
        },
        W::OnThisDay => match a.live.more.day.get(a.step(t, a.live.more.day.len())) {
            Some(x) => (i, x.year.to_string(), x.text.clone()),
            None => need(w.name()),
        },
        W::Trend => match a.live.more.trend.get(a.step(t, a.live.more.trend.len())) {
            Some(x) => need(&x.text),
            None => need(w.name()),
        },
        _ => need(w.name()),
    }
}

/// Küçük boyda da kendi çizimi olanlar
pub(super) fn tiny(q: &Q, cv: &mut Canvas, w: W) -> bool {
    match w {
        W::StackClock => stack(q, cv),
        W::PhotoClock if !q.a.photos.is_empty() => {
            photo(q, cv);
            cv.mesh(q.r, 1, 3, |_, y| Color(6, 8, 14, (60.0 + 90.0 * y) as u8));
            let c = &q.a.clock;
            let q = &Q { ink: WHITE, ..dim(q, 1.0) };
            q.mid(cv, &q.a.hhmm(c.hour, c.min), 92.0, 112.0, 58.0, false, 176.0);
        }
        _ => return false,
    }
    true
}

fn stack(q: &Q, cv: &mut Canvas) {
    let (a, c) = (q.a, &q.a.clock);
    let s = a.hhmm(c.hour, c.min);
    let (h, m) = s.split_once(':').unwrap_or((&s, ""));
    let k = q.h / 184.0;
    let z = 98.0 * k;
    let side = q.w > 170.0 * k;
    let x = if side { 10.0 * k } else { q.w / 2.0 - 54.0 * k };
    let used = q.txt(cv, h, x, 84.0 * k, z, true);
    // İkinci satırdaki "ÖS" gibi ek yazı ayrı tutulur.
    q.txt(cv, m.split(' ').next().unwrap_or(m), x, 166.0 * k, z, false);
    if side && q.w - used > 60.0 * k {
        let e = q.w - 12.0 * k;
        q.right(cv, tr::day_short(c.wday), e, 30.0 * k, 17.0 * k, true);
        q.right(cv, &c.day.to_string(), e, 62.0 * k, 32.0 * k, false);
        if q.w > 300.0 * k {
            q.right(cv, tr::month(c.month), e, 86.0 * k, 17.0 * k, false);
            if let Some(x) = &a.weather {
                q.icon(cv, weather_icon(x.code, x.day), e - 74.0 * k, 146.0 * k, 38.0 * k);
                q.right(cv, &deg(a, x.temp), e, 160.0 * k, 38.0 * k, false);
            }
        }
    }
}

pub(super) fn full(q: &Q, cv: &mut Canvas, w: W) {
    let (a, wd, h) = (q.a, q.w, q.h);
    let c = &a.clock;
    let wide = wd > 300.0;
    let tall = h > 260.0;
    let m = &a.live.more;
    let soft = &dim(q, 0.72);
    let city = a.city.as_ref().map_or("", |c| c.0.split(',').next().unwrap_or(""));
    match w {
        W::TempCurve => {
            let Some(x) = &a.weather else { return empty(q, cv, w, &no_weather(a)) };
            let v: Vec<_> = x.hours.iter().take(if wide { 24 } else { 12 }).collect();
            if v.len() < 3 {
                return empty(q, cv, w, &no_weather(a));
            }
            let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |r, h| (r.0.min(h.1), r.1.max(h.1)));
            let used = q.txt(cv, &deg(a, x.temp), 10.0, 46.0, 42.0, false);
            if wide {
                q.txt(cv, wx::describe(x.code), used + 22.0, 27.0, 15.5, true);
                soft.txt(cv, city, used + 22.0, 45.0, 14.0, false);
            }
            q.right(cv, &format!("{} / {}", deg(a, hi), deg(a, lo)), wd - 12.0, 27.0, 15.0, true);
            let (gx, gy, gw, gh) = (12.0, 78.0, wd - 24.0, h - 78.0 - 30.0);
            let f = |t: f32| 0.10 + 0.80 * (t - lo) / (hi - lo).max(1.0);
            let line: Vec<f32> = v.iter().map(|h| f(h.1)).collect();
            area(q, cv, &line, (gx, gy, gw, gh));
            let px = |i: usize| gx + gw * i as f32 / (v.len() - 1) as f32;
            dot(q, cv, px(0), gy + gh * (1.0 - line[0]));
            // En sıcak saat eğrinin üstünde yazar.
            let k = (0..v.len()).max_by(|a, b| line[*a].total_cmp(&line[*b])).unwrap_or(0);
            if k > 1 && k + 2 < v.len() {
                q.mid(cv, &deg(a, hi), px(k), gy + gh * (1.0 - line[k]) - 8.0, 13.0, true, 60.0);
            }
            let step = if wide { 4 } else { 3 };
            for i in (0..v.len()).step_by(step) {
                let s = if i == 0 { l("şimdi", "now").to_string() } else { format!("{:02}", v[i].0) };
                soft.mid(cv, &s, px(i).clamp(24.0, wd - 20.0), h - 9.0, 12.5, false, 60.0);
            }
        }
        W::RainBars => {
            let Some(x) = &a.weather else { return empty(q, cv, w, &no_weather(a)) };
            let n = if wide { 12 } else { 6 };
            let head = match next_rain(x, 12) {
                Some((h, _)) if x.hours.first().is_some_and(|f| f.0 == h) => l("Şu an yağış var", "Rain now").to_string(),
                Some((h, _)) if tr::english() => format!("Rain around {}", a.hhmm(h, 0)),
                Some((h, _)) => format!("{} civarı yağış", a.hhmm(h, 0)),
                None => l("12 saat yağış yok", "Dry for 12 hours").into(),
            };
            q.icon(cv, w.icon(), 25.0, 27.0, 28.0);
            q.txt(cv, &head, 46.0, 33.0, if wide { 20.0 } else { 16.0 }, true);
            let (top, low) = (62.0, h - 28.0);
            let cw = (wd - 20.0) / n as f32;
            for (i, r) in x.hours.iter().take(n).enumerate() {
                let (cx, p) = (10.0 + (i as f32 + 0.5) * cw, r.3 as f32 / 100.0);
                let b = (cw * 0.5).min(16.0);
                pill(q, cv, cx - b / 2.0, top, b, low - top, 0.16);
                let k = ((low - top) * p).max(b);
                pill(q, cv, cx - b / 2.0, low - k, b, k, if p > 0.0 { 0.95 } else { 0.35 });
                soft.mid(cv, &format!("{:02}", r.0), cx, h - 9.0, 12.5, false, cw);
            }
        }
        W::AirQ => {
            let Some((v, pm, pm10)) = m.air else { return empty(q, cv, w, &info::feed_note(q, info::NET_AIR, l("Hava kalitesi alınıyor…", "Getting air quality…"))) };
            let (name, col) = air_name(v);
            let r = if tall { (wd.min(h) * 0.34).min(130.0) } else { 60.0 };
            let (cx, cy) = (if wide && !tall { r + 26.0 } else { wd / 2.0 }, if tall { r + 40.0 } else { 78.0 });
            let (px, py) = q.p(cx, cy);
            const COLS: [u32; 6] = [0x50e0c8, 0x62d26f, 0xf5d547, 0xf58a3c, 0xe5484d, 0xa34fd1];
            let turn = |f: f32| -0.375 + 0.75 * f;
            for (i, c) in COLS.iter().enumerate() {
                let (f, g) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
                cv.arc(px, py, r * q.u, 9.0 * q.u, turn(f) + 0.004, turn(g) - 0.004, Color::hex(*c));
            }
            let g = (turn((v as f32 / 120.0).clamp(0.0, 1.0)) - 0.25) * TAU;
            let (nx, ny) = (px + g.cos() * r * q.u, py + g.sin() * r * q.u);
            cv.disc(nx, ny, 10.0 * q.u, WHITE);
            cv.disc(nx, ny, 6.5 * q.u, Color::hex(col));
            q.mid(cv, &format!("{v:.0}"), cx, cy + r * 0.26, r * 0.76, false, r * 1.7);
            if wide && !tall {
                let x = cx + r + 26.0;
                q.txt(cv, name, x, 66.0, 30.0, false);
                soft.txt(cv, l("Hava kalitesi", "Air quality"), x, 90.0, 15.0, false);
                q.txt(cv, &format!("PM2.5  {pm:.0}"), x, 124.0, 16.0, true);
                q.txt(cv, &format!("PM10   {pm10:.0}"), x, 146.0, 16.0, true);
            } else {
                q.mid(cv, name, cx, cy + r + if tall { 40.0 } else { 6.0 }, if tall { 30.0 } else { 18.0 }, true, wd - 16.0);
                soft.mid(cv, &format!("PM2.5 {pm:.0} · PM10 {pm10:.0}"), cx, h - 9.0, 12.5, false, wd - 12.0);
            }
        }
        W::FlipClock => {
            let s = a.hhmm(c.hour, c.min);
            let s = s.split(' ').next().unwrap_or(&s);
            let (hh, mm) = s.split_once(':').unwrap_or((s, ""));
            let foot = if tall { 60.0 } else { 34.0 };
            let g = 10.0;
            let (cw, ch) = ((wd - 20.0 - g) / 2.0, (h - 12.0 - foot).min((wd - 30.0) / 2.0 * 1.05));
            let top = 10.0 + ((h - foot - 12.0 - ch) / 2.0).max(0.0);
            let was = cv.shape;
            for (i, d) in [hh, mm].into_iter().enumerate() {
                let x = 10.0 + i as f32 * (cw + g);
                let (px, py) = q.p(x, top);
                let r = Rect::new(px, py, cw * q.u, ch * q.u);
                cv.shape = 2;
                cv.tile(r, 12.0 * q.u, Color(18, 20, 26, 255), None);
                cv.shape = was;
                // Üst yarı bir ton açık: iki yapraklı pano
                cv.save();
                cv.clip(Rect::new(r.x, r.y, r.w, r.h / 2.0));
                cv.shape = 2;
                cv.tile(r, 12.0 * q.u, Color(38, 41, 50, 255), None);
                cv.shape = was;
                cv.restore();
                let z = (ch * 0.86).min(cw * 0.82);
                let q2 = Q { ink: Color(244, 246, 250, 255), ..dim(q, 1.0) };
                q2.mid(cv, d, x + cw / 2.0, top + ch / 2.0 + z * 0.36, z, true, cw);
                cv.rect(Rect::new(r.x, r.cy() - 1.2 * q.u, r.w, 2.4 * q.u), Color(6, 7, 10, 255));
                for e in [r.x, r.x + r.w - 5.0 * q.u] {
                    cv.rect(Rect::new(e, r.cy() - 6.0 * q.u, 5.0 * q.u, 12.0 * q.u), Color(6, 7, 10, 255));
                }
            }
            q.mid(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day(c.wday)), wd / 2.0, h - if tall { 24.0 } else { 12.0 }, if wide { 17.0 } else { 14.0 }, false, wd - 14.0);
        }
        W::StackClock => stack(q, cv),
        W::DayLine => {
            let now = (c.hour as f32 * 60.0 + c.min as f32) / 1440.0;
            let left = 1440 - (c.hour as i64 * 60 + c.min as i64);
            q.txt(cv, &percent((now * 100.0).floor()), 10.0, 50.0, 46.0, false);
            soft.right(cv, l("günün kalanı", "left today"), wd - 12.0, 26.0, 14.0, false);
            q.right(cv, &long(left), wd - 12.0, 48.0, if wide { 20.0 } else { 14.0 }, true);
            let (x0, w0, y) = (14.0, wd - 28.0, h * 0.62);
            let at = |f: f32| x0 + w0 * f;
            let n = if wide { 48 } else { 24 };
            let (rise, set) = a.weather.as_ref().map_or((0.29, 0.75), |x| (x.sunrise as f32 / 1440.0, x.sunset as f32 / 1440.0));
            // Her çizgi yarım saat; gündüz sarı, geçen saatler dolu
            for i in 0..n {
                let f = (i as f32 + 0.5) / n as f32;
                let sun = (rise..set).contains(&f);
                let k = if f <= now { 1.0 } else { 0.34 };
                let z = if sun { 30.0 + 14.0 * ((f - rise) / (set - rise) * std::f32::consts::PI).sin() } else { 18.0 };
                let (px, py) = q.p(at(f), y);
                let b = (w0 / n as f32 * 0.46).min(5.0);
                let col = if sun { Color::hex(0xffd35c) } else { q.ink };
                cv.rect(Rect::new(px - b / 2.0 * q.u, py - z / 2.0 * q.u, b * q.u, z * q.u), col.a(k));
            }
            let (px, py) = q.p(at(now), y);
            cv.rect(Rect::new(px - 1.4 * q.u, py - 32.0 * q.u, 2.8 * q.u, 64.0 * q.u), WHITE);
            cv.disc(px, py - 32.0 * q.u, 5.0 * q.u, WHITE);
            if let Some(al) = a.device.alarm.filter(|x| x - c.epoch_ms < 86_400_000 && *x > c.epoch_ms) {
                let f = ((al / 1000 + c.offset as i64).rem_euclid(86_400)) as f32 / 86_400.0;
                q.icon(cv, ic::ALARM, at(f).clamp(20.0, wd - 20.0), y - 34.0, 17.0);
            }
            for (i, s) in ["00", "06", "12", "18", "24"].iter().enumerate() {
                soft.mid(cv, s, at(i as f32 / 4.0).clamp(20.0, wd - 20.0), h - 10.0, 12.5, false, 40.0);
            }
        }
        W::YearDots => {
            let t = a.today();
            let y = wx::civil(t).0;
            let (from, to) = (wx::days_from(y, 1, 1), wx::days_from(y + 1, 1, 1));
            let (n, now) = ((to - from) as usize, (t - from) as usize);
            let (gw, gh) = (wd - 20.0, h - 46.0);
            let mut z = 2.0;
            while ((gw / (z + 0.25)) as usize) * ((gh / (z + 0.25)) as usize) >= n {
                z += 0.25;
            }
            let cols = (gw / z) as usize;
            let used = n.div_ceil(cols) as f32 * z;
            let (ox, oy) = (10.0 + (gw - cols as f32 * z) / 2.0, 10.0 + (gh - used).max(0.0) / 2.0);
            for i in 0..n {
                let (px, py) = q.p(ox + ((i % cols) as f32 + 0.5) * z, oy + ((i / cols) as f32 + 0.5) * z);
                let r = z * 0.34 * q.u;
                if i == now {
                    cv.disc(px, py, r * 1.75, WHITE);
                    cv.disc(px, py, r * 1.0, Color::hex(0xff5a3c));
                } else {
                    cv.disc(px, py, r, q.ink.a(if i < now { 0.95 } else { 0.24 }));
                }
            }
            q.txt(cv, &y.to_string(), 11.0, h - 11.0, 17.0, true);
            q.right(cv, &format!("{} {}", to - t - 1, l("gün kaldı", "days left")), wd - 11.0, h - 11.0, 15.0, false);
        }
        W::BatteryGraph => {
            let used = q.txt(cv, &percent(a.phone.battery as f32), 10.0, 48.0, 44.0, false);
            let s = if a.phone.charging { l("Şarj oluyor", "Charging").to_string() } else { battery_left(a).map_or(l("Son 24 saat", "Last 24 hours").into(), |m| format!("{} {}", l("Yaklaşık", "About"), long(m))) };
            if wide {
                q.txt(cv, &s, used + 24.0, 28.0, 16.0, true);
                soft.txt(cv, if a.phone.charging { l("fişte", "plugged in") } else { l("son kullanıma göre kalan", "left at this pace") }, used + 24.0, 47.0, 13.5, false);
            } else {
                soft.txt(cv, &s, 11.0, 68.0, 13.5, false);
            }
            let (gx, gy, gw, gh) = (12.0, 80.0, wd - 24.0, h - 80.0 - 28.0);
            let now = c.epoch_ms;
            let v = &a.live.battery;
            let old = v.first().map_or(now, |x| x.0).max(now - 86_400_000);
            for f in [0.0, 0.5, 1.0] {
                let (px, py) = q.p(gx, gy + gh * f);
                cv.rect(Rect::new(px, py, gw * q.u, 1.0 * q.u), q.ink.a(0.18));
            }
            if now - old < 1_800_000 || v.len() < 2 {
                soft.para(cv, l("Grafik sen telefonu kullandıkça dolar.", "The graph fills in as you use the phone."), 14.0, gy + gh / 2.0, 14.0, 2);
                return;
            }
            // Kayıtlar eşit aralıklı örneklere çevrilir.
            let line: Vec<f32> = (0..=32)
                .map(|i| old + (now - old) * i / 32)
                .map(|t| v.iter().rev().find(|x| x.0 <= t).unwrap_or(&v[0]).1 as f32 / 100.0)
                .collect();
            area(q, cv, &line, (gx, gy, gw, gh));
            dot(q, cv, gx + gw, gy + gh * (1.0 - a.phone.battery as f32 / 100.0));
            soft.txt(cv, &a.local_hm(old), 12.0, h - 9.0, 12.5, false);
            soft.right(cv, l("şimdi", "now"), wd - 12.0, h - 9.0, 12.5, false);
        }
        W::Hub => {
            let d = &a.device;
            let v = [
                (ic::BATTERY_FULL, a.phone.battery as f32 / 100.0, l("Pil", "Battery")),
                (ic::STORAGE, part(d.disk.0, d.disk.1), l("Depolama", "Storage")),
                (ic::MEMORY, part(d.ram.0, d.ram.1), l("Bellek", "Memory")),
                (ic::VOLUME_UP, d.volume.0 as f32 / d.volume.1.max(1) as f32, l("Ses", "Volume")),
            ];
            let line = wide && !tall;
            let cols = if line { 4 } else { 2 };
            let (cw, ch) = (wd / cols as f32, h / (4 / cols) as f32);
            for (i, (icon, f, name)) in v.iter().enumerate() {
                let (cx, cy) = ((i % cols) as f32 * cw + cw / 2.0, (i / cols) as f32 * ch + ch / 2.0);
                let r = if line { 32.0 } else { ch.min(cw) * 0.32 };
                let cy = if line || tall { cy - 16.0 } else { cy };
                q.ring(cv, cx, cy, r, r * 0.17, *f);
                q.icon(cv, *icon, cx, cy, r * 0.85);
                if line || tall {
                    q.mid(cv, &percent((f * 100.0).round()), cx, cy + r + 26.0, 18.0, true, cw);
                    soft.mid(cv, name, cx, cy + r + 43.0, 13.0, false, cw - 6.0);
                }
            }
        }
        W::Rhythm => {
            let v = rhythm(a);
            let top = (0..24).max_by_key(|&k| v[k]).unwrap_or(0);
            if v[top] == 0 {
                return empty(q, cv, w, l("Uygulamaları açtıkça dolar", "Fills in as you open apps"));
            }
            let best = a.live.hours.iter().max_by_key(|x| x.1[top]).map(|x| a.label(x.0)).unwrap_or("");
            q.txt(cv, &a.hhmm(top as u8, 0), 10.0, 42.0, 36.0, false);
            if wide {
                q.right(cv, l("en yoğun saatin", "your busiest hour"), wd - 12.0, 25.0, 15.0, true);
                soft.right(cv, &format!("{} {best}", l("en çok:", "mostly:")), wd - 12.0, 44.0, 14.0, false);
            }
            let (y, low) = (62.0, h - 26.0);
            let cw = (wd - 20.0) / 24.0;
            for (i, n) in v.iter().enumerate() {
                let k = (low - y) * *n as f32 / v[top] as f32;
                let b = (cw * 0.62).min(12.0);
                pill(q, cv, 10.0 + (i as f32 + 0.5) * cw - b / 2.0, low - k.max(b), b, k.max(b), if i == top { 1.0 } else if *n == 0 { 0.16 } else { 0.5 });
            }
            for i in [0, 6, 12, 18, 23] {
                soft.mid(cv, &format!("{i:02}"), (10.0 + (i as f32 + 0.5) * cw).clamp(18.0, wd - 18.0), h - 9.0, 12.5, false, 40.0);
            }
        }
        W::Gold => {
            let Some(g) = m.gold else { return empty(q, cv, w, &info::feed_note(q, info::NET_GOLD, l("Altın fiyatı alınıyor…", "Getting gold price…"))) };
            let lira = |v: Option<f64>| v.map_or("…".into(), |v| format!("{} TL", info::money(if v > 1000.0 { v.round() } else { v })));
            let mut rows = vec![(l("Gram altın", "Gold (gram)"), lira(gram(a, g))), (l("Gram gümüş", "Silver (gram)"), lira(m.silver.and_then(|s| gram(a, s)))), (l("Ons altın", "Gold (ounce)"), format!("${}", info::money(g.round())))];
            if tall {
                rows.push((l("Dolar", "Dollar"), lira(a.rates.as_ref().and_then(|r| r.rate("USD", "TRY")))));
            }
            if wide && !tall {
                soft.txt(cv, rows[0].0, 12.0, 30.0, 16.0, false);
                q.txt(cv, &rows[0].1, 10.0, 92.0, 58.0, false);
                for (i, r) in rows[1..].iter().enumerate() {
                    let x = 12.0 + i as f32 * wd * 0.5;
                    soft.txt(cv, r.0, x, 126.0, 13.5, false);
                    q.txt(cv, &r.1, x, 148.0, 19.0, true);
                }
            } else {
                let row = (h - 24.0) / rows.len() as f32;
                for (i, r) in rows.iter().enumerate() {
                    let y = 6.0 + i as f32 * row;
                    soft.txt(cv, r.0, 11.0, y + 18.0, 13.5, false);
                    q.txt(cv, &r.1, 10.0, y + 42.0, if i == 0 { 26.0 } else { 21.0 }, false);
                }
            }
            soft.txt(cv, l("has altın · gold-api.com", "spot · gold-api.com"), 11.0, h - 7.0, 10.5, false);
        }
        W::OnThisDay => {
            let Some(x) = m.day.get(a.step(q.t, m.day.len())) else { return empty(q, cv, w, &info::feed_note(q, info::NET_DAY, l("Tarihte bugün alınıyor…", "Getting this day in history…"))) };
            let ink = info::covered(q, cv, &x.image);
            let q = &Q { ink, ..dim(q, 1.0) };
            q.txt(cv, l("Tarihte bugün", "On this day"), 11.0, 26.0, 14.0, true);
            let z = if wide || tall { 17.5 } else { 14.0 };
            let max = if tall { 7 } else if wide { 3 } else { 4 };
            let n = cv.lines(&x.text, Light, z * q.u, (wd - 22.0) * q.u).min(max);
            let y = h - 14.0 - (n as f32 - 1.0) * z * 1.28;
            q.txt(cv, &x.year.to_string(), 9.0, y - z - 6.0, if wide || tall { 40.0 } else { 30.0 }, false);
            q.para(cv, &x.text, 11.0, y, z, max);
        }
        W::Trend => {
            if m.trend.is_empty() {
                return empty(q, cv, w, &info::feed_note(q, info::NET_TREND, l("Gündem alınıyor…", "Getting trends…")));
            }
            if tall {
                q.txt(cv, l("Bugün merak edilenler", "Most read today"), 12.0, 32.0, 19.0, true);
                let n = (((h - 60.0) / 50.0) as usize).min(m.trend.len());
                for (i, x) in m.trend.iter().take(n).enumerate() {
                    let y = 50.0 + i as f32 * (h - 66.0) / n as f32;
                    q.txt(cv, &(i + 1).to_string(), 12.0, y + 30.0, 29.0, false);
                    q.txt(cv, &x.text, 44.0, y + 19.0, 17.0, true);
                    soft.txt(cv, &x.note, 44.0, y + 37.0, 13.0, false);
                }
                soft.right(cv, l("Vikipedi", "Wikipedia"), wd - 10.0, h - 7.0, 11.0, false);
                return;
            }
            let k = a.step(q.t, m.trend.len());
            let x = &m.trend[k];
            let ink = info::covered(q, cv, &x.image);
            let q = &Q { ink, ..dim(q, 1.0) };
            q.txt(cv, &format!("{} #{}", l("Vikipedi'de", "Wikipedia"), k + 1), 11.0, 26.0, 14.0, true);
            q.txt(cv, &x.text, 10.0, h - 50.0, if wide { 30.0 } else { 21.0 }, false);
            q.para(cv, &x.note, 11.0, h - 29.0, 13.5, 1);
            q.txt(cv, &format!("{} {}", info::short(x.year), l("okunma", "views")), 11.0, h - 10.0, 12.5, true);
        }
        W::ClockWeather => {
            let s = a.hhmm(c.hour, c.min);
            if !wide {
                q.txt(cv, &s, 9.0, 60.0, 50.0, false);
                soft.txt(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day_short(c.wday)), 11.0, 82.0, 14.0, false);
                match &a.weather {
                    Some(x) => {
                        q.icon(cv, weather_icon(x.code, x.day), 32.0, 128.0, 42.0);
                        q.txt(cv, &deg(a, x.temp), 62.0, 142.0, 38.0, false);
                        soft.txt(cv, wx::describe(x.code), 11.0, h - 10.0, 14.0, false);
                    }
                    None => drop(q.para(cv, &no_weather(a), 11.0, 122.0, 14.0, 3)),
                }
                return;
            }
            let used = q.txt(cv, &s, 9.0, h / 2.0 + 14.0, 82.0, false);
            q.txt(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day(c.wday)), 13.0, h / 2.0 + 46.0, 16.5, false);
            match &a.weather {
                Some(x) => {
                    let e = wd - 14.0;
                    q.icon(cv, weather_icon(x.code, x.day), e - 34.0, h / 2.0 - 46.0, 58.0);
                    q.right(cv, &deg(a, x.temp), e, h / 2.0 + 30.0, 44.0, false);
                    let s = wx::describe(x.code);
                    let max = wd - used - 40.0;
                    let f = cv.measure(s, Light, 14.5 * q.u) / q.u;
                    soft.right(cv, if f < max.max(150.0) { s } else { city }, e, h / 2.0 + 54.0, 14.5, false);
                }
                None => {
                    q.icon(cv, ic::PARTLY_CLOUDY_DAY, wd - 48.0, h / 2.0 - 30.0, 48.0);
                    soft.right(cv, if city.is_empty() { l("şehir seç", "choose city") } else { city }, wd - 14.0, h / 2.0 + 16.0, 14.0, false);
                }
            }
        }
        W::PhotoClock => {
            if a.photos.is_empty() {
                return empty(q, cv, w, l("Dokunup fotoğraf seçin", "Tap to choose photos"));
            }
            photo(q, cv);
            cv.mesh(q.r, 1, 6, |_, y| Color(6, 8, 14, (30.0 + 165.0 * y * y) as u8));
            let q = &Q { ink: WHITE, ..dim(q, 1.0) };
            let z = if wide { 84.0 } else { 54.0 };
            q.txt(cv, &a.hhmm(c.hour, c.min), 11.0, h - 40.0, z, false);
            q.txt(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day(c.wday)), 13.0, h - 14.0, if wide { 18.0 } else { 14.0 }, true);
        }
        W::Panorama => {
            let used = q.txt(cv, &a.hhmm(c.hour, c.min), 11.0, 84.0, 84.0, false);
            q.txt(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day(c.wday)), 14.0, 114.0, 18.0, true);
            let line = |cv: &mut Canvas, y: f32| {
                let (px, py) = q.p(14.0, y);
                cv.rect(Rect::new(px, py, (wd - 28.0) * q.u, 1.0 * q.u), q.ink.a(0.25));
            };
            if let Some(x) = &a.weather {
                if wd - used > 120.0 {
                    q.icon(cv, weather_icon(x.code, x.day), wd - 38.0, 38.0, 48.0);
                    q.right(cv, &deg(a, x.temp), wd - 14.0, 98.0, 36.0, false);
                    soft.right(cv, wx::describe(x.code), wd - 14.0, 116.0, 14.0, false);
                }
                line(cv, 132.0);
                hours(q, cv, x, 140.0, if wide { 6 } else { 4 });
            } else {
                line(cv, 132.0);
                q.para(cv, &no_weather(a), 14.0, 166.0, 17.0, 2);
            }
            line(cv, 236.0);
            let event = a.event.as_ref().map(|e| (e.0.clone(), e.1.clone()));
            let alarm = a.device.alarm.map_or(l("Alarm yok", "No alarm").to_string(), |x| a.local_hm(x));
            let n: u32 = a.notifs.values().map(|n| n.count).sum();
            let mut rows = vec![(ic::BATTERY_FULL, percent(a.phone.battery as f32), battery_left(a).map_or(if a.phone.charging { l("şarj oluyor", "charging").into() } else { String::new() }, |m| format!("~{}", long(m))))];
            rows.push((ic::ALARM, alarm, String::new()));
            match event {
                Some((s, when)) => rows.push((ic::EVENT, s, when)),
                None if a.notif_access => rows.push((ic::NOTIFICATIONS, n.to_string(), l("bildirim", "notifications").into())),
                None => {
                    let d = info::days_ahead(a.today())[0];
                    rows.push((ic::EVENT, d.1.into(), info::in_days(d.0 - a.today())));
                }
            }
            let row = (h - 246.0) / 3.0;
            for (i, (icon, x, y)) in rows.iter().enumerate() {
                let cy = 240.0 + (i as f32 + 0.5) * row;
                q.icon(cv, *icon, 30.0, cy, 25.0);
                q.txt(cv, x, 56.0, cy + 7.0, 19.0, false);
                soft.right(cv, y, wd - 14.0, cy + 6.0, 14.5, false);
            }
        }
        _ => {}
    }
}
