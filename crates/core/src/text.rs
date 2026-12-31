//! Yazı tipleri: gömülü Open Sans + simgeler, eksik karakterlerde sistem yazı tipleri.
use ab_glyph::{Font, FontArc, GlyphId, PxScale};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Light,
    Bold,
    Symbol,
    Extra(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub dx: f32,
    pub dy: f32,
    pub w: f32,
    pub h: f32,
    pub advance: f32,
    pub uv: [f32; 4],
}

type Raster = (Glyph, u32, u32, Vec<u8>);

pub struct Fonts {
    light: FontArc,
    bold: FontArc,
    symbol: FontArc,
    extra: Vec<FontArc>,
    /// Gerektiğinde sırayla açılacak sistem yazı tipi dosyaları.
    pub system: Vec<String>,
    map: HashMap<(Face, char), Option<(Face, u16)>>,
    adv: HashMap<(Face, u16, u16), f32>,
}

fn invisible(c: char) -> bool {
    matches!(c as u32, 0..=0x1f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2069 | 0xfe00..=0xfe0f | 0xfeff | 0x1f000..=0x1faff | 0xe0000..=0xe01ef)
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    pub fn new() -> Fonts {
        let f = |b: &'static [u8]| FontArc::try_from_slice(b).expect("gömülü yazı tipi");
        Fonts {
            light: f(include_bytes!("../assets/text_300Light.ttf")),
            bold: f(include_bytes!("../assets/text_600SemiBold.ttf")),
            symbol: f(include_bytes!("../assets/symbols.ttf")),
            extra: vec![],
            system: vec![],
            map: HashMap::new(),
            adv: HashMap::new(),
        }
    }

    fn font(&self, f: Face) -> &FontArc {
        match f {
            Face::Light => &self.light,
            Face::Bold => &self.bold,
            Face::Symbol => &self.symbol,
            Face::Extra(i) => &self.extra[i as usize],
        }
    }

    pub fn resolve(&mut self, face: Face, ch: char) -> Option<(Face, u16)> {
        if let Some(r) = self.map.get(&(face, ch)) {
            return *r;
        }
        let r = self.lookup(face, ch);
        self.map.insert((face, ch), r);
        r
    }

    fn lookup(&mut self, face: Face, ch: char) -> Option<(Face, u16)> {
        if invisible(ch) {
            return None;
        }
        let ch = if ch == '\u{a0}' { ' ' } else { ch };
        let id = self.font(face).glyph_id(ch).0;
        if id != 0 {
            return Some((face, id));
        }
        let mut i = 0;
        loop {
            if i == self.extra.len() {
                if self.system.is_empty() || i > 200 {
                    return None;
                }
                let path = self.system.remove(0);
                match std::fs::read(path).ok().and_then(|b| FontArc::try_from_vec(b).ok()) {
                    Some(f) => self.extra.push(f),
                    None => continue,
                }
            }
            let id = self.extra[i].glyph_id(ch).0;
            if id != 0 {
                return Some((Face::Extra(i as u8), id));
            }
            i += 1;
        }
    }

    fn scale(f: &FontArc, px: u16) -> PxScale {
        let em = f.units_per_em().unwrap_or(1000.0);
        PxScale::from(px as f32 * f.height_unscaled() / em)
    }

    pub fn advance(&mut self, face: Face, ch: char, px: u16) -> f32 {
        let Some((face, id)) = self.resolve(face, ch) else { return 0.0 };
        if let Some(a) = self.adv.get(&(face, id, px)) {
            return *a;
        }
        let f = self.font(face);
        let a = f.h_advance_unscaled(GlyphId(id)) * px as f32 / f.units_per_em().unwrap_or(1000.0);
        self.adv.insert((face, id, px), a);
        a
    }

    pub fn raster(&self, face: Face, id: u16, px: u16) -> Option<Raster> {
        let f = self.font(face);
        let advance = f.h_advance_unscaled(GlyphId(id)) * px as f32 / f.units_per_em().unwrap_or(1000.0);
        let mut g = Glyph { dx: 0.0, dy: 0.0, w: 0.0, h: 0.0, advance, uv: [0.0; 4] };
        let Some(o) = f.outline_glyph(GlyphId(id).with_scale(Self::scale(f, px))) else {
            return Some((g, 0, 0, vec![]));
        };
        let b = o.px_bounds();
        let (w, h) = (b.width() as u32, b.height() as u32);
        if w == 0 || h == 0 || w > 1000 || h > 1000 {
            return Some((g, 0, 0, vec![]));
        }
        let mut data = vec![0u8; (w * h) as usize];
        o.draw(|x, y, c| {
            if x < w && y < h {
                data[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        });
        (g.dx, g.dy, g.w, g.h) = (b.min.x, b.min.y, w as f32, h as f32);
        Some((g, w, h, data))
    }
}
