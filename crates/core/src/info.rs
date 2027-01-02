//! 3.2'nin bilgi kutuları: namaz vakitleri, özel günler, ücretsiz oyunlar, fırsatlar, kripto,
//! YouTube kanalı, son deprem ve manşetler. Vakitler telefonda hesaplanır; diğerleri doğrudan kaynağından alınır.
use super::*;
use crate::app::{Action, Req, NET_QUAKE};
use crate::feed::{plain, when};
use crate::weather::Json;
use std::collections::HashMap;

pub const NET_GAMES: u8 = 6;
pub const NET_STEAM_FREE: u8 = 7;
pub const NET_DEALS: u8 = 8;
pub const NET_COINS: u8 = 9;
pub const NET_TUBE: u8 = 10;
pub const NET_TUBE_FEED: u8 = 11;
pub const NET_TUBE_FIND: u8 = 12;
pub const NET_AIR: u8 = 13;
pub const NET_GOLD: u8 = 14;
pub const NET_DAY: u8 = 15;
pub const NET_TREND: u8 = 16;
pub const NET_SILVER: u8 = 17;

// ---- namaz vakitleri --------------------------------------------------------------------

/// İmsak, güneş, öğle, ikindi, akşam, yatsı (günün dakikası). Diyanet'in açıları (18° / 17°)
/// ve temkin payları kullanılır.
pub fn prayer(day: i64, lat: f64, lon: f64, offset: i32) -> [i32; 6] {
    let d = day as f64 - 10_957.5 + 0.5 - lon / 360.0;
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let q = 280.459 + 0.985_647_36 * d;
    let el = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * d).to_radians();
    let ra = (e.cos() * el.sin()).atan2(el.cos()).to_degrees() / 15.0;
    let dec = (e.sin() * el.sin()).asin();
    let eq = (q / 15.0 - ra + 12.0).rem_euclid(24.0) - 12.0;
    let noon = 12.0 + offset as f64 / 3600.0 - lon / 15.0 - eq;
    let la = lat.to_radians();
    // Güneşin ufkun `a` derece altında olduğu an ile öğle arasındaki saat
    let arc = |a: f64| {
        let x = (-a.to_radians().sin() - la.sin() * dec.sin()) / (la.cos() * dec.cos());
        (x.abs() <= 1.0).then(|| x.acos().to_degrees() / 15.0)
    };
    let rise = arc(0.833).unwrap_or(6.0);
    let night = 24.0 - 2.0 * rise;
    let asr = arc(-(1.0 / (1.0 + (la - dec).abs().tan())).atan().to_degrees()).unwrap_or(rise / 2.0);
    // Kutba yakın yerlerde alacakaranlık bitmeyebilir: gecenin yedide biri alınır.
    let dawn = arc(18.0).unwrap_or(rise + night / 7.0);
    let dusk = arc(17.0).unwrap_or(rise + night / 7.0);
    let m = |h: f64, plus: f64| (h * 60.0 + plus).round() as i32;
    [m(noon - dawn, 0.0), m(noon - rise, -7.0), m(noon, 5.0), m(noon + asr, 4.0), m(noon + rise, 7.0), m(noon + dusk, 0.0)]
}

pub fn prayer_names() -> [&'static str; 6] {
    [l("İmsak", "Fajr"), l("Güneş", "Sunrise"), l("Öğle", "Dhuhr"), l("İkindi", "Asr"), l("Akşam", "Maghrib"), l("Yatsı", "Isha")]
}

pub struct Next {
    pub times: [i32; 6],
    pub k: usize,
    /// Kalan saniye ve iki vakit arasının ne kadarı geçti
    pub left: i32,
    pub part: f32,
}
pub fn next_prayer(a: &App) -> Option<Next> {
    let (_, lat, lon) = a.city.as_ref()?;
    let (day, off) = (a.today(), a.clock.offset);
    let now = a.clock.hour as i32 * 3600 + a.clock.min as i32 * 60 + a.clock.sec as i32;
    let times = prayer(day, *lat, *lon, off);
    let k = times.iter().position(|t| t * 60 > now);
    let (k, at, from, times) = match k {
        Some(0) => (0, times[0] * 60, (prayer(day - 1, *lat, *lon, off)[5] - 1440) * 60, times),
        Some(k) => (k, times[k] * 60, times[k - 1] * 60, times),
        // Yatsıdan sonra yarının vakitleri
        None => {
            let t = prayer(day + 1, *lat, *lon, off);
            (0, (t[0] + 1440) * 60, times[5] * 60, t)
        }
    };
    Some(Next { times, k, left: at - now, part: (now - from) as f32 / (at - from).max(1) as f32 })
}
/// Diyanet takvimi: 2027 Ramazanı 8 Şubat - 8 Mart
fn fasting(day: i64) -> bool {
    (wx::days_from(2027, 2, 8)..wx::days_from(2027, 3, 9)).contains(&day)
}
fn until(a: &App, k: usize) -> &'static str {
    let f = fasting(a.today());
    match k {
        0 if f => l("sahurun bitmesine kalan", "until fasting starts"),
        4 if f => l("iftara kalan", "until iftar"),
        0 => l("imsaka kalan", "until Fajr"),
        1 => l("güneşin doğmasına kalan", "until sunrise"),
        2 => l("öğle ezanına kalan", "until Dhuhr"),
        3 => l("ikindi ezanına kalan", "until Asr"),
        4 => l("akşam ezanına kalan", "until Maghrib"),
        _ => l("yatsı ezanına kalan", "until Isha"),
    }
}
fn hms(s: i32) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn hour_min(s: i32) -> String {
    let m = (s + 59) / 60;
    if m >= 60 { format!("{} {} {} {}", m / 60, l("sa", "h"), m % 60, l("dk", "min")) } else { format!("{m} {}", l("dk", "min")) }
}

// ---- özel günler ------------------------------------------------------------------------

/// Diyanet'in 2027 takvimi
const HOLY: [(i64, i64, i64, &str, &str); 10] = [
    (2027, 1, 4, "Miraç Kandili", "Miraj night"), (2027, 1, 22, "Berat Kandili", "Berat night"), (2027, 2, 8, "Ramazan başlıyor", "Ramadan starts"),
    (2027, 3, 5, "Kadir Gecesi", "Night of Power"), (2027, 3, 9, "Ramazan Bayramı", "Eid al-Fitr"), (2027, 5, 16, "Kurban Bayramı", "Eid al-Adha"),
    (2027, 6, 6, "Hicri yılbaşı", "Islamic new year"), (2027, 8, 13, "Mevlid Kandili", "Mawlid"), (2027, 12, 2, "Regaip Kandili", "Regaip night"),
    (2027, 12, 24, "Miraç Kandili", "Miraj night"),
];
const FIXED: [(i64, i64, &str, &str); 11] = [
    (1, 1, "Yılbaşı", "New Year"), (2, 14, "Sevgililer Günü", "Valentine's Day"), (3, 8, "Kadınlar Günü", "Women's Day"), (4, 23, "23 Nisan", "Children's Day (TR)"),
    (5, 1, "1 Mayıs", "May Day"), (5, 19, "19 Mayıs", "Youth Day (TR)"), (7, 15, "15 Temmuz", "15 July (TR)"), (8, 30, "30 Ağustos Zafer Bayramı", "Victory Day (TR)"),
    (10, 29, "29 Ekim Cumhuriyet Bayramı", "Republic Day (TR)"), (11, 10, "10 Kasım Atatürk'ü Anma", "Atatürk Memorial Day"), (11, 24, "Öğretmenler Günü", "Teachers' Day (TR)"),
];
/// Yaklaşan günler: (gün, ad), yakından uzağa
pub fn days_ahead(today: i64) -> Vec<(i64, &'static str)> {
    let y0 = wx::civil(today).0;
    let mut v: Vec<(i64, &str)> = HOLY.iter().map(|x| (wx::days_from(x.0, x.1, x.2), l(x.3, x.4))).collect();
    for y in y0..=y0 + 1 {
        v.extend(FIXED.iter().map(|x| (wx::days_from(y, x.0, x.1), l(x.2, x.3))));
        // Ayın n. pazarı
        let sunday = |m: i64, n: i64| {
            let d = wx::days_from(y, m, 1);
            d + (7 - wx::weekday(d) as i64) % 7 + 7 * (n - 1)
        };
        v.push((sunday(5, 2), l("Anneler Günü", "Mother's Day")));
        v.push((sunday(6, 3), l("Babalar Günü", "Father's Day")));
    }
    v.retain(|x| x.0 >= today);
    v.sort_by_key(|x| x.0);
    v
}
pub(super) fn in_days(n: i64) -> String {
    match n {
        0 => l("bugün", "today").into(),
        1 => l("yarın", "tomorrow").into(),
        n => format!("{n} {}", l("gün", "days")),
    }
}

// ---- internetten gelenler ---------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub name: String,
    pub shop: String,
    pub url: String,
    pub image: String,
    /// Bedava olduğu aralık (epoch ms); 0 = bilinmiyor
    pub from: i64,
    pub to: i64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deal {
    pub name: String,
    pub cut: i64,
    pub price: String,
    pub url: String,
    pub image: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tube {
    pub title: String,
    pub subs: String,
    pub videos: String,
    pub channel: String,
    pub last: String,
    pub link: String,
    pub views: i64,
    pub likes: i64,
}

/// Vikipedi'den bir satır: olay (yıl) ya da madde (okunma sayısı)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub year: i64,
    pub text: String,
    pub note: String,
    pub link: String,
    pub image: String,
}

const N: usize = 11;
#[derive(Default)]
pub struct More {
    due: [i64; N],
    tries: [u8; N],
    pub epic: Vec<Game>,
    pub steam: Vec<Game>,
    pub deals: Vec<Deal>,
    /// (ad, dolar, lira, günlük değişim %)
    pub coins: Vec<(String, f64, f64, f64)>,
    pub tubes: HashMap<String, Tube>,
    /// Sorulan kanal
    asked: String,
    pub quakes: i64,
    /// Hava kalitesi: (Avrupa endeksi, PM2.5, PM10)
    pub air: Option<(f64, f64, f64)>,
    /// Onsun dolar fiyatı
    pub gold: Option<f64>,
    pub silver: Option<f64>,
    pub day: Vec<Page>,
    /// `day` hangi güne ait
    pub day_of: i64,
    pub trend: Vec<Page>,
}

pub fn epic(s: &str) -> Option<Vec<Game>> {
    let j = Json::parse(s)?;
    let list = j.get("data")?.get("Catalog")?.get("searchStore")?.get("elements")?.list();
    let mut v = vec![];
    for x in list {
        let Some(p) = x.get("promotions") else { continue };
        let free = ["promotionalOffers", "upcomingPromotionalOffers"]
            .iter()
            .filter_map(|k| p.get(k))
            .flat_map(|g| g.list())
            .filter_map(|g| g.get("promotionalOffers"))
            .flat_map(|g| g.list())
            .find(|o| o.get("discountSetting").and_then(|d| d.get("discountPercentage")).and_then(Json::num) == Some(0.0));
        let Some(o) = free else { continue };
        let at = |k: &str| o.get(k).and_then(Json::text).and_then(|t| when(&format!("{}+00:00", t.get(..19)?))).unwrap_or(0);
        let slug = x
            .get("catalogNs").and_then(|c| c.get("mappings")).map(Json::list).unwrap_or(&[])
            .iter().chain(x.get("offerMappings").map(Json::list).unwrap_or(&[]))
            .find_map(|m| m.get("pageSlug").and_then(Json::text))
            .or_else(|| x.get("productSlug").and_then(Json::text).filter(|t| !t.is_empty() && *t != "[]"))
            .map(|t| t.trim_end_matches("/home").to_string());
        let image = x.get("keyImages").map(Json::list).unwrap_or(&[]);
        let pic = |k: &str| image.iter().find(|i| i.get("type").and_then(Json::text) == Some(k)).and_then(|i| i.get("url")?.text());
        v.push(Game {
            name: plain(x.get("title")?.text()?),
            shop: "Epic Games".into(),
            url: slug.map_or("https://store.epicgames.com/tr/free-games".into(), |t| format!("https://store.epicgames.com/tr/p/{t}")),
            image: pic("OfferImageWide").or(pic("DieselStoreFrontWide")).or(pic("Thumbnail")).map_or(String::new(), |u| if u.contains('?') { u.into() } else { format!("{u}?w=640&h=360&resize=1") }),
            from: at("startDate"),
            to: at("endDate"),
        });
    }
    v.sort_by_key(|g| g.from);
    Some(v)
}
pub fn steam_free(s: &str) -> Option<Vec<Game>> {
    let j = Json::parse(s)?;
    Some(j.get("items")?.list().iter().filter_map(|x| {
        let logo = x.get("logo")?.text()?;
        let id: String = logo.split("/apps/").nth(1)?.chars().take_while(char::is_ascii_digit).collect();
        Some(Game { name: plain(x.get("name")?.text()?), shop: "Steam".into(), url: format!("https://store.steampowered.com/app/{id}"), image: logo.into(), from: 0, to: 0 })
    }).collect())
}
pub fn deals(s: &str) -> Option<Vec<Deal>> {
    let j = Json::parse(s)?;
    let mut v: Vec<Deal> = j.get("specials")?.get("items")?.list().iter().filter_map(|x| {
        let price = x.get("final_price")?.num()? / 100.0;
        let cur = x.get("currency").and_then(Json::text).unwrap_or("");
        Some(Deal {
            name: plain(x.get("name")?.text()?),
            cut: x.get("discount_percent")?.num()? as i64,
            price: match cur {
                "USD" => format!("${price:.2}"),
                "EUR" => format!("€{price:.2}"),
                "TRY" => format!("{price:.2} TL"),
                c => format!("{price:.2} {c}"),
            },
            url: format!("https://store.steampowered.com/app/{}", x.get("id")?.num()? as i64),
            image: x.get("header_image").and_then(Json::text).unwrap_or("").into(),
        })
    }).collect();
    let mut seen = std::collections::HashSet::new();
    v.retain(|d| seen.insert(d.url.clone()));
    v.truncate(12);
    Some(v)
}
fn air(s: &str) -> Option<(f64, f64, f64)> {
    let j = Json::parse(s)?;
    let c = j.get("current")?;
    let f = |k: &str| c.get(k).and_then(Json::num);
    Some((f("european_aqi")?, f("pm2_5").unwrap_or(0.0), f("pm10").unwrap_or(0.0)))
}
fn ounce(s: &str) -> Option<f64> {
    Json::parse(s)?.get("price")?.num().filter(|p| *p > 0.0)
}
/// Vikipedi resimleri: yalnız fotoğraflar; bayrak ve arma gibi çizimler kutuyu doldurunca kötü durur.
fn wiki_image(p: &Json) -> String {
    let u = p.get("thumbnail").and_then(|t| t.get("source")).and_then(Json::text).unwrap_or("");
    let low = u.to_lowercase();
    if u.starts_with("https://") && !low.contains(".svg") && (low.contains(".jpg") || low.contains(".jpeg")) { u.into() } else { String::new() }
}
fn wiki_link(p: &Json) -> String {
    let u = p.get("content_urls").and_then(|c| c.get("mobile").or(c.get("desktop"))).and_then(|m| m.get("page")).and_then(Json::text).unwrap_or("");
    if u.starts_with("https://") { u.into() } else { String::new() }
}
pub fn on_this_day(s: &str) -> Option<Vec<Page>> {
    let j = Json::parse(s)?;
    let v: Vec<Page> = j.get("events")?.list().iter().filter_map(|x| {
        let pages = x.get("pages").map(Json::list).unwrap_or(&[]);
        Some(Page {
            year: x.get("year")?.num()? as i64,
            text: plain(x.get("text")?.text()?),
            note: String::new(),
            link: pages.first().map(wiki_link).unwrap_or_default(),
            image: pages.iter().map(wiki_image).find(|u| !u.is_empty()).unwrap_or_default(),
        })
    }).filter(|p| !p.text.is_empty()).take(40).collect();
    (!v.is_empty()).then_some(v)
}
pub fn trends(s: &str) -> Option<Vec<Page>> {
    let j = Json::parse(s)?;
    let v: Vec<Page> = j.get("mostread")?.get("articles")?.list().iter().filter_map(|x| {
        let t = |k: &str| x.get(k).and_then(Json::text).unwrap_or("");
        let name = if t("normalizedtitle").is_empty() { t("title").replace('_', " ") } else { t("normalizedtitle").into() };
        let note = if t("description").is_empty() { t("extract") } else { t("description") };
        Some(Page { year: x.get("views")?.num()? as i64, text: plain(&name), note: plain(note).chars().take(120).collect(), link: wiki_link(x), image: wiki_image(x) })
    }).filter(|p| !p.text.is_empty()).take(12).collect();
    (!v.is_empty()).then_some(v)
}
fn coins(s: &str) -> Option<Vec<(String, f64, f64, f64)>> {
    let j = Json::parse(s)?;
    let v: Vec<_> = [("bitcoin", "Bitcoin"), ("ethereum", "Ethereum"), ("solana", "Solana"), ("ripple", "XRP")]
        .iter()
        .filter_map(|(k, n)| {
            let x = j.get(k)?;
            let f = |k: &str| x.get(k).and_then(Json::num);
            Some((n.to_string(), f("usd")?, f("try").unwrap_or(0.0), f("usd_24h_change").unwrap_or(0.0)))
        })
        .collect();
    (!v.is_empty()).then_some(v)
}
/// "1,49 milyon abone, 43 B video" -> ("1,49 Mn", "43 B"). YouTube yazıyı bazen iki ayrı parçada verir.
fn counts(s: &str) -> Option<(String, String)> {
    let find = |words: &[&str]| {
        words.iter().flat_map(|w| s.match_indices(w)).filter_map(|(i, _)| {
            let from = s[..i].rfind('"')? + 1;
            let t = &s[from..i];
            let ok = t.len() < 40 && t.starts_with(|c: char| c.is_ascii_digit()) && !t.contains(['\\', '{', ':', '$']);
            ok.then(|| (from, t.replace('\u{a0}', " ").trim().to_string()))
        }).min_by_key(|x| x.0)
    };
    let (at, subs) = find(&["abone", "subscriber"])?;
    let label = s[at..].split('"').next()?.replace('\u{a0}', " ");
    let short = |t: &str| {
        let mut o = t.to_string();
        for (a, b) in [("milyon", "Mn"), ("million", "M"), ("milyar", "Mr"), ("bin", "B"), ("thousand", "K")] {
            o = o.replace(a, b);
        }
        o
    };
    let videos = label.split_once(", ").and_then(|x| x.1.split(" video").next()).map(short).or_else(|| find(&["video\"", "videos\""]).map(|x| x.1)).unwrap_or_default();
    Some((short(&subs), videos))
}
/// Kanal sayfası
pub fn tube(s: &str) -> Option<Tube> {
    let meta = |k: &str| {
        let i = s.find(k)?;
        Some(plain(s[i + k.len()..].split('"').next()?))
    };
    let (subs, videos) = counts(s)?;
    Some(Tube {
        title: meta("property=\"og:title\" content=\"").unwrap_or_default(),
        subs,
        videos,
        channel: meta("channel_id=").filter(|c| channel_id(c)).unwrap_or_default(),
        ..Tube::default()
    })
}
/// Arama sonucundaki ilk kanal
pub fn tube_find(s: &str) -> Option<Tube> {
    let mark = "\"channelRenderer\":{";
    let x = s.split(mark).nth(1)?;
    let word = |k: &str| {
        let t = &x[x.find(k)? + k.len()..];
        // Kaçış işaretleri Json okuyucusuyla çözülür.
        let mut esc = false;
        let end = t.char_indices().find(|(_, c)| {
            let stop = *c == '"' && !esc;
            esc = *c == '\\' && !esc;
            stop
        })?.0;
        Json::parse(&format!("[\"{}\"]", &t[..end]))?.list().first()?.text().map(str::to_string)
    };
    let (subs, videos) = counts(x).unwrap_or_default();
    Some(Tube {
        title: word("\"title\":{\"simpleText\":\"")?,
        channel: word("\"channelId\":\"").filter(|c| channel_id(c))?,
        subs,
        videos,
        ..Tube::default()
    })
}
fn channel_id(c: &str) -> bool {
    c.starts_with("UC") && c.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}
/// Kanalın adresi: "@ad" ve "channel/UC..." doğrudan açılır, düz ad aranır.
fn tube_url(h: &str) -> (u8, String) {
    match h.strip_prefix('@') {
        Some(n) => (NET_TUBE, format!("https://www.youtube.com/@{}", crate::ai::encode(n))),
        None if h.starts_with("channel/") => (NET_TUBE, format!("https://www.youtube.com/{h}")),
        None => tube_search(h),
    }
}
fn tube_search(h: &str) -> (u8, String) {
    (NET_TUBE_FIND, format!("https://www.youtube.com/results?search_query={}&sp=EgIQAg%3D%3D", crate::ai::encode(h.trim_start_matches('@'))))
}
/// Son videonun adı, izlenme ve beğenisi
fn tube_feed(s: &str, t: &mut Tube) {
    let Some(e) = s.split("<entry>").nth(1) else { return };
    let cut = |a: &str, b: &str| e.split(a).nth(1).and_then(|x| x.split(b).next()).unwrap_or("");
    t.last = plain(cut("<title>", "</title>"));
    let id = plain(cut("<yt:videoId>", "</yt:videoId>"));
    if id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) && !id.is_empty() {
        t.link = format!("https://www.youtube.com/watch?v={id}");
    }
    t.views = cut("statistics views=\"", "\"").parse().unwrap_or(0);
    t.likes = cut("starRating count=\"", "\"").parse().unwrap_or(0);
}
/// Yazılan ad ya da adres: "youtube.com/@ad" -> "@ad", kanal adresi -> "channel/UC...", düz ad olduğu gibi
pub fn handle(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/');
    if let Some(i) = s.find("/channel/") {
        let id = s[i + 9..].split(['/', '?']).next()?;
        return channel_id(id).then(|| format!("channel/{id}"));
    }
    if let Some(i) = s.find('@') {
        let h = s[i + 1..].split(['/', '?', ' ']).next()?;
        return (!h.is_empty()).then(|| format!("@{h}"));
    }
    let h = s.rsplit('/').next()?.split('?').next()?.replace(['\t', '\n'], " ");
    (!h.trim().is_empty()).then(|| h.trim().to_string())
}
pub fn short(n: i64) -> String {
    let f = |v: f64, u: &str| {
        let t = format!("{v:.1}");
        let t = t.trim_end_matches(".0");
        format!("{} {u}", if tr::english() { t.to_string() } else { t.replace('.', ",") })
    };
    match n {
        1_000_000.. => f(n as f64 / 1e6, l("Mn", "M")),
        10_000.. => f(n as f64 / 1e3, l("B", "K")),
        _ => n.to_string(),
    }
}

impl App {
    fn wants_more(&self) -> [bool; N] {
        let mut w = [false; N];
        for (x, t) in self.all_widgets() {
            match x {
                W::Games => (w[0], w[1]) = (true, true),
                W::Deals => w[2] = true,
                W::Coins => w[3] = true,
                W::Tube => w[4] |= !t.data.is_empty(),
                W::Quake => w[5] = true,
                W::AirQ => w[6] = self.city.is_some(),
                W::Gold => (w[7], w[10]) = (true, true),
                W::OnThisDay => w[8] = true,
                W::Trend => w[9] = true,
                _ => {}
            }
        }
        w
    }
    pub(crate) fn tend_more(&mut self, now: i64) {
        const HOUR: i64 = 3_600_000;
        let want = self.wants_more();
        let need = |k: usize, m: &More| want[k] && now >= m.due[k];
        let mut go = vec![];
        if need(0, &self.live.more) {
            go.push((0, NET_GAMES, "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=tr&country=TR&allowCountries=TR".to_string()));
        }
        if need(1, &self.live.more) {
            go.push((1, NET_STEAM_FREE, "https://store.steampowered.com/search/results/?maxprice=free&specials=1&json=1".into()));
        }
        if need(2, &self.live.more) {
            go.push((2, NET_DEALS, "https://store.steampowered.com/api/featuredcategories?cc=tr&l=turkish".into()));
        }
        if need(3, &self.live.more) {
            go.push((3, NET_COINS, "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum,solana,ripple&vs_currencies=usd,try&include_24hr_change=true".into()));
        }
        if need(4, &self.live.more) {
            // Birden çok kanal varsa sırayla sorulur.
            let all: Vec<String> = self.all_widgets().filter(|x| x.0 == W::Tube && !x.1.data.is_empty()).map(|x| x.1.data.clone()).collect();
            let i = all.iter().position(|h| *h == self.live.more.asked).map_or(0, |i| (i + 1) % all.len());
            self.live.more.asked = all[i].clone();
            let (tag, url) = tube_url(&all[i]);
            go.push((4, tag, url));
        }
        // Gün değişince dünkü liste gösterilmez.
        let today = self.today();
        if want[8] && self.live.more.day_of != today && !self.live.more.day.is_empty() {
            self.live.more.day.clear();
            self.live.more.due[8] = 0;
        }
        let wiki = l("tr", "en");
        if let Some((_, lat, lon)) = self.city.as_ref().filter(|_| need(6, &self.live.more)) {
            go.push((6, NET_AIR, format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={lat:.3}&longitude={lon:.3}&current=european_aqi,pm2_5,pm10&timezone=auto")));
        }
        if need(7, &self.live.more) {
            go.push((7, NET_GOLD, "https://api.gold-api.com/price/XAU".into()));
        }
        if need(10, &self.live.more) {
            go.push((10, NET_SILVER, "https://api.gold-api.com/price/XAG".into()));
        }
        if need(8, &self.live.more) {
            let (_, m, d) = wx::civil(today);
            go.push((8, NET_DAY, format!("https://{wiki}.wikipedia.org/api/rest_v1/feed/onthisday/events/{m:02}/{d:02}")));
        }
        if need(9, &self.live.more) {
            // Okunma listesi bir gün geriden yayımlanır.
            let (y, m, d) = wx::civil(today - 1);
            go.push((9, NET_TREND, format!("https://{wiki}.wikipedia.org/api/rest_v1/feed/featured/{y}/{m:02}/{d:02}")));
        }
        for (k, tag, url) in go {
            // Yanıt hiç gelmezse bir dakika sonra yeniden denenir.
            self.live.more.due[k] = now + HOUR / 60;
            let mut r = Req { tag, url, ..Req::default() };
            if tag == NET_TUBE || tag == NET_TUBE_FIND {
                r.head.push(("Accept-Language".into(), l("tr-TR,tr", "en").into()));
            }
            self.actions.push(Action::Http(r));
        }
        if need(5, &self.live.more) {
            self.live.more.due[5] = now + HOUR / 4;
            self.ask_quakes(now);
        }
    }
    /// Bir sonraki isteğe kalan süre (sn)
    pub(crate) fn more_wait(&self) -> f64 {
        let (w, now) = (self.wants_more(), self.clock.epoch_ms);
        (0..N).filter(|k| w[*k] && self.live.more.due[*k] > now).map(|k| (self.live.more.due[k] - now + 50) as f64 / 1000.0).fold(60.0, f64::min)
    }
    pub(crate) fn retry_more(&mut self) {
        for k in 0..N {
            if std::mem::take(&mut self.live.more.tries[k]) > 0 {
                self.live.more.due[k] = 0;
            }
        }
    }
    /// Dokununca beklemeden yenile
    pub(crate) fn hurry_more(&mut self, k: usize) {
        self.live.more.due[k] = 0;
        self.live.more.tries[k] = 0;
    }
    pub(crate) fn got_more(&mut self, tag: u8, body: Result<String, String>) {
        let now = self.clock.epoch_ms;
        const HOUR: i64 = 3_600_000;
        let m = &mut self.live.more;
        if tag == NET_TUBE_FEED {
            if let (Ok(b), Some(t)) = (&body, m.tubes.get_mut(&m.asked)) {
                tube_feed(b, t);
                self.save_more();
            }
            return;
        }
        // Adres tutmadıysa ya da sayfa okunamadıysa aynı ad YouTube'da aranır.
        if tag == NET_TUBE && m.asked.starts_with('@') && !body.as_ref().is_ok_and(|b| tube(b).is_some()) && !body.as_ref().is_err_and(|e| !e.starts_with("HTTP 4")) {
            let (tag, url) = tube_search(&m.asked);
            m.due[4] = now + HOUR / 60;
            let head = vec![("Accept-Language".into(), l("tr-TR,tr", "en").into())];
            self.actions.push(Action::Http(Req { tag, url, head, ..Req::default() }));
            return;
        }
        let k = match tag {
            NET_TUBE_FIND => 4,
            NET_AIR.. => (tag - 7) as usize,
            _ => (tag - NET_GAMES) as usize,
        };
        let today = (now + self.clock.offset as i64 * 1000).div_euclid(86_400_000);
        let bad = || l("yanıt okunamadı", "unreadable answer").to_string();
        let mut feed = None;
        let got = body.and_then(|b| {
            match tag {
                NET_GAMES => m.epic = epic(&b).ok_or_else(bad)?,
                NET_STEAM_FREE => m.steam = steam_free(&b).ok_or_else(bad)?,
                NET_DEALS => m.deals = deals(&b).ok_or_else(bad)?,
                NET_COINS => m.coins = coins(&b).ok_or_else(bad)?,
                NET_AIR => m.air = Some(air(&b).ok_or_else(bad)?),
                NET_GOLD => m.gold = Some(ounce(&b).ok_or_else(bad)?),
                NET_SILVER => m.silver = Some(ounce(&b).ok_or_else(bad)?),
                NET_DAY => (m.day, m.day_of) = (on_this_day(&b).ok_or_else(bad)?, today),
                NET_TREND => m.trend = trends(&b).ok_or_else(bad)?,
                _ => {
                    let t = if tag == NET_TUBE_FIND { tube_find(&b) } else { tube(&b) };
                    let mut t = t.ok_or_else(|| l("Kanal bulunamadı. Dokunup adını düzelt.", "Channel not found. Tap to fix the name.").to_string())?;
                    if let Some(old) = m.tubes.get(&m.asked) {
                        (t.last, t.link, t.views, t.likes) = (old.last.clone(), old.link.clone(), old.views, old.likes);
                    }
                    if !t.channel.is_empty() {
                        feed = Some(format!("https://www.youtube.com/feeds/videos.xml?channel_id={}", t.channel));
                    }
                    m.tubes.insert(m.asked.clone(), t);
                }
            }
            Ok(())
        });
        match got {
            Ok(()) => {
                m.tries[k] = 0;
                m.due[k] = now + [HOUR * 3, HOUR * 6, HOUR * 3, HOUR / 4, HOUR * 3, 0, HOUR, HOUR / 3, HOUR * 12, HOUR * 6, HOUR / 3][k];
                self.live.err.remove(&tag);
                if k == 4 {
                    self.live.err.remove(&NET_TUBE);
                    self.live.err.remove(&NET_TUBE_FIND);
                }
                if let Some(url) = feed {
                    self.actions.push(Action::Http(Req { tag: NET_TUBE_FEED, url, ..Req::default() }));
                    // Henüz hiç sorulmamış ikinci kanal varsa beklemesin.
                    let more = &self.live.more;
                    if self.all_widgets().any(|x| x.0 == W::Tube && !x.1.data.is_empty() && !more.tubes.contains_key(&x.1.data)) {
                        self.live.more.due[k] = now + 4000;
                    }
                }
                self.save_more();
            }
            Err(e) => {
                let n = m.tries[k];
                m.tries[k] = n.saturating_add(1);
                m.due[k] = now + [10_000, 60_000, 300_000, 1_800_000][(n as usize).min(3)];
                self.live.err.insert(tag, e);
            }
        }
    }
    fn save_more(&mut self) {
        let c = |s: &str| s.replace(['\t', '\n'], " ");
        let m = &self.live.more;
        let mut o = String::new();
        for (k, v) in [("E", &m.epic), ("S", &m.steam)] {
            for g in v {
                o += &format!("{k}\t{}\t{}\t{}\t{}\t{}\t{}\n", c(&g.name), c(&g.shop), c(&g.url), c(&g.image), g.from, g.to);
            }
        }
        for d in &m.deals {
            o += &format!("D\t{}\t{}\t{}\t{}\t{}\n", c(&d.name), d.cut, c(&d.price), c(&d.url), c(&d.image));
        }
        for x in &m.coins {
            o += &format!("C\t{}\t{}\t{}\t{}\n", x.0, x.1, x.2, x.3);
        }
        for (h, t) in &m.tubes {
            o += &format!("T\t{h}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", c(&t.title), c(&t.subs), c(&t.videos), t.channel, c(&t.last), t.link, t.views, t.likes);
        }
        for (k, v) in [("G", &m.day), ("R", &m.trend)] {
            for p in v {
                o += &format!("{k}\t{}\t{}\t{}\t{}\t{}\n", p.year, c(&p.text), c(&p.note), c(&p.link), c(&p.image));
            }
        }
        o += &format!("X\t{}\t{}\t{}\n", m.day_of, m.gold.unwrap_or(0.0), m.silver.unwrap_or(0.0));
        if let Some(x) = m.air {
            o += &format!("H\t{}\t{}\t{}\n", x.0, x.1, x.2);
        }
        self.actions.push(Action::Save("canli", o));
    }
    pub(crate) fn restore_more(&mut self, s: &str) {
        let m = &mut self.live.more;
        let n = |s: &str| s.parse::<i64>().unwrap_or(0);
        let f = |s: &str| s.parse::<f64>().unwrap_or(0.0);
        for x in s.lines() {
            match x.split('\t').collect::<Vec<_>>()[..] {
                [k @ ("E" | "S"), name, shop, url, image, from, to] => {
                    let g = Game { name: name.into(), shop: shop.into(), url: url.into(), image: image.into(), from: n(from), to: n(to) };
                    if k == "E" { m.epic.push(g) } else { m.steam.push(g) }
                }
                ["D", name, cut, price, url, image] => m.deals.push(Deal { name: name.into(), cut: n(cut), price: price.into(), url: url.into(), image: image.into() }),
                ["C", name, a, b, c] => m.coins.push((name.into(), f(a), f(b), f(c))),
                [k @ ("G" | "R"), year, text, note, link, image] => {
                    let p = Page { year: n(year), text: text.into(), note: note.into(), link: link.into(), image: image.into() };
                    if k == "G" { m.day.push(p) } else { m.trend.push(p) }
                }
                ["X", day, gold, silver] => (m.day_of, m.gold, m.silver) = (n(day), Some(f(gold)).filter(|x| *x > 0.0), Some(f(silver)).filter(|x| *x > 0.0)),
                ["H", a, b, c] => m.air = Some((f(a), f(b), f(c))),
                ["T", h, title, subs, videos, channel, last, link, views, likes] => {
                    m.tubes.insert(h.into(), Tube { title: title.into(), subs: subs.into(), videos: videos.into(), channel: channel.into(), last: last.into(), link: link.into(), views: n(views), likes: n(likes) });
                }
                _ => {}
            }
        }
    }
    /// Şu an bedava olanlar, ardından yakında olacaklar
    pub fn games(&self) -> Vec<&Game> {
        let now = self.clock.epoch_ms;
        let m = &self.live.more;
        let open = |g: &&Game| g.from <= now && (g.to == 0 || now < g.to);
        m.epic.iter().filter(open).chain(m.steam.iter()).chain(m.epic.iter().filter(|g| g.from > now)).collect()
    }
    /// Kutunun şu an gösterdiği sıra: dakikada bir ilerler, arka yüz bir sonrakini gösterir.
    pub(crate) fn step(&self, t: &Tile, n: usize) -> usize {
        ((self.clock.epoch_ms / 60_000) as usize * 2 + t.uid as usize * 3 + (t.flip > 0.5) as usize) % n.max(1)
    }
    /// Ekrandaki bilgi kutularının resimleri
    pub(crate) fn more_pictures(&self) -> Vec<String> {
        let mut v = vec![];
        for (w, t) in self.seen() {
            for flip in [0.0, 1.0] {
                let mut x = t.clone();
                x.flip = flip;
                let u = match w {
                    W::Games => self.games().get(self.step(&x, self.games().len())).map(|g| g.image.clone()),
                    W::Deals => self.live.more.deals.get(self.step(&x, self.live.more.deals.len())).map(|g| g.image.clone()),
                    W::Headline => self.live.news.get(self.step(&x, self.live.news.len().min(20))).map(|g| g.image.clone()),
                    W::OnThisDay => self.live.more.day.get(self.step(&x, self.live.more.day.len())).map(|g| g.image.clone()),
                    W::Trend => self.live.more.trend.get(self.step(&x, self.live.more.trend.len())).map(|g| g.image.clone()),
                    _ => None,
                };
                v.extend(u.filter(|u| u.starts_with("https://")));
            }
        }
        v
    }
    pub(crate) fn more_tap(&mut self, w: W, t: &Tile) {
        match w {
            W::Prayer | W::PrayerLeft if self.city.is_none() => self.need_city(),
            W::Prayer | W::PrayerLeft | W::Special => self.open(crate::app::Page::Tile(t.uid)),
            W::Games => match self.games().get(self.step(t, self.games().len())).map(|g| g.url.clone()) {
                Some(u) => self.web(u),
                None => (0..2).for_each(|k| self.hurry_more(k)),
            },
            W::Deals => match self.live.more.deals.get(self.step(t, self.live.more.deals.len())).map(|d| d.url.clone()) {
                Some(u) => self.web(u),
                None => self.hurry_more(2),
            },
            W::Headline => match self.live.news.get(self.step(t, self.live.news.len().min(20))).map(|n| n.link.clone()) {
                Some(u) => self.web(u),
                None => self.live.news_at = 0,
            },
            W::Coins => self.hurry_more(3),
            W::Gold => [7, 10].into_iter().for_each(|k| self.hurry_more(k)),
            W::AirQ if self.city.is_none() => self.need_city(),
            W::AirQ => {
                self.hurry_more(6);
                self.launch_ours("hava", crate::app::Hit::Tile(t.uid));
            }
            W::OnThisDay | W::Trend => {
                let (v, k) = if w == W::Trend { (&self.live.more.trend, 9) } else { (&self.live.more.day, 8) };
                match v.get(self.step(t, v.len())).map(|p| p.link.clone()).filter(|u| !u.is_empty()) {
                    Some(u) => self.web(u),
                    None => self.hurry_more(k),
                }
            }
            W::Quake => self.hurry_more(5),
            W::Tube => match self.live.more.tubes.get(&t.data).cloned() {
                _ if t.data.is_empty() => self.ask(crate::app::Ask::Tube(t.uid), String::new()),
                Some(x) if !x.link.is_empty() && t.flip > 0.5 => self.web(x.link),
                Some(x) if !x.channel.is_empty() => self.web(format!("https://www.youtube.com/channel/{}", x.channel)),
                Some(_) => self.web(tube_url(&t.data).1),
                None if self.live.err.contains_key(&NET_TUBE) || self.live.err.contains_key(&NET_TUBE_FIND) => self.ask(crate::app::Ask::Tube(t.uid), t.data.clone()),
                None => self.hurry_more(4),
            },
            _ => {}
        }
    }
}

// ---- çizim ------------------------------------------------------------------------------

/// Resmi kutuyu dolduracak biçimde çizer, altını karartır. Resim yoksa kutunun kendi zemini kalır.
fn cover(q: &Q, cv: &mut Canvas, url: &str) -> bool {
    let Some(z) = q.a.live.shots.get(url) else { return false };
    let k = (q.r.w / z.w).max(q.r.h / z.h);
    let (u, v) = ((1.0 - q.r.w / (z.w * k)) / 2.0, (1.0 - q.r.h / (z.h * k)) / 2.0);
    let cut = 14.0 * q.a.s * [0.5, 1.0, 1.7][q.a.cfg.cut.min(2) as usize];
    cv.tile(q.r, cut, WHITE, Some((Tex::News(z.slot), [u, v, 1.0 - u, 1.0 - v])));
    true
}
fn shade(k: f32) -> Color {
    Color(8, 10, 16, (k * 255.0) as u8)
}
pub(super) fn covered(q: &Q, cv: &mut Canvas, url: &str) -> Color {
    if cover(q, cv, url) {
        let (h, n) = (q.r.h * 0.72, 6);
        cv.mesh(Rect::new(q.r.x, q.r.y + q.r.h - h, q.r.w, h), 1, n, |_, y| shade(y.powf(0.7) * 0.82));
        cv.mesh(Rect::new(q.r.x, q.r.y, q.r.w, 44.0 * q.u), 1, 2, |_, y| shade(0.5 * (1.0 - y)));
        WHITE
    } else {
        q.ink
    }
}
pub(super) fn feed_note(q: &Q, tag: u8, wait: &str) -> String {
    q.a.live.err.get(&tag).map_or(wait.to_string(), |e| why(q.a, e))
}

pub(super) fn brief(a: &App, w: W, t: &Tile) -> (char, String, String) {
    let i = w.icon();
    let need = |s: &str| (i, String::new(), s.to_string());
    let m = &a.live.more;
    match w {
        W::Prayer | W::PrayerLeft => match next_prayer(a) {
            Some(n) if w == W::Prayer => (i, hm(a, n.times[n.k] as u32), prayer_names()[n.k].into()),
            Some(n) => (i, hour_min(n.left), until(a, n.k).into()),
            None => need(l("Şehrini seç", "Choose city")),
        },
        W::Special => {
            let d = days_ahead(a.today())[0];
            (i, if d.0 == a.today() { String::new() } else { (d.0 - a.today()).to_string() }, if d.0 == a.today() { d.1.into() } else { format!("{} {}", l("gün sonra", "days to"), d.1) })
        }
        W::Games => match a.games().len() {
            0 => need(w.name()),
            n => (i, n.to_string(), l("ücretsiz oyun", "free games").into()),
        },
        W::Deals => match m.deals.get(a.step(t, m.deals.len())) {
            Some(d) => (i, format!("-{}", percent(d.cut as f32)), d.name.clone()),
            None => need(w.name()),
        },
        W::Coins => match m.coins.first() {
            Some(c) => (i, format!("${}", money(c.1)), c.0.clone()),
            None => need(w.name()),
        },
        W::Tube => match m.tubes.get(&t.data) {
            Some(x) => (i, x.subs.clone(), l("abone", "subscribers").into()),
            None => need(if t.data.is_empty() { l("Kanal ekle", "Add channel") } else { &t.data }),
        },
        W::Quake => match a.live.quakes.first() {
            Some(x) => (i, format!("{:.1}", x.mag), x.place.clone()),
            None => need(w.name()),
        },
        W::Headline => match a.live.news.get(a.step(t, a.live.news.len().min(20))) {
            Some(n) => need(&n.title),
            None => need(w.name()),
        },
        W::Proverb => need(proverb(a)),
        _ => need(w.name()),
    }
}
pub(super) fn money(v: f64) -> String {
    let dec = if v >= 1000.0 { 0 } else { 2 };
    let s = format!("{v:.dec$}");
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let mut o = String::new();
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            o.push(if tr::english() { ',' } else { '.' });
        }
        o.push(c);
    }
    if !b.is_empty() {
        o.push(if tr::english() { '.' } else { ',' });
        o += b;
    }
    o
}

pub(super) fn full(q: &Q, cv: &mut Canvas, w: W) {
    let (a, wd, h) = (q.a, q.w, q.h);
    let m = &a.live.more;
    let wide = wd > 300.0;
    let tall = h > 260.0;
    match w {
        W::Prayer => {
            let Some(n) = next_prayer(a) else { return empty(q, cv, w, l("Dokunup şehrini seç", "Tap to choose your city")) };
            let names = prayer_names();
            let mark = |cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32| {
                let (px, py) = q.p(x, y);
                cv.rect(Rect::new(px, py, w * q.u, h * q.u), q.ink.a(0.26));
            };
            if wide && !tall {
                q.txt(cv, until(a, n.k), 12.0, 27.0, 15.0, false);
                q.txt(cv, &hms(n.left), 10.0, 80.0, 50.0, false);
                let city = a.city.as_ref().map_or("", |c| c.0.split(',').next().unwrap_or(""));
                q.right(cv, city, wd - 12.0, 27.0, 14.0, true);
                q.bar(cv, 12.0, 96.0, wd - 24.0, 4.0, n.part);
                let c = (wd - 12.0) / 6.0;
                for i in 0..6 {
                    let x = 6.0 + i as f32 * c;
                    if i == n.k {
                        mark(cv, x + 1.0, 110.0, c - 2.0, h - 118.0);
                    }
                    q.mid(cv, names[i], x + c / 2.0, h - 42.0, 13.5, i == n.k, c);
                    q.mid(cv, &hm(a, n.times[i] as u32), x + c / 2.0, h - 19.0, 17.5, i == n.k, c);
                }
                return;
            }
            let top = if tall { 104.0 } else { 8.0 };
            if tall {
                q.txt(cv, until(a, n.k), 14.0, 30.0, 17.0, false);
                q.txt(cv, &hms(n.left), 12.0, 82.0, 50.0, false);
            }
            let row = (h - top - 6.0) / 6.0;
            let z = if tall { 21.0 } else { 16.5 };
            for i in 0..6 {
                let y = top + i as f32 * row;
                if i == n.k {
                    mark(cv, 5.0, y, wd - 10.0, row);
                }
                q.txt(cv, names[i], 12.0, y + row / 2.0 + z * 0.36, z, i == n.k);
                q.right(cv, &hm(a, n.times[i] as u32), wd - 12.0, y + row / 2.0 + z * 0.36, z, i == n.k);
            }
        }
        W::PrayerLeft => {
            let Some(n) = next_prayer(a) else { return empty(q, cv, w, l("Dokunup şehrini seç", "Tap to choose your city")) };
            if tall {
                let r = (h - 150.0).min(wd - 60.0) / 2.0;
                q.ring(cv, wd / 2.0, r + 24.0, r, 11.0, n.part);
                q.icon(cv, w.icon(), wd / 2.0, r + 24.0, r * 0.9);
                q.mid(cv, &hms(n.left), wd / 2.0, h - 48.0, 52.0, false, wd - 20.0);
                q.mid(cv, until(a, n.k), wd / 2.0, h - 18.0, 18.0, false, wd - 20.0);
                return;
            }
            if wide {
                let r = (h - 44.0).min(wd * 0.42) / 2.0;
                let x = r + 22.0;
                q.ring(cv, x, h / 2.0, r, 9.0, n.part);
                q.icon(cv, w.icon(), x, h / 2.0, r * 0.9);
                let x = 2.0 * r + 46.0;
                q.txt(cv, &hms(n.left), x, h / 2.0 + 6.0, 42.0, false);
                q.txt(cv, until(a, n.k), x + 2.0, h / 2.0 + 32.0, 16.0, false);
                return;
            }
            q.icon(cv, w.icon(), 26.0, 27.0, 28.0);
            q.right(cv, &hm(a, n.times[n.k] as u32), wd - 12.0, 33.0, 18.0, true);
            q.txt(cv, &hms(n.left), 9.0, 104.0, 44.0, false);
            q.bar(cv, 11.0, 118.0, wd - 22.0, 5.0, n.part);
            q.para(cv, until(a, n.k), 11.0, 148.0, 16.0, 2);
        }
        W::Special => {
            let v = days_ahead(a.today());
            let (d, name) = v[0];
            let n = d - a.today();
            q.icon(cv, w.icon(), wd - 26.0, 27.0, 28.0);
            if n == 0 {
                q.txt(cv, l("Bugün", "Today"), 10.0, 70.0, 40.0, false);
            } else {
                q.txt(cv, &n.to_string(), 8.0, 82.0, 72.0, false);
            }
            q.para(cv, &if n == 0 { name.to_string() } else { format!("{} {}", l("gün sonra", "days to"), name) }, 11.0, 110.0, 17.0, 2);
            let rows = if tall { ((h - 170.0) / 32.0) as usize } else if wide { 4 } else { 0 };
            let (x, y) = if tall { (11.0, 176.0) } else { (wd * 0.5, 66.0) };
            for (i, (d, s)) in v.iter().skip(1).take(rows).enumerate() {
                let (yy, day) = (y + i as f32 * 32.0, wx::civil(*d));
                q.txt(cv, s, x, yy, 14.5, true);
                q.txt(cv, &format!("{} {} · {}", day.2, tr::month(day.1 - 1), in_days(d - a.today())), x, yy + 14.0, 12.5, false);
            }
            if !wide && !tall {
                let day = wx::civil(d);
                q.foot(cv, &format!("{} {}", day.2, tr::month(day.1 - 1)));
            }
        }
        W::Games => {
            let v = a.games();
            let Some(g) = v.get(a.step(q.t, v.len())) else {
                let s = if a.live.err.contains_key(&NET_GAMES) || m.epic.is_empty() { feed_note(q, NET_GAMES, l("Oyunlar alınıyor…", "Getting games…")) } else { l("Şu an ücretsiz oyun yok", "No free games now").into() };
                return empty(q, cv, w, &s);
            };
            let ink = covered(q, cv, &g.image);
            let q = &Q { ink, ..*q };
            let now = a.clock.epoch_ms;
            q.icon(cv, w.icon(), 24.0, 25.0, 25.0);
            q.txt(cv, &g.shop, 44.0, 31.0, 15.0, true);
            let s = if g.from > now {
                let c = wx::civil((g.from + a.clock.offset as i64 * 1000).div_euclid(86_400_000));
                format!("{} {} {}", c.2, tr::month(c.1 - 1), l("günü bedava", "free from"))
            } else if g.to > now {
                format!("{} · {}", l("Şu an bedava", "Free now"), l("kalan ", "left ").to_string() + &span_days(g.to - now))
            } else {
                l("Şu an bedava", "Free now").into()
            };
            let z = if wide || tall { 27.0 } else { 20.0 };
            let n = cv.lines(&g.name, Light, z * q.u, (wd - 22.0) * q.u).min(2);
            q.para(cv, &g.name, 11.0, h - 36.0 - (n as f32 - 1.0) * z * 1.28, z, 2);
            q.txt(cv, &s, 11.0, h - 12.0, 14.0, true);
        }
        W::Deals => {
            let Some(d) = m.deals.get(a.step(q.t, m.deals.len())) else { return empty(q, cv, w, &feed_note(q, NET_DEALS, l("Fırsatlar alınıyor…", "Getting deals…"))) };
            let ink = covered(q, cv, &d.image);
            let q = &Q { ink, ..*q };
            let (px, py) = q.p(10.0, 10.0);
            cv.rect(Rect::new(px, py, 64.0 * q.u, 30.0 * q.u), Color::hex(0x5c8a12));
            Q { ink: WHITE, ..*q }.mid(cv, &format!("-{}", percent(d.cut as f32)), 42.0, 32.0, 19.0, true, 62.0);
            q.right(cv, "Steam", wd - 11.0, 31.0, 14.0, false);
            let z = if wide || tall { 25.0 } else { 19.0 };
            let n = cv.lines(&d.name, Light, z * q.u, (wd - 22.0) * q.u).min(2);
            q.para(cv, &d.name, 11.0, h - 38.0 - (n as f32 - 1.0) * z * 1.28, z, 2);
            q.txt(cv, &d.price, 11.0, h - 12.0, 18.0, true);
        }
        W::Coins => {
            if m.coins.is_empty() {
                return empty(q, cv, w, &feed_note(q, NET_COINS, l("Fiyatlar alınıyor…", "Getting prices…")));
            }
            let n = if tall { 4 } else { 3 };
            let row = (h - 26.0) / n as f32;
            for (i, c) in m.coins.iter().take(n).enumerate() {
                let y = 6.0 + i as f32 * row;
                q.txt(cv, &c.0, 11.0, y + 18.0, 13.5, false);
                q.txt(cv, &format!("${}", money(c.1)), 10.0, y + 42.0, 23.0, false);
                let s = format!("{}{}", if c.3 >= 0.0 { "+" } else { "-" }, if tr::english() { format!("{:.1}%", c.3.abs()) } else { format!("%{:.1}", c.3.abs()).replace('.', ",") });
                q.right(cv, &s, wd - 11.0, y + 18.0, 13.5, true);
                if wide {
                    q.right(cv, &format!("{} TL", money(c.2)), wd - 11.0, y + 41.0, 17.0, false);
                }
            }
            q.txt(cv, "CoinGecko", 11.0, h - 7.0, 10.5, false);
        }
        W::Tube => {
            if q.t.data.is_empty() {
                return empty(q, cv, w, l("Dokunup kanalının adını yaz", "Tap and type your channel name"));
            }
            let Some(x) = m.tubes.get(&q.t.data) else { return empty(q, cv, w, &feed_note(q, if a.live.err.contains_key(&NET_TUBE_FIND) { NET_TUBE_FIND } else { NET_TUBE }, l("Kanal alınıyor…", "Getting channel…"))) };
            let name = if x.title.is_empty() { &q.t.data } else { &x.title };
            q.icon(cv, w.icon(), 25.0, 27.0, 29.0);
            q.txt(cv, name, 47.0, 33.0, 16.0, true);
            if q.t.flip > 0.5 && !x.last.is_empty() {
                q.txt(cv, l("Son video", "Latest video"), 11.0, 60.0, 13.0, false);
                q.para(cv, &x.last, 11.0, 83.0, 17.5, 3);
                let y = h - 14.0;
                q.icon(cv, ic::VISIBILITY, 21.0, y - 5.0, 19.0);
                let k = q.txt(cv, &short(x.views), 34.0, y, 15.0, true);
                if x.likes > 0 {
                    q.icon(cv, ic::FAVORITE, 60.0 + k, y - 5.0, 18.0);
                    q.txt(cv, &short(x.likes), 73.0 + k, y, 15.0, true);
                }
                return;
            }
            let z = if wide || tall { 66.0 } else { 46.0 };
            let none = x.subs.is_empty();
            let subs = if none { "–" } else { &x.subs };
            q.txt(cv, subs, 9.0, 104.0 + if tall { 30.0 } else { 0.0 }, z, false);
            q.txt(cv, if none { l("abone sayısı gizli", "subscribers hidden") } else { l("abone", "subscribers") }, 12.0, 130.0 + if tall { 32.0 } else { 0.0 }, 17.0, false);
            if !x.videos.is_empty() {
                q.foot(cv, &format!("{} {}", x.videos, l("video", "videos")));
            }
        }
        W::Quake => {
            let Some(x) = a.live.quakes.first() else { return empty(q, cv, w, &feed_note(q, NET_QUAKE, l("Yeni deprem yok ya da liste alınıyor", "None, or still loading"))) };
            q.icon(cv, w.icon(), wd - 27.0, 28.0, 30.0);
            q.txt(cv, &format!("{:.1}", x.mag), 9.0, 76.0, 64.0, false);
            q.para(cv, &x.place, 11.0, 104.0, 16.5, 2);
            q.foot(cv, &crate::feed::ago(a.clock.epoch_ms, x.when));
            if tall {
                for (i, x) in a.live.quakes.iter().skip(1).take(((h - 190.0) / 34.0) as usize).enumerate() {
                    let y = 168.0 + i as f32 * 34.0;
                    q.txt(cv, &format!("{:.1}", x.mag), 11.0, y, 19.0, true);
                    q.txt(cv, &x.place, 50.0, y, 15.0, false);
                }
            }
        }
        W::Headline => {
            let n = a.live.news.len().min(20);
            let Some(x) = a.live.news.get(a.step(q.t, n)) else {
                let s = a.live.news_err.clone().unwrap_or(l("Haberler alınıyor…", "Getting news…").into());
                return empty(q, cv, w, &s);
            };
            let ink = covered(q, cv, &x.image);
            let q = &Q { ink, ..*q };
            q.txt(cv, &x.source, 11.0, 27.0, 14.0, true);
            let z = if wide || tall { 21.0 } else { 16.5 };
            let max = ((h - 60.0) / (z * 1.28)) as usize;
            let n = cv.lines(&x.title, Light, z * q.u, (wd - 22.0) * q.u).min(max.max(1));
            q.para(cv, &x.title, 11.0, h - 34.0 - (n as f32 - 1.0) * z * 1.28, z, max.max(1));
            q.txt(cv, &if x.when > 0 { crate::feed::ago(a.clock.epoch_ms, x.when) } else { String::new() }, 11.0, h - 11.0, 12.5, false);
        }
        W::Proverb => {
            q.icon(cv, w.icon(), 26.0, 28.0, 34.0);
            q.para(cv, proverb(a), 11.0, 72.0, if wide || tall { 25.0 } else { 18.5 }, 5);
        }
        _ => {}
    }
}
fn span_days(ms: i64) -> String {
    let h = ms / 3_600_000;
    if h >= 48 { format!("{} {}", h / 24, l("gün", "days")) } else { hour_min((ms / 1000) as i32) }
}

const PROVERBS: [(&str, &str); 24] = [
    ("Damlaya damlaya göl olur.", "Drop by drop, a lake is formed."), ("Sakla samanı, gelir zamanı.", "Keep the straw; its time will come."),
    ("Acele işe şeytan karışır.", "Haste makes waste."), ("Bir elin nesi var, iki elin sesi var.", "Two hands make a sound."),
    ("Ağaç yaşken eğilir.", "A tree bends while it is young."), ("Gülü seven dikenine katlanır.", "Who loves the rose bears its thorns."),
    ("Dost kara günde belli olur.", "A friend shows in dark days."), ("Az veren candan, çok veren maldan.", "Small gifts come from the heart."),
    ("Tatlı dil yılanı deliğinden çıkarır.", "Kind words open iron doors."), ("Bugünün işini yarına bırakma.", "Do not leave today's work for tomorrow."),
    ("Sabreden derviş muradına ermiş.", "Patience reaches its goal."), ("Ne ekersen onu biçersin.", "You reap what you sow."),
    ("Güneş balçıkla sıvanmaz.", "You cannot plaster over the sun."), ("Üzüm üzüme baka baka kararır.", "Grapes darken by looking at each other."),
    ("Denize düşen yılana sarılır.", "The drowning clutch at anything."), ("İşleyen demir ışıldar.", "Iron that works shines."),
    ("Komşu komşunun külüne muhtaçtır.", "Neighbours need even each other's ash."), ("Ayağını yorganına göre uzat.", "Stretch your legs to fit your quilt."),
    ("Söz gümüşse sükût altındır.", "Speech is silver, silence is gold."), ("Bir fincan kahvenin kırk yıl hatırı vardır.", "One cup of coffee is remembered forty years."),
    ("Taşıma suyla değirmen dönmez.", "Carried water turns no mill."), ("Mart kapıdan baktırır, kazma kürek yaktırır.", "March can still bring winter back."),
    ("Bin bilsen de bir bilene danış.", "Know a thousand things, still ask."), ("Akıl yaşta değil baştadır.", "Wisdom is in the head, not the years."),
];
fn proverb(a: &App) -> &'static str {
    let p = PROVERBS[(a.today() * 5).rem_euclid(PROVERBS.len() as i64) as usize];
    l(p.0, p.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(day: (i64, i64, i64), at: (f64, f64), want: [&str; 6]) {
        let t = prayer(wx::days_from(day.0, day.1, day.2), at.0, at.1, 10_800);
        for (k, w) in want.iter().enumerate() {
            let (h, m) = w.split_once(':').unwrap();
            let w = h.parse::<i32>().unwrap() * 60 + m.parse::<i32>().unwrap();
            assert!((t[k] - w).abs() <= 2, "{day:?} {k}: {}:{:02} beklenen {}:{:02} {t:?}", t[k] / 60, t[k] % 60, w / 60, w % 60);
        }
    }
    /// Yayımlanmış Diyanet vakitleriyle karşılaştırma
    #[test]
    fn prayer_times() {
        near((2026, 12, 19), (41.0082, 28.9784), ["6:45", "8:17", "13:06", "15:24", "17:45", "19:11"]);
        near((2026, 12, 22), (41.0082, 28.9784), ["6:47", "8:19", "13:07", "15:26", "17:46", "19:13"]);
        near((2026, 12, 1), (39.9334, 32.8597), ["6:15", "7:44", "12:42", "15:10", "17:31", "18:55"]);
        near((2026, 8, 30), (38.4237, 27.1428), ["5:04", "6:31", "13:18", "16:58", "19:54", "21:15"]);
        near((2026, 12, 21), (37.9144, 40.2306), ["5:56", "7:24", "12:22", "14:49", "17:10", "18:32"]);
    }
    #[test]
    fn far_north_does_not_break() {
        for lat in [-80.0, 0.0, 65.0, 78.0] {
            prayer(20_600, lat, 25.0, 7200);
        }
    }
    #[test]
    fn special_days() {
        let v = days_ahead(wx::days_from(2026, 12, 30));
        assert_eq!((v[0].0, v[0].1), (wx::days_from(2027, 1, 1), "Yılbaşı"));
        let find = |n: &str| wx::civil(v.iter().find(|x| x.1 == n).unwrap().0);
        assert_eq!((find("Anneler Günü"), find("Babalar Günü")), ((2027, 5, 9), (2027, 6, 20)));
    }
    #[test]
    fn answers() {
        let e = r#"{"data":{"Catalog":{"searchStore":{"elements":[{"title":"Gizli","promotions":null},{"title":"Fener &amp; Deniz","productSlug":"fener/home","catalogNs":{"mappings":[]},"offerMappings":[],"keyImages":[{"type":"Thumbnail","url":"https://x/1.jpg"}],
        "promotions":{"promotionalOffers":[{"promotionalOffers":[{"startDate":"2026-12-26T16:00:00.000Z","endDate":"2026-12-27T16:00:00.000Z","discountSetting":{"discountType":"PERCENTAGE","discountPercentage":0}}]}],"upcomingPromotionalOffers":[]}}]}}}}"#;
        let v = epic(e).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].name.as_str(), v[0].url.as_str(), v[0].to - v[0].from), ("Fener & Deniz", "https://store.epicgames.com/tr/p/fener", 86_400_000));
        let d = deals(r#"{"specials":{"items":[{"id":1174180,"name":"Ova","discount_percent":75,"final_price":1499,"currency":"USD","header_image":"https://x/h.jpg"}]}}"#).unwrap();
        assert_eq!((d[0].price.as_str(), d[0].url.as_str()), ("$14.99", "https://store.steampowered.com/app/1174180"));
        let f = steam_free(r#"{"desc":"","items":[{"name":"A &amp; B","logo":"https://x/steam/apps/484/z/c.jpg"}]}"#).unwrap();
        assert_eq!((f[0].name.as_str(), f[0].url.as_str()), ("A & B", "https://store.steampowered.com/app/484"));
        // 2026 sonundaki gerçek sayfa biçimleri
        let page = "<link href=\"https://www.youtube.com/feeds/videos.xml?channel_id=UCabc-1\"><meta property=\"og:title\" content=\"Deneme Kanalı\">\"X\":{\"case1\":\"1 video\"},\"accessibilityLabel\":\"1,49 milyon abone, 43 B video\",\"y\":\"3 abone\"";
        let mut t = tube(page).unwrap();
        assert_eq!((t.title.as_str(), t.subs.as_str(), t.videos.as_str(), t.channel.as_str()), ("Deneme Kanalı", "1,49 Mn", "43 B", "UCabc-1"));
        let old = "<meta property=\"og:title\" content=\"D\">{\"content\":\"12,4\u{a0}B abone\"},{\"content\":\"187 video\"}";
        assert_eq!(tube(old).map(|t| (t.subs, t.videos)), Some(("12,4 B".into(), "187".into())));
        let found = r#"["channelRenderer","x"],{"channelRenderer":{"channelId":"UCv6j","title":{"simpleText":"Ali \u0026 Veli"},"videoCountText":{"accessibility":{"accessibilityData":{"label":"6,62 milyon abone"}},"simpleText":"6,62 Mn abone"}}},{"channelRenderer":{"channelId":"UC2"}}"#;
        assert_eq!(tube_find(found).map(|t| (t.title, t.subs, t.channel)), Some(("Ali & Veli".into(), "6,62 Mn".into(), "UCv6j".into())));
        assert_eq!(tube_url("@Barış").1, "https://www.youtube.com/@Bar%C4%B1%C5%9F");
        assert_eq!(tube_url("Barış Ö").0, NET_TUBE_FIND);
        tube_feed("<feed><title>k</title><entry><yt:videoId>a_b-1</yt:videoId><title>Son &amp; yeni</title><media:starRating count=\"540\" average=\"5\"/><media:statistics views=\"12345\"/></entry></feed>", &mut t);
        assert_eq!((t.last.as_str(), t.views, t.likes, t.link.as_str()), ("Son & yeni", 12345, 540, "https://www.youtube.com/watch?v=a_b-1"));
        let d = on_this_day(r#"{"events":[{"text":"Köprü açıldı.","year":1909,"pages":[{"thumbnail":{"source":"https://x/a.svg.png"}},{"thumbnail":{"source":"https://x/b.jpg?u"},"content_urls":{"mobile":{"page":"https://w/K"}}}]}]}"#).unwrap();
        assert_eq!((d[0].year, d[0].image.as_str(), d[0].link.as_str()), (1909, "https://x/b.jpg?u", ""));
        let r = trends(r#"{"mostread":{"articles":[{"title":"Ediz_Gürel","normalizedtitle":"Ediz Gürel","views":6960,"description":"Türk satranç oyuncusu"}]}}"#).unwrap();
        assert_eq!((r[0].text.as_str(), r[0].year), ("Ediz Gürel", 6960));
        assert_eq!((ounce(r#"{"price":3554.28,"symbol":"XAU"}"#), air(r#"{"current":{"european_aqi":43,"pm2_5":20.9,"pm10":27.5}}"#)), (Some(3554.28), Some((43.0, 20.9, 27.5))));
        for bad in ["", "{}", "[]", "null", "{\"data\":3}", "<html>abone\"", "\" abone\"", "ğ\u{a0}abone\""] {
            (epic(bad), deals(bad), steam_free(bad), coins(bad), tube(bad), tube_find(bad));
            (on_this_day(bad), trends(bad), ounce(bad), air(bad));
        }
        assert_eq!(handle("https://www.youtube.com/@Deneme/videos?x").as_deref(), Some("@Deneme"));
        assert_eq!((handle(" a b ").as_deref(), handle("youtube.com/@deneme").as_deref(), handle(" ")), (Some("a b"), Some("@deneme"), None));
        assert_eq!((money(97_123.4), money(0.5)), ("97.123".into(), "0,50".into()));
    }
}
