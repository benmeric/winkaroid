//! Katla: aynı sayılı karoları kaydırıp birleştirme oyunu.
use karo_kit::*;

const N: usize = 4;
const INKS: [u32; 11] = [0x5f6b76, 0x2a6fbf, 0x127c9e, 0x1c8573, 0x2d7d46, 0xad6f0c, 0xc0621f, 0xb83a2c, 0xc83f74, 0x7d55c7, 0x4a3aa0];
const NEW: u32 = 1;
const UNDO: u32 = 2;

#[derive(Clone, Copy, PartialEq, Default)]
struct Cell {
    /// 2'nin üssü; 0 boş
    v: u8,
    /// Kayarak geldiği yer ve doğduğu/birleştiği an
    from: (f32, f32),
    pop: bool,
}
type Board = [[Cell; N]; N];

struct Katla {
    b: Board,
    score: u32,
    best: u32,
    old: Option<(Board, u32)>,
    start: (f32, f32),
    moved: f64,
    over: bool,
}

/// Bir satırı sola iter: (yeni değerler, her hedefin kaynağı, birleşti mi, puan)
fn squeeze(r: [u8; N]) -> ([u8; N], [Option<usize>; N], [bool; N], u32) {
    let (mut out, mut src, mut pop, mut pts, mut k) = ([0; N], [None; N], [false; N], 0, 0);
    for (i, v) in r.into_iter().enumerate().filter(|x| x.1 > 0) {
        if k > 0 && out[k - 1] == v && !pop[k - 1] {
            out[k - 1] += 1;
            pop[k - 1] = true;
            src[k - 1] = Some(i);
            pts += 1 << out[k - 1];
        } else {
            (out[k], src[k]) = (v, Some(i));
            k += 1;
        }
    }
    (out, src, pop, pts)
}

impl Katla {
    fn spawn(&mut self) {
        let free: Vec<(usize, usize)> = (0..N * N).map(|i| (i / N, i % N)).filter(|&(y, x)| self.b[y][x].v == 0).collect();
        if free.is_empty() {
            return;
        }
        let (y, x) = free[random() as usize % free.len()];
        self.b[y][x] = Cell { v: 1 + (random() % 10 == 0) as u8, from: (x as f32, y as f32), pop: true };
    }
    fn reset(&mut self) {
        (self.b, self.score, self.old, self.over) = (Board::default(), 0, None, false);
        self.spawn();
        self.spawn();
        self.moved = now();
        self.save();
    }
    /// 0 sol, 1 sağ, 2 yukarı, 3 aşağı
    fn slide(&mut self, d: usize) {
        let at = |i: usize, k: usize| match d {
            0 => (i, k),
            1 => (i, N - 1 - k),
            2 => (k, i),
            _ => (N - 1 - k, i),
        };
        let (was, pts0) = (self.b, self.score);
        let mut new = Board::default();
        for i in 0..N {
            let row = std::array::from_fn(|k| was[at(i, k).0][at(i, k).1].v);
            let (out, src, pop, pts) = squeeze(row);
            self.score += pts;
            for k in 0..N {
                if let Some(f) = src[k] {
                    let (fy, fx) = at(i, f);
                    let (y, x) = at(i, k);
                    new[y][x] = Cell { v: out[k], from: (fx as f32, fy as f32), pop: pop[k] };
                }
            }
        }
        let same = (0..N).all(|y| (0..N).all(|x| new[y][x].v == was[y][x].v));
        if same {
            return;
        }
        haptic();
        self.old = Some((was, pts0));
        self.b = new;
        self.spawn();
        self.best = self.best.max(self.score);
        self.moved = now();
        self.over = self.stuck();
        self.save();
    }
    fn stuck(&self) -> bool {
        (0..N).all(|y| {
            (0..N).all(|x| {
                let v = self.b[y][x].v;
                v > 0 && (x + 1 == N || self.b[y][x + 1].v != v) && (y + 1 == N || self.b[y + 1][x].v != v)
            })
        })
    }
    fn save(&self) {
        let b: Vec<String> = self.b.iter().flatten().map(|c| c.v.to_string()).collect();
        store("oyun", &format!("{} {} {}", self.score, self.best, b.join(" ")));
    }
}

impl App for Katla {
    fn new() -> Katla {
        let mut k = Katla { b: Board::default(), score: 0, best: 0, old: None, start: (0.0, 0.0), moved: 0.0, over: false };
        let v: Vec<u32> = load("oyun").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 2 + N * N && v[2..].iter().all(|x| *x < 18) {
            (k.score, k.best) = (v[0], v[1]);
            for (i, x) in v[2..].iter().enumerate() {
                k.b[i / N][i % N] = Cell { v: *x as u8, from: ((i % N) as f32, (i / N) as f32), pop: false };
            }
            k.over = k.stuck();
        } else {
            k.reset();
        }
        k
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        let m = 20.0;
        ui.text("KATLA", m, ui.top + 28.0, 14.0, true, ui.accent, 200.0);
        ui.text(&self.score.to_string(), m - 2.0, ui.top + 80.0, 56.0, false, ui.fg, ui.w * 0.55);
        let best = format!("{} {}", lang("en iyi", "best"), self.best);
        ui.text(&best, m, ui.top + 106.0, 16.0, false, ui.dim, 220.0);
        let side = (ui.w - 2.0 * m).min(ui.h - ui.top - ui.bottom - 240.0);
        let (g, x0, y0) = (7.0, (ui.w - side) / 2.0, ui.top + 130.0);
        let z = (side - 3.0 * g) / N as f32;
        let at = |x: f32, y: f32| (x0 + x * (z + g), y0 + y * (z + g));
        for i in 0..N * N {
            let (x, y) = at((i % N) as f32, (i / N) as f32);
            ui.tile(Rect::new(x, y, z, z), 10.0, fade(ui.fg, 0.09));
        }
        let t = ((now() - self.moved) / 0.14).min(1.0) as f32;
        let e = 1.0 - (1.0 - t).powi(3);
        let p = ((now() - self.moved - 0.09) / 0.16).clamp(0.0, 1.0) as f32;
        if p < 1.0 {
            wake(0.0);
        }
        for y in 0..N {
            for x in 0..N {
                let c = self.b[y][x];
                let born = c.pop && c.from == (x as f32, y as f32);
                if c.v == 0 || (born && p <= 0.0) {
                    continue;
                }
                let (px, py) = at(c.from.0 + (x as f32 - c.from.0) * e, c.from.1 + (y as f32 - c.from.1) * e);
                let k = if born { 0.5 + 0.5 * p } else if c.pop { 1.0 + 0.12 * (p * std::f32::consts::PI).sin() } else { 1.0 };
                let d = z * (1.0 - k) / 2.0;
                ui.tile(Rect::new(px + d, py + d, z * k, z * k), 10.0 * k, rgb(INKS[(c.v as usize - 1) % INKS.len()]));
                let s = (1u32 << c.v).to_string();
                let size = [0.46, 0.46, 0.42, 0.34, 0.27, 0.23][s.len().min(5)] * z * k;
                ui.center(&s, px + z / 2.0, py + z / 2.0 + size * 0.36, size, false, WHITE, z);
            }
        }
        let y = y0 + side + 22.0;
        let w = (side - 10.0) / 2.0;
        ui.button(Rect::new(x0, y, w, 44.0), lang("yeni oyun", "new game"), NEW);
        ui.button(Rect::new(x0 + w + 10.0, y, w, 44.0), lang("geri al", "undo"), UNDO);
        if self.over {
            ui.fill(Rect::new(0.0, y0, ui.w, side), fade(ui.bg, 0.8));
            ui.center(lang("oyun bitti", "game over"), ui.w / 2.0, y0 + side / 2.0, 42.0, false, ui.fg, ui.w);
            ui.center(&format!("{} {}", self.score, lang("puan", "points")), ui.w / 2.0, y0 + side / 2.0 + 34.0, 19.0, false, ui.dim, ui.w);
        }
    }
    fn tap(&mut self, id: u32) {
        haptic();
        match id {
            NEW => self.reset(),
            _ => {
                if let Some((b, s)) = self.old.take() {
                    (self.b, self.score, self.over) = (b, s, false);
                    self.moved = 0.0;
                    self.save();
                }
            }
        }
    }
    fn touch(&mut self, k: Touch, x: f32, y: f32, _: f32, _: f32) {
        match k {
            Touch::Down => self.start = (x, y),
            Touch::Up if !self.over => {
                let (dx, dy) = (x - self.start.0, y - self.start.1);
                if dx.abs().max(dy.abs()) > 28.0 {
                    self.slide(if dx.abs() > dy.abs() { (dx > 0.0) as usize } else { 2 + (dy > 0.0) as usize });
                }
            }
            _ => {}
        }
    }
}

karo_kit::app!(Katla);
