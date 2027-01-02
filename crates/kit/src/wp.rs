//! Windows Phone havası: uygulama adı ve büyük başlık, alttaki uygulama çubuğu, kayan listeler.
use crate::{fade, now, rgb, wake, Color, Rect, Touch, Ui};

pub const BAR: f32 = 56.0;
pub fn chrome(ui: &Ui) -> Color {
    if ui.dark { rgb(0x1f1f1f) } else { rgb(0xdedede) }
}

/// Yana kaydırma: sonraki başlık için 1, önceki için -1
#[derive(Default)]
pub struct Swipe(Option<(f32, f32)>);
impl Swipe {
    pub fn touch(&mut self, k: Touch, x: f32, y: f32) -> i32 {
        match k {
            Touch::Down => self.0 = Some((x, y)),
            Touch::Move => {}
            Touch::Up => {
                if let Some((a, _)) = self.0.take().filter(|s| (x - s.0).abs() > 70.0 && (x - s.0).abs() > 2.0 * (y - s.1).abs()) {
                    return if x < a { 1 } else { -1 };
                }
            }
            Touch::Cancel => self.0 = None,
        }
        0
    }
}

/// Parmakla kayan, bırakınca süzülen alan
#[derive(Default)]
pub struct Scroll {
    pub y: f32,
    pub max: f32,
    v: f32,
    t: f64,
    held: bool,
}
impl Scroll {
    pub fn touch(&mut self, k: Touch, dy: f32) {
        let t = now();
        match k {
            Touch::Down => (self.held, self.v, self.t) = (true, 0.0, t),
            Touch::Move => {
                let dt = ((t - self.t) as f32).max(0.004);
                self.v = self.v * 0.6 - dy / dt * 0.4;
                self.y = (self.y - dy).clamp(0.0, self.max);
                self.t = t;
            }
            _ => {
                // Durup bırakan parmak listeyi fırlatmaz.
                if t - self.t > 0.08 {
                    self.v = 0.0;
                }
                (self.held, self.t) = (false, t);
            }
        }
    }
    /// Her karede bir kez; kaydırma konumunu döndürür.
    pub fn step(&mut self) -> f32 {
        let t = now();
        if !self.held && self.v.abs() > 12.0 {
            let dt = ((t - self.t) as f32).clamp(0.0, 0.05);
            self.y += self.v * dt;
            self.v *= (-dt * 2.6).exp();
            self.t = t;
            if self.y <= 0.0 || self.y >= self.max {
                self.v = 0.0;
            }
            wake(0.0);
        }
        self.y = self.y.clamp(0.0, self.max);
        self.y
    }
    pub fn moving(&self) -> bool {
        self.v.abs() > 60.0 && !self.held
    }
    pub fn top(&mut self) {
        (self.y, self.v) = (0.0, 0.0);
    }
}

/// Küçük uygulama adı ve büyük başlık; kapladığı yüksekliği döndürür.
pub fn title(ui: &mut Ui, app: &str, name: &str, y: f32) -> f32 {
    ui.text(app, 19.0, y + 27.0, 14.0, true, ui.fg, ui.w - 40.0);
    let mut z = 52.0;
    while z > 30.0 && ui.measure(name, z, false) > ui.w - 30.0 {
        z -= 2.0;
    }
    ui.text(name, 17.0, y + 78.0, z, false, ui.fg, ui.w - 20.0);
    98.0
}
/// Yan yana büyük başlıklar; seçili olan solda parlak durur. Dokunma kimlikleri `id + sıra`dır.
pub fn pivot(ui: &mut Ui, app: &str, names: &[&str], sel: usize, y: f32, id: u32) -> f32 {
    ui.text(app, 19.0, y + 27.0, 14.0, true, ui.fg, ui.w - 40.0);
    let mut x = 17.0;
    for k in 0..names.len() {
        let i = (sel + k) % names.len();
        let w = ui.measure(names[i], 46.0, false);
        ui.text(names[i], x, y + 74.0, 46.0, false, if k == 0 { ui.fg } else { fade(ui.fg, 0.32) }, w + 4.0);
        ui.hit(Rect::new(x, y + 32.0, w, 54.0), id + i as u32);
        x += w + 20.0;
        if x > ui.w {
            break;
        }
    }
    94.0
}
/// Yuvarlak çerçeveli çubuk düğmesi
pub fn round(ui: &mut Ui, x: f32, y: f32, icon: &str, id: u32, on: bool) {
    let down = on && ui.hit(Rect::new(x - 28.0, y - 28.0, 56.0, 56.0), id);
    let c = if on { ui.fg } else { fade(ui.fg, 0.3) };
    if down {
        ui.disc(x, y, 20.0, c);
    } else {
        ui.ring(x, y, 20.0, 1.9, c);
    }
    ui.icon(icon, x, y, 22.0, if down { ui.bg } else { c });
}

/// Üç noktayla yukarı açılan uygulama çubuğu
#[derive(Default)]
pub struct Bar {
    pub open: bool,
    a: f32,
    t: f64,
    pub scroll: Scroll,
}
impl Bar {
    /// Çubuğu ve açıksa üstündeki listeyi çizer. `dots`: üç nokta düğmesinin kimliği. Çubuğun üst kenarını döndürür.
    pub fn draw(&mut self, ui: &mut Ui, rows: &[(&str, &str, u32)], dots: u32) -> f32 {
        let t = now();
        let dt = ((t - self.t) as f32).clamp(0.0, 0.04);
        self.t = t;
        let to = self.open as u32 as f32;
        if (self.a - to).abs() > 0.004 {
            self.a += (to - self.a) * (1.0 - (-dt * 20.0).exp());
            wake(0.0);
        } else {
            self.a = to;
        }
        let low = ui.h - ui.bottom - BAR;
        let c = chrome(ui);
        if self.a > 0.0 {
            let all = rows.len() as f32 * 50.0 + 16.0;
            let h = all.min((low - ui.top) * 0.66);
            self.scroll.max = all - h;
            let r = Rect::new(0.0, low - h * self.a, ui.w, h * self.a);
            // Dışına dokununca kapanır.
            ui.hit(Rect::new(0.0, 0.0, ui.w, r.y), dots);
            ui.fill(r, c);
            ui.hit(r, 0);
            ui.clip(r);
            let y0 = r.y + 8.0 - self.scroll.step();
            for (i, (s, note, id)) in rows.iter().enumerate() {
                let q = Rect::new(0.0, y0 + i as f32 * 50.0, ui.w, 50.0);
                if q.y + q.h < r.y || q.y > low {
                    continue;
                }
                // Çubuğun altına taşan kısım dokunulmaz.
                let b = (q.y + q.h).min(low);
                if ui.hit(Rect::new(0.0, q.y.max(r.y), ui.w, b - q.y.max(r.y)), *id) {
                    ui.fill(q, fade(ui.fg, 0.14));
                }
                ui.text(s, 19.0, q.y + 33.0, 23.0, false, ui.fg, ui.w - 110.0);
                let w = ui.measure(note, 15.0, false);
                ui.text(note, ui.w - 20.0 - w, q.y + 32.0, 15.0, false, ui.dim, 130.0);
            }
            ui.unclip();
        } else {
            self.scroll.top();
        }
        ui.fill(Rect::new(0.0, low, ui.w, BAR + ui.bottom), c);
        let q = Rect::new(ui.w - 52.0, low, 52.0, BAR);
        let down = ui.hit(q, dots);
        for i in 0..3 {
            ui.disc(ui.w - 34.0 + i as f32 * 8.0, low + 27.0, 2.3, if down { ui.accent } else { ui.fg });
        }
        low
    }
    /// Açıkken menü listesini kaydırır; dokunuşu aldıysa `true`.
    pub fn touch(&mut self, k: Touch, dy: f32) -> bool {
        if self.open {
            self.scroll.touch(k, dy);
        }
        self.open
    }
    pub fn close(&mut self) -> bool {
        std::mem::take(&mut self.open)
    }
}

/// Windows Phone anahtarı ve açıklaması; yüksekliğini döndürür.
pub fn toggle(ui: &mut Ui, y: f32, icon: &str, s: &str, note: &str, on: bool, id: u32) -> f32 {
    let x = if icon.is_empty() { 19.0 } else { 58.0 };
    let n = ui.para(note, x, y + 47.0, 14.0, ui.dim, ui.w - x - 92.0, 3) as f32;
    let h = 50.0 + n * 18.0;
    ui.hit(Rect::new(0.0, y, ui.w, h), id);
    if !icon.is_empty() {
        ui.icon(icon, 34.0, y + 26.0, 26.0, if on { ui.accent } else { ui.dim });
    }
    ui.text(s, x, y + 27.0, 20.0, false, ui.fg, ui.w - x - 90.0);
    let b = Rect::new(ui.w - 74.0, y + 12.0, 54.0, 24.0);
    ui.frame(b, 1.9, if on { ui.accent } else { ui.dim });
    if on {
        ui.fill(Rect::new(b.x + 4.0, b.y + 4.0, b.w - 8.0, b.h - 8.0), ui.accent);
    }
    ui.fill(Rect::new(if on { b.x + b.w - 11.0 } else { b.x - 1.0 }, b.y - 3.0, 12.0, b.h + 6.0), ui.fg);
    h
}
/// Yan yana seçenekler; yüksekliğini döndürür.
pub fn chips(ui: &mut Ui, y: f32, head: &str, v: &[&str], sel: usize, id: u32) -> f32 {
    let m = 19.0;
    let w = (ui.w - 2.0 * m - 12.0) / 3.0;
    ui.text(head, m, y + 26.0, 16.0, true, ui.accent, ui.w - 2.0 * m);
    for (i, s) in v.iter().enumerate() {
        let r = Rect::new(m + (i % 3) as f32 * (w + 6.0), y + 40.0 + (i / 3) as f32 * 46.0, w, 40.0);
        ui.hit(r, id + i as u32);
        if i == sel {
            ui.fill(r, ui.accent);
        } else {
            ui.frame(r, 1.4, fade(ui.fg, 0.35));
        }
        ui.center(s, r.cx(), r.cy() + 5.5, 15.0, false, if i == sel { crate::WHITE } else { ui.fg }, w - 6.0);
    }
    52.0 + v.len().div_ceil(3) as f32 * 46.0
}
