//! Süsler: ana sayfa efektleri, uygulama kutularının küçük canlandırmaları, yeni arka planlar ve sahneler.
//! Hepsi `drift` saatiyle akar: ekrana dokunulmayınca durur, pil yemez.
use crate::app::App;
use crate::canvas::{Canvas, Color, Rect, WHITE};
use crate::ground::Ground;
use crate::icons as ic;
use crate::kinds::{package, Kind};
use crate::text::Face::{Bold, Light};
use crate::tr::l;
use crate::view::{smooth, Theme};
use std::f32::consts::TAU;

pub(crate) fn rnd(i: u32, k: u32) -> f32 {
    let mut z = i.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b) ^ 0x5bd1;
    z = (z ^ z >> 15).wrapping_mul(0x2c1b_3c6d);
    z = (z ^ z >> 12).wrapping_mul(0x297a_2d39);
    ((z ^ z >> 15) % 10_000) as f32 / 10_000.0
}

pub fn heart(cv: &mut Canvas, x: f32, y: f32, r: f32, c: Color) {
    let p: Vec<(f32, f32)> = (0..=24)
        .map(|i| i as f32 / 24.0 * TAU)
        .map(|t| (x + r * t.sin().powi(3), y - r * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 16.0))
        .collect();
    // Kalp içbükeydir: ortadan dilim dilim çizilir.
    for s in p.windows(2) {
        cv.poly(&[(x, y), s[0], s[1]], c);
    }
}

// ---- ana sayfa efektleri ---------------------------------------------------------------

pub fn effects() -> [&'static str; 9] {
    [
        l("Yok", "None"), l("Kar", "Snow"), l("Yağmur", "Rain"), l("Ateş böceği", "Fireflies"), l("Yapraklar", "Leaves"), l("Baloncuk", "Bubbles"),
        l("Havai fişek", "Fireworks"), l("Kalpler", "Hearts"), l("Konfeti", "Confetti"),
    ]
}

/// `r` alanına yağan ya da uçuşan parçalar. `u`: ölçek, `k`: yoğunluk
pub fn weather(cv: &mut Canvas, r: Rect, u: f32, t: f32, kind: u8, k: f32, fg: Color) {
    let n = |x: f32| (x * k) as u32;
    let at = |x: f32, y: f32| (r.x + x * r.w, r.y + y * r.h);
    match kind {
        1 => {
            for i in 0..n(70.0) {
                let d = 0.35 + rnd(i, 3) * 0.65;
                let y = (rnd(i, 2) + t * 0.055 * d).fract() * 1.04 - 0.02;
                let x = (rnd(i, 1) + (t * 0.4 * d + i as f32).sin() * 0.03).rem_euclid(1.0);
                let (x, y) = at(x, y);
                cv.disc(x, y, (1.0 + 2.6 * d) * u, fg.a(0.25 + 0.6 * d));
            }
        }
        2 => {
            for i in 0..n(60.0) {
                let d = 0.4 + rnd(i, 3) * 0.6;
                let (x, y) = at(rnd(i, 1), (rnd(i, 2) + t * 0.62 * d).fract() * 1.1 - 0.08);
                cv.line((x, y), (x - 3.0 * d * u, y + 24.0 * d * u), 1.2 * u, fg.a(0.18 + 0.3 * d));
            }
        }
        3 => {
            for i in 0..n(26.0) {
                let (a, b, c) = (rnd(i, 1), rnd(i, 2), rnd(i, 3));
                let x = a + (t * 0.13 * (0.5 + c) + a * 20.0).sin() * 0.09;
                let y = b + (t * 0.17 * (0.5 + a) + b * 20.0).cos() * 0.07;
                let glow = ((t * (0.7 + c) + a * 30.0).sin() * 0.5 + 0.5).powi(2);
                let (x, y) = at(x, y);
                let col = Color::hex(0xffe27a);
                cv.disc(x, y, 9.0 * u, col.a(0.10 * glow));
                cv.disc(x, y, 5.0 * u, col.a(0.20 * glow));
                cv.disc(x, y, 1.9 * u, col.a(0.25 + 0.75 * glow));
            }
        }
        4 => {
            for i in 0..n(24.0) {
                let d = 0.5 + rnd(i, 3) * 0.5;
                let y = (rnd(i, 2) + t * 0.045 * d).fract() * 1.1 - 0.05;
                let x = rnd(i, 1) + (t * 0.5 * d + i as f32 * 1.7).sin() * 0.06;
                let (x, y) = at(x, y);
                let (a, z) = (t * 0.9 * d + i as f32 * 2.1, 10.0 * d * u);
                let (c, s) = (a.cos(), a.sin());
                let flat = 0.25 + 0.75 * (t * 1.3 + i as f32).cos().abs();
                let p = |dx: f32, dy: f32| (x + (dx * c - dy * s * flat) * z, y + (dx * s + dy * c * flat) * z);
                let col = Color::hsl(0.04 + 0.09 * rnd(i, 5), 0.8, 0.40 + 0.18 * rnd(i, 6));
                cv.poly(&[p(-1.0, 0.0), p(-0.3, -0.5), p(0.5, -0.42), p(1.1, 0.0), p(0.5, 0.42), p(-0.3, 0.5)], col.a(0.9));
                cv.line(p(-1.4, 0.0), p(0.9, 0.0), 0.8 * u, Color(60, 30, 10, 110));
            }
        }
        5 => {
            for i in 0..n(22.0) {
                let d = 0.3 + rnd(i, 3) * 0.7;
                let y = 1.08 - (rnd(i, 2) + t * 0.04 * d).fract() * 1.16;
                let (x, y) = at(rnd(i, 1) + (t * 0.6 + i as f32 * 2.0).sin() * 0.02, y);
                let z = (6.0 + 17.0 * d) * u;
                cv.disc(x, y, z, fg.a(0.07));
                cv.ring(x, y, z, 1.2 * u, fg.a(0.38));
                cv.disc(x - z * 0.35, y - z * 0.35, z * 0.16, fg.a(0.7));
            }
        }
        6 => {
            let m = n(4.0).max(2);
            for i in 0..m {
                let p = t * 0.36 + i as f32 / m as f32;
                let (shot, f) = (p.floor() as u32 * 7 + i, p.fract());
                let (cx, cy) = (0.16 + 0.68 * rnd(shot, 1), 0.14 + 0.36 * rnd(shot, 2));
                let col = Color::hsl(rnd(shot, 3), 0.9, 0.66);
                if f < 0.3 {
                    // Yükselen roket
                    let q = f / 0.3;
                    let y = 1.0 - (1.0 - cy) * (1.0 - (1.0 - q) * (1.0 - q));
                    let (x, y) = at(cx, y);
                    cv.line((x, y), (x, y + 26.0 * u * (1.0 - q * 0.7)), 1.8 * u, col.a(0.75));
                    continue;
                }
                let q = (f - 0.3) / 0.7;
                let (x, y) = at(cx, cy);
                let far = (r.w.min(r.h) * 0.30) * (1.0 - (1.0 - q).powi(3));
                for j in 0..30 {
                    let a = j as f32 / 30.0 * TAU + rnd(shot, 4);
                    let z = far * (0.55 + 0.45 * rnd(shot * 31 + j, 5));
                    let (px, py) = (x + a.cos() * z, y + a.sin() * z + q * q * 34.0 * u);
                    let fade = (1.0 - q).powf(0.8) * if q > 0.6 { 0.5 + 0.5 * (t * 30.0 + j as f32).sin() } else { 1.0 };
                    let c = if j % 3 == 0 { WHITE } else { col };
                    cv.line((px, py), (px - a.cos() * z * 0.13, py - a.sin() * z * 0.13), 2.1 * u, c.a(fade.max(0.0)));
                }
            }
        }
        7 => {
            for i in 0..n(20.0) {
                let d = 0.4 + rnd(i, 3) * 0.6;
                let f = (rnd(i, 2) + t * 0.05 * d).fract();
                let (x, y) = at(rnd(i, 1) + (t * 0.8 + i as f32).sin() * 0.025, 1.05 - f * 1.12);
                heart(cv, x, y, (6.0 + 9.0 * d) * u, Color::hsl(0.96 + 0.05 * rnd(i, 6), 0.85, 0.62).a(0.75 * (1.0 - f * 0.6)));
            }
        }
        _ => {
            for i in 0..n(46.0) {
                let d = 0.5 + rnd(i, 3) * 0.5;
                let y = (rnd(i, 2) + t * 0.09 * d).fract() * 1.06 - 0.03;
                let (x, y) = at(rnd(i, 1) + (t * 0.7 + i as f32).sin() * 0.025, y);
                let (a, flat) = (t * d + i as f32, (t * 2.4 * d + i as f32 * 1.3).cos());
                let (c, s, w, h) = (a.cos(), a.sin(), 5.0 * d * u, 8.0 * d * u * flat);
                let p = |dx: f32, dy: f32| (x + dx * w * c - dy * h * s, y + dx * w * s + dy * h * c);
                cv.poly(&[p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], Color::hsl(rnd(i, 7), 0.85, 0.60).a(0.9));
            }
        }
    }
}

/// Kutucukların arkasındaki efekt katmanı
pub(crate) fn layer(a: &App, cv: &mut Canvas, t: &Theme) {
    if a.cfg.fx == 0 {
        return;
    }
    let k = [0.55, 1.0, 1.7][a.cfg.fx_many.min(2) as usize];
    // Açık temada beyaz kar görünmez.
    let fg = if a.cfg.dark || a.cfg.photo_bg() { WHITE } else { t.acc.mix(Color(20, 30, 50, 255), 0.35) };
    weather(cv, Rect::new(-a.page * a.w * 0.2, 0.0, a.w, a.h), a.s, a.drift, a.cfg.fx, k, fg);
}

/// Parmağın değdiği yerde kısa bir parıltı
pub(crate) fn touches(a: &App, cv: &mut Canvas, t: &Theme) {
    for (n, (x, y, at)) in a.taps.iter().enumerate() {
        let f = ((a.now - at) / TAP).clamp(0.0, 1.0) as f32;
        let out = 1.0 - (1.0 - f).powi(3);
        let c = if n % 2 == 0 { t.fg } else { t.acc.mix(WHITE, 0.4) };
        match a.cfg.tap_fx {
            1 => {
                for k in 0..2 {
                    let z = out * (34.0 + 22.0 * k as f32) * a.s;
                    cv.ring(*x, *y, z.max(1.0), 2.2 * a.s * (1.0 - f), c.a((1.0 - f) * 0.6));
                }
            }
            2 => {
                for k in 0..12 {
                    let g = k as f32 / 12.0 * TAU + rnd(k, (*x as u32) ^ 9) * 0.5;
                    let z = out * (26.0 + 40.0 * rnd(k, *y as u32)) * a.s;
                    let (px, py, r) = (x + g.cos() * z, y + g.sin() * z, 4.4 * (1.0 - f) * a.s);
                    let c = Color::hsl(rnd(k, *x as u32 + 3), 0.85, 0.66);
                    cv.poly(&[(px, py - r), (px + r, py), (px, py + r), (px - r, py)], c.a(1.0 - f * 0.5));
                }
            }
            _ => {
                for k in 0..5 {
                    let g = (k as f32 - 2.0) * 0.42 - TAU / 4.0;
                    let z = out * (50.0 + 26.0 * rnd(k, *x as u32)) * a.s;
                    heart(cv, x + g.cos() * z, y + g.sin() * z, (5.0 + 5.0 * rnd(k, 3)) * a.s, Color::hex(0xff4d6d).a(1.0 - f));
                }
            }
        }
    }
}
pub(crate) const TAP: f64 = 0.55;

// ---- arka planlar -----------------------------------------------------------------------

pub(crate) fn backdrop(a: &App, cv: &mut Canvas, t: &Theme) {
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    let (time, s, dark) = (a.drift, a.s, a.cfg.dark);
    let (px, py) = (a.page * 0.22, a.start.shown() / a.h * 0.12);
    let deep = |k: f32| t.bg.mix(t.acc, k);
    match a.cfg.bg {
        crate::settings::BG_WAVES => {
            cv.mesh(full, 1, 6, |_, y| deep(0.06 + 0.12 * y));
            for k in 0..5 {
                let f = k as f32;
                let base = a.h * (0.34 + 0.14 * f - py);
                let y = |x: f32| base + ((x + px) * (5.0 + f) + time * (0.35 + 0.07 * f) + f * 1.3).sin() * 24.0 * s + ((x + px) * 11.0 - time * 0.3 + f).sin() * 8.0 * s;
                let c = deep(0.18 + 0.11 * f);
                for i in 0..22 {
                    let (u, v) = (i as f32 / 22.0, (i + 1) as f32 / 22.0);
                    cv.poly(&[(u * a.w, y(u)), (v * a.w, y(v)), (v * a.w, a.h), (u * a.w, a.h)], c);
                }
            }
        }
        crate::settings::BG_LIGHTS => {
            cv.mesh(full, 2, 6, |x, y| deep(0.08 + (x + y) * 0.08));
            for i in 0..22 {
                let d = 0.4 + rnd(i, 3) * 0.6;
                let x = (rnd(i, 1) + (time * 0.05 * d + i as f32).sin() * 0.10 - px * d).rem_euclid(1.2) - 0.1;
                let y = (rnd(i, 2) - time * 0.006 * d - py * d * 3.0).rem_euclid(1.2) - 0.1;
                let c = Color::hsl(rnd(i, 5), 0.75, if dark { 0.62 } else { 0.70 }).mix(t.acc, 0.35);
                let glow = 0.6 + 0.4 * (time * 0.5 * d + i as f32 * 2.0).sin();
                let r = (26.0 + 60.0 * d) * s;
                for k in 0..4 {
                    cv.disc(x * a.w, y * a.h, r * (1.0 - 0.13 * k as f32), c.a(0.055 * glow));
                }
                cv.ring(x * a.w, y * a.h, r, 1.2 * s, c.a(0.16 * glow));
            }
        }
        crate::settings::BG_CODE => {
            cv.rect(full, t.bg.mix(t.acc, 0.05));
            code(cv, full, 15.0 * s, time, t.acc.mix(t.fg, 0.25), 0.55);
        }
        crate::settings::BG_ROAD => {
            let h = a.h * 0.46;
            let (sky, sun) = (Color::hsl(0.74, 0.55, if dark { 0.13 } else { 0.80 }), Color::hsl(0.93, 0.75, if dark { 0.45 } else { 0.78 }));
            cv.mesh(Rect::new(0.0, 0.0, a.w, h), 1, 8, |_, y| sky.mix(sun, y.powi(2) * 0.8));
            let (cx, r) = (a.w * (0.5 - px * 0.5), a.w * 0.24);
            // Dilimli güneş
            for i in 0..36 {
                let v = i as f32 / 36.0;
                if v > 0.55 && (v * 18.0 + time * 0.6) % 3.0 < (v - 0.5) * 3.6 {
                    continue;
                }
                let at = |v: f32| (h - r * 1.25 + (v * 2.0 - 1.0) * r, (1.0 - (v * 2.0 - 1.0).powi(2)).max(0.0).sqrt() * r);
                let ((y0, w0), (y1, w1)) = (at(v), at(v + 1.0 / 36.0));
                cv.poly(&[(cx - w0, y0), (cx + w0, y0), (cx + w1, y1), (cx - w1, y1)], Color::hex(0xffd166).mix(Color::hex(0xff4d8d), v));
            }
            let ground = if dark { Color::hex(0x120b26) } else { Color::hex(0xe9defc) };
            cv.mesh(Rect::new(0.0, h, a.w, a.h - h), 1, 4, |_, y| ground.mix(sun, (1.0 - y).powi(3) * 0.35));
            let line = Color::hsl(0.86, 0.9, if dark { 0.62 } else { 0.55 });
            for i in 0..14 {
                let z = (i as f32 + (time * 0.6).fract()) / 14.0;
                let y = h + (a.h - h) * z * z;
                cv.rect(Rect::new(0.0, y, a.w, (0.6 + 2.2 * z) * s), line.a(0.15 + 0.7 * z));
            }
            for i in -9..=9 {
                let k = i as f32 / 9.0;
                cv.line((cx + k * a.w * 0.6, h), (cx + k * a.w * 3.6, a.h), 1.3 * s, line.a(0.42));
            }
        }
        _ => {
            // Gökkuşağı
            cv.mesh(full, 10, 18, |x, y| {
                let w = ((x + px) * 2.4 + time * 0.10).sin() * 0.16 + ((y + py) * 2.0 - time * 0.07).cos() * 0.2;
                let c = Color::hsl((x * 0.22 + y * 0.55 + w + time * 0.012).rem_euclid(1.0), 0.65, if dark { 0.34 } else { 0.74 });
                t.bg.mix(c, if dark { 0.75 } else { 0.85 })
            });
        }
    }
}

/// Aşağı akan harfler
pub fn code(cv: &mut Canvas, r: Rect, z: f32, t: f32, c: Color, k: f32) {
    let cols = (r.w / (z * 1.5)).max(1.0) as u32;
    let rows = (r.h / z).ceil() as i32;
    const S: &[u8] = b"0123456789ABCDEFKRXZ<>+=*#";
    for i in 0..cols * 2 {
        let sp = 2.5 + rnd(i, 1) * 4.0;
        let len = 7 + (rnd(i, 2) * 7.0) as i32;
        let head = (t * sp + rnd(i, 3) * 100.0) % (rows + len + 6) as f32;
        for j in 0..len {
            let y = head as i32 - j;
            if y < 0 || y > rows {
                continue;
            }
            let ch = S[(rnd(i * 97 + y as u32, (t * 1.5 + j as f32 * 0.37) as u32 % 50) * S.len() as f32) as usize % S.len()] as char;
            let f = 1.0 - j as f32 / len as f32;
            cv.text(ch.encode_utf8(&mut [0; 4]), r.x + ((i % cols) as f32 + 0.25) * z * 1.5, r.y + (y as f32 + 0.9) * z, if j == 0 { Bold } else { Light }, z, if j == 0 { WHITE.a(k.max(0.7)) } else { c.a(f * k) });
        }
    }
}

// ---- uygulama kutularının canlandırması ----------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Chat, Like, Play, Sound, Ring, Letter, Pin, Orbit, Game, Shop, Snap, Shine,
}
pub fn mood(id: &str, kind: Kind) -> Mood {
    let p = package(id).to_lowercase();
    let has = |v: &[&str]| v.iter().any(|k| p.contains(k));
    match kind {
        Kind::Phone => return Mood::Ring,
        Kind::Sms => return Mood::Chat,
        Kind::Mail => return Mood::Letter,
        Kind::Music | Kind::Radio | Kind::Recorder => return Mood::Sound,
        Kind::Maps => return Mood::Pin,
        Kind::Browser => return Mood::Orbit,
        Kind::Store => return Mood::Shop,
        Kind::Camera => return Mood::Snap,
        _ => {}
    }
    match () {
        _ if has(&["youtube.music", "spotify", "deezer", "soundcloud", "music", "muzik", "fizy", "shazam"]) => Mood::Sound,
        _ if has(&["whatsapp", "telegram", "messag", "facebook.orca", "signal", "discord", "viber", "bip", "skype", "slack"]) => Mood::Chat,
        _ if has(&["instagram", "facebook", "musically", "tiktok", "twitter", "snapchat", "pinterest", "threads", "barcelona", "tinder", "reddit", "tumblr"]) => Mood::Like,
        _ if has(&["youtube", "netflix", "twitch", "primevideo", "avod", "disney", "vlc", "video", "exxen", "blutv", "puhu", "tv.kick", "kick.mobile", "player"]) => Mood::Play,
        _ if has(&["android.gm", "outlook", "mail"]) => Mood::Letter,
        _ if has(&["maps", "waze", "navi", "moovit", "bitaksi", "uber", "martı"]) => Mood::Pin,
        _ if has(&["firefox", "chrome", "browser", "opera", "duckduckgo", "brave", "vivaldi", "emmx"]) => Mood::Orbit,
        _ if has(&["steam", "game", "supercell", "roblox", "minecraft", "epic", "unity", "king.", "oyun", "chess", "pubg", "playrix"]) => Mood::Game,
        _ if has(&["trendyol", "hepsiburada", "amazon", "getir", "yemeksepeti", "migros", "a101", "bim", "sok", "n11", "letgo", "sahibinden", "dolap", "aliexpress", "temu", "fdroid", "vending", "shop", "store"]) => Mood::Shop,
        _ => Mood::Shine,
    }
}

/// Uygulamanın işine uygun küçük canlandırma; simgenin arkasında kalır.
pub(crate) fn app(a: &App, cv: &mut Canvas, r: Rect, uid: u32, id: &str, g: &Ground, ink: Color) {
    let period = match a.cfg.app_fx {
        0 => return,
        1 => 9.0,
        _ => 3.4,
    };
    let len = 3.4;
    let now = a.drift + (uid.wrapping_mul(7919) % 97) as f32 / 97.0 * period;
    let t = now % period;
    let live = a.drift_v.min(1.0);
    if t > len || live < 0.02 {
        return;
    }
    let f = t / len;
    let k = (smooth((f / 0.14).min(1.0)) * smooth(((1.0 - f) / 0.18).min(1.0))) * live;
    let real = a.real(id);
    let tone = a.icons.get(real).map(|i| i.tone);
    let col = if g.mean().luma() > 0.6 { tone.map_or(a.acc, |c| Color(c.0, c.1, c.2, 255)) } else { ink };
    let z = r.w.min(r.h);
    let (cx, cy) = (r.cx(), r.cy());
    cv.save();
    cv.clip(r);
    match mood(real, a.kind(id)) {
        Mood::Chat => {
            let was = cv.shape;
            cv.shape = 2;
            for i in 0..2 {
                let p = ((f - 0.08 - 0.34 * i as f32) / 0.12).clamp(0.0, 1.0);
                let p = smooth(p);
                if p <= 0.0 {
                    continue;
                }
                let (w, h) = (z * 0.34 * p, z * 0.19 * p);
                let left = i == 1;
                let x = if left { r.x + z * 0.09 } else { r.x + r.w - z * 0.09 - w };
                let y = if left { r.y + r.h - z * 0.07 - h } else { r.y + z * 0.07 };
                cv.tile(Rect::new(x, y, w, h), h * 0.45, col.a(0.24 * k), None);
                let tx = if left { x + w * 0.12 } else { x + w * 0.88 };
                let d = if left { -1.0 } else { 1.0 };
                cv.poly(&[(tx, y + h * 0.5), (tx + d * w * 0.24, y + h * 1.12), (tx - d * w * 0.2, y + h)], col.a(0.24 * k));
                for j in 0..3 {
                    let up = ((t * 7.0 - j as f32 * 0.9).sin() * 0.5 + 0.5) * h * 0.14;
                    cv.disc(x + w * (0.27 + 0.23 * j as f32), y + h * 0.5 - up, h * 0.11, col.a(0.9 * k));
                }
            }
            cv.shape = was;
        }
        Mood::Like => {
            for i in 0..6u32 {
                let p = ((f - i as f32 * 0.09) / 0.55).clamp(0.0, 1.0);
                if p <= 0.0 || p >= 1.0 {
                    continue;
                }
                let x = r.x + r.w * (0.16 + 0.68 * rnd(i + uid, 1)) + (p * 7.0 + i as f32).sin() * z * 0.05;
                let pop = smooth((p / 0.15).min(1.0));
                heart(cv, x, r.y + r.h * (0.98 - 0.92 * p), z * (0.05 + 0.045 * rnd(i, 2)) * pop, Color::hex(0xff3b62).mix(WHITE, if g.mean().luma() > 0.6 { 0.0 } else { 0.45 }).a((1.0 - p) * 0.95 * live));
            }
        }
        Mood::Play => {
            for i in 0..2 {
                let p = (t * 0.7 + i as f32 * 0.5).fract();
                cv.ring(cx, cy, z * (0.26 + 0.26 * p), z * 0.014, col.a((1.0 - p) * 0.5 * k));
            }
            let (x, y, w, h) = (r.x + r.w * 0.1, r.y + r.h - z * 0.07, r.w * 0.8, z * 0.022);
            cv.rect(Rect::new(x, y, w, h), col.a(0.22 * k));
            cv.rect(Rect::new(x, y, w * f, h), col.a(0.9 * k));
            cv.disc(x + w * f, y + h / 2.0, z * 0.026, col.a(k));
        }
        Mood::Sound => {
            let n = 9;
            let w = r.w * 0.8 / n as f32;
            for i in 0..n {
                let h = z * (0.05 + 0.17 * ((t * (5.0 + rnd(i, 3) * 4.0) + i as f32 * 1.9).sin() * 0.5 + 0.5));
                cv.rect(Rect::new(r.x + r.w * 0.1 + i as f32 * w + w * 0.18, r.y + r.h - z * 0.05 - h, w * 0.64, h), col.a(0.5 * k));
            }
        }
        Mood::Ring => {
            for i in 0..3 {
                let p = (t * 0.8 + i as f32 / 3.0).fract();
                cv.ring(cx, cy, z * (0.2 + 0.34 * p), z * 0.016, col.a((1.0 - p) * 0.6 * k));
            }
        }
        Mood::Letter => {
            for i in 0..3 {
                let p = ((f - i as f32 * 0.2) / 0.5).clamp(0.0, 1.0);
                if p > 0.0 && p < 1.0 {
                    let x = r.x + r.w * [0.2, 0.78, 0.5][i] + (cx - r.x - r.w * [0.2, 0.78, 0.5][i]) * p;
                    cv.icon(ic::MAIL, x, r.y + r.h * (1.02 - 0.5 * p), z * 0.17 * (1.0 - 0.4 * p), col.a((p * 3.0).min(1.0) * (1.0 - p) * 1.4_f32.min(1.0) * live));
                }
            }
        }
        Mood::Pin => {
            for i in 0..2 {
                let p = (t * 0.62 + i as f32 * 0.5).fract();
                let (w, h) = (z * (0.08 + 0.34 * p), z * (0.03 + 0.10 * p));
                let y = cy + z * 0.24;
                let v: Vec<(f32, f32)> = (0..=28).map(|i| i as f32 / 28.0 * TAU).map(|g| (cx + g.cos() * w, y + g.sin() * h)).collect();
                for s in v.windows(2) {
                    cv.line(s[0], s[1], z * 0.014, col.a((1.0 - p) * 0.75 * k));
                }
            }
        }
        Mood::Orbit => {
            for i in 0..3 {
                for j in 0..7 {
                    let g = t * 2.6 + i as f32 * TAU / 3.0 - j as f32 * 0.13;
                    let (x, y) = (cx + g.cos() * z * 0.38, cy + g.sin() * z * 0.36);
                    cv.disc(x, y, z * 0.026 * (1.0 - j as f32 * 0.11), col.a((1.0 - j as f32 / 7.0) * 0.8 * k));
                }
            }
        }
        Mood::Game => {
            for i in 0..12u32 {
                let p = (rnd(i, 1) + t * (0.32 + 0.3 * rnd(i, 2))).fract();
                let (x, y) = (r.x + r.w * rnd(i + uid, 3), r.y + r.h * (1.02 - p));
                let q = z * (0.02 + 0.03 * rnd(i, 4)) * (1.0 - p * 0.5);
                cv.poly(&[(x, y - q), (x + q, y), (x, y + q), (x - q, y)], col.a((1.0 - p) * 0.75 * k));
            }
        }
        Mood::Shop => {
            for i in 0..4 {
                let p = ((f - i as f32 * 0.13) / 0.5).clamp(0.0, 1.0);
                if p > 0.0 && p < 1.0 {
                    let x = r.x + r.w * [0.14, 0.84, 0.32, 0.68][i];
                    cv.icon(ic::SHOPPING_BAG, x, r.y + r.h * (-0.05 + 1.05 * p * p), z * 0.15, col.a((1.0 - p).min(0.5) * 1.6 * live));
                }
            }
        }
        Mood::Snap => {
            let p = ((f - 0.3) / 0.2).clamp(0.0, 1.0);
            let m = z * (0.10 + 0.05 * (1.0 - (f / 0.3).min(1.0)));
            let (l0, w) = (z * 0.12, z * 0.018);
            for (sx, sy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0f32)] {
                let (x, y) = (r.x + m + sx * (r.w - 2.0 * m), r.y + m + sy * (r.h - 2.0 * m));
                let (dx, dy) = (1.0 - 2.0 * sx, 1.0 - 2.0 * sy);
                cv.line((x, y), (x + dx * l0, y), w, col.a(0.8 * k));
                cv.line((x, y), (x, y + dy * l0), w, col.a(0.8 * k));
            }
            if p > 0.0 && p < 1.0 {
                cv.rect(r, if g.mean().luma() > 0.6 { col } else { WHITE }.a((1.0 - p) * 0.55 * live));
            }
        }
        Mood::Shine => {
            let p = (f / 0.42).min(1.0);
            if p < 1.0 {
                let x = r.x - r.w * 0.5 + p * (r.w * 2.0);
                let c = if g.mean().luma() > 0.6 { col } else { WHITE };
                for (w, al) in [(0.30, 0.10), (0.16, 0.13)] {
                    let w = r.w * w;
                    cv.poly(&[(x - w, r.y + r.h), (x + w, r.y + r.h), (x + w + r.h * 0.45, r.y), (x - w + r.h * 0.45, r.y)], c.a(al * live));
                }
            }
        }
    }
    cv.restore();
}
