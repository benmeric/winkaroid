//! Hazır düzenler. Her kutunun yeri elle verilmiştir; dört sütunda boş hücre kalmaz (testle denetlenir).
use crate::grid::{self, Size, Tile, What};
use crate::kinds::{KARO_ID, ROLE};
use crate::tr::l;
use crate::widgets::PREFIX;

pub const COUNT: usize = 8;

/// (ad, açıklama)
pub fn name(k: usize) -> (&'static str, &'static str) {
    match k {
        0 => (l("Klasik", "Classic"), l("saat, hava, uygulamalar", "clock, weather, apps")),
        1 => (l("Sade", "Simple"), l("saat ve temel uygulamalar", "clock and basic apps")),
        2 => (l("Mozaik", "Mosaic"), l("büyük küçük kutular iç içe", "big and small tiles together")),
        3 => (l("Bilgi ekranı", "Information board"), l("hava, takvim, işler, kurlar", "weather, calendar, tasks, rates")),
        4 => (l("Widget şöleni", "Widget feast"), l("canlı kutular", "live tiles")),
        5 => (l("Yeni nesil", "New generation"), l("yapay zekâ kutuları ve akıllı öneriler", "AI tiles and smart suggestions")),
        6 => (l("Klasik Android", "Classic Android"), l("yuvarlak simgeler, alttan açılan menü", "round icons, menu from the bottom")),
        _ => (l("Odak", "Focus"), l("az uygulama, işler ve zamanlayıcı", "few apps, tasks and a timer")),
    }
}

/// Satırlar yukarıdan aşağı: her bölüm (yükseklik, [(kimlik, sütun, satır, en, boy)])
type Cell = (&'static str, i32, i32, u8, u8);
/// "r:" uygulama işi, "w:" widget, "k" WinKaroid ayarları, "s" mağaza, "*" en sevilen uygulamaların geleceği yer
fn plan(k: usize) -> &'static [Cell] {
    match k {
        0 => &[
            ("w:saat", 0, 0, 4, 2),
            ("r:telefon", 0, 2, 2, 2), ("r:kisiler", 2, 2, 2, 2),
            ("r:mesaj", 0, 4, 1, 1), ("r:kamera", 1, 4, 1, 1), ("r:tarayici", 2, 4, 1, 1), ("r:posta", 3, 4, 1, 1),
            ("w:hava", 0, 5, 4, 2),
            ("r:galeri", 0, 7, 2, 2), ("r:takvim", 2, 7, 2, 2),
            ("*", 0, 9, 4, 0),
            ("w:muzik", 0, 9, 4, 2),
            ("r:harita", 0, 11, 1, 1), ("s", 1, 11, 1, 1), ("r:hesap", 2, 11, 1, 1), ("k", 3, 11, 1, 1),
        ],
        1 => &[
            ("w:saat", 0, 0, 4, 2),
            ("r:telefon", 0, 2, 1, 1), ("r:mesaj", 1, 2, 1, 1), ("r:tarayici", 2, 2, 1, 1), ("r:kamera", 3, 2, 1, 1),
            ("*", 0, 3, 4, 0),
            ("w:ara", 0, 3, 2, 1), ("s", 2, 3, 1, 1), ("k", 3, 3, 1, 1),
        ],
        2 => &[
            ("r:telefon", 0, 0, 1, 1), ("r:kisiler", 1, 0, 1, 1), ("r:mesaj", 2, 0, 2, 2),
            ("r:posta", 0, 1, 1, 1), ("r:tarayici", 1, 1, 1, 1),
            ("w:saat", 0, 2, 4, 2),
            ("r:galeri", 0, 4, 2, 2), ("r:kamera", 2, 4, 1, 1), ("r:muzik", 3, 4, 1, 1), ("r:harita", 2, 5, 1, 1), ("r:hesap", 3, 5, 1, 1),
            ("*", 0, 6, 4, 0),
            ("w:hava", 0, 6, 4, 2),
            ("w:pil", 0, 8, 1, 1), ("w:fener", 1, 8, 1, 1), ("r:takvim", 2, 8, 2, 2), ("s", 0, 9, 1, 1), ("k", 1, 9, 1, 1),
        ],
        3 => &[
            ("w:saat", 0, 0, 4, 2),
            ("w:hafta", 0, 2, 4, 1),
            ("w:hava", 0, 3, 4, 2),
            ("w:yapilacak", 0, 5, 2, 4), ("w:doviz", 2, 5, 2, 2), ("w:pil", 2, 7, 2, 2),
            ("r:telefon", 0, 9, 1, 1), ("r:mesaj", 1, 9, 1, 1), ("r:tarayici", 2, 9, 1, 1), ("r:posta", 3, 9, 1, 1),
            ("w:havahafta", 0, 10, 4, 4),
            ("*", 0, 14, 4, 0),
            ("w:bildirimler", 0, 14, 4, 3),
            ("w:ara", 0, 17, 2, 1), ("s", 2, 17, 1, 1), ("k", 3, 17, 1, 1),
        ],
        4 => &[
            ("w:selam", 0, 0, 4, 2),
            ("w:hava", 0, 2, 4, 2),
            ("w:analog", 0, 4, 2, 2), ("w:ay", 2, 4, 2, 2),
            ("r:telefon", 0, 6, 1, 1), ("r:mesaj", 1, 6, 1, 1), ("r:kamera", 2, 6, 1, 1), ("r:tarayici", 3, 6, 1, 1),
            ("w:havasaat", 0, 7, 4, 2),
            ("w:pil", 0, 9, 2, 2), ("w:su", 2, 9, 2, 2),
            ("w:muzik", 0, 11, 4, 2),
            ("*", 0, 13, 4, 0),
            ("w:yilnokta", 0, 13, 4, 2),
            ("w:ayevresi", 0, 15, 2, 2), ("w:gunes", 2, 15, 2, 2),
            ("w:fener", 0, 17, 1, 1), ("w:zar", 1, 17, 1, 1), ("w:renk", 2, 17, 1, 1), ("w:para", 3, 17, 1, 1),
            ("w:hizli", 0, 18, 4, 2),
            ("w:xox", 0, 20, 2, 2), ("w:kelime", 2, 20, 2, 2),
            ("w:ara", 0, 22, 2, 1), ("s", 2, 22, 1, 1), ("k", 3, 22, 1, 1),
        ],
        5 => &[
            ("w:yz-ozet", 0, 0, 4, 2),
            ("w:yz-sor", 0, 2, 4, 2),
            ("r:telefon", 0, 4, 1, 1), ("r:mesaj", 1, 4, 1, 1), ("r:tarayici", 2, 4, 1, 1), ("r:kamera", 3, 4, 1, 1),
            ("w:yz-tahmin", 0, 5, 4, 2),
            ("w:yz-fikir", 0, 7, 2, 2), ("w:pil", 2, 7, 1, 1), ("w:fener", 3, 7, 1, 1), ("r:muzik", 2, 8, 1, 1), ("r:posta", 3, 8, 1, 1),
            ("w:hava", 0, 9, 4, 2),
            ("*", 0, 11, 4, 0),
            ("w:yz-ceviri", 0, 11, 2, 1), ("s", 2, 11, 1, 1), ("k", 3, 11, 1, 1),
        ],
        6 => &[
            ("w:saat", 0, 0, 4, 2),
            ("w:ara", 0, 2, 4, 1),
            ("r:telefon", 0, 3, 1, 1), ("r:mesaj", 1, 3, 1, 1), ("r:tarayici", 2, 3, 1, 1), ("r:kamera", 3, 3, 1, 1),
            ("r:kisiler", 0, 4, 1, 1), ("r:galeri", 1, 4, 1, 1), ("r:muzik", 2, 4, 1, 1), ("k", 3, 4, 1, 1),
            ("*", 0, 5, 4, 0),
        ],
        _ => &[
            ("w:yazili", 0, 0, 4, 2),
            ("w:yapilacak", 0, 2, 4, 3),
            ("w:odak", 0, 5, 2, 2), ("w:aliskanlik", 2, 5, 2, 2),
            ("r:telefon", 0, 7, 1, 1), ("r:mesaj", 1, 7, 1, 1), ("r:takvim", 2, 7, 1, 1), ("k", 3, 7, 1, 1),
        ],
    }
}

/// Sevilen uygulamalar hep dolu satırlar oluşturur: (sütun, satır, en, boy)
fn shelf(n: usize, small: bool) -> Vec<(i32, i32, u8, u8)> {
    let (mut v, mut row, mut left, mut flip) = (vec![], 0, n, false);
    let mut add = |c: &[(i32, i32, u8, u8)], h: i32, row: &mut i32| {
        v.extend(c.iter().map(|x| (x.0, x.1 + *row, x.2, x.3)));
        *row += h;
    };
    while left > 0 {
        let k = match left {
            _ if small && left >= 4 => {
                add(&[(0, 0, 1, 1), (1, 0, 1, 1), (2, 0, 1, 1), (3, 0, 1, 1)], 1, &mut row);
                4
            }
            1 => {
                add(&[(0, 0, 4, 1)], 1, &mut row);
                1
            }
            2 if small => {
                add(&[(0, 0, 2, 1), (2, 0, 2, 1)], 1, &mut row);
                2
            }
            2 => {
                add(&[(0, 0, 2, 2), (2, 0, 2, 2)], 2, &mut row);
                2
            }
            3 if small => {
                add(&[(0, 0, 1, 1), (1, 0, 1, 1), (2, 0, 2, 1)], 1, &mut row);
                3
            }
            3 => {
                add(&[(0, 0, 2, 2), (2, 0, 2, 1), (2, 1, 2, 1)], 2, &mut row);
                3
            }
            4 => {
                add(&[(0, 0, 2, 2), (2, 0, 1, 1), (3, 0, 1, 1), (2, 1, 2, 1)], 2, &mut row);
                4
            }
            _ => {
                // Beşli: bir orta, dört küçük; her sırada yön değişir.
                let (m, s) = if flip { (2, 0) } else { (0, 2) };
                add(&[(m, 0, 2, 2), (s, 0, 1, 1), (s + 1, 0, 1, 1), (s, 1, 1, 1), (s + 1, 1, 1, 1)], 2, &mut row);
                flip = !flip;
                5
            }
        };
        left -= k;
    }
    v
}

/// Düzeni kurar. `apps`: ana sayfaya konacak uygulamalar (sevilme sırasıyla).
pub fn build(k: usize, apps: &[String], cols: i32, uid: &mut u32) -> Vec<Tile> {
    let mut out = vec![];
    let mut shift = 0;
    let mut put = |id: String, c: i32, r: i32, w: u8, h: u8| {
        *uid += 1;
        let mut t = Tile::new(*uid, What::App(id), Size(w, h));
        (t.col, t.row) = (c, r);
        out.push(t);
    };
    for &(id, c, r, w, h) in plan(k) {
        if id == "*" {
            let n = apps.len().min(match k {
                6 => 16,
                1 => 4,
                _ => 10,
            });
            for (a, q) in apps.iter().zip(shelf(n, matches!(k, 1 | 6))) {
                put(a.clone(), q.0, r + q.1, q.2, q.3);
                shift = shift.max(q.1 + q.3 as i32);
            }
            continue;
        }
        let id = match id.split_once(':') {
            Some(("r", x)) => format!("{ROLE}{x}"),
            Some((_, x)) => format!("{PREFIX}{x}"),
            None if id == "s" => crate::mini::SHOP.into(),
            None => KARO_ID.into(),
        };
        put(id, c, r + shift, w, h);
    }
    widen(&mut out, cols);
    out
}

/// Dört sütunluk düzeni 6 ya da 8 sütuna yayar.
fn widen(t: &mut [Tile], cols: i32) {
    if cols == 8 {
        // İkiye bölünüp yan yana konur; bölme çizgisi hiçbir kutuyu kesmez.
        let all = grid::rows(t);
        let clean = |r: i32| !t.iter().any(|x| x.row < r && x.bottom() > r);
        let cut = (1..=all).filter(|r| clean(*r)).min_by_key(|r| (r * 2 - all).abs() * 2 + (r * 2 < all) as i32).unwrap_or(all);
        for x in t.iter_mut().filter(|x| x.row >= cut) {
            (x.col, x.row) = (x.col + 4, x.row - cut);
        }
    } else if cols != 4 {
        grid::pack(t, cols);
    }
    if cols != 4 {
        grid::stretch(t, cols);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_have_no_holes() {
        for k in 0..COUNT {
            for n in 0..14 {
                let apps: Vec<String> = (0..n).map(|i| format!("a{i}")).collect();
                let t = build(k, &apps, 4, &mut 0);
                assert_eq!(grid::holes(&t, 4), 0, "düzen {k}, {n} uygulama");
                assert!(t.iter().all(|x| x.col >= 0 && x.col + x.size.0 as i32 <= 4));
                for cols in [6, 8] {
                    let t = build(k, &apps, cols, &mut 0);
                    let area = grid::rows(&t) * cols;
                    assert!(grid::holes(&t, cols) * 100 <= (area * 12).max(800), "düzen {k}, {n} uygulama, {cols} sütun: {} boş / {area}", grid::holes(&t, cols));
                }
            }
        }
    }
    #[test]
    fn every_widget_in_plans_exists() {
        for k in 0..COUNT {
            for c in plan(k).iter().filter_map(|c| c.0.strip_prefix("w:")) {
                assert!(crate::widgets::W::parse(&format!("{PREFIX}{c}")).is_some(), "{c}");
            }
            for c in plan(k).iter().filter_map(|c| c.0.strip_prefix("r:")) {
                assert!(crate::kinds::role(&format!("{ROLE}{c}")).is_some(), "{c}");
            }
        }
    }
}
