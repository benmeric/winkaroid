//! Çizim listesi. Her köşe perspektif `w` değeriyle üretilir; böylece eğilme, dönme ve
//! sayfa geçişleri tek bir basit gölgelendiriciyle çizilir.
use crate::text::{Face, Fonts, Glyph};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tex {
    Atlas,
    Icons(u8),
    Wall,
    /// Kilit ekranının fotoğrafı
    Lock,
    Photo(u8),
    /// Haber resimleri
    News(u8),
    /// Başka uygulamaların widget'ları
    Host(u8),
    /// Mağaza uygulamasının resimleri
    Mini(u8),
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub u: f32,
    pub v: f32,
    pub c: [u8; 4],
    /// 1.0 ise dokunun yalnız alfa kanalı kullanılır (tek renk simge).
    pub mono: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Batch {
    pub tex: Tex,
    pub start: u32,
    pub count: u32,
    pub clip: Option<[i32; 4]>,
}

pub enum TexOp {
    Create { tex: Tex, w: u32, h: u32, alpha: bool, mips: bool },
    Upload { tex: Tex, x: u32, y: u32, w: u32, h: u32, data: Vec<u8> },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);
pub const WHITE: Color = Color(255, 255, 255, 255);
pub const BLACK: Color = Color(0, 0, 0, 255);
impl Color {
    pub const fn hex(h: u32) -> Color {
        Color((h >> 16) as u8, (h >> 8) as u8, h as u8, 255)
    }
    pub fn hsl(h: f32, s: f32, l: f32) -> Color {
        let f = |n: f32| {
            let k = (n + h * 12.0).rem_euclid(12.0);
            let a = s * l.min(1.0 - l);
            ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0 + 0.5) as u8
        };
        Color(f(0.0), f(8.0), f(4.0), 255)
    }
    pub fn a(self, a: f32) -> Color {
        Color(self.0, self.1, self.2, (self.3 as f32 * a.clamp(0.0, 1.0)) as u8)
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0) + 0.5) as u8;
        Color(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2), f(self.3, o.3))
    }
    pub fn luma(self) -> f32 {
        (self.0 as f32 * 0.299 + self.1 as f32 * 0.587 + self.2 as f32 * 0.114) / 255.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
}

/// 3x3 dönüşüm: (x, y, 1) -> (X, Y, W)
#[derive(Clone, Copy, Debug)]
pub struct Mat(pub [[f32; 3]; 3]);
impl Mat {
    pub const ID: Mat = Mat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    pub fn mul(&self, o: &Mat) -> Mat {
        let mut r = [[0.0; 3]; 3];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| self.0[i][k] * o.0[k][j]).sum();
            }
        }
        Mat(r)
    }
    #[inline]
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let m = &self.0;
        (
            m[0][0] * x + m[0][1] * y + m[0][2],
            m[1][0] * x + m[1][1] * y + m[1][2],
            m[2][0] * x + m[2][1] * y + m[2][2],
        )
    }
    pub fn translate(x: f32, y: f32) -> Mat {
        Mat([[1.0, 0.0, x], [0.0, 1.0, y], [0.0, 0.0, 1.0]])
    }
    pub fn scale(s: f32, px: f32, py: f32) -> Mat {
        Mat([[s, 0.0, px - s * px], [0.0, s, py - s * py], [0.0, 0.0, 1.0]])
    }
    /// Eksenlerde ayrı ölçek; (px,py) sabit kalır.
    pub fn stretch(sx: f32, sy: f32, px: f32, py: f32) -> Mat {
        Mat([[sx, 0.0, px - sx * px], [0.0, sy, py - sy * py], [0.0, 0.0, 1.0]])
    }
    /// (px,py) etrafında X ve Y eksenlerinde dönme; (cx,cy) bakış merkezi, d kamera uzaklığı.
    pub fn rotate3d(ax: f32, ay: f32, px: f32, py: f32, cx: f32, cy: f32, d: f32) -> Mat {
        let (sa, ca) = ax.sin_cos();
        let (sb, cb) = ay.sin_cos();
        // x' = px + rx*cb ; y' = py + ry*ca ; z = rx*sb + ry*sa ; w = 1 + z/d
        let (zx, zy) = (sb / d, sa / d);
        let zc = -(px * zx + py * zy);
        Mat([
            [cb + cx * zx, cx * zy, px - px * cb + cx * zc],
            [cy * zx, ca + cy * zy, py - py * ca + cy * zc],
            [zx, zy, 1.0 + zc],
        ])
    }
}

/// Dokunulabilir alanlar da çizim sırasında kaydedilir: ekranda ne varsa dokunulan odur.
pub type HitId = crate::app::Hit;

pub struct Canvas {
    pub verts: Vec<Vertex>,
    pub batches: Vec<Batch>,
    pub ops: Vec<TexOp>,
    pub hits: Vec<(Rect, HitId)>,
    pub fonts: Fonts,
    mat: Mat,
    alpha: f32,
    clip: Option<[i32; 4]>,
    stack: Vec<(Mat, f32, Option<[i32; 4]>)>,
    glyphs: HashMap<(Face, u16, u16), Option<Glyph>>,
    shelf: (u32, u32, u32),
    overflow: bool,
    ready: bool,
    pub shape: u8,
    /// İnce yazılar da kalın çizilsin (kutuya özel ayar)
    pub heavy: bool,
    pub shine: bool,
    /// Ayarlar sayfasının çizilen yüksekliği (kaydırma sınırı için)
    pub extent: f32,
    /// Akış sayfasının yüksekliği
    pub extent2: f32,
}

pub const ATLAS: u32 = 2048;

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas {
            verts: Vec::with_capacity(16384),
            batches: Vec::with_capacity(256),
            ops: vec![],
            hits: vec![],
            fonts: Fonts::new(),
            mat: Mat::ID,
            alpha: 1.0,
            clip: None,
            stack: vec![],
            glyphs: HashMap::new(),
            shelf: (4, 0, 4),
            overflow: false,
            ready: false,
            shape: 0,
            heavy: false,
            shine: false,
            extent: 0.0,
            extent2: 0.0,
        }
    }

    pub fn begin(&mut self) {
        self.verts.clear();
        self.batches.clear();
        self.hits.clear();
        self.stack.clear();
        self.mat = Mat::ID;
        self.alpha = 1.0;
        self.clip = None;
        if !self.ready || self.overflow {
            self.ready = true;
            self.overflow = false;
            self.glyphs.clear();
            self.shelf = (4, 0, 4);
            self.ops.push(TexOp::Create { tex: Tex::Atlas, w: ATLAS, h: ATLAS, alpha: true, mips: false });
            // (0,0) köşesindeki beyaz pikseller düz renkli dörtgenler için kullanılır.
            self.ops.push(TexOp::Upload { tex: Tex::Atlas, x: 0, y: 0, w: 4, h: 4, data: vec![255; 16] });
        }
    }

    /// Yazı dokusu dolduysa kare bir kez daha çizilmelidir.
    pub fn needs_redraw(&self) -> bool {
        self.overflow
    }

    pub fn save(&mut self) {
        self.stack.push((self.mat, self.alpha, self.clip));
    }
    pub fn restore(&mut self) {
        if let Some((m, a, c)) = self.stack.pop() {
            self.mat = m;
            self.alpha = a;
            self.clip = c;
        }
    }
    pub fn transform(&mut self, m: Mat) {
        self.mat = self.mat.mul(&m);
    }
    pub fn fade(&mut self, a: f32) {
        self.alpha *= a.clamp(0.0, 1.0);
    }
    /// Kırpma alanı; geçerli dönüşüm uygulanır (dönmüş alanda çevreleyen dikdörtgen).
    pub fn clip(&mut self, r: Rect) {
        let mut n = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
            let (x, y, w) = self.mat.apply(x, y);
            let (x, y) = (x / w.max(0.05), y / w.max(0.05));
            n = [n[0].min(x.round() as i32), n[1].min(y.round() as i32), n[2].max(x.round() as i32), n[3].max(y.round() as i32)];
        }
        if let Some(c) = self.clip {
            n = [n[0].max(c[0]), n[1].max(c[1]), n[2].min(c[2]), n[3].min(c[3])];
        }
        self.clip = Some(n);
    }
    pub fn hit(&mut self, r: Rect, id: HitId) {
        let (x, y, w) = self.mat.apply(r.x, r.y);
        let (x2, y2, w2) = self.mat.apply(r.x + r.w, r.y + r.h);
        let mut r = Rect::new(x / w, y / w, x2 / w2 - x / w, y2 / w2 - y / w);
        if let Some(c) = self.clip {
            let (nx, ny) = (r.x.max(c[0] as f32), r.y.max(c[1] as f32));
            r = Rect::new(nx, ny, (r.x + r.w).min(c[2] as f32) - nx, (r.y + r.h).min(c[3] as f32) - ny);
        }
        if r.w > 0.0 && r.h > 0.0 {
            self.hits.push((r, id));
        }
    }

    fn push(&mut self, tex: Tex, p: &[(f32, f32, f32, f32)], c: Color, mono: f32) {
        let a = c.3 as f32 / 255.0 * self.alpha;
        if a <= 0.002 {
            return;
        }
        let pm = |v: u8| (v as f32 * a + 0.5) as u8;
        let col = [pm(c.0), pm(c.1), pm(c.2), (a * 255.0 + 0.5) as u8];
        let start = self.verts.len() as u32;
        for &(x, y, u, v) in p {
            let (x, y, w) = self.mat.apply(x, y);
            self.verts.push(Vertex { x, y, w, u, v, c: col, mono });
        }
        let count = p.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.tex == tex && b.clip == self.clip => b.count += count,
            _ => self.batches.push(Batch { tex, start, count, clip: self.clip }),
        }
    }

    fn quad(&mut self, tex: Tex, r: Rect, uv: [f32; 4], c: Color, mono: f32) {
        let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
        let [u0, v0, u1, v1] = uv;
        self.push(
            tex,
            &[(x0, y0, u0, v0), (x1, y0, u1, v0), (x1, y1, u1, v1), (x0, y0, u0, v0), (x1, y1, u1, v1), (x0, y1, u0, v1)],
            c,
            mono,
        );
    }

    const W: f32 = 2.0 / ATLAS as f32;

    pub fn rect(&mut self, r: Rect, c: Color) {
        self.quad(Tex::Atlas, r, [Self::W; 4], c, 0.0);
    }

    fn push_shaded(&mut self, tex: Tex, p: &[(f32, f32, f32, f32, Color)]) {
        let start = self.verts.len() as u32;
        for &(x, y, u, v, c) in p {
            let a = c.3 as f32 / 255.0 * self.alpha;
            let pm = |v: u8| (v as f32 * a + 0.5) as u8;
            let (x, y, w) = self.mat.apply(x, y);
            self.verts.push(Vertex { x, y, w, u, v, c: [pm(c.0), pm(c.1), pm(c.2), (a * 255.0 + 0.5) as u8], mono: 0.0 });
        }
        let count = p.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.tex == tex && b.clip == self.clip => b.count += count,
            _ => self.batches.push(Batch { tex, start, count, clip: self.clip }),
        }
    }

    /// Kutucuk biçimi: pahlı (WinKaroid'in kendi biçimi), köşeli ya da yuvarlak.
    /// `uv` verilirse dokuyla doldurur; verilmezse "parlak" ayarında hafif ışık geçişi alır.
    pub fn tile(&mut self, r: Rect, cut: f32, c: Color, img: Option<(Tex, [f32; 4])>) {
        self.tile4(r, cut, [c; 4], img);
    }

    /// Dört köşesi ayrı renkte kutucuk (sol üst, sağ üst, sol alt, sağ alt)
    pub fn tile4(&mut self, r: Rect, cut: f32, c4: [Color; 4], img: Option<(Tex, [f32; 4])>) {
        let (tex, uv) = img.unwrap_or((Tex::Atlas, [Self::W; 4]));
        let glow = self.shine && img.is_none();
        let even = c4[0] == c4[1] && c4[1] == c4[2] && c4[2] == c4[3];
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(28);
        match self.shape {
            1 => pts.extend([(0.0, 0.0), (r.w, 0.0), (r.w, r.h), (0.0, r.h)]),
            2 => {
                let q = (cut * 0.9).min(r.h / 2.0);
                for (cx, cy, a0) in [(r.w - q, q, -0.25f32), (r.w - q, r.h - q, 0.0), (q, r.h - q, 0.25), (q, q, 0.5)] {
                    for i in 0..=6 {
                        let a = (a0 + i as f32 / 24.0) * std::f32::consts::TAU;
                        pts.push((cx + a.cos() * q, cy + a.sin() * q));
                    }
                }
            }
            _ => pts.extend([(0.0, 0.0), (r.w - cut, 0.0), (r.w, cut), (r.w, r.h), (0.0, r.h)]),
        }
        let at = |(x, y): (f32, f32)| {
            let (fx, fy) = (x / r.w, y / r.h);
            let c = if even { c4[0] } else { c4[0].mix(c4[1], fx).mix(c4[2].mix(c4[3], fx), fy) };
            let k = if glow { 0.17 - (fx * 0.35 + fy * 0.65) * 0.36 } else { 0.0 };
            // Açık zeminde güçlü gölge kirli görünür.
            let k = if c.luma() > 0.66 { k * 0.3 } else { k };
            let col = if k > 0.0 { c.mix(Color(255, 255, 255, c.3), k) } else { c.mix(Color(0, 0, 0, c.3), -k) };
            (r.x + x, r.y + y, uv[0] + (uv[2] - uv[0]) * fx, uv[1] + (uv[3] - uv[1]) * fy, col)
        };
        let mid = at((r.w / 2.0, r.h / 2.0));
        let mut v = Vec::with_capacity(pts.len() * 3);
        for i in 0..pts.len() {
            v.extend([mid, at(pts[i]), at(pts[(i + 1) % pts.len()])]);
        }
        self.push_shaded(tex, &v);
    }

    /// Köşe renkleri hesaplanan ızgara; yumuşak geçişli arka planlar için.
    pub fn mesh(&mut self, r: Rect, nx: usize, ny: usize, f: impl Fn(f32, f32) -> Color) {
        let at = |i: usize, j: usize| {
            let (x, y) = (i as f32 / nx as f32, j as f32 / ny as f32);
            (r.x + x * r.w, r.y + y * r.h, Self::W, Self::W, f(x, y))
        };
        let grid: Vec<_> = (0..=ny).flat_map(|j| (0..=nx).map(move |i| (i, j))).map(|(i, j)| at(i, j)).collect();
        let g = |i: usize, j: usize| grid[j * (nx + 1) + i];
        let mut v = Vec::with_capacity(nx * ny * 6);
        for j in 0..ny {
            for i in 0..nx {
                v.extend([g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j), g(i + 1, j + 1), g(i, j + 1)]);
            }
        }
        self.push_shaded(Tex::Atlas, &v);
    }

    pub fn poly(&mut self, p: &[(f32, f32)], c: Color) {
        let v: Vec<_> = (1..p.len().max(2) - 1)
            .flat_map(|i| [p[0], p[i], p[i + 1]])
            .map(|(x, y)| (x, y, Self::W, Self::W))
            .collect();
        self.push(Tex::Atlas, &v, c, 0.0);
    }

    pub fn frame(&mut self, r: Rect, t: f32, c: Color) {
        self.rect(Rect::new(r.x, r.y, r.w, t), c);
        self.rect(Rect::new(r.x, r.y + r.h - t, r.w, t), c);
        self.rect(Rect::new(r.x, r.y + t, t, r.h - 2.0 * t), c);
        self.rect(Rect::new(r.x + r.w - t, r.y + t, t, r.h - 2.0 * t), c);
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        const N: usize = 40;
        let mut p = Vec::with_capacity(N * 3);
        let at = |i: usize| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            (cx + a.cos() * r, cy + a.sin() * r, Self::W, Self::W)
        };
        for i in 0..N {
            p.extend([(cx, cy, Self::W, Self::W), at(i), at(i + 1)]);
        }
        self.push(Tex::Atlas, &p, c, 0.0);
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, c: Color) {
        const N: usize = 40;
        let mut p = Vec::with_capacity(N * 6);
        let at = |i: usize, r: f32| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            (cx + a.cos() * r, cy + a.sin() * r, Self::W, Self::W)
        };
        for i in 0..N {
            let (a, b, d, e) = (at(i, r), at(i + 1, r), at(i + 1, r - t), at(i, r - t));
            p.extend([a, b, d, a, d, e]);
        }
        self.push(Tex::Atlas, &p, c, 0.0);
    }

    /// Halka parçası; açı tur cinsindendir, 0 = saat 12 yönü.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, t: f32, from: f32, to: f32, c: Color) {
        let n = ((to - from).abs() * 48.0).ceil().max(1.0) as usize;
        let at = |i: usize, r: f32| {
            let a = (from + (to - from) * i as f32 / n as f32 - 0.25) * std::f32::consts::TAU;
            (cx + a.cos() * r, cy + a.sin() * r, Self::W, Self::W)
        };
        let mut p = Vec::with_capacity(n * 6);
        for i in 0..n {
            let (a, b, d, e) = (at(i, r), at(i + 1, r), at(i + 1, r - t), at(i, r - t));
            p.extend([a, b, d, a, d, e]);
        }
        self.push(Tex::Atlas, &p, c, 0.0);
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), t: f32, c: Color) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let k = t / 2.0 / dx.hypot(dy).max(0.01);
        let (nx, ny) = (-dy * k, dx * k);
        self.poly(&[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], c);
    }

    pub fn image(&mut self, tex: Tex, r: Rect, uv: [f32; 4], c: Color, mono: bool) {
        self.quad(tex, r, uv, c, mono as u8 as f32);
    }

    fn glyph(&mut self, face: Face, ch: char, px: u16) -> Option<Glyph> {
        let (face, gid) = self.fonts.resolve(face, ch)?;
        if let Some(g) = self.glyphs.get(&(face, gid, px)) {
            return *g;
        }
        let g = match self.fonts.raster(face, gid, px) {
            None => None,
            Some((mut g, w, h, data)) => {
                if w > 0 {
                    let (ref mut x, ref mut y, ref mut row) = self.shelf;
                    if *x + w + 2 > ATLAS {
                        *x = 0;
                        *y += *row + 2;
                        *row = 0;
                    }
                    if *y + h + 2 > ATLAS {
                        self.overflow = true;
                        return Some(Glyph { w: 0.0, ..g });
                    }
                    let k = 1.0 / ATLAS as f32;
                    g.uv = [*x as f32 * k, *y as f32 * k, (*x + w) as f32 * k, (*y + h) as f32 * k];
                    self.ops.push(TexOp::Upload { tex: Tex::Atlas, x: *x, y: *y, w, h, data });
                    *x += w + 2;
                    *row = (*row).max(h);
                }
                Some(g)
            }
        };
        self.glyphs.insert((face, gid, px), g);
        g
    }

    fn weight(&self, f: Face) -> Face {
        if self.heavy && f == Face::Light { Face::Bold } else { f }
    }

    pub fn measure(&mut self, s: &str, face: Face, size: f32) -> f32 {
        let px = size.round().max(1.0) as u16;
        s.chars().map(|c| self.fonts.advance(self.weight(face), c, px)).sum()
    }

    /// `y` yazının taban çizgisidir. Yazının genişliğini döndürür.
    pub fn text(&mut self, s: &str, x: f32, y: f32, face: Face, size: f32, c: Color) -> f32 {
        let px = size.round().max(1.0) as u16;
        let (mut pen, y) = (x, y.round());
        for ch in s.chars() {
            if let Some(g) = self.glyph(self.weight(face), ch, px) {
                if g.w > 0.0 {
                    let r = Rect::new((pen + g.dx).round(), y + g.dy, g.w, g.h);
                    self.quad(Tex::Atlas, r, g.uv, c, 0.0);
                }
                pen += g.advance;
            }
        }
        pen - x
    }

    /// Sığmayan yazıyı "…" ile kısaltır.
    pub fn text_fit(&mut self, s: &str, x: f32, y: f32, face: Face, size: f32, c: Color, max: f32) -> f32 {
        if self.measure(s, face, size) <= max {
            return self.text(s, x, y, face, size, c);
        }
        let dots = self.measure("…", face, size);
        let (mut w, mut end) = (0.0, 0);
        let px = size.round() as u16;
        for (i, ch) in s.char_indices() {
            w += self.fonts.advance(self.weight(face), ch, px);
            if w + dots > max {
                break;
            }
            end = i + ch.len_utf8();
        }
        let t = format!("{}…", s[..end].trim_end());
        self.text(&t, x, y, face, size, c)
    }

    /// Paragrafın kaç satır tutacağı
    pub fn lines(&mut self, s: &str, face: Face, size: f32, max: f32) -> usize {
        let (mut n, mut line) = (1, String::new());
        for w in s.split_whitespace() {
            let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if !line.is_empty() && self.measure(&t, face, size) > max {
                n += 1;
                line = w.into();
            } else {
                line = t;
            }
        }
        n
    }

    /// Sözcük kaydırmalı paragraf; çizilen satır sayısını döndürür.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(&mut self, s: &str, x: f32, y: f32, face: Face, size: f32, c: Color, max: f32, lines: usize) -> usize {
        let step = (size * 1.28).round();
        let words: Vec<&str> = s.split_whitespace().collect();
        let (mut i, mut n) = (0, 0);
        while i < words.len() && n < lines {
            let mut line = words[i].to_string();
            i += 1;
            while i < words.len() {
                let t = format!("{line} {}", words[i]);
                if self.measure(&t, face, size) > max {
                    break;
                }
                line = t;
                i += 1;
            }
            if n + 1 == lines && i < words.len() {
                line = format!("{line} {}", words[i..].join(" "));
            }
            self.text_fit(&line, x, y + n as f32 * step, face, size, c, max);
            n += 1;
        }
        n
    }

    pub fn icon(&mut self, ch: char, cx: f32, cy: f32, size: f32, c: Color) {
        let px = size.round() as u16;
        if let Some(g) = self.glyph(Face::Symbol, ch, px) {
            let (l, t) = (cx - g.advance / 2.0, cy + size / 2.0);
            let r = Rect::new((l + g.dx).round(), (t + g.dy).round(), g.w, g.h);
            self.quad(Tex::Atlas, r, g.uv, c, 0.0);
        }
    }
}
