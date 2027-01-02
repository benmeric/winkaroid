//! Başlangıç sayfasının arkasındaki manzara: savanada bir ağaç. Her şey çizilir, resim dosyası yoktur;
//! renkler günün saatine göre değişir.
use karo_kit::*;

pub fn draw(ui: &mut Ui) {
    let hour = hour();
    // (gökyüzü üst, alt, uzak tepe, yakın tepe, ot, ağaç, güneş)
    let (a, b, far, near, grass, tree, sun) = match hour as u32 {
        6..=8 => (0x4d6fa8, 0xf3c9a0, 0x8e8aa6, 0x6c6c7a, 0x8a7a45, 0x2a2018, 0xffe2b0),
        9..=16 => (0x3f86c8, 0xbfd9e8, 0x86a5a8, 0x6d8a5c, 0xb39a4e, 0x33271c, 0xfff6d8),
        17..=19 => (0x3a3a72, 0xf08a4b, 0x7a4a62, 0x54384c, 0x6b4a32, 0x1a1214, 0xffc870),
        _ => (0x070b1e, 0x1e2c52, 0x17213d, 0x101830, 0x0c1324, 0x04060e, 0xdfe6ff),
    };
    let night = a == 0x070b1e;
    let (w, h) = (ui.w, ui.h);
    let base = h * 0.66;
    for i in 0..48 {
        let f = i as f32 / 48.0;
        ui.fill(Rect::new(0.0, base * f, w, base / 48.0 + 0.7), mix(rgb(a), rgb(b), f.powf(1.3)));
    }
    if night {
        for i in 0..46u32 {
            let p = (i * 7919 % 997) as f32 / 997.0;
            let q = (i * 104_729 % 991) as f32 / 991.0;
            ui.disc(p * w, q * base * 0.8, 0.6 + (i % 3) as f32 * 0.35, fade(WHITE, 0.35 + (i % 4) as f32 * 0.15));
        }
    }
    let (sx, sy) = (w * 0.74, base * if (9..17).contains(&(hour as u32)) { 0.22 } else { 0.72 });
    for k in (1..22).rev() {
        ui.disc(sx, sy, 24.0 + k as f32 * 4.0, fade(rgb(sun), 0.018));
    }
    ui.disc(sx, sy, 24.0, rgb(sun));
    if night {
        ui.disc(sx - 9.0, sy - 5.0, 20.0, mix(rgb(a), rgb(b), 0.62));
    }
    // Tepeler
    let hill = |ui: &mut Ui, y: f32, amp: f32, k: f32, p: f32, c: u32| {
        let at = |i: i32| {
            let x = i as f32 / 40.0;
            y - amp * ((x * k + p).sin() * 0.6 + (x * k * 2.3 + p * 1.7).sin() * 0.4)
        };
        for i in 0..40 {
            let (x0, x1) = (w * i as f32 / 40.0, w * (i + 1) as f32 / 40.0 + 0.5);
            ui.poly(&[[x0, at(i)], [x1, at(i + 1)], [x1, h], [x0, h]], rgb(c));
        }
    };
    hill(ui, base * 0.90, 26.0, 5.0, 0.6, far);
    hill(ui, base * 0.97, 18.0, 7.0, 2.1, near);
    hill(ui, base * 1.06, 10.0, 4.0, 0.2, grass);
    for i in 0..26 {
        let x = (i * 53 % 101) as f32 / 101.0 * w;
        let y = base * 1.09 + (i * 37 % 97) as f32 / 97.0 * (h - base) * 0.75;
        for d in [-3.0, 0.0, 3.5] {
            ui.line((x, y), (x + d, y - 9.0 - (i % 4) as f32 * 2.0), 1.0, fade(mix(rgb(grass), rgb(if night { 0x3a4a70 } else { 0xf2dc92 }), 0.6), 0.7));
        }
    }
    // Akasya: eğik gövde, dallar ve şemsiye gibi yaprak
    let t = rgb(tree);
    let (x, y) = (w * 0.27, base * 1.13);
    ui.poly(&[[x - 11.0, y], [x + 13.0, y], [x + 20.0, y - 120.0], [x + 9.0, y - 122.0]], t);
    ui.poly(&[[x - 24.0, y + 5.0], [x + 26.0, y + 5.0], [x + 9.0, y - 12.0], [x - 7.0, y - 12.0]], t);
    for (bx, by, z) in [(-58.0, -196.0, 6.0), (-16.0, -214.0, 6.0), (38.0, -218.0, 7.0), (92.0, -200.0, 6.0), (122.0, -184.0, 4.0)] {
        ui.line((x + 14.0, y - 116.0), (x + bx, y + by), z, t);
    }
    let leaf = mix(t, rgb(if night { 0x0e1a2e } else { 0x3f5a26 }), 0.7);
    for (cx, cy, r) in [(-72.0, -204.0, 25.0), (-40.0, -222.0, 30.0), (0.0, -232.0, 33.0), (42.0, -234.0, 34.0), (84.0, -224.0, 31.0), (118.0, -206.0, 26.0), (144.0, -190.0, 17.0), (20.0, -212.0, 26.0), (64.0, -208.0, 26.0), (-96.0, -190.0, 15.0)] {
        ui.disc(x + cx, y + cy, r, leaf);
    }
    // Karolar okunsun diye hafif karartma
    ui.fill(Rect::new(0.0, 0.0, w, h), fade(BLACK, 0.20));
}
