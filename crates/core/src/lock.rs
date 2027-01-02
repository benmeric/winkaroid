//! Kilit ekranı: Windows Phone'daki gibi fotoğrafın üstünde saat, gün, ayrıntılı durum ve hızlı durum simgeleri.
//! Yukarı kaydırınca bütün sayfa parmakla birlikte kalkar. PIN ve parmak izi Android'de kalır; burada şifre tutulmaz.
use crate::app::{Action, App, Do, Hit, Item, Page, Req, Touch};
use crate::canvas::{Canvas, Color, Mat, Rect, Tex, WHITE};
use crate::ground::Ground;
use crate::icons as ic;
use crate::kinds::{package, ROLE};
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::weather::{self as wx, Json, Sky};

pub const NET_LOCK: u8 = 28;
/// Fotoğraf kaynakları (cfg.lock_src)
pub const DAILY: u8 = 0;
pub const SCENE: u8 = 1;
pub const MINE: u8 = 2;
pub const HOME: u8 = 3;
pub const PLAIN: u8 = 4;
/// Kutu sayısı, Windows Phone'daki gibi
const SLOTS: usize = 5;

/// Çalan parça
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Yerinde ya da parmağın altında
    Rest,
    /// Yukarı uçuyor
    Fly,
    /// Kalktı; Android'in PIN'i ya da kapanış bekleniyor
    Away,
}
#[derive(Clone, Debug)]
pub struct Lock {
    /// Sayfanın ne kadar kalktığı (piksel) ve hızı (piksel/sn)
    y: f32,
    v: f32,
    state: State,
    /// Parmak: başlangıç ve son konum, son zaman
    grab: Option<(f32, f32, f64)>,
    moved: bool,
    press: Option<Spot>,
    /// Açıldığı an (arayüz saati ve ms)
    born: f64,
    since: i64,
    /// Ayarlardan denendi: Android'in kilidine dokunulmaz
    demo: bool,
    /// Altında WinKaroid var ve PIN yok: kalkarken ana ekran görünür
    peek: bool,
    /// Açılınca başlatılacak uygulama
    next: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
enum Spot {
    Key(u8),
    Note(String),
    Camera,
    Torch,
}
/// Günün fotoğrafı
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Credit {
    pub day: i64,
    pub title: String,
    pub by: String,
    pub link: String,
}
#[derive(Default)]
pub struct LockBook {
    /// "": kendiliğinden, "-": yok, "takvim", "hava" ya da paket adı
    pub detail: String,
    /// Boşsa kendiliğinden; yoksa 5 kutu
    pub quick: Vec<String>,
    /// Seçilen fotoğraf sayısı
    pub photos: u32,
    pub credit: Credit,
    next_credit: Option<Credit>,
    /// Tanıtımı görüldü
    pub seen: bool,
    /// Bellekteki resim: (en, boy), hangi kaynak ve sırası
    pic: Option<(f32, f32)>,
    have: Option<(u8, u32)>,
    asked: i64,
    pub track: Option<Track>,
    polled: f64,
}

pub fn looks() -> [&'static str; 4] {
    ["Windows Phone", "Windows 10", l("Ortada", "Centred"), l("Eğik", "Slanted")]
}
pub fn sources() -> [&'static str; 5] {
    [l("Günün resmi", "Daily photo"), l("Canlı manzara", "Living scenery"), l("Fotoğraflarım", "My photos"), l("Ana ekranınki", "Home wallpaper"), l("Tema rengi", "Theme colour")]
}
/// (gün, ay, yıl) -> Wikimedia'nın o günkü seçkisi
fn daily_url(day: i64) -> String {
    let (y, m, d) = wx::civil(day);
    format!("https://{}.wikipedia.org/api/rest_v1/feed/featured/{y}/{m:02}/{d:02}", if tr::english() { "en" } else { "tr" })
}
/// Seçkinin fotoğrafı: indirilecek adres ve künyesi
fn daily(s: &str, day: i64) -> Option<(String, Credit)> {
    let j = Json::parse(s)?;
    let i = j.get("image")?;
    let t = |j: Option<&Json>, k: &str| j.and_then(|x| x.get(k)).and_then(Json::text).unwrap_or("").to_string();
    let full = i.get("image")?;
    let (w, h) = (full.get("width")?.num()?, full.get("height")?.num()?);
    // Adresin sonundaki izleme eki atılır.
    let src = |k: &str| t(i.get(k), "source").split('?').next().unwrap_or("").to_string();
    let thumb = src("thumbnail");
    // Dik ekranı dolduracak en küçük boy istenir; sunucu yalnız belirli enleri hazırlar.
    let need = 1700.0 * w / h.max(1.0);
    let wide = [960.0, 1280.0, 1920.0, 3840.0].into_iter().find(|x| *x >= need.min(3840.0)).unwrap_or(3840.0);
    let url = if wide < w && thumb.contains("/thumb/") {
        let (a, b) = thumb.rsplit_once('/')?;
        let (_, name) = b.split_once("px-")?;
        format!("{a}/{wide:.0}px-{name}")
    } else if w * h < 24e6 {
        src("image")
    } else {
        thumb
    };
    if !["https://upload.wikimedia.org/", "https://thumb.wikimedia.org/"].iter().any(|h| url.starts_with(h)) {
        return None;
    }
    let by = t(i.get("artist"), "text");
    let lic = t(i.get("license"), "type");
    let clean = |s: String, n: usize| s.replace(['\t', '\n'], " ").trim().chars().take(n).collect::<String>();
    // Açıklaması bu dilde yazılmamışsa yalnız fotoğrafçısı gösterilir.
    let text = i.get("description");
    let same = t(text, "lang") == if tr::english() { "en" } else { "tr" };
    let title = if same { clean(t(text, "text"), 140) } else { String::new() };
    let by = if by.is_empty() { lic } else { format!("{}, {lic}", clean(by, 50)) };
    Some((url, Credit { day, title, by, link: t(Some(i), "file_page") }))
}

impl App {
    pub(crate) fn restore_lock(&mut self, s: &str) {
        for x in s.lines() {
            let p: Vec<&str> = x.split('\t').collect();
            let b = &mut self.guard;
            match p[..] {
                ["D", d] => b.detail = d.into(),
                ["Q", ref v @ ..] => b.quick = v.iter().take(SLOTS).map(|x| x.to_string()).collect(),
                ["P", n] => b.photos = n.parse().unwrap_or(0),
                ["C", day, title, by, link] => b.credit = Credit { day: day.parse().unwrap_or(0), title: title.into(), by: by.into(), link: link.into() },
                ["S"] => b.seen = true,
                _ => {}
            }
        }
    }
    pub(crate) fn save_lock(&mut self) {
        let b = &self.guard;
        let c = &b.credit;
        let s = format!("D\t{}\nQ\t{}\nP\t{}\nC\t{}\t{}\t{}\t{}\n{}", b.detail, b.quick.join("\t"), b.photos, c.day, c.title, c.by, c.link, if b.seen { "S\n" } else { "" });
        self.actions.push(Action::Save("kilit", s));
    }
    pub fn locked(&self) -> bool {
        self.lock.is_some()
    }
    /// Ekran kapandı: kilit, ekran açılmadan hazır olur.
    pub(crate) fn lock_now(&mut self, secure: bool, home: bool) {
        if !self.cfg.lock_on {
            return;
        }
        let (since, next) = self.lock.as_ref().map_or((self.clock.epoch_ms, None), |k| (k.since, k.next.clone()));
        self.lock = Some(Lock { y: 0.0, v: 0.0, state: State::Rest, grab: None, moved: false, press: None, born: self.now, since, demo: false, peek: home && !secure, next });
        (self.menu, self.jump, self.input) = (None, false, None);
        self.lock_picture(true);
        self.actions.push(Action::Tracks);
    }
    pub(crate) fn lock_demo(&mut self) {
        self.lock_picture(true);
        self.actions.push(Action::Tracks);
        self.lock = Some(Lock { y: self.h, v: 0.0, state: State::Rest, grab: None, moved: true, press: None, born: self.now, since: self.clock.epoch_ms - 3_600_000, demo: true, peek: true, next: None });
    }
    /// Android kilidi açtı (parmak izi, PIN ya da kilit yok).
    pub(crate) fn unlocked(&mut self) {
        let Some(k) = self.lock.take() else { return };
        // Ana ekran zaten görünüyorduysa kutucuklar yeniden uçuşmaz.
        if !k.peek {
            self.trans = crate::app::Trans::In { t0: -1.0 };
        }
        self.arrived = self.now;
        if let Some(id) = k.next {
            let id = self.app_of(&id).unwrap_or(id);
            if id.contains('/') {
                self.actions.push(Action::Launch(id));
            } else {
                self.launch(&id, Hit::Page);
            }
        }
    }
    /// PIN'den vazgeçildi: sayfa yukarıdan geri düşer.
    pub(crate) fn lock_back(&mut self) {
        let h = self.h;
        if let Some(k) = self.lock.as_mut().filter(|k| k.state == State::Away) {
            (k.state, k.y, k.v, k.next) = (State::Rest, h, 0.0, None);
        }
    }
    pub(crate) fn app_of(&self, pkg: &str) -> Option<String> {
        // Rehber ile telefon aynı pakette olabilir: bildirimin sahibi telefondur.
        let of = |a: &&crate::app::AppInfo| package(&a.id) == pkg;
        self.apps.iter().filter(of).find(|a| self.kind(&a.id) == crate::kinds::Kind::Phone).or_else(|| self.apps.iter().find(of)).map(|a| a.id.clone())
    }

    // ---- resim --------------------------------------------------------------------------------

    /// Gereken resmi bellekte tutar. `turn`: kilitlendi, sıradaki fotoğrafa geçilebilir
    pub(crate) fn lock_picture(&mut self, turn: bool) {
        if !self.cfg.lock_on && !matches!(self.stack.last(), Some(Page::Lock)) {
            return;
        }
        let (src, n) = (self.cfg.lock_src, self.guard.photos);
        let want = match src {
            DAILY if self.guard.credit.day > 0 => (DAILY, 0),
            MINE if n > 0 => {
                let now = self.guard.have.filter(|h| h.0 == MINE).map(|h| h.1);
                match now {
                    Some(k) if !turn || n == 1 => (MINE, k % n),
                    Some(k) => (MINE, (k + 1) % n),
                    None => (MINE, self.rand(n) as u32),
                }
            }
            _ => return self.guard.have = None,
        };
        if self.guard.have != Some(want) {
            self.guard.have = Some(want);
            self.actions.push(Action::LockImage(if want.0 == DAILY { "kilit-gun".into() } else { format!("kilit{}", want.1) }));
        }
    }
    /// Günde bir yeni fotoğraf; ilk fotoğraf dışında yalnız Wi-Fi'de
    pub(crate) fn tend_lock(&mut self, now: i64) {
        if self.lock.is_some() && self.guard.track.is_some() && self.now - self.guard.polled > 2.0 {
            self.guard.polled = self.now;
            self.actions.push(Action::Tracks);
        }
        if self.stack.last() == Some(&Page::Lock) {
            self.lock_picture(false);
        }
        if !self.cfg.lock_on || self.cfg.lock_src != DAILY || !self.live.net.up || now < self.guard.asked {
            return;
        }
        let day = now.div_euclid(86_400_000);
        if self.guard.credit.day < day && (self.guard.credit.day == 0 || self.phone.wifi.is_some()) {
            self.guard.asked = now + 3 * 3_600_000;
            self.actions.push(Action::Http(Req { tag: NET_LOCK, url: daily_url(day), ..Req::default() }));
        }
    }
    pub(crate) fn got_daily(&mut self, body: Result<String, String>) {
        let day = self.clock.epoch_ms.div_euclid(86_400_000);
        if let Some((url, c)) = body.ok().and_then(|b| daily(&b, day)) {
            self.guard.coming(c);
            self.actions.push(Action::LockDaily(url));
        }
    }
    pub(crate) fn lock_wall(&mut self, name: &str, i: Option<crate::app::Image>) {
        if name == "kilit-gun" {
            if let Some(c) = self.guard.next_credit.take() {
                if i.is_some() {
                    self.guard.credit = c;
                    self.guard.have = Some((DAILY, 0));
                    self.save_lock();
                }
            }
        }
        // Geç gelen eski resim yenisinin yerine geçmesin.
        let ours = match self.guard.have {
            Some((DAILY, _)) => name == "kilit-gun",
            Some((_, k)) => name == format!("kilit{k}"),
            None => false,
        };
        if ours && i.is_some() {
            self.guard.pic = i.and_then(|i| self.put_image(Tex::Lock, i));
        }
    }
    pub(crate) fn lock_picked(&mut self, n: u32) {
        if n > 0 {
            (self.guard.photos, self.guard.have, self.cfg.lock_src) = (n, None, MINE);
            self.save_lock();
            self.save_cfg();
            self.lock_picture(false);
        }
    }

    // ---- ayarlar ---------------------------------------------------------------------------------

    pub(crate) fn lock_choose(&mut self, slot: Option<usize>) {
        let now = match slot {
            None => self.guard.detail.clone(),
            Some(i) => self.guard.quick.get(i).cloned().unwrap_or_default(),
        };
        let act = |s: &str| match slot {
            None => Do::LockDetail(s.into()),
            Some(i) => Do::LockSlot(i, s.into()),
        };
        let one = |label: &str, k: &str, app: Option<String>| Item { label: label.into(), app, on: now == k, act: act(k) };
        let mut v = vec![];
        if slot.is_none() {
            v.push(one(l("Kendiliğinden", "Automatic"), "", None));
            v.push(one(l("Takvim: sıradaki etkinlik", "Calendar: next event"), "takvim", None));
            v.push(one(l("Hava durumu", "Weather"), "hava", None));
        }
        v.push(one(l("Hiçbiri", "None"), "-", None));
        // Bildirimi olanlar ve bilinen türler başa gelir.
        let mut apps: Vec<_> = self.apps.iter().filter(|a| !a.id.starts_with("karo:")).collect();
        apps.sort_by_key(|a| (!self.notifs.contains_key(package(&a.id)), matches!(self.kind(&a.id), crate::kinds::Kind::Other), tr::sort_key(&a.label)));
        v.extend(apps.into_iter().map(|a| one(&a.label, package(&a.id), Some(a.id.clone()))));
        self.choose(if slot.is_none() { l("Ayrıntılı durum", "Detailed status") } else { l("Hızlı durum", "Quick status") }, v);
    }
    pub(crate) fn lock_chosen(&mut self, slot: Option<usize>, s: String) {
        match slot {
            None => self.guard.detail = s,
            Some(i) => {
                if self.guard.quick.is_empty() {
                    self.guard.quick = self.quick_apps();
                }
                self.guard.quick.resize(SLOTS, "-".into());
                self.guard.quick[i.min(SLOTS - 1)] = s;
            }
        }
        self.save_lock();
    }
    /// Kutulardaki uygulamalar (paket adları); seçilmediyse telefon, mesaj, posta ve en çok bildirim gönderenler
    pub(crate) fn quick_apps(&self) -> Vec<String> {
        if !self.guard.quick.is_empty() {
            return self.guard.quick.clone();
        }
        let mut v: Vec<String> = ["telefon", "mesaj", "posta"].iter().filter_map(|r| Some(package(self.app(self.real(&format!("{ROLE}{r}")))?.id.as_str()).to_string())).collect();
        let mut n: Vec<_> = self.notifs.iter().filter(|x| !x.1.media && x.1.count > 0).collect();
        n.sort_by_key(|x| std::cmp::Reverse(x.1.when));
        v.extend(n.into_iter().map(|x| x.0.clone()));
        for p in ["com.whatsapp", "org.telegram.messenger", "com.instagram.android"] {
            if self.app_of(p).is_some() {
                v.push(p.into());
            }
        }
        let mut seen = vec![];
        v.retain(|x| !seen.contains(x) && { seen.push(x.clone()); true });
        v.truncate(SLOTS);
        v
    }

    // ---- hareket ------------------------------------------------------------------------------------

    /// Her karede; `true`: çizmeye devam
    pub(crate) fn lock_step(&mut self, dt: f32) -> bool {
        let (h, s, now) = (self.h, self.s, self.now);
        let quiet = self.saving();
        let scene = self.lock_scene();
        let Some(k) = &mut self.lock else { return false };
        match k.state {
            State::Away => return false,
            State::Fly => {
                k.v += 5200.0 * s * dt;
                k.y += k.v * dt;
                if k.y >= h {
                    (k.y, k.state) = (h, State::Away);
                    if k.demo {
                        self.lock = None;
                    } else {
                        self.actions.push(Action::Unlock);
                    }
                }
                return true;
            }
            State::Rest if k.grab.is_none() && (k.y > 0.0 || k.v != 0.0) => {
                // Serbest kalan sayfa düşer, yere değince iki küçük sekme yapar.
                k.v -= 4600.0 * s * dt;
                k.y += k.v * dt;
                if k.y <= 0.0 {
                    k.y = 0.0;
                    k.v = if k.v < -260.0 * s { -k.v * 0.27 } else { 0.0 };
                }
                return true;
            }
            _ => {}
        }
        k.grab.is_some() || now - k.born < 0.9 || (scene && !quiet && now - k.born < 30.0)
    }
    /// Yalnız manzara akıyor: 30 kare/sn yeter
    pub(crate) fn lock_still(&self) -> bool {
        self.lock.as_ref().is_some_and(|k| k.state == State::Rest && k.grab.is_none() && k.y == 0.0 && k.v == 0.0 && self.now - k.born > 0.9)
    }
    fn lock_scene(&self) -> bool {
        match self.cfg.lock_src {
            PLAIN => false,
            HOME => self.wall.is_none(),
            SCENE => true,
            _ => self.guard.pic.is_none() || self.guard.have.is_none(),
        }
    }
    pub(crate) fn lock_touch(&mut self, t: Touch, x: f32, y: f32, at: f64) {
        let (h, s) = (self.h, self.s);
        let spot = if t == Touch::Down { self.lock_spots().into_iter().find(|p| p.0.has(x, y)).map(|p| p.1) } else { None };
        let Some(k) = &mut self.lock else { return };
        if k.state != State::Rest {
            return;
        }
        match t {
            Touch::Down => {
                (k.grab, k.moved, k.press) = (Some((y + k.y, y, at)), false, spot);
                k.v = 0.0;
            }
            Touch::Move => {
                if let Some((from, last, was)) = k.grab {
                    let dt = ((at - was) as f32).max(0.004);
                    let up = from - y;
                    if up.abs() > 9.0 * s {
                        (k.moved, k.press) = (true, None);
                    }
                    // Aşağı çekince direnir.
                    k.y = if up >= 0.0 { up.min(h) } else { 0.0 };
                    k.v = k.v * 0.6 + (last - y) / dt * 0.4;
                    k.grab = Some((from, y, at));
                }
            }
            Touch::Up | Touch::Cancel => {
                let idle = k.grab.is_some_and(|g| at - g.2 > 0.09);
                k.grab = None;
                if idle {
                    k.v = 0.0;
                }
                if t == Touch::Cancel {
                    return;
                }
                if !k.moved {
                    let press = k.press.take();
                    match press {
                        Some(p) => self.lock_press(p),
                        // Dokununca sayfa hafifçe zıplar: yukarı kaydırılacağını gösterir.
                        None => k.v = 820.0 * s,
                    }
                } else if k.y > h * 0.3 || (k.v > 700.0 * s && k.y > 24.0 * s) {
                    (k.state, k.v) = (State::Fly, k.v.max(1500.0 * s));
                }
            }
        }
    }
    fn lock_press(&mut self, p: Spot) {
        self.haptic();
        match p {
            Spot::Key(k) => {
                if self.radio == 2 && self.guard.track.is_none() {
                    if k == 1 {
                        self.radio_toggle();
                    }
                    return;
                }
                if let (1, Some(t)) = (k, &mut self.guard.track) {
                    t.playing = !t.playing;
                }
                self.guard.polled = self.now - 1.2;
                self.actions.push(Action::MediaKey([88, 85, 87][k.min(2) as usize]));
            }
            Spot::Note(p) => {
                let s = self.s;
                if let Some(k) = &mut self.lock {
                    (k.next, k.state, k.v) = (Some(p), State::Fly, 1500.0 * s);
                }
            }
            Spot::Camera => self.actions.push(Action::LockCamera),
            Spot::Torch => self.actions.push(Action::Torch(!self.device.torch)),
        }
    }

    // ---- yerleşim -----------------------------------------------------------------------------------

    fn lock_u(&self) -> f32 {
        self.w / 480.0
    }
    /// Üstteki müzik alanı
    fn lock_music(&self) -> Option<(String, String, bool, bool)> {
        if !self.cfg.lock_music {
            return None;
        }
        if let Some(t) = &self.guard.track {
            return Some((t.title.clone(), t.artist.clone(), t.playing, true));
        }
        (self.radio == 2).then(|| (self.station.1.clone(), l("WinKaroid Radyo", "WinKaroid Radio").into(), true, false))
    }
    /// Kilitlendikten sonra gelen bildirimler, yeniden eskiye
    fn lock_news(&self) -> Vec<(String, crate::app::Notif)> {
        let Some(k) = self.lock.as_ref().filter(|_| self.cfg.lock_news < 2) else { return vec![] };
        let mut v: Vec<_> = self.notifs.iter().filter(|n| !n.1.media && n.1.count > 0 && n.1.when > k.since && !n.1.title.is_empty()).map(|n| (n.0.clone(), n.1.clone())).collect();
        v.sort_by_key(|n| (std::cmp::Reverse(n.1.when), n.0.clone()));
        v.truncate(3);
        v
    }
    fn lock_spots(&self) -> Vec<(Rect, Spot)> {
        let (u, w, h) = (self.lock_u(), self.w, self.h);
        let mut v = vec![];
        let mut y = self.top + 24.0 * u;
        if let Some(m) = self.lock_music() {
            for k in 0..3u8 {
                if m.3 || k == 1 {
                    v.push((Rect::new(w * (0.2 + 0.3 * k as f32) - 48.0 * u, y + 76.0 * u, 96.0 * u, 84.0 * u), Spot::Key(k)));
                }
            }
            y += 176.0 * u;
        }
        for (i, n) in self.lock_news().iter().enumerate() {
            v.push((Rect::new(0.0, y + i as f32 * 84.0 * u, w, 80.0 * u), Spot::Note(n.0.clone())));
        }
        let b = h - self.lock_low();
        if self.cfg.lock_cam {
            v.push((Rect::new(w - 104.0 * u, b - 92.0 * u, 104.0 * u, 92.0 * u), Spot::Camera));
        }
        if self.cfg.lock_torch {
            v.push((Rect::new(w - 104.0 * u, b - 92.0 * u * if self.cfg.lock_cam { 2.0 } else { 1.0 }, 104.0 * u, 92.0 * u), Spot::Torch));
        }
        v
    }
    /// Telefonun kendi hareket çubuğuna bırakılan yer
    fn lock_low(&self) -> f32 {
        if self.cfg.nav { 0.0 } else { self.inset.min(40.0 * self.s) }
    }
    /// Ayrıntılı durum: en çok üç satır
    fn lock_detail(&self) -> Vec<String> {
        let d = self.guard.detail.as_str();
        let event = || self.event.as_ref().map(|(t, w)| vec![t.clone(), w.clone()]);
        let weather = || {
            let (w, c) = (self.weather.as_ref()?, self.city.as_ref()?);
            let day = w.days.first().map_or(String::new(), |d| format!("{} / {}", crate::widgets::deg(self, d.2), crate::widgets::deg(self, d.3)));
            Some(vec![c.0.split(',').next().unwrap_or("").to_string(), format!("{}, {}", crate::widgets::deg(self, w.temp), wx::describe(w.code)), day])
        };
        let note = |p: &str| {
            let n = self.notifs.get(p).filter(|n| !n.title.is_empty() && n.count > 0)?;
            Some(match self.cfg.lock_news {
                // İçerik gizliyse yalnız hangi uygulamadan geldiği
                0 => vec![n.title.clone(), n.text.clone()],
                _ => vec![self.app_of(p).and_then(|a| self.app(&a).map(|x| x.label.clone())).unwrap_or_default(), l("yeni bildirim", "new notification").into()],
            })
        };
        let v = match d {
            "-" => None,
            "takvim" => event(),
            "hava" => weather(),
            "" => event().or_else(|| {
                let mut n: Vec<_> = self.notifs.iter().filter(|x| !x.1.media && x.1.count > 0 && !x.1.title.is_empty()).collect();
                n.sort_by_key(|x| std::cmp::Reverse(x.1.when));
                // Az önce gelen zaten üstte açık açık yazıyor.
                n.first().filter(|_| self.cfg.lock_news < 2 && self.lock_news().is_empty()).and_then(|x| note(x.0))
            }).or_else(weather),
            p => note(p),
        };
        v.unwrap_or_default().into_iter().filter(|s| !s.trim().is_empty()).collect()
    }

    // ---- çizim ----------------------------------------------------------------------------------------

    /// Kilit sayfası duruyorsa arkası hiç çizilmez.
    pub(crate) fn lock_covers(&self) -> bool {
        self.lock.as_ref().is_some_and(|k| k.y <= 0.5 || !k.peek)
    }
    pub(crate) fn draw_lock(&self, cv: &mut Canvas) {
        let Some(k) = &self.lock else { return };
        let (w, h) = (self.w, self.h);
        if !k.peek {
            cv.rect(Rect::new(0.0, 0.0, w, h), Color::hex(0x000000));
        }
        if k.state == State::Away && !k.demo {
            return;
        }
        if k.peek && k.y > 0.5 {
            // Altta beliren ana ekran, sayfa kalktıkça aydınlanır.
            cv.rect(Rect::new(0.0, 0.0, w, h), Color(0, 0, 0, ((1.0 - k.y / h) * 190.0) as u8));
        }
        cv.save();
        cv.clip(Rect::new(0.0, 0.0, w, (h - k.y).max(0.0)));
        cv.transform(Mat::translate(0.0, -k.y));
        self.lock_page(cv, k.y / h, self.now - k.born);
        cv.restore();
    }
    /// Ayarlardaki küçük örnek
    pub(crate) fn lock_preview(&self, cv: &mut Canvas, r: Rect) {
        cv.save();
        cv.clip(r);
        cv.transform(Mat::translate(r.x, r.y).mul(&Mat::scale(r.w / self.w, 0.0, 0.0)));
        self.lock_page(cv, 0.0, 9.0);
        cv.restore();
    }
    /// `f`: ne kadar kalktı (0..1), `t`: açılalı geçen süre
    fn lock_page(&self, cv: &mut Canvas, f: f32, t: f64) {
        let (w, h, u) = (self.w, self.h, self.lock_u());
        let look = self.cfg.lock_look;
        self.lock_back_image(cv, f);
        // Yazılar okunsun diye alt ve üst hafifçe kararır.
        let dark = Color(0, 0, 0, 255);
        let low = if look == 2 { 0.34 } else { 0.58 };
        cv.mesh(Rect::new(0.0, h * 0.42, w, h * 0.58), 1, 10, |_, y| dark.a(y.powf(0.85) * low));
        cv.mesh(Rect::new(0.0, 0.0, w, h * 0.2), 1, 5, |_, y| dark.a((1.0 - y) * 0.42));
        if look == 2 {
            cv.mesh(Rect::new(0.0, h * 0.1, w, h * 0.5), 1, 10, |_, y| dark.a((y * std::f32::consts::PI).sin() * 0.22));
        }
        self.lock_status(cv);
        let mut y = self.top + 24.0 * u;
        if let Some((title, artist, on, all)) = self.lock_music() {
            cv.text_fit(&title, 24.0 * u, y + 32.0 * u, Light, 33.0 * u, WHITE, w - 48.0 * u);
            cv.text_fit(&artist, 24.0 * u, y + 62.0 * u, Light, 21.0 * u, WHITE.a(0.8), w - 48.0 * u);
            for (k, i) in [ic::SKIP_PREVIOUS, if on { ic::PAUSE } else { ic::PLAY_ARROW }, ic::SKIP_NEXT].into_iter().enumerate() {
                if all || k == 1 {
                    let down = self.lock.as_ref().is_some_and(|l| l.press == Some(Spot::Key(k as u8)));
                    let (x, yy) = (w * (0.2 + 0.3 * k as f32), y + 118.0 * u);
                    if down {
                        cv.disc(x, yy, 38.0 * u, WHITE.a(0.28));
                    }
                    cv.icon(i, x, yy, if k == 1 { 62.0 } else { 48.0 } * u, WHITE);
                }
            }
            y += 176.0 * u;
        }
        for (i, (p, n)) in self.lock_news().iter().enumerate() {
            let r = Rect::new(0.0, y + i as f32 * 84.0 * u, w, 80.0 * u);
            let down = self.lock.as_ref().is_some_and(|l| l.press == Some(Spot::Note(p.clone())));
            cv.rect(r, if down { self.acc } else { Color(10, 12, 16, 176) });
            cv.rect(Rect::new(0.0, r.y, 5.0 * u, r.h), self.acc);
            self.lock_icon(cv, p, 46.0 * u, r.cy(), 36.0 * u);
            let label = self.app_of(p).and_then(|a| self.app(&a).map(|x| x.label.clone())).unwrap_or_default();
            let (a, b) = if self.cfg.lock_news == 0 { (n.title.clone(), n.text.clone()) } else { (label, l("yeni bildirim", "new notification").into()) };
            let more = if n.count > 1 { format!("  ({})", n.count) } else { String::new() };
            cv.text_fit(&format!("{a}{more}"), 84.0 * u, r.y + 34.0 * u, Bold, 21.0 * u, WHITE, w - 104.0 * u);
            cv.text_fit(&b, 84.0 * u, r.y + 62.0 * u, Light, 20.0 * u, WHITE.a(0.88), w - 104.0 * u);
        }
        let used = y + self.lock_news().len() as f32 * 84.0 * u;
        let b = h - self.lock_low();
        for (r, s) in self.lock_spots() {
            let (i, on) = match s {
                Spot::Camera => (ic::PHOTO_CAMERA, false),
                Spot::Torch => (ic::FLASHLIGHT_ON, self.device.torch),
                _ => continue,
            };
            if on || self.lock.as_ref().is_some_and(|l| l.press == Some(s)) {
                cv.disc(r.cx() + 8.0 * u, r.cy() + 4.0 * u, 32.0 * u, if on { self.acc } else { WHITE.a(0.28) });
            }
            cv.icon(i, r.cx() + 8.0 * u, r.cy() + 4.0 * u, 36.0 * u, WHITE);
        }
        // Açılışta yazılar sırayla yerine kayar.
        let come = |k: f32| {
            let x = ((t as f32 - k * 0.05) / 0.42).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - x).powi(3);
            ((1.0 - e) * 42.0 * u, e)
        };
        let c = &self.clock;
        let time = self.hhmm(c.hour, c.min);
        let (day, date) = (tr::day(c.wday).to_string(), if tr::english() { format!("{} {}", tr::month(c.month), c.day) } else { format!("{} {}", c.day, tr::month(c.month)) });
        let detail = self.lock_detail();
        let quick = self.lock_counts();
        let put = |cv: &mut Canvas, s: &str, x: f32, y: f32, z: f32, bold: bool, k: f32, a: f32| {
            let (dx, e) = come(k);
            cv.text_fit(s, x * u + dx, y, if bold { Bold } else { Light }, z * u, WHITE.a(e * a), w - x * u - if y > b - 190.0 * u && (self.cfg.lock_cam || self.cfg.lock_torch) { 110.0 } else { 20.0 } * u);
        };
        match look {
            2 => {
                // Ortada: üst üste iri saat
                let (hh, mm) = time.split_once(':').unwrap_or((&time, ""));
                let (dx, e) = come(0.0);
                let z = 190.0 * u;
                let mid = |cv: &mut Canvas, s: &str, y: f32, z: f32, face, c: Color| {
                    let tw = cv.measure(s, face, z);
                    cv.text(s, (w - tw) / 2.0 + dx * 0.4, y, face, z, c);
                };
                let y = (h * 0.345).max(used + z * 0.84);
                mid(cv, hh, y, z, Light, WHITE.a(e));
                mid(cv, mm, y + z * 0.86, z, Light, self.acc.mix(WHITE, 0.62).a(e));
                mid(cv, &format!("{day}, {date}"), y + z * 0.86 + 58.0 * u, 29.0 * u, Light, WHITE.a(e));
                let room = w - if self.cfg.lock_cam || self.cfg.lock_torch { 226.0 } else { 48.0 } * u;
                let mut y = b - if quick.is_empty() { 44.0 } else { 104.0 } * u - (detail.len().max(1) - 1) as f32 * 31.0 * u;
                for (i, s) in detail.iter().enumerate() {
                    let tw = cv.measure(s, if i == 0 { Bold } else { Light }, 22.0 * u).min(room);
                    cv.text_fit(s, (w - tw) / 2.0, y, if i == 0 { Bold } else { Light }, 22.0 * u, WHITE, room + 1.0);
                    y += 31.0 * u;
                }
                let total = quick.len() as f32 * 86.0 * u;
                self.lock_row(cv, &quick, ((w - total) / 2.0).max(24.0 * u), b - 48.0 * u, 1.0);
            }
            3 => {
                // Eğik: Canlı Kilit Ekranı'ndaki gibi büyük, yatık harfler; kaydırırken satırlar ayrı yönlere kayar.
                let turn = -0.16f32;
                cv.save();
                let (px, py) = (w * 0.5, h * 0.56);
                let (sn, cs) = turn.sin_cos();
                cv.transform(Mat([[cs, -sn, px - cs * px + sn * py], [sn, cs, py - sn * px - cs * py], [0.0, 0.0, 1.0]]));
                let x0 = -4.0 * u;
                let big = |cv: &mut Canvas, s: &str, y: f32, max: f32, face, c: Color, dir: f32, k: f32| {
                    let (dx, e) = come(k);
                    let z = (max * w / cv.measure(s, face, 100.0) * 100.0).min(if dir < 0.0 { 210.0 } else { 92.0 } * u);
                    cv.text(s, x0 + 30.0 * u + dx * 2.0 * dir + dir * f * w * 1.5, y, face, z, c.a(e));
                    z
                };
                let y = (h * 0.52).max(used + 180.0 * u);
                big(cv, &time, y, 0.86, Light, WHITE, -1.0, 0.0);
                cv.rect(Rect::new(x0 - 80.0 * u - f * w, y + 26.0 * u, w * 0.78, 5.0 * u), self.acc);
                big(cv, &day, y + 104.0 * u, 0.66, Bold, WHITE, 1.0, 1.0);
                let wide = cv.measure(&date, Light, 100.0) / 100.0;
                let z = (0.62 * w / wide).min(110.0 * u);
                big(cv, &date, y + 126.0 * u + z * 0.82, z * wide / w, Light, WHITE, -1.0, 2.0);
                cv.restore();
                let mut y = b - if quick.is_empty() { 40.0 } else { 100.0 } * u - (detail.len().max(1) - 1) as f32 * 31.0 * u;
                for (i, s) in detail.iter().enumerate() {
                    put(cv, s, 24.0, y, 22.0, i == 0, 3.0 + i as f32, 1.0);
                    y += 31.0 * u;
                }
                self.lock_row(cv, &quick, 24.0 * u, b - 48.0 * u, 1.0);
            }
            _ => {
                let ten = look == 1;
                let mut y = b - if quick.is_empty() { 36.0 } else { 98.0 } * u;
                // Alttan yukarı dizilir; boş olan yer kaplamaz.
                for (i, s) in detail.iter().enumerate().rev() {
                    put(cv, s, 24.0, y, 23.0, i == 0, 3.0 + i as f32, 1.0);
                    y -= 31.0 * u;
                }
                if !detail.is_empty() {
                    y -= 14.0 * u;
                }
                if ten {
                    put(cv, &format!("{day}, {date}"), 24.0, y, 31.0, false, 1.0, 1.0);
                    put(cv, &time, 19.0, y - 48.0 * u, 108.0, false, 0.0, 1.0);
                } else {
                    put(cv, &date, 24.0, y, 43.0, false, 2.0, 1.0);
                    put(cv, &day, 24.0, y - 49.0 * u, 43.0, false, 1.0, 1.0);
                    put(cv, &time, 18.0, y - 110.0 * u, 126.0, false, 0.0, 1.0);
                }
                let (dx, e) = come(5.0);
                self.lock_row(cv, &quick, 24.0 * u + dx, b - 48.0 * u, e);
            }
        }
    }
    /// Hızlı durum: bildirimi olan uygulamalar ve sayıları
    fn lock_counts(&self) -> Vec<(String, u32)> {
        let v: Vec<_> = self.quick_apps().into_iter().filter_map(|p| Some((p.clone(), self.notifs.get(&p).filter(|n| !n.media && n.count > 0)?.count))).collect();
        v
    }
    fn lock_row(&self, cv: &mut Canvas, v: &[(String, u32)], x: f32, y: f32, e: f32) {
        let u = self.lock_u();
        for (i, (p, n)) in v.iter().enumerate() {
            let x = x + i as f32 * 82.0 * u;
            cv.save();
            cv.fade(e);
            self.lock_icon(cv, p, x + 15.0 * u, y, 29.0 * u);
            cv.text(&if *n > 99 { "99+".into() } else { n.to_string() }, x + 36.0 * u, y + 8.5 * u, Light, 25.0 * u, WHITE);
            cv.restore();
        }
    }
    pub(crate) fn lock_icon(&self, cv: &mut Canvas, p: &str, x: f32, y: f32, z: f32) {
        let g = Ground { c: [Color(0, 0, 0, 255); 4], icon: Some(WHITE) };
        let id = self.app_of(p).unwrap_or_else(|| p.into());
        crate::view::app_icon(self, cv, &id, x, y, z, &g, WHITE);
    }
    /// Windows Phone'daki gibi sade üst satır: çekim solda, pil sağda, varsa alarm
    fn lock_status(&self, cv: &mut Canvas) {
        let (s, p, w) = (self.s, &self.phone, self.w);
        let y = self.top / 2.0;
        let mut x = 16.0 * s;
        for i in 0..5 {
            let h = (4.0 + i as f32 * 2.1) * s;
            cv.rect(Rect::new(x, y + 6.0 * s - h, 2.6 * s, h), if p.cell.is_some_and(|c| i <= c as usize) { WHITE } else { WHITE.a(0.3) });
            x += 4.2 * s;
        }
        x += 12.0 * s;
        if let Some(k) = p.wifi {
            cv.icon(ic::WIFI, x, y, 15.0 * s, WHITE.a(0.45 + 0.1375 * k as f32));
            x += 18.0 * s;
        }
        // Windows Phone gibi yalnız simge: yanına saat yazılınca şimdiki saat sanılıyor.
        let soon = self.device.alarm.filter(|a| (0..86_400_000).contains(&(a - self.clock.epoch_ms)));
        if soon.is_some() {
            cv.icon(ic::ALARM, x + 2.0 * s, y, 15.0 * s, WHITE);
        }
        if p.battery > 0 {
            let b = Rect::new(w - 38.0 * s, y - 5.0 * s, 20.0 * s, 10.5 * s);
            cv.frame(b, 1.1 * s, WHITE);
            cv.rect(Rect::new(b.x + b.w, b.y + 3.0 * s, 1.8 * s, 4.5 * s), WHITE);
            let full = b.inset(2.3 * s);
            cv.rect(Rect::new(full.x, full.y, full.w * p.battery.min(100) as f32 / 100.0, full.h), if p.battery <= 15 && !p.charging { Color::hex(0xff5a4a) } else { WHITE });
            let t = if tr::english() { format!("{}%", p.battery) } else { format!("%{}", p.battery) };
            let tw = cv.measure(&t, Light, 12.0 * s);
            cv.text(&t, b.x - 5.0 * s - tw, y + 4.3 * s, Light, 12.0 * s, WHITE);
            if p.charging {
                cv.icon(ic::BOLT, b.x - 14.0 * s - tw, y, 13.0 * s, WHITE);
            }
        }
        // Özgür lisanslı fotoğrafın sahibi, resmin durduğu yerde de yazar.
        if self.cfg.lock_src == DAILY && !self.lock_scene() && self.lock_music().is_none() && self.lock_news().is_empty() && !self.guard.credit.by.is_empty() {
            cv.text_fit(&self.guard.credit.by, 16.0 * s, self.top + 15.0 * s, Light, 10.5 * s, WHITE.a(0.62), w * 0.7);
        }
    }
    fn lock_back_image(&self, cv: &mut Canvas, f: f32) {
        let (w, h) = (self.w, self.h);
        let r = Rect::new(0.0, 0.0, w, h);
        let pic = match self.cfg.lock_src {
            PLAIN => {
                let c = self.acc;
                let d = c.mix(Color::hex(0x05070c), 0.72);
                return cv.tile4(r, 0.0, [c.mix(WHITE, 0.10), c, c.mix(d, 0.55), d], None);
            }
            HOME => self.wall.map(|z| (Tex::Wall, z)),
            SCENE => None,
            _ => self.guard.pic.filter(|_| self.guard.have.is_some()).map(|z| (Tex::Lock, z)),
        };
        let Some((tex, (iw, ih))) = pic else { return scene(self, cv, r, f) };
        cv.rect(r, Color::hex(0x101317));
        // Kalkarken resim yazılardan biraz yavaş gider.
        let k = (w / iw).max(h / ih) * 1.03;
        let (a, b) = ((1.0 - w / (iw * k)) / 2.0, (1.0 - h / (ih * k)) / 2.0);
        let d = f * b;
        cv.image(tex, r, [a, b - d, 1.0 - a, 1.0 - b - d], WHITE, false);
    }
}
impl LockBook {
    fn coming(&mut self, c: Credit) {
        self.next_credit = Some(c);
    }
}

fn rnd(i: u32, k: u32) -> f32 {
    let x = (i.wrapping_mul(374_761_393) ^ k.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
    ((x ^ x >> 15) & 0xffff) as f32 / 65_535.0
}
/// Kenarı belli olmayan ışık halkası
fn shine(cv: &mut Canvas, x: f32, y: f32, r: f32, c: Color, a: f32) {
    cv.mesh(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), 22, 22, |p, q| {
        let d = (2.0 * p - 1.0).hypot(2.0 * q - 1.0);
        c.a((1.0 - d).max(0.0).powf(2.0) * a)
    });
}
/// Dağ sırtı: 0..1 arası yükseklik
fn ridge(x: f32, k: u32) -> f32 {
    let p = k as f32 * 13.7;
    let fold = |v: f32| 1.0 - v.sin().abs();
    (fold(x * 2.1 + p) * 0.55 + fold(x * 4.7 + p * 1.3) * 0.25 + fold(x * 10.3 + p * 2.1) * 0.13 + (x * 27.0 + p).sin() * 0.035 + (x * 61.0 + p * 3.0).sin() * 0.018).clamp(0.0, 1.0)
}
/// Canlı manzara: saate ve havaya göre değişen dağlar, göl ve çamlar. Hiç resim dosyası yoktur.
fn scene(a: &App, cv: &mut Canvas, r: Rect, f: f32) {
    let (w, h) = (r.w, r.h);
    let t = if a.saving() { 0.0 } else { a.now as f32 };
    let min = a.clock.hour as f32 * 60.0 + a.clock.min as f32;
    let (up, down) = a.weather.as_ref().filter(|w| w.sunset > w.sunrise).map_or((400.0, 1150.0), |w| (w.sunrise as f32, w.sunset as f32));
    let sky = a.weather.as_ref().map_or(Sky::Clear, |w| wx::sky(w.code));
    // 0 gece, 1 gündüz; `glow` gün doğumu ve batımında en çok
    let day = (((min - up) / 50.0).clamp(-1.0, 1.0).min(((down - min) / 50.0).clamp(-1.0, 1.0)) + 1.0) / 2.0;
    let near = (min - up).abs().min((min - down).abs());
    let glow = (1.0 - near / 75.0).clamp(0.0, 1.0);
    let hx = Color::hex;
    let grey = match sky {
        Sky::Clear => 0.0,
        Sky::Partly => 0.15,
        Sky::Snow | Sky::Fog => 0.6,
        _ => 0.7,
    };
    let tone = |night: u32, noon: u32, dusk: u32, g: u32| hx(night).mix(hx(noon), day).mix(hx(dusk), glow * 0.85).mix(hx(g).mix(hx(night), 1.0 - day), grey * 0.8);
    let top = tone(0x050a1f, 0x1d6fc0, 0x2a2f6b, 0x59687a);
    let low = tone(0x22345f, 0xbfe0f2, 0xffa35c, 0xaab5bf);
    let base = h * 0.63;
    cv.mesh(Rect::new(0.0, 0.0, w, base + 2.0), 1, 16, |_, y| top.mix(low, y.powf(1.25)));
    let u = w / 480.0;
    // Yıldızlar ve kayan yıldız
    if day < 0.6 && grey < 0.5 {
        for i in 0..90 {
            let tw = 0.5 + 0.5 * (t * (0.8 + rnd(i, 3)) + i as f32).sin();
            cv.disc(rnd(i, 1) * w, rnd(i, 2).powf(1.3) * base * 0.9, (0.6 + rnd(i, 4) * 1.3) * u, WHITE.a((0.35 + 0.5 * tw) * (1.0 - day * 1.6).max(0.0)));
        }
        let m = (t * 0.09).fract();
        if m < 0.05 && t > 0.0 {
            let (x, y) = (w * (0.9 - m * 9.0), h * (0.08 + m * 2.2));
            cv.line((x, y), (x + 70.0 * u, y - 18.0 * u), 1.6 * u, WHITE.a((1.0 - (m / 0.05 - 0.5).abs() * 2.0) * 0.9));
        }
    }
    // Güneş ya da ay, günün saatine göre yayda
    let g = ((min - up) / (down - up).max(1.0)).clamp(-0.06, 1.06);
    if grey < 0.55 {
        if min > up - 30.0 && min < down + 30.0 {
            let (x, y) = (w * (0.1 + 0.8 * g), base - (g * std::f32::consts::PI).sin().max(-0.1) * h * 0.46 + 8.0 * u);
            let c = hx(0xfff4cf).mix(hx(0xffb054), glow);
            shine(cv, x, y, 230.0 * u, c, 0.5);
            cv.disc(x, y, 30.0 * u, c);
        } else {
            let n = ((min - down).rem_euclid(1440.0) / (1440.0 - down + up)).clamp(0.0, 1.0);
            let (x, y) = (w * (0.14 + 0.72 * n), base - (n * std::f32::consts::PI).sin() * h * 0.42);
            shine(cv, x, y, 170.0 * u, hx(0xdfe8ff), 0.28);
            cv.disc(x, y, 24.0 * u, hx(0xf0f2ec));
            for (dx, dy, z) in [(-7.0, -5.0, 5.0), (6.0, 3.0, 6.5), (-3.0, 9.0, 3.6), (9.0, -9.0, 3.0)] {
                cv.disc(x + dx * u, y + dy * u, z * u, hx(0xd2d6d2));
            }
        }
    }
    // Bulutlar
    let n = match sky {
        Sky::Clear => 2,
        Sky::Partly => 5,
        _ => 9,
    };
    let puff = WHITE.mix(low, 0.35).mix(hx(0x1a2238), (1.0 - day) * 0.75).mix(hx(0x4a525c), if matches!(sky, Sky::Rain | Sky::Storm) { 0.45 } else { 0.0 });
    for i in 0..n {
        let z = (26.0 + rnd(i, 5) * 34.0) * u;
        let span = w + 360.0 * u;
        let x = (rnd(i, 6) * span + t * (2.0 + rnd(i, 7) * 4.0) * u).rem_euclid(span) - 180.0 * u;
        let y = h * (0.09 + rnd(i, 8) * 0.26);
        // Düz tabanlı, tek renk bulut: üst üste binen yerler iz bırakmasın diye gökyüzüyle önceden karışır.
        let c = top.mix(low, (y / base).powf(1.25)).mix(puff, 0.34 + 0.3 * grey + 0.16 * day);
        let b = z * 0.30;
        for (o, up, r) in [(-1.55, 0.0, 0.30), (-0.95, 0.22, 0.46), (-0.15, 0.5, 0.66), (0.62, 0.3, 0.52), (1.25, 0.06, 0.36), (1.7, 0.0, 0.30)] {
            let r = z * r * (0.9 + rnd(i * 7 + (o * 10.0) as i32 as u32, 9) * 0.2);
            cv.disc(x + o * z, (y - up * z).min(y + b - r), r, c);
        }
        cv.rect(Rect::new(x - 1.55 * z, y - b * 0.2, 3.25 * z, b * 1.2), c);
    }
    // Uzaktan yakına dağlar: uzaktakiler gökyüzüne karışır, tepelerinde kar
    let drift = f * 26.0 * u;
    let layers: [(f32, f32, f32, u32, u32); 4] = [(0.0, 0.25, 1.0, 0x8fa9c4, 0x1b2747), (0.02, 0.19, 1.35, 0x5f7f9f, 0x131d38), (0.055, 0.13, 1.9, 0x3d5f6f, 0x0d152b), (0.09, 0.075, 2.7, 0x2a4a44, 0x080e1d)];
    for (k, (dy, amp, freq, noon, night)) in layers.into_iter().enumerate() {
        let c = hx(night).mix(hx(noon), day).mix(hx(0x6a3a4a), glow * 0.38).mix(low, [0.45, 0.26, 0.1, 0.0][k]).mix(hx(0x8b949c).mix(hx(night), 1.0 - day), grey * 0.35);
        let y0 = base + h * dy - drift * (3 - k) as f32 * 0.5;
        let n = 96;
        let at = |i: i32| {
            let x = i as f32 / n as f32;
            (w * x, y0 - ridge(x * freq + 0.3, k as u32 + 1) * h * amp)
        };
        for i in 0..n {
            let (p, q) = (at(i), at(i + 1));
            cv.poly(&[p, (q.0 + 0.6, q.1), (q.0 + 0.6, h), (p.0, h)], c);
            // Kar: yalnız yüksek yerlerde, güneş alan yamaç daha parlak
            if k < 2 {
                let snow = WHITE.mix(low, 0.25).mix(hx(0x8fa2cc), (1.0 - day) * 0.7).a(if q.1 < p.1 { 0.5 } else { 0.85 });
                let line = y0 - h * amp * 0.56;
                // Karın alt sınırı dişli ama kesintisizdir: her köşenin kalınlığı iki yanında aynı hesaplanır.
                let deep = |i: i32, y: f32| ((line - y) * (0.5 + 0.34 * if i % 4 < 2 { 1.0 } else { -0.6 } * (0.7 + 0.6 * rnd(i as u32 / 2, 30 + k as u32)))).max(0.0);
                let (a, b) = (deep(i, p.1), deep(i + 1, q.1));
                if a + b > 0.0 {
                    cv.poly(&[p, (q.0 + 0.6, q.1), (q.0 + 0.6, q.1 + b), (p.0, p.1 + a)], snow);
                }
            }
        }
    }
    // Göl: gökyüzünün soluk yansıması ve ışıltı
    let lake = base + h * 0.10;
    cv.mesh(Rect::new(0.0, lake, w, h - lake), 1, 8, |_, y| low.mix(top, 0.25 + y * 0.6).mix(hx(0x0b1a2a), 0.35 + y * 0.25));
    for i in 0..34 {
        let y = lake + rnd(i, 10).powf(1.6) * (h * 0.2);
        let wide = (18.0 + rnd(i, 11) * 70.0) * u * (0.4 + (y - lake) / (h * 0.2));
        let x = rnd(i, 12) * w + (t * 0.5 + i as f32).sin() * 9.0 * u;
        cv.rect(Rect::new(x, y, wide, 1.3 * u), WHITE.a(0.05 + 0.10 * (0.5 + 0.5 * (t * 1.1 + i as f32 * 2.0).sin())));
    }
    // Kıyıdaki çamlar
    let tree = hx(0x04070f).mix(hx(0x16302a), day).mix(hx(0x2a1a22), glow * 0.3);
    let shore = |x: f32| h * 0.80 + (x * 5.0).sin() * h * 0.008 - ((x - 0.1).abs().min((x - 0.95).abs()) < 0.35) as u8 as f32 * 0.0;
    for i in 0..26 {
        let x = rnd(i, 13);
        // Ortası açık kalsın ki göl görünsün.
        let side = (x - 0.5).abs() * 2.0;
        if side < 0.34 {
            continue;
        }
        let z = h * (0.05 + 0.11 * side * (0.6 + rnd(i, 14) * 0.5));
        let (bx, by) = (x * w, shore(x) + h * 0.03 * rnd(i, 15) + drift * 0.6);
        let sway = (t * 0.9 + i as f32).sin() * z * 0.008;
        cv.rect(Rect::new(bx - z * 0.022, by - z * 0.12, z * 0.044, z * 0.2), tree);
        for k in 0..5 {
            let g = k as f32 / 5.0;
            let (yy, ww) = (by - z * (0.08 + g * 0.72), z * 0.21 * (1.0 - g * 0.78));
            cv.poly(&[(bx - ww, yy), (bx + ww, yy), (bx + sway * (1.0 + g), yy - z * 0.30)], tree);
        }
    }
    for i in 0..40 {
        let (p, q) = (i as f32 / 40.0, (i + 1) as f32 / 40.0);
        let bump = |x: f32| shore(x) + h * 0.035 - (x - 0.5).abs() * h * 0.05 + drift * 0.6;
        cv.poly(&[(p * w, bump(p)), (q * w + 0.6, bump(q)), (q * w + 0.6, h), (p * w, h)], tree);
    }
    match sky {
        Sky::Rain | Sky::Storm => {
            for i in 0..90 {
                let y = (rnd(i, 16) * h + t * (900.0 + rnd(i, 17) * 500.0) * u).rem_euclid(h + 60.0 * u) - 40.0 * u;
                let x = rnd(i, 18) * (w + 80.0 * u) - y * 0.07;
                cv.line((x, y), (x - 2.2 * u, y + 26.0 * u), 1.3 * u, WHITE.a(0.22));
            }
            if sky == Sky::Storm && (t * 0.31).fract() < 0.03 && t > 0.0 {
                cv.rect(r, WHITE.a(0.25));
            }
        }
        Sky::Snow => {
            for i in 0..90 {
                let y = (rnd(i, 19) * h + t * (40.0 + rnd(i, 20) * 50.0) * u).rem_euclid(h + 12.0 * u) - 6.0 * u;
                cv.disc(rnd(i, 21) * w + (t * 0.8 + i as f32).sin() * 12.0 * u, y, (1.4 + rnd(i, 22) * 2.6) * u, WHITE.a(0.75));
            }
        }
        Sky::Fog => cv.mesh(Rect::new(0.0, h * 0.42, w, h * 0.36), 1, 8, |_, y| hx(0xd5dbe0).mix(hx(0x2a3348), 1.0 - day).a((y * std::f32::consts::PI).sin() * 0.55)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn photo_of_the_day() {
        let s = r#"{"tfa":{},"image":{"title":"File:A b.jpg","thumbnail":{"source":"https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/A_b.jpg/960px-A_b.jpg?utm_source=x","width":640,"height":427},
        "image":{"source":"https://upload.wikimedia.org/wikipedia/commons/a/ab/A_b.jpg?utm_source=x","width":6000,"height":4000},"file_page":"https://commons.wikimedia.org/wiki/File:A_b.jpg","artist":{"text":"Ada\tLovelace"},"license":{"type":"CC BY-SA 4.0"},"description":{"text":"Bir göl","lang":"tr"}}}"#;
        let (u, c) = daily(s, 7).unwrap();
        assert_eq!(u, "https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/A_b.jpg/3840px-A_b.jpg");
        assert_eq!((c.by.as_str(), c.title.as_str(), c.day), ("Ada Lovelace, CC BY-SA 4.0", "Bir göl", 7));
        // Küçük resim olduğu gibi alınır; başka sunucu kabul edilmez.
        let small = s.replace("6000", "900").replace("4000", "1400");
        assert_eq!(daily(&small, 7).unwrap().0, "https://upload.wikimedia.org/wikipedia/commons/a/ab/A_b.jpg");
        assert!(daily(&s.replace("wikimedia.org", "kotu.org"), 7).is_none());
        assert!(daily("{}", 7).is_none() && daily("", 7).is_none());
        assert_eq!(daily_url(20_820), "https://tr.wikipedia.org/api/rest_v1/feed/featured/2027/01/02");
    }
}
