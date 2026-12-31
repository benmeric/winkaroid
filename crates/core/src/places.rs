//! İnternet olmadan da bulunabilen şehirler: Türkiye'nin 81 ili ve bazı dünya kentleri.
use crate::tr::match_rank;

const TR: [(&str, f32, f32); 81] = [
    ("Adana", 37.00, 35.32), ("Adıyaman", 37.76, 38.28), ("Afyonkarahisar", 38.76, 30.54), ("Ağrı", 39.72, 43.05), ("Amasya", 40.65, 35.83),
    ("Ankara", 39.93, 32.85), ("Antalya", 36.90, 30.70), ("Artvin", 41.18, 41.82), ("Aydın", 37.85, 27.84), ("Balıkesir", 39.65, 27.89),
    ("Bilecik", 40.14, 29.98), ("Bingöl", 38.88, 40.50), ("Bitlis", 38.40, 42.11), ("Bolu", 40.74, 31.61), ("Burdur", 37.72, 30.29),
    ("Bursa", 40.18, 29.07), ("Çanakkale", 40.15, 26.41), ("Çankırı", 40.60, 33.62), ("Çorum", 40.55, 34.95), ("Denizli", 37.77, 29.09),
    ("Diyarbakır", 37.91, 40.24), ("Edirne", 41.68, 26.56), ("Elazığ", 38.68, 39.23), ("Erzincan", 39.75, 39.49), ("Erzurum", 39.90, 41.27),
    ("Eskişehir", 39.78, 30.52), ("Gaziantep", 37.07, 37.38), ("Giresun", 40.91, 38.39), ("Gümüşhane", 40.46, 39.48), ("Hakkâri", 37.58, 43.74),
    ("Hatay", 36.20, 36.16), ("Isparta", 37.76, 30.56), ("Mersin", 36.80, 34.63), ("İstanbul", 41.01, 28.98), ("İzmir", 38.42, 27.14),
    ("Kars", 40.60, 43.10), ("Kastamonu", 41.38, 33.78), ("Kayseri", 38.73, 35.48), ("Kırklareli", 41.73, 27.22), ("Kırşehir", 39.15, 34.16),
    ("Kocaeli", 40.77, 29.92), ("Konya", 37.87, 32.48), ("Kütahya", 39.42, 29.98), ("Malatya", 38.35, 38.31), ("Manisa", 38.61, 27.43),
    ("Kahramanmaraş", 37.58, 36.93), ("Mardin", 37.31, 40.74), ("Muğla", 37.22, 28.36), ("Muş", 38.73, 41.49), ("Nevşehir", 38.62, 34.71),
    ("Niğde", 37.97, 34.68), ("Ordu", 40.98, 37.88), ("Rize", 41.02, 40.52), ("Sakarya", 40.77, 30.40), ("Samsun", 41.29, 36.33),
    ("Siirt", 37.93, 41.94), ("Sinop", 42.03, 35.15), ("Sivas", 39.75, 37.02), ("Tekirdağ", 40.98, 27.51), ("Tokat", 40.31, 36.55),
    ("Trabzon", 41.00, 39.72), ("Tunceli", 39.11, 39.55), ("Şanlıurfa", 37.16, 38.79), ("Uşak", 38.68, 29.41), ("Van", 38.50, 43.38),
    ("Yozgat", 39.82, 34.81), ("Zonguldak", 41.45, 31.79), ("Aksaray", 38.37, 34.03), ("Bayburt", 40.26, 40.23), ("Karaman", 37.18, 33.22),
    ("Kırıkkale", 39.84, 33.51), ("Batman", 37.88, 41.13), ("Şırnak", 37.52, 42.46), ("Bartın", 41.63, 32.34), ("Ardahan", 41.11, 42.70),
    ("Iğdır", 39.92, 44.04), ("Yalova", 40.65, 29.28), ("Karabük", 41.20, 32.62), ("Kilis", 36.72, 37.12), ("Osmaniye", 37.07, 36.25),
    ("Düzce", 40.84, 31.16),
];
const WORLD: [(&str, f32, f32); 30] = [
    ("Berlin", 52.52, 13.41), ("London", 51.51, -0.13), ("Londra", 51.51, -0.13), ("Paris", 48.86, 2.35), ("Amsterdam", 52.37, 4.90),
    ("Wien", 48.21, 16.37), ("Viyana", 48.21, 16.37), ("Köln", 50.94, 6.96), ("Frankfurt", 50.11, 8.68), ("München", 48.14, 11.58),
    ("Bakü", 40.41, 49.87), ("Lefkoşa", 35.17, 33.36), ("Atina", 37.98, 23.73), ("Roma", 41.90, 12.50), ("Madrid", 40.42, -3.70),
    ("Moskova", 55.76, 37.62), ("Dubai", 25.20, 55.27), ("Tokyo", 35.68, 139.69), ("New York", 40.71, -74.01), ("Los Angeles", 34.05, -118.24),
    ("Chicago", 41.88, -87.63), ("Toronto", 43.65, -79.38), ("Sydney", -33.87, 151.21), ("Brüksel", 50.85, 4.35), ("Stockholm", 59.33, 18.07),
    ("Oslo", 59.91, 10.75), ("Kahire", 30.04, 31.24), ("Doha", 25.29, 51.53), ("Tiflis", 41.72, 44.79), ("Sofya", 42.70, 23.32),
];

pub fn find(q: &str) -> Vec<(String, f64, f64)> {
    let mut v: Vec<_> = TR.iter().chain(&WORLD).filter_map(|c| Some((match_rank(c.0, q)?, c))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().take(6).map(|(_, c)| (c.0.to_string(), c.1 as f64, c.2 as f64)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_without_turkish_letters() {
        assert_eq!(super::find("istanbul")[0].0, "İstanbul");
        assert_eq!(super::find("sanli")[0].0, "Şanlıurfa");
        assert!(super::find("zzzz").is_empty());
    }
}
