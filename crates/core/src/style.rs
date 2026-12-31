//! Renk düzenleri, kendi temaların ve yedek.
use crate::app::{Action, App};
use crate::canvas::{Color, WHITE};
use crate::grid::{self, Tile};
use crate::settings::Settings;
use crate::tr::l;

/// Kutucukların sırayla aldığı renkler. Hepsi beyaz yazıyı okutacak koyuluktadır.
pub const PALETTES: [(&str, &str, [u32; 5]); 8] = [
    ("Gün batımı", "Sunset", [0xb8324f, 0xc9502b, 0xb06a12, 0x8f2f6b, 0x5a2d82]),
    ("Deniz", "Ocean", [0x0f5e9c, 0x127c9e, 0x128074, 0x1b4b82, 0x2a6fbf]),
    ("Şeker", "Candy", [0xc83f74, 0x7d55c7, 0x2a80bb, 0x1c8573, 0xc0621f]),
    ("Orman", "Forest", [0x2d7d46, 0x5f7d1c, 0x1d6b5d, 0x8a6a1f, 0x3d5a34]),
    ("Mor gece", "Violet night", [0x4a3aa0, 0x7a35a8, 0x2f4a9c, 0xa0357f, 0x35307a]),
    ("Kahve", "Coffee", [0x6d4c3a, 0x8c6239, 0x4f4038, 0x846840, 0x5e5048]),
    ("Retro", "Retro", [0xb83a2c, 0xad6f0c, 0x1e7d45, 0x2471a3, 0x7d3c98]),
    ("Taş", "Slate", [0x4a5560, 0x5f6b76, 0x39424b, 0x69757f, 0x525f5a]),
];

/// `palette` ayarı 0 ise tek renk
pub fn palette(c: &Settings) -> Option<[Color; 5]> {
    PALETTES.get((c.palette as usize).checked_sub(1)?).map(|p| p.2.map(Color::hex))
}
/// Vurgu renginin komşusu: renk çemberinde biraz ötesi
fn near(c: Color) -> Color {
    let (h, _) = crate::extra::hue_of([c.0, c.1, c.2]);
    Color::hsl((h + 0.10).fract(), 0.58, 0.36)
}

/// Kutucuğun iki rengi: kendisi ve geçişteki eşi
pub fn tile(a: &App, x: &Tile, acc: Color) -> (Color, Color) {
    let Some(p) = palette(&a.cfg) else { return (acc, near(acc)) };
    if a.cfg.spread == 1 {
        // Yukarıdan aşağıya akar; beş renk on altı satırda bir döner.
        let at = |row: i32| {
            let f = (row.max(0) as f32 / 3.2).rem_euclid(5.0);
            p[f as usize % 5].mix(p[(f as usize + 1) % 5], f.fract())
        };
        return (at(x.row), at(x.row + x.size.1.max(1) as i32));
    }
    let k = (x.col.max(0) + 2 * x.row.max(0)) as usize % 5;
    (p[k], p[(k + 1) % 5])
}
/// "Renk geçişi" arka planının köşeleri
pub fn corners(a: &App, acc: Color) -> [Color; 4] {
    match palette(&a.cfg) {
        Some(p) => [p[0], p[1], p[3], p[4]],
        None => [acc, near(acc), near(acc), acc.mix(WHITE, 0.08)],
    }
}

/// Bir temaya giren ayarlar; ana sayfanın dizilişine dokunmaz.
const LOOK: [&str; 32] = [
    "dark", "accent", "hue", "tone", "daily", "bg", "fx", "fx_many", "fx_front", "opacity", "shape", "shine", "cut", "icon", "labels", "bold",
    "outline", "mono", "ground", "plate", "glyphs", "align", "flip", "palette", "spread", "blend", "dim", "nav_style", "nav_mark", "name_size", "auto", "tap_fx",
];
pub const SLOTS: usize = 3;
const HEAD: &str = "WINKAROID-YEDEK 1";
/// Yedeğe giren dosyalar. API anahtarları, sohbet ve kullanım kaydı bilerek yoktur.
const FILES: [&str; 6] = ["ayarlar", "duzen", "gruplar", "sehir", "akis", "temalar"];

fn look(c: &Settings) -> String {
    c.save().lines().filter(|x| x.split_once('=').is_some_and(|(k, _)| LOOK.contains(&k))).collect::<Vec<_>>().join(";")
}
/// Temayı şimdiki ayarların üstüne koyar.
pub fn dress(now: &Settings, theme: &str) -> Settings {
    // Sonda gelen satır öncekini ezer.
    Settings::load(&format!("{}{}", now.save(), theme.replace(';', "\n")))
}

impl App {
    pub(crate) fn restore_themes(&mut self, s: &str) {
        for x in s.lines() {
            if let Some((i, v)) = x.split_once('\t') {
                if let Some(m) = i.parse::<usize>().ok().and_then(|i| self.mine.get_mut(i)) {
                    *m = Some(v.into());
                }
            }
        }
    }
    fn themes(&self) -> String {
        self.mine.iter().enumerate().filter_map(|(i, x)| Some(format!("{i}\t{}\n", x.as_ref()?))).collect()
    }
    /// Boş yuvaya dokununca şimdiki görünüm saklanır, dolu yuvaya dokununca uygulanır.
    pub(crate) fn mine(&mut self, i: usize, save: bool) {
        let now = look(&self.cfg);
        let Some(m) = self.mine.get_mut(i) else { return };
        match m.as_ref().filter(|_| !save) {
            Some(v) => {
                self.cfg = dress(&self.cfg, v);
                self.bars();
                self.rebuild();
            }
            None => {
                *m = Some(now);
                self.say(l("Tema saklandı", "Theme saved").into());
                self.actions.push(Action::Save("temalar", self.themes()));
            }
        }
    }
    pub(crate) fn backup(&self) -> String {
        let mut s = format!("{HEAD}\n");
        for f in FILES {
            let body = match f {
                "ayarlar" => self.cfg.save(),
                "duzen" => grid::save(&self.tiles),
                "gruplar" => self.apps_text(),
                "sehir" => self.city.as_ref().map(|c| format!("{}\t{}\t{}", c.0, c.1, c.2)).unwrap_or_default(),
                "akis" => self.feed_text(),
                _ => self.themes(),
            };
            s += &format!("@{f}\n{}\n", body.trim_end_matches('\n'));
        }
        s
    }
    /// Yedeği geri yükler; metin yedek değilse hiçbir şey değişmez.
    pub(crate) fn unpack(&mut self, s: &str) -> bool {
        let s = s.replace('\r', "");
        let Some(body) = s.trim_start_matches(['\u{feff}', '\n', ' ']).strip_prefix(HEAD) else { return false };
        let part = |n: &str| -> Option<String> {
            let mut on = false;
            let v: Vec<&str> = body
                .lines()
                .filter(|x| {
                    if let Some(f) = x.strip_prefix('@').filter(|f| FILES.contains(f)) {
                        on = f == n;
                        return false;
                    }
                    on
                })
                .collect();
            (!v.is_empty()).then(|| v.join("\n"))
        };
        let cfg = Settings::load(&part("ayarlar").unwrap_or_default());
        let mut uid = self.new_uid();
        let Some(tiles) = part("duzen").and_then(|d| grid::load(&d, &mut uid, cfg.cols())).filter(|t| !t.is_empty()) else { return false };
        self.undo = Some(grid::save(&self.tiles));
        (self.cfg, self.tiles, self.uid) = (cfg, tiles, uid);
        self.folder = None;
        self.mine = Default::default();
        self.restore_themes(&part("temalar").unwrap_or_default());
        self.groups.clear();
        self.hidden.clear();
        self.closed.clear();
        self.roles.clear();
        self.restore_picks(&part("gruplar").unwrap_or_default(), &part("sehir").unwrap_or_default());
        self.restore_feed(&part("akis").unwrap_or_default());
        self.language();
        self.rescale();
        let v = self.apps.clone();
        self.set_apps(v);
        self.tidy();
        self.save();
        self.save_cfg();
        self.save_apps();
        self.save_feed();
        self.actions.push(Action::Save("temalar", self.themes()));
        if let Some(c) = &self.city {
            self.actions.push(Action::Save("sehir", format!("{}\t{}\t{}", c.0, c.1, c.2)));
        }
        self.keep_hosts();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_carry_white_text() {
        for p in PALETTES {
            for c in p.2 {
                assert_eq!(crate::ground::ink(Color::hex(c)), WHITE, "{}", p.1);
            }
        }
    }
    #[test]
    fn theme_keeps_the_rest() {
        let a = Settings { palette: 3, dark: false, bg: 2, grid: 1, ..Settings::default() };
        let b = Settings { grid: 2, hour12: true, ..Settings::default() };
        let c = dress(&b, &look(&a));
        assert!(c.palette == 3 && !c.dark && c.bg == 2 && c.grid == 2 && c.hour12);
        assert!(LOOK.iter().all(|k| a.save().contains(&format!("\n{k}="))));
        assert_eq!(dress(&b, "saçma;palette=99"), b);
    }
}
