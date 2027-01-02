//! Sol sayfa (akış): arama motoru, yapay zekâ, hava, günün özeti, öneriler, kurlar ve haberler.
//! Haberler doğrudan kaynağın kendi RSS adresinden alınır; arada başka bir sunucu yoktur.
use crate::ai;
use crate::app::*;
use crate::canvas::{Canvas, Color, Mat, Rect, Tex, WHITE};
use crate::icons as ic;
use crate::kinds::{package, Kind, KARO_ID, ROLES};
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::view::{pose, Theme};
use crate::weather::{self as wx};
use crate::widgets::{self, W};
use std::collections::{HashMap, HashSet};

pub struct Engine(pub &'static str, pub &'static str);
pub const ENGINES: [Engine; 8] = [
    Engine("Google", "https://www.google.com/search?q="),
    Engine("Bing", "https://www.bing.com/search?q="),
    Engine("DuckDuckGo", "https://duckduckgo.com/?q="),
    Engine("Yandex", "https://yandex.com.tr/search/?text="),
    Engine("Brave", "https://search.brave.com/search?q="),
    Engine("Ecosia", "https://www.ecosia.org/search?q="),
    Engine("Startpage", "https://www.startpage.com/sp/search?query="),
    Engine("YouTube", "https://www.youtube.com/results?search_query="),
];

/// (ad, adres, başta açık mı, konu)
const SOURCES: [(&str, &str, bool, u8); 13] = [
    ("TRT Haber", "https://www.trthaber.com/sondakika.rss", true, 1),
    ("Anadolu Ajansı", "https://www.aa.com.tr/tr/rss/default?cat=guncel", true, 1),
    ("TRT Spor haberleri", "https://www.trthaber.com/spor_articles.rss", true, 2),
    ("TRT Ekonomi", "https://www.trthaber.com/ekonomi_articles.rss", true, 3),
    ("Webtekno", "https://www.webtekno.com/rss.xml", true, 4),
    ("TRT Bilim Teknoloji", "https://www.trthaber.com/bilim_teknoloji_articles.rss", false, 4),
    ("NTV", "https://www.ntv.com.tr/son-dakika.rss", false, 1),
    ("Habertürk", "https://www.haberturk.com/rss", false, 1),
    ("Habertürk Spor", "https://www.haberturk.com/rss/spor.xml", false, 2),
    ("AA Spor", "https://www.aa.com.tr/tr/rss/default?cat=spor", false, 2),
    ("AA Ekonomi", "https://www.aa.com.tr/tr/rss/default?cat=ekonomi", false, 3),
    ("BBC News", "https://feeds.bbci.co.uk/news/rss.xml", false, 5),
    ("BBC Türkçe", "https://feeds.bbci.co.uk/turkce/rss.xml", false, 1),
];
pub fn topics() -> [&'static str; 6] {
    [l("Hepsi", "All"), l("Gündem", "Top"), l("Spor", "Sport"), l("Ekonomi", "Business"), l("Teknoloji", "Tech"), l("Diğer", "Other")]
}
fn topic_of(url: &str) -> u8 {
    if let Some(s) = SOURCES.iter().find(|s| s.1 == url) {
        return s.3;
    }
    let u = url.to_lowercase();
    let has = |v: &[&str]| v.iter().any(|k| u.contains(k));
    match () {
        _ if has(&["spor", "sport", "futbol"]) => 2,
        _ if has(&["ekonomi", "finans", "borsa", "business"]) => 3,
        _ if has(&["tekno", "tech", "bilim", "donanim"]) => 4,
        _ => 5,
    }
}
const MAX_SOURCES: usize = 24;
pub const SHOTS: usize = 24;
const FRESH: i64 = 25 * 60_000;

pub const CARDS: usize = 13;
/// Kartların ilk sırası ve başta açık olup olmadığı
const FIRST: [(u8, bool); CARDS] = [
    (0, true), (1, true), (2, true), (3, true), (7, true), (4, true), (8, true), (5, true), (6, true), (9, true), (11, false), (10, false), (12, false),
];
pub fn card_name(k: u8) -> (&'static str, char) {
    match k {
        0 => (l("Arama", "Search"), ic::SEARCH),
        1 => (l("Yapay zekâya sor", "Ask AI"), ic::AUTO_AWESOME),
        2 => (l("Hava durumu", "Weather"), ic::PARTLY_CLOUDY_DAY),
        3 => (l("Günün özeti", "Today"), ic::TODAY),
        4 => (l("Önerilen uygulamalar", "Suggested apps"), ic::APPS),
        5 => (l("Kurlar", "Rates"), ic::CURRENCY_EXCHANGE),
        6 => (l("Haberler", "News"), ic::NEWSPAPER),
        7 => (l("Çalan müzik", "Now playing"), ic::MUSIC_NOTE),
        8 => (l("Yapılacaklar", "To do"), ic::CHECKLIST),
        9 => (l("Son depremler", "Earthquakes"), ic::EARTHQUAKE),
        10 => (l("Takvim", "Calendar"), ic::CALENDAR_MONTH),
        11 => (l("Sık girdiğim siteler", "My sites"), ic::BOOKMARK),
        _ => (l("Telefonun durumu", "Phone status"), ic::BATTERY_FULL),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub on: bool,
    pub topic: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quake {
    pub mag: f32,
    pub place: String,
    pub when: i64,
    pub at: (f64, f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub title: String,
    pub link: String,
    pub image: String,
    pub source: String,
    /// epoch ms, bilinmiyorsa 0
    pub when: i64,
}

/// Başka uygulamanın widget'ının son görüntüsü
pub struct Shot {
    pub slot: u8,
    pub w: f32,
    pub h: f32,
}

/// İnternetten ve başka uygulamalardan gelen, kayda bağlı olmayan durum
pub struct Live {
    pub cards: Vec<(u8, bool)>,
    pub sources: Vec<Source>,
    pub news: Vec<News>,
    pub news_at: i64,
    pub news_err: Option<String>,
    /// Yanıtı beklenen kaynaklar
    pub wait: HashSet<u8>,
    pub shots: HashMap<String, Shot>,
    asked: HashSet<String>,
    slot: u8,
    /// Servis -> son hata
    pub err: HashMap<u8, String>,
    pub tries: [u8; 2],
    pub city_q: String,
    /// Servis -> (model, anahtar)
    pub keys: HashMap<u8, (String, String)>,
    /// (kutucuk, hangi widget, soru)
    pub ai_wait: Option<(u32, W, String)>,
    pub chat: Vec<(bool, String)>,
    pub recent: Vec<String>,
    pub sites: Vec<(String, String)>,
    /// Sol sayfanın iş listesi (`widgets::todos` biçiminde)
    pub jobs: String,
    pub topic: u8,
    pub quakes: Vec<Quake>,
    pub quake_at: i64,
    pub net: NetState,
    pub net_quiet: bool,
    pub testing: bool,
    pub test: Option<Vec<(String, Option<String>)>>,
    pub photo_tone: Option<[u8; 3]>,
    pub hours: HashMap<String, [u16; 24]>,
    /// Son 24 saatin pil kaydı: (an, yüzde, şarjda mı)
    pub battery: Vec<(i64, u8, bool)>,
    pub providers: Vec<Provider>,
    /// Yalnız bu paketin widget'ları listelensin
    pub host_of: Option<String>,
    pub more: crate::widgets::info::More,
    pub hosts: HashMap<i32, Shot>,
    /// Son istenen boy ve görünüm
    pub host_ask: HashMap<i32, (i32, i32, bool, Color)>,
    pub host_seen: Vec<i32>,
    pub last_tap: (f32, f32),
}
impl Default for Live {
    fn default() -> Live {
        Live {
            cards: FIRST.to_vec(),
            sources: SOURCES.iter().map(|s| Source { name: s.0.into(), url: s.1.into(), on: s.2, topic: s.3 }).collect(),
            chat: vec![], recent: vec![], jobs: String::new(), topic: 0, quakes: vec![], quake_at: 0, net: NetState::default(), net_quiet: false,
            testing: false, test: None, photo_tone: None,
            sites: [("Vikipedi", "https://tr.wikipedia.org"), ("YouTube", "https://m.youtube.com"), ("e-Devlet", "https://www.turkiye.gov.tr"), ("Haritalar", "https://www.google.com/maps")].map(|x| (x.0.to_string(), x.1.to_string())).to_vec(),
            news: vec![], news_at: 0, news_err: None, wait: HashSet::new(), shots: HashMap::new(), asked: HashSet::new(), slot: 0,
            err: HashMap::new(), tries: [0; 2], city_q: String::new(), keys: HashMap::new(), ai_wait: None, hours: HashMap::new(),
            battery: vec![], host_of: None, more: Default::default(),
            providers: vec![], hosts: HashMap::new(), host_ask: HashMap::new(), host_seen: vec![], last_tap: (0.0, 0.0),
        }
    }
}

// ---- RSS / Atom ---------------------------------------------------------------------

pub(crate) fn plain(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix("<![CDATA[").map_or(s, |x| x.strip_suffix("]]>").unwrap_or(x));
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(['&', '<']) {
        o.push_str(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with('<') {
            let end = rest.find('>').map_or(rest.len(), |e| e + 1);
            rest = &rest[end..];
            continue;
        }
        let end = rest.char_indices().take(10).find(|c| c.1 == ';').map(|c| c.0);
        let ch = end.and_then(|e| {
            let n = &rest[1..e];
            Some(match n {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" | "ldquo" | "rdquo" => '"',
                "apos" | "lsquo" | "rsquo" => '\'',
                "nbsp" => ' ',
                "hellip" => '…',
                "ndash" | "mdash" => '-',
                _ => {
                    let d = n.strip_prefix('#')?;
                    let c = d.strip_prefix(['x', 'X']).map_or_else(|| d.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(c)?
                }
            })
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                o.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                o.push('&');
                rest = &rest[1..];
            }
        }
    }
    o.push_str(rest);
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `<ad ...>içerik</ad>`: (öznitelikler, içerik)
fn tag<'a>(s: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let mut from = 0;
    let open = format!("<{name}");
    loop {
        let i = from + s[from..].find(&open)?;
        let after = &s[i + open.len()..];
        if !after.starts_with(['>', ' ', '/', '\n', '\r', '\t']) {
            from = i + open.len();
            continue;
        }
        let end = after.find('>')?;
        let head = &after[..end];
        if head.ends_with('/') {
            return Some((head, ""));
        }
        let body = &after[end + 1..];
        return Some((head, &body[..body.find(&format!("</{name}>")).unwrap_or(0)]));
    }
}
fn attr(head: &str, name: &str) -> Option<String> {
    let i = head.find(&format!("{name}="))?;
    let v = &head[i + name.len() + 1..];
    let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Some(plain(v[1..].split(q).next()?))
}

/// "Wed, 30 Dec 2026 09:10:00 +0300" ya da "2026-12-30T09:10:00+03:00"
pub(crate) fn when(s: &str) -> Option<i64> {
    let s = s.trim();
    let clock = |t: &str| -> Option<i64> {
        let mut p = t.split(':').map(|x| x.get(..2).unwrap_or(x).parse::<i64>().ok());
        Some(p.next()?? * 3600 + p.next()?? * 60 + p.next().flatten().unwrap_or(0))
    };
    let zone = |z: &str| -> i64 {
        let d: String = z.chars().filter(char::is_ascii_digit).collect();
        let n = d.parse::<i64>().unwrap_or(0);
        let v = if d.len() == 4 { n / 100 * 3600 + n % 100 * 60 } else { 0 };
        if z.starts_with('-') { -v } else { v }
    };
    if s.as_bytes().get(4) == Some(&b'-') {
        let mut p = s.get(..10)?.split('-').map(|x| x.parse::<i64>().ok());
        let day = wx::days_from(p.next()??, p.next()??, p.next()??);
        let t = s.get(11..).unwrap_or("");
        let z = t.find(['+', '-']).map_or("", |i| &t[i..]);
        return Some((day * 86_400 + clock(t).unwrap_or(0) - zone(z)) * 1000);
    }
    let s = s.split_once(',').map_or(s, |x| x.1);
    let f: Vec<&str> = s.split_whitespace().collect();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let mon = f.get(1)?.get(..3)?.to_lowercase();
    let day = wx::days_from(f.get(2)?.parse().ok()?, m.iter().position(|x| *x == mon)? as i64 + 1, f.first()?.parse().ok()?);
    Some((day * 86_400 + f.get(3).and_then(|t| clock(t)).unwrap_or(0) - f.get(4).map_or(0, |z| zone(z))) * 1000)
}

pub fn parse_news(xml: &str, source: &str) -> Vec<News> {
    let name = if xml.contains("<item") { "item" } else { "entry" };
    let mut out = vec![];
    let mut rest = xml;
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    while let Some(i) = rest.find(&open) {
        let Some(e) = rest[i..].find(&close) else { break };
        let x = &rest[i..i + e];
        rest = &rest[i + e + close.len()..];
        let text = |t: &str| tag(x, t).map(|v| plain(v.1)).filter(|v| !v.is_empty());
        let Some(title) = text("title") else { continue };
        let link = text("link").or_else(|| attr(tag(x, "link")?.0, "href")).or_else(|| text("guid")).unwrap_or_default();
        if !link.starts_with("http") {
            continue;
        }
        let image = ["media:content", "media:thumbnail", "enclosure"]
            .iter()
            .find_map(|t| attr(tag(x, t)?.0, "url"))
            .or_else(|| ["imageUrl", "image", "ipimage"].iter().find_map(|t| {
                let b = tag(x, t)?.1;
                tag(b, "url").map(|u| plain(u.1)).or(Some(plain(b))).filter(|u| u.starts_with("http"))
            }))
            .or_else(|| {
                let b = x.replace("&lt;", "<").replace("&quot;", "\"").replace("&gt;", ">");
                let i = b.find("<img")?;
                attr(b[i..].split('>').next()?, "src")
            })
            .filter(|u| u.starts_with("http") && !u.ends_with(".mp4"))
            .map(|u| u.replacen("http://", "https://", 1))
            .unwrap_or_default();
        let at = ["pubDate", "published", "updated", "dc:date"].iter().find_map(|t| when(&text(t)?)).unwrap_or(0);
        out.push(News { title, link, image, source: source.into(), when: at });
        if out.len() >= 30 {
            break;
        }
    }
    out
}

// ---- davranış ------------------------------------------------------------------------

impl App {
    pub(crate) fn restore_feed(&mut self, text: &str) {
        let mut own: Vec<Source> = vec![];
        let mut cards: Vec<(u8, bool)> = vec![];
        let mut sites: Option<Vec<(String, String)>> = None;
        for x in text.lines() {
            match x.split('\t').collect::<Vec<_>>()[..] {
                ["K", k, on] => cards.extend(k.parse::<u8>().ok().filter(|k| (*k as usize) < CARDS).map(|k| (k, on == "1"))),
                ["S", name, url, on] if url.starts_with("https://") => own.push(Source { name: name.into(), url: url.into(), on: on == "1", topic: topic_of(url) }),
                ["W"] => sites = Some(vec![]),
                ["W", name, url] => sites.get_or_insert_with(Vec::new).push((name.into(), url.into())),
                _ => {}
            }
        }
        if !cards.is_empty() {
            cards.extend(self.live.cards.iter().filter(|c| !cards.iter().any(|x| x.0 == c.0)).copied().collect::<Vec<_>>());
            self.live.cards = cards;
        }
        if let Some(v) = sites {
            self.live.sites = v;
        }
        if !own.is_empty() {
            // Yeni sürümle gelen kaynaklar listeye eklenir.
            own.extend(self.live.sources.iter().filter(|s| !own.iter().any(|o| o.url == s.url)).cloned().collect::<Vec<_>>());
            own.truncate(MAX_SOURCES);
            self.live.sources = own;
        }
    }
    pub(crate) fn restore_live(&mut self, read: &dyn Fn(&str) -> Option<String>) {
        self.restore_feed(&read("akis").unwrap_or_default());
        if let Some(j) = read("isler") {
            self.live.jobs = j.trim_end().into();
        }
        self.live.recent = read("aramalar").unwrap_or_default().lines().take(20).map(String::from).collect();
        self.live.chat = read("sohbet").unwrap_or_default().lines().filter_map(|x| x.split_once('\t')).map(|(k, x)| (k == "1", x.to_string())).collect();
        for x in read("yapayzeka").unwrap_or_default().lines() {
            if let [k, model, key] = x.split('\t').collect::<Vec<_>>()[..] {
                if let Ok(k) = k.parse() {
                    self.live.keys.insert(k, (model.into(), key.into()));
                }
            }
        }
        self.live.battery = read("pil")
            .unwrap_or_default()
            .lines()
            .filter_map(|x| {
                let mut p = x.split(' ');
                Some((p.next()?.parse().ok()?, p.next()?.parse::<u8>().ok()?.min(100), p.next()? == "1"))
            })
            .collect();
        for x in read("saatler").unwrap_or_default().lines() {
            let mut f = x.split('\t');
            if let Some(id) = f.next() {
                let mut h = [0; 24];
                h.iter_mut().zip(f).for_each(|(a, b)| *a = b.parse().unwrap_or(0));
                self.live.hours.insert(id.into(), h);
            }
        }
        for x in read("haberler").unwrap_or_default().lines() {
            if let [title, link, image, source, at] = x.split('\t').collect::<Vec<_>>()[..] {
                self.live.news.push(News { title: title.into(), link: link.into(), image: image.into(), source: source.into(), when: at.parse().unwrap_or(0) });
            }
        }
    }

    pub(crate) fn feed_text(&self) -> String {
        let mut s: Vec<String> = self.live.cards.iter().map(|c| format!("K\t{}\t{}", c.0, c.1 as u8)).collect();
        s.extend(self.live.sources.iter().map(|x| format!("S\t{}\t{}\t{}", x.name, x.url, x.on as u8)));
        s.push("W".into());
        s.extend(self.live.sites.iter().map(|x| format!("W\t{}\t{}", x.0, x.1)));
        s.join("\n")
    }
    pub(crate) fn save_feed(&mut self) {
        self.actions.push(Action::Save("akis", self.feed_text()));
    }
    pub(crate) fn save_jobs(&mut self) {
        let j = self.live.jobs.clone();
        self.actions.push(Action::Save("isler", j));
    }
    pub(crate) fn save_chat(&mut self) {
        let n = self.live.chat.len().saturating_sub(40);
        self.live.chat.drain(..n);
        let s: Vec<String> = self.live.chat.iter().map(|(me, x)| format!("{}\t{}", *me as u8, x.replace(['\n', '\t'], " "))).collect();
        self.actions.push(Action::Save("sohbet", s.join("\n")));
    }
    pub(crate) fn job_tap(&mut self, i: usize) {
        self.haptic();
        let mut v = widgets::todos(&self.live.jobs);
        if i < v.len() {
            // İlk dokunuş bitirir, bitmişe dokunmak siler.
            if v[i].0 {
                v.remove(i);
            } else {
                v[i].0 = true;
            }
        }
        self.live.jobs = widgets::join(&v);
        self.save_jobs();
    }
    pub(crate) fn add_site(&mut self, s: &str) {
        let Some(url) = address(s) else { return self.say(l("Bu bir web adresi değil", "That is not a web address").into()) };
        let host = url.trim_start_matches("https://").trim_start_matches("www.").split('/').next().unwrap_or("").to_string();
        let name = host.split('.').next().unwrap_or(&host).to_string();
        let mut c = name.chars();
        let name = c.next().map(|f| tr::upper(f).to_string() + c.as_str()).unwrap_or(host);
        self.live.sites.push((name, url));
        self.live.sites.truncate(12);
        self.save_feed();
    }
    pub(crate) fn day_prompt(&self) -> String {
        format!("{} {}", l("Aşağıdaki bilgilerle bana sıcak, kısa bir gün özeti ve bir öneri yaz (en çok 4 cümle, düz yazı):", "Using this, write me a short friendly brief for the day with one suggestion (max 4 sentences, plain text):"), self.brief_text())
    }
    pub(crate) fn hint(&mut self, k: u8) {
        self.haptic();
        if k == 9 {
            // Arama kutusundaki yazıyı asistana sor
            let q = self.input.take().map(|i| i.text).unwrap_or_default();
            self.input = Some(Input { what: Ask::Ai(0, W::AiAsk), text: q });
            return self.commit();
        }
        let Some((t, send)) = crate::compose::hints().get(k as usize).copied() else { return };
        if let Some(i) = &mut self.input {
            i.text = t.into();
        }
        self.sync_ime();
        if send {
            self.commit();
        }
    }
    /// Sol sayfada gösterilecek haberlerin sırası
    pub fn headlines(&self) -> Vec<usize> {
        let n = [10, 20, 40][self.cfg.news_count.min(2) as usize];
        let k = if self.cfg.topics { self.live.topic } else { 0 };
        let of = |s: &str| self.live.sources.iter().find(|x| x.name == s).map_or(5, |x| x.topic);
        (0..self.live.news.len()).filter(|&i| k == 0 || of(&self.live.news[i].source) == k).take(n).collect()
    }
    pub(crate) fn got_quakes(&mut self, body: Result<String, String>) {
        match body.and_then(|b| quakes(&b).ok_or_else(|| l("yanıt okunamadı", "unreadable answer").to_string())) {
            Ok(v) => {
                self.live.err.remove(&NET_QUAKE);
                self.live.quakes = v;
            }
            Err(e) => {
                self.live.err.insert(NET_QUAKE, e);
            }
        }
    }
    pub(crate) fn save_keys(&mut self) {
        let s: Vec<String> = self.live.keys.iter().map(|(k, v)| format!("{k}\t{}\t{}", v.0, v.1)).collect();
        self.actions.push(Action::Save("yapayzeka", s.join("\n")));
    }

    /// Pil yüzdesi değiştikçe kaydeder (yalnız telefonda durur).
    pub(crate) fn note_battery(&mut self) {
        let (now, p) = (self.clock.epoch_ms, self.phone);
        let v = &mut self.live.battery;
        let same = v.last().is_some_and(|x| x.1 == p.battery && x.2 == p.charging && now - x.0 < 3_600_000);
        if p.battery == 0 || now < 1_600_000_000_000 || same {
            return;
        }
        // Saat geri alındıysa ileri tarihli kayıtlar atılır.
        v.retain(|x| x.0 <= now && now - x.0 < 90_000_000);
        v.push((now, p.battery, p.charging));
        let s: Vec<String> = v.iter().map(|x| format!("{} {} {}", x.0, x.1, x.2 as u8)).collect();
        self.actions.push(Action::Save("pil", s.join("\n")));
    }
    /// Hangi uygulamanın günün hangi saatinde açıldığı (yalnız telefonda)
    pub(crate) fn note_hour(&mut self, id: &str) {
        let h = self.live.hours.entry(id.into()).or_default();
        let k = self.clock.hour as usize % 24;
        h[k] = h[k].saturating_add(1);
        if h[k] > 400 {
            h.iter_mut().for_each(|x| *x /= 2);
        }
        let s: Vec<String> = self.live.hours.iter().map(|(k, h)| format!("{k}\t{}", h.map(|x| x.to_string()).join("\t"))).collect();
        self.actions.push(Action::Save("saatler", s.join("\n")));
    }
    /// Bu saatlerde en çok açılan uygulamalar; yeterli kayıt yoksa sık kullanılanlar
    pub fn smart(&self, n: usize) -> Vec<String> {
        let h = self.clock.hour as usize;
        let at = |v: &[u16; 24], k: usize| v[k % 24] as f32;
        let mut v: Vec<(f32, &str)> = self
            .apps
            .iter()
            .filter(|a| a.id != KARO_ID && !self.hidden.contains(&a.id))
            .map(|a| {
                let near = self.live.hours.get(&a.id).map_or(0.0, |v| at(v, h) * 3.0 + (at(v, h + 23) + at(v, h + 1)) * 1.5);
                let u = self.usage.get(&a.id).map_or(0.0, |u| (u.total as f32).ln_1p());
                let base = if matches!(self.kind(&a.id), Kind::Phone | Kind::Sms | Kind::Browser | Kind::Camera | Kind::Gallery) { 0.3 } else { 0.0 };
                (near + u + base + if self.notif(&a.id).is_some() { 2.0 } else { 0.0 }, a.id.as_str())
            })
            .collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().take(n).map(|x| x.1.to_string()).collect()
    }

    // ---- haberler

    fn has_card(&self, k: u8) -> bool {
        self.cfg.feed && self.live.cards.iter().any(|c| *c == (k, true))
    }
    pub(crate) fn refresh_feed(&mut self) {
        self.live.news_at = 0;
        self.live.news_err = None;
        if self.live.tries[0] > 0 || self.weather.is_none() {
            self.live.tries[0] = 0;
            self.due[0] = 0;
        }
        self.haptic();
    }
    pub(crate) fn tend_feed(&mut self, now: i64) {
        // Ana sayfadaki bilgi kutularının resimleri
        if self.page.abs() < 0.5 && self.stack.is_empty() {
            let v = self.more_pictures();
            self.want_pictures(v);
            if now - self.live.news_at > 2 * FRESH && self.live.wait.is_empty() && self.all_widgets().any(|x| x.0 == W::Headline) {
                self.ask_news(now);
            }
        }
        if self.page_to > -0.5 || !self.stack.is_empty() {
            return;
        }
        if self.has_card(9) && now - self.live.quake_at > 10 * 60_000 {
            self.ask_quakes(now);
        }
        if self.has_card(6) && now - self.live.news_at > FRESH && self.live.wait.is_empty() {
            self.ask_news(now);
        }
        if self.cfg.news_images && self.has_card(6) {
            let v = self.headlines().into_iter().take(SHOTS).map(|i| self.live.news[i].image.clone()).collect();
            self.want_pictures(v);
        }
    }
    pub(crate) fn ask_quakes(&mut self, now: i64) {
            self.live.quake_at = now;
            let day = |d: i64| {
                let (y, m, k) = wx::civil((now + d * 86_400_000).div_euclid(86_400_000));
                format!("{y}-{m:02}-{k:02}")
            };
            let min = [3, 4, 5][self.cfg.quake.min(2) as usize];
            let back = [-2, -14, -60][self.cfg.quake.min(2) as usize];
            let url = format!("https://servisnet.afad.gov.tr/apigateway/deprem/apiv2/event/filter?start={}T00:00:00&end={}T23:59:59&minmag={min}&limit=20&orderby=timedesc", day(back), day(1));
            self.actions.push(Action::Http(Req { tag: NET_QUAKE, url, ..Req::default() }));
    }
    fn ask_news(&mut self, now: i64) {
            self.live.news_at = now;
            for (i, s) in self.live.sources.iter().enumerate().filter(|x| x.1.on) {
                self.live.wait.insert(i as u8);
                self.actions.push(Action::Http(Req { tag: NET_NEWS + i as u8, url: s.url.clone(), ..Req::default() }));
            }
            if self.live.wait.is_empty() {
                self.live.news.clear();
            }
    }
    pub(crate) fn want_pictures(&mut self, v: Vec<String>) {
            for image in v {
                if !image.is_empty() && self.live.asked.insert(image.clone()) {
                    let slot = self.live.slot;
                    self.live.slot = (slot + 1) % SHOTS as u8;
                    let gone: Vec<String> = self.live.shots.iter().filter(|s| s.1.slot == slot).map(|s| s.0.clone()).collect();
                    for u in gone {
                        self.live.shots.remove(&u);
                        self.live.asked.remove(&u);
                    }
                    self.actions.push(Action::NewsImage { slot, url: image });
                }
            }
    }
    pub(crate) fn got_news(&mut self, k: u8, body: Result<String, String>) {
        self.live.wait.remove(&k);
        let Some(src) = self.live.sources.get(k as usize).map(|s| s.name.clone()) else { return };
        let mut list = match &body {
            Ok(b) => parse_news(b, &src),
            Err(e) => {
                self.live.news_err = Some(format!("{src}: {}", explain(e)));
                return;
            }
        };
        if list.is_empty() {
            self.live.news_err = Some(format!("{src}: {}", l("bu adreste haber bulunamadı", "no news at this address")));
            return;
        }
        let on: HashSet<&str> = self.live.sources.iter().filter(|s| s.on).map(|s| s.name.as_str()).collect();
        self.live.news.retain(|n| n.source != src && on.contains(n.source.as_str()));
        list.truncate(14);
        self.live.news.extend(list);
        // Yeniden eskiye; ama aynı kaynak art arda ikiden çok gelmesin.
        self.live.news.sort_by_key(|n| std::cmp::Reverse(n.when));
        let mut v: Vec<News> = vec![];
        let mut rest = std::mem::take(&mut self.live.news);
        while !rest.is_empty() && v.len() < 90 {
            let run = v.iter().rev().take(2).filter(|n| Some(&n.source) == v.last().map(|x| &x.source)).count();
            let last = v.last().map(|n| n.source.clone());
            let i = if run >= 2 { rest.iter().position(|n| Some(&n.source) != last.as_ref()).unwrap_or(0) } else { 0 };
            let n = rest.remove(i);
            if !v.iter().any(|x| x.link == n.link || x.title == n.title) {
                v.push(n);
            }
        }
        self.live.news = v;
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let s: Vec<String> = self.live.news.iter().take(60).map(|n| format!("{}\t{}\t{}\t{}\t{}", clean(&n.title), clean(&n.link), clean(&n.image), clean(&n.source), n.when)).collect();
        self.actions.push(Action::Save("haberler", s.join("\n")));
    }

    /// Adresi kullanıcının seçtiği tarayıcıda açar.
    pub(crate) fn web(&mut self, url: String) {
        // Tarayıcı olarak kendi uygulamamız seçildiyse adres orada açılır.
        let id = self.real(&format!("{}tarayici", crate::kinds::ROLE)).to_string();
        if let (Some((x, _)), true, false) = (crate::live::mini_id(&id), url.starts_with("https://"), self.in_mini()) {
            self.open_mini(&x.to_string());
            if self.in_mini() {
                self.mini_web(crate::mini::WebNews { kind: 14, n: 0, text: url });
                self.mini_out();
                return;
            }
        }
        let own = self.roles.iter().find(|r| ROLES[*r.0].0 == Kind::Browser && !r.1.starts_with(crate::mini::MINI) && *r.1 != "-").map(|r| package(r.1).to_string());
        self.actions.push(Action::OpenUrl(url, own));
    }
    pub(crate) fn search_web(&mut self, q: &str) {
        self.search_on(q, None);
    }
    /// `on`: ayardaki motor yerine bu
    pub(crate) fn search_on(&mut self, q: &str, on: Option<u8>) {
        if let Some(u) = address(q) {
            return self.web(u);
        }
        let q = q.trim();
        self.live.recent.retain(|x| x != q);
        self.live.recent.insert(0, q.into());
        self.live.recent.truncate(20);
        let r = self.live.recent.join("\n");
        self.actions.push(Action::Save("aramalar", r));
        let e = &ENGINES[(on.unwrap_or(self.cfg.engine) as usize).min(ENGINES.len() - 1)];
        self.web(format!("{}{}", e.1, ai::encode(q)));
    }

    // ---- arama önerileri -------------------------------------------------------------

    /// Yazı değişti: sonuç beklenmiyorsa öneri istenir, bekleniyorsa yanıt gelince yenisi istenir.
    pub(crate) fn hint_ask(&mut self) {
        let Some(i) = &self.input else { return };
        let Some(e) = crate::compose::engine_of(self, &i.what) else { return };
        let q = i.text.trim().to_string();
        if q.is_empty() || !self.cfg.suggest || address(&q).is_some() || q.contains("://") {
            self.hints = (q, vec![]);
            return;
        }
        if self.hint_busy.is_some() || self.hints.0 == q || !self.live.net.up {
            return;
        }
        // Google'da Google'ın, diğerlerinde kimlik tutmayan DuckDuckGo'nun önerileri
        let url = if e == 0 {
            format!("https://suggestqueries.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&hl={}&q={}", l("tr", "en"), ai::encode(&q))
        } else {
            format!("https://duckduckgo.com/ac/?type=list&kl={}&q={}", l("tr-tr", "us-en"), ai::encode(&q))
        };
        self.hint_busy = Some(q);
        self.actions.push(Action::Http(Req { tag: NET_HINT, url, ..Req::default() }));
    }
    pub(crate) fn got_hints(&mut self, body: Result<String, String>) {
        let Some(q) = self.hint_busy.take() else { return };
        let ok = body.is_ok();
        if let Some(v) = body.ok().and_then(|b| hint_list(&b)) {
            self.hints = (q, v);
        }
        if ok {
            self.hint_ask();
        }
    }
    /// Öneriye dokunuldu; 100'den sonrası: yazıya aktar, hemen arama
    pub(crate) fn take_hint(&mut self, i: u8) {
        let Some(s) = self.hints.1.get(i as usize % 100).cloned() else { return };
        let Some(x) = &mut self.input else { return };
        x.text = if i >= 100 { s + " " } else { s };
        if i >= 100 {
            self.sync_ime();
            self.wrote();
        } else {
            self.commit();
        }
    }

    // ---- yapay zekâ

    pub fn service(&self) -> Option<(usize, &'static ai::Service)> {
        let k = (self.cfg.ai as usize).checked_sub(1)?;
        ai::SERVICES.get(k).map(|s| (k, s))
    }
    pub fn ai_key(&self) -> Option<&(String, String)> {
        self.live.keys.get(&(self.service()?.0 as u8)).filter(|k| !k.1.is_empty())
    }
    /// Soruyu yanıtlatır: anahtar varsa sohbet ekranında, yoksa asistanın kendi uygulamasında.
    /// `show` ekranda görünen, `prompt` gönderilen yazıdır.
    pub(crate) fn ask_ai(&mut self, uid: u32, w: W, show: String, prompt: String) {
        let Some((k, s)) = self.service() else {
            self.open(Page::Ai);
            return;
        };
        let Some((model, key)) = self.ai_key().cloned() else {
            return self.web(format!("{}{}", s.web, if s.web.ends_with('=') { ai::encode(&prompt) } else { String::new() }));
        };
        if self.live.ai_wait.is_some() {
            return;
        }
        // Sohbette önceki konuşma da gider ki devam soruları anlaşılsın.
        let mut talk: Vec<(bool, String)> = vec![];
        if w == W::AiAsk {
            let from = self.live.chat.len().saturating_sub(8);
            talk.extend(self.live.chat[from..].iter().skip_while(|x| !x.0).cloned());
        }
        talk.push((true, prompt));
        let m = if model.is_empty() { s.model } else { &model };
        self.live.err.remove(&NET_AI);
        self.actions.push(Action::Http(ai::request(k, m, &key, &talk)));
        self.live.chat.push((true, show.clone()));
        self.save_chat();
        self.live.ai_wait = Some((uid, w, show));
        self.input = Some(Input { what: Ask::Ai(uid, if w == W::AiTranslate { w } else { W::AiAsk }), text: String::new() });
        self.sync_ime();
    }
    pub(crate) fn got_answer(&mut self, body: Result<String, String>) {
        let Some((uid, _, q)) = self.live.ai_wait.take() else { return };
        match body.map(|b| ai::answer(&b).ok_or(b)) {
            Ok(Ok(a)) => {
                let a = a.replace(['\n', '\t'], " ");
                self.live.chat.push((false, a.clone()));
                self.save_chat();
                if uid != 0 {
                    self.with_tile(uid, |t| t.data = format!("{q}{}{a}", widgets::SEP));
                    self.save();
                }
            }
            Ok(Err(e)) | Err(e) => {
                self.live.err.insert(NET_AI, ai::trouble(&e).unwrap_or_else(|| explain(&e)));
            }
        }
    }
    pub(crate) fn launch_assistant(&mut self, hit: Hit) {
        let Some((_, s)) = self.service() else {
            self.open(Page::Ai);
            return;
        };
        match self.apps.iter().find(|a| package(&a.id) == s.package).map(|a| a.id.clone()) {
            Some(id) => self.launch(&id, hit),
            None => self.web(s.web.split("?q=").next().unwrap_or(s.web).to_string()),
        }
    }

    /// Günün özeti: internet ve yapay zekâ olmadan, telefondaki bilgiden kurulur.
    pub fn brief_text(&self) -> String {
        self.brief_with(true)
    }
    /// `weather`: sıcaklık da yazılsın mı. Sol sayfada başlıkta zaten durduğundan yalnız yağış uyarısı verilir.
    fn brief_with(&self, weather: bool) -> String {
        let mut v: Vec<String> = vec![];
        if let Some(w) = self.weather.as_ref().filter(|_| !weather) {
            if let Some(h) = w.hours.iter().take(12).find(|h| h.3 >= 50) {
                let h = self.hhmm(h.0, 0);
                v.push(if tr::english() { format!("Rain around {h}, take an umbrella.") } else { format!("Saat {h} civarı yağış var, şemsiye al.") });
            }
        }
        if let Some(w) = self.weather.as_ref().filter(|_| weather) {
            let wet = w.hours.iter().take(12).find(|h| h.3 >= 50).map(|h| self.hhmm(h.0, 0));
            let (hi, lo) = w.days.first().map_or((w.temp, w.temp), |d| (d.2, d.3));
            v.push(match (&wet, tr::english()) {
                (Some(h), false) => format!("Hava {:.0}°, {}. Saat {h} civarı yağış var, şemsiye al.", w.temp, wx::describe(w.code).to_lowercase()),
                (Some(h), true) => format!("{:.0}° and {}. Rain around {h}, take an umbrella.", w.temp, wx::describe(w.code).to_lowercase()),
                (None, false) => format!("Hava {:.0}°, {}. Bugün en çok {hi:.0}°, en az {lo:.0}°.", w.temp, wx::describe(w.code).to_lowercase()),
                (None, true) => format!("{:.0}° and {}. High {hi:.0}°, low {lo:.0}°.", w.temp, wx::describe(w.code).to_lowercase()),
            });
        }
        if let Some((t, when)) = self.event.as_ref().filter(|_| self.cfg.calendar) {
            v.push(format!("{} {t}, {when}.", l("Sırada:", "Next:")));
        }
        let jobs: Vec<String> = self.all_widgets().filter(|x| x.0 == W::Todo).flat_map(|x| widgets::todos(&x.1.data)).filter(|x| !x.0).map(|x| x.1.to_string()).collect();
        match jobs.len() {
            0 => {}
            1 => v.push(format!("{} {}.", l("Yapılacak:", "To do:"), jobs[0])),
            n => v.push(format!("{n} {} {}.", l("iş seni bekliyor, ilki:", "tasks waiting, first:"), jobs[0])),
        }
        if self.notif_access {
            let n: u32 = self.notifs.values().map(|n| n.count).sum();
            if n > 0 {
                v.push(format!("{n} {}", l("okunmamış bildirimin var.", "unread notifications.")));
            }
        }
        if self.phone.battery > 0 && self.phone.battery <= 25 && !self.phone.charging {
            v.push(format!("{} %{}.", l("Pil azaldı:", "Battery is low:"), self.phone.battery));
        }
        if v.is_empty() && weather {
            v.push(l("Bugün için bekleyen bir şey yok. Hava için şehrini seç.", "Nothing waiting today. Choose a city for weather.").into());
        }
        v.join(" ")
    }

    // ---- ayarlar

    pub(crate) fn feed_set(&mut self, s: Set) {
        match s {
            Set::CardOn(i) => {
                if let Some(c) = self.live.cards.get_mut(i) {
                    c.1 = !c.1;
                }
            }
            Set::CardUp(i) if i > 0 && i < self.live.cards.len() => self.live.cards.swap(i, i - 1),
            Set::Source(i) => {
                if let Some(c) = self.live.sources.get_mut(i) {
                    c.on = !c.on;
                }
                self.live.news_at = 0;
                let on: Vec<String> = self.live.sources.iter().filter(|s| s.on).map(|s| s.name.clone()).collect();
                self.live.news.retain(|n| on.contains(&n.source));
            }
            _ => {}
        }
        self.save_feed();
    }
    pub(crate) fn add_source(&mut self, s: &str) {
        let url = if s.contains("://") { s.replacen("http://", "https://", 1) } else { format!("https://{s}") };
        let host = url.trim_start_matches("https://").trim_start_matches("www.").split('/').next().unwrap_or("").to_string();
        if !host.contains('.') || self.live.sources.len() >= MAX_SOURCES || self.live.sources.iter().any(|x| x.url == url) {
            return;
        }
        let same = self.live.sources.iter().filter(|x| x.name.starts_with(&host)).count();
        let name = if same > 0 { format!("{host} {}", same + 1) } else { host };
        let topic = topic_of(&url);
        self.live.sources.push(Source { name, url, on: true, topic });
        self.live.news_at = 0;
        self.save_feed();
    }

    pub(crate) fn card_tap(&mut self, k: u8, hit: Hit) {
        match k {
            0 => self.ask(Ask::Web, String::new()),
            1 if self.service().is_none() => self.open(Page::Ai),
            1 => self.ask(Ask::Ai(0, W::AiAsk), String::new()),
            2 if self.city.is_none() => self.need_city(),
            2 if self.cut_off() => self.open(Page::Net),
            2 => {
                self.haptic();
                self.live.tries[0] = 0;
                self.due[0] = self.due[0].min(self.clock.epoch_ms);
                self.launch_ours("hava", Hit::Page);
            }
            3 => self.launch(&format!("{}takvim", crate::kinds::ROLE), hit),
            5 => self.due[1] = 0,
            6 => self.refresh_feed(),
            8 => self.ask(Ask::Job, String::new()),
            9 => self.web("https://deprem.afad.gov.tr".into()),
            10 => self.launch(&format!("{}takvim", crate::kinds::ROLE), hit),
            11 => self.ask(Ask::Site, String::new()),
            12 => self.actions.push(Action::Open("android.settings.SETTINGS")),
            _ => self.open(Page::Feed),
        }
    }
}

/// "ornek.com" ya da "https://..." ise tam adres
pub const NET_HINT: u8 = 29;
/// İki servisin de yanıtı aynı biçimde: ["yazılan", ["öneri", ...]]
fn hint_list(s: &str) -> Option<Vec<String>> {
    let j = wx::Json::parse(s)?;
    let v = j.list().get(1)?.list().iter().filter_map(wx::Json::text);
    Some(v.map(|x| x.chars().filter(|c| !c.is_control()).take(80).collect::<String>()).filter(|x| !x.trim().is_empty()).take(7).collect())
}
#[cfg(test)]
#[test]
fn search_hints() {
    assert_eq!(hint_list(r#"["ha",["hava durumu","haberler"],[],{"x":1}]"#).unwrap(), ["hava durumu", "haberler"]);
    assert!(hint_list("[]").is_none() && hint_list("<html>").is_none());
}
pub fn address(s: &str) -> Option<String> {
    let s = s.trim();
    if s.contains(char::is_whitespace) {
        return None;
    }
    if s.starts_with("https://") || s.starts_with("http://") {
        return Some(s.into());
    }
    let host = s.split('/').next()?;
    let (name, end) = host.rsplit_once('.')?;
    (!name.is_empty() && end.len() >= 2 && end.chars().all(|c| c.is_ascii_alphabetic()) && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-')))
        .then(|| format!("https://{s}"))
}

/// AFAD yanıtı: saatler UTC, sayılar metin olarak gelir.
pub fn quakes(s: &str) -> Option<Vec<Quake>> {
    let j = wx::Json::parse(s)?;
    if !matches!(j, wx::Json::Arr(_)) {
        return None;
    }
    let num = |x: Option<&wx::Json>| x.and_then(|v| v.num().or_else(|| v.text()?.parse().ok()));
    Some(j.list().iter().filter_map(|x| {
        Some(Quake {
            mag: num(x.get("magnitude"))? as f32,
            place: x.get("location")?.text()?.into(),
            when: when(&format!("{}+00:00", x.get("date")?.text()?))?,
            at: (num(x.get("latitude")).unwrap_or(0.0), num(x.get("longitude")).unwrap_or(0.0)),
        })
    }).collect())
}
fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * ((b.1 - a.1).to_radians() / 2.0).sin().powi(2);
    12_742.0 * h.sqrt().asin()
}

/// Ağ hatasını kullanıcının anlayacağı kısa cümleye çevirir; bilinmeyeni olduğu gibi gösterir.
pub fn explain(e: &str) -> String {
    let has = |x: &str| e.contains(x);
    match () {
        _ if e.starts_with("HTTP ") => format!("{} ({})", l("site hata verdi", "the site returned an error"), e.chars().take(8).collect::<String>()),
        _ if has("UnknownHost") || has("Unable to resolve") => l("internet yok ya da adrese ulaşılamadı", "no internet or address not reachable").into(),
        _ if has("SSL") || has("Cert") || has("Trust") => l("güvenli bağlantı kurulamadı; telefonun tarihi doğru mu?", "secure connection failed; is the phone's date right?").into(),
        _ if has("Timeout") || has("timed out") => l("yanıt gelmedi, bağlantı yavaş", "no answer, slow connection").into(),
        _ if has("Permission") || has("EPERM") || has("EACCES") => l("telefon WinKaroid'in internetini kapatmış", "the phone blocks internet for WinKaroid").into(),
        _ if has("Connect") || has("ENETUNREACH") => l("bağlantı kurulamadı", "could not connect").into(),
        _ => e.chars().take(90).collect(),
    }
}

pub fn ago(now: i64, t: i64) -> String {
    let m = (now - t).max(0) / 60_000;
    let en = tr::english();
    match m {
        _ if t == 0 => String::new(),
        0..=1 => l("şimdi", "now").into(),
        2..=59 => format!("{m} {}", l("dk", "min")),
        60..=1439 => format!("{} {}", m / 60, if en { "h" } else { "sa" }),
        _ => format!("{} {}", m / 1440, if en { "d" } else { "gün" }),
    }
}

// ---- çizim ------------------------------------------------------------------------------

pub(crate) fn draw(a: &App, cv: &mut Canvas, t: &Theme) {
    let (s, w) = (a.s, a.w);
    let m = 16.0 * s;
    let p = 1.0 + a.page.min(0.0);
    cv.save();
    if p > 0.0 {
        cv.transform(Mat::translate(-(p * w).round(), 0.0));
        cv.transform(Mat::rotate3d(0.0, p * 0.55, w, a.h / 2.0, w / 2.0, a.h / 2.0, w * 2.4));
    }
    cv.rect(Rect::new(0.0, 0.0, w, a.h), t.bg.a(0.62 * (1.0 - p)));
    let sc = a.feed.shown();
    let mut y = a.top - sc + 8.0 * s;
    y = header(a, cv, t, y, p, sc);
    let wide = w - 2.0 * m;
    let now = a.clock.epoch_ms;
    let first = a.live.cards.iter().find(|c| c.1 && c.0 < 2).map_or(0, |c| c.0);
    for &(k, on) in &a.live.cards {
        if !on {
            continue;
        }
        match k {
            // Arama ve yapay zekâ tek satırdadır; ilk gelen ikisini de çizer.
            0 | 1 => {
                if k != first {
                    continue;
                }
                y = search(a, cv, t, y);
            }
            2 => {
                let Some(wt) = &a.weather else {
                    let r = Rect::new(m, y, wide, 92.0 * s);
                    pose(a, cv, r, Hit::Card(2));
                    let ink = card(a, cv, t, r, false);
                    cv.icon(ic::PARTLY_CLOUDY_DAY, r.x + 36.0 * s, r.cy(), 40.0 * s, ink);
                    cv.paragraph(&widgets::no_weather(a), r.x + 70.0 * s, r.y + 36.0 * s, Light, 16.0 * s, ink, r.w - 84.0 * s, 3);
                    cv.hit(r, Hit::Card(2));
                    cv.restore();
                    y += r.h + GAP * s;
                    continue;
                };
                // Sıcaklık başlıkta yazar; burada yalnız önümüzdeki saatler var.
                let r = Rect::new(m, y, wide, 88.0 * s);
                pose(a, cv, r, Hit::Card(2));
                let ink = card(a, cv, t, r, true);
                let n = 7;
                for (i, h) in wt.hours.iter().skip(1).take(n).enumerate() {
                    let cx = r.x + 6.0 * s + (i as f32 + 0.5) * (r.w - 12.0 * s) / n as f32;
                    let mut mid = |txt: &str, y: f32, f: crate::text::Face, z: f32, c: Color| {
                        let w = cv.measure(txt, f, z * s);
                        cv.text(txt, cx - w / 2.0, y, f, z * s, c);
                    };
                    mid(&format!("{:02}", h.0), r.y + 22.0 * s, Light, 13.0, ink.a(0.85));
                    mid(&widgets::deg(a, h.1), r.y + 77.0 * s, Bold, 15.0, ink);
                    cv.icon(widgets::weather_icon(h.2, (7..19).contains(&h.0)), cx, r.y + 42.0 * s, 25.0 * s, ink);
                }
                cv.hit(r, Hit::Card(2));
                cv.restore();
                y += r.h + GAP * s;
            }
            // Günün özeti başlığın altındadır.
            3 => {}
            4 => {
                y = section(a, cv, t, y, l("Önerilenler", "Suggested"), None);
                let n = 5;
                let z = wide / n as f32;
                for (i, id) in a.smart(n).iter().enumerate() {
                    let Some(k) = a.apps.iter().position(|x| x.id == *id) else { continue };
                    // İlk ve son simge kartların kenarıyla hizalıdır.
                    let cx = m + 26.0 * s + i as f32 * (wide - 52.0 * s) / (n - 1) as f32;
                    let r = Rect::new(cx - z / 2.0, y, z, 82.0 * s);
                    pose(a, cv, r, Hit::App(k));
                    let b = Rect::new(r.cx() - 26.0 * s, r.y + 2.0 * s, 52.0 * s, 52.0 * s);
                    crate::pages::app_plate(a, cv, t, id, b);
                    let name = a.label(id);
                    let tw = cv.measure(name, Light, 12.0 * s).min(z - 6.0 * s);
                    cv.text_fit(name, r.cx() - tw / 2.0, r.y + 71.0 * s, Light, 12.0 * s, t.fg, z - 4.0 * s);
                    cv.hit(r, Hit::App(k));
                    cv.restore();
                }
                y += 90.0 * s;
            }
            5 => {
                let r = Rect::new(m, y, wide, 58.0 * s);
                pose(a, cv, r, Hit::Card(5));
                card(a, cv, t, r, false);
                match &a.rates {
                    Some(x) => {
                        let v = if crate::tr::english() { [("EUR", "USD"), ("GBP", "USD"), ("USD", "JPY"), ("USD", "TRY")] } else { [("USD", "TRY"), ("EUR", "TRY"), ("GBP", "TRY"), ("EUR", "USD")] };
                        for (i, (f, to)) in v.iter().enumerate() {
                            let x0 = r.x + 12.0 * s + i as f32 * (r.w - 12.0 * s) / 4.0;
                            cv.text(&format!("{f}/{to}"), x0, r.y + 22.0 * s, Light, 12.0 * s, t.dim);
                            let n = x.rate(f, to).map_or("-".into(), |v| if v < 10.0 { format!("{v:.3}") } else { format!("{v:.2}") });
                            cv.text(&n, x0, r.y + 46.0 * s, Light, 19.0 * s, t.fg);
                        }
                    }
                    None => {
                        let e = a.live.err.get(&NET_RATES).map_or(l("Kurlar alınıyor…", "Getting rates…").to_string(), |e| widgets::why(a, e));
                        cv.text_fit(&e, r.x + 12.0 * s, r.cy() + 6.0 * s, Light, 15.0 * s, t.dim, r.w - 24.0 * s);
                    }
                }
                cv.hit(r, Hit::Card(5));
                cv.restore();
                y += r.h + GAP * s;
            }
            7 => {
                // Çalan bir şey yoksa yer kaplamaz.
                let n = a.notifs.values().find(|n| n.media);
                if n.is_none() {
                    continue;
                }
                let r = Rect::new(m, y, wide, 74.0 * s);
                let ink = card(a, cv, t, r, false);
                cv.icon(ic::MUSIC_NOTE, r.x + 28.0 * s, r.cy(), 28.0 * s, ink);
                let room = r.w - 198.0 * s;
                cv.text_fit(n.map_or(l("Müzik", "Music"), |n| n.title.as_str()), r.x + 54.0 * s, r.y + 32.0 * s, Bold, 16.0 * s, ink, room);
                cv.text_fit(n.map_or(l("Son oynatıcıyı sürdür", "Resume last player"), |n| n.text.as_str()), r.x + 54.0 * s, r.y + 54.0 * s, Light, 14.0 * s, ink, room);
                for (i, c) in [ic::SKIP_PREVIOUS, ic::PLAY_ARROW, ic::SKIP_NEXT].into_iter().enumerate() {
                    let q = Rect::new(r.x + r.w - (138.0 - i as f32 * 45.0) * s, r.y, 45.0 * s, r.h);
                    pose(a, cv, q, Hit::Media(i as u8));
                    cv.icon(c, q.cx(), q.cy(), 29.0 * s, ink);
                    cv.hit(q, Hit::Media(i as u8));
                    cv.restore();
                }
                y += r.h + GAP * s;
            }
            8 => {
                let v = widgets::todos(&a.live.jobs);
                let n = v.len().min(6);
                if n == 0 {
                    let r = Rect::new(m, y, wide, 48.0 * s);
                    pose(a, cv, r, Hit::Card(8));
                    let ink = card(a, cv, t, r, false);
                    cv.icon(ic::CHECKLIST, r.x + 25.0 * s, r.cy(), 22.0 * s, ink);
                    cv.text_fit(l("Yapılacak ekle", "Add a task"), r.x + 48.0 * s, r.cy() + 6.0 * s, Light, 16.5 * s, ink, r.w - 96.0 * s);
                    cv.icon(ic::ADD, r.x + r.w - 25.0 * s, r.cy(), 23.0 * s, ink);
                    cv.hit(r, Hit::Card(8));
                    cv.restore();
                    y += r.h + GAP * s;
                    continue;
                }
                let r = Rect::new(m, y, wide, (54.0 + n as f32 * 38.0 + if n > 0 { 6.0 } else { 0.0 }) * s);
                let ink = card(a, cv, t, r, false);
                cv.text_fit(l("Yapılacaklar", "To do"), r.x + 14.0 * s, r.y + 33.0 * s, Bold, 16.0 * s, ink, r.w - 70.0 * s);
                let q = Rect::new(r.x, r.y, r.w, 50.0 * s);
                cv.icon(ic::ADD, r.x + r.w - 28.0 * s, r.y + 27.0 * s, 25.0 * s, ink);
                cv.hit(q, Hit::Card(8));
                for (i, (done, x)) in v.iter().take(n).enumerate() {
                    let q = Rect::new(r.x, r.y + (50.0 + i as f32 * 38.0) * s, r.w, 38.0 * s);
                    pose(a, cv, q, Hit::Job(i));
                    let b = Rect::new(q.x + 14.0 * s, q.cy() - 10.0 * s, 20.0 * s, 20.0 * s);
                    cv.frame(b, 1.5 * s, ink);
                    if *done {
                        cv.icon(ic::CHECK, b.cx(), b.cy(), 19.0 * s, ink);
                        cv.fade(0.5);
                    }
                    cv.text_fit(x, b.x + 32.0 * s, q.cy() + 6.0 * s, Light, 16.5 * s, ink, q.w - 60.0 * s);
                    cv.hit(q, Hit::Job(i));
                    cv.restore();
                }
                y += r.h + GAP * s;
            }
            9 => {
                y = section(a, cv, t, y, l("Son depremler", "Earthquakes"), None);
                let v = &a.live.quakes;
                let n = v.len().min(3);
                let row = 56.0 * s;
                let r = Rect::new(m, y, wide, if n == 0 { 60.0 * s } else { n as f32 * row + 26.0 * s });
                pose(a, cv, r, Hit::Card(9));
                let ink = card(a, cv, t, r, false);
                if n == 0 {
                    let e = a.live.err.get(&NET_QUAKE).map_or(l("Bu büyüklükte yeni deprem yok ya da liste alınıyor.", "None at this size, or still loading.").to_string(), |e| widgets::why(a, e));
                    cv.paragraph(&e, r.x + 14.0 * s, r.y + 26.0 * s, Light, 14.5 * s, ink.a(0.8), wide - 28.0 * s, 2);
                }
                for (i, q) in v.iter().take(n).enumerate() {
                    let y = r.y + 4.0 * s + i as f32 * row;
                    if i > 0 {
                        cv.rect(Rect::new(r.x + 14.0 * s, y, wide - 28.0 * s, 1.0 * s), ink.a(0.12));
                    }
                    let c = Color::hex(if q.mag >= 5.0 { 0xe5484d } else if q.mag >= 4.0 { 0xf0a030 } else { 0x6fa8c7 });
                    cv.rect(Rect::new(r.x + 14.0 * s, y + 11.0 * s, 3.0 * s, row - 22.0 * s), c);
                    cv.text(&format!("{:.1}", q.mag), r.x + 26.0 * s, y + 37.0 * s, Light, 25.0 * s, ink);
                    cv.text_fit(&q.place, r.x + 74.0 * s, y + 24.0 * s, Bold, 14.5 * s, ink, wide - 88.0 * s);
                    let far = a.city.as_ref().map(|c| format!("  ·  {} {:.0} km", l("sana", "from you"), km((c.1, c.2), q.at))).unwrap_or_default();
                    cv.text_fit(&format!("{}  ·  {}{far}", a.local_hm(q.when), ago(now, q.when)), r.x + 74.0 * s, y + 43.0 * s, Light, 13.0 * s, ink.a(0.75), wide - 88.0 * s);
                }
                if n > 0 {
                    cv.text(l("Kaynak: AFAD", "Source: AFAD"), r.x + 14.0 * s, r.y + r.h - 9.0 * s, Light, 11.0 * s, ink.a(0.6));
                }
                cv.hit(r, Hit::Card(9));
                cv.restore();
                y += r.h + GAP * s;
            }
            10 => {
                let r = Rect::new(m, y, wide, 220.0 * s);
                pose(a, cv, r, Hit::Card(10));
                let ink = card(a, cv, t, r, true);
                crate::view::month(a, cv, r, ink);
                cv.hit(r, Hit::Card(10));
                cv.restore();
                y += r.h + GAP * s;
            }
            11 => {
                y = section(a, cv, t, y, l("Siteler", "Sites"), None);
                let v = &a.live.sites;
                let n = 5;
                let z = wide / n as f32;
                for i in 0..=v.len() {
                    let q = Rect::new(m + (i % n) as f32 * z, y + (i / n) as f32 * 84.0 * s, z, 84.0 * s);
                    let hit = if i < v.len() { Hit::Site(i) } else { Hit::Card(11) };
                    pose(a, cv, q, hit);
                    let (cx, cy, d) = (q.cx(), q.y + 27.0 * s, 25.0 * s);
                    let name = match v.get(i) {
                        Some((name, _)) => {
                            let k = name.bytes().map(|b| b as usize).sum::<usize>() % 15;
                            let b = Rect::new(cx - d, cy - d, d * 2.0, d * 2.0);
                            cv.tile(b, 9.0 * s, Color::hex(crate::settings::ACCENTS[k].1).mix(t.bg, 0.25), None);
                            let c = name.chars().next().map_or('?', tr::upper).to_string();
                            let tw = cv.measure(&c, Light, 25.0 * s);
                            cv.text(&c, cx - tw / 2.0, cy + 9.0 * s, Light, 25.0 * s, WHITE);
                            name.as_str()
                        }
                        None => {
                            cv.frame(Rect::new(cx - d, cy - d, d * 2.0, d * 2.0), 1.3 * s, t.dim);
                            cv.icon(ic::ADD, cx, cy, 23.0 * s, t.dim);
                            l("Ekle", "Add")
                        }
                    };
                    let tw = cv.measure(name, Light, 12.0 * s).min(z - 6.0 * s);
                    cv.text_fit(name, cx - tw / 2.0, q.y + 69.0 * s, Light, 12.0 * s, t.fg, z - 4.0 * s);
                    cv.hit(q, hit);
                    cv.restore();
                }
                y += (v.len() + 1).div_ceil(n) as f32 * 84.0 * s + 8.0 * s;
            }
            12 => {
                let r = Rect::new(m, y, wide, 66.0 * s);
                pose(a, cv, r, Hit::Card(12));
                let ink = card(a, cv, t, r, false);
                let d = &a.device;
                let v = [
                    (ic::BATTERY_FULL, format!("%{}", a.phone.battery), l("pil", "battery")),
                    (ic::STORAGE, format!("{} GB", d.disk.0 / 1024), l("boş alan", "free")),
                    (ic::MEMORY, format!("{:.1} GB", d.ram.0 as f32 / 1024.0), l("boş bellek", "free RAM")),
                    (ic::WIFI, if a.live.net.up { if a.live.net.wifi { "Wi-Fi".into() } else { l("mobil", "mobile").into() } } else { l("yok", "none").to_string() }, l("ağ", "network")),
                ];
                for (i, (c, big, small)) in v.iter().enumerate() {
                    let x = r.x + 10.0 * s + i as f32 * (r.w - 10.0 * s) / 4.0;
                    cv.icon(*c, x + 12.0 * s, r.y + 24.0 * s, 19.0 * s, ink);
                    cv.text_fit(big, x + 25.0 * s, r.y + 30.0 * s, Light, 16.0 * s, ink, r.w / 4.0 - 30.0 * s);
                    cv.text_fit(small, x + 3.0 * s, r.y + 53.0 * s, Light, 12.0 * s, ink, r.w / 4.0 - 14.0 * s);
                }
                cv.hit(r, Hit::Card(12));
                cv.restore();
                y += r.h + GAP * s;
            }
            _ => {
                y = section(a, cv, t, y, l("Haberler", "News"), Some((ic::REFRESH, Hit::Card(6))));
                if a.cfg.topics {
                    let mut x = m;
                    // Sekmeler ekrana sığacak kadar küçülür.
                    let shown: Vec<usize> = (0..6).filter(|&k| k == 0 || a.live.sources.iter().any(|x| x.on && x.topic as usize == k)).collect();
                    let mut z = 19.0 * s;
                    let gap = |z: f32| z * 0.85;
                    while z > 12.0 * s && shown.iter().map(|&k| cv.measure(topics()[k], Light, z) + gap(z)).sum::<f32>() > wide {
                        z -= 1.0;
                    }
                    for (k, name) in topics().iter().enumerate() {
                        if !shown.contains(&k) {
                            continue;
                        }
                        // Panorama sekmeleri: seçili olan parlak, ötekiler soluk
                        let on = a.live.topic as usize == k;
                        let tw = cv.measure(name, Light, z);
                        let q = Rect::new(x - 5.0 * s, y - 2.0 * s, tw + 14.0 * s, 38.0 * s);
                        pose(a, cv, q, Hit::Topic(k as u8));
                        cv.text(name, x, y + 21.0 * s, Light, z, if on { t.fg } else { t.fg.a(0.45) });
                        if on {
                            cv.rect(Rect::new(x, y + 30.0 * s, tw, 2.5 * s), t.acc);
                        }
                        cv.hit(q, Hit::Topic(k as u8));
                        cv.restore();
                        x += tw + gap(z);
                    }
                    y += 44.0 * s;
                }
                if !a.live.wait.is_empty() {
                    dots(a, cv, Rect::new(m, y - 6.0 * s, wide, 5.0 * s), t.acc);
                }
                if a.headlines().is_empty() {
                    let txt = match (&a.live.news_err, a.live.wait.is_empty(), a.live.sources.iter().any(|s| s.on)) {
                        (_, false, _) => l("Haberler alınıyor…", "Getting news…").to_string(),
                        (_, _, false) => l("Açık kaynak yok. Sağ üstteki ayardan kaynak seç.", "No sources on. Choose some from the settings at the top.").into(),
                        _ if a.cut_off() => l("Telefon WinKaroid'in internetini kapatmış. Hava kartına dokunup açabilirsin.", "The phone blocks internet for WinKaroid. Tap the weather card to fix it.").into(),
                        (Some(e), ..) => format!("{e} {}", l("Yenilemek için oka dokun.", "Tap the arrow to retry.")),
                        _ => l("Haber yok.", "No news.").into(),
                    };
                    let n = cv.paragraph(&txt, m, y + 18.0 * s, Light, 15.5 * s, t.dim, wide, 4);
                    y += (n as f32 * 20.0 + 14.0) * s;
                }
                y = news(a, cv, t, y, now);
            }
        }
    }
    cv.extent2 = y + sc + 20.0 * s + a.bottom;
    cv.mesh(Rect::new(0.0, 0.0, w, a.top * 1.3), 1, 3, |_, y| t.bg.a(0.92 * (1.0 - y * y) * (sc / (30.0 * s)).clamp(0.0, 1.0)));
    cv.restore();
}

/// Kartlar arası boşluk
const GAP: f32 = 14.0;

/// Sayfanın başı: solda gün ve tarih, sağda hava; altında günün özeti
fn header(a: &App, cv: &mut Canvas, t: &Theme, mut y: f32, p: f32, sc: f32) -> f32 {
    let (s, w, m) = (a.s, a.w, 16.0 * a.s);
    let on = |k: u8| a.live.cards.iter().any(|c| *c == (k, true));
    // Büyük başlık sayfadan yavaş kayar, geriden gelir.
    let (dx, dy, k) = (p * w * 0.45, sc.max(0.0) * 0.25, 1.0 - sc / (150.0 * s));
    let date = format!("{} {}, {}", a.clock.day, tr::month(a.clock.month), tr::day(a.clock.wday));
    // Arama satırı yoksa sayfa ayarının düğmesi başlıkta durur.
    let tune = !on(0) && !on(1);
    let right = w - m - if tune { 46.0 * s } else { 0.0 };
    let mut room = right - m;
    let weather = a.weather.as_ref().filter(|_| on(2));
    if let Some(wt) = weather {
        let big = widgets::deg(a, wt.temp);
        let tw = cv.measure(&big, Light, 46.0 * s);
        let side = tw + 52.0 * s;
        let r = Rect::new(right - w * 0.42, y, w * 0.42, 76.0 * s);
        pose(a, cv, r, Hit::Card(2));
        cv.text(&big, right - tw, y + 46.0 * s + dy, Light, 46.0 * s, t.fg.a(k));
        cv.icon(widgets::weather_icon(wt.code, (7..19).contains(&a.clock.hour)), right - tw - 28.0 * s, y + 30.0 * s + dy, 40.0 * s, t.fg.a(k));
        let city = a.city.as_ref().map_or("", |c| c.0.split(',').next().unwrap_or(""));
        let txt = if city.is_empty() { wx::describe(wt.code).to_string() } else { format!("{city} · {}", wx::describe(wt.code)) };
        let max = w * 0.46;
        let tw = cv.measure(&txt, Light, 14.5 * s).min(max);
        cv.text_fit(&txt, right - tw, y + 74.0 * s + dy, Light, 14.5 * s, t.fg.a(0.8 * k.max(0.0)), max + 1.0);
        cv.hit(r, Hit::Card(2));
        cv.restore();
        room -= side.max(tw) + 10.0 * s;
    }
    if a.cfg.feed_title {
        cv.text_fit(l("Bugün", "Today"), m - 2.0 * s + dx, y + 46.0 * s + dy, Light, 46.0 * s, t.fg.a(k), room);
        cv.text_fit(&date, m + dx * 0.6, y + 74.0 * s + dy, Bold, 14.5 * s, t.acc.mix(t.fg, 0.35).a(k), room);
    } else {
        cv.text_fit(tr::day(a.clock.wday), m + dx * 0.6, y + 40.0 * s + dy, Light, 26.0 * s, t.fg.a(k), room);
        cv.text_fit(&format!("{} {}", a.clock.day, tr::month(a.clock.month)), m + dx * 0.6, y + 74.0 * s + dy, Bold, 14.5 * s, t.acc.mix(t.fg, 0.35).a(k), room);
    }
    if tune {
        tune_key(a, cv, t, Rect::new(w - m - 38.0 * s, y + 10.0 * s, 44.0 * s, 48.0 * s));
    }
    y += 94.0 * s;
    let txt = if on(3) { a.brief_with(weather.is_none() && a.weather.is_some()) } else { String::new() };
    if !txt.is_empty() {
        let wide = w - 2.0 * m;
        let n = cv.paragraph(&txt, m, y + 14.0 * s, Light, 16.0 * s, t.fg.a(0.92), wide, 4) as f32;
        cv.hit(Rect::new(m, y - 4.0 * s, wide, n * 20.5 * s + 8.0 * s), Hit::Card(3));
        y += n * 20.5 * s + 10.0 * s;
    }
    y
}

fn tune_key(a: &App, cv: &mut Canvas, t: &Theme, r: Rect) {
    pose(a, cv, r, Hit::Card(TUNE));
    cv.icon(ic::TUNE, r.cx(), r.cy(), 24.0 * a.s, t.fg);
    cv.hit(r, Hit::Card(TUNE));
    cv.restore();
}
/// Sayfa ayarını açan düğme (kart numarası değil)
const TUNE: u8 = 99;

/// Tek satır: arama kutusu, yapay zekâ düğmesi, sayfa ayarı
fn search(a: &App, cv: &mut Canvas, t: &Theme, y: f32) -> f32 {
    let (s, m) = (a.s, 16.0 * a.s);
    let on = |k: u8| a.live.cards.iter().any(|c| *c == (k, true));
    let h = 50.0 * s;
    let end = a.w - m - 44.0 * s;
    let both = on(0) && on(1);
    let ai = [t.acc, t.acc.mix(Color::hsl(0.78, 0.6, 0.5), 0.55), t.acc, t.acc.mix(Color::hsl(0.92, 0.6, 0.5), 0.55)];
    if on(0) {
        let r = Rect::new(m, y, end - m - if both { h + 6.0 * s } else { 0.0 }, h);
        pose(a, cv, r, Hit::Card(0));
        let ink = match a.cfg.feed_style {
            0 => {
                cv.tile(r, if both { 0.0 } else { 12.0 * s }, t.fg, None);
                t.bg
            }
            _ => card(a, cv, t, r, false),
        };
        cv.icon(ic::SEARCH, r.x + 25.0 * s, r.cy(), 23.0 * s, ink);
        let e = ENGINES[(a.cfg.engine as usize).min(ENGINES.len() - 1)].0;
        let txt = if tr::english() { format!("Search with {e}") } else { format!("{e} ile ara") };
        cv.text_fit(&txt, r.x + 47.0 * s, r.cy() + 6.5 * s, Light, 18.0 * s, ink, r.w - 56.0 * s);
        cv.hit(r, Hit::Card(0));
        cv.restore();
    }
    if on(1) {
        let r = if both { Rect::new(end - h, y, h, h) } else { Rect::new(m, y, end - m, h) };
        pose(a, cv, r, Hit::Card(1));
        let ink = if a.cfg.feed_style == 0 {
            cv.tile4(r, 12.0 * s, ai, None);
            WHITE
        } else {
            card(a, cv, t, r, false)
        };
        cv.icon(ic::AUTO_AWESOME, r.x + 25.0 * s, r.cy(), 24.0 * s, ink);
        if !both {
            let txt = match a.service() {
                Some((_, x)) => format!("{} {}", x.name, l("ile konuş", "is ready")),
                None => l("Yapay zekâya sor", "Ask AI").into(),
            };
            cv.text_fit(&txt, r.x + 47.0 * s, r.cy() + 6.5 * s, Light, 18.0 * s, ink, r.w - 56.0 * s);
        }
        cv.hit(r, Hit::Card(1));
        cv.restore();
    }
    tune_key(a, cv, t, Rect::new(end + 2.0 * s, y, 48.0 * s, h));
    y + h + GAP * s
}

/// Bölüm başlığı ve istenirse sağında düğme; altındaki içeriğin başlangıcını döndürür.
fn section(a: &App, cv: &mut Canvas, t: &Theme, y: f32, txt: &str, key: Option<(char, Hit)>) -> f32 {
    let (s, m) = (a.s, 16.0 * a.s);
    cv.text_fit(txt, m, y + 27.0 * s, Light, 24.0 * s, t.fg, a.w - 2.0 * m - 50.0 * s);
    if let Some((c, hit)) = key {
        let q = Rect::new(a.w - m - 36.0 * s, y - 2.0 * s, 48.0 * s, 44.0 * s);
        pose(a, cv, q, hit);
        cv.icon(c, q.cx(), q.cy(), 23.0 * s, t.fg);
        cv.hit(q, hit);
        cv.restore();
    }
    y + 42.0 * s
}

/// Kart zemini; üstüne yazılacak rengi döndürür.
fn card(a: &App, cv: &mut Canvas, t: &Theme, r: Rect, strong: bool) -> Color {
    let s = a.s;
    match a.cfg.feed_style {
        0 if strong => {
            cv.tile(r, 14.0 * s, t.acc, None);
            return crate::ground::ink(t.acc);
        }
        2 => {
            cv.rect(Rect::new(r.x, r.y, r.w, 1.2 * s), t.fg.a(0.25));
            cv.rect(Rect::new(r.x, r.y + r.h, r.w, 1.2 * s), t.fg.a(0.25));
        }
        1 => {
            cv.tile(r, 14.0 * s, t.fg.a(0.13), None);
            cv.frame(r, 1.0 * s, t.fg.a(0.20));
        }
        _ => cv.tile(r, 14.0 * s, t.bg.mix(t.fg, 0.16).a(0.82), None),
    }
    t.fg
}

fn picture(a: &App, cv: &mut Canvas, x: &News, pic: Rect) {
    match a.live.shots.get(&x.image) {
        Some(z) => {
            let k = (pic.w / z.w).max(pic.h / z.h);
            let (u, v) = ((1.0 - pic.w / (z.w * k)) / 2.0, (1.0 - pic.h / (z.h * k)) / 2.0);
            cv.image(Tex::News(z.slot), pic, [u, v, 1.0 - u, 1.0 - v], WHITE, false);
        }
        None => {
            let c = Color::hex(crate::settings::ACCENTS[(x.source.len() * 7 + x.source.bytes().map(|b| b as usize).sum::<usize>()) % 15].1);
            cv.mesh(pic, 1, 1, |u, v| c.mix(Color::hex(0x101010), 0.15 + (u + v) * 0.2));
            let c = x.source.chars().next().unwrap_or('?').to_string();
            let z = pic.h * 0.6;
            let tw = cv.measure(&c, Light, z);
            cv.text(&c, pic.cx() - tw / 2.0, pic.cy() + z * 0.36, Light, z, WHITE.a(0.55));
        }
    }
}

/// Haberler: karışık (bir büyük, iki küçük), liste, hep büyük ya da ızgara
fn news(a: &App, cv: &mut Canvas, t: &Theme, mut y: f32, now: i64) -> f32 {
    let (s, m) = (a.s, 16.0 * a.s);
    let (g, wide) = (10.0 * s, a.w - 2.0 * m);
    let half = (wide - g) / 2.0;
    let list = a.headlines();
    let foot = |x: &News| format!("{}  {}", x.source, ago(now, x.when));
    let col = t.acc.mix(t.fg, 0.35);
    let mut i = 0;
    while i < list.len() {
        if a.cfg.news_look == 1 {
            let x = &a.live.news[list[i]];
            let r = Rect::new(m, y, wide, 88.0 * s);
            if r.y < a.h && r.y + r.h > 0.0 {
                let hit = Hit::News(list[i]);
                pose(a, cv, r, hit);
                let pic = Rect::new(r.x + r.w - 96.0 * s, r.y + 6.0 * s, 96.0 * s, 74.0 * s);
                picture(a, cv, x, pic);
                cv.paragraph(&x.title, r.x, r.y + 21.0 * s, Light, 16.0 * s, t.fg, r.w - 110.0 * s, 3);
                cv.text_fit(&foot(x), r.x, r.y + 79.0 * s, Bold, 11.0 * s, col, r.w - 110.0 * s);
                cv.hit(r, hit);
                cv.restore();
            }
            y += r.h + 4.0 * s;
            i += 1;
            continue;
        }
        let big = match a.cfg.news_look {
            2 => true,
            3 => i + 1 >= list.len(),
            _ => i % 5 == 0 || i + 1 >= list.len(),
        };
        let n = if big { 1 } else { 2 };
        let (w, ph, h) = if big { (wide, wide * 0.52, wide * 0.52 + 66.0 * s) } else { (half, half * 0.6, half * 0.6 + 96.0 * s) };
        for k in 0..n {
            let x = &a.live.news[list[i + k]];
            let r = Rect::new(m + k as f32 * (w + g), y, w, h);
            if r.y > a.h || r.y + r.h < 0.0 {
                continue;
            }
            let hit = Hit::News(list[i + k]);
            pose(a, cv, r, hit);
            cv.rect(r, t.bg.mix(t.fg, 0.10).a(0.92));
            picture(a, cv, x, Rect::new(r.x, r.y, w, ph));
            let z = if big { 17.0 } else { 14.5 } * s;
            cv.paragraph(&x.title, r.x + 10.0 * s, r.y + ph + 21.0 * s, Light, z, t.fg, w - 20.0 * s, if big { 2 } else { 3 });
            cv.text_fit(&foot(x), r.x + 10.0 * s, r.y + r.h - 8.0 * s, Bold, 11.0 * s, col, w - 20.0 * s);
            cv.hit(r, hit);
            cv.restore();
        }
        y += h + g;
        i += n;
    }
    y
}

/// Windows Phone'daki gibi soldan sağa akan yükleme noktaları
pub(crate) fn dots(a: &App, cv: &mut Canvas, r: Rect, c: Color) {
    for i in 0..5 {
        let f = ((a.now * 0.42 - i as f64 * 0.045).rem_euclid(1.0)) as f32;
        // Ortada yavaşlar, kenarlarda hızlanır.
        let u = f * 2.0 - 1.0;
        let x = 0.5 + u * u * u * 0.42 + u * 0.10;
        let fade = (1.0 - u.abs()).min(0.2) * 5.0;
        cv.disc(r.x + r.w * x, r.cy(), r.h * 0.5, c.a(fade));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quakes_and_addresses() {
        let v = quakes(r#"[{"eventID":"1","location":"Ege Denizi","latitude":"35.6","longitude":"26.7","depth":"10","magnitude":"4","date":"2026-12-30T06:25:46"}]"#).unwrap();
        assert_eq!((v[0].mag, v[0].when), (4.0, 1_798_611_946_000));
        assert!(quakes("{}").is_none() && quakes("[]").unwrap().is_empty());
        assert!((km((41.01, 28.98), (39.93, 32.85)) - 350.0).abs() < 10.0, "İstanbul - Ankara");
        assert_eq!(address("trthaber.com/spor").as_deref(), Some("https://trthaber.com/spor"));
        assert!(address("hava kaç derece").is_none() && address("3.5").is_none() && address("merhaba").is_none());
    }
    #[test]
    fn reads_rss_and_atom() {
        let rss = r#"<rss><channel><title>Kaynak</title><image><url>https://x/logo.png</url></image>
        <item><title><![CDATA[Vapur &amp; tren "saatleri" değişti]]></title><link> https://x/1 </link><pubDate>Wed, 30 Dec 2026 09:10:00 +0300</pubDate><imageUrl>http://x/1.jpg</imageUrl></item>
        <item><title>&#214;ğle &quot;arası&quot;</title><link><![CDATA[https://x/2]]></link><description>&lt;p&gt;&lt;img src=&quot;https://x/2.jpg&quot;&gt;</description><pubDate>30 Dec 2026 06:10 GMT</pubDate></item>
        <item><title>Resimsiz</title><link>https://x/3</link><image>https://x/3.jpg</image></item>
        <item><title>Bağlantısız</title></item></channel></rss>"#;
        let v = parse_news(rss, "Kaynak");
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].title.as_str(), v[0].link.as_str(), v[0].image.as_str()), ("Vapur & tren \"saatleri\" değişti", "https://x/1", "https://x/1.jpg"));
        assert_eq!(v[0].when, v[1].when, "saat dilimi hesaba katılmalı");
        assert_eq!((v[1].title.as_str(), v[1].image.as_str(), v[2].image.as_str()), ("Öğle \"arası\"", "https://x/2.jpg", "https://x/3.jpg"));
        let atom = r#"<feed><entry><title type="html">Bir</title><link rel="alternate" href="https://y/1"/><published>2026-12-30T09:10:00+03:00</published><enclosure url="https://y/1.jpg" type="image/jpeg"/></entry></feed>"#;
        let n = parse_news(atom, "y");
        assert_eq!((n[0].link.as_str(), n[0].image.as_str(), n[0].when), ("https://y/1", "https://y/1.jpg", v[0].when));
        for bad in ["", "<item", "<item><title>x", "<html>&&&;&#99999999;</html>", "<item><title>&</title><link>https://a</link></item>"] {
            parse_news(bad, "");
        }
    }
}
