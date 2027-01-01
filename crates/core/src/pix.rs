//! Fotoğraf düzenleme: çevirme, kırpma ve renk. Aynı kod hem önizlemeyi hem kaydedilen dosyayı üretir.
use crate::app::Image;

/// Boşlukla ayrılmış işler, yazıldığı sırayla: `r90` sağa çevir, `fh` aynala, `cX,Y,G,Y` kırp (0..1 oranları),
/// `bN` ışık, `kN` kontrast, `sN` doygunluk, `wN` sıcaklık (hepsi -100..100), `g` siyah beyaz, `e` eski fotoğraf
pub fn apply(mut m: Image, ops: &str) -> Image {
    for op in ops.split_whitespace().take(16) {
        let (k, v) = op.split_at(1);
        let n = v.parse::<f32>().unwrap_or(0.0).clamp(-360.0, 360.0);
        m = match k {
            "r" => turn(m, n as i32),
            "f" => flip(m),
            "c" => {
                let p: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                if let [x, y, w, h] = p[..] { crop(m, x, y, w, h) } else { m }
            }
            "b" => tone(m, |c| c.map(|v| v + n * 0.9)),
            "k" => {
                let f = (1.0 + n / 130.0).max(0.1);
                tone(m, move |c| c.map(|v| (v - 128.0) * f + 128.0))
            }
            "s" => {
                let f = 1.0 + n / 100.0;
                tone(m, move |c| {
                    let g = gray(c);
                    c.map(|v| g + (v - g) * f)
                })
            }
            "w" => tone(m, |c| [c[0] + n * 0.35, c[1] + n * 0.06, c[2] - n * 0.35]),
            "g" => tone(m, |c| [gray(c); 3]),
            "e" => tone(m, |c| {
                let g = gray(c);
                [g * 1.05 + 22.0, g * 0.93 + 12.0, g * 0.76]
            }),
            _ => m,
        };
    }
    m
}
fn gray(c: [f32; 3]) -> f32 {
    c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
}
fn tone(mut m: Image, f: impl Fn([f32; 3]) -> [f32; 3]) -> Image {
    for p in m.rgba.chunks_exact_mut(4) {
        let c = f([p[0] as f32, p[1] as f32, p[2] as f32]);
        for i in 0..3 {
            p[i] = c[i].clamp(0.0, 255.0) as u8;
        }
    }
    m
}
fn flip(mut m: Image) -> Image {
    for row in m.rgba.chunks_exact_mut((m.w * 4) as usize) {
        let (mut a, mut b) = (0, m.w as usize - 1);
        while a < b {
            for i in 0..4 {
                row.swap(a * 4 + i, b * 4 + i);
            }
            (a, b) = (a + 1, b - 1);
        }
    }
    m
}
fn turn(m: Image, deg: i32) -> Image {
    let k = deg.rem_euclid(360) / 90;
    if k == 0 {
        return m;
    }
    let (w, h) = (m.w as usize, m.h as usize);
    let (nw, nh) = if k == 2 { (w, h) } else { (h, w) };
    let mut out = Vec::with_capacity(m.rgba.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match k {
                1 => (y, h - 1 - x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            let i = (sy * w + sx) * 4;
            out.extend_from_slice(&m.rgba[i..i + 4]);
        }
    }
    Image { w: nw as u32, h: nh as u32, rgba: out }
}
fn crop(m: Image, x: f32, y: f32, w: f32, h: f32) -> Image {
    let at = |v: f32, n: u32| (v.clamp(0.0, 1.0) * n as f32).round() as u32;
    let (x0, y0) = (at(x, m.w).min(m.w - 1), at(y, m.h).min(m.h - 1));
    let (x1, y1) = (at(x + w, m.w).clamp(x0 + 1, m.w), at(y + h, m.h).clamp(y0 + 1, m.h));
    let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for r in y0..y1 {
        let i = ((r * m.w + x0) * 4) as usize;
        out.extend_from_slice(&m.rgba[i..i + ((x1 - x0) * 4) as usize]);
    }
    Image { w: x1 - x0, h: y1 - y0, rgba: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn img() -> Image {
        // 3x2: kırmızı kanal sıra numarasıdır
        Image { w: 3, h: 2, rgba: (0..6u8).flat_map(|i| [i * 10, 0, 0, 255]).collect() }
    }
    fn red(m: &Image) -> Vec<u8> {
        m.rgba.chunks(4).map(|p| p[0] / 10).collect()
    }
    #[test]
    fn geometry() {
        let m = apply(img(), "r90");
        assert_eq!((m.w, m.h, red(&m)), (2, 3, vec![3, 0, 4, 1, 5, 2]));
        assert_eq!(red(&apply(img(), "r90 r90 r90 r90")), red(&img()));
        assert_eq!(red(&apply(img(), "r-90")), red(&apply(img(), "r270")));
        assert_eq!(red(&apply(img(), "fh")), vec![2, 1, 0, 5, 4, 3]);
        let m = apply(img(), "c0.3333,0.5,0.6667,0.5");
        assert_eq!((m.w, m.h, red(&m)), (2, 1, vec![4, 5]));
    }
    #[test]
    fn junk_is_safe() {
        for s in ["c", "c9,9,9,9", "cNaN,0,1,1", "rx", "b999999", "q", "c0,0,0,0", "ç"] {
            let s = if s.is_char_boundary(1) { s } else { "z" };
            let m = apply(img(), s);
            assert!(m.w > 0 && m.h > 0 && m.rgba.len() == (m.w * m.h * 4) as usize, "{s}");
        }
        assert_eq!(apply(img(), "g b10").rgba.len(), 24);
    }
}
