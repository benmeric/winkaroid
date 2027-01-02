//! Ekranların çizimi. Durumu değiştirmez; dokunma alanlarını `Canvas::hit` ile bildirir.
use crate::app::*;
use crate::canvas::{Canvas, Color, Mat, Rect, Tex, BLACK, WHITE};
use crate::grid::{Size, Tile, What};
use crate::ground::{self, Ground};
use crate::icons as ic;
use crate::kinds::Kind;
use crate::settings::*;
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};

pub(crate) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
fn ease_in(t: f32) -> f32 {
    t.clamp(0.0, 1.0).powi(2)
}
pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub dim: Color,
    pub line: Color,
    pub acc: Color,
}

impl App {
    pub(crate) fn theme(&self) -> Theme {
        if self.cfg.dark {
            Theme { bg: BLACK, fg: WHITE, dim: Color::hex(0xa6a6a6), line: Color::hex(0x3a3a3a), acc: self.acc }
        } else {
            Theme { bg: WHITE, fg: Color::hex(0x111111), dim: Color::hex(0x5c5c5c), line: Color::hex(0xc8c8c8), acc: self.acc }
        }
    }
}

pub fn draw(a: &App, cv: &mut Canvas) {
    let t = a.theme();
    // Kilitliyken arkası çizilmez: hem gizli kalır hem pil harcamaz.
    if a.ring.is_none() && a.lock_covers() {
        return a.draw_lock(cv);
    }
    cv.rect(Rect::new(0.0, 0.0, a.w, a.h), t.bg);
    if a.settings_a < 0.999 {
        backdrop(a, cv, &t);
        let front = a.cfg.fx_front && !matches!(a.trans, Trans::Hidden { .. });
        if !front {
            crate::fun::layer(a, cv, &t);
        }
        if !matches!(a.trans, Trans::Hidden { .. }) {
            if a.page.abs() < 0.999 {
                start(a, cv, &t);
                if front {
                    cv.save();
                    cv.fade((1.0 - a.page.abs()) * 0.8);
                    crate::fun::layer(a, cv, &t);
                    cv.restore();
                }
            }
            if a.page < -0.001 {
                crate::feed::draw(a, cv, &t);
            }
            if a.page > 0.001 {
                list(a, cv, &t);
            }
            if a.jump_a > 0.004 {
                jump(a, cv, &t);
            }
            if a.fold_a > 0.004 {
                crate::drawer::fold(a, cv, &t);
            }
            if a.menu_a > 0.004 {
                menu(a, cv, &t);
            }
        }
    }
    if a.settings_a > 0.004 {
        crate::pages::draw(a, cv, &t);
    }
    if a.settings_a < 0.5 && !matches!(a.trans, Trans::Hidden { .. }) {
        crate::drawer::banner(a, cv, &t);
        crate::drawer::lift(a, cv, &t);
    }
    if a.input_a > 0.004 {
        crate::compose::draw(a, cv, &t);
    }
    if a.kb_a > 0.004 && a.cfg.ime == 0 && !matches!(a.trans, Trans::Hidden { .. }) {
        keyboard(a, cv, &t);
    }
    crate::fun::touches(a, cv, &t);
    crate::drawer::toast(a, cv, &t);
    if a.cfg.status {
        status_bar(a, cv, &t);
    }
    if a.cfg.nav {
        nav_bar(a, cv, &t);
    }
    if a.locked() {
        a.draw_lock(cv);
    }
    a.draw_ring(cv);
}

// ---- arka planlar -----------------------------------------------------------

fn backdrop(a: &App, cv: &mut Canvas, t: &Theme) {
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    let time = a.drift;
    // Sayfa değişirken ve kaydırırken arka plan içerikten yavaş hareket eder.
    let (px, py) = (a.page * 0.22, a.start.shown() / a.h * 0.12);
    let deep = |k: f32| t.bg.mix(t.acc, k);
    match a.cfg.bg {
        BG_AURORA => cv.mesh(full, 14, 26, |x, y| {
            let (u, v) = (x + px, y + py);
            let w1 = (u * 3.1 + time * 0.22 + (v * 2.3 - time * 0.13).sin() * 1.3).sin();
            let w2 = (v * 4.2 - time * 0.17 + (u * 2.7 + time * 0.19).cos() * 1.5).sin();
            let k = ((w1 + w2) * 0.25 + 0.5).powf(1.6);
            let c = t.acc;
            // Komşu ton: kanallar kaydırılarak vurgu renginden türetilir.
            let near = Color(c.2, c.0, c.1, 255).mix(c, 0.45);
            t.bg.mix(c.mix(near, w2 * 0.5 + 0.5), if a.cfg.dark { 0.10 + k * 0.62 } else { 0.05 + k * 0.42 })
        }),
        BG_STARS => {
            cv.mesh(full, 2, 8, |_, y| deep(0.05 + y * 0.30));
            let mut z = 7u32;
            let mut rnd = || {
                z ^= z << 13;
                z ^= z >> 17;
                z ^= z << 5;
                (z % 10_000) as f32 / 10_000.0
            };
            for _ in 0..130 {
                let (x, y, d, ph) = (rnd(), rnd(), rnd(), rnd());
                let depth = 0.25 + d * d;
                let x = (x - px * depth + time * 0.004 * depth).rem_euclid(1.0) * a.w;
                let y = (y - py * 3.0 * depth).rem_euclid(1.0) * a.h;
                let tw = 0.55 + 0.45 * (time * (0.8 + ph * 1.6) + ph * 40.0).sin();
                let r = (0.6 + depth * 1.3) * a.s;
                cv.poly(&[(x, y - r), (x + r, y), (x, y + r), (x - r, y)], t.fg.a(tw * (0.3 + d * 0.6)));
            }
        }
        BG_SHAPES => {
            cv.mesh(full, 2, 6, |x, y| deep(0.10 + (x + y) * 0.14));
            let n = 5;
            let z = a.w / n as f32;
            for j in -1..(a.h / z) as i32 + 3 {
                for i in -1..=n {
                    let (fx, fy) = (i as f32 + (j & 1) as f32 * 0.5, j as f32);
                    let wave = (fx * 0.9 + fy * 0.7 + time * 0.5).sin() * 0.5 + 0.5;
                    let r = z * (0.18 + 0.30 * wave);
                    let (cx, cy) = ((fx + 0.5 - px * 1.5) * z, (fy + 0.5 - py * 4.0) * z);
                    cv.poly(&[(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], t.acc.a(0.10 + 0.22 * wave));
                }
            }
        }
        BG_PHOTO => {
            if let Some(z) = a.wall {
                cv.image(Tex::Wall, full, wall_uv(a, z, full), WHITE, false);
                cv.rect(full, t.bg.a((a.cfg.dim * 0.9 + a.page.abs() * 0.45).min(0.94)));
            }
        }
        BG_PLAIN | BG_WINDOW => {}
        BG_BLEND => {
            let c = crate::style::corners(a, t.acc).map(|c| t.bg.mix(c, if a.cfg.dark { 0.55 } else { 0.42 }));
            cv.mesh(full, 6, 12, |x, y| c[0].mix(c[1], x).mix(c[2].mix(c[3], x), (y + py).min(1.0)));
        }
        _ => crate::fun::backdrop(a, cv, t),
    }
}

fn wall_uv(a: &App, (ww, wh): (f32, f32), r: Rect) -> [f32; 4] {
    let (ex, ey) = (0.10 * a.w, 0.12 * a.h);
    let k = ((a.w + ex) / ww).max((a.h + ey) / wh);
    let ox = (ww * k - a.w - ex) / 2.0 + a.page * ex;
    let oy = (wh * k - a.h - ey) / 2.0 + (a.start.shown() * 0.12).clamp(0.0, ey);
    [(r.x + ox) / (ww * k), (r.y + oy) / (wh * k), (r.x + r.w + ox) / (ww * k), (r.y + r.h + oy) / (wh * k)]
}

// ---- üst ve alt çubuk ---------------------------------------------------------

fn status_bar(a: &App, cv: &mut Canvas, t: &Theme) {
    let (s, p) = (a.s, &a.phone);
    let y = a.top / 2.0;
    let m = 16.0 * s;
    let off = t.fg.a(0.28);
    let c = &a.clock;
    let mut time = if a.cfg.show_clock { a.hhmm(c.hour, c.min) } else { String::new() };
    if a.cfg.show_date {
        let d = format!("{} {}", c.day, tr::month(c.month).chars().take(3).collect::<String>());
        time = if time.is_empty() { d } else { format!("{d}  {time}") };
    }
    let w = cv.measure(&time, Bold, 13.5 * s);
    // Şebeke: yükselen beş çubuk; saat soldaysa onun sağında başlar
    let mut x = m;
    if a.cfg.clock_at == 2 && !time.is_empty() {
        cv.text(&time, x, y + 4.8 * s, Bold, 13.5 * s, t.fg);
        x += w + 12.0 * s;
    }
    for i in 0..5 {
        let h = (4.0 + i as f32 * 2.1) * s;
        if !a.cfg.show_signal {
            break;
        }
        let on = p.cell.is_some_and(|c| i <= c as usize);
        cv.rect(Rect::new(x, y + 6.0 * s - h, 2.6 * s, h), if on { t.fg } else { off });
        x += 4.2 * s;
    }
    x += 12.0 * s;
    if let Some(w) = p.wifi.filter(|_| a.cfg.show_signal) {
        cv.icon(ic::WIFI, x, y, 15.0 * s, t.fg.a(0.45 + 0.1375 * w as f32));
    }
    // Saat ve pil
    let mut x = match a.cfg.clock_at {
        0 => {
            cv.text(&time, a.w - m - w, y + 4.8 * s, Bold, 13.5 * s, t.fg);
            a.w - m - w
        }
        k => {
            if k == 1 {
                cv.text(&time, (a.w - w) / 2.0, y + 4.8 * s, Bold, 13.5 * s, t.fg);
            }
            a.w - m + 12.0 * s
        }
    };
    if p.battery > 0 && a.cfg.show_battery {
        let b = Rect::new(x - 34.0 * s, y - 5.0 * s, 20.0 * s, 10.5 * s);
        cv.frame(b, 1.1 * s, t.fg);
        cv.rect(Rect::new(b.x + b.w, b.y + 3.0 * s, 1.8 * s, 4.5 * s), t.fg);
        let full = b.inset(2.3 * s);
        let col = if p.battery <= 15 && !p.charging { Color::hex(0xe5483a) } else { t.fg };
        cv.rect(Rect::new(full.x, full.y, full.w * p.battery.min(100) as f32 / 100.0, full.h), col);
        let pct = format!("%{}", p.battery);
        let pct = if tr::english() { format!("{}%", p.battery) } else { pct };
        x = b.x - 5.0 * s - cv.measure(&pct, Light, 12.0 * s);
        if a.cfg.percent {
            cv.text(&pct, x, y + 4.3 * s, Light, 12.0 * s, t.fg);
        } else {
            x = b.x - 4.0 * s;
        }
        if a.saving() {
            cv.icon(ic::ENERGY_SAVINGS_LEAF, x - 9.0 * s, y, 14.0 * s, Color::hex(0x49b35b));
            x -= 15.0 * s;
        }
        if p.charging {
            cv.icon(ic::BOLT, x - 9.0 * s, y, 13.0 * s, t.fg);
        }
    }
}

/// WinKaroid işareti: solda iki kutu, sağda antenli yarım baş. `z`: yarı yükseklik
pub(crate) fn logo(cv: &mut Canvas, cx: f32, cy: f32, z: f32, [up, down, c]: [Color; 3]) {
    // Çizim 205 birimlik yarı boya göre ölçülür; boşluk 21 birimdir.
    let k = z / 205.0;
    let p = |x: f32, y: f32| (cx + x * k, cy + y * k);
    for d in [-1.0f32, 1.0] {
        // İçe bakan köşesi yuvarlak kare
        let mut v = vec![p(-205.0, d * 10.5), p(-205.0, d * 205.0), p(-10.5, d * 205.0)];
        v.extend((0..=5).map(|i| i as f32 / 5.0 * std::f32::consts::FRAC_PI_2).map(|a| p(-31.5 + 21.0 * a.cos(), d * (31.5 - 21.0 * a.sin()))));
        cv.poly(&v, if d < 0.0 { up } else { down });
    }
    let arc = |i: usize, n: usize| (i as f32 / n as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
    let mut low = vec![p(10.5, 10.5)];
    low.extend((0..=20).map(|i| arc(i, 20)).map(|(s, c)| p(10.5 + 194.5 * c, 10.5 + 194.5 * s)));
    cv.poly(&low, c);
    // Üst çeyrek, göz deliğinin çevresinde dilim dilim çizilir ki delikten zemin görünsün.
    let eye = (100.0f32, -89.5f32);
    let mut edge: Vec<(f32, f32)> = (0..=8).map(|i| (10.5, -10.5 - 194.5 * i as f32 / 8.0)).collect();
    edge.extend((0..=24).rev().map(|i| arc(i, 24)).map(|(s, c)| (10.5 + 194.5 * c, -10.5 - 194.5 * s)));
    edge.extend((0..=8).map(|i| (205.0 - 194.5 * i as f32 / 8.0, -10.5)));
    let rim = |q: (f32, f32)| {
        let (dx, dy) = (q.0 - eye.0, q.1 - eye.1);
        let l = (dx * dx + dy * dy).sqrt();
        p(eye.0 + dx / l * 19.0, eye.1 + dy / l * 19.0)
    };
    for w in edge.windows(2) {
        cv.poly(&[rim(w[0]), p(w[0].0, w[0].1), p(w[1].0, w[1].1), rim(w[1])], c);
    }
    cv.line(p(100.0, -180.0), p(135.0, -239.0), 15.5 * k, c);
    let (x, y) = p(135.0, -239.0);
    cv.disc(x, y, 7.75 * k, c);
}

fn nav_bar(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let r = Rect::new(0.0, a.h - a.bottom, a.w, a.bottom);
    let (back, ink) = match a.cfg.nav_style {
        1 => (t.acc, crate::ground::ink(t.acc)),
        // Saydam çubuk yalnız ana sayfada; yazıların üstünde okunmaz olurdu.
        2 if a.stack.is_empty() && a.page.abs() < 0.5 => (t.bg.a(0.0), if a.cfg.photo_bg() { WHITE } else { t.fg }),
        _ => (t.bg.a(0.86), t.fg),
    };
    cv.rect(r, back);
    if back.3 == 0 {
        // Tuşlar kutuların üstünde de seçilsin diye alttan yumuşak bir gölge
        let q = Rect::new(0.0, r.y - 34.0 * s, r.w, r.h + 34.0 * s);
        let shade = if a.cfg.photo_bg() { crate::canvas::BLACK } else { t.bg };
        cv.mesh(q, 1, 6, |_, y| shade.a((y * 1.5).min(1.0) * 0.86));
    }
    cv.hit(r, Hit::Block);
    let third = a.w / 3.0;
    for (i, id) in [Hit::NavBack, Hit::NavHome, Hit::NavSearch].into_iter().enumerate() {
        let q = Rect::new(i as f32 * third, r.y, third, r.h);
        let on = a.tilt.as_ref().filter(|z| z.hit == id).map_or(0.0, |z| z.amt);
        let c = if a.cfg.nav_style == 1 { ink.a(1.0 - 0.4 * on) } else { ink.mix(t.acc, on) };
        cv.save();
        cv.transform(Mat::scale(1.0 - 0.16 * on, q.cx(), q.cy()));
        match id {
            Hit::NavBack => cv.icon(ic::ARROW_BACK, q.cx(), q.cy(), 25.0 * s, c),
            Hit::NavHome => match a.cfg.nav_mark {
                1 => {
                    cv.disc(q.cx(), q.cy(), 8.5 * s, c);
                }
                2 => cv.frame(Rect::new(q.cx() - 9.0 * s, q.cy() - 9.0 * s, 18.0 * s, 18.0 * s), 2.2 * s, c),
                3 => cv.icon(ic::HOME, q.cx(), q.cy(), 26.0 * s, c),
                _ => logo(cv, q.cx(), q.cy() + 1.5 * s, 12.5 * s, [c; 3]),
            },
            _ => {
                let i = [ic::SEARCH, ic::APPS, ic::NEWSPAPER, ic::NOTIFICATIONS, ic::SETTINGS, ic::FLASHLIGHT_ON][a.cfg.nav_right.min(5) as usize];
                cv.icon(i, q.cx(), q.cy(), 25.0 * s, c)
            }
        }
        cv.restore();
        cv.hit(q, id);
    }
}

/// Öğenin sayfa geçişi ve basınca eğilme dönüşümü. Çağıran `restore` yapmalıdır.
pub(crate) fn pose(a: &App, cv: &mut Canvas, r: Rect, hit: Hit) {
    cv.save();
    let order = (r.cy() / a.h).clamp(0.0, 1.0) * 0.7 + (r.cx() / a.w).clamp(0.0, 1.0) * 0.3;
    let turn = |ang: f32| Mat::rotate3d(0.0, ang, 0.0, r.cy(), a.w / 2.0, a.h / 2.0, a.w * 2.4);
    match &a.trans {
        Trans::Out { t0, hit: h, .. } => {
            let delay = if *h == Some(hit) { 0.10 } else { (1.0 - order) * 0.08 };
            let f = (((a.now - t0) / a.pace()) as f32 - delay) / (OUT as f32 - 0.10);
            cv.transform(turn(ease_in(f) * 1.45));
            cv.fade(1.0 - ease_in((f - 0.35) / 0.65));
        }
        Trans::In { t0 } => {
            let el = if *t0 < 0.0 { 0.0 } else { ((a.now - t0) / a.pace()) as f32 };
            let f = (el - order * 0.12) / (IN as f32 - 0.12);
            cv.transform(turn(-(1.0 - ease_out(f)) * 0.95));
            cv.fade(smooth(f * 2.2));
        }
        _ => {}
    }
    if let Some(t) = a.tilt.as_ref().filter(|t| t.hit == hit && t.amt > 0.0) {
        // Geniş satırlarda açı küçülür ki eğim her boyda aynı hissedilsin.
        let k = |len: f32| (0.17 * (150.0 * a.s / len.max(1.0)).min(1.0)).max(0.02) * t.amt;
        cv.transform(Mat::rotate3d(t.ny * k(r.h), t.nx * k(r.w), r.cx(), r.cy(), r.cx(), r.cy(), 420.0 * a.s));
        cv.transform(Mat::scale(1.0 - 0.025 * t.amt, r.cx(), r.cy()));
    }
}

// ---- başlangıç -----------------------------------------------------------

fn start(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let scroll = a.start.shown();
    cv.save();
    if a.page > 0.0 && a.cfg.drawer == 1 {
        // Çekmece alttan gelirken ana sayfa geriye çekilir.
        cv.transform(Mat::scale(1.0 - a.page * 0.12, a.w / 2.0, a.h * 0.4));
        cv.fade(1.0 - a.page);
    } else if a.page != 0.0 {
        let edge = if a.page > 0.0 { a.w } else { 0.0 };
        cv.transform(Mat::translate(-(a.page * a.w).round(), 0.0));
        cv.transform(Mat::rotate3d(0.0, a.page * 0.55, edge, a.h / 2.0, a.w / 2.0, a.h / 2.0, a.w * 2.4));
        cv.fade(1.0 - a.page.abs() * 0.6);
    }
    let block = a.block();
    if let Some(b) = block.filter(|b| b.h > 1.0) {
        folder_block(a, cv, t, b, scroll);
    }
    let dragged = a.drag.as_ref().map(|d| d.uid);
    for x in a.tiles.iter().filter(|x| Some(x.uid) != dragged) {
        tile_slot(a, cv, t, x, scroll);
    }
    let bottom = a.tiles.iter().filter(|x| Some(x.uid) != dragged).filter_map(|x| Some(x.at?.1 + a.wh(x).1)).fold(0.0, f32::max);
    let bottom = block.map_or(bottom, |b| bottom.max(b.y + b.h));

    if a.edit_a < 0.99 && (a.cfg.ends || a.tiles.is_empty()) {
        let (r, y) = (21.0 * s, bottom - scroll + 42.0 * s);
        let x = a.w - a.geo().m - r - 2.0 * s;
        let area = Rect::new(x - r * 1.5, y - r * 1.5, r * 3.0, r * 3.0);
        pose(a, cv, Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), Hit::Arrow);
        cv.fade(1.0 - a.edit_a);
        cv.ring(x, y, r, 1.7 * s, t.fg);
        // Ok, menünün geleceği yönü gösterir.
        cv.icon(if a.cfg.drawer == 1 { ic::ARROW_UPWARD } else { ic::ARROW_FORWARD }, x, y, 24.0 * s, t.fg);
        cv.hit(area, Hit::Arrow);
        cv.restore();
        let x = a.geo().m + r + 2.0 * s;
        pose(a, cv, Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), Hit::Add);
        cv.fade(1.0 - a.edit_a);
        cv.ring(x, y, r, 1.7 * s, t.fg);
        cv.icon(ic::ADD, x, y, 24.0 * s, t.fg);
        cv.hit(Rect::new(x - r * 1.5, y - r * 1.5, r * 3.0, r * 3.0), Hit::Add);
        cv.restore();
    }
    if a.tiles.is_empty() && !a.apps.is_empty() {
        cv.text(l("Artıya dokunup kutu ekle ya da ayarlardan hazır düzen seç.", "Tap plus to add tiles, or pick a layout in settings."), a.geo().m + 6.0 * s, a.pad_top() + 40.0 * s, Light, 16.0 * s, t.dim);
    }
    // Durum çubuğunun altı okunur kalsın.
    if scroll > 0.0 {
        cv.mesh(Rect::new(0.0, 0.0, a.w, a.top * 1.5), 1, 3, |_, y| t.bg.a(0.92 * (1.0 - y * y)));
    }
    if a.edit_a > 0.01 {
        edit_bar(a, cv, t);
    }
    if let Some(x) = dragged.and_then(|u| a.find(u)) {
        tile_slot(a, cv, t, x, scroll);
    }
    cv.restore();
}

fn edit_bar(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let h = EDIT_BAR * s + a.bottom;
    let y = a.h - h * a.edit_a;
    let bg = if a.cfg.dark { Color::hex(0x1c1c1c) } else { Color::hex(0xe6e6e6) };
    cv.rect(Rect::new(0.0, y, a.w, h), bg);
    cv.hit(Rect::new(0.0, y, a.w, h), Hit::Block);
    // Üst sıra: hazır boylar, küçük resimleriyle
    let now = a.edit.and_then(|u| a.find(u)).map(|x| x.size);
    let cols = a.cfg.cols();
    let v: Vec<Size> = Size::ALL.into_iter().filter(|z| z.span().0 <= cols).collect();
    let w = (a.w - 12.0 * s) / v.len() as f32;
    for (i, z) in v.into_iter().enumerate() {
        let r = Rect::new(6.0 * s + i as f32 * w, y + 4.0 * s, w, 56.0 * s);
        let on = now == Some(z);
        let (zw, zh) = z.span();
        let k = 7.6 * s;
        let q = Rect::new(r.cx() - zw as f32 * k / 2.0, r.y + 18.0 * s - zh as f32 * k / 2.0, zw as f32 * k - 1.5 * s, zh as f32 * k - 1.5 * s);
        if on {
            cv.rect(Rect::new(r.x + 2.0 * s, r.y, r.w - 4.0 * s, r.h), t.acc.a(0.35));
        }
        cv.rect(q, if on { t.acc } else { t.fg.a(0.55) });
        let txt = format!("{zw}x{zh}");
        let tw = cv.measure(&txt, Light, 11.5 * s);
        cv.text(&txt, r.cx() - tw / 2.0, r.y + 50.0 * s, Light, 11.5 * s, t.fg);
        cv.hit(r, Hit::EditSize(z));
    }
    let keys = [
        (ic::CHECK, l("Bitti", "Done"), Hit::EditDone), (ic::UNDO, l("Geri al", "Undo"), Hit::EditUndo), (ic::FORMAT_PAINT, l("Zemin", "Colour"), Hit::EditColor),
        (ic::EDIT, l("Düzenle", "Edit"), Hit::EditMore), (ic::GRID_VIEW, l("Toparla", "Tidy"), Hit::EditPack), (ic::ADD, l("Ekle", "Add"), Hit::Add),
        (ic::SETTINGS, l("Ayarlar", "Settings"), Hit::EditSettings),
    ];
    let w = a.w / keys.len() as f32;
    for (i, (icon, name, hit)) in keys.into_iter().enumerate() {
        let r = Rect::new(i as f32 * w, y + 62.0 * s, w, 60.0 * s);
        pose(a, cv, r, hit);
        let c = if hit == Hit::EditUndo && a.past.is_empty() { t.fg.a(0.35) } else { t.fg };
        cv.icon(icon, r.cx(), r.y + 20.0 * s, 24.0 * s, c);
        let tw = cv.measure(name, Light, 11.5 * s).min(w - 4.0 * s);
        cv.text_fit(name, r.cx() - tw / 2.0, r.y + 46.0 * s, Light, 11.5 * s, c, w - 2.0 * s);
        cv.hit(r, hit);
        cv.restore();
    }
}

fn folder_block(a: &App, cv: &mut Canvas, t: &Theme, b: Block, scroll: f32) {
    let Some(f) = a.folder.and_then(|u| a.find(u)) else { return };
    let What::Folder { name, kids } = &f.what else { return };
    let (s, g) = (a.s, a.geo());
    let y = b.y - scroll;
    let r = Rect::new(0.0, y, a.w, b.h - g.g);
    pose(a, cv, r, Hit::FolderArea);
    cv.clip(r);
    cv.rect(r, t.fg.a(0.09 * a.folder_a));
    // Bloğun hangi klasöre ait olduğunu gösteren üçgen yerine vurgu çizgisi.
    if let Some((fx, _)) = f.at {
        cv.rect(Rect::new(fx, y, a.wh(f).0, 3.0 * s), t.acc);
    }
    cv.hit(r, Hit::FolderArea);
    let renaming = a.rename.as_ref().filter(|r| r.0 == f.uid).map(|r| r.1.as_str());
    let (ty, size) = (y + 28.0 * s, 18.0 * s);
    let shown = renaming.unwrap_or(name);
    let w = if shown.is_empty() && renaming.is_none() {
        cv.text(l("Klasöre ad verin", "Name this folder"), g.m + 4.0 * s, ty, Light, size, t.dim)
    } else {
        cv.text_fit(shown, g.m + 4.0 * s, ty, Light, size, t.fg, a.w - 100.0 * s)
    };
    if renaming.is_some() {
        cv.rect(Rect::new(g.m + 6.0 * s + w, ty - 16.0 * s, 1.5 * s, 20.0 * s), t.acc);
        cv.rect(Rect::new(g.m, y + 38.0 * s, a.w - 2.0 * g.m, 1.0 * s), t.acc);
    } else {
        cv.icon(ic::EDIT, g.m + 20.0 * s + w, ty - 6.0 * s, 16.0 * s, t.dim);
    }
    cv.hit(Rect::new(0.0, y, a.w, b.head), Hit::FolderName(f.uid));
    let dragged = a.drag.as_ref().map(|d| d.uid);
    for k in kids.iter().filter(|k| Some(k.uid) != dragged) {
        tile_slot(a, cv, t, k, scroll);
    }
    cv.restore();
}

/// Kutucuğu yerine koyar: düzenleme ölçeği, sürükleme, köşe düğmeleri.
fn tile_slot(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, scroll: f32) {
    let s = a.s;
    let Some((ax, ay)) = x.at else { return };
    let (w, h) = a.wh(x);
    let r = Rect::new(ax.round(), (ay - scroll).round(), w, h);
    if r.y > a.h || r.y + r.h < 0.0 {
        return;
    }
    let sel = a.edit == Some(x.uid);
    let drag = a.drag.as_ref().is_some_and(|d| d.uid == x.uid);
    let target = a.drag.as_ref().is_some_and(|d| d.merge == Some(x.uid));
    pose(a, cv, r, Hit::Tile(x.uid));
    if a.edit_a > 0.0 {
        let k = if target { 1.06 } else if drag || sel { 1.0 } else { 1.0 - 0.09 * a.edit_a };
        cv.transform(Mat::scale(k, r.cx(), r.cy()));
        if !drag && !sel && !target {
            let ph = x.uid as f32 * 1.7;
            let t = a.now as f32;
            cv.transform(Mat::translate((t * 1.9 + ph).sin() * 1.8 * s * a.edit_a, (t * 2.3 + ph * 1.3).cos() * 1.8 * s * a.edit_a));
        }
        if !sel && !drag && !target {
            cv.fade(1.0 - 0.38 * a.edit_a);
        }
    }
    if drag {
        cv.fade(0.88);
    }
    cv.hit(r, Hit::Tile(x.uid));
    turn(a, cv, t, x, r);
    if sel && a.edit_a > 0.3 && !a.drag.as_ref().is_some_and(|d| d.uid == x.uid && d.merge.is_some()) {
        let rad = 15.0 * s * a.edit_a;
        let (cx, cy) = (r.x + r.w - 6.0 * s, r.y + 6.0 * s);
        cv.disc(cx, cy, rad, t.fg);
        cv.icon(ic::KEEP_OFF, cx, cy, 18.0 * s, t.bg);
        cv.hit(Rect::new(cx - 22.0 * s, cy - 22.0 * s, 44.0 * s, 44.0 * s), Hit::Unpin(x.uid));
        // Boyutlandırma tutamacı: sağ alt köşeden tutup çekilir.
        let busy = a.resize.as_ref().is_some_and(|z| z.uid == x.uid && z.moved);
        cv.frame(r, 2.0 * s, t.fg);
        let (cx, cy) = (r.x + r.w - 4.0 * s, r.y + r.h - 4.0 * s);
        let k = if busy { 20.0 } else { 16.0 } * s * a.edit_a;
        cv.disc(cx, cy, k, if busy { t.acc } else { t.fg });
        cv.icon(ic::SOUTH_EAST, cx, cy, 20.0 * s, if busy { WHITE } else { t.bg });
        cv.hit(Rect::new(cx - 30.0 * s, cy - 30.0 * s, 56.0 * s, 56.0 * s), Hit::Resize(x.uid));
        if busy {
            let txt = format!("{} x {}", x.size.0, x.size.1);
            let tw = cv.measure(&txt, Bold, 17.0 * s);
            let b = Rect::new(r.cx() - tw / 2.0 - 12.0 * s, r.cy() - 17.0 * s, tw + 24.0 * s, 34.0 * s);
            cv.rect(b, BLACK.a(0.72));
            cv.text(&txt, b.x + 12.0 * s, b.cy() + 6.0 * s, Bold, 17.0 * s, WHITE);
        }
    }
    cv.restore();
}

/// Kutucuğun zemini: kendisine verilen renk ya da tür, yoksa genel ayar
/// Canlı kutucuğun iki yüzü arasındaki geçiş
pub(crate) fn turn(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, r: Rect) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let f = smooth(x.flip);
    if f <= 0.0 {
        return face(a, cv, t, x, r, true);
    }
    // Karışıkta her kutucuğun kendi efekti vardır; büyük kutularda gösterişli olanlar.
    let kind = match a.cfg.flip {
        2 => {
            let big: [u8; 5] = [0, 3, 4, 6, 1];
            let small: [u8; 4] = [0, 5, 1, 4];
            let k = (x.uid as usize).wrapping_mul(7919) >> 3;
            if x.size.0 >= 2 && x.size.1 >= 2 { big[k % 5] } else { small[k % 4] }
        }
        k => k,
    };
    cv.save();
    match kind {
        // Yeni yüz alttan gelip eskisini yukarı iter.
        1 => {
            cv.clip(r);
            cv.transform(Mat::translate(0.0, -f * r.h));
            if f < 1.0 {
                face(a, cv, t, x, r, true);
            }
            cv.transform(Mat::translate(0.0, r.h));
            face(a, cv, t, x, r, false);
        }
        // Göz kırpma: arka yüz alttan yükselip kutuyu tam kaplar, ön yüz ağırdan alıp geride kalır.
        3 if f < 1.0 => {
            let up = f * r.h;
            cv.clip(r);
            cv.save();
            cv.clip(Rect::new(r.x, r.y, r.w, r.h - up));
            cv.transform(Mat::translate(0.0, -up * 0.35));
            face(a, cv, t, x, r, true);
            cv.restore();
            cv.transform(Mat::translate(0.0, r.h - up));
            cv.rect(Rect::new(r.x, r.y - 8.0 * a.s, r.w, 8.0 * a.s), Color(0, 0, 0, 60));
            cv.clip(Rect::new(r.x, r.y, r.w, up + 1.0));
            face(a, cv, t, x, r, false);
        }
        3 => face(a, cv, t, x, r, false),
        // Küp: iki yüz yan yana döner.
        4 if f < 1.0 => {
            cv.clip(r);
            cv.save();
            cv.transform(Mat::stretch(1.0, 1.0 - f, r.x, r.y));
            face(a, cv, t, x, r, true);
            cv.rect(r, Color(0, 0, 0, (110.0 * f) as u8));
            cv.restore();
            cv.transform(Mat::stretch(1.0, f, r.x, r.y + r.h));
            face(a, cv, t, x, r, false);
            cv.rect(r, Color(0, 0, 0, (110.0 * (1.0 - f)) as u8));
        }
        // Şeritler sırayla döner.
        6 if x.flip < 1.0 => {
            let n = (x.size.0 as usize * 2).clamp(3, 8);
            let w = r.w / n as f32;
            for k in 0..n {
                let q = Rect::new(r.x + k as f32 * w, r.y, w, r.h);
                let g = smooth((x.flip * 1.7 - k as f32 / n as f32 * 0.7).clamp(0.0, 1.0)) * PI;
                let front = g < FRAC_PI_2;
                cv.save();
                cv.transform(Mat::rotate3d(0.0, if front { g } else { g - PI }, q.cx(), q.cy(), q.cx(), q.cy(), 900.0 * a.s));
                cv.clip(Rect::new(q.x, q.y, q.w + 0.6, q.h));
                face(a, cv, t, x, r, front);
                cv.restore();
            }
        }
        k => {
            let ang = f * PI;
            let front = ang < FRAC_PI_2;
            let ang = if front { ang } else { ang - PI };
            let (ax, ay) = if k == 5 { (0.0, ang) } else { (ang, 0.0) };
            cv.transform(Mat::rotate3d(ax, ay, r.cx(), r.cy(), r.cx(), r.cy(), 700.0 * a.s));
            face(a, cv, t, x, r, front);
        }
    }
    cv.restore();
}

pub(crate) fn ground(a: &App, x: &Tile, acc: Color) -> Ground {
    let (acc, next) = crate::style::tile(a, x, acc);
    let g = ground_of(a, x, acc);
    if a.cfg.blend && g.c == [acc; 4] {
        let half = acc.mix(next, 0.5);
        return Ground { c: [acc, half, half, next], ..g };
    }
    g
}
fn ground_of(a: &App, x: &Tile, acc: Color) -> Ground {
    let id = x.app().unwrap_or("");
    let app = !id.is_empty() && !id.starts_with("karo:w:") && !id.starts_with(HOST);
    match x.color {
        Some(c) if c >= ground::OWN && (app || c > ground::OWN + 1) => ground::of(a, id, c - ground::OWN, acc),
        Some(c) if c < ACCENTS.len() => {
            let c = Color::hex(ACCENTS[c].1);
            Ground { c: [c; 4], icon: Some(ground::ink(c)) }
        }
        None if app => ground::of(a, id, a.cfg.ground as usize, acc),
        _ => ground::of(a, id, 0, acc),
    }
}

pub(crate) fn face(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, r: Rect, front: bool) {
    // Kutuya özel köşe ve yazı kalınlığı
    let was = (cv.shape, cv.heavy);
    if (1..=3).contains(&x.look[2]) {
        cv.shape = x.look[2] - 1;
    }
    cv.heavy = x.look[3] == 1;
    face_of(a, cv, t, x, r, front);
    (cv.shape, cv.heavy) = was;
}
fn face_of(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, r: Rect, front: bool) {
    let s = a.s;
    let small = x.size.0 == 1 || x.size.1 == 1;
    let cut = if small { 9.0 * s } else { 14.0 * s } * [0.5, 1.0, 1.7][a.cfg.cut.min(2) as usize];
    if let Some(id) = crate::extra::host_id(x) {
        return host_face(a, cv, t, x, id, r, cut);
    }
    let mut g = ground(a, x, t.acc);
    if !front && a.back_of(x) == Some(Back::Big) {
        g = back_ground(a, x, &g);
    }
    let ink = own_plate(a, cv, t, x, r, cut, &g);
    match &x.what {
        What::Folder { name, kids } => folder_face(a, cv, t, r, x.size, name, kids, ink),
        What::App(id) => match crate::widgets::W::parse(id) {
            Some(w) if !front => {
                let mut y = x.clone();
                if crate::widgets::twin(w) == Some(w) {
                    // Aynı kutunun ikinci yüzü sıradaki öğeyi gösterir.
                    y.flip = 1.0;
                    return crate::widgets::draw(a, cv, w, r, &y, ink);
                }
                (y.uid, y.data, y.name) = (0, String::new(), String::new());
                crate::widgets::draw(a, cv, crate::widgets::twin(w).unwrap_or(w), r, &y, ink)
            }
            Some(w) if crate::widgets::twin(w) == Some(w) => {
                let mut y = x.clone();
                y.flip = 0.0;
                crate::widgets::draw(a, cv, w, r, &y, ink)
            }
            Some(w) => crate::widgets::draw(a, cv, w, r, x, ink),
            None if !front => back_face(a, cv, r, x, id, ink, &g),
            None => app_face(a, cv, r, x, id, ink, &g),
        },
    }
}

/// Kutunun kendi zemin ve yazı rengi seçimi; seçim yoksa genel ayar
fn own_plate(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, r: Rect, cut: f32, g: &Ground) -> Color {
    let open = if a.cfg.photo_bg() { WHITE } else { t.fg };
    let ink = match x.look[0] {
        1 => open,
        2 => {
            cv.tile(r, cut, open.a(0.14), None);
            cv.frame(r, 1.0 * a.s, open.a(0.28));
            open
        }
        3 => {
            cv.frame(r, 1.6 * a.s, open.a(0.85));
            open
        }
        4 => {
            cv.tile4(r, cut, g.c, None);
            ground::ink(g.mean())
        }
        _ => plate(a, cv, t, r, cut, g),
    };
    match x.look[1] {
        1 => WHITE,
        2 => Color(16, 18, 22, 255),
        3 => t.acc,
        _ => ink,
    }
}

/// Zemini çizer, üstüne yazılacak rengi döndürür.
fn plate(a: &App, cv: &mut Canvas, t: &Theme, r: Rect, cut: f32, g: &Ground) -> Color {
    let op = if a.cfg.bg == BG_PLAIN { 1.0 } else { a.cfg.opacity };
    // Beyaz ve soluk zeminler saydamlaşınca kirli görünür; daha dolu kalırlar.
    let op = if g.mean().luma() > 0.66 { op.max(0.9) } else { op };
    if let Some(z) = a.wall.filter(|_| a.cfg.bg == BG_WINDOW) {
        // Kutucuk, arkadaki fotoğrafa açılan bir pencere gibidir.
        cv.tile(r, cut, WHITE, Some((Tex::Wall, wall_uv(a, z, r))));
    }
    cv.tile4(r, cut, g.c.map(|c| c.a(op)), None);
    if a.cfg.outline {
        cv.frame(r, 1.2 * a.s, t.fg.a(0.55));
    }
    let behind = if a.cfg.photo_bg() { Color::hex(0x606060) } else { t.bg };
    ground::ink(behind.mix(g.mean(), op))
}

/// Başka uygulamanın widget'ı: olduğu gibi ya da temaya uyarlanmış
fn host_face(a: &App, cv: &mut Canvas, t: &Theme, x: &Tile, id: i32, r: Rect, cut: f32) {
    let s = a.s;
    let mut ink = t.fg;
    if x.data.starts_with('1') {
        ink = plate(a, cv, t, r, cut, &ground(a, x, t.acc));
    }
    match a.live.hosts.get(&id) {
        Some(z) => cv.image(Tex::Host(z.slot), r, [0.0, 0.0, 1.0, 1.0], WHITE, false),
        None => {
            if !x.data.starts_with('1') {
                cv.rect(r, t.fg.a(0.10));
            }
            cv.icon(ic::WIDGETS, r.cx(), r.cy() - 8.0 * s, 30.0 * s, ink);
            let name = x.data.split('|').nth(2).unwrap_or("Widget");
            let w = cv.measure(name, Light, 13.0 * s).min(r.w - 12.0 * s);
            cv.text_fit(name, r.cx() - w / 2.0, r.cy() + 24.0 * s, Light, 13.0 * s, ink, r.w - 10.0 * s);
        }
    }
}

/// Büyük simgeli arka yüzün zemini: beyaz kutuda uygulamanın rengi, renkli kutuda bir ton koyusu
fn back_ground(a: &App, x: &Tile, g: &Ground) -> Ground {
    let id = a.real(x.app().unwrap_or(""));
    let tone = a.icons.get(id).filter(|_| a.glyph(id).is_none()).map(|i| i.tone);
    match tone {
        Some(c) if g.mean().luma() > 0.66 => Ground { icon: Some(ground::ink(c)), ..Ground::flat(c) },
        _ => Ground { c: g.c.map(|c| c.mix(BLACK, 0.24)), ..*g },
    }
}

fn back_face(a: &App, cv: &mut Canvas, r: Rect, x: &Tile, id: &str, ink: Color, g: &Ground) {
    let s = a.s;
    let (p, w) = (10.0 * s, r.w - 20.0 * s);
    let k = [1.0, 0.82, 0.68][a.cfg.grid.min(2) as usize];
    match a.back_of(x) {
        Some(Back::Notif) => {
            let Some(n) = a.notif(id) else { return };
            cv.text_fit(&n.title, r.x + p, r.y + 24.0 * s, Bold, 15.0 * s, ink, w - 8.0 * s);
            let lines = ((r.h - 66.0 * s) / (19.2 * s)).max(1.0) as usize;
            cv.paragraph(&n.text, r.x + p, r.y + 45.0 * s, Light, 15.0 * s, ink, w, lines);
            footer(a, cv, r, x, id, n.count, ink);
        }
        Some(Back::Battery) => {
            let b = &a.phone;
            let z = r.h * 0.30;
            let pct = if tr::english() { format!("{}%", b.battery) } else { format!("%{}", b.battery) };
            cv.text(&pct, r.x + p, r.y + z * 0.95 + 6.0 * s, Light, z, ink);
            let bar = Rect::new(r.x + p, r.y + r.h * 0.56, w, 6.0 * s);
            cv.rect(bar, ink.a(0.25));
            cv.rect(Rect::new(bar.x, bar.y, bar.w * b.battery.min(100) as f32 / 100.0, bar.h), ink);
            let txt = if b.charging { l("Şarj oluyor", "Charging") } else { l("Pil", "Battery") };
            cv.text_fit(txt, r.x + p, r.y + r.h - 12.0 * s, Light, 14.0 * s, ink, w);
        }
        Some(Back::Month) => month(a, cv, r, ink),
        Some(Back::Big) => {
            // Ad büyük, simge sağ altta soluk ama tam görünür.
            let z = r.h.min(r.w) * 0.60;
            cv.save();
            cv.clip(r);
            cv.save();
            cv.fade(0.42);
            app_icon(a, cv, id, r.x + r.w - z * 0.60, r.y + r.h - z * 0.60, z, g, ink);
            cv.restore();
            let name = name_of(a, x, id);
            if x.size.1 == 1 {
                cv.text_fit(name, r.x + p, r.cy() + 7.0 * s, Bold, 18.0 * s * k, ink, w);
            } else {
                cv.paragraph(name, r.x + p, r.y + 30.0 * s * k, Light, 23.0 * s * k, ink, w, 2);
                let u = a.usage.get(a.real(id)).filter(|u| u.last > 0);
                if let Some(u) = u {
                    let ago = crate::feed::ago(a.clock.epoch_ms, u.last);
                    cv.text_fit(&format!("{} {ago}", l("son açılış:", "last opened:")), r.x + p, r.y + r.h - 11.0 * s, Light, 12.5 * s * k.max(0.8), ink, w);
                }
            }
            cv.restore();
        }
        Some(Back::Twin) => {}
        Some(Back::Usage) => {
            let u = a.usage.get(a.real(id)).copied().unwrap_or_default();
            let today = u.day == (a.clock.day, a.clock.month);
            let n = if today { u.count } else { 0 };
            let z = r.h * 0.34;
            let nw = cv.text(&n.to_string(), r.x + p, r.y + z * 0.95 + 4.0 * s, Light, z, ink);
            cv.text_fit(
                l("kez bugün", if n == 1 { "open today" } else { "opens today" }),
                r.x + p + nw + 6.0 * s, r.y + z * 0.95 + 4.0 * s, Light, 14.0 * s * k, ink, w - nw - 6.0 * s,
            );
            let min = ((a.clock.epoch_ms - u.last) / 60_000).max(0);
            let en = tr::english();
            let ago = match min {
                0 => l("Az önce açıldı", "Opened just now").to_string(),
                1..=59 if en => format!("Opened {min} min ago"),
                1..=59 => format!("{min} dk önce açıldı"),
                60..=1439 if en => format!("Opened {} h ago", min / 60),
                60..=1439 => format!("{} sa önce açıldı", min / 60),
                _ if en => format!("Opened {} d ago", min / 1440),
                _ => format!("{} gün önce açıldı", min / 1440),
            };
            cv.paragraph(&ago, r.x + p, r.y + r.h * 0.58, Light, 14.0 * s * k, ink, w, 2);
            footer(a, cv, r, x, id, 0, ink);
        }
        None => footer(a, cv, r, x, id, 0, ink),
    }
}

/// Bu ayın takvimi; bugün dolu kutuyla gösterilir.
pub(crate) fn month(a: &App, cv: &mut Canvas, r: Rect, ink: Color) {
    let (s, c) = (a.s, &a.clock);
    let year = 1970 + (c.epoch_ms / 31_556_952_000) as i32;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][c.month as usize % 12];
    // Hafta Türkçede pazartesi, İngilizcede pazar başlar.
    let shift = if tr::english() { 0 } else { 6 };
    let today = (c.wday as i32 + shift) % 7;
    let first = (today - (c.day as i32 - 1)).rem_euclid(7);
    cv.text_fit(tr::month(c.month), r.x + 10.0 * s, r.y + 20.0 * s, Bold, 13.5 * s, ink, r.w - 30.0 * s);
    let (top, z) = (r.y + 27.0 * s, (r.w - 16.0 * s) / 7.0);
    let rows = (first + days + 6) / 7;
    let h = (r.h - 34.0 * s) / rows as f32;
    let size = (h * 0.62).min(12.5 * s);
    for d in 1..=days {
        let k = first + d - 1;
        let (cx, cy) = (r.x + 8.0 * s + (k % 7) as f32 * z + z / 2.0, top + (k / 7) as f32 * h + h / 2.0);
        let txt = d.to_string();
        let now = d == c.day as i32;
        if now {
            let q = h.min(z) * 0.94;
            cv.rect(Rect::new(cx - q / 2.0, cy - q / 2.0, q, q), ink);
        }
        let col = if now { if ink == WHITE { Color::hex(0x202020) } else { WHITE } } else { ink };
        let w = cv.measure(&txt, if now { Bold } else { Light }, size);
        cv.text(&txt, cx - w / 2.0, cy + size * 0.36, if now { Bold } else { Light }, size, col);
    }
}

fn footer(a: &App, cv: &mut Canvas, r: Rect, x: &Tile, id: &str, count: u32, ink: Color) {
    let s = a.s;
    let label = name_of(a, x, id);
    let y = r.y + r.h - 10.0 * s;
    let mut w = r.w - 20.0 * s;
    if count > 0 {
        let n = count_text(count);
        let nw = cv.measure(&n, Bold, 15.0 * s);
        cv.text(&n, r.x + r.w - 10.0 * s - nw, y, Bold, 15.0 * s, ink);
        w -= nw + 8.0 * s;
    }
    cv.text_fit(label, r.x + 10.0 * s, y, Light, 13.5 * s, ink, w);
}

/// Kullanıcının verdiği ad, yoksa uygulamanınki
fn name_of<'a>(a: &'a App, x: &'a Tile, id: &'a str) -> &'a str {
    if x.name.is_empty() { a.label(id) } else { &x.name }
}

fn count_text(n: u32) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// Uygulama simgesi: bilinen türlerde WinKaroid simgesi, diğerlerinde uygulamanınki.
/// `g` altındaki zemindir; simge o zeminde kaybolacaksa kendi zeminiyle çizilir.
#[allow(clippy::too_many_arguments)]
pub(crate) fn app_icon(a: &App, cv: &mut Canvas, id: &str, cx: f32, cy: f32, size: f32, g: &Ground, ink: Color) {
    let id = a.real(id);
    let own = (id == crate::mini::SHOP, a.mini_card(id));
    if own.0 || own.1.is_some() {
        let (c, back) = (g.icon.unwrap_or(ink), g.mean());
        match own.1 {
            Some(x) => crate::mini::shape(cv, &x.icon, cx, cy, size * 1.12, c, back),
            None => {
                // Açık renkli çantada logo kendi renklerindedir.
                let mark = if c.luma() > 0.8 && !a.cfg.mono { crate::mini::BRAND } else { [back; 3] };
                crate::mini::bag(cv, cx, cy, size * 1.22, c, mark)
            }
        }
        return;
    }
    if let Some(x) = a.glyph(id) {
        cv.icon(x, cx, cy, size * 1.12, g.icon.unwrap_or(ink));
        return;
    }
    let Some(i) = a.icons.get(id) else {
        let known = match a.kind(id) {
            Kind::Maps => Some(ic::MAP),
            Kind::Store => Some(ic::SHOPPING_BAG),
            _ => None,
        };
        if let Some(x) = known {
            cv.icon(x, cx, cy, size * 1.12, g.icon.unwrap_or(ink));
            return;
        }
        let l = a.app(id).and_then(|x| x.label.chars().next()).map_or('?', tr::upper).to_string();
        let w = cv.measure(&l, Light, size * 0.8);
        cv.text(&l, cx - w / 2.0, cy + size * 0.28, Light, size * 0.8, g.icon.unwrap_or(ink));
        return;
    };
    let (tex, uv) = i.tex();
    let mut put = |z: f32, c: Color, mono: bool| {
        cv.image(tex, Rect::new((cx - z / 2.0).round(), (cy - z / 2.0).round(), z.round(), z.round()), uv, c, mono);
    };
    let own = i.grad.or(i.color.map(|c| [c; 4]));
    let Some(own) = own.filter(|_| !i.full) else { return put(size * 1.18, WHITE, false) };
    if i.mono && (a.cfg.mono || g.icon.is_some()) {
        return put(size, if a.cfg.mono { ink } else { g.icon.unwrap_or(ink) }, true);
    }
    let (c, under) = (Ground { c: own, icon: None }.mean(), g.mean());
    let far = (c.0 as i32 - under.0 as i32).abs() + (c.1 as i32 - under.1 as i32).abs() + (c.2 as i32 - under.2 as i32).abs();
    if far > 90 {
        // Renkli simge, tasarlandığı zemin rengi olmadan bozuk görünür.
        let z = size * 1.18;
        cv.tile4(Rect::new(cx - z / 2.0, cy - z / 2.0, z, z), z * 0.2, own, None);
        let z = size * 0.74;
        cv.image(tex, Rect::new((cx - z / 2.0).round(), (cy - z / 2.0).round(), z.round(), z.round()), uv, WHITE, false);
    } else {
        put(size, WHITE, false);
    }
}

/// Mağaza uygulamasının canlı karosu: not, çalan radyo, o anki hava. Gösterecek bir şey yoksa `false`
fn mini_face(a: &App, cv: &mut Canvas, r: Rect, x: &Tile, app: &str, key: &str, ink: Color) -> bool {
    let s = a.s;
    let k = (r.h / a.tile_wh(Size::Medium).1).min(1.0) * [1.0, 0.72, 0.6][a.cfg.grid.min(2) as usize];
    let wide = r.w - 20.0 * s;
    if !a.cfg.live && key.is_empty() {
        return false;
    }
    if let Some(b) = a.board(app, key).filter(|_| app != "radyo") {
        if let Some(c) = b.color {
            let cut = 14.0 * s * [0.5, 1.0, 1.7][a.cfg.cut.min(2) as usize];
            cv.tile(r, cut, c, None);
        }
        let ink = if b.color.is_some() { WHITE } else { ink };
        let title = if x.name.is_empty() { &b.title } else { &x.name };
        let z = 17.0 * s * k.max(0.8);
        cv.text_fit(title, r.x + 11.0 * s, r.y + z * 1.45, Bold, z, ink, wide);
        let z2 = 15.0 * s * k.max(0.8);
        let top = r.y + z * 1.45 + z2 * 1.45;
        let n = ((r.y + r.h - 6.0 * s - top) / (z2 * 1.28)).max(0.0) as usize + 1;
        let (mut y, mut left) = (top, n.min(14));
        for line in b.text.lines().filter(|l| !l.trim().is_empty()) {
            if left == 0 {
                break;
            }
            let used = cv.paragraph(line, r.x + 11.0 * s, y, Light, z2, ink.a(0.92), wide, left).max(1);
            left = left.saturating_sub(used);
            y += used as f32 * z2 * 1.28;
        }
        return true;
    }
    if app == "hava" {
        let (Some(w), Some(c)) = (&a.weather, &a.city) else { return false };
        let z = (r.h * 0.34).min(80.0 * s);
        cv.icon(crate::widgets::weather_icon(w.code, w.day), r.x + r.w - z * 0.75, r.y + z * 0.72, z, ink);
        cv.text(&crate::widgets::deg(a, w.temp), r.x + 11.0 * s, r.y + z * 1.05, Light, z * 1.05, ink);
        let z = 15.0 * s * k.max(0.8);
        cv.text_fit(crate::weather::describe(w.code), r.x + 11.0 * s, r.y + r.h - 12.0 * s - z * 1.35, Bold, z, ink, wide);
        cv.text_fit(c.0.split(',').next().unwrap_or(""), r.x + 11.0 * s, r.y + r.h - 12.0 * s, Light, z, ink, wide);
        return true;
    }
    if app == "radyo" && a.radio == 2 {
        let z = 17.0 * s * k.max(0.8);
        cv.icon(ic::RADIO, r.x + 24.0 * s, r.y + 26.0 * s, 26.0 * s, ink);
        cv.text(l("çalıyor", "playing"), r.x + 44.0 * s, r.y + 31.0 * s, Light, z * 0.9, ink);
        cv.paragraph(&a.station.1, r.x + 11.0 * s, r.y + 62.0 * s, Bold, z * 1.15, ink, wide, 3);
        return true;
    }
    false
}

fn app_face(a: &App, cv: &mut Canvas, r: Rect, x: &Tile, id: &str, ink: Color, g: &Ground) {
    let size = x.size.class();
    let s = a.s;
    let c = &a.clock;
    let small = size == Size::Small;
    let k = (r.h / a.tile_wh(Size::Medium).1).min(1.0) * [1.0, 0.72, 0.56][a.cfg.grid.min(2) as usize];
    let label = name_of(a, x, id);
    let count = a.notif(id).filter(|_| a.cfg.badge).map_or(0, |n| n.count);
    let face = if a.cfg.bold { Bold } else { Light };
    let grow = [0.8, 1.0, 1.22][a.cfg.icon.min(2) as usize];
    if size == Size::Bar {
        // Şerit: simge solda, ad ve sayı sağında
        let z = r.h * 0.5 * grow;
        app_icon(a, cv, id, r.x + r.h * 0.5, r.cy(), z, g, ink);
        let n = if count > 0 { count_text(count) } else { String::new() };
        let nw = cv.measure(&n, Light, 26.0 * s);
        cv.text(&n, r.x + r.w - 16.0 * s - nw, r.cy() + 9.0 * s, Light, 26.0 * s, ink);
        let z = if x.size.0 < 4 { 15.0 } else { 21.0 } * s;
        cv.text_fit(label, r.x + r.h * 0.96, r.cy() + z * 0.36, face, z, ink, r.w - r.h - nw - 10.0 * s);
        return;
    }
    let mini = crate::live::mini_id(id).or_else(|| crate::live::mini_id(a.real(id)));
    if let (Some((app, key)), false) = (mini, small) {
        if mini_face(a, cv, r, x, app, key, ink) {
            return;
        }
    }
    match if mini.is_some_and(|m| m.0 == "saat") { Kind::Clock } else { a.kind(id) } {
        Kind::Clock => {
            let time = a.hhmm(c.hour, c.min);
            let z = match size {
                Size::Small => r.w * 0.30,
                Size::Medium => r.w * 0.31,
                Size::Large => r.h * 0.26,
                _ => r.h * 0.46,
            };
            if small {
                let w = cv.measure(&time, Light, z);
                cv.text(&time, r.cx() - w / 2.0, r.cy() + z * 0.36, Light, z, ink);
                return;
            }
            cv.text(&time, r.x + 10.0 * s, r.y + z * 0.92 + 6.0 * s, Light, z, ink);
            let date = format!("{} {}", c.day, tr::month(c.month));
            let y = r.y + r.h - 12.0 * s;
            let line = 21.0 * s * k.max(0.8);
            cv.text(tr::day(c.wday), r.x + 11.0 * s, y - line, Bold, 16.0 * s * k.max(0.8), ink);
            cv.text(&date, r.x + 11.0 * s, y, Light, 16.0 * s * k.max(0.8), ink);
            return;
        }
        Kind::Calendar => {
            let day = c.day.to_string();
            let wd = tr::day(c.wday);
            if small {
                let z = r.w * 0.46;
                let w = cv.measure(&day, Light, z);
                cv.text(&day, r.cx() - w / 2.0, r.cy() + z * 0.36, Light, z, ink);
                return;
            }
            let z = (r.h * 0.38).min(90.0 * s);
            let w = cv.measure(&day, Light, z);
            cv.text(&day, r.x + r.w - 12.0 * s - w, r.y + r.h - 12.0 * s, Light, z, ink);
            match a.event.as_ref().filter(|_| a.cfg.calendar) {
                Some((title, when)) => {
                    let n = cv.paragraph(title, r.x + 10.0 * s, r.y + 25.0 * s, Bold, 15.0 * s, ink, r.w - 26.0 * s, 2);
                    cv.text_fit(when, r.x + 10.0 * s, r.y + (26.0 + n as f32 * 20.0) * s, Light, 14.0 * s, ink, r.w - 20.0 * s);
                }
                None => {
                    cv.text(tr::month(c.month), r.x + 10.0 * s, r.y + 27.0 * s, Light, 17.0 * s * k.max(0.8), ink);
                }
            }
            cv.text_fit(wd, r.x + 10.0 * s, r.y + r.h - 12.0 * s, Light, 14.0 * s, ink, r.w - w - 30.0 * s);
            return;
        }
        Kind::Contacts if !small && a.cfg.mosaic && a.cfg.live => {
            mosaic(a, cv, r, x, g, ink);
            if a.cfg.labels {
                cv.text_fit(label, r.x + 10.0 * s, r.y + r.h - 10.0 * s, face, 13.5 * s, WHITE, r.w - 20.0 * s);
            }
            return;
        }
        Kind::Gallery if !small && a.cfg.photos && !a.photos.is_empty() => {
            let n = a.photos.len();
            let step = (a.now / 7.0).floor() as usize;
            let f = (a.now % 7.0 / 0.8) as f32;
            let mut show = |i: usize, alpha: f32| {
                let (w, h) = a.photos[i % n];
                let zoom = 1.08 + 0.07 * (a.drift * 0.35 + i as f32 * 2.0).sin();
                let k = (r.w / w).max(r.h / h) * zoom;
                let (dx, dy) = ((1.0 - r.w / (w * k)) / 2.0, (1.0 - r.h / (h * k)) / 2.0);
                cv.tile(r, 14.0 * s, WHITE.a(alpha), Some((Tex::Photo((i % n) as u8), [dx, dy, 1.0 - dx, 1.0 - dy])));
            };
            if f < 1.0 && n > 1 {
                show(step + n - 1, 1.0);
                show(step, smooth(f));
            } else {
                show(step, 1.0);
            }
            cv.text_fit(label, r.x + 10.0 * s, r.y + r.h - 10.0 * s, Light, 13.5 * s, WHITE, r.w - 20.0 * s);
            return;
        }
        _ => {}
    }
    crate::fun::app(a, cv, r, x.uid, id, g, ink);
    let z = if small { r.w.min(r.h) * 0.46 } else { (r.h.min(r.w) * 0.38).min(96.0 * s) } * grow;
    let mut cx = r.cx();
    if count > 0 {
        let txt = count_text(count);
        let nz = z * 0.62;
        let w = cv.measure(&txt, Light, nz);
        cx -= (w + 5.0 * s) / 2.0;
        cv.text(&txt, cx + z / 2.0 + 5.0 * s, r.cy() + nz * 0.36, Light, nz, ink);
    }
    app_icon(a, cv, id, cx, r.cy(), z, g, ink);
    if !small && a.cfg.labels {
        let z = [11.5, 13.5, 16.5][a.cfg.name_size.min(2) as usize] * s;
        let w = cv.measure(label, face, z).min(r.w - 20.0 * s);
        let x = if a.cfg.align == 1 { r.cx() - w / 2.0 } else { r.x + 10.0 * s };
        cv.text_fit(label, x, r.y + r.h - 10.0 * s, face, z, ink, r.w - 20.0 * s);
    }
}

/// Kişiler kutucuğu: sırayla dönen küçük kareler; seçili fotoğraflar varsa onlardan parçalar
fn mosaic(a: &App, cv: &mut Canvas, r: Rect, x: &Tile, g: &Ground, ink: Color) {
    let n = 3 * x.size.1.max(1) as usize / 2;
    let n = n.max(2);
    let z = r.h / n as f32;
    let m = (r.w / z).round().max(1.0) as usize;
    let w = r.w / m as f32;
    let base = g.mean();
    let time = a.drift * 0.55;
    cv.save();
    cv.clip(r);
    for j in 0..n {
        for i in 0..m {
            let h = (i * 73 + j * 151 + x.uid as usize * 31) % 97;
            // Her kare kendi zamanında döner.
            let t = time + h as f32 * 0.37;
            let (step, part) = (t.floor(), t.fract());
            let f = smooth(((part - 0.86) / 0.14).max(0.0));
            let (k, ang) = if f < 0.5 { (step, f * std::f32::consts::PI) } else { (step + 1.0, (f - 1.0) * std::f32::consts::PI) };
            let q = Rect::new(r.x + i as f32 * w, r.y + j as f32 * z, w, z);
            let pick = (h + k as usize * 29) % 11;
            cv.save();
            cv.transform(Mat::rotate3d(ang, 0.0, q.cx(), q.cy(), q.cx(), q.cy(), 500.0 * a.s));
            let c = match pick % 5 {
                0 => base.mix(BLACK, 0.28),
                1 => base.mix(WHITE, 0.16),
                2 => base.mix(BLACK, 0.12),
                3 => base.mix(WHITE, 0.30),
                _ => base,
            };
            cv.rect(q.inset(0.8 * a.s), c);
            if !a.photos.is_empty() && pick < 6 {
                let p = (pick + k as usize) % a.photos.len();
                let (pw, ph) = a.photos[p];
                let e = pw.min(ph) * 0.55;
                let (u, v) = ((pw - e) / pw * (h % 10) as f32 / 10.0, (ph - e) / ph * (h % 7) as f32 / 7.0);
                cv.image(Tex::Photo(p as u8), q.inset(0.8 * a.s), [u, v, u + e / pw, v + e / ph], WHITE, false);
            } else if pick % 4 == 1 {
                cv.icon(ic::PERSON, q.cx(), q.cy(), z * 0.62, ink.a(0.85));
            }
            cv.restore();
        }
    }
    cv.mesh(Rect::new(r.x, r.y + r.h - 34.0 * a.s, r.w, 34.0 * a.s), 1, 1, |_, y| Color(0, 0, 0, (120.0 * y) as u8));
    cv.restore();
}

#[allow(clippy::too_many_arguments)]
fn folder_face(a: &App, cv: &mut Canvas, t: &Theme, r: Rect, size: Size, name: &str, kids: &[Tile], ink: Color) {
    let s = a.s;
    let small = size.class() == Size::Small;
    let (w, h) = size.span();
    let (nx, ny) = match size.class() {
        Size::Small => (2, 2),
        Size::Medium => (3, if h > 2 { 5 } else { 2 }),
        Size::Bar => (w as usize * 2, 1),
        _ => (if w > 3 { 6 } else { 4 }, if h > 2 { 4 } else { 2 }),
    };
    let pad = if small { 8.0 * s } else { 12.0 * s };
    let small = small || size.1 == 1;
    let foot = if small { 0.0 } else { 20.0 * s };
    let (cw, ch) = ((r.w - 2.0 * pad) / nx as f32, (r.h - 2.0 * pad - foot) / ny as f32);
    let mut v: Vec<&Tile> = kids.iter().collect();
    v.sort_by_key(|k| (k.row, k.col));
    for (i, k) in v.iter().take(nx * ny).enumerate() {
        let (cx, cy) = (r.x + pad + (i % nx) as f32 * cw + cw / 2.0, r.y + pad + (i / nx) as f32 * ch + ch / 2.0);
        let z = cw.min(ch);
        let b = Rect::new(cx - z * 0.45, cy - z * 0.45, z * 0.9, z * 0.9);
        match k.app() {
            Some(id) if !id.starts_with("karo:w:") && !id.starts_with(HOST) => crate::pages::app_plate(a, cv, t, id, b),
            Some(id) => {
                cv.rect(b, ink.a(0.16));
                cv.icon(crate::widgets::W::parse(id).map_or(ic::WIDGETS, |w| w.icon()), cx, cy, z * 0.6, ink);
            }
            None => {}
        }
    }
    if !small {
        cv.text_fit(name, r.x + 10.0 * s, r.y + r.h - 10.0 * s, Light, 13.5 * s, ink, r.w - 20.0 * s);
    }
}

// ---- uygulama listesi ------------------------------------------------------

fn list(a: &App, cv: &mut Canvas, t: &Theme) {
    let (s, m) = (a.s, 16.0 * a.s);
    cv.save();
    if a.page < 1.0 && a.cfg.drawer == 1 {
        cv.transform(Mat::translate(0.0, ((1.0 - a.page) * a.h * 0.6).round()));
        cv.fade(smooth(a.page * 1.6));
    } else if a.page < 1.0 {
        cv.transform(Mat::translate(((1.0 - a.page) * a.w).round(), 0.0));
        cv.transform(Mat::rotate3d(0.0, -(1.0 - a.page) * 0.55, 0.0, a.h / 2.0, a.w / 2.0, a.h / 2.0, a.w * 2.4));
    }
    cv.rect(Rect::new(0.0, 0.0, a.w, a.h), t.bg.a(if a.cfg.drawer == 1 { 0.80 } else { 0.55 } * a.page));
    let top = a.list_top();
    let sc = a.list.shown();
    let icon = 48.0 * s;
    let day = 86_400_000;
    for &(q, row) in &a.rows {
        let r = Rect::new(q.x, (top + q.y - sc).round(), q.w, q.h);
        if r.y > a.h || r.y + r.h < 0.0 {
            continue;
        }
        match row {
            Row::Head(c) => {
                pose(a, cv, r, Hit::Head(c));
                let b = Rect::new(m, r.y + 6.0 * s, icon, icon);
                cv.frame(b, 1.8 * s, t.acc);
                letter(cv, c, b, t.acc, s);
                cv.hit(Rect::new(0.0, r.y, a.w * 0.5, r.h), Hit::Head(c));
            }
            Row::Group(k) => {
                pose(a, cv, r, Hit::Group(k));
                let (name, n) = &a.group_names[k];
                let shut = a.closed.contains(name);
                let w = cv.text_fit(name, m, r.cy() + 9.0 * s, Bold, 18.0 * s, t.acc, a.w - 130.0 * s);
                cv.text(&n.to_string(), m + w + 8.0 * s, r.cy() + 9.0 * s, Light, 15.0 * s, t.dim);
                cv.icon(if shut { ic::KEYBOARD_ARROW_DOWN } else { ic::EXPAND_LESS }, a.w - m - 12.0 * s, r.cy() + 3.0 * s, 26.0 * s, t.fg);
                cv.hit(r, Hit::Group(k));
            }
            Row::Stack(k) => {
                pose(a, cv, r, Hit::Stack(k));
                let (name, n) = &a.group_names[k];
                let hot = a.lift.as_ref().is_some_and(|l| l.over == Some(Hit::Stack(k)));
                if matches!(a.cfg.menu, 2 | 3) {
                    let z = if a.cfg.menu == 3 { r.w - 34.0 * s } else { [56.0, 50.0, 43.0][a.cfg.columns.min(2) as usize] * s };
                    let b = Rect::new(r.cx() - z / 2.0, r.y + 6.0 * s, z, z);
                    if hot {
                        cv.rect(b.inset(-5.0 * s), t.acc);
                    }
                    crate::drawer::stack_icon(a, cv, t, name, b);
                    let w = cv.measure(name, Light, 12.5 * s).min(r.w - 6.0 * s);
                    cv.text_fit(name, r.cx() - w / 2.0, b.y + b.h + 17.0 * s, Light, 12.5 * s, t.fg, r.w - 4.0 * s);
                } else {
                    let z = if a.cfg.menu == 1 { 34.0 * s } else { icon };
                    let b = Rect::new(m, r.cy() - z / 2.0, z, z);
                    if hot {
                        cv.rect(Rect::new(0.0, r.y, r.w, r.h), t.acc.a(0.45));
                    }
                    crate::drawer::stack_icon(a, cv, t, name, b);
                    let x = m + z + 14.0 * s;
                    let w = cv.text_fit(name, x, r.cy() + 7.0 * s, Light, 20.0 * s, t.fg, r.w - x - 60.0 * s);
                    cv.text(&n.to_string(), x + w + 9.0 * s, r.cy() + 7.0 * s, Light, 14.0 * s, t.dim);
                    cv.icon(ic::CHEVRON_RIGHT, r.x + r.w - m, r.cy(), 22.0 * s, t.dim);
                }
                cv.hit(r, Hit::Stack(k));
            }
            Row::Web => {
                pose(a, cv, r, Hit::Web);
                let b = Rect::new(m, r.y + 6.0 * s, icon, icon);
                cv.tile(b, 8.0 * s, t.acc, None);
                cv.icon(ic::PUBLIC, b.cx(), b.cy(), 27.0 * s, ground::ink(t.acc));
                let e = crate::feed::ENGINES[(a.cfg.engine as usize).min(crate::feed::ENGINES.len() - 1)].0;
                let txt = if tr::english() { format!("Search the web with {e}") } else { format!("İnternette ara: {e}") };
                cv.text_fit(&txt, b.x + b.w + 14.0 * s, b.cy() + 6.5 * s, Light, 18.0 * s, t.fg, a.w - b.w - 60.0 * s);
                cv.hit(r, Hit::Web);
            }
            Row::App(i) => {
                let app = &a.apps[i];
                pose(a, cv, r, Hit::App(i));
                if let Some(k) = &a.lift {
                    if k.id == app.id {
                        cv.fade(0.25);
                    } else if k.over == Some(Hit::App(i)) {
                        cv.rect(r, t.acc.a(0.45));
                    }
                }
                let fresh = app.installed > 0 && a.clock.epoch_ms - app.installed < day;
                let count = a.notif(&app.id).filter(|_| a.cfg.badge).map_or(0, |n| n.count);
                match a.cfg.menu {
                    k @ (2 | 3) if a.rows.len() > 0 => {
                        let name_h = 24.0 * s;
                        let b = if k == 2 {
                            let z = [56.0, 50.0, 43.0][a.cfg.columns.min(2) as usize] * s;
                            Rect::new(r.cx() - z / 2.0, r.y + 6.0 * s, z, z)
                        } else {
                            r.inset(4.0 * s)
                        };
                        if k == 2 {
                            crate::pages::app_plate(a, cv, t, &app.id, b);
                            let w = cv.measure(&app.label, Light, 12.5 * s).min(r.w - 6.0 * s);
                            cv.text_fit(&app.label, r.cx() - w / 2.0, b.y + b.h + 17.0 * s, Light, 12.5 * s, if fresh { t.acc } else { t.fg }, r.w - 4.0 * s);
                        } else {
                            let g = ground::of(a, &app.id, a.cfg.ground as usize, t.acc);
                            let ink = g.ink();
                            cv.tile4(b, 12.0 * s, g.c, None);
                            app_icon(a, cv, &app.id, b.cx(), b.cy() - name_h * 0.3, b.w * 0.42, &g, ink);
                            cv.text_fit(&app.label, b.x + 8.0 * s, b.y + b.h - 9.0 * s, Light, 13.0 * s, ink, b.w - 14.0 * s);
                        }
                        if count > 0 {
                            let (x, y) = (b.x + b.w - 5.0 * s, b.y + 5.0 * s);
                            cv.disc(x, y, 10.0 * s, t.fg);
                            let n = count_text(count);
                            let w = cv.measure(&n, Bold, 11.0 * s);
                            cv.text(&n, x - w / 2.0, y + 4.0 * s, Bold, 11.0 * s, t.bg);
                        }
                    }
                    k => {
                        let z = if k == 1 { 34.0 * s } else { icon };
                        let b = Rect::new(m, r.cy() - z / 2.0, z, z);
                        crate::pages::app_plate(a, cv, t, &app.id, b);
                        let (x, w) = (m + z + 14.0 * s, r.w - m * 2.0 - z - 44.0 * s);
                        let size = if k == 1 { 17.5 } else { 21.0 } * s;
                        let ty = if fresh && k == 0 { b.cy() + 1.0 * s } else { b.cy() + size * 0.36 };
                        cv.text_fit(&app.label, x, ty, Light, size, t.fg, w);
                        if fresh && k == 0 {
                            cv.text(l("yeni", "new"), x, ty + 17.0 * s, Bold, 13.0 * s, t.acc);
                        }
                        if count > 0 {
                            let n = count_text(count);
                            let nw = cv.measure(&n, Light, 18.0 * s);
                            cv.text(&n, r.x + r.w - m - nw, b.cy() + 6.5 * s, Light, 18.0 * s, t.acc);
                        }
                    }
                }
                cv.hit(r, Hit::App(i));
            }
        }
        cv.restore();
    }
    crate::drawer::strip(a, cv, t);
    // Üst çubuk
    cv.mesh(Rect::new(0.0, 0.0, a.w, top + 6.0 * s), 1, 5, |_, y| t.bg.a(1.0 - (y - 0.8).max(0.0) * 5.0));
    cv.hit(Rect::new(0.0, 0.0, a.w, top), Hit::Block);
    let (cy, rad) = (a.top + 34.0 * s, 20.0 * s);
    match &a.search {
        None => {
            let x = m + rad;
            pose(a, cv, Rect::new(x - rad, cy - rad, 2.0 * rad, 2.0 * rad), Hit::Search);
            cv.ring(x, cy, rad, 1.7 * s, t.fg);
            cv.icon(ic::SEARCH, x, cy, 22.0 * s, t.fg);
            cv.restore();
            cv.text(l("uygulamalar", "apps"), x + rad + 18.0 * s, cy + 8.0 * s, Light, 24.0 * s, t.fg);
            cv.hit(Rect::new(0.0, a.top, a.w - 108.0 * s, 66.0 * s), Hit::Search);
            let style = [ic::VIEW_LIST, ic::VIEW_AGENDA, ic::APPS, ic::VIEW_MODULE][a.cfg.menu.min(3) as usize];
            let order = [ic::SORT, ic::GROUP_WORK, ic::TRENDING_UP, ic::AUTO_AWESOME][a.cfg.sort.min(3) as usize];
            for (k, (icon, hit)) in [(order, Hit::MenuSort), (style, Hit::MenuStyle)].into_iter().enumerate() {
                let q = Rect::new(a.w - (104.0 - k as f32 * 50.0) * s, a.top + 9.0 * s, 50.0 * s, 50.0 * s);
                pose(a, cv, q, hit);
                cv.icon(icon, q.cx(), q.cy(), 27.0 * s, t.fg);
                cv.hit(q, hit);
                cv.restore();
            }
        }
        Some(q) => {
            let b = Rect::new(m, a.top + 13.0 * s, a.w - 2.0 * m, 42.0 * s);
            cv.rect(b, if a.cfg.dark { Color::hex(0x1e1e1e) } else { Color::hex(0xececec) });
            cv.frame(b, 1.8 * s, t.acc);
            let (x, y) = (b.x + 12.0 * s, b.cy() + 6.5 * s);
            let w = if q.is_empty() {
                cv.text(l("uygulama ara", "search apps"), x + 5.0 * s, y, Light, 18.0 * s, t.dim);
                0.0
            } else {
                cv.text(q, x, y, Light, 18.0 * s, t.fg)
            };
            cv.rect(Rect::new(x + w + 1.0 * s, b.y + 10.0 * s, 1.6 * s, b.h - 20.0 * s), t.acc);
            let x = b.x + b.w - 22.0 * s;
            cv.icon(ic::CLOSE, x, b.cy(), 22.0 * s, t.fg);
            cv.hit(Rect::new(x - 26.0 * s, b.y - 8.0 * s, 60.0 * s, b.h + 16.0 * s), Hit::Search);

        }
    }
    cv.restore();
}

fn letter(cv: &mut Canvas, c: char, b: Rect, col: Color, s: f32) {
    if c == '*' {
        cv.icon(ic::LANGUAGE, b.cx(), b.cy(), 26.0 * s, col);
        return;
    }
    let l = c.to_string();
    let w = cv.measure(&l, Light, 26.0 * s);
    cv.text(&l, b.cx() - w / 2.0, b.cy() + 9.5 * s, Light, 26.0 * s, col);
}

fn jump(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let f = a.jump_a;
    cv.save();
    cv.fade(f);
    cv.rect(Rect::new(0.0, 0.0, a.w, a.h), t.bg.a(0.93));
    if a.jump {
        cv.hit(Rect::new(0.0, 0.0, a.w, a.h), Hit::Dismiss);
    }
    let have: Vec<char> = a.rows.iter().filter_map(|r| if let Row::Head(c) = r.1 { Some(c) } else { None }).collect();
    let n = 5;
    let g = 8.0 * s;
    let total = tr::letters().chars().count().div_ceil(n) as f32;
    let avail = a.h - a.top - a.bottom - 60.0 * s;
    let z = ((a.w - 40.0 * s - (n as f32 - 1.0) * g) / n as f32).min((avail - (total - 1.0) * g) / total);
    let (x0, y0) = ((a.w - n as f32 * z - (n as f32 - 1.0) * g) / 2.0, a.top + 30.0 * s + (avail - total * (z + g) + g) / 2.0);
    for (i, c) in tr::letters().chars().enumerate() {
        let r = Rect::new((x0 + (i % n) as f32 * (z + g)).round(), (y0 + (i / n) as f32 * (z + g)).round(), z.round(), z.round());
        let on = have.contains(&c);
        cv.save();
        cv.transform(Mat::rotate3d((1.0 - f) * 1.2, 0.0, r.cx(), r.cy(), a.w / 2.0, a.h / 2.0, 900.0 * s));
        cv.tile(r, 9.0 * s, if on { t.acc } else { t.line.a(0.55) }, None);
        letter(cv, c, r, if on { WHITE } else { t.dim.a(0.7) }, s * 1.1);
        cv.restore();
        if on && a.jump {
            cv.hit(r, Hit::Jump(c));
        }
    }
    cv.restore();
}

fn menu(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    cv.save();
    cv.fade(a.menu_a);
    cv.rect(Rect::new(0.0, 0.0, a.w, a.h), t.bg.a(0.55));
    if let Some((id, y)) = &a.menu {
        cv.hit(Rect::new(0.0, 0.0, a.w, a.h), Hit::Dismiss);
        let app = a.app(id);
        let own = a.kind(id) == Kind::Karo;
        let mut items: Vec<(char, &str, MenuAct)> = a.shortcuts.iter().take(4).enumerate().map(|(k, x)| (ic::BOLT, x.label.as_str(), MenuAct::Short(k as u8))).collect();
        let short = items.len();
        items.push(if a.pinned(id) {
            (ic::KEEP_OFF, l("başlangıçtan kaldır", "unpin from start"), MenuAct::Pin)
        } else {
            (ic::KEEP, l("başlangıca sabitle", "pin to start"), MenuAct::Pin)
        });
        if !own {
            items.push((ic::GROUP_WORK, l("gruba taşı", "move to group"), MenuAct::Group));
            if a.groups.contains_key(id) {
                items.push((ic::REMOVE, l("gruptan çıkar", "remove from group"), MenuAct::Ungroup));
            }
            items.push((ic::WIDGETS, l("widget'ları", "its widgets"), MenuAct::Widgets));
            items.push((ic::VISIBILITY_OFF, l("menüden gizle", "hide from menu"), MenuAct::Hide));
            items.push((ic::INFO, l("uygulama bilgisi", "app info"), MenuAct::Info));
        }
        if app.is_some_and(|x| !x.system) {
            items.push((ic::DELETE, l("kaldır", "uninstall"), MenuAct::Uninstall));
        }
        let row = if items.len() > 7 { 46.0 } else { 52.0 } * s;
        let h = 48.0 * s + items.len() as f32 * row + 8.0 * s;
        let y = if y + h + 30.0 * s > a.h - a.bottom { y - h - 30.0 * s } else { y + 30.0 * s }.max(a.top + 8.0 * s);
        let r = Rect::new(16.0 * s, y, a.w - 32.0 * s, h * (0.6 + 0.4 * a.menu_a));
        let (bg, fg) = (t.fg, t.bg);
        cv.tile(r, 14.0 * s, bg, None);
        cv.hit(r, Hit::Block);
        cv.clip(r);
        cv.text_fit(app.map_or("", |x| &x.label), r.x + 18.0 * s, r.y + 32.0 * s, Bold, 15.0 * s, t.acc, r.w - 50.0 * s);
        for (i, (icon, label, act)) in items.into_iter().enumerate() {
            let q = Rect::new(r.x, r.y + 48.0 * s + i as f32 * row, r.w, row);
            pose(a, cv, q, Hit::Menu(act));
            if i < short {
                cv.rect(q, fg.a(0.07));
            }
            cv.icon(icon, q.x + 30.0 * s, q.cy(), 23.0 * s, if i < short { t.acc } else { fg });
            cv.text_fit(label, q.x + 56.0 * s, q.cy() + 7.0 * s, Light, 18.5 * s, fg, q.w - 70.0 * s);
            cv.hit(q, Hit::Menu(act));
            cv.restore();
        }
    }
    cv.restore();
}

// ---- klavye -----------------------------------------------------------------

fn keyboard(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let h = a.kb_height();
    let y0 = a.h - h * a.kb_a;
    let (bg, key) = if a.cfg.dark { (0x141414, 0x343434) } else { (0xd9d9d9, 0xfafafa) };
    let area = Rect::new(0.0, y0, a.w, h);
    cv.rect(area, Color::hex(bg));
    if !a.typing() {
        return;
    }
    cv.hit(area, Hit::Block);
    let (rh, g) = (50.0 * s, 2.5 * s);
    let finding = match a.input.as_ref().map(|i| &i.what) {
        Some(w) => matches!(w, Ask::Web | Ask::Find | Ask::Ai(..)),
        None => a.rename.is_none(),
    };
    let text = a.input.as_ref().map(|i| i.text.as_str()).or(a.rename.as_ref().map(|r| r.1.as_str())).unwrap_or("");
    let upper = a.shift || (a.caps() && (text.is_empty() || text.ends_with(". ")));
    let mut put = |x: f32, y: f32, w: f32, k: Key, col: Color| {
        let r = Rect::new(x + g, y + g, w - 2.0 * g, rh - 2.0 * g);
        let down = a.tilt.as_ref().is_some_and(|z| z.hit == Hit::Key(k) && z.on);
        cv.rect(r, if down { t.acc } else { col });
        let ink = if down || col == t.acc { WHITE } else { t.fg };
        match k {
            Key::Ch(c) => {
                let l = if upper { tr::upper(c) } else { c }.to_string();
                let w = cv.measure(&l, Light, 22.0 * s);
                cv.text(&l, r.cx() - w / 2.0, r.cy() + 7.0 * s, Light, 22.0 * s, ink);
            }
            Key::Erase => cv.icon(ic::BACKSPACE, r.cx(), r.cy(), 22.0 * s, ink),
            Key::Space => cv.icon(ic::SPACE_BAR, r.cx(), r.cy(), 22.0 * s, ink),
            Key::Enter => cv.icon(if finding { ic::ARROW_FORWARD } else { ic::CHECK }, r.cx(), r.cy(), 22.0 * s, ink),
            Key::Shift => cv.icon(ic::SHIFT, r.cx(), r.cy(), 22.0 * s, if a.shift { t.acc } else { ink }),
            Key::Sym => {
                let l = if a.sym { "abc" } else { "&?!" };
                let w = cv.measure(l, Light, 17.0 * s);
                cv.text(l, r.cx() - w / 2.0, r.cy() + 6.0 * s, Light, 17.0 * s, ink);
            }
        }
        cv.hit(Rect::new(x, y, w, rh), Hit::Key(k));
    };
    let key = Color::hex(key);
    let mut y = y0 + 4.0 * s;
    let unit = a.w / 12.0;
    let rows = if a.sym {
        ["1234567890", "@#₺%&-+()/", "*\"':;!?_=", "€$~<>[]"]
    } else if tr::english() {
        ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"]
    } else {
        ["1234567890", "qwertyuıopğü", "asdfghjklşi", "zxcvbnmöç"]
    };
    let unit = if tr::english() || a.sym { a.w / 10.0 } else { unit };
    for (i, row) in rows.iter().enumerate() {
        let n = row.chars().count() as f32;
        let w = if i == 0 { a.w / n } else { unit };
        let mut x = match i {
            3 => {
                let x = if tr::english() || a.sym { unit * 1.4 } else { unit * 1.3 };
                put(0.0, y, x, Key::Shift, Color::hex(bg));
                x
            }
            _ => (a.w - n * w) / 2.0,
        };
        for c in row.chars() {
            put(x, y, w, Key::Ch(c), key);
            x += w;
        }
        if i == 3 {
            put(x, y, a.w - x, Key::Erase, Color::hex(bg));
        }
        y += rh;
    }
    put(0.0, y, a.w * 0.15, Key::Sym, key);
    put(a.w * 0.15, y, a.w * 0.10, Key::Ch(','), key);
    put(a.w * 0.25, y, a.w * 0.44, Key::Space, key);
    put(a.w * 0.69, y, a.w * 0.10, Key::Ch('.'), key);
    put(a.w * 0.79, y, a.w * 0.21, Key::Enter, t.acc);
}
