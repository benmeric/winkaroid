//! Üst ve alt çubuk. Ana ekranda doğrudan çizilir; istenirse aynı çizim başka uygulamaların üstüne de konur
//! ve telefonun kendi çubuklarını örter.
use crate::app::{perm, Action, App, Hit};
use crate::canvas::{Canvas, Color, Mat, Rect, BLACK, WHITE};
use crate::icons as ic;
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::view::{logo, theme_of, Theme};

/// Dokununca inen simgelerin ekranda kaldığı süre
const STAY: f64 = 6.0;

/// Basılı tutunca yapılabilenler
pub fn holds() -> [&'static str; 11] {
    [
        l("Hiçbiri", "Nothing"), l("Son açılanlar", "Recent apps"), l("Bildirimler", "Notifications"), l("Hızlı ayarlar", "Quick settings"), l("Ekranı kilitle", "Lock the screen"),
        l("Ekran resmi", "Screenshot"), l("Google'da ara", "Search Google"), l("Uygulamalar", "Apps"), l("Hızlı düğmeler", "Quick actions"), l("Fener", "Torch"), l("Ayarlar", "Settings"),
    ]
}
/// Sağ tuşun işi -> `gesture` numarası
const RIGHT: [u8; 8] = [1, 6, 7, 0, 3, 4, 8, 9];
/// Google araması için `gesture` numarası
pub const GOOGLE: u8 = 10;

impl App {
    // ---- tuşlar -----------------------------------------------------------------------

    /// Android'in kendi tuşu: 1 geri, 2 ana ekran, 3 son uygulamalar, 4 bildirimler, 5 hızlı ayarlar, 8 kilitle, 9 ekran görüntüsü
    fn global(&mut self, k: u8) {
        if self.can(perm::KEYS) {
            self.actions.push(Action::Global(k));
        } else if k == 4 || k == 5 {
            self.actions.push(Action::ExpandShade);
        } else {
            self.say(l("Önce Ayarlar > üst ve alt çubuk'tan \"bütün uygulamalarda\" iznini ver", "First allow \"in every app\" in Settings > bars").into());
        }
    }
    /// Basılı tutulan tuş. `over`: başka uygulamanın üstündeyiz
    fn hold(&mut self, slot: u8, over: bool) {
        let k = [self.cfg.hold_left, self.cfg.hold_mid, self.cfg.hold_right][slot.min(2) as usize];
        if k == 0 {
            return;
        }
        self.haptic();
        match k {
            1 => self.global(3),
            2 => self.global(4),
            3 => self.global(5),
            4 => self.global(8),
            5 => self.global(9),
            9 => self.gesture(4),
            k => {
                let g = [GOOGLE, 6, 8, 0, 3][(k as usize - 6).min(4)];
                if over { self.actions.push(Action::Bring(g)) } else { self.gesture(g) }
            }
        }
    }
    pub(crate) fn hold_key(&mut self, h: Hit) {
        let slot = match h {
            Hit::NavBack => 0,
            Hit::NavHome => 1,
            _ => 2,
        };
        self.hold(slot, false);
    }
    /// Başka uygulamadayken alt tuş. `slot`: 0 geri, 1 orta, 2 sağ (ekrandaki yerine göre)
    pub(crate) fn over_key(&mut self, at: u8, held: bool) {
        let slot = if self.cfg.nav_swap { 2 - at.min(2) } else { at.min(2) };
        if held {
            return self.hold(slot, true);
        }
        self.haptic();
        match slot {
            0 => self.global(1),
            1 => self.global(2),
            _ => match self.cfg.nav_right {
                3 => self.global(4),
                5 => self.gesture(4),
                7 => self.eco_toggle(),
                k => self.actions.push(Action::Bring(RIGHT[k.min(7) as usize])),
            },
        }
    }
    /// Başka uygulamadayken üst çubuk: `down` aşağı çekildi, yoksa dokunuldu. `right`: sağ yarısından
    pub(crate) fn over_top(&mut self, down: bool, right: bool) {
        match (down, self.cfg.over_pull) {
            (true, 1) => self.actions.push(Action::Bring(8)),
            (true, _) => self.global(if right { 5 } else { 4 }),
            _ => self.show_icons(),
        }
    }
    pub(crate) fn right_key(&mut self) {
        self.gesture(RIGHT[self.cfg.nav_right.min(7) as usize]);
    }
    /// Gizli simgeler bir süre görünsün
    pub(crate) fn show_icons(&mut self) {
        self.bar_at = self.now;
    }
    /// Simgelerin ne kadar indiği
    fn shown(&self) -> f32 {
        if !self.cfg.bar_hide {
            return 1.0;
        }
        let t = self.now - self.bar_at;
        ((t / 0.22).min((STAY - t) / 0.22).clamp(0.0, 1.0)) as f32
    }
    /// Simgeler inip kalkarken kare gerekir; (çiz, kaç sn sonra uyan)
    pub(crate) fn bar_wait(&self) -> (bool, f64) {
        let t = self.now - self.bar_at;
        if !self.cfg.bar_hide || !(0.0..STAY).contains(&t) {
            return (false, 60.0);
        }
        (t < 0.24 || t > STAY - 0.24, (STAY - 0.24 - t).max(0.0))
    }

    /// Başka uygulamadayken bir sonraki çizime kalan süre
    pub fn bar_rest(&self, now: f64) -> f64 {
        let t = now - self.bar_at;
        if !self.cfg.bar_hide || !(0.0..STAY + 0.1).contains(&t) {
            60.0
        } else if t < 0.3 || t > STAY - 0.3 {
            0.03
        } else {
            STAY - 0.28 - t
        }
    }

    // ---- başka uygulamaların üstünde ----------------------------------------------------

    /// Bir şeridi çizer. `nav`: alt çubuk; `w`, `h` şeridin piksel boyu. Dokunma alanı bırakmaz.
    #[allow(clippy::too_many_arguments)]
    pub fn over(&mut self, cv: &mut Canvas, nav: bool, w: f32, h: f32, density: f32, now: f64, clock: crate::app::Clock, pressed: Option<u8>) {
        let was = (self.w, self.h, self.top, self.bottom, self.s, self.now);
        (self.w, self.h, self.top, self.bottom) = (w, h, h, h);
        self.s = density * [0.88, 1.0, 1.12][self.cfg.scale.min(2) as usize];
        // Çubuk telefonunkinin yerine tam oturur; tuşlar sığmazsa küçülür.
        if nav {
            self.s = self.s.min(h / 34.0);
        }
        (self.now, self.clock) = (now, clock);
        let t = theme_of(self);
        for _ in 0..2 {
            cv.begin();
            cv.ops.append(&mut self.ops);
            if nav { keys(self, cv, &t, true, pressed) } else { top(self, cv, &t, true) }
            if !cv.needs_redraw() {
                break;
            }
        }
        (self.w, self.h, self.top, self.bottom, self.s, self.now) = was;
    }
}

/// Zemin ve üstündeki yazının rengi. 0 saydam, 1 sade, 2 tema rengi, 3 siyah
fn plate(a: &App, t: &Theme, style: u8, over: bool) -> (Color, Color) {
    match style {
        // Başka uygulamanın üstünde saydam olamaz: alttan telefonun kendi çubuğu görünürdü.
        0 if !over => (t.bg.a(0.0), t.fg),
        1 => (t.bg, t.fg),
        2 => (a.acc_goal(), crate::ground::ink(a.acc_goal())),
        _ => (BLACK, WHITE),
    }
}

pub(crate) fn top(a: &App, cv: &mut Canvas, t: &Theme, over: bool) {
    let c = &a.cfg;
    let (p, m) = (&a.phone, 16.0 * a.s);
    let s = a.s * [0.88, 1.0, 1.16][c.bar_size.min(2) as usize];
    let y = a.top / 2.0;
    let (back, ink) = plate(a, t, c.bar_back, over);
    let strip = Rect::new(0.0, 0.0, a.w, a.top);
    if back.3 > 0 {
        cv.rect(strip, back);
    }
    if c.bar_line && p.battery > 0 {
        let col = if p.charging { Color::hex(0x49b35b) } else if p.battery <= 15 { Color::hex(0xe5483a) } else if c.bar_back == 2 { ink } else { a.acc_goal() };
        cv.rect(Rect::new(0.0, 0.0, a.w * p.battery.min(100) as f32 / 100.0, 2.2 * a.s), col);
    }
    if c.bar_hide && !over {
        cv.hit(strip, Hit::Status);
    }
    // ---- saat ----
    let face = if c.bar_thin { Light } else { Bold };
    let z = 13.5 * s;
    let mut time = if c.show_clock { a.hhmm(a.clock.hour, a.clock.min) } else { String::new() };
    if c.show_date {
        let k = &a.clock;
        let mon = tr::month(k.month).chars().take(3).collect::<String>();
        let d = if tr::english() { format!("{} {mon} {}", tr::day(k.wday).chars().take(3).collect::<String>(), k.day) } else { format!("{} {mon} {}", k.day, tr::day(k.wday).chars().take(3).collect::<String>()) };
        time = if time.is_empty() { d } else { format!("{d}  {time}") };
    }
    let tw = cv.measure(&time, face, z);
    let (mut left, mut right) = (m, a.w - m);
    let tx = match c.clock_at {
        0 => a.w - m - tw,
        1 => (a.w - tw) / 2.0,
        _ => m,
    };
    cv.text(&time, tx, y + z * 0.355, face, z, ink);
    if !time.is_empty() {
        match c.clock_at {
            0 => right = tx - 12.0 * s,
            2 => left = tx + tw + 12.0 * s,
            _ => {}
        }
    }
    // ---- simgeler: Windows Phone'daki gibi dokununca yukarıdan iner ----
    let e = a.shown();
    if e <= 0.0 {
        return;
    }
    cv.save();
    cv.transform(Mat::translate(0.0, -(1.0 - e) * a.top));
    cv.fade(e);
    if p.battery > 0 && c.show_battery {
        let b = Rect::new(right - 21.8 * s, y - 5.0 * s, 20.0 * s, 10.5 * s);
        cv.frame(b, 1.1 * s, ink);
        cv.rect(Rect::new(b.x + b.w, b.y + 3.0 * s, 1.8 * s, 4.5 * s), ink);
        let full = b.inset(2.3 * s);
        let col = if p.battery <= 15 && !p.charging && c.bar_back != 2 { Color::hex(0xe5483a) } else { ink };
        cv.rect(Rect::new(full.x, full.y, full.w * p.battery.min(100) as f32 / 100.0, full.h), col);
        right = b.x - 5.0 * s;
        if c.percent {
            let pct = if tr::english() { format!("{}%", p.battery) } else { format!("%{}", p.battery) };
            right -= cv.measure(&pct, Light, 12.0 * s);
            cv.text(&pct, right, y + 4.3 * s, Light, 12.0 * s, ink);
            right -= 4.0 * s;
        }
        if p.charging {
            cv.icon(ic::BOLT, right - 6.0 * s, y, 13.0 * s, ink);
            right -= 13.0 * s;
        }
    }
    if a.saving() {
        cv.icon(ic::ENERGY_SAVINGS_LEAF, right - 7.0 * s, y, 14.0 * s, if c.bar_back == 2 { ink } else { Color::hex(0x49b35b) });
        right -= 17.0 * s;
    }
    let soon = a.device.alarm.is_some_and(|x| (0..86_400_000).contains(&(x - a.clock.epoch_ms)));
    if c.bar_alarm && soon {
        cv.icon(ic::ALARM, right - 7.0 * s, y, 14.5 * s, ink);
        right -= 18.0 * s;
    }
    if c.show_signal {
        // Şebeke: yükselen beş çubuk
        for i in 0..5 {
            let h = (4.0 + i as f32 * 2.1) * s;
            cv.rect(Rect::new(left, y + 6.0 * s - h, 2.6 * s, h), if p.cell.is_some_and(|c| i <= c as usize) { ink } else { ink.a(0.3) });
            left += 4.2 * s;
        }
        left += 5.0 * s;
        if let Some(w) = p.wifi {
            cv.icon(ic::WIFI, left + 7.0 * s, y, 15.0 * s, ink.a(0.45 + 0.1375 * w as f32));
            left += 20.0 * s;
        }
    }
    if c.bar_notes {
        let end = if c.clock_at == 1 && !time.is_empty() { tx } else { right } - 10.0 * s;
        let mut v: Vec<_> = a.notifs.iter().filter(|n| !n.1.media && n.1.count > 0).collect();
        v.sort_by_key(|n| (std::cmp::Reverse(n.1.when), n.0.clone()));
        let step = 21.0 * s;
        let room = ((end - left) / step).max(0.0) as usize;
        let show = if v.len() > room.min(6) { room.min(6).saturating_sub(1) } else { v.len() };
        let g = crate::ground::Ground { c: [BLACK; 4], icon: Some(ink) };
        for (p, _) in &v[..show] {
            let id = a.app_of(p).unwrap_or_else(|| p.to_string());
            crate::view::app_icon(a, cv, &id, left + 9.0 * s, y, 15.0 * s, &g, ink);
            left += step;
        }
        if v.len() > show && room > 0 {
            cv.text(&format!("+{}", v.len() - show), left + 2.0 * s, y + 4.3 * s, Light, 12.0 * s, ink);
        }
    }
    cv.restore();
}

pub(crate) fn keys(a: &App, cv: &mut Canvas, t: &Theme, over: bool, pressed: Option<u8>) {
    let (s, c) = (a.s, &a.cfg);
    let r = Rect::new(0.0, a.h - a.bottom, a.w, a.bottom);
    let (mut back, mut ink) = match c.nav_style {
        1 => (a.acc_goal(), crate::ground::ink(a.acc_goal())),
        // Saydam çubuk yalnız ana sayfada; yazıların üstünde okunmaz olurdu.
        2 if !over && a.stack.is_empty() && a.page.abs() < 0.5 => (t.bg.a(0.0), if c.photo_bg() { WHITE } else { t.fg }),
        3 => (BLACK, WHITE),
        _ => (t.bg.a(0.86), t.fg),
    };
    if over && back.3 < 255 {
        (back, ink) = if c.nav_style == 2 { (BLACK, WHITE) } else { (t.bg, t.fg) };
    }
    cv.rect(r, back);
    if back.3 == 0 {
        // Tuşlar kutuların üstünde de seçilsin diye alttan yumuşak bir gölge
        let q = Rect::new(0.0, r.y - 34.0 * s, r.w, r.h + 34.0 * s);
        let shade = if c.photo_bg() { BLACK } else { t.bg };
        cv.mesh(q, 1, 6, |_, y| shade.a((y * 1.5).min(1.0) * 0.86));
    }
    if !over {
        cv.hit(r, Hit::Block);
    }
    let size = [0.84, 1.0, 1.2][c.nav_icon.min(2) as usize];
    let third = a.w / 3.0;
    let mut ids = [Hit::NavBack, Hit::NavHome, Hit::NavSearch];
    if c.nav_swap {
        ids.reverse();
    }
    for (i, id) in ids.into_iter().enumerate() {
        let q = Rect::new(i as f32 * third, r.y, third, r.h);
        let on = match over {
            true => (pressed == Some(i as u8)) as u8 as f32,
            false => a.tilt.as_ref().filter(|z| z.hit == id).map_or(0.0, |z| z.amt),
        };
        let col = if c.nav_style == 1 { ink.a(1.0 - 0.4 * on) } else { ink.mix(a.acc_goal(), on) };
        let (x, y) = (q.cx(), q.cy());
        cv.save();
        cv.transform(Mat::scale((1.0 - 0.16 * on) * size, x, y));
        match id {
            Hit::NavBack => match c.nav_back {
                1 => {
                    for d in [-1.0f32, 1.0] {
                        cv.line((x + 4.5 * s, y + d * 8.5 * s), (x - 4.0 * s, y - d * 0.5 * s), 2.3 * s, col);
                    }
                }
                2 => cv.poly(&[(x + 6.5 * s, y - 8.5 * s), (x + 6.5 * s, y + 8.5 * s), (x - 8.5 * s, y)], col),
                _ => cv.icon(ic::ARROW_BACK, x, y, 25.0 * s, col),
            },
            Hit::NavHome => match c.nav_mark {
                1 => cv.disc(x, y, 8.5 * s, col),
                2 => cv.frame(Rect::new(x - 9.0 * s, y - 9.0 * s, 18.0 * s, 18.0 * s), 2.2 * s, col),
                3 => cv.icon(ic::HOME, x, y, 26.0 * s, col),
                _ => logo(cv, x, y + 1.5 * s, 12.5 * s, [col; 3]),
            },
            _ => {
                let i = [ic::SEARCH, ic::APPS, ic::NEWSPAPER, ic::NOTIFICATIONS, ic::SETTINGS, ic::FLASHLIGHT_ON, ic::GRID_VIEW, ic::ENERGY_SAVINGS_LEAF][c.nav_right.min(7) as usize];
                cv.icon(i, x, y, 25.0 * s, col)
            }
        }
        cv.restore();
        if !over {
            cv.hit(q, id);
        }
    }
}
