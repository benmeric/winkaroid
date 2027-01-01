//! Kutucuk zeminleri: tema rengi, uygulamanın kendi zemini, beyaz, siyah, soluk ya da akıllı seçim.
use crate::app::App;
use crate::canvas::{Color, WHITE};
use crate::kinds::Kind;
use crate::tr::l;

pub const MODES: usize = 6;
/// Tek bir kutucuğa verilen zemin, renk alanında bu sayıdan başlar.
pub const OWN: usize = 100;

pub fn names() -> [&'static str; MODES] {
    [l("Tema rengi", "Theme colour"), l("Kendi rengi", "Its own"), l("Beyaz", "White"), l("Siyah", "Black"), l("Soluk", "Pastel"), l("Akıllı", "Smart")]
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ground {
    /// Köşeler: sol üst, sağ üst, sol alt, sağ alt
    pub c: [Color; 4],
    /// Tek renkli simgelerin boyanacağı renk; yoksa simge kendi renginde kalır
    pub icon: Option<Color>,
}
impl Ground {
    pub fn flat(c: Color) -> Ground {
        Ground { c: [c; 4], icon: None }
    }
    pub fn mean(&self) -> Color {
        self.c[0].mix(self.c[1], 0.5).mix(self.c[2].mix(self.c[3], 0.5), 0.5)
    }
    /// Üstüne yazılacak yazının rengi
    pub fn ink(&self) -> Color {
        ink(self.mean())
    }
}

pub fn ink(c: Color) -> Color {
    if c.luma() > 0.66 { Color::hex(0x1a1a1a) } else { WHITE }
}

/// WinKaroid simgesiyle gösterilen temel uygulamaların renkleri
pub fn brand(k: Kind) -> Option<Color> {
    use Kind::*;
    Some(Color::hex(match k {
        Phone => 0x2a9356,
        Sms => 0x1c7fc4,
        Contacts => 0xd06a22,
        Camera => 0x46525e,
        Gallery => 0x8748ad,
        Browser => 0x1d74c8,
        Settings => 0x5a6773,
        Calendar => 0xc53d2d,
        Clock => 0x2f4266,
        Calc => 0xcb6a18,
        Files => 0xb98414,
        Notes => 0xb58f12,
        Recorder => 0xb43048,
        Radio => 0x764bc0,
        Security => 0x259484,
        Music => 0xbd3673,
        Mail => 0x275fb4,
        _ => return None,
    }))
}

/// Beyaz zeminde okunacak kadar koyu, siyah zeminde okunacak kadar açık ton
fn dark(c: Color) -> Color {
    let l = c.luma();
    if l > 0.62 { c.mix(Color::hex(0x101010), (l - 0.62) * 1.6) } else { c }
}
fn light(c: Color) -> Color {
    let l = c.luma();
    if l < 0.42 { c.mix(WHITE, (0.42 - l) * 1.1) } else { c }
}

/// `mode`: `names` sırası
pub fn of(a: &App, id: &str, mode: usize, acc: Color) -> Ground {
    let id = a.real(id);
    let theme = Ground { c: [acc; 4], icon: Some(ink(acc)) };
    let glyph = a.glyph(id).is_some();
    let icon = a.icons.get(id).filter(|_| !glyph);
    let tone = icon.map(|i| i.tone).or(brand(a.kind(id))).or(a.mini_card(id).map(|c| c.color)).unwrap_or(acc);
    let own = match icon {
        Some(i) => match (i.grad, i.color) {
            (Some(g), _) => Ground { c: g, icon: None },
            (_, Some(c)) => Ground::flat(c),
            _ => Ground::flat(WHITE),
        },
        None => Ground { icon: Some(ink(tone)), ..Ground::flat(tone) },
    };
    let white = Ground { c: [WHITE; 4], icon: Some(dark(tone)) };
    match mode {
        1 => own,
        2 => white,
        3 => Ground { c: [Color::hex(0x151515); 4], icon: Some(light(tone)) },
        4 => Ground { c: [WHITE.mix(tone, 0.24); 4], icon: Some(dark(tone).mix(Color::hex(0), 0.12)) },
        5 => match icon {
            None => theme,
            // Geçişli zemin (ör. Instagram) olduğu gibi kalır.
            Some(i) if i.grad.is_some() => own,
            // Siyah zeminli simge siyah kalır.
            Some(i) if !i.full && i.color.is_some_and(|c| c.luma() < 0.2) => own,
            // Tek renk şekil: renkli şekil, beyaz zemin (ör. WhatsApp).
            Some(i) if i.mono || i.full => white,
            Some(_) => own,
        },
        _ => theme,
    }
}
