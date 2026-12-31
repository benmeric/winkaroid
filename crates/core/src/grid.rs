//! Kutucuk ızgarası: yerleştirme, itme, boş satır kapatma, kaydetme.
use std::fmt::Write;

/// Kutucuk boyu: hücre olarak (en, boy). Her boy serbesttir; adlı olanlar sık kullanılanlardır.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size(pub u8, pub u8);

pub const MAX_H: i32 = 6;

#[allow(non_upper_case_globals)]
impl Size {
    pub const Small: Size = Size(1, 1);
    pub const Medium: Size = Size(2, 2);
    pub const Wide: Size = Size(4, 2);
    pub const Large: Size = Size(4, 4);
    pub const Bar: Size = Size(4, 1);
    /// Düzenleme çubuğundaki hazır boylar
    pub const ALL: [Size; 8] =
        [Size::Small, Size(2, 1), Size::Medium, Size::Bar, Size(3, 2), Size::Wide, Size(2, 4), Size::Large];

    pub fn span(self) -> (i32, i32) {
        (self.0 as i32, self.1 as i32)
    }
    pub fn of(w: i32, h: i32, cols: i32) -> Size {
        Size(w.clamp(1, cols) as u8, h.clamp(1, MAX_H) as u8)
    }
    /// Çizimde kullanılan sınıf: serbest boy en yakın adlı boya benzetilir.
    pub fn class(self) -> Size {
        match (self.0, self.1) {
            (1, 1) => Size::Small,
            (_, 1) => Size::Bar,
            (1, _) => Size::Small,
            (2, _) => Size::Medium,
            (_, 2) => Size::Wide,
            _ => Size::Large,
        }
    }
    fn parse(s: &str) -> Option<Size> {
        Some(match s {
            "S" => Size::Small,
            "M" => Size::Medium,
            "W" => Size::Wide,
            "L" => Size::Large,
            "B" => Size::Bar,
            _ => {
                let (w, h) = s.split_once('x')?;
                let (w, h): (i32, i32) = (w.parse().ok()?, h.parse().ok()?);
                if !(1..=8).contains(&w) || !(1..=MAX_H).contains(&h) {
                    return None;
                }
                Size(w as u8, h as u8)
            }
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    App(String),
    Folder { name: String, kids: Vec<Tile> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub uid: u32,
    pub what: What,
    pub size: Size,
    pub col: i32,
    pub row: i32,
    /// Kutucuğa özel renk (palet sırası)
    pub color: Option<usize>,
    /// Bu kutuya özel görünüm: zemin, yazı rengi, köşe, kalın yazı, dönmesin (0 = genel ayar)
    pub look: [u8; 5],
    /// Kullanıcının verdiği ad (boşsa kendi adı)
    pub name: String,
    /// Widget'ın kendi verisi: not metni, sayaç, geri sayım...
    pub data: String,
    /// Ekrandaki (canlandırılan) konum; `None` ise ilk karede hedefe oturur.
    pub at: Option<(f32, f32)>,
    /// Ekrandaki (canlandırılan) boy, piksel
    pub wh: Option<(f32, f32)>,
    pub flip: f32,
    pub flip_to: f32,
    pub next_flip: f64,
}

impl Tile {
    pub fn new(uid: u32, what: What, size: Size) -> Tile {
        Tile { uid, what, size, col: 0, row: 0, color: None, look: [0; 5], name: String::new(), data: String::new(), at: None, wh: None, flip: 0.0, flip_to: 0.0, next_flip: 0.0 }
    }
    pub fn app(&self) -> Option<&str> {
        match &self.what {
            What::App(a) => Some(a),
            _ => None,
        }
    }
    pub fn kids(&self) -> Option<&Vec<Tile>> {
        match &self.what {
            What::Folder { kids, .. } => Some(kids),
            _ => None,
        }
    }
    fn overlaps(&self, o: &Tile) -> bool {
        let ((w, h), (ow, oh)) = (self.size.span(), o.size.span());
        self.col < o.col + ow && o.col < self.col + w && self.row < o.row + oh && o.row < self.row + h
    }
    pub fn bottom(&self) -> i32 {
        self.row + self.size.span().1
    }
}

pub fn rows(t: &[Tile]) -> i32 {
    t.iter().map(Tile::bottom).max().unwrap_or(0)
}

fn free(t: &[Tile], x: &Tile) -> bool {
    !t.iter().any(|o| o.uid != x.uid && o.overlaps(x))
}

/// `uid` olduğu yerde kalır, çakışanlar çevreyi en az bozacak biçimde yer değiştirir.
/// `was`: kutucuğun önceki yeri (sürüklemede boşalan alan). Sırayla denenir:
/// 1) boşalan alana takas, 2) yakındaki boş hücreler, 3) alttaki satırları blok hâlinde aşağı kaydırma.
/// Üçüncüde bile kutucukların birbirine göre dizilişi korunur.
pub fn arrange(t: &mut [Tile], uid: u32, cols: i32, was: Option<(i32, i32)>) {
    for x in t.iter_mut() {
        x.size.0 = x.size.0.min(cols as u8);
        x.col = x.col.clamp(0, (cols - x.size.span().0).max(0));
        x.row = x.row.max(0);
    }
    let Some(f) = t.iter().find(|x| x.uid == uid).cloned() else { return };
    let hit: Vec<usize> = (0..t.len()).filter(|&i| t[i].uid != uid && t[i].overlaps(&f)).collect();
    if hit.is_empty() {
        return;
    }
    let ids: Vec<u32> = hit.iter().map(|&i| t[i].uid).collect();
    let still: Vec<Tile> = t.iter().filter(|x| !ids.contains(&x.uid)).cloned().collect();
    let (fw, fh) = f.size.span();

    if let Some((c, r)) = was {
        // Takas: çakışanlar aynı dizilişle kutucuğun bıraktığı yere geçer.
        let area = (c, r, (c + fw).min(cols), r + fh);
        let left = hit.iter().map(|&i| t[i].col).min().unwrap_or(0);
        let top = hit.iter().map(|&i| t[i].row).min().unwrap_or(0);
        let right = hit.iter().map(|&i| t[i].col + t[i].size.span().0).max().unwrap_or(0);
        let low = hit.iter().map(|&i| t[i].bottom()).max().unwrap_or(0);
        if right - left <= fw && low - top <= fh {
            for (dc, dr) in [(c + (left - f.col).max(0) - left, r + (top - f.row).max(0) - top), (c - left, r - top)] {
                let moved: Vec<Tile> = hit
                    .iter()
                    .map(|&i| {
                        let mut x = t[i].clone();
                        (x.col, x.row) = (x.col + dc, x.row + dr);
                        x
                    })
                    .collect();
                let fits = moved.iter().all(|x| {
                    let (w, h) = x.size.span();
                    x.col >= area.0 && x.row >= area.1 && x.col + w <= area.2 && x.row + h <= area.3 && free(&still, x)
                });
                if fits {
                    for (k, &i) in hit.iter().enumerate() {
                        (t[i].col, t[i].row) = (moved[k].col, moved[k].row);
                    }
                    return;
                }
            }
        }
    }

    // Yakındaki boşluklar: yalnız bakılan alanda ve hepsi sığarsa
    let mut placed = still.clone();
    let mut near = vec![];
    for &i in &hit {
        let mut best: Option<(i32, i32, i32)> = None;
        for row in (f.row - 2).max(0)..=f.bottom() + 1 {
            for col in 0..=cols - t[i].size.span().0 {
                let mut x = t[i].clone();
                (x.col, x.row) = (col, row);
                let d = (col - t[i].col).abs() * 2 + (row - t[i].row).abs() * 3;
                if best.is_none_or(|b| d < b.0) && free(&placed, &x) {
                    best = Some((d, col, row));
                }
            }
        }
        let Some((d, col, row)) = best.filter(|b| b.0 <= 9) else { break };
        let _ = d;
        let mut x = t[i].clone();
        (x.col, x.row) = (col, row);
        placed.push(x);
        near.push((i, col, row));
    }
    if near.len() == hit.len() {
        for (i, c, r) in near {
            (t[i].col, t[i].row) = (c, r);
        }
        return;
    }

    // Blok hâlinde kaydırma: ilk çakışan satırdan aşağısı birlikte iner. Kutucuğun yanında kalıp
    // çakışmayanlar, altlarındakiler kayınca boşluk açılmayacaksa yerinde bırakılır.
    let from = hit.iter().map(|&i| t[i].row).min().unwrap_or(f.row);
    let down = f.bottom() - from;
    let beside = |x: &Tile| {
        let w = x.size.span().0;
        (x.col + w <= f.col || x.col >= f.col + fw) && x.row >= from && x.bottom() <= f.bottom()
    };
    for x in t.iter_mut().filter(|x| x.uid != uid && x.row >= from) {
        if !beside(x) {
            x.row += down;
        }
    }
    // Satırlara taşan kutucuklar yüzünden kalan çakışma olursa tek tek aşağı alınır.
    let mut order: Vec<usize> = (0..t.len()).filter(|&i| t[i].uid != uid).collect();
    order.sort_by_key(|&i| (t[i].row, t[i].col));
    let mut done = vec![f];
    for i in order {
        while !free(&done, &t[i]) {
            t[i].row += 1;
        }
        done.push(t[i].clone());
    }
}

/// Boşlukları doldurur: okuma sırası korunur, her kutucuk sığdığı ilk yere çekilir.
pub fn pack(t: &mut [Tile], cols: i32) {
    let mut order: Vec<usize> = (0..t.len()).collect();
    order.sort_by_key(|&i| (t[i].row, t[i].col));
    let mut done: Vec<Tile> = vec![];
    for i in order {
        t[i].size.0 = t[i].size.0.min(cols as u8);
        let mut x = t[i].clone();
        'find: for row in 0.. {
            for col in 0..=cols - x.size.span().0 {
                (x.col, x.row) = (col, row);
                if free(&done, &x) {
                    break 'find;
                }
            }
        }
        (t[i].col, t[i].row) = (x.col, x.row);
        done.push(x);
    }
}

/// Sağı ya da altı boş kalan kutucukları boşluğa doğru büyütür.
pub fn stretch(t: &mut [Tile], cols: i32) {
    let low = rows(t);
    for i in 0..t.len() {
        for tall in [false, true] {
            loop {
                let mut x = t[i].clone();
                if tall { x.size.1 += 1 } else { x.size.0 += 1 }
                let (w, h) = x.size.span();
                // Küçük kutu yalnız enine uzar; hiçbir kutu asıl boyunun iki katını geçmez.
                let ok = x.col + w <= cols && x.bottom() <= low && h <= MAX_H && w <= 6 && !(tall && w == 1);
                if !ok || t.iter().any(|o| o.uid != x.uid && o.overlaps(&x)) {
                    break;
                }
                t[i] = x;
            }
        }
    }
}

/// Boş hücre sayısı (son satır dahil)
pub fn holes(t: &[Tile], cols: i32) -> i32 {
    rows(t) * cols - t.iter().map(|x| x.size.span().0 * x.size.span().1).sum::<i32>()
}

/// Tamamen boş satırları kapatır.
pub fn compact(t: &mut [Tile]) {
    let mut r = 0;
    while r < rows(t) {
        if t.iter().any(|x| x.row <= r && r < x.bottom()) {
            r += 1;
        } else {
            for x in t.iter_mut().filter(|x| x.row > r) {
                x.row -= 1;
            }
        }
    }
}

/// Yeni kutucuğu en alttaki ilk boş yere ekler.
pub fn append(t: &mut Vec<Tile>, mut n: Tile, cols: i32) {
    n.size.0 = n.size.0.min(cols as u8);
    let (w, _) = n.size.span();
    let start = (rows(t) - 2).max(0);
    'find: for row in start.. {
        for col in 0..=(cols - w).max(0) {
            (n.col, n.row) = (col, row);
            if !t.iter().any(|x| x.overlaps(&n)) {
                break 'find;
            }
        }
    }
    t.push(n);
}

/// Sütun sayısı değişince kutucukları okuma sırasıyla yeniden dizer.
pub fn reflow(t: &mut Vec<Tile>, cols: i32) {
    let mut old = std::mem::take(t);
    old.sort_by_key(|x| (x.row, x.col));
    for mut n in old {
        if let What::Folder { kids, .. } = &mut n.what {
            reflow(kids, cols);
        }
        n.size.0 = n.size.0.min(cols as u8);
        let (w, _) = n.size.span();
        let floor = (rows(t) - 4).max(0);
        'find: for row in floor.. {
            for col in 0..=(cols - w).max(0) {
                (n.col, n.row) = (col, row);
                if !t.iter().any(|x| x.overlaps(&n)) {
                    break 'find;
                }
            }
        }
        t.push(n);
    }
    compact(t);
}

fn code(z: Size) -> String {
    format!("{}x{}", z.0, z.1)
}

fn tint(s: &mut String, t: &Tile) {
    if let Some(c) = t.color {
        writeln!(s, "C\t{c}").unwrap();
    }
    if t.look != [0; 5] {
        writeln!(s, "L\t{}", t.look.map(|x| x.to_string()).concat()).unwrap();
    }
    for (tag, v) in [("N", &t.name), ("D", &t.data)] {
        if !v.is_empty() {
            writeln!(s, "{tag}\t{}", v.replace(['\n', '\t'], " ")).unwrap();
        }
    }
}

pub fn save(t: &[Tile]) -> String {
    let mut s = String::from("karo 1\n");
    let clean = |x: &str| x.replace(['\n', '\t'], " ");
    for x in t {
        let pos = format!("{}\t{}\t{}", code(x.size), x.col, x.row);
        match &x.what {
            What::App(a) => {
                writeln!(s, "T\t{pos}\t{a}").unwrap();
                tint(&mut s, x);
            }
            What::Folder { name, kids } => {
                writeln!(s, "F\t{pos}\t{}", clean(name)).unwrap();
                tint(&mut s, x);
                for k in kids {
                    if let What::App(a) = &k.what {
                        writeln!(s, "K\t{}\t{}\t{}\t{a}", code(k.size), k.col, k.row).unwrap();
                        tint(&mut s, k);
                    }
                }
            }
        }
    }
    s
}

pub fn load(s: &str, uid: &mut u32, cols: i32) -> Option<Vec<Tile>> {
    let mut out: Vec<Tile> = vec![];
    let mut lines = s.lines();
    if lines.next()? != "karo 1" {
        return None;
    }
    for l in lines {
        if let Some((tag @ ("C" | "L" | "N" | "D"), v)) = l.split_once('\t') {
            // Bir önceki kutucuğun rengi, adı ya da verisi
            let Some(mut t) = out.last_mut() else { continue };
            if t.kids().is_some_and(|k| !k.is_empty()) {
                if let What::Folder { kids, .. } = &mut t.what {
                    t = kids.last_mut().unwrap();
                }
            }
            match tag {
                "C" => t.color = v.parse().ok(),
                "L" => v.bytes().take(5).enumerate().for_each(|(i, b)| t.look[i] = b.wrapping_sub(b'0').min(9)),
                "N" => t.name = v.into(),
                _ => t.data = v.into(),
            }
            continue;
        }
        let f: Vec<&str> = l.splitn(5, '\t').collect();
        let [tag, size, col, row, val] = f[..] else { continue };
        let (Some(size), Ok(col), Ok(row)) = (Size::parse(size), col.parse::<i32>(), row.parse::<i32>()) else { continue };
        *uid += 1;
        let what = if tag == "F" { What::Folder { name: val.into(), kids: vec![] } } else { What::App(val.into()) };
        let size = Size(size.0.min(cols as u8), size.1);
        let mut t = Tile::new(*uid, what, size);
        (t.col, t.row) = (col.clamp(0, (cols - size.span().0).max(0)), row.clamp(0, 10_000));
        let list = match (tag, out.last_mut()) {
            ("K", Some(Tile { what: What::Folder { kids, .. }, .. })) => kids,
            ("K", _) => continue,
            _ => &mut out,
        };
        let clash = list.iter().any(|x| x.overlaps(&t));
        if clash {
            append(list, t, cols);
        } else {
            list.push(t);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(uid: u32, size: Size, col: i32, row: i32) -> Tile {
        let mut t = Tile::new(uid, What::App(format!("a{uid}")), size);
        (t.col, t.row) = (col, row);
        t
    }
    fn valid(v: &[Tile], cols: i32) {
        for (i, a) in v.iter().enumerate() {
            assert!(a.col >= 0 && a.col + a.size.span().0 <= cols);
            for b in &v[i + 1..] {
                assert!(!a.overlaps(b), "{a:?} {b:?}");
            }
        }
    }
    #[test]
    fn random_moves_never_overlap() {
        let mut s = 12345u32;
        let mut r = |n: u32| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s % n
        };
        for cols in [4, 6] {
            let mut v = vec![];
            for i in 0..40 {
                let z = Size::ALL[r(8) as usize];
                append(&mut v, t(i, z, 0, 0), cols);
                valid(&v, cols);
            }
            for _ in 0..3000 {
                let i = r(40) as usize;
                v[i].col = r(6) as i32;
                v[i].row = r(40) as i32;
                if r(4) == 0 {
                    v[i].size = Size(1 + r(cols as u32) as u8, 1 + r(4) as u8);
                }
                let id = v[i].uid;
                let was = v[i].clone();
                arrange(&mut v, id, cols, (r(2) == 0).then_some((was.col, was.row)));
                valid(&v, cols);
                compact(&mut v);
                valid(&v, cols);
            }
            reflow(&mut v, 10 - cols);
            valid(&v, 10 - cols);
            assert_eq!(v.len(), 40);
        }
    }
    fn at(v: &[Tile], uid: u32) -> (i32, i32) {
        let x = v.iter().find(|x| x.uid == uid).unwrap();
        (x.col, x.row)
    }
    #[test]
    fn dropping_on_same_size_swaps() {
        let mut v = vec![t(1, Size::Medium, 0, 0), t(2, Size::Medium, 2, 0), t(3, Size::Wide, 0, 2), t(4, Size::Wide, 0, 4)];
        (v[0].col, v[0].row) = (2, 0);
        arrange(&mut v, 1, 4, Some((0, 0)));
        assert_eq!((at(&v, 2), at(&v, 3)), ((0, 0), (0, 2)));
        // Geniş kutucuk, iki orta boyla yer değiştirir; dizilişleri korunur.
        let mut v = vec![t(1, Size::Wide, 0, 2), t(2, Size::Medium, 0, 0), t(3, Size::Medium, 2, 0), t(4, Size::Bar, 0, 4)];
        v[0].row = 0;
        arrange(&mut v, 1, 4, Some((0, 2)));
        assert_eq!((at(&v, 2), at(&v, 3), at(&v, 4)), ((0, 2), (2, 2), (0, 4)));
    }
    #[test]
    fn growing_keeps_the_rest_in_formation() {
        // 1 büyüyünce alttaki dörtlü sıra ve geniş kutu birlikte iner, birbirine göre aynı kalır.
        let mut v = vec![t(1, Size::Medium, 0, 0), t(2, Size::Medium, 2, 0)];
        v.extend((0..4).map(|i| t(10 + i, Size::Small, i as i32, 2)));
        v.push(t(20, Size::Wide, 0, 3));
        v[0].size = Size::Wide;
        arrange(&mut v, 1, 4, None);
        compact(&mut v);
        assert_eq!(at(&v, 1), (0, 0));
        let r = at(&v, 10).1;
        assert!((0..4).all(|i| at(&v, 10 + i) == (i as i32, r)));
        assert_eq!(at(&v, 20), (0, r + 1));
        assert_eq!(holes(&v, 4), 4, "yalnız büyüyen kadar yer açılmalı");
    }
    #[test]
    fn pack_leaves_no_avoidable_hole() {
        let mut v = vec![t(1, Size::Medium, 0, 3), t(2, Size::Medium, 2, 9), t(3, Size::Wide, 0, 20)];
        pack(&mut v, 4);
        assert_eq!(holes(&v, 4), 0);
    }
    #[test]
    fn save_load() {
        let mut f = t(3, Size::Medium, 2, 0);
        f.what = What::Folder { name: "İş\tler".into(), kids: vec![t(4, Size::Small, 1, 0)] };
        let mut v = vec![t(1, Size::Wide, 0, 2), f];
        v[1].color = Some(7);
        v[0].data = "süt al\u{1f}1ekmek".into();
        v[0].name = "Liste".into();
        if let What::Folder { kids, .. } = &mut v[1].what {
            kids[0].color = Some(3);
        }
        let mut u = 0;
        let w = load(&save(&v), &mut u, 4).unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[1].kids().unwrap()[0].col, 1);
        assert_eq!(w[0].size, Size::Wide);
        assert_eq!((w[0].data.as_str(), w[0].name.as_str(), w[1].name.as_str()), ("süt al\u{1f}1ekmek", "Liste", ""));
        assert_eq!((w[0].color, w[1].color, w[1].kids().unwrap()[0].color), (None, Some(7), Some(3)));
        assert!(load("bozuk", &mut u, 4).is_none());
        assert_eq!(load("karo 1\nT\tM\tx\nK\tS\t0\t0\tz\n", &mut u, 4).unwrap().len(), 0);
    }
}
