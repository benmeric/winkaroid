//! Mağaza: Lumia'daki gibi yana kaydırılan başlıklar, karo karo uygulamalar. Liste ve paketler projenin
//! GitHub deposundaki `store` klasöründen gelir; her paket imzalıdır.
use super::*;
use crate::weather::Json;
use crate::app::{Action, AppInfo, Req, ShopAct};
use crate::canvas::Tex;
use crate::mini::{bag, open_pack, shape, Card, API, BRAND, SHOP};
use std::collections::HashMap;

pub const NET_SHOP: u8 = 22;
pub const NET_PACK: u8 = 23;
const HOUR: i64 = 3_600_000;
/// Mağazadan kaldırılanlar; 5.0'da kurulduysa güncellemeyle birlikte silinir.
const RETIRED: [&str; 3] = ["silgi", "katla", "kasif"];

fn shot(c: &Card, k: u8) -> String {
    format!("{}/{}-{}-{}.jpg", base(), c.id, l("tr", "en"), k + 1)
}

#[derive(Default)]
pub struct Shop {
    /// Mağazadaki uygulamalar
    pub cards: Vec<Card>,
    /// Kurulu olanlar
    pub have: Vec<Card>,
    /// Kimlik -> imzalı paket metni ve uygulamanın verisi
    pub packs: HashMap<String, String>,
    pub data: HashMap<String, String>,
    pub tab: usize,
    /// Ayrıntısı açık olan
    pub pick: String,
    pub wait: bool,
    /// İndirilen paket
    pub busy: Option<String>,
    pub err: String,
    due: i64,
    /// Kendiliğinden güncelleme: sıradakiler, son bakış, liste bunun için mi istendi
    queue: Vec<String>,
    looked: i64,
    quiet: bool,
    /// Açılışta kaldırılan karoların yeri kapatılacak
    pub cleaned: bool,
    /// Kaldırma düğmesine bir kez basıldı
    pub armed: bool,
}

/// Kayıt adları `&'static str` ister; uygulama sayısı az olduğundan bir kez ayrılıp saklanır.
pub fn file(kind: &str, id: &str) -> &'static str {
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let mut g = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let k = format!("{kind}-{id}");
    g.entry(k.clone()).or_insert_with(|| Box::leak(k.into_boxed_str()))
}
fn base() -> String {
    format!("https://raw.githubusercontent.com/{}/HEAD/store", crate::update::REPO)
}
fn list(s: &str) -> Option<Vec<Card>> {
    let j = Json::parse(s)?;
    Some(j.get("apps")?.list().iter().filter_map(Card::parse).filter(|c| c.api <= API).collect())
}

impl App {
    pub(crate) fn restore_shop(&mut self, read: &dyn Fn(&str) -> Option<String>) {
        let some = |n: &str| read(n).filter(|s| !s.is_empty());
        self.restore_boards(read);
        self.restore_lock(&read("kilit").unwrap_or_default());
        self.shop.looked = some("magaza-bakis").and_then(|s| s.strip_prefix(concat!(env!("CARGO_PKG_VERSION"), " "))?.trim().parse().ok()).unwrap_or(0);
        self.shop.cards = some("katalog").and_then(|s| list(&s)).unwrap_or_default();
        for id in some("magaza").unwrap_or_default().split_whitespace() {
            if RETIRED.contains(&id) {
                for k in ["uyg", "veri"] {
                    self.actions.push(Action::Save(file(k, id), String::new()));
                }
                let app = format!("{}{id}", crate::mini::MINI);
                let n = self.tiles.len();
                for t in self.tiles.iter_mut() {
                    if let crate::grid::What::Folder { kids, .. } = &mut t.what {
                        kids.retain(|k| k.app() != Some(app.as_str()));
                    }
                }
                self.tiles.retain(|t| t.app() != Some(app.as_str()));
                self.shop.cleaned |= n != self.tiles.len();
                continue;
            }
            let Some(p) = some(file("uyg", id)) else { continue };
            // Tanıtım satırı yeter; imza açılışta denetlenir.
            let Some(c) = p.lines().nth(1).and_then(Json::parse).as_ref().and_then(Card::parse).filter(|c| c.id == id) else { continue };
            if let Some(d) = some(file("veri", id)) {
                self.shop.data.insert(id.into(), d);
            }
            self.shop.packs.insert(id.into(), p);
            self.shop.have.push(c);
        }
        if some("magaza").is_some_and(|s| s.split_whitespace().any(|x| RETIRED.contains(&x))) {
            let s = self.shop.have.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(" ");
            self.actions.push(Action::Save("magaza", s));
        }
        if some("web").is_some() {
            self.web_left = true;
            self.web_erase();
        }
    }
    /// Uygulama listesine girenler: mağaza ve kurulu mağaza uygulamaları
    pub(crate) fn own_apps(&self) -> Vec<AppInfo> {
        let one = |id: String, label: &str| AppInfo { id, label: label.into(), system: true, installed: 0, cat: -1 };
        let mut v = vec![one(SHOP.into(), l("WinKaroid Mağaza", "WinKaroid Store"))];
        v.extend(self.shop.have.iter().map(|c| one(c.app(), c.name())));
        v
    }
    pub fn mini_card(&self, id: &str) -> Option<&Card> {
        let id = crate::live::mini_id(id)?.0;
        self.shop.have.iter().chain(&self.shop.cards).find(|c| c.id == id)
    }
    fn shop_ids(&mut self) {
        let s = self.shop.have.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(" ");
        self.actions.push(Action::Save("magaza", s));
        let v = self.apps.iter().filter(|a| !a.id.starts_with(crate::mini::MINI)).cloned().collect();
        self.set_apps(v);
    }
    pub(crate) fn open_shop(&mut self) {
        self.shop.tab = 0;
        self.open(Page::Store);
        if self.clock.epoch_ms >= self.shop.due {
            self.shop_load();
        }
    }
    pub(crate) fn shop_load(&mut self) {
        self.shop.wait = true;
        self.shop.err.clear();
        self.actions.push(Action::Http(Req { tag: NET_SHOP, url: format!("{}/catalog.json", base()), ..Req::default() }));
    }
    /// Açık olan uygulamanın ekran görüntülerini ister.
    pub(crate) fn shop_shots(&mut self) {
        let v = self.shop.cards.iter().find(|c| c.id == self.shop.pick).map(|c| (0..c.shots).map(|k| shot(c, k)).collect()).unwrap_or_default();
        self.want_pictures(v);
    }
    /// Yüklü uygulamaların yenisi var mı: altı saatte bir ve WinKaroid güncellenince
    pub(crate) fn tend_shop(&mut self, now: i64) {
        if !self.cfg.auto_apps || self.shop.have.is_empty() || self.shop.busy.is_some() {
            return;
        }
        if let Some(id) = self.shop.queue.pop() {
            // Açık olan uygulama elinden alınmaz; bir sonraki bakışta güncellenir.
            if !self.mini.borrow().as_ref().is_some_and(|r| r.id == id) {
                self.shop.quiet = true;
                self.shop_fetch(id);
            }
        } else if now - self.shop.looked > 6 * HOUR && !self.shop.wait && self.live.net.up {
            self.shop.looked = now;
            self.shop.quiet = true;
            self.actions.push(Action::Save("magaza-bakis", format!("{} {now}", env!("CARGO_PKG_VERSION"))));
            self.shop_load();
        }
    }
    pub(crate) fn shop_get(&mut self) {
        let id = self.shop.pick.clone();
        self.shop_fetch(id);
    }
    fn shop_fetch(&mut self, id: String) {
        if self.shop.busy.is_some() {
            return;
        }
        self.shop.err.clear();
        self.actions.push(Action::Http(Req { tag: NET_PACK, url: format!("{}/{id}.wka", base()), ..Req::default() }));
        self.shop.busy = Some(id);
    }
    pub(crate) fn got_shop(&mut self, tag: u8, body: Result<String, String>) {
        if tag == NET_SHOP {
            self.shop.wait = false;
            match body.map(|b| (list(&b), b)) {
                Ok((Some(v), b)) => {
                    self.shop.cards = v;
                    if std::mem::take(&mut self.shop.quiet) {
                        self.shop.queue = self.shop.have.iter().filter(|h| self.shop_state(&h.id) == 2).map(|h| h.id.clone()).collect();
                    }
                    self.shop.due = self.clock.epoch_ms + HOUR;
                    self.actions.push(Action::Save("katalog", b));
                }
                Ok(_) => self.shop.err = l("liste okunamadı", "could not read the list").into(),
                Err(e) if e.starts_with("HTTP 404") => self.shop.err = l("Mağaza henüz açılmadı.", "The store is not open yet.").into(),
                Err(e) => self.shop.err = crate::feed::explain(&e),
            }
            return;
        }
        let Some(id) = self.shop.busy.take() else { return };
        let quiet = std::mem::take(&mut self.shop.quiet);
        let pack = match body {
            Ok(b) => b,
            Err(_) if quiet => return,
            Err(e) => return self.shop.err = crate::feed::explain(&e),
        };
        let card = match open_pack(&pack) {
            Ok((c, _)) => c,
            Err(e) => return self.shop.err = e.into(),
        };
        let old = self.shop.have.iter().find(|c| c.id == id).map(|c| c.ver);
        // Başka uygulamanın ya da eski sürümün paketi kabul edilmez.
        if card.id != id || card.api > API || old.is_some_and(|v| v > card.ver) {
            return self.shop.err = l("paket beklenen sürüm değil", "not the expected version").into();
        }
        if self.mini.borrow().as_ref().is_some_and(|r| r.id == id) {
            self.drop_mini();
        }
        self.actions.push(Action::Save(file("uyg", &id), pack.clone()));
        self.shop.packs.insert(id.clone(), pack);
        self.say(format!("{} {}", card.name(), if old.is_some() { l("güncellendi", "updated") } else { l("yüklendi", "installed") }));
        self.shop.have.retain(|c| c.id != id);
        self.shop.have.push(card);
        self.shop_ids();
    }
    pub(crate) fn shop_remove(&mut self) {
        if !std::mem::replace(&mut self.shop.armed, true) {
            return;
        }
        self.shop.armed = false;
        let id = self.shop.pick.clone();
        if self.mini.borrow().as_ref().is_some_and(|r| r.id == id) {
            self.drop_mini();
        }
        self.shop.have.retain(|c| c.id != id);
        self.shop.packs.remove(&id);
        self.shop.data.remove(&id);
        for k in ["uyg", "veri"] {
            self.actions.push(Action::Save(file(k, &id), String::new()));
        }
        if id == "saat" {
            self.actions.push(Action::Alarms(String::new()));
        }
        self.drop_boards(&id);
        // Ana sayfadaki karoları da gider.
        let app = format!("{}{id}", crate::mini::MINI);
        let gone: Vec<u32> = self.tiles.iter().chain(self.tiles.iter().filter_map(|t| t.kids()).flatten()).filter(|t| t.app().is_some_and(|x| x == app || x.strip_prefix(app.as_str()).is_some_and(|r| r.starts_with(':')))).map(|t| t.uid).collect();
        for u in gone {
            self.unpin(u);
        }
        self.shop_ids();
    }
    /// 0: yok, 1: kurulu, 2: yenisi var
    pub(crate) fn shop_state(&self, id: &str) -> u8 {
        let Some(h) = self.shop.have.iter().find(|c| c.id == id) else { return 0 };
        1 + self.shop.cards.iter().any(|c| c.id == id && c.ver > h.ver) as u8
    }
    pub(crate) fn shop_pin(&mut self) {
        let app = format!("{}{}", crate::mini::MINI, self.shop.pick);
        self.pin(&app);
        self.say(l("Ana sayfaya eklendi", "Added to the home page").into());
    }
}

// ---- çizim ---------------------------------------------------------------------------------

pub(crate) fn tabs() -> [&'static str; 3] {
    [l("öne çıkan", "featured"), l("uygulamalar", "apps"), l("yüklü", "installed")]
}
fn kb(n: u32) -> String {
    format!("{} KB", n.div_ceil(1024).max(1))
}
/// Uygulama karosu: kendi rengi ve simgesi
fn face(a: &App, cv: &mut Canvas, r: Rect, c: &Card) {
    cv.tile(r, r.w * 0.11, c.color, None);
    shape(cv, &c.icon, r.cx(), r.cy(), r.w * 0.56, WHITE, c.color);
    if a.shop_state(&c.id) == 2 {
        let z = r.w * 0.15;
        cv.disc(r.x + r.w - z * 1.2, r.y + r.h - z * 1.2, z, WHITE);
        cv.icon(ic::DOWNLOAD, r.x + r.w - z * 1.2, r.y + r.h - z * 1.2, z * 1.4, c.color);
    }
}
/// Büyük başlıklar: seçili olan solda parlak, sıradakiler soluk ve ekrandan taşar.
fn pivot(u: &mut Ui, cv: &mut Canvas, names: &[&str], sel: usize) {
    let (a, t, s) = (u.a, u.t, u.s);
    let z = 46.0 * s;
    let mut x = u.m - 2.0 * s + (1.0 - ease_out(a.turn)) * 40.0 * s;
    for k in 0..names.len() {
        let i = (sel + k) % names.len();
        let w = cv.measure(names[i], Light, z);
        cv.text(names[i], x, u.y + 44.0 * s, Light, z, if k == 0 { t.fg } else { t.fg.a(0.32) });
        cv.hit(Rect::new(x, u.y, w, 60.0 * s), Hit::Set(Set::Shop(ShopAct::Tab(i))));
        x += w + 18.0 * s;
        if x > a.w {
            break;
        }
    }
    u.y += 74.0 * s;
}

pub(super) fn draw(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s, m) = (u.a, u.t, u.s, u.m);
    bag(cv, m + 13.0 * s, u.y + 21.0 * s, 32.0 * s, if a.cfg.dark { WHITE } else { t.fg }, if a.cfg.dark { BRAND } else { [t.bg; 3] });
    cv.text(l("WINKAROID MAĞAZA", "WINKAROID STORE"), m + 40.0 * s, u.y + 29.0 * s, Bold, 14.0 * s, t.fg);
    u.y += 42.0 * s;
    if a.shown == Page::Goods {
        return goods(u, cv);
    }
    let sh = &a.shop;
    pivot(u, cv, &tabs(), sh.tab);
    let v: Vec<&Card> = if sh.tab == 2 { sh.have.iter().collect() } else { sh.cards.iter().collect() };
    // Vitrin: listenin ilki, büyük karo
    if let (0, Some(c)) = (sh.tab, v.first()) {
        let r = Rect::new(m, u.y, u.wide(), 232.0 * s);
        let hit = Hit::Set(Set::Shop(ShopAct::Show(0, 0)));
        pose(a, cv, r, hit);
        let far = c.color.mix(Color::hex(0x0a0a12), 0.62);
        let mid = c.color.mix(far, 0.45);
        cv.tile4(r, 14.0 * s, [c.color, mid, mid, far], None);
        cv.save();
        cv.clip(r);
        shape(cv, &c.icon, r.x + r.w - 76.0 * s, r.y + 92.0 * s, 210.0 * s, WHITE.a(0.10), WHITE.a(0.0));
        cv.restore();
        shape(cv, &c.icon, r.x + 54.0 * s, r.y + 60.0 * s, 72.0 * s, WHITE, c.color);
        cv.text_fit(c.name(), r.x + 17.0 * s, r.y + 148.0 * s, Light, 46.0 * s, WHITE, r.w - 34.0 * s);
        cv.paragraph(c.short(), r.x + 19.0 * s, r.y + 178.0 * s, Light, 16.5 * s, WHITE.a(0.92), r.w - 38.0 * s, 2);
        cv.hit(r, hit);
        cv.restore();
        u.y += r.h + 6.0 * s;
    }
    if !v.is_empty() && sh.tab == 0 {
        u.head(cv, l("Yeni", "New"));
    }
    // Lumia'daki liste: solda karo, sağda ad ve kısa tanıtım
    for (i, c) in v.iter().enumerate() {
        let r = Rect::new(m, u.y, u.wide(), 96.0 * s);
        let hit = Hit::Set(Set::Shop(ShopAct::Show(sh.tab as u8, i as u8)));
        pose(a, cv, r, hit);
        face(a, cv, Rect::new(r.x, r.y, r.h, r.h), c);
        let (x, w) = (r.x + r.h + 14.0 * s, r.w - r.h - 14.0 * s);
        cv.text_fit(c.name(), x, r.y + 22.0 * s, Light, 24.0 * s, t.fg, w);
        cv.paragraph(c.short(), x, r.y + 44.0 * s, Light, 14.5 * s, t.dim, w, 2);
        let note = match a.shop_state(&c.id) {
            2 => l("güncelleme var", "update ready").to_string(),
            1 => l("yüklü", "installed").to_string(),
            _ => format!("{} · {}", l("ücretsiz", "free"), kb(c.size)),
        };
        cv.text_fit(&note, x, r.y + 90.0 * s, Bold, 13.5 * s, t.acc, w);
        cv.hit(r, hit);
        cv.restore();
        u.y += r.h + 16.0 * s;
    }
    if sh.wait {
        u.text(cv, l("Liste alınıyor…", "Getting the list…"));
    } else if !sh.err.is_empty() {
        u.text(cv, &sh.err);
        u.button(cv, l("yeniden dene", "try again"), "", Set::Shop(ShopAct::Load));
    } else if v.is_empty() {
        u.text(cv, if sh.tab == 2 { l("Henüz bir şey yüklemedin.", "Nothing installed yet.") } else { l("Burada henüz bir şey yok.", "Nothing here yet.") });
    }
    if sh.tab == 0 {
        u.y += 6.0 * s;
        u.text(cv, l("Bu uygulamalar APK değildir: Rust ile yazılır, küçücüktür ve WinKaroid'in içinde, telefonun geri kalanından ayrı çalışır.", "These are not APKs: they are written in Rust, are tiny and run inside WinKaroid, apart from the rest of the phone."));
    }
}

fn goods(u: &mut Ui, cv: &mut Canvas) {
    let (a, t, s, m) = (u.a, u.t, u.s, u.m);
    let sh = &a.shop;
    let state = a.shop_state(&sh.pick);
    let (new, old) = (sh.cards.iter().find(|c| c.id == sh.pick), sh.have.iter().find(|c| c.id == sh.pick));
    let Some(c) = new.or(old) else { return };
    cv.text_fit(c.name(), m - 2.0 * s, u.y + 44.0 * s, Light, 46.0 * s, t.fg, u.wide());
    u.y += 66.0 * s;
    let z = 118.0 * s;
    face(a, cv, Rect::new(m, u.y, z, z), c);
    let x = m + z + 16.0 * s;
    let room = a.w - x - m;
    let n = cv.paragraph(c.short(), x, u.y + 16.0 * s, Light, 16.0 * s, t.fg, room, 3) as f32;
    cv.text_fit(&c.by, x, u.y + (22.0 + n * 20.5) * s, Light, 14.0 * s, t.dim, room);
    cv.text_fit(&format!("{} · {}", l("ücretsiz", "free"), kb(c.size)), x, u.y + (42.0 + n * 20.5) * s, Light, 14.0 * s, t.acc, room);
    u.y += z + 14.0 * s;
    let busy = sh.busy.as_deref() == Some(c.id.as_str());
    if busy {
        crate::feed::dots(a, cv, Rect::new(m, u.y + 18.0 * s, u.wide(), 5.0 * s), t.acc);
        cv.text(l("yükleniyor…", "installing…"), m, u.y + 48.0 * s, Light, 16.0 * s, t.dim);
        u.y += 60.0 * s;
    } else {
        let mut v = vec![];
        match state {
            0 => v.push((l("yükle", "install"), ShopAct::Get)),
            k => {
                v.push((l("aç", "open"), ShopAct::Run));
                if k == 2 {
                    v.push((l("güncelle", "update"), ShopAct::Get));
                }
            }
        }
        if state > 0 {
            v.push((l("ana sayfaya ekle", "pin to start"), ShopAct::Pin));
            v.push((if sh.armed { l("emin misin?", "are you sure?") } else { l("kaldır", "remove") }, ShopAct::Remove));
        }
        let g = 8.0 * s;
        let n = if v.len() == 1 { 1 } else { 2 };
        let w = (u.wide() - (n - 1) as f32 * g) / n as f32;
        for (i, (name, act)) in v.iter().enumerate() {
            let r = Rect::new(m + (i % n) as f32 * (w + g), u.y + (i / n) as f32 * 52.0 * s, w, 44.0 * s);
            let hit = Hit::Set(Set::Shop(*act));
            pose(a, cv, r, hit);
            if i == 0 {
                cv.rect(r, t.acc);
            } else {
                cv.frame(r, 1.8 * s, t.fg);
            }
            let tw = cv.measure(name, Light, 17.0 * s).min(w - 8.0 * s);
            cv.text_fit(name, r.cx() - tw / 2.0, r.cy() + 6.0 * s, Light, 17.0 * s, if i == 0 { crate::ground::ink(t.acc) } else { t.fg }, w - 6.0 * s);
            cv.hit(r, hit);
            cv.restore();
        }
        u.y += v.len().div_ceil(n) as f32 * 52.0 * s + 4.0 * s;
    }
    if !sh.err.is_empty() {
        u.text(cv, &sh.err);
    }
    let long = |u: &mut Ui, cv: &mut Canvas, x: &str| {
        for x in x.split('\n').filter(|x| !x.is_empty()) {
            let n = cv.paragraph(x, m, u.y + 18.0 * s, Light, 16.0 * s, t.fg, u.wide(), 30) as f32;
            u.y += (n * 20.5 + 10.0) * s;
        }
        u.y += 4.0 * s;
    };
    // Ekran görüntüleri
    if let Some(n) = new.filter(|c| c.shots > 0) {
        u.head(cv, l("Ekran görüntüleri", "Screenshots"));
        let g = 8.0 * s;
        let w = (u.wide() - 2.0 * g) / 3.0;
        for k in 0..n.shots.min(3) {
            let r = Rect::new(m + k as f32 * (w + g), u.y, w, w * 2.0);
            match a.live.shots.get(&shot(n, k)) {
                Some(z) => {
                    let f = (r.w / z.w).max(r.h / z.h);
                    let (p, q) = ((1.0 - r.w / (z.w * f)) / 2.0, (1.0 - r.h / (z.h * f)) / 2.0);
                    cv.image(Tex::News(z.slot), r, [p, q, 1.0 - p, 1.0 - q], WHITE, false);
                }
                None => cv.rect(r, t.fg.a(0.08)),
            }
        }
        u.y += w * 2.0 + 18.0 * s;
    }
    u.head(cv, l("Açıklama", "Description"));
    long(u, cv, c.long());
    if !c.news().is_empty() {
        u.head(cv, l("Bu sürümde", "In this version"));
        long(u, cv, c.news());
    }
    u.head(cv, l("Neye erişir?", "What can it reach?"));
    let hosts;
    long(u, cv, if c.web {
        l("Açtığın web sayfaları. Dosyalarına, kişilerine, bildirimlerine ve konumuna erişemez.", "The web pages you open. Not your files, contacts, notifications or location.")
    } else if c.photos {
        l("İzin verirsen fotoğraf ve videolarına. İnternete çıkamaz; bir fotoğraf ancak sen paylaşırsan telefondan ayrılır.", "Your photos and videos, if you allow it. It has no internet; a photo leaves the phone only when you share it.")
    } else if !c.hosts.is_empty() {
        // Gittiği yerler açıkça yazılır.
        hosts = format!("{} {}. {}", l("Yalnız şu sunuculara bağlanır:", "It connects only to:"), c.hosts.join(", "), match (c.audio, c.city) {
            (true, _) => l("Seçtiğin radyonun yayınını da çalar. Dosyalarını, kişilerini ve konumunu göremez.", "It also plays the station you pick. It cannot see your files, contacts or location."),
            (_, true) => l("İzin verirsen yaklaşık konumunu kullanır; tahmin için bu servise yalnız koordinat gider. Dosyalarını ve kişilerini göremez.", "If you allow it, it uses your approximate location; only the coordinates go to that service for the forecast. It cannot see your files or contacts."),
            _ => l("Dosyalarını, kişilerini ve konumunu göremez.", "It cannot see your files, contacts or location."),
        });
        &hosts
    } else if c.editor {
        l("Yalnız yazdıklarına ve senin seçtiğin resimlere. İnternete, dosyalarına, kişilerine ve bildirimlerine erişemez.", "Only what you write and the pictures you pick. No internet, files, contacts or notifications.")
    } else if c.rates {
        l("Yalnız döviz kurlarına; onu da WinKaroid alıp verir. İnternete, dosyalarına, kişilerine ve bildirimlerine erişemez.", "Only exchange rates, which WinKaroid fetches for it. No internet, files, contacts or notifications.")
    } else {
        l("Hiçbir şeye: internete, dosyalarına, kişilerine ve bildirimlerine erişemez.", "Nothing: no internet, files, contacts or notifications.")
    });
    u.head(cv, l("Bilgi", "Information"));
    for (k, v) in [(l("Sürüm", "Version"), crate::update::name(old.filter(|_| state == 1).unwrap_or(c).ver)), (l("Boyut", "Size"), kb(c.size)), (l("Yayıncı", "Publisher"), c.by.clone()), (l("Dil", "Made with"), "Rust".into())] {
        cv.text(&k.to_string(), m, u.y + 18.0 * s, Light, 15.0 * s, t.dim);
        cv.text_fit(&v, m + 110.0 * s, u.y + 18.0 * s, Light, 15.0 * s, t.fg, u.wide() - 110.0 * s);
        u.y += 25.0 * s;
    }
    u.y += 10.0 * s;
    u.go(cv, ic::CODE, l("Kaynak kodu", "Source code"), l("GitHub'da, GPL-3.0", "on GitHub, GPL-3.0"), Set::Web(5));
}

impl App {
    pub(crate) fn shop_act(&mut self, x: ShopAct) {
        if x != ShopAct::Remove {
            self.shop.armed = false;
        }
        match x {
            ShopAct::Tab(i) => {
                self.shop.tab = i;
                self.turn = 0.0;
                self.set.jump(0.0);
            }
            ShopAct::Show(tab, i) => {
                let id = if tab == 2 { self.shop.have.get(i as usize) } else { self.shop.cards.get(i as usize) }.map(|c| c.id.clone());
                if let Some(id) = id {
                    self.shop.pick = id;
                    self.shop.err.clear();
                    self.open(Page::Goods);
                    self.shop_shots();
                }
            }
            ShopAct::Load => self.shop_load(),
            ShopAct::Get => self.shop_get(),
            ShopAct::Run => {
                let id = self.shop.pick.clone();
                self.open_mini(&id);
            }
            ShopAct::Pin => self.shop_pin(),
            ShopAct::Remove => self.shop_remove(),
        }
    }
}
