//! Mağaza uygulamalarını çalıştıran kapalı kutu. Uygulama, `karo-kit` ile yazılmış bir WASM dosyasıdır;
//! yalnız buradaki işlevleri çağırabilir, telefonun geri kalanını göremez.
use crate::app::{Action, App, Ask, Page, Touch};
use crate::canvas::{Canvas, Color, Rect, Tex, TexOp, WHITE};
use crate::text::Face::{Bold, Light};
use crate::weather::Json;
use std::collections::BTreeMap;
use wasmi::{Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

/// Uygulama kimliği: "karo:u:<ad>"
pub const MINI: &str = "karo:u:";
pub const SHOP: &str = "karo:magaza";
/// Kit sürümü; daha yenisini isteyen uygulama kurulmaz.
pub const API: u32 = 7;
/// Mağaza uygulamalarının internet istekleri (aynı anda en çok dört)
pub const NET_MINI: u8 = 24;
pub const NET_MINI_END: u8 = 27;
/// Bir yanıtın en çok boyu
const NET_MAX: usize = 3 << 20;
/// Resim yeri sayısı
pub const SLOTS: u32 = 64;
/// Mağaza paketlerinin imzasını doğrulayan açık anahtar (`anahtar/magaza.key` gizli olanıdır)
const PUBLIC: [u8; 32] = *include_bytes!("../assets/magaza.pub");
/// Bir çağrıda işletilebilecek adım: sonsuz döngü ana ekranı kilitlemesin
const FUEL: u64 = 120_000_000;
const MEMORY: usize = 32 << 20;
const KV_MAX: usize = 256 << 10;
/// Not düzenleyen uygulamanın deposu
const KV_NOTES: usize = 6 << 20;

/// Mağazadaki bir uygulamanın tanıtımı; paketin içinde de aynısı durur.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub ver: crate::update::Version,
    name: [String; 2],
    short: [String; 2],
    long: [String; 2],
    news: [String; 2],
    pub by: String,
    pub game: bool,
    pub web: bool,
    /// Fotoğraf ve videolara erişir
    pub photos: bool,
    /// Döviz kurlarını okur
    pub rates: bool,
    /// Yalnız bu sunuculara bağlanabilir (alt alan adları içinde)
    pub hosts: Vec<String>,
    /// İnternet yayını çalar
    pub audio: bool,
    /// Seçili şehri bilir
    pub city: bool,
    /// Yazı düzenleyici sayfası açar (ağa bağlanamaz)
    pub editor: bool,
    pub color: Color,
    pub icon: String,
    pub api: u32,
    /// Mağazadaki ekran görüntüsü sayısı
    pub shots: u8,
    /// Bayt
    pub size: u32,
}
fn both(j: &Json, k: &str, max: usize) -> [String; 2] {
    ["tr", "en"].map(|n| j.get(n).and_then(|x| x.get(k)).and_then(Json::text).unwrap_or("").chars().take(max).collect())
}
impl Card {
    pub fn parse(j: &Json) -> Option<Card> {
        let t = |k: &str| j.get(k).and_then(Json::text).unwrap_or("").to_string();
        let id = t("id");
        if id.is_empty() || id.len() > 24 || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            return None;
        }
        let yes = |k: &str| matches!(j.get(k), Some(Json::Bool(true)));
        let n = |k: &str| j.get(k).and_then(Json::num).unwrap_or(0.0) as u32;
        let c = Card {
            id, ver: crate::update::version(&t("ver"))?, name: both(j, "name", 24), short: both(j, "short", 90), long: both(j, "long", 1200),
            news: both(j, "news", 400), by: t("by").chars().take(40).collect(), game: t("kind") == "game", web: yes("web"), photos: yes("photos"), rates: yes("rates"), audio: yes("audio"), city: yes("city"), editor: yes("editor"),
            hosts: j.get("hosts").map(|h| h.list().iter().filter_map(Json::text).map(String::from).take(8).collect()).unwrap_or_default(),
            color: Color::hex(u32::from_str_radix(&t("color"), 16).unwrap_or(0x5a6773)), icon: t("icon"), api: n("api").max(1), shots: n("shots").min(6) as u8, size: n("size"),
        };
        (!c.name[0].is_empty()).then_some(c)
    }
    fn say<'a>(&self, v: &'a [String; 2]) -> &'a str {
        if crate::tr::english() && !v[1].is_empty() { &v[1] } else { &v[0] }
    }
    pub fn name(&self) -> &str {
        self.say(&self.name)
    }
    pub fn short(&self) -> &str {
        self.say(&self.short)
    }
    pub fn long(&self) -> &str {
        self.say(&self.long)
    }
    pub fn news(&self) -> &str {
        self.say(&self.news)
    }
    pub fn app(&self) -> String {
        format!("{MINI}{}", self.id)
    }
}

pub fn b64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char });
        }
    }
    s
}
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    let mut v = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.chunks(4) {
        let mut n = 0u32;
        for b in c {
            n = n << 6 | match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            } as u32;
        }
        n <<= 6 * (4 - c.len());
        v.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(v)
}

/// Paket dört satırdır: "WKA1", tanıtım (JSON), WASM (base64), ilk üç satırın ed25519 imzası (base64).
pub fn open_pack(s: &str) -> Result<(Card, Vec<u8>), &'static str> {
    let bad = crate::tr::l("paket bozuk", "the package is damaged");
    let s = s.trim_end_matches('\n');
    let (body, sig) = s.rsplit_once('\n').ok_or(bad)?;
    let sig = unb64(sig).and_then(|v| ed25519_compact::Signature::from_slice(&v).ok()).ok_or(bad)?;
    if ed25519_compact::PublicKey::new(PUBLIC).verify(body, &sig).is_err() {
        return Err(crate::tr::l("imza tutmuyor, kurulmadı", "the signature does not match, not installed"));
    }
    let mut l = body.split('\n');
    let (Some("WKA1"), Some(info), Some(code), None) = (l.next(), l.next(), l.next(), l.next()) else { return Err(bad) };
    let card = Json::parse(info).as_ref().and_then(Card::parse).ok_or(bad)?;
    Ok((card, unb64(code).ok_or(bad)?))
}

// ---- uygulamanın çağırabildikleri ------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum WebCmd {
    Load(String),
    /// Sayfanın ekrandaki yeri (piksel); `None`: gizle
    Place(Option<[i32; 4]>),
    Back,
    Forward,
    Reload,
    Stop,
    Erase,
    Find(String),
    Options(String),
    Download(String),
    /// Sekmeye geç (yoksa aç), sekmeyi kapat
    Tab(u32),
    Close(u32),
    Share(String),
    /// Ağa kapalı düzenleme sayfası (HTML)
    Edit(String),
    /// Klavyeyi aç
    Keys,
    /// Düzenleyiciye sorar; yanıtı 18 numaralı haberle gelir
    Pull(String),
    /// Sayfada çalışacak betik (yalnız imzalı uygulamanın kendi metni)
    Script(String),
    /// Öndeki sayfanın küçük resmi, verilen yere
    Shot(u8),
}
/// Fotoğraf arşivi; yalnız "photos" izni olan uygulama kullanır.
#[derive(Clone, Debug, PartialEq)]
pub enum MediaCmd {
    /// İzin varsa listeyi, yoksa izin durumunu bildirir
    List,
    Permit,
    /// Resmi açar: (yer, kimlik, en uzun kenar, düzenleme)
    Load(u8, i64, u32, String),
    Share(i64),
    /// Çöp kutusuna; son onayı Android sorar
    Delete(i64),
    /// Duvar kağıdı gibi kullan
    Attach(i64),
    Open(i64),
    /// Düzenlenmiş kopyayı kaydeder
    Save(i64, String),
}
/// Telefonun web motorundan gelen haber: kit'teki `Web` ile aynı sıra
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebNews {
    pub kind: u32,
    pub n: u32,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Alarm {
    At(u32, u32, String),
    In(u32, String),
    Show,
}
enum Out {
    Fetch(u32, String),
    Radio(String, String),
    Alarms(String),
    Tone(String),
    Board(String, crate::live::Board),
    Pin(String),
    Permit(u32),
    Locate,
    Alarm(Alarm),
    Share(String),
    Haptic,
    Close,
    Ask(u32, u8, String, String),
    Open(String),
    Toast(String),
    Web(WebCmd),
    Copy(String),
    Media(MediaCmd),
    Rates,
}
struct Host {
    /// Yalnız `wk_frame` sürerken geçerli tuval adresi, yoksa 0
    cv: usize,
    s: f32,
    num: [f64; 18],
    seed: u64,
    out: Vec<Out>,
    wake: f32,
    kv: BTreeMap<String, String>,
    dirty: bool,
    web: bool,
    editor: bool,
    photos: bool,
    country: String,
    hosts: Vec<String>,
    audio: bool,
    city: String,
    has_city: bool,
    rates: String,
    clips: u32,
    drawn: u32,
    limits: StoreLimits,
}
impl Host {
    /// Ölçekli tuval; kare başına çizim sayısı sınırlıdır.
    fn cv(&mut self) -> Option<(&mut Canvas, f32)> {
        self.drawn += 1;
        if self.cv == 0 || self.drawn > 8000 {
            return None;
        }
        // Güvenli: adres `Running::frame` içinde ayarlanır ve dönüşte sıfırlanır; tek iş parçacığı kullanır.
        Some((unsafe { &mut *(self.cv as *mut Canvas) }, self.s))
    }
}
fn fin(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-9000.0, 9000.0) } else { 0.0 }
}
fn rect(x: f32, y: f32, w: f32, h: f32, s: f32) -> Rect {
    Rect::new(fin(x) * s, fin(y) * s, fin(w).max(0.0) * s, fin(h).max(0.0) * s)
}
fn rgba(c: u32) -> Color {
    Color((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}
type C<'a> = Caller<'a, Host>;
fn bytes(c: &C, p: u32, n: u32) -> Vec<u8> {
    let Some(Extern::Memory(m)) = c.get_export("memory") else { return vec![] };
    let (p, n) = (p as usize, (n as usize).min(KV_NOTES));
    m.data(c).get(p..p.saturating_add(n)).unwrap_or(&[]).to_vec()
}
fn words(c: &C, p: u32, n: u32) -> String {
    String::from_utf8_lossy(&bytes(c, p, n)).chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect()
}
fn line(c: &C, p: u32, n: u32) -> String {
    words(c, p, n.min(2000)).replace('\n', " ")
}

/// Adres, izinli sunuculardan birinde ya da alt alan adında mı
fn allowed(hosts: &[String], u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    let h = rest.split(['/', '?', '#']).next().unwrap_or("");
    !h.contains(['@', ':', '\\']) && hosts.iter().any(|a| h == a || h.strip_suffix(a.as_str()).is_some_and(|x| x.ends_with('.')))
}
fn link(l: &mut Linker<Host>) -> Result<(), wasmi::errors::LinkerError> {
    const M: &str = "wk";
    l.func_wrap(M, "fill", |mut c: C, x: f32, y: f32, w: f32, h: f32, k: u32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.rect(rect(x, y, w, h, s), rgba(k));
        }
    })?;
    l.func_wrap(M, "tile", |mut c: C, x: f32, y: f32, w: f32, h: f32, cut: f32, k: u32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.tile(rect(x, y, w, h, s), fin(cut).clamp(0.0, 60.0) * s, rgba(k), None);
        }
    })?;
    l.func_wrap(M, "disc", |mut c: C, x: f32, y: f32, r: f32, k: u32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.disc(fin(x) * s, fin(y) * s, fin(r).max(0.0) * s, rgba(k));
        }
    })?;
    l.func_wrap(M, "ring", |mut c: C, x: f32, y: f32, r: f32, t: f32, k: u32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.ring(fin(x) * s, fin(y) * s, fin(r).max(0.0) * s, fin(t).max(0.0) * s, rgba(k));
        }
    })?;
    l.func_wrap(M, "line", |mut c: C, x: f32, y: f32, a: f32, b: f32, t: f32, k: u32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.line((fin(x) * s, fin(y) * s), (fin(a) * s, fin(b) * s), fin(t).max(0.0) * s, rgba(k));
        }
    })?;
    l.func_wrap(M, "poly", |mut c: C, p: u32, n: u32, k: u32| {
        // Dışbükey çokgen: x, y çiftleri (f32)
        let b = bytes(&c, p, n.min(128).saturating_mul(8));
        if let Some((cv, s)) = c.data_mut().cv() {
            let v: Vec<f32> = b.chunks_exact(4).map(|x| fin(f32::from_le_bytes([x[0], x[1], x[2], x[3]])) * s).collect();
            if v.len() >= 6 {
                cv.poly(&v.chunks_exact(2).map(|p| (p[0], p[1])).collect::<Vec<_>>(), rgba(k));
            }
        }
    })?;
    l.func_wrap(M, "text", |mut c: C, p: u32, n: u32, x: f32, y: f32, z: f32, b: u32, k: u32, max: f32| -> f32 {
        let t = line(&c, p, n);
        let Some((cv, s)) = c.data_mut().cv() else { return 0.0 };
        let face = if b > 0 { Bold } else { Light };
        cv.text_fit(&t, fin(x) * s, fin(y) * s, face, fin(z).clamp(4.0, 200.0) * s, rgba(k), fin(max).max(0.0) * s) / s
    })?;
    l.func_wrap(M, "measure", |mut c: C, p: u32, n: u32, z: f32, b: u32| -> f32 {
        let t = line(&c, p, n);
        let Some((cv, s)) = c.data_mut().cv() else { return 0.0 };
        cv.measure(&t, if b > 0 { Bold } else { Light }, fin(z).clamp(4.0, 200.0) * s) / s
    })?;
    l.func_wrap(M, "para", |mut c: C, p: u32, n: u32, x: f32, y: f32, z: f32, b: u32, k: u32, max: f32, lines: u32| -> u32 {
        let t = words(&c, p, n.min(8000));
        let Some((cv, s)) = c.data_mut().cv() else { return 0 };
        let face = if b > 0 { Bold } else { Light };
        cv.paragraph(&t, fin(x) * s, fin(y) * s, face, fin(z).clamp(4.0, 200.0) * s, rgba(k), fin(max).max(20.0) * s, lines.min(200) as usize) as u32
    })?;
    l.func_wrap(M, "icon", |mut c: C, p: u32, n: u32, x: f32, y: f32, z: f32, k: u32| {
        let t = line(&c, p, n.min(40));
        if let (Some(i), Some((cv, s))) = (crate::icons::named(&t), c.data_mut().cv()) {
            cv.icon(i, fin(x) * s, fin(y) * s, fin(z).clamp(4.0, 200.0) * s, rgba(k));
        }
    })?;
    l.func_wrap(M, "clip", |mut c: C, x: f32, y: f32, w: f32, h: f32| {
        if c.data().clips < 16 {
            if let Some((cv, s)) = c.data_mut().cv() {
                cv.save();
                cv.clip(rect(x, y, w, h, s));
                c.data_mut().clips += 1;
            }
        }
    })?;
    l.func_wrap(M, "unclip", |mut c: C| {
        if c.data().clips > 0 {
            if let Some((cv, _)) = c.data_mut().cv() {
                cv.restore();
                c.data_mut().clips -= 1;
            }
        }
    })?;
    l.func_wrap(M, "num", |mut c: C, k: u32| -> f64 {
        let h = c.data_mut();
        if k == 10 {
            // xorshift: oyunlar için yeter, şifreleme için değildir
            h.seed ^= h.seed << 13;
            h.seed ^= h.seed >> 7;
            h.seed ^= h.seed << 17;
            return (h.seed >> 32) as f64;
        }
        h.num.get(k as usize).copied().unwrap_or(0.0)
    })?;
    l.func_wrap(M, "wake", |mut c: C, s: f32| {
        let h = c.data_mut();
        h.wake = h.wake.min(if s.is_finite() { s.max(0.0) } else { f32::MAX });
    })?;
    fn push(mut c: C, o: Out) {
        let v = &mut c.data_mut().out;
        if v.len() < 64 {
            v.push(o);
        }
    }
    l.func_wrap(M, "haptic", |c: C| push(c, Out::Haptic))?;
    l.func_wrap(M, "close", |c: C| push(c, Out::Close))?;
    l.func_wrap(M, "get", |mut c: C, k: u32, kn: u32, p: u32, cap: u32| -> i32 {
        let k = words(&c, k, kn.min(64));
        let Some(v) = c.data().kv.get(&k).cloned() else { return -1 };
        let Some(Extern::Memory(m)) = c.get_export("memory") else { return -1 };
        if v.len() <= cap as usize && m.write(&mut c, p as usize, v.as_bytes()).is_err() {
            return -1;
        }
        v.len() as i32
    })?;
    l.func_wrap(M, "set", |mut c: C, k: u32, kn: u32, p: u32, n: u32| {
        let (k, v) = (words(&c, k, kn.min(64)), String::from_utf8_lossy(&bytes(&c, p, n)).into_owned());
        let h = c.data_mut();
        let used: usize = h.kv.iter().filter(|x| *x.0 != k).map(|x| x.0.len() + x.1.len()).sum();
        let cap = if h.editor { KV_NOTES } else { KV_MAX };
        if used + k.len() + v.len() <= cap && h.kv.get(&k) != Some(&v) {
            h.kv.insert(k, v);
            h.dirty = true;
        }
    })?;
    l.func_wrap(M, "ask", |c: C, id: u32, kind: u32, t: u32, tn: u32, h: u32, hn: u32| {
        let o = Out::Ask(id, if kind >= 10 { kind.min(10 + crate::feed::ENGINES.len() as u32 - 1) } else { kind.min(2) } as u8, line(&c, t, tn), line(&c, h, hn.min(200)));
        push(c, o)
    })?;
    l.func_wrap(M, "open", |c: C, p: u32, n: u32| {
        let o = Out::Open(line(&c, p, n));
        push(c, o)
    })?;
    l.func_wrap(M, "toast", |c: C, p: u32, n: u32| {
        let o = Out::Toast(line(&c, p, n.min(300)));
        push(c, o)
    })?;
    l.func_wrap(M, "fetch", |mut c: C, id: u32, p: u32, n: u32| {
        let u = line(&c, p, n);
        // Bildirimde yazmayan sunucuya gidilmez.
        if allowed(&c.data().hosts, &u) {
            c.data_mut().wake = 1.0;
            push(c, Out::Fetch(id, u));
        }
    })?;
    l.func_wrap(M, "radio", |c: C, p: u32, n: u32| {
        let u = line(&c, p, n);
        if c.data().audio && (u.is_empty() || u.starts_with("https://")) {
            push(c, Out::Radio(u, String::new()));
        }
    })?;
    // Adresler satır satır: biri açılmazsa sıradaki denenir.
    l.func_wrap(M, "station", |c: C, p: u32, n: u32, t: u32, tn: u32| {
        let (u, t) = (words(&c, p, n.min(6000)), line(&c, t, tn.min(200)));
        if c.data().audio && u.lines().all(|u| u.starts_with("https://") || u.starts_with("http://")) {
            push(c, Out::Radio(u, t));
        }
    })?;
    l.func_wrap(M, "alarms", |c: C, p: u32, n: u32| {
        let s = String::from_utf8_lossy(&bytes(&c, p, n.min(20_000))).into_owned();
        push(c, Out::Alarms(s))
    })?;
    l.func_wrap(M, "tone", |c: C, p: u32, n: u32| {
        let s = line(&c, p, n);
        push(c, Out::Tone(s))
    })?;
    // Ana sayfadaki karonun yazısı; boşsa karo eski hâline döner.
    l.func_wrap(M, "board", |c: C, k: u32, kn: u32, color: u32, p: u32, n: u32| {
        let k: String = line(&c, k, kn.min(24)).chars().filter(char::is_ascii_alphanumeric).collect();
        let s = words(&c, p, n.min(2000));
        let (title, text) = s.split_once('\n').unwrap_or((&s, ""));
        let b = crate::live::Board { color: (color > 0).then_some(rgba(color)), title: title.chars().take(80).collect(), text: text.chars().take(600).collect() };
        push(c, Out::Board(k, b))
    })?;
    l.func_wrap(M, "pin", |c: C, k: u32, kn: u32| {
        let k: String = line(&c, k, kn.min(24)).chars().filter(char::is_ascii_alphanumeric).collect();
        push(c, Out::Pin(k))
    })?;
    l.func_wrap(M, "permit", |c: C, b: u32| push(c, Out::Permit(b & crate::app::perm::ALL)))?;
    l.func_wrap(M, "locate", |c: C| {
        if c.data().has_city {
            push(c, Out::Locate);
        }
    })?;
    // İki harfli ülke kodu ya da boş
    l.func_wrap(M, "country", |mut c: C, p: u32, cap: u32| -> i32 {
        let s = c.data().country.clone();
        let Some(Extern::Memory(m)) = c.get_export("memory") else { return 0 };
        if s.len() > cap as usize || m.write(&mut c, p as usize, s.as_bytes()).is_err() { 0 } else { s.len() as i32 }
    })?;
    l.func_wrap(M, "alarm", |c: C, k: u32, a: u32, b: u32, p: u32, n: u32| {
        let t = line(&c, p, n.min(120));
        push(c, Out::Alarm(match k {
            0 => Alarm::At(a % 24, b % 60, t),
            1 => Alarm::In(a.clamp(1, 86_400), t),
            _ => Alarm::Show,
        }))
    })?;
    l.func_wrap(M, "share", |c: C, p: u32, n: u32| {
        let t = words(&c, p, n.min(60_000));
        push(c, Out::Share(t))
    })?;
    // Seçili şehir: "ad;enlem;boylam" ya da boş
    l.func_wrap(M, "city", |mut c: C, p: u32, cap: u32| -> i32 {
        let s = c.data().city.clone();
        let Some(Extern::Memory(m)) = c.get_export("memory") else { return 0 };
        if s.len() > cap as usize || m.write(&mut c, p as usize, s.as_bytes()).is_err() { 0 } else { s.len() as i32 }
    })?;
    l.func_wrap(M, "copy", |c: C, p: u32, n: u32| {
        let o = Out::Copy(line(&c, p, n));
        push(c, o)
    })?;
    l.func_wrap(M, "image", |mut c: C, slot: u32, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, a: f32| {
        if let Some((cv, s)) = c.data_mut().cv() {
            cv.image(Tex::Mini(slot.min(SLOTS - 1) as u8), rect(x, y, w, h, s), [u0, v0, u1, v1].map(|v| fin(v).clamp(0.0, 1.0)), WHITE.a(fin(a).clamp(0.0, 1.0)), false);
        }
    })?;
    // Uygulamanın kendi ürettiği küçük resim (RGBA)
    l.func_wrap(M, "raw", |mut c: C, slot: u32, p: u32, w: u32, h: u32| {
        if (1..=256).contains(&w) && (1..=256).contains(&h) {
            let data = bytes(&c, p, w * h * 4);
            if let (Some((cv, _)), true) = (c.data_mut().cv(), data.len() == (w * h * 4) as usize) {
                let tex = Tex::Mini(slot.min(SLOTS - 1) as u8);
                cv.ops.push(TexOp::Create { tex, w, h, alpha: false, mips: false });
                cv.ops.push(TexOp::Upload { tex, x: 0, y: 0, w, h, data });
            }
        }
    })?;
    // Döviz kurları: "tarih;EUR 1;USD 1.17;..." Yoksa ister ve boş döner.
    l.func_wrap(M, "rates", |mut c: C, p: u32, cap: u32| -> i32 {
        let s = c.data().rates.clone();
        if s.is_empty() {
            push(c, Out::Rates);
            return 0;
        }
        let Some(Extern::Memory(m)) = c.get_export("memory") else { return 0 };
        let n = s.len().min(cap as usize);
        if m.write(&mut c, p as usize, &s.as_bytes()[..n]).is_err() { 0 } else { n as i32 }
    })?;
    l.func_wrap(M, "media", |c: C, k: u32, slot: u32, id: i64, size: u32, p: u32, n: u32| {
        if !c.data().photos {
            return;
        }
        let t = line(&c, p, n.min(400));
        let o = match k {
            0 => MediaCmd::List,
            1 => MediaCmd::Load(slot.min(SLOTS - 1) as u8, id, size.clamp(64, 2048), t),
            2 => MediaCmd::Share(id),
            3 => MediaCmd::Delete(id),
            4 => MediaCmd::Attach(id),
            5 => MediaCmd::Open(id),
            6 => MediaCmd::Save(id, t),
            _ => MediaCmd::Permit,
        };
        push(c, Out::Media(o))
    })?;
    l.func_wrap(M, "web", |c: C, k: u32, p: u32, n: u32, x: f32, y: f32, w: f32, h: f32| {
        // İzni olmayan uygulamanın isteği yok sayılır; düzenleyici yalnız kendi sayfasını açar.
        let editor = c.data().editor && matches!(k, 1 | 2 | 15 | 17 | 18 | 19);
        if !c.data().web && !editor {
            return;
        }
        let t = if k == 8 { words(&c, p, n.min(200)) } else { line(&c, p, n) };
        let s = c.data().s;
        let r = rect(x, y, w, h, s);
        let o = match k {
            0 if t.starts_with("https://") => WebCmd::Load(t),
            1 => WebCmd::Place(Some([r.x, r.y, r.w, r.h].map(|v| v.round() as i32))),
            2 => WebCmd::Place(None),
            3 => WebCmd::Back,
            4 => WebCmd::Forward,
            5 => WebCmd::Reload,
            6 => WebCmd::Stop,
            7 => WebCmd::Erase,
            8 => WebCmd::Find(t),
            9 => WebCmd::Options(t),
            10 if t.starts_with("https://") => WebCmd::Download(t),
            11 | 12 => {
                let Ok(n) = t.parse() else { return };
                if k == 11 { WebCmd::Tab(n) } else { WebCmd::Close(n) }
            }
            13 if t.starts_with("https://") => WebCmd::Share(t),
            14 => return push(c, Out::Copy(t)),
            15 => {
                let s = words(&c, p, n);
                WebCmd::Script(s)
            }
            17 if editor => {
                let s = words(&c, p, n);
                WebCmd::Edit(s)
            }
            18 if editor => WebCmd::Keys,
            19 if editor => WebCmd::Pull(t),
            16 => WebCmd::Shot(t.parse().unwrap_or(0).min(SLOTS - 1) as u8),
            _ => return,
        };
        push(c, Out::Web(o))
    })?;
    Ok(())
}

pub struct Running {
    pub id: String,
    pub web: bool,
    pub photos: bool,
    pub editor: bool,
    city: bool,
    store: Store<Host>,
    alloc: TypedFunc<u32, u32>,
    draw: TypedFunc<(), ()>,
    touch: TypedFunc<(u32, f32, f32), ()>,
    back: TypedFunc<(), u32>,
    memory: Option<wasmi::Memory>,
    text: TypedFunc<(u32, u32, u32), ()>,
    news: TypedFunc<(u32, u32, u32, u32), ()>,
    /// Hata verdiyse yazısı; artık çağrılmaz
    dead: Option<String>,
    /// Sonraki istenen kare
    pub wake_at: f64,
    /// Uygulamanın istediği web alanı
    pub want: Option<[i32; 4]>,
}
impl Running {
    fn new(card: &Card, code: &[u8], kv: BTreeMap<String, String>, seed: u64) -> Result<Running, String> {
        let mut c = Config::default();
        c.consume_fuel(true);
        let engine = Engine::new(&c);
        let e = |x: wasmi::Error| x.to_string();
        let module = Module::new(&engine, code).map_err(e)?;
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).instances(1).memories(1).tables(2).build();
        let host = Host { cv: 0, s: 1.0, num: [0.0; 18], seed: seed | 1, out: vec![], wake: f32::MAX, kv, dirty: false, web: card.web, editor: card.editor, photos: card.photos, country: String::new(), has_city: card.city, rates: String::new(), hosts: card.hosts.clone(), audio: card.audio, city: String::new(), clips: 0, drawn: 0, limits };
        let mut store = Store::new(&engine, host);
        store.limiter(|h| &mut h.limits);
        store.set_fuel(FUEL).map_err(e)?;
        let mut l = Linker::new(&engine);
        link(&mut l).map_err(|x| x.to_string())?;
        let i = l.instantiate_and_start(&mut store, &module).map_err(e)?;
        Ok(Running {
            id: card.id.clone(), web: card.web, photos: card.photos, editor: card.editor, city: card.city,
            alloc: i.get_typed_func(&store, "wk_alloc").map_err(e)?,
            draw: i.get_typed_func(&store, "wk_frame").map_err(e)?,
            touch: i.get_typed_func(&store, "wk_touch").map_err(e)?,
            back: i.get_typed_func(&store, "wk_back").map_err(e)?,
            text: i.get_typed_func(&store, "wk_text").map_err(e)?,
            news: i.get_typed_func(&store, "wk_web").map_err(e)?,
            memory: i.get_memory(&store, "memory"), store, dead: None, wake_at: 0.0, want: None,
        })
    }
    fn run<T>(&mut self, f: impl FnOnce(&mut Running) -> Result<T, wasmi::Error>) -> Option<T> {
        if self.dead.is_some() {
            return None;
        }
        // Uzun ve resimli notlar daha çok iş ister.
        let _ = self.store.set_fuel(if self.editor { FUEL * 6 } else { FUEL });
        match f(self) {
            Ok(v) => Some(v),
            Err(e) => {
                self.dead = Some(e.to_string());
                None
            }
        }
    }
    /// Yazıyı uygulamanın belleğine koyar.
    fn give(&mut self, s: &str) -> Result<(u32, u32), wasmi::Error> {
        let p = self.alloc.call(&mut self.store, s.len() as u32)?;
        // Dışa açılan bellek her uygulamada aynı addadır; `alloc` verdiği yere yazılır.
        let m = self.memory.ok_or_else(|| wasmi::Error::new("bellek yok"))?;
        m.write(&mut self.store, p as usize, s.as_bytes()).map_err(|e| wasmi::Error::new(e.to_string()))?;
        Ok((p, s.len() as u32))
    }
    /// Bir kare çizer; `num`: kit'teki sayılar
    pub fn frame(&mut self, cv: &mut Canvas, s: f32, num: [f64; 18]) {
        cv.save();
        let h = self.store.data_mut();
        (h.cv, h.s, h.num, h.wake, h.clips, h.drawn) = (cv as *mut Canvas as usize, s, num, f32::MAX, 0, 0);
        self.run(|r| r.draw.call(&mut r.store, ()));
        let h = self.store.data_mut();
        h.cv = 0;
        for _ in 0..std::mem::take(&mut h.clips) {
            cv.restore();
        }
        self.wake_at = num[4] + h.wake as f64;
        cv.restore();
    }
}

impl App {
    /// Mağaza uygulaması kur istedi; en çok dakikada bir denenir.
    fn want_rates(&mut self) {
        let now = self.clock.epoch_ms;
        if now >= self.due[1] {
            self.due[1] = now + 60_000;
            self.actions.push(Action::Http(crate::app::Req { tag: crate::app::NET_RATES, url: crate::weather::RATES_URL.into(), ..Default::default() }));
        }
    }
    /// Çalışan uygulamanın sayfası açık mı
    pub fn in_mini(&self) -> bool {
        self.stack.last() == Some(&Page::Run)
    }
    pub fn mini_dead(&self) -> bool {
        self.mini.borrow().as_ref().is_some_and(|r| r.dead.is_some())
    }
    /// Uygulamayı ana sayfadaki karosunun gösterdiği yerden açar.
    pub(crate) fn open_mini_at(&mut self, id: &str, key: &str) {
        self.open_mini(id);
        if self.in_mini() && !key.is_empty() {
            self.mini_tell(35, 0, key.into());
            self.mini_out();
        }
    }
    pub(crate) fn open_mini(&mut self, id: &str) {
        if self.mini.borrow().as_ref().is_some_and(|r| r.id == id && r.dead.is_none()) {
            return self.open(Page::Run);
        }
        self.drop_mini();
        let Some(pack) = self.shop.packs.get(id) else { return };
        let kv = self.shop.data.get(id).map(|s| s.lines().filter_map(|x| x.split_once(' ')).filter_map(|(k, v)| Some((String::from_utf8(unb64(k)?).ok()?, String::from_utf8(unb64(v)?).ok()?))).collect()).unwrap_or_default();
        let seed = self.clock.epoch_ms as u64 ^ (self.now * 1e6) as u64;
        // İmza her açılışta yeniden denetlenir: dosya telefonda değiştirilmiş olmasın.
        match open_pack(pack).map_err(String::from).and_then(|(c, code)| Running::new(&c, &code, kv, seed)) {
            Ok(r) => {
                *self.mini.borrow_mut() = Some(r);
                self.open(Page::Run);
            }
            Err(e) => self.say(format!("{}: {e}", crate::tr::l("Uygulama açılamadı", "The app could not open"))),
        }
    }
    /// Uygulamayı bellekten atar; web oturumu varsa silinir.
    pub(crate) fn drop_mini(&mut self) {
        self.mini_out();
        let gone = self.mini.get_mut().take();
        if let Some(r) = gone {
            if r.web || r.editor {
                self.web_erase();
            }
            // Resimlerin belleği geri verilir.
            for k in 0..SLOTS as u8 {
                self.put_image(Tex::Mini(k), crate::app::Image { w: 1, h: 1, rgba: vec![0; 4] });
            }
        }
    }
    /// Geride web izi varsa sildirir.
    pub(crate) fn web_erase(&mut self) {
        self.web_at = None;
        if self.web_left {
            self.actions.push(Action::Web(WebCmd::Erase));
            self.web_dirty(false);
        }
    }
    /// Yarım kalan oturum bir sonraki açılışta silinsin diye işaret bırakır.
    fn web_dirty(&mut self, on: bool) {
        if self.web_left != on {
            self.web_left = on;
            self.actions.push(Action::Save("web", if on { "1".into() } else { String::new() }));
        }
    }
    pub(crate) fn draw_mini(&self, cv: &mut Canvas) {
        let mut g = self.mini.borrow_mut();
        let Some(r) = g.as_mut() else { return };
        let s = self.s;
        let b = |v: bool| v as u8 as f64;
        let acc = self.acc;
        let num = [
            (self.w / s) as f64, (self.h / s) as f64, (self.top / s) as f64, (self.bottom / s) as f64, self.now, self.clock.epoch_ms as f64, b(self.cfg.dark),
            b(crate::tr::english()), u32::from_be_bytes([acc.0, acc.1, acc.2, 255]) as f64, b(self.saving()), 0.0, b(self.live.net.vpn), self.clock.hour as f64 + self.clock.min as f64 / 60.0, self.radio as f64,
            b(self.cfg.auto_place && self.placed), self.perms as f64, b(self.cfg.hour12), b(self.cfg.fahrenheit),
        ];
        if r.store.data().country != self.country {
            r.store.data_mut().country = self.country.clone();
        }
        if let (Some(x), true) = (&self.rates, r.store.data().rates.is_empty()) {
            r.store.data_mut().rates = x.per_eur.iter().fold(format!("{};EUR 1", x.date), |a, (k, v)| a + &format!(";{k} {v}"));
        }
        if r.city {
            r.store.data_mut().city = self.city.as_ref().map_or(String::new(), |c| format!("{};{};{}", c.0.replace(';', ","), c.1, c.2));
        }
        r.frame(cv, s, num);
        if let Some(e) = &r.dead {
            let t = self.theme();
            cv.rect(Rect::new(0.0, 0.0, self.w, self.h), t.bg);
            cv.text(crate::tr::l("durdu", "stopped"), 20.0 * s, self.top + 90.0 * s, Light, 46.0 * s, t.fg);
            cv.paragraph(crate::tr::l("Uygulama bir hata verdi. WinKaroid'in geri kalanı etkilenmedi; geri dönüp yeniden açabilirsin.", "The app hit an error. The rest of WinKaroid is fine; go back and open it again."), 20.0 * s, self.top + 130.0 * s, Light, 16.0 * s, t.dim, self.w - 40.0 * s, 5);
            cv.paragraph(e, 20.0 * s, self.top + 230.0 * s, Light, 13.0 * s, t.dim, self.w - 40.0 * s, 6);
        }
    }
    pub(crate) fn mini_touch(&mut self, k: Touch, x: f32, y: f32) {
        let s = self.s;
        if let Some(r) = self.mini.get_mut() {
            let k = match k {
                Touch::Down => 0,
                Touch::Move => 1,
                Touch::Up => 2,
                Touch::Cancel => 3,
            };
            r.run(|r| r.touch.call(&mut r.store, (k, x / s, y / s)));
        }
    }
    pub(crate) fn mini_pinch(&mut self, ratio: f32) {
        if let Some(r) = self.mini.get_mut() {
            r.run(|r| r.touch.call(&mut r.store, (4, ratio, 0.0)));
        }
    }
    /// Geri tuşu: uygulama kullandıysa `true`
    pub(crate) fn mini_back(&mut self) -> bool {
        let used = self.mini.get_mut().as_mut().and_then(|r| r.run(|r| r.back.call(&mut r.store, ()))).is_some_and(|v| v > 0);
        if !used {
            self.drop_mini();
        }
        used
    }
    pub(crate) fn mini_text(&mut self, id: u32, t: &str) {
        if let Some(r) = self.mini.get_mut() {
            r.run(|r| {
                let (p, n) = r.give(t)?;
                r.text.call(&mut r.store, (id, p, n))
            });
        }
    }
    /// İnternet yanıtı: "1" ve metin ya da "0" ve hata
    pub(crate) fn mini_got(&mut self, tag: u8, body: Result<String, String>) {
        let Some((id, k)) = self.mini_net.get_mut((tag - NET_MINI) as usize).and_then(Option::take) else { return };
        // Boşalan yere sıradaki istek geçer; kapanmış uygulamanınki atılır.
        let open = self.mini.borrow().as_ref().map(|r| r.id.clone());
        self.mini_wait.retain(|w| open.as_ref() == Some(&w.0));
        if !self.mini_wait.is_empty() {
            let (id, k, url) = self.mini_wait.remove(0);
            self.mini_net[(tag - NET_MINI) as usize] = Some((id, k));
            self.actions.push(Action::Http(crate::app::Req { tag, url, ..Default::default() }));
        }
        // Yanıt geldiğinde başka uygulama açıksa atılır.
        if self.mini.borrow().as_ref().is_some_and(|r| r.id == id) {
            let s = match body {
                Ok(b) if b.len() <= NET_MAX => format!("1{b}"),
                Ok(_) => "0".into(),
                Err(e) => format!("0{}", crate::feed::explain(&e)),
            };
            self.mini_tell(30, k, s);
            self.mini_out();
        }
    }
    /// İzinden bağımsız haber (kendi isteğinin sonucu)
    pub(crate) fn mini_tell(&mut self, kind: u32, n: u32, text: String) {
        if let Some(r) = self.mini.get_mut() {
            r.run(|r| {
                let (p, len) = r.give(&text)?;
                r.news.call(&mut r.store, (kind, n, p, len))
            });
        }
    }
    pub(crate) fn mini_web(&mut self, w: WebNews) {
        if let Some(r) = self.mini.get_mut().as_mut().filter(|r| r.web || r.photos || r.editor) {
            r.run(|r| {
                let (p, n) = r.give(&w.text)?;
                r.news.call(&mut r.store, (w.kind, w.n, p, n))
            });
        }
    }
    /// Uygulamanın son çağrıda istedikleri; `true`: yeni bir kare gerekir
    pub(crate) fn mini_out(&mut self) -> bool {
        let Some(r) = self.mini.get_mut() else { return false };
        let h = r.store.data_mut();
        let out = std::mem::take(&mut h.out);
        let saved = std::mem::take(&mut h.dirty).then(|| h.kv.iter().map(|(k, v)| format!("{} {}\n", b64(k.as_bytes()), b64(v.as_bytes()))).collect::<String>());
        let id = r.id.clone();
        if let Some(s) = saved {
            self.actions.push(Action::Save(crate::pages::shop::file("veri", &id), s.clone()));
            self.shop.data.insert(id.clone(), s);
        }
        let mut again = false;
        for o in out {
            match o {
                Out::Haptic => self.haptic(),
                Out::Close => {
                    if self.in_mini() {
                        self.leave();
                    }
                    self.drop_mini();
                    return true;
                }
                Out::Ask(id, address, text, hint) => {
                    if self.in_mini() {
                        self.ask(Ask::Mini(id, address, hint), text);
                    }
                    again = true;
                }
                Out::Open(u) => {
                    if u == "vpn:" && self.in_mini() {
                        self.actions.push(Action::Open("android.settings.VPN_SETTINGS"));
                        continue;
                    }
                    const OK: [&str; 5] = ["https://", "mailto:", "tel:", "geo:", "market:"];
                    if self.in_mini() && OK.iter().any(|p| u.starts_with(p)) {
                        self.web(u);
                    }
                }
                Out::Toast(s) => {
                    self.say(s);
                    again = true;
                }
                Out::Fetch(k, url) => match self.mini_net.iter().position(|n| n.is_none()) {
                    Some(i) => {
                        self.mini_net[i] = Some((id.clone(), k));
                        self.actions.push(Action::Http(crate::app::Req { tag: NET_MINI + i as u8, url, ..Default::default() }));
                    }
                    None => {
                        self.mini_wait.retain(|w| w.0 == id);
                        if self.mini_wait.len() < 8 {
                            self.mini_wait.push((id.clone(), k, url));
                        } else {
                            self.mini_tell(30, k, "0".into());
                        }
                    }
                },
                Out::Radio(u, t) => self.radio_play(u, t),
                Out::Alarms(s) => self.actions.push(Action::Alarms(s)),
                Out::Tone(s) => {
                    if self.in_mini() {
                        self.actions.push(Action::PickTone(s));
                    }
                }
                Out::Board(k, b) => self.set_board(&id, &k, b),
                Out::Pin(k) => {
                    let app = format!("{MINI}{id}{}{k}", if k.is_empty() { "" } else { ":" });
                    if self.pinned(&app) {
                        self.say(crate::tr::l("Zaten ana sayfada", "Already on the home page").into());
                    } else {
                        self.place(&app, if k.is_empty() { crate::grid::Size::Medium } else { crate::grid::Size::Wide });
                        self.save();
                        self.say(crate::tr::l("Ana sayfaya eklendi", "Added to the home page").into());
                    }
                    again = true;
                }
                Out::Permit(b) => {
                    if self.in_mini() {
                        self.actions.push(Action::Perm(b));
                    }
                }
                Out::Locate => self.use_place(),
                Out::Alarm(a) => {
                    if self.in_mini() {
                        self.actions.push(Action::Alarm(a));
                    }
                }
                Out::Share(t) => {
                    if self.in_mini() {
                        self.actions.push(Action::ShareText(t));
                    }
                }
                Out::Media(m) => self.actions.push(Action::Media(m)),
                Out::Rates => self.want_rates(),
                Out::Copy(s) => {
                    if self.in_mini() {
                        self.actions.push(Action::Copy(s));
                        self.say(crate::tr::l("Kopyalandı", "Copied").into());
                        again = true;
                    }
                }
                Out::Web(WebCmd::Place(p)) => {
                    if let Some(r) = self.mini.get_mut() {
                        r.want = p;
                    }
                }
                Out::Web(c) => {
                    if matches!(c, WebCmd::Load(_) | WebCmd::Edit(_)) {
                        self.web_dirty(true);
                    }
                    if c == WebCmd::Erase {
                        self.web_erase();
                    } else {
                        self.actions.push(Action::Web(c));
                    }
                }
            }
        }
        again
    }
    /// Web penceresi yalnız uygulama tam ekranda ve önünde başka bir şey yokken görünür.
    pub(crate) fn mini_place(&mut self) {
        let clear = self.in_mini() && self.ring.is_none() && self.lock.is_none() && self.input.is_none() && self.input_a < 0.05 && self.menu.is_none() && !self.paused && self.settings_a > 0.995 && self.turn > 0.995;
        let want = self.mini.borrow().as_ref().filter(|r| clear && r.dead.is_none()).and_then(|r| r.want);
        if want != self.web_at {
            self.web_at = want;
            self.actions.push(Action::Web(WebCmd::Place(want)));
        }
    }
}

// ---- simgeler ------------------------------------------------------------------------------

/// Metinle tarif edilen simge; alan 0..100. Her satır bir şekil: `p` çokgen (x,y çiftleri), `c` daire (x y r),
/// `r` halka (x y r kalınlık), `l` çizgi (x y x y kalınlık), `t` üçgenler. Büyük harf zeminin rengiyle çizer.
pub fn shape(cv: &mut Canvas, icon: &str, cx: f32, cy: f32, size: f32, ink: Color, back: Color) {
    let k = size / 100.0;
    for l in icon.split(';') {
        let mut w = l.split_whitespace();
        let Some(op) = w.next() else { continue };
        let v: Vec<f32> = w.filter_map(|x| x.parse().ok()).map(fin).take(if op == "t" { 3000 } else { 80 }).collect();
        let c = if op.starts_with(|c: char| c.is_uppercase()) { back } else { ink };
        let at = |x: f32, y: f32| (cx + (x - 50.0) * k, cy + (y - 50.0) * k);
        match (op.to_ascii_lowercase().as_str(), &v[..]) {
            ("p", v) if v.len() >= 6 => cv.poly(&v.chunks_exact(2).map(|p| at(p[0], p[1])).collect::<Vec<_>>(), c),
            ("t", v) => {
                for t in v.chunks_exact(6) {
                    cv.poly(&[at(t[0], t[1]), at(t[2], t[3]), at(t[4], t[5])], c);
                }
            }
            ("c", [x, y, r]) => {
                let p = at(*x, *y);
                cv.disc(p.0, p.1, r * k, c);
            }
            ("r", [x, y, r, t]) => {
                let p = at(*x, *y);
                cv.ring(p.0, p.1, r * k, t * k, c);
            }
            ("l", [x, y, a, b, t]) => cv.line(at(*x, *y), at(*a, *b), t * k, c),
            _ => {}
        }
    }
}

/// WinKaroid'in renkleri: iki kutu ve yarım baş
pub const BRAND: [Color; 3] = [Color(0x1b, 0x8c, 0xf0, 255), Color(0x00, 0xb4, 0xf0, 255), Color(0x2f, 0xc4, 0x6c, 255)];

/// Mağaza simgesi: yandan görünen alışveriş çantası, üstünde WinKaroid logosu
pub fn bag(cv: &mut Canvas, cx: f32, cy: f32, size: f32, ink: Color, logo: [Color; 3]) {
    use crate::bag::*;
    let k = size / 100.0;
    let at = |p: &[f32; 2]| (cx + (p[0] - 50.0) * k, cy + (p[1] - 50.0) * k);
    let parts: [(&[[f32; 2]], Color); 4] = [(&BODY, ink), (&UP, logo[0]), (&DOWN, logo[1]), (&HEAD, logo[2])];
    for (t, c) in parts {
        for t in t.chunks_exact(3) {
            cv.poly(&[at(&t[0]), at(&t[1]), at(&t[2])], c);
        }
    }
    let (x, y) = at(&[EYE[0], EYE[1]]);
    cv.disc(x, y, EYE[2] * k, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64() {
        for s in ["", "a", "ab", "abc", "WinKaroid çğü"] {
            assert_eq!(unb64(&b64(s.as_bytes())).as_deref(), Some(s.as_bytes()));
        }
        assert_eq!((b64(b"ab"), unb64("a*b")), ("YWI=".into(), None));
    }
    #[test]
    fn hosts() {
        let h = vec!["open-meteo.com".to_string()];
        for (u, ok) in [("https://api.open-meteo.com/v1", true), ("https://open-meteo.com", true), ("https://evilopen-meteo.com/", false), ("http://api.open-meteo.com", false), ("https://x.com/open-meteo.com", false), ("https://open-meteo.com@x.com/", false), ("https://x.com?.open-meteo.com", false)] {
            assert_eq!(allowed(&h, u), ok, "{u}");
        }
    }
    #[test]
    fn unsigned_is_refused() {
        for s in ["", "WKA1", "WKA1\n{}\nAA\nAA", &format!("WKA1\n{{}}\n\n{}", b64(&[7; 64]))] {
            assert!(open_pack(s).is_err());
        }
    }
    #[test]
    fn cards() {
        let p = |s: &str| Json::parse(s).as_ref().and_then(Card::parse);
        let c = p(r#"{"id":"katla","ver":"1.2","tr":{"name":"Katla"},"kind":"game","color":"ff0000"}"#).unwrap();
        assert!(c.game && !c.web && c.ver == (1, 2, 0) && c.app() == "karo:u:katla");
        for bad in [r#"{"id":"../x","ver":"1","tr":{"name":"a"}}"#, r#"{"id":"a","ver":"x","tr":{"name":"a"}}"#, r#"{"id":"a","ver":"1"}"#, "{}"] {
            assert!(p(bad).is_none(), "{bad}");
        }
    }
}
