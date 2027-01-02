//! Şehirler ve saat dilimleri. Yaz saati kuralları hesaplanır, internet gerekmez.
#[derive(Clone, Copy, PartialEq)]
pub enum Rule {
    None,
    /// Mart ve ekimin son pazarı, 01:00 UTC
    Eu,
    /// Mart'ın ikinci, kasımın ilk pazarı, yerel 02:00
    Us,
    /// Ekim'in ilk, nisanın ilk pazarı (güney yarım küre)
    Au,
    /// Eylülün son, nisanın ilk pazarı
    Nz,
}
use Rule::*;
/// (tr, en, UTC farkı dakika, yaz saati)
pub const CITIES: [(&str, &str, i64, Rule); 52] = [
    ("Abu Dabi", "Abu Dhabi", 240, None), ("Amsterdam", "Amsterdam", 60, Eu), ("Ankara", "Ankara", 180, None), ("Atina", "Athens", 120, Eu), ("Auckland", "Auckland", 720, Nz),
    ("Bağdat", "Baghdad", 180, None), ("Bakü", "Baku", 240, None), ("Bangkok", "Bangkok", 420, None), ("Barselona", "Barcelona", 60, Eu), ("Berlin", "Berlin", 60, Eu),
    ("Bişkek", "Bishkek", 360, None), ("Brüksel", "Brussels", 60, Eu), ("Budapeşte", "Budapest", 60, Eu), ("Buenos Aires", "Buenos Aires", -180, None), ("Cakarta", "Jakarta", 420, None),
    ("Cenevre", "Geneva", 60, Eu), ("Chicago", "Chicago", -360, Us), ("Delhi", "Delhi", 330, None), ("Denver", "Denver", -420, Us), ("Doha", "Doha", 180, None),
    ("Dubai", "Dubai", 240, None), ("Dublin", "Dublin", 0, Eu), ("Helsinki", "Helsinki", 120, Eu), ("Hong Kong", "Hong Kong", 480, None), ("İslamabad", "Islamabad", 300, None),
    ("İstanbul", "Istanbul", 180, None), ("Kabil", "Kabul", 270, None), ("Karakas", "Caracas", -240, None), ("Kopenhag", "Copenhagen", 60, Eu), ("Lizbon", "Lisbon", 0, Eu),
    ("Londra", "London", 0, Eu), ("Los Angeles", "Los Angeles", -480, Us), ("Madrid", "Madrid", 60, Eu), ("Mekke", "Mecca", 180, None), ("Meksiko", "Mexico City", -360, None),
    ("Montreal", "Montreal", -300, Us), ("Moskova", "Moscow", 180, None), ("New York", "New York", -300, Us), ("Oslo", "Oslo", 60, Eu), ("Paris", "Paris", 60, Eu),
    ("Pekin", "Beijing", 480, None), ("Prag", "Prague", 60, Eu), ("Roma", "Rome", 60, Eu), ("São Paulo", "São Paulo", -180, None), ("Seul", "Seoul", 540, None),
    ("Sidney", "Sydney", 600, Au), ("Singapur", "Singapore", 480, None), ("Stockholm", "Stockholm", 60, Eu), ("Taşkent", "Tashkent", 300, None), ("Tokyo", "Tokyo", 540, None),
    ("Toronto", "Toronto", -300, Us), ("Viyana", "Vienna", 60, Eu),
];
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
fn year(day: i64) -> i64 {
    let mut y = 1970 + day / 366;
    while days(y + 1, 1, 1) <= day {
        y += 1;
    }
    y
}
/// Ayın `n`. pazarı; 0: sonuncusu
fn sunday(y: i64, m: i64, n: i64) -> i64 {
    if n == 0 {
        let last = if m == 12 { days(y + 1, 1, 1) } else { days(y, m + 1, 1) } - 1;
        return last - (last + 4).rem_euclid(7);
    }
    let a = days(y, m, 1);
    a + (7 - (a + 4).rem_euclid(7)) % 7 + (n - 1) * 7
}
/// Şehirdeki yerel an: 1970'ten beri dakika
pub fn local(c: usize, epoch_ms: f64) -> i64 {
    let (_, _, off, rule) = CITIES[c];
    let t = (epoch_ms / 60_000.0).floor() as i64;
    let y = year((t + off).div_euclid(1440));
    let at = |d: i64, min: i64| d * 1440 + min;
    let on = match rule {
        None => false,
        Eu => t >= at(sunday(y, 3, 0), 60) && t < at(sunday(y, 10, 0), 60),
        Us => t + off >= at(sunday(y, 3, 2), 120) && t + off < at(sunday(y, 11, 1), 60),
        Au => t + off >= at(sunday(y, 10, 1), 120) || t + off < at(sunday(y, 4, 1), 120),
        Nz => t + off >= at(sunday(y, 9, 0), 120) || t + off < at(sunday(y, 4, 1), 120),
    };
    t + off + on as i64 * 60
}
#[cfg(test)]
mod tests {
    use super::*;
    fn diff(name: &str, y: i64, m: i64, d: i64, h: i64) -> i64 {
        let t = days(y, m, d) * 1440 + h * 60;
        local(CITIES.iter().position(|c| c.1 == name).unwrap(), t as f64 * 60_000.0) - t
    }
    #[test]
    fn summer_time() {
        // 2026: AB 29 Mart - 25 Ekim, ABD 8 Mart - 1 Kasım, Sidney 5 Nisan - 4 Ekim kış, Auckland 5 Nisan - 27 Eylül
        for (n, y, m, d, h, want) in [
            ("London", 2026, 3, 29, 0, 0), ("London", 2026, 3, 29, 1, 60), ("Berlin", 2026, 10, 25, 0, 120), ("Berlin", 2026, 10, 25, 1, 60), ("New York", 2026, 3, 8, 6, -300), ("New York", 2026, 3, 8, 7, -240),
            ("New York", 2026, 11, 1, 5, -240), ("New York", 2026, 11, 1, 6, -300), ("Sydney", 2027, 1, 2, 0, 660), ("Sydney", 2026, 7, 1, 0, 600), ("Auckland", 2027, 1, 2, 0, 780), ("Auckland", 2026, 7, 1, 0, 720),
            ("Istanbul", 2026, 7, 1, 0, 180), ("Delhi", 2026, 1, 1, 0, 330),
            ("Sydney", 2026, 10, 3, 15, 600), ("Sydney", 2026, 10, 3, 16, 660), ("Sydney", 2026, 4, 4, 15, 660), ("Sydney", 2026, 4, 4, 16, 600),
        ] {
            assert_eq!(diff(n, y, m, d, h), want, "{n} {y}-{m}-{d} {h}");
        }
    }
}
