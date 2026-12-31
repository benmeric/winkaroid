//! Dil seçimi (Türkçe/İngilizce) ve harf kuralları: sıralama, büyük/küçük harf, arama.
use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    EN.store(on, Ordering::Relaxed);
}
pub fn english() -> bool {
    EN.load(Ordering::Relaxed)
}
/// Arayüz metni: seçili dile göre Türkçesi ya da İngilizcesi.
pub fn l(tr: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { tr }
}

pub fn letters() -> &'static str {
    l("#ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ*", "#ABCDEFGHIJKLMNOPQRSTUVWXYZ*")
}
pub fn day(i: u8) -> &'static str {
    const T: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
    const E: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    l(T[i as usize % 7], E[i as usize % 7])
}
pub fn day_short(i: u8) -> &'static str {
    const T: [&str; 7] = ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"];
    const E: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    l(T[i as usize % 7], E[i as usize % 7])
}
pub fn month(i: u8) -> &'static str {
    const T: [&str; 12] =
        ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    const E: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
    ];
    l(T[i as usize % 12], E[i as usize % 12])
}

pub fn upper(c: char) -> char {
    match c {
        'i' if !english() => 'İ',
        'ı' => 'I',
        _ => c.to_uppercase().next().unwrap_or(c),
    }
}

pub fn lower(c: char) -> char {
    match c {
        'I' if !english() => 'ı',
        'İ' => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Listedeki bölüm harfi: rakamlar `#`, alfabe dışı her şey `*`.
pub fn section(label: &str) -> char {
    let Some(c) = label.chars().find(|c| c.is_alphanumeric()) else { return '*' };
    if c.is_ascii_digit() {
        return '#';
    }
    let mut u = upper(c);
    // İngilizce adlar ("Instagram") I ile, Türkçe adlar İ ile kalır; aksanlılar tabana iner.
    if !letters().contains(u) {
        u = upper(base(c));
    }
    if u != '*' && u != '#' && letters().contains(u) { u } else { '*' }
}

fn base(c: char) -> char {
    match lower(c) {
        'ı' => 'i',
        'ş' => 's',
        'ç' => 'c',
        'ğ' => 'g',
        'ö' | 'ó' | 'ò' | 'ô' | 'õ' => 'o',
        'ü' | 'ú' | 'ù' | 'û' => 'u',
        'â' | 'á' | 'à' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'í' | 'ì' | 'ï' => 'i',
        'ñ' => 'n',
        l => l,
    }
}

/// Aksansız küçük harf: "Şarkı" ile "sarki" aynı sonucu verir.
pub fn fold(s: &str) -> String {
    s.chars().filter(|c| *c != '\u{307}').map(base).collect()
}

pub fn sort_key(label: &str) -> (usize, Vec<u32>) {
    let sec = letters().chars().position(|c| c == section(label)).unwrap_or(99);
    let key = label
        .chars()
        .map(|c| {
            let u = upper(c);
            match letters().chars().position(|l| l == u) {
                Some(p) => 1000 + p as u32,
                None if c.is_ascii_digit() => 100 + c as u32,
                None if c == ' ' => 1,
                None => match letters().chars().position(|l| l == upper(base(c))) {
                    Some(p) => 1000 + p as u32,
                    None => 5000 + c as u32,
                },
            }
        })
        .collect();
    (sec, key)
}

/// Arama puanı: 0 = ad başı, 1 = sözcük başı, 2 = içinde geçiyor.
pub fn match_rank(label: &str, query: &str) -> Option<u8> {
    let (l, q) = (fold(label), fold(query.trim()));
    if q.is_empty() || l.starts_with(&q) {
        return Some(0);
    }
    if l.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
        return Some(1);
    }
    l.contains(&q).then_some(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_is_turkish() {
        let mut v = vec!["Şok", "Saat", "Çiçek", "Cep", "Zil", "İşCep", "Ilık", "1Password", "Öğle", "Ofis", "Ümit", "Uçak"];
        v.sort_by_key(|s| sort_key(s));
        assert_eq!(v, ["1Password", "Cep", "Çiçek", "Ilık", "İşCep", "Ofis", "Öğle", "Saat", "Şok", "Uçak", "Ümit", "Zil"]);
    }
    #[test]
    fn search_ignores_accents() {
        assert_eq!(match_rank("Şarkı Sözleri", "sarki"), Some(0));
        assert_eq!(match_rank("Google Haritalar", "har"), Some(1));
        assert_eq!(match_rank("İşCep", "is"), Some(0));
        assert_eq!(match_rank("Instagram", "ınst"), Some(0));
        assert_eq!(match_rank("WhatsApp", "zz"), None);
    }
}
