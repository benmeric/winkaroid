//! Android simgelerini kutucuğa uygun hâle getirir: ön katmanı ayırır, kırpar,
//! arka plan rengini bulur ve tek renge çevrilip çevrilemeyeceğine karar verir.
use crate::app::ICON;

/// Uyarlanabilir simge katmanlarının çizildiği boy (görünen kısım ortadaki ICON kadardır).
pub const LAYER: u32 = ICON * 3 / 2;

pub struct Processed {
    pub rgba: Vec<u8>,
    pub mono: bool,
    /// Kendi zeminiyle birlikte tamamlanmış resim; arkasına plaka konmaz.
    pub full: bool,
    pub color: Option<[u8; 3]>,
    /// Geçişli zeminin köşeleri: sol üst, sağ üst, sol alt, sağ alt
    pub grad: Option<[[u8; 3]; 4]>,
    /// Uygulamayı temsil eden renk (zemin renkliyse zemin, değilse şeklin rengi)
    pub tone: [u8; 3],
}

/// Rengin canlılığı 0..255
fn vivid(c: [f32; 3]) -> f32 {
    c.iter().fold(0f32, |a, b| a.max(*b)) - c.iter().fold(255f32, |a, b| a.min(*b))
}

/// Resmin en canlı bölgesinin ortalaması; renksizse düz ortalama.
pub fn tone(p: &[u8]) -> [u8; 3] {
    let at = |i: usize| {
        let c = &p[i * 4..i * 4 + 4];
        let a = c[3].max(1) as f32 / 255.0;
        [c[0] as f32 / a, c[1] as f32 / a, c[2] as f32 / a]
    };
    let c = average(p, |i| p[i * 4 + 3] > 200 && vivid(at(i)) > 90.0)
        .or_else(|| average(p, |i| p[i * 4 + 3] > 200))
        .unwrap_or([128.0; 3]);
    c.map(|v| v.clamp(0.0, 255.0) as u8)
}

/// Zemin dört köşeden geçişle yaklaşık çizilebiliyorsa köşe renkleri
fn gradient(bg: &[u8], w: i32, lo: i32, hi: i32) -> Option<[[u8; 3]; 4]> {
    let spot = |cx: i32, cy: i32| {
        average(bg, |i| {
            let (x, y) = (i as i32 % w, i as i32 / w);
            (x - cx).abs() < 7 && (y - cy).abs() < 7
        })
    };
    let (a, b) = (lo + 12, hi - 12);
    let c = [spot(a, a)?, spot(b, a)?, spot(a, b)?, spot(b, b)?];
    let (mut d, mut n) = (0.0, 0.0);
    for y in (a..b).step_by(6) {
        for x in (a..b).step_by(6) {
            let k = ((y * w + x) * 4) as usize;
            if bg[k + 3] < 250 {
                return None;
            }
            let (u, v) = ((x - a) as f32 / (b - a) as f32, (y - a) as f32 / (b - a) as f32);
            for i in 0..3 {
                let m = (c[0][i] * (1.0 - u) + c[1][i] * u) * (1.0 - v) + (c[2][i] * (1.0 - u) + c[3][i] * u) * v;
                d += (bg[k + i] as f32 - m).abs() / 3.0;
            }
            n += 1.0;
        }
    }
    (d / n < 34.0).then(|| c.map(|x| x.map(|v| v as u8)))
}

fn average(p: &[u8], keep: impl Fn(usize) -> bool) -> Option<[f32; 3]> {
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for (_, c) in p.chunks_exact(4).enumerate().filter(|(i, _)| keep(*i)) {
        for k in 0..3 {
            s[k] += c[k] as f32;
        }
        n += c[3] as f32;
    }
    (n > 255.0).then(|| s.map(|v| v / n * 255.0))
}

/// `src` içindeki kareyi alan ortalamasıyla ICON x ICON boyuna getirir.
fn resample(src: &[u8], w: i32, x0: f32, y0: f32, side: f32) -> Vec<u8> {
    let n = ICON as i32;
    let k = side / n as f32;
    let taps = (k.ceil() as i32 * 2).max(2);
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    let at = |x: i32, y: i32, c: usize| {
        if x < 0 || y < 0 || x >= w || y >= w { 0.0 } else { src[((y * w + x) * 4) as usize + c] as f32 }
    };
    for y in 0..n {
        for x in 0..n {
            let mut s = [0f32; 4];
            for j in 0..taps {
                for i in 0..taps {
                    let fx = x0 + (x as f32 + (i as f32 + 0.5) / taps as f32) * k - 0.5;
                    let fy = y0 + (y as f32 + (j as f32 + 0.5) / taps as f32) * k - 0.5;
                    let (ix, iy) = (fx.floor(), fy.floor());
                    let (u, v) = (fx - ix, fy - iy);
                    let (ix, iy) = (ix as i32, iy as i32);
                    for (c, o) in s.iter_mut().enumerate() {
                        *o += (at(ix, iy, c) * (1.0 - u) + at(ix + 1, iy, c) * u) * (1.0 - v)
                            + (at(ix, iy + 1, c) * (1.0 - u) + at(ix + 1, iy + 1, c) * u) * v;
                    }
                }
            }
            out.extend(s.map(|v| (v / (taps * taps) as f32 + 0.5) as u8));
        }
    }
    out
}

/// Köşeleri yumuşak kenarlı yuvarlar.
fn round(p: &mut [u8]) {
    let (h, r) = (ICON as f32 / 2.0, ICON as f32 * 0.22);
    for (i, c) in p.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % ICON) as f32 + 0.5 - h, (i as u32 / ICON) as f32 + 0.5 - h);
        let (dx, dy) = ((x.abs() - h + r).max(0.0), (y.abs() - h + r).max(0.0));
        let a = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        if a < 1.0 {
            c.iter_mut().for_each(|v| *v = (*v as f32 * a) as u8);
        }
    }
}

/// `fg` ve `bg`: LAYER x LAYER, önceden alfa ile çarpılmış RGBA.
pub fn adaptive(fg: &[u8], bg: &[u8]) -> Processed {
    let w = LAYER as i32;
    let m = (LAYER - ICON) as i32 / 2;
    let (lo, hi) = (m - 4, w - m + 4);
    let color = average(bg, |i| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        x >= lo && x < hi && y >= lo && y < hi
    });
    let rgb = color.map(|c| c.map(|v| v.clamp(0.0, 255.0) as u8));
    let (mut x0, mut y0, mut x1, mut y1, mut solid) = (w, w, -1, -1, 0);
    for y in lo..hi {
        for x in lo..hi {
            if fg[((y * w + x) * 4 + 3) as usize] > 40 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                solid += 1;
            }
        }
    }
    // Zemin desenli ya da güçlü geçişliyse tek renge indirgemek simgeyi bozar.
    let rough = color.is_some_and(|m| {
        let (mut d, mut n) = (0.0, 0.0);
        for y in (lo..hi).step_by(4) {
            for x in (lo..hi).step_by(4) {
                let k = ((y * w + x) * 4) as usize;
                d += (0..3).map(|c| (bg[k + c] as f32 - m[c]).abs()).sum::<f32>() / 3.0;
                n += 1.0;
            }
        }
        d / n > 14.0
    });
    let area = (hi - lo) * (hi - lo);
    let grad = if rough { gradient(bg, w, lo, hi) } else { None };
    if (rough && grad.is_none()) || color.is_none() || solid < area / 200 || solid > area * 80 / 100 {
        let mut mix = bg.to_vec();
        for (d, s) in mix.chunks_exact_mut(4).zip(fg.chunks_exact(4)) {
            let k = 255 - s[3] as u32;
            for c in 0..4 {
                d[c] = (s[c] as u32 + d[c] as u32 * k / 255).min(255) as u8;
            }
        }
        let mut rgba = resample(&mix, w, m as f32, m as f32, ICON as f32);
        round(&mut rgba);
        let tone = tone(&rgba);
        return Processed { rgba, mono: false, full: true, color: rgb, grad: None, tone };
    }
    let side = ((x1 - x0).max(y1 - y0) + 1) as f32 * 1.04;
    let (cx, cy) = ((x0 + x1 + 1) as f32 / 2.0, (y0 + y1 + 1) as f32 / 2.0);
    let rgba = resample(fg, w, cx - side / 2.0, cy - side / 2.0, side);
    // Ön katman tek renkse silueti beyaza boyanabilir.
    let mean = average(&rgba, |i| rgba[i * 4 + 3] > 200).unwrap_or([255.0; 3]);
    let (mut dev, mut n) = (0.0, 0.0);
    for c in rgba.chunks_exact(4).filter(|c| c[3] > 200) {
        dev += (0..3).map(|k| (c[k] as f32 * 255.0 / c[3] as f32 - mean[k]).abs()).sum::<f32>() / 3.0;
        n += 1.0;
    }
    let tone = match color {
        // Renkli ya da koyu zemin uygulamanın kimliğidir.
        Some(c) if vivid(c) > 60.0 || c.iter().all(|v| *v < 70.0) => c.map(|v| v as u8),
        _ => tone(&rgba),
    };
    Processed { rgba, tone, grad, mono: n > 0.0 && dev / n < 9.0 && n < (ICON * ICON) as f32 * 0.62, full: false, color: rgb }
}

/// Başka uygulamanın widget'ını temaya uyarlar: düz zemini kaldırır, gri yazıları `ink` rengine boyar.
/// `p`: önceden alfa ile çarpılmış RGBA.
pub fn restyle(p: &mut [u8], ink: [u8; 3]) {
    // Zemin: en sık geçen dolu renk (kanal başına 16 basamak)
    let mut n = std::collections::HashMap::<u16, (u32, [u32; 3])>::new();
    let mut seen = 0u32;
    for c in p.chunks_exact(4).step_by(3) {
        seen += 1;
        if c[3] > 120 {
            let e = n.entry((c[0] as u16 >> 4) << 8 | (c[1] as u16 >> 4) << 4 | c[2] as u16 >> 4).or_default();
            e.0 += 1;
            for k in 0..3 {
                e.1[k] += c[k] as u32 * 255 / c[3] as u32;
            }
        }
    }
    let bg = n.values().max_by_key(|x| x.0).filter(|x| x.0 * 4 > seen).map(|x| x.1.map(|v| (v / x.0) as f32));
    for c in p.chunks_exact_mut(4) {
        if c[3] == 0 {
            continue;
        }
        let a = c[3] as f32 / 255.0;
        let v = [0, 1, 2].map(|k| (c[k] as f32 / a).min(255.0));
        // Zemine uzaklık saydamlığa döner; kenar yumuşatması korunur.
        let keep = bg.map_or(1.0, |b| ((0..3).map(|k| (v[k] - b[k]).abs()).fold(0.0, f32::max) / 110.0).min(1.0));
        let a = a * keep;
        let out = if vivid(v) < 46.0 { ink.map(|x| x as f32) } else { v };
        for k in 0..3 {
            c[k] = (out[k] * a) as u8;
        }
        c[3] = (a * 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layer(f: impl Fn(i32, i32) -> [u8; 4]) -> Vec<u8> {
        let w = LAYER as i32;
        (0..w * w).flat_map(|i| f(i % w - w / 2, i / w - w / 2)).collect()
    }
    #[test]
    fn single_color_logo_is_cropped_and_mono() {
        let fg = layer(|x, y| if (300..1600).contains(&(x * x + y * y)) && y > -20 { [255; 4] } else { [0; 4] });
        let p = adaptive(&fg, &layer(|_, _| [10, 200, 30, 255]));
        assert!(p.mono);
        assert_eq!(p.color, Some([10, 200, 30]));
        let n = ICON as usize;
        assert!(p.rgba[(n / 2 * n + 12) * 4 + 3] > 200, "daire kenara kadar büyütülmeli");
        assert_eq!(p.rgba[3], 0);
    }
    #[test]
    fn colorful_or_full_art_stays_in_color() {
        let bg = layer(|_, _| [255; 4]);
        let fg = layer(|x, y| if x.abs() < 50 && y.abs() < 50 { if x < 0 { [255, 0, 0, 255] } else { [0, 0, 255, 255] } } else { [0; 4] });
        assert!(!adaptive(&fg, &bg).mono);
        assert!(!adaptive(&bg, &bg).mono);
        let empty = adaptive(&layer(|_, _| [0; 4]), &bg);
        assert!(empty.full && empty.rgba[3] == 0 && empty.rgba[(96 * 192 + 96) * 4 + 3] == 255);
    }
    #[test]
    fn foreign_widget_takes_theme_ink() {
        // Beyaz zemin, siyah yazı, kırmızı düğme
        let mut p: Vec<u8> = (0..900).flat_map(|i| match i % 30 { 0..=3 => [20, 20, 20, 255], 4..=6 => [220, 30, 30, 255], _ => [250, 250, 250, 255] }).collect();
        restyle(&mut p, [255, 255, 255]);
        assert_eq!((&p[0..4], &p[16..20], &p[40..44]), (&[255u8; 4][..], &[220u8, 30, 30, 255][..], &[0u8; 4][..]));
    }
    #[test]
    fn small_white_detail_is_not_lost() {
        // Kırmızı dikdörtgen içinde küçük beyaz işaret: beyaza boyanırsa işaret kaybolur.
        let fg = layer(|x, y| match (x.abs(), y.abs()) {
            (a, b) if a < 9 && b < 9 => [255; 4],
            (a, b) if a < 60 && b < 42 => [230, 20, 20, 255],
            _ => [0; 4],
        });
        let p = adaptive(&fg, &layer(|_, _| [255; 4]));
        assert!(!p.mono && !p.full);
        assert_eq!(p.color, Some([255; 3]));
    }
    #[test]
    fn gradient_background_is_kept() {
        let bg = layer(|x, y| [(128 + x / 2) as u8, 40, (128 + y / 2) as u8, 255]);
        let fg = layer(|x, y| if x * x + y * y < 900 { [255; 4] } else { [0; 4] });
        let p = adaptive(&fg, &bg);
        assert!(!p.full);
        let g = p.grad.unwrap();
        assert!(g[1][0] > g[0][0] + 60 && g[2][2] > g[0][2] + 60);
        // Çizgili zemin geçiş sayılmaz, resmin tamamı korunur.
        let bg = layer(|x, _| if x / 12 % 2 == 0 { [255, 0, 0, 255] } else { [0, 0, 80, 255] });
        assert!(adaptive(&fg, &bg).full);
    }
}
