//! Widget davranışları, uygulama rolleri, gruplar, yazı girişi, ayarlar ve ağ zamanlaması.
use crate::app::*;
use crate::canvas::Rect;
use crate::grid::{self, Size, Tile, What};
use crate::kinds::{package, role, Kind, KARO_ID, ROLE, ROLES};
use crate::settings::*;
use crate::tr::{self, l};
use crate::weather::{self as wx, Rates, Weather};
use crate::widgets::{self, info, W};

const HOUR: i64 = 3_600_000;

impl App {
    // ---- açılış ve kayıt -------------------------------------------------------

    pub(crate) fn restore(&mut self, read: &dyn Fn(&str) -> Option<String>) {
        self.restore_picks(&read("gruplar").unwrap_or_default(), &read("sehir").unwrap_or_default());
        self.restore_themes(&read("temalar").unwrap_or_default());
        // Son alınan hava ve kur, yenisi gelene kadar gösterilir: "zaman\nyanıt"
        let cached = |n: &str| read(n).and_then(|s| s.split_once('\n').map(|(t, b)| (t.parse::<i64>().unwrap_or(0), b.to_string())));
        if let Some((t, met, b)) = read("hava").and_then(|s| {
            // "zaman servis" satırı; 2.0 kayıtlarında servis yoktu.
            let (h, b) = s.split_once('\n')?;
            let (t, k) = h.split_once(' ').unwrap_or((h, "0"));
            Some((t.parse::<i64>().ok()?, k != "0", b.to_string()))
        }) {
            let (_, lat, lon) = self.city.clone().unwrap_or_default();
            let offset = (lon / 15.0).round() as i32 * 3600;
            self.weather = if met { Weather::parse_met(&b, t, offset, lat, lon) } else { Weather::parse(&b) };
            self.due[0] = t + HOUR * 3 / 4;
        }
        self.restore_update(&read("guncelleme").unwrap_or_default());
        self.restore_more(&read("canli").unwrap_or_default());
        if let Some((t, b)) = cached("kur") {
            self.rates = Rates::parse(&b);
            self.due[1] = t + HOUR * 6;
        }
    }

    pub(crate) fn restore_picks(&mut self, groups: &str, city: &str) {
        for l in groups.lines() {
            let f: Vec<&str> = l.splitn(3, '\t').collect();
            match f[..] {
                ["G", id, name] => {
                    self.groups.insert(id.into(), name.into());
                }
                ["H", id] => {
                    self.hidden.insert(id.into());
                }
                ["C", name] => {
                    self.closed.insert(name.into());
                }
                ["R", k, id] => {
                    if let Some(i) = ROLES.iter().position(|r| r.1 == k) {
                        self.roles.insert(i, id.into());
                    }
                }
                _ => {}
            }
        }
        {
            let f: Vec<&str> = city.trim_end().split('\t').collect();
            if let [name, lat, lon] = f[..] {
                if let (Ok(a), Ok(b)) = (lat.parse(), lon.parse()) {
                    self.city = Some((name.into(), a, b));
                }
            }
        }
    }

    pub(crate) fn apps_text(&self) -> String {
        let mut v: Vec<String> = self.groups.iter().map(|(k, g)| format!("G\t{k}\t{g}")).collect();
        v.extend(self.hidden.iter().map(|h| format!("H\t{h}")));
        v.extend(self.closed.iter().map(|c| format!("C\t{c}")));
        v.extend(self.roles.iter().map(|(k, id)| format!("R\t{}\t{id}", ROLES[*k].1)));
        v.sort();
        v.join("\n")
    }
    pub(crate) fn save_apps(&mut self) {
        self.actions.push(Action::Save("gruplar", self.apps_text()));
    }

    // ---- zaman ------------------------------------------------------------------

    fn local_ms(&self) -> i64 {
        self.clock.epoch_ms + self.clock.offset as i64 * 1000
    }
    /// Yerel takvimde 1970'ten bu yana gün
    pub fn today(&self) -> i64 {
        self.local_ms().div_euclid(86_400_000)
    }
    pub fn hhmm(&self, h: u8, m: u8) -> String {
        if self.cfg.hour12 { format!("{}:{m:02}", (h + 11) % 12 + 1) } else { format!("{h:02}:{m:02}") }
    }
    pub fn local_hm(&self, epoch_ms: i64) -> String {
        let m = (epoch_ms + self.clock.offset as i64 * 1000).div_euclid(60_000).rem_euclid(1440);
        self.hhmm((m / 60) as u8, (m % 60) as u8)
    }
    pub(crate) fn rand(&mut self, n: u32) -> i64 {
        self.seed ^= (self.clock.epoch_ms as u32).rotate_left(9) ^ (self.now * 1e6) as u32;
        self.seed |= 1;
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % n) as i64
    }

    // ---- uygulama rolleri ----------------------------------------------------------

    /// Rol kutucuğunun açacağı gerçek uygulama; bulunamazsa kimliğin kendisi.
    /// Sıra: kullanıcının seçimi, Android'deki varsayılan, bilinen uygulamalar.
    pub fn real<'a>(&'a self, id: &'a str) -> &'a str {
        let Some(k) = role(id) else { return id };
        if let Some(a) = self.roles.get(&k).and_then(|x| self.app(x)) {
            return &a.id;
        }
        // Seçim yapılmadıysa önce WinKaroid'in kendi uygulaması; "-": telefonunki istenmiş
        if let Some(a) = crate::live::ours(ROLES[k].1).filter(|_| self.roles.get(&k).is_none_or(|x| x != "-")).and_then(|x| self.app(x)) {
            return &a.id;
        }
        let kind = ROLES[k].0;
        if let Some(p) = self.defaults.get(&k) {
            // Aynı pakette birden çok simge olabilir (telefon + kişiler).
            let mut v = self.apps.iter().filter(|a| package(&a.id) == p);
            let first = v.clone().next();
            if let Some(a) = v.find(|a| self.kind(&a.id) == kind).or(first) {
                return &a.id;
            }
        }
        self.apps.iter().find(|a| self.kind(&a.id) == kind).map_or(id, |a| &a.id)
    }

    /// Kutucukta görünecek ad
    pub fn label<'a>(&'a self, id: &'a str) -> &'a str {
        if let Some(w) = W::parse(id) {
            return w.name();
        }
        if id.starts_with(HOST) {
            let t = self.all().find(|t| t.app() == Some(id));
            return t.and_then(|t| t.data.split('|').nth(2)).unwrap_or("Widget");
        }
        if let Some((x, key)) = crate::live::mini_id(id).filter(|m| !m.1.is_empty()) {
            return self.board(x, key).map_or("", |b| &b.title);
        }
        match self.app(self.real(id)) {
            Some(a) => &a.label,
            None => role(id).map_or("", |k| l(ROLES[k].2, ROLES[k].3)),
        }
    }

    pub(crate) fn choose_role(&mut self, k: usize) {
        let now = self.real(&format!("{ROLE}{}", ROLES[k].1)).to_string();
        let kind = ROLES[k].0;
        let mut v: Vec<&AppInfo> = self.apps.iter().filter(|a| a.id != KARO_ID).collect();
        // Uygun türdekiler başa gelir; ama kullanıcı istediğini seçebilir.
        v.sort_by_key(|a| self.kind(&a.id) != kind);
        let mut items = vec![Item {
            label: l("Telefonun varsayılanı", "Phone's default").into(),
            app: None,
            on: self.roles.get(&k).map_or(crate::live::ours(ROLES[k].1).is_none_or(|x| self.app(x).is_none()), |x| x == "-"),
            act: Do::Role(k, None),
        }];
        items.extend(v.iter().map(|a| Item { label: a.label.clone(), app: Some(a.id.clone()), on: self.roles.get(&k).is_none_or(|x| x != "-") && a.id == now, act: Do::Role(k, Some(a.id.clone())) }));
        self.choose(l(ROLES[k].2, ROLES[k].3), items);
    }

    /// Eski sabit kutucukları (ör. Android'in telefon uygulaması) role bağlar; seçim değişince kutucuk da değişir.
    fn adopt(&mut self, k: usize, was: &str) {
        let id = format!("{ROLE}{}", ROLES[k].1);
        let kind = ROLES[k].0;
        let kinds = self.kinds.clone();
        let fix = |t: &mut Tile| {
            if let What::App(a) = &mut t.what {
                if a == was || (!a.starts_with("karo:") && kinds.get(a.as_str()) == Some(&kind)) {
                    *a = id.clone();
                }
            }
        };
        for t in self.tiles.iter_mut() {
            fix(t);
            if let What::Folder { kids, .. } = &mut t.what {
                kids.iter_mut().for_each(fix);
            }
        }
    }

    // ---- gruplar --------------------------------------------------------------------

    pub fn group_of(&self, a: &AppInfo) -> String {
        if let Some(g) = self.groups.get(&a.id) {
            return g.clone();
        }
        let p = package(&a.id);
        let has = |v: &[&str]| v.iter().any(|x| p.contains(x));
        let s = match (self.kind(&a.id), a.cat) {
            (_, 0) => l("Oyunlar", "Games"),
            (Kind::Phone | Kind::Sms | Kind::Contacts | Kind::Mail, _) | (_, 4) => l("İletişim ve sosyal", "Social"),
            _ if has(&["whatsapp", "instagram", "telegram", "facebook", "twitter", "tiktok", "zhiliaoapp", "snapchat", "discord", "reddit"]) => {
                l("İletişim ve sosyal", "Social")
            }
            (Kind::Camera | Kind::Gallery, _) | (_, 3) => l("Fotoğraf", "Photography"),
            (Kind::Music | Kind::Radio | Kind::Recorder, _) | (_, 1 | 2) => l("Müzik ve video", "Music and video"),
            _ if has(&["youtube", "netflix", "spotify", "music", "video", "player"]) => l("Müzik ve video", "Music and video"),
            (Kind::Maps, _) | (_, 6) => l("Harita ve yolculuk", "Maps and travel"),
            (Kind::Browser, _) | (_, 5) => l("Haber ve internet", "News and web"),
            _ if has(&["bank", "cep", "finans", "wallet", "garanti", "ziraat", "akbank"]) => l("Banka ve alışveriş", "Banking and shopping"),
            _ if has(&["shop", "trendyol", "hepsiburada", "amazon", "getir", "yemeksepeti", "sahibinden"]) => l("Banka ve alışveriş", "Banking and shopping"),
            (Kind::Calendar | Kind::Clock | Kind::Calc | Kind::Notes | Kind::Files, _) | (_, 7) => l("Araçlar", "Tools"),
            _ if a.system => l("Telefon", "System"),
            _ => l("Diğer", "Other"),
        };
        s.into()
    }

    pub(crate) fn choose_group(&mut self, id: &str) {
        let Some(a) = self.app(id).cloned() else { return };
        let now = self.group_of(&a);
        let mut names: Vec<String> = self.apps.iter().map(|a| self.group_of(a)).collect();
        names.sort_by_key(|n| tr::sort_key(n));
        names.dedup();
        let mut items = vec![Item { label: l("+ Yeni grup", "+ New group").into(), app: None, on: false, act: Do::NewGroup(id.into()) }];
        if self.groups.contains_key(id) {
            items.push(Item { label: l("Kendiliğinden grupla", "Group automatically").into(), app: None, on: false, act: Do::Group(id.into(), None) });
        }
        items.extend(names.into_iter().map(|n| Item { on: n == now, label: n.clone(), app: None, act: Do::Group(id.into(), Some(n)) }));
        self.choose(&a.label, items);
    }

    /// Uygulama gösteren widget'ların içeriği
    pub fn picks(&self, w: W, n: usize) -> Vec<String> {
        let mut v: Vec<(i64, &str)> = self
            .apps
            .iter()
            .filter(|a| a.id != KARO_ID && !self.hidden.contains(&a.id))
            .filter_map(|a| {
                let u = self.usage.get(&a.id);
                let k = match w {
                    W::Top => u?.total as i64,
                    W::Recent => u?.last,
                    _ => a.installed,
                };
                Some((k, a.id.as_str()))
            })
            .collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.into_iter().take(n).map(|x| x.1.to_string()).collect()
    }

    // ---- sayfalar ----------------------------------------------------------------------

    pub fn open(&mut self, p: Page) {
        if p == Page::About {
            self.about_opened();
        }
        self.stack.push(p);
        self.shown = p;
        self.turn = 0.0;
        self.reset_armed = false;
        self.set.jump(0.0);
    }
    pub(crate) fn choose(&mut self, title: &str, items: Vec<Item>) {
        self.items = items;
        self.items_title = title.into();
        self.open(Page::Choose);
    }

    fn picked(&mut self, i: usize) {
        let Some(act) = self.items.get(i).map(|x| x.act.clone()) else { return };
        self.back();
        match act {
            Do::Role(k, id) => {
                let was = self.real(&format!("{ROLE}{}", ROLES[k].1)).to_string();
                match id {
                    Some(id) => self.roles.insert(k, id),
                    None => self.roles.insert(k, "-".into()),
                };
                self.adopt(k, &was);
                self.save();
                self.save_apps();
            }
            Do::Group(id, g) => self.regroup(&id, g),
            Do::NewGroup(id) => self.ask(Ask::Group(id), String::new()),
            Do::City(name, lat, lon) => {
                self.actions.push(Action::Save("sehir", format!("{name}\t{lat}\t{lon}")));
                self.city = Some((name, lat, lon));
                // Elle seçilen şehir konumla değişmez.
                (self.cfg.auto_place, self.placed) = (false, false);
                self.save_cfg();
                self.weather = None;
                self.due[0] = 0;
                self.live.tries[0] = 0;
                self.live.err.remove(&NET_WEATHER);
            }
            Do::Host(i) => {
                if let Some(p) = self.live.providers.get(i).cloned() {
                    self.actions.push(Action::HostAdd(p));
                }
            }
            Do::LockDetail(s) => self.lock_chosen(None, s),
            Do::LockSlot(i, s) => self.lock_chosen(Some(i), s),
            Do::Show(id) => {
                self.hidden.remove(&id);
                self.save_apps();
                self.rebuild();
            }
        }
    }

    // ---- yazı girişi ----------------------------------------------------------------------

    pub(crate) fn ask(&mut self, what: Ask, text: String) {
        self.input = Some(Input { what, text });
        self.sym = false;
        self.shift = false;
    }
    pub fn typing(&self) -> bool {
        self.input.is_some() || self.rename.is_some() || self.search.is_some()
    }
    pub(crate) fn sink(&mut self) -> Option<&mut String> {
        self.input.as_mut().map(|i| &mut i.text).or(self.rename.as_mut().map(|r| &mut r.1)).or(self.search.as_mut())
    }
    /// Cümle başı kendiliğinden büyük harf olsun mu
    pub(crate) fn caps(&self) -> bool {
        match self.input.as_ref().map(|i| &i.what) {
            Some(w) => !matches!(w, Ask::Web | Ask::On(_) | Ask::Find | Ask::Site | Ask::Source | Ask::Tube(_) | Ask::Link(_) | Ask::AiKey | Ask::AiModel | Ask::Mini(_, 1 | 10.., _)),
            None => self.rename.is_some(),
        }
    }
    pub(crate) fn limit(&self) -> usize {
        match self.input.as_ref().map(|i| &i.what) {
            Some(Ask::Note(_)) => 600,
            Some(Ask::Mini(_, 2, _)) => 3000,
            Some(Ask::Mini(..)) => 1000,
            Some(Ask::Link(_) | Ask::Source | Ask::AiKey | Ask::Ai(..)) => 300,
            Some(Ask::Web | Ask::On(_)) => 200,
            Some(Ask::Site | Ask::Tube(_)) => 120,
            Some(Ask::Todo(_)) => 80,
            _ => 32,
        }
    }
    /// Yazı değişti: arama listesi yenilenir.
    pub(crate) fn wrote(&mut self) {
        self.hint_ask();
        if self.input.is_none() && self.rename.is_none() && self.search.is_some() {
            self.rebuild();
            self.list.jump(0.0);
        }
    }
    /// Telefon klavyesinden gelen yazının tamamı; satır sonu "tamam" demektir.
    pub(crate) fn typed(&mut self, s: String) {
        if self.cfg.ime != 1 {
            return;
        }
        let max = self.limit();
        let Some(t) = self.sink() else { return };
        *t = s.chars().filter(|c| !c.is_control()).take(max).collect();
        self.wrote();
        if s.contains('\n') {
            self.enter();
        }
    }
    pub(crate) fn pasted(&mut self, s: &str) {
        let max = self.limit();
        let Some(t) = self.sink() else { return };
        let n = t.chars().count();
        t.extend(s.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(max.saturating_sub(n)));
        self.sync_ime();
        self.wrote();
    }
    /// Yazı WinKaroid tarafından değiştiyse telefonun klavyesine de bildirilir.
    pub(crate) fn sync_ime(&mut self) {
        if self.ime_on {
            let now = self.sink().map(|s| s.clone());
            self.actions.push(Action::Ime(now));
        }
    }
    pub(crate) fn enter(&mut self) {
        if self.input.is_some() {
            self.commit();
        } else if self.rename.is_some() {
            self.finish_rename();
        } else if self.search.as_ref().is_some_and(|q| !q.trim().is_empty()) {
            match self.rows.first().copied() {
                Some((_, Row::App(i))) => self.tap(Hit::App(i)),
                _ => self.tap(Hit::Web),
            }
        }
    }
    pub(crate) fn commit(&mut self) {
        let Some(i) = self.input.take() else { return };
        let s = i.text.trim().to_string();
        match i.what {
            Ask::Mini(id, ..) => {
                self.mini_text(id, &s);
                self.mini_out();
            }
            Ask::Note(u) => self.set_data(u, s),
            Ask::Name(u) => {
                self.with_tile(u, |t| t.name = s);
                self.save();
            }
            Ask::Todo(u) => {
                if !s.is_empty() {
                    self.with_tile(u, |t| {
                        let mut v = widgets::todos(&t.data);
                        v.push((false, &s));
                        t.data = widgets::join(&v);
                    });
                    self.save();
                    // Peş peşe eklemek için giriş açık kalır.
                    self.ask(Ask::Todo(u), String::new());
                    if self.ime_on {
                        self.actions.push(Action::Ime(Some(String::new())));
                    }
                }
            }
            Ask::Tube(u) => {
                if s.is_empty() {
                    self.set_data(u, s);
                } else if let Some(h) = info::handle(&s) {
                    self.set_data(u, h);
                    self.hurry_more(4);
                }
            }
            Ask::Link(u) => {
                let url = if s.is_empty() || s.contains("://") { s } else { format!("https://{s}") };
                if url.is_empty() || url.starts_with("http://") || url.starts_with("https://") {
                    self.set_data(u, url);
                }
            }
            Ask::City if !s.is_empty() => {
                self.live.city_q.clone_from(&s);
                self.actions.push(Action::Http(Req { tag: NET_CITY, url: wx::city_url(&s), ..Req::default() }));
            }
            Ask::Group(id) if !s.is_empty() => {
                self.regroup(&id, Some(s.replace('\t', " ")));
            }
            Ask::Web if !s.is_empty() => self.search_web(&s),
            Ask::On(k) if !s.is_empty() => self.search_on(&s, Some(k)),
            Ask::Find => {
                if let Some(p) = crate::pages::find(&s).first().map(|f| f.0) {
                    self.open(p);
                }
            }
            Ask::Regroup(old) => self.rename_group(&old, s),
            Ask::Site if !s.is_empty() => self.add_site(&s),
            Ask::Job => {
                if !s.is_empty() {
                    let mut v = widgets::todos(&self.live.jobs);
                    v.push((false, &s));
                    self.live.jobs = widgets::join(&v);
                    self.save_jobs();
                    self.ask(Ask::Job, String::new());
                    self.sync_ime();
                }
            }
            Ask::Source if !s.is_empty() => self.add_source(&s),
            Ask::Ai(u, w) if !s.is_empty() => {
                let p = if s == compose_hint(0) {
                    self.day_prompt()
                } else if w == W::AiTranslate {
                    format!("Aşağıdaki metin Türkçeyse İngilizceye, değilse Türkçeye çevir. Yalnız çeviriyi yaz.\n\n{s}")
                } else {
                    format!("{s}\n\n({})", l("Kısa ve açık yanıtla, en çok 5 cümle, düz yazı.", "Answer briefly, at most 5 sentences, plain text."))
                };
                self.ask_ai(u, w, s, p);
            }
            Ask::AiKey | Ask::AiModel => {
                if let Some((k, _)) = self.service() {
                    let e = self.live.keys.entry(k as u8).or_default();
                    let s: String = s.chars().filter(|c| c.is_ascii_graphic()).collect();
                    if i.what == Ask::AiKey { e.1 = s } else { e.0 = s }
                    self.save_keys();
                }
            }
            _ => {}
        }
    }

    // ---- ağ ve süreler ---------------------------------------------------------------------

    pub(crate) fn all(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.iter().chain(self.tiles.iter().filter_map(|t| t.kids()).flatten())
    }
    pub fn all_widgets(&self) -> impl Iterator<Item = (W, &Tile)> {
        self.all().filter_map(|t| Some((W::parse(t.app()?)?, t)))
    }
    /// Şu an ekranda görünen widget'lar
    pub fn seen(&self) -> impl Iterator<Item = (W, &Tile)> {
        let (sc, h) = (self.start.shown(), self.h);
        let on = self.page.abs() < 0.99;
        self.all_widgets().filter(move |(_, t)| on && t.at.is_some_and(|p| p.1 - sc < h && p.1 - sc + self.tile_wh(t.size).1 > 0.0))
    }

    /// Her karede: süresi gelen istekleri başlatır, klavyeyi ve zamanlayıcıları izler.
    pub(crate) fn tend(&mut self) {
        let now = self.clock.epoch_ms;
        if !self.paused && now > 0 {
            if now >= self.due[0] && self.city.is_some() && self.wants_weather() {
                // Yanıt hiç gelmezse bir dakika sonra yeniden denenir.
                self.due[0] = now + HOUR / 60;
                if let Some((_, a, b)) = &self.city {
                    // Birinci servis yanıt vermediyse sırayla yedeği de denenir.
                    let (tag, url) = if self.live.tries[0] % 2 == 1 { (NET_WEATHER2, wx::met_url(*a, *b)) } else { (NET_WEATHER, wx::forecast_url(*a, *b)) };
                    self.actions.push(Action::Http(Req { tag, url, ..Req::default() }));
                }
            }
            if now >= self.due[1] && self.wants_rates() {
                self.due[1] = now + HOUR / 60;
                self.actions.push(Action::Http(Req { tag: NET_RATES, url: wx::RATES_URL.into(), ..Req::default() }));
            }
            // Tasarruf modunda kutular kendiliğinden değil, telefona dokunurken tazelenir.
            if !self.saving() || self.now - self.touched < 8.0 {
                self.tend_feed(now);
                self.tend_more(now);
                self.tend_update(now);
            }
            self.tend_hosts();
            self.tend_place(now);
            self.tend_lock(now);
            self.tend_shop(now);
        }
        let want = self.cfg.ime == 1 && self.typing();
        if want != self.ime_on {
            self.ime_on = want;
            let text = if want { self.sink().map(|s| s.clone()) } else { None };
            self.actions.push(Action::Ime(text));
        }
        self.alarms(now);
    }

    /// Süresi dolan zamanlayıcılar için titreşim ister.
    pub fn alarms(&mut self, now: i64) {
        let ended: Vec<u32> = self
            .all_widgets()
            .filter(|(w, t)| matches!(w, W::Timer | W::Focus) && t.data.starts_with("r,") && widgets::left(*w, t, now) == 0)
            .filter(|(_, t)| widgets::numbers(&t.data[2..]).first().is_some_and(|e| now - e < 60_000))
            .map(|(_, t)| t.uid)
            .collect();
        for u in ended {
            if self.buzzed.insert(u) {
                self.actions.push(Action::Buzz);
            }
        }
    }
    /// Ekran kapalıyken uyanılması gereken en yakın an (ms sonra)
    pub fn next_alarm(&self, now: i64) -> Option<i64> {
        self.all_widgets()
            .filter(|(w, t)| matches!(w, W::Timer | W::Focus) && t.data.starts_with("r,") && !self.buzzed.contains(&t.uid))
            .map(|(w, t)| widgets::left(w, t, now))
            .filter(|x| *x > 0)
            .min()
    }

    /// Başarısız istekten sonra: kısa aralıklarla yeniden denenir, hata ekranda gösterilir.
    fn failed(&mut self, k: usize, tag: u8, e: String) {
        let n = &mut self.live.tries[k];
        self.due[k] = self.clock.epoch_ms + [6_000, 20_000, 60_000, 300_000, 900_000][(*n as usize).min(4)];
        *n = n.saturating_add(1);
        self.live.err.insert(tag, e);
    }
    /// Ağ geri geldi ya da ekrana dönüldü: bekleyen istekler hemen denenir.
    pub(crate) fn retry_net(&mut self) {
        for k in 0..2 {
            if std::mem::take(&mut self.live.tries[k]) > 0 {
                self.due[k] = 0;
            }
        }
        self.retry_more();
        if self.live.news_err.take().is_some() {
            self.live.news_at = 0;
        }
    }
    /// Telefonda internet var ama WinKaroid'e kapalı: ya Android söyledi ya da art arda adres çözülemedi.
    pub fn cut_off(&self) -> bool {
        let n = &self.live.net;
        let dead = |e: &String| ["UnknownHost", "Unable to resolve", "EPERM", "EACCES", "Permission"].iter().any(|k| e.contains(k));
        n.blocked || (n.up && n.valid && !self.live.err.is_empty() && self.live.err.iter().filter(|e| *e.0 != NET_AI).any(|e| dead(e.1)))
    }
    pub(crate) fn tested(&mut self, v: Vec<(String, Option<String>)>) {
        self.live.testing = false;
        if v.iter().all(|x| x.1.is_none()) {
            self.live.err.clear();
            self.live.tries = [1; 2];
            self.retry_net();
        }
        self.live.test = Some(v);
    }
    /// Bir sonraki ağ denemesine kalan süre (sn)
    pub(crate) fn next_net(&self) -> f64 {
        let on = [
            self.city.is_some() && self.wants_weather(),
            self.wants_rates(),
        ];
        let now = self.clock.epoch_ms;
        (0..2).filter(|k| on[*k] && self.due[*k] > now).map(|k| (self.due[k] - now) as f64 / 1000.0 + 0.05).fold(self.more_wait(), f64::min)
    }
    fn wants_weather(&self) -> bool {
        let page = self.page_to < -0.5 && self.live.cards.iter().any(|c| c.1 && matches!(c.0, 2 | 3));
        page || self.all_widgets().any(|(w, _)| widgets::needs_weather(w) || matches!(w, W::Hello | W::AiBrief))
    }
    fn wants_rates(&self) -> bool {
        (self.page_to < -0.5 && self.live.cards.contains(&(5, true))) || self.all_widgets().any(|(w, _)| matches!(w, W::Rates | W::Gold))
    }

    pub(crate) fn http(&mut self, tag: u8, body: Result<String, String>) {
        let now = self.clock.epoch_ms;
        match tag {
            crate::mini::NET_MINI..=crate::mini::NET_MINI_END => self.mini_got(tag, body),
            crate::pages::shop::NET_SHOP | crate::pages::shop::NET_PACK => self.got_shop(tag, body),
            NET_WEATHER | NET_WEATHER2 => {
                let Some((_, lat, lon)) = self.city.clone() else { return };
                let got = body.and_then(|b| {
                    let w = if tag == NET_WEATHER { Weather::parse(&b) } else { Weather::parse_met(&b, now, self.clock.offset, lat, lon) };
                    w.map(|w| (w, b)).ok_or_else(|| l("yanıt okunamadı", "unreadable answer").to_string())
                });
                match got {
                    Ok((w, b)) => {
                        self.weather = Some(w);
                        self.live.tries[0] = 0;
                        self.live.err.remove(&NET_WEATHER);
                        self.due[0] = now + HOUR * 3 / 4;
                        self.actions.push(Action::Save("hava", format!("{now} {tag}\n{b}")));
                    }
                    Err(e) => self.failed(0, NET_WEATHER, e),
                }
            }
            NET_RATES => match body.and_then(|b| Rates::parse(&b).map(|r| (r, b)).ok_or_else(|| l("yanıt okunamadı", "unreadable answer").to_string())) {
                Ok((r, b)) => {
                    self.rates = Some(r);
                    self.live.tries[1] = 0;
                    self.live.err.remove(&NET_RATES);
                    self.due[1] = now + HOUR * 6;
                    self.actions.push(Action::Save("kur", format!("{now}\n{b}")));
                }
                Err(e) => self.failed(1, NET_RATES, e),
            },
            NET_CITY => {
                // Önce telefondaki liste, ardından internetten gelenler
                let mut v = crate::places::find(&self.live.city_q);
                let title = match &body {
                    Err(e) if v.is_empty() => crate::feed::explain(e),
                    Ok(b) => {
                        for c in wx::cities(b) {
                            if !v.iter().any(|x| (x.1 - c.1).abs() + (x.2 - c.2).abs() < 0.2) {
                                v.push(c);
                            }
                        }
                        if v.is_empty() { l("Şehir bulunamadı", "City not found") } else { l("Şehrini seç", "Choose your city") }.into()
                    }
                    _ => l("Şehrini seç", "Choose your city").into(),
                };
                let items = v.into_iter().map(|(n, a, b)| Item { label: n.clone(), app: None, on: false, act: Do::City(n, a, b) }).collect();
                self.choose(&title, items);
            }
            crate::feed::NET_HINT => self.got_hints(body),
            crate::lock::NET_LOCK => self.got_daily(body),
            NET_AI => self.got_answer(body),
            NET_QUAKE => self.got_quakes(body),
            crate::update::NET_UPDATE | crate::update::NET_FUND => self.got_update(tag, body),
            info::NET_GAMES..=info::NET_SILVER => self.got_more(tag, body),
            _ => self.got_news(tag.wrapping_sub(NET_NEWS), body),
        }
    }

    // ---- başka uygulamaların widget'ları ------------------------------------------------------

    pub(crate) fn choose_host(&mut self, mut v: Vec<Provider>) {
        // Menüden tek uygulamanın widget'ları istendiyse yalnız onlar listelenir.
        if let Some(p) = self.live.host_of.take() {
            if v.iter().any(|x| x.app == p) {
                v.retain(|x| x.app == p);
            } else {
                self.toast = Some((l("Bu uygulamanın widget'ı yok", "This app has no widgets").into(), self.now));
                return;
            }
        }
        let g = self.geo();
        let cols = self.cfg.cols();
        let items = v
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let z = host_size(p, g.u, g.g, cols);
                let app = self.apps.iter().find(|a| package(&a.id) == p.app).map(|a| a.id.clone());
                Item { label: format!("{} · {}x{}", p.label, z.0, z.1), app, on: false, act: Do::Host(i) }
            })
            .collect();
        self.live.providers = v;
        self.choose(l("Hangi widget?", "Which widget?"), items);
    }
    pub(crate) fn hosted(&mut self, id: i32, p: Provider) {
        let g = self.geo();
        let z = host_size(&p, g.u, g.g, self.cfg.cols());
        let uid = self.place(&format!("{HOST}{id}"), z);
        let d = format!("0|{}|{}", p.id, p.label.replace('|', " "));
        self.with_tile(uid, |t| t.data = d);
        self.save();
        self.stack.clear();
        self.reveal_end();
    }
    pub(crate) fn host_image(&mut self, id: i32, image: Option<Image>) {
        let Some(mut i) = image else { return };
        let Some((_, _, adapt, ink)) = self.live.host_ask.get(&id).copied() else { return };
        if adapt {
            crate::iconproc::restyle(&mut i.rgba, [ink.0, ink.1, ink.2]);
        }
        let slot = match self.live.hosts.get(&id) {
            Some(s) => s.slot,
            None => match (0..32).find(|k| !self.live.hosts.values().any(|h| h.slot == *k)) {
                Some(k) => k,
                None => return,
            },
        };
        if let Some((w, h)) = self.put_image(crate::canvas::Tex::Host(slot), i) {
            self.live.hosts.insert(id, crate::feed::Shot { slot, w, h });
        }
    }
    pub(crate) fn host_tap(&mut self, uid: u32) {
        let Some(t) = self.find(uid) else { return };
        let (Some(id), Some(at)) = (host_id(t), t.at) else { return };
        let ((w, h), (x, y)) = (self.wh(t), self.live.last_tap);
        let y = y + self.start.shown();
        self.haptic();
        self.actions.push(Action::HostTap { id, x: ((x - at.0) / w).clamp(0.0, 1.0), y: ((y - at.1) / h).clamp(0.0, 1.0) });
    }
    /// Artık hiçbir düzende geçmeyen widget'ları Android'e geri verir.
    pub(crate) fn keep_hosts(&mut self) {
        let old = self.undo.clone().unwrap_or_default();
        let mut ids: Vec<i32> = self.all().filter_map(host_id).collect();
        ids.extend(old.split(HOST).skip(1).filter_map(|x| x.split('\n').next()?.trim().parse::<i32>().ok()));
        self.live.hosts.retain(|k, _| ids.contains(k));
        self.live.host_ask.retain(|k, _| ids.contains(k));
        self.actions.push(Action::HostKeep(ids));
    }
    fn tend_hosts(&mut self) {
        let show = self.page.abs() < 0.99 && self.stack.is_empty() && !self.paused;
        let (sc, h) = (self.start.shown(), self.h);
        let v: Vec<(i32, (i32, i32, bool, crate::canvas::Color))> = self
            .all()
            .filter(|t| show && t.at.is_some_and(|p| p.1 - sc < h && p.1 - sc + self.tile_wh(t.size).1 > 0.0))
            .filter_map(|t| {
                let (w, h) = self.tile_wh(t.size);
                Some((host_id(t)?, (w as i32, h as i32, t.data.starts_with('1'), crate::view::ground(self, t, self.acc_goal()).ink())))
            })
            .collect();
        let ids: Vec<i32> = v.iter().map(|x| x.0).collect();
        if ids != self.live.host_seen {
            self.live.host_seen.clone_from(&ids);
            self.actions.push(Action::HostShow(ids));
        }
        if self.resize.is_some() {
            return;
        }
        for (id, want) in v {
            if self.live.host_ask.get(&id) != Some(&want) {
                self.live.host_ask.insert(id, want);
                self.actions.push(Action::HostDraw { id, w: want.0, h: want.1 });
            }
        }
    }

    // ---- widget'lar ------------------------------------------------------------------------

    pub(crate) fn with_tile(&mut self, uid: u32, f: impl FnOnce(&mut Tile)) {
        let p = self.parent(uid);
        if let Some(t) = self.tiles_in(p).iter_mut().find(|t| t.uid == uid) {
            f(t);
        }
    }
    fn set_data(&mut self, uid: u32, d: String) {
        self.with_tile(uid, |t| t.data = d);
        self.save();
    }

    pub(crate) fn widget_tap(&mut self, uid: u32, part: u8, hit: Hit) {
        let Some(t) = self.find(uid).cloned() else { return };
        let Some(w) = t.app().and_then(W::parse) else { return };
        self.haptic();
        let now = self.clock.epoch_ms;
        let n = widgets::numbers(&t.data);
        let first = n.first().copied().unwrap_or(0);
        let run = t.data.starts_with("r,");
        let today = self.today();
        match w {
            W::Digital | W::Analog | W::Words | W::Binary | W::Alarm => self.launch(&format!("{ROLE}saat"), hit),
            W::Date | W::Month | W::Week | W::Day | W::Year => self.launch(&format!("{ROLE}takvim"), hit),
            W::World | W::Until | W::Title | W::Hello | W::Moon => self.open(Page::Tile(uid)),
            W::Now | W::Hours | W::Days | W::Sun | W::Air | W::Wear | W::TempCurve | W::RainBars => {
                if self.city.is_none() {
                    self.need_city();
                } else if self.cut_off() && self.weather.is_none() {
                    self.open(Page::Net);
                } else {
                    // Dokununca hemen yenilenir; istek sürerken ikincisi başlatılmaz.
                    self.live.tries[0] = 0;
                    self.live.err.remove(&NET_WEATHER);
                    if self.due[0] - now > HOUR / 60 || self.weather.is_none() {
                        self.due[0] = now;
                    }
                    self.launch_ours("hava", hit);
                }
            }
            W::AiBrief => match self.ai_key() {
                Some(_) => {
                    let p = self.day_prompt();
                    self.ask_ai(uid, w, w.name().into(), p);
                }
                None if self.cfg.feed => self.page_to = -1.0,
                None => self.open(Page::Ai),
            },
            W::AiAsk | W::AiTranslate => self.ask(Ask::Ai(uid, w), String::new()),
            W::AiIdea => {
                if self.ai_key().is_some() {
                    let p = l("Bana bugün yapabileceğim küçük, ilginç ve yapılabilir tek bir fikir ver. Tek cümle, düz yazı.", "Give me one small, interesting thing I could do today. One sentence, plain text.");
                    self.ask_ai(uid, w, w.name().into(), p.into());
                } else {
                    let n = self.rand(widgets::IDEAS.len() as u32);
                    self.set_data(uid, n.to_string());
                }
            }
            W::AiSmart => {
                if let Some(id) = (part as usize).checked_sub(1).and_then(|i| self.smart(i + 1).get(i).cloned()) {
                    self.launch(&id, hit);
                }
            }
            W::AiHelper => self.launch_assistant(hit),
            W::Stopwatch => {
                let e = widgets::elapsed(&t, now);
                self.set_data(uid, match part {
                    2 => String::new(),
                    _ if run => format!("s,{e}"),
                    _ => format!("r,{}", now - e),
                });
            }
            W::Timer | W::Focus => {
                let m = widgets::minutes(w, &t);
                self.buzzed.remove(&uid);
                let step = if m < 10 { 1 } else { 5 };
                self.set_data(uid, match part {
                    2 if !run => format!("s,0,{}", (m - if m <= 10 { 1 } else { 5 }).max(1)),
                    3 if !run => format!("s,0,{}", m + step),
                    _ if run => format!("s,0,{m}"),
                    _ => format!("r,{},{m}", now + m * 60_000),
                });
            }
            W::Notes => self.launch_ours("not", hit),
            W::Radio if part == 1 => self.radio_toggle(),
            W::Radio => self.launch_ours("radyo", hit),
            W::Note => self.ask(Ask::Note(uid), t.data),
            W::Todo => {
                let mut v = widgets::todos(&t.data);
                match part.checked_sub(10).map(|i| i as usize) {
                    Some(i) if i < v.len() => {
                        v[i].0 = !v[i].0;
                        let d = widgets::join(&v);
                        self.set_data(uid, d);
                    }
                    _ => self.ask(Ask::Todo(uid), String::new()),
                }
            }
            W::Counter => self.set_data(uid, (first + if part == 1 { -1 } else { 1 }).to_string()),
            W::Water => {
                let c = widgets::today(self, &n) + if part == 1 { -1 } else { 1 };
                self.set_data(uid, format!("{today},{}", c.clamp(0, 30)));
            }
            W::Habit => {
                let mut v = n;
                match v.iter().position(|d| *d == today) {
                    Some(i) => {
                        v.remove(i);
                    }
                    None => v.push(today),
                }
                v.sort_by_key(|d| std::cmp::Reverse(*d));
                v.truncate(400);
                self.set_data(uid, v.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
            }
            W::Eco => self.eco_toggle(),
            W::Torch => self.actions.push(Action::Torch(!self.device.torch)),
            W::Rates if self.cut_off() => self.open(Page::Net),
            W::Rates => {
                self.live.tries[1] = 0;
                self.due[1] = now;
            }
            W::Battery | W::BatteryGraph | W::Hub => self.actions.push(Action::Open("android.intent.action.POWER_USAGE_SUMMARY")),
            W::Storage => self.actions.push(Action::Open("android.settings.INTERNAL_STORAGE_SETTINGS")),
            W::Memory | W::Uptime => self.actions.push(Action::Open("android.settings.DEVICE_INFO_SETTINGS")),
            W::Signal => self.actions.push(Action::Open("android.settings.WIRELESS_SETTINGS")),
            W::Media => {
                // KeyEvent: 88 önceki, 85 oynat/duraklat, 87 sonraki
                let k = [85, 88, 85, 87][part.min(3) as usize];
                self.actions.push(Action::MediaKey(k));
            }
            W::Volume => match part {
                1 => self.actions.push(Action::Volume(-1)),
                2 => self.actions.push(Action::Volume(1)),
                _ => self.actions.push(Action::Open("android.settings.SOUND_SETTINGS")),
            },
            W::Quick => {
                const S: [&str; 7] = [
                    "android.settings.SETTINGS", "android.settings.WIFI_SETTINGS", "android.settings.BLUETOOTH_SETTINGS",
                    "android.settings.DATA_USAGE_SETTINGS", "android.settings.DISPLAY_SETTINGS", "android.settings.SOUND_SETTINGS",
                    "android.settings.BATTERY_SAVER_SETTINGS",
                ];
                self.actions.push(Action::Open(S[part.min(6) as usize]));
            }
            W::Inbox => self.actions.push(if self.notif_access { Action::ExpandShade } else { Action::NotifAccess }),
            W::PhotoClock if !self.photos.is_empty() => self.launch(&format!("{ROLE}saat"), hit),
            W::Photo | W::PhotoClock => self.actions.push(Action::PickPhotos),
            W::Contact if t.data.is_empty() => self.actions.push(Action::PickContact(uid)),
            W::Contact => self.actions.push(Action::Dial(t.data)),
            W::Link if t.data.is_empty() => self.ask(Ask::Link(uid), String::new()),
            W::Link => {
                self.web(t.data);
            }
            W::Search => self.open_search(),
            W::Google if part == 1 => self.actions.push(Action::Voice),
            W::Google => self.ask(Ask::On(0), String::new()),
            W::Top | W::Recent | W::Fresh => {
                if let Some(id) = (part as usize).checked_sub(1).and_then(|i| self.picks(w, i + 1).get(i).cloned()) {
                    self.launch(&id, hit);
                }
            }
            W::Dice => {
                let v = self.rand(6) + 1;
                self.set_data(uid, v.to_string());
            }
            W::Coin => {
                let v = self.rand(2);
                self.set_data(uid, v.to_string());
            }
            W::Decide => {
                let v = self.rand(6);
                self.set_data(uid, v.to_string());
            }
            W::Noughts => {
                let mut b = widgets::board(&t.data);
                match part {
                    1..=9 if b[part as usize - 1] == b'-' && widgets::winner(&b).is_none() => {
                        b[part as usize - 1] = b'x';
                        if widgets::winner(&b).is_none() {
                            widgets::reply(&mut b);
                        }
                    }
                    1..=9 => {}
                    20 => b = vec![b'-'; 9],
                    _ => return,
                }
                self.set_data(uid, String::from_utf8(b).unwrap_or_default());
            }
            W::Reflex => {
                let d = if run {
                    let ms = now - first_after(&t.data);
                    format!("b,{}", ms.max(0))
                } else {
                    format!("r,{}", now + 1200 + self.rand(2800))
                };
                self.set_data(uid, d);
            }
            W::Breath => self.set_data(uid, if run { String::new() } else { format!("r,{now}") }),
            W::Tint => {
                self.cfg.daily = false;
                self.cfg.accent = (self.cfg.accent + 1) % ACCENTS.len();
                self.save_cfg();
            }
            W::Prayer | W::PrayerLeft | W::Special | W::Games | W::Deals | W::Coins | W::Tube | W::Quake | W::Headline => self.more_tap(w, &t),
            W::Gold | W::AirQ | W::OnThisDay | W::Trend => self.more_tap(w, &t),
            W::FlipClock | W::StackClock | W::ClockWeather | W::Panorama => self.launch(&format!("{ROLE}saat"), hit),
            W::DayLine | W::YearDots => self.launch(&format!("{ROLE}takvim"), hit),
            W::Rhythm => {}
            W::Proverb | W::Word | W::Bubbles | W::Rain | W::Snow | W::Fish => {}
        }
    }

    // ---- ayarlar ------------------------------------------------------------------------------

    fn flag(&mut self, f: Flag) -> &mut bool {
        let c = &mut self.cfg;
        match f {
            Flag::Dark => &mut c.dark,
            Flag::Daily => &mut c.daily,
            Flag::Labels => &mut c.labels,
            Flag::Bold => &mut c.bold,
            Flag::Outline => &mut c.outline,
            Flag::Mono => &mut c.mono,
            Flag::Live => &mut c.live,
            Flag::Photos => &mut c.photos,
            Flag::Calendar => &mut c.calendar,
            Flag::Haptic => &mut c.haptic,
            Flag::Status => &mut c.status,
            Flag::Percent => &mut c.percent,
            Flag::Nav => &mut c.nav,
            Flag::Hour12 => &mut c.hour12,
            Flag::NavSwap => &mut c.nav_swap,
            Flag::BarNotes => &mut c.bar_notes,
            Flag::BarAlarm => &mut c.bar_alarm,
            Flag::BarThin => &mut c.bar_thin,
            Flag::BarLine => &mut c.bar_line,
            Flag::BarHide => &mut c.bar_hide,
            Flag::OverBar => &mut c.over_bar,
            Flag::OverNav => &mut c.over_nav,
            Flag::Suggest => &mut c.suggest,
            Flag::LockOn => &mut c.lock_on,
            Flag::LockMusic => &mut c.lock_music,
            Flag::LockCam => &mut c.lock_cam,
            Flag::LockTorch => &mut c.lock_torch,
            Flag::UpdateNote => &mut c.update_note,
            Flag::AutoPlace => &mut c.auto_place,
            Flag::AutoApps => &mut c.auto_apps,
            Flag::Fahrenheit => &mut c.fahrenheit,
            Flag::Pack => &mut c.pack,
            Flag::Glyphs => &mut c.glyphs,
            Flag::BackNotif => &mut c.back_notif,
            Flag::BackUsage => &mut c.back_usage,
            Flag::BackInfo => &mut c.back_info,
            Flag::Badge => &mut c.badge,
            Flag::ShowSignal => &mut c.show_signal,
            Flag::ShowClock => &mut c.show_clock,
            Flag::ShowBattery => &mut c.show_battery,
            Flag::Feed => &mut c.feed,
            Flag::NewsImages => &mut c.news_images,
            Flag::BackBig => &mut c.back_big,
            Flag::Wave => &mut c.wave,
            Flag::Mosaic => &mut c.mosaic,
            Flag::FxFront => &mut c.fx_front,
            Flag::Updates => &mut c.updates,
            Flag::Ends => &mut c.ends,
            Flag::Blend => &mut c.blend,
            Flag::ShowDate => &mut c.show_date,
            Flag::Saver => &mut c.eco_auto,
            Flag::Eco => &mut c.eco,
            Flag::EcoSys => &mut c.eco_sys,
            Flag::EcoPlain => &mut c.eco_plain,
            Flag::Strip => &mut c.strip,
            Flag::Folders => &mut c.folders,
            Flag::Topics => &mut c.topics,
            Flag::FeedTitle => &mut c.feed_title,
        }
    }
    fn value(&mut self, p: Pick) -> &mut u8 {
        let c = &mut self.cfg;
        match p {
            Pick::Lang => &mut c.lang,
            Pick::Bg => &mut c.bg,
            Pick::Shape => &mut c.shape,
            Pick::Shine => &mut c.shine,
            Pick::Gap => &mut c.gap,
            Pick::Grid => &mut c.grid,
            Pick::Scale => &mut c.scale,
            Pick::Icon => &mut c.icon,
            Pick::Flip => &mut c.flip,
            Pick::Motion => &mut c.motion,
            Pick::Menu => &mut c.menu,
            Pick::Sort => &mut c.sort,
            Pick::Ime => &mut c.ime,
            Pick::Drawer => &mut c.drawer,
            Pick::Columns => &mut c.columns,
            Pick::Pull => &mut c.pull,
            Pick::Double => &mut c.double,
            Pick::Ground => &mut c.ground,
            Pick::Plate => &mut c.plate,
            Pick::Cut => &mut c.cut,
            Pick::Margin => &mut c.margin,
            Pick::Align => &mut c.align,
            Pick::Speed => &mut c.speed,
            Pick::Engine => &mut c.engine,
            Pick::Ai => &mut c.ai,
            Pick::Fx => &mut c.fx,
            Pick::FxMany => &mut c.fx_many,
            Pick::AppFx => &mut c.app_fx,
            Pick::TapFx => &mut c.tap_fx,
            Pick::Tempo => &mut c.tempo,
            Pick::Auto => &mut c.auto,
            Pick::FeedStyle => &mut c.feed_style,
            Pick::NewsLook => &mut c.news_look,
            Pick::NewsCount => &mut c.news_count,
            Pick::EcoAt => &mut c.eco_at,
            Pick::Palette => &mut c.palette,
            Pick::Spread => &mut c.spread,
            Pick::NavStyle => &mut c.nav_style,
            Pick::NavMark => &mut c.nav_mark,
            Pick::NavRight => &mut c.nav_right,
            Pick::NavSize => &mut c.nav_size,
            Pick::NavBackIcon => &mut c.nav_back,
            Pick::NavIcon => &mut c.nav_icon,
            Pick::HoldLeft => &mut c.hold_left,
            Pick::HoldMid => &mut c.hold_mid,
            Pick::HoldRight => &mut c.hold_right,
            Pick::BarBack => &mut c.bar_back,
            Pick::BarSize => &mut c.bar_size,
            Pick::OverPull => &mut c.over_pull,
            Pick::LockSrc => &mut c.lock_src,
            Pick::LockLook => &mut c.lock_look,
            Pick::LockNews => &mut c.lock_news,
            Pick::ClockAt => &mut c.clock_at,
            Pick::NameSize => &mut c.name_size,
            Pick::Quake => &mut c.quake,
        }
    }

    pub(crate) fn rescale(&mut self) {
        self.s = self.density * [0.88, 1.0, 1.12][self.cfg.scale.min(2) as usize];
        self.bars();
        self.settle_all();
        self.rebuild();
    }
    fn settle_all(&mut self) {
        self.tiles.iter_mut().for_each(|t| (t.at, t.wh) = (None, None));
    }

    pub(crate) fn setting(&mut self, s: Set) {
        let armed = std::mem::take(&mut self.reset_armed);
        match s {
            Set::Flag(f) => {
                let v = self.flag(f);
                *v = !*v;
                let on = *v;
                match f {
                    Flag::Dark | Flag::Status | Flag::Nav => {
                        self.bars();
                        self.list_bounds();
                    }
                    Flag::Photos if on && self.photos.is_empty() => self.actions.push(Action::PickPhotos),
                    Flag::Calendar if on => self.actions.push(Action::NeedCalendar),
                    Flag::Strip | Flag::Folders => self.rebuild(),
                    Flag::Pack if on => {
                        let cols = self.cfg.cols();
                        grid::pack(&mut self.tiles, cols);
                        self.save();
                    }
                    _ => {}
                }
            }
            Set::Pick(p, v) => {
                *self.value(p) = v;
                match p {
                    Pick::Lang => {
                        self.language();
                        let v = self.apps.clone();
                        self.set_apps(v);
                    }
                    Pick::Bg if self.cfg.photo_bg() && self.wall.is_none() => self.actions.push(Action::PickWall),
                    Pick::Grid => {
                        let cols = self.cfg.cols();
                        grid::reflow(&mut self.tiles, cols);
                        self.save();
                    }
                    Pick::Gap | Pick::Margin => self.settle_all(),
                    Pick::Quake => (self.live.quake_at, self.live.quakes) = (0, vec![]),
                    Pick::Drawer => {
                        self.page_to = 0.0;
                        self.list.jump(0.0);
                    }
                    Pick::Scale => self.rescale(),
                    Pick::NavSize => {
                        self.bars();
                        self.list_bounds();
                    }
                    Pick::Menu | Pick::Sort | Pick::Columns => {
                        self.list.jump(0.0);
                        self.rebuild();
                    }
                    _ => {}
                }
            }
            Set::Slide(_) => {}
            Set::Accent(i) => {
                self.cfg.accent = i.min(CUSTOM);
                self.cfg.daily = false;
            }
            Set::Theme(i) => {
                if let Some(t) = THEMES.get(i) {
                    let c = &mut self.cfg;
                    (c.accent, c.dark, c.bg, c.shape, c.shine, c.opacity, c.palette) = (t.2, t.3, t.4, t.5, t.6, t.7, t.8);
                    c.daily = false;
                    self.bars();
                }
            }
            Set::Mine(i, save) => self.mine(i, save),
            Set::Eco => return self.eco_toggle(),
            Set::Lab => return self.lab_start(),
            Set::More => {
                self.quick_all = !self.quick_all;
                return;
            }
            Set::Quick(k) => return self.quick(k),
            Set::Notif(i) => {
                let Some(p) = self.news_list().get(i).map(|x| x.0.clone()) else { return };
                if let Some(id) = self.apps.iter().find(|a| crate::kinds::package(&a.id) == p).map(|a| a.id.clone()) {
                    self.actions.push(Action::Launch(id));
                }
                return;
            }
            Set::Backup => {
                let s = self.backup();
                self.actions.push(Action::Copy(s));
                return self.say(l("Yedek panoya kopyalandı", "Backup copied").into());
            }
            Set::Unpack => {
                self.unpacking = true;
                return self.actions.push(Action::Paste);
            }
            Set::Go(p) => return self.open(p),
            Set::PickWall => self.actions.push(Action::PickWall),
            Set::PickPhotos => self.actions.push(Action::PickPhotos),
            Set::NotifList => self.actions.push(Action::NotifList),
            Set::AppList => self.actions.push(Action::AppList),
            Set::OwnInfo => self.actions.push(Action::OwnInfo),
            Set::Home => self.actions.push(Action::ChooseHome),
            Set::Notifs => self.actions.push(Action::NotifAccess),
            Set::Reset => {
                if !armed {
                    self.reset_armed = true;
                    return;
                }
                self.arrange(0);
            }
            Set::Layout(k) => self.arrange(k),
            Set::Undo => {
                if let Some(s) = self.undo.take() {
                    let mut uid = self.new_uid();
                    if let Some(t) = grid::load(&s, &mut uid, self.cfg.cols()) {
                        self.undo = Some(grid::save(&self.tiles));
                        self.tiles = t;
                        self.uid = uid;
                        self.folder = None;
                        self.tidy();
                        self.save();
                    }
                }
            }
            Set::CardOn(_) | Set::CardUp(_) | Set::Source(_) => return self.feed_set(s),
            Set::AddSource => return self.ask(Ask::Source, String::new()),
            Set::AiKey => return self.ask(Ask::AiKey, String::new()),
            Set::AiModel => {
                let now = self.ai_key().map(|k| k.0.clone()).unwrap_or_default();
                return self.ask(Ask::AiModel, now);
            }
            Set::ClearChat => {
                self.live.chat.clear();
                self.live.err.remove(&NET_AI);
                return self.save_chat();
            }
            Set::NetInfo => return self.actions.push(Action::OwnInfo),
            Set::NetFree => return self.actions.push(Action::NetFree),
            Set::Update => return self.install_update(),
            Set::UpdateCheck => return self.check_update(true),
            Set::Shop(x) => return self.shop_act(x),
            Set::Web(k) => {
                let repo = format!("https://github.com/{}", crate::update::REPO);
                let u = match k {
                    0 => repo,
                    1 => format!("{repo}/issues"),
                    2 => format!("{repo}/releases"),
                    3 => match &self.update.fund {
                        Some(u) => u.clone(),
                        None => return,
                    },
                    5 => format!("{repo}/tree/HEAD/apps"),
                    _ => format!("{repo}/blob/HEAD/LICENSE"),
                };
                return self.web(u);
            }
            Set::NetTest => {
                self.live.test = None;
                self.live.testing = true;
                return self.actions.push(Action::NetTest);
            }
            Set::Find => return self.ask(Ask::Find, String::new()),
            Set::AddSite => return self.ask(Ask::Site, String::new()),
            Set::Site(i) => {
                if i < self.live.sites.len() {
                    self.live.sites.remove(i);
                    self.save_feed();
                }
                return;
            }
            Set::FromPhoto => match self.live.photo_tone {
                Some(c) => {
                    let (h, l) = crate::extra::hue_of(c);
                    let c = &mut self.cfg;
                    (c.hue, c.tone, c.accent, c.daily) = (h, l, CUSTOM, false);
                }
                None => return self.actions.push(Action::PickWall),
            },
            Set::Assistant => return self.launch_assistant(Hit::Set(s)),
            Set::Hosts => return self.actions.push(Action::Providers),
            Set::Classic => {
                let c = &mut self.cfg;
                (c.drawer, c.menu, c.sort, c.columns, c.plate, c.glyphs) = (1, 2, 0, 0, 1, false);
                self.rebuild();
            }
            Set::Role(k) => return self.choose_role(k),
            Set::LockAndroid => return self.actions.push(Action::Open("android.app.action.SET_NEW_PASSWORD")),
            Set::Keys => return self.actions.push(Action::AskKeys),
            Set::NavMode => return self.actions.push(Action::Open("com.android.settings.SYSTEM_NAVIGATION_SETTINGS")),
            Set::AppInfo => return self.actions.push(Action::AppInfo),
            Set::LockTry => return self.lock_demo(),
            Set::LockPhotos => return self.actions.push(Action::LockPick),
            Set::LockDetail => return self.lock_choose(None),
            Set::LockSlot(i) => return self.lock_choose(Some(i as usize)),
            Set::Perm(b) => return self.actions.push(Action::Perm(b)),
            Set::City => return self.ask(Ask::City, String::new()),
            Set::Hidden => {
                let mut items: Vec<Item> = self
                    .apps
                    .iter()
                    .filter(|a| self.hidden.contains(&a.id))
                    .map(|a| Item { label: a.label.clone(), app: Some(a.id.clone()), on: false, act: Do::Show(a.id.clone()) })
                    .collect();
                items.sort_by_key(|i| tr::sort_key(&i.label));
                return self.choose(l("Göstermek için dokun", "Tap to show again"), items);
            }
            Set::Add(i) => {
                let Some(w) = W::ALL.get(i).copied() else { return };
                self.haptic();
                let uid = self.place(&format!("{}{}", widgets::PREFIX, w.key()), w.size());
                self.save();
                self.stack.clear();
                self.reveal_end();
                // Kurulum isteyen widget'lar hemen sorar.
                match w {
                    W::PhotoClock if self.photos.is_empty() => self.widget_tap(uid, 0, Hit::Tile(uid)),
                    _ if widgets::needs_weather(w) && self.city.is_none() => self.need_city(),
                    W::Note => self.ask(Ask::Note(uid), String::new()),
                    W::Link => self.ask(Ask::Link(uid), String::new()),
                    W::Tube => self.ask(Ask::Tube(uid), String::new()),
                    W::Prayer | W::PrayerLeft if self.city.is_none() => self.need_city(),
                    W::Title => self.ask(Ask::Name(uid), String::new()),
                    W::Until => self.open(Page::Tile(uid)),
                    W::Contact => self.actions.push(Action::PickContact(uid)),
                    W::Photo if self.photos.is_empty() => self.actions.push(Action::PickPhotos),
                    _ => {}
                }
                return;
            }
            Set::Item(i) => return self.picked(i),
            Set::Name | Set::Color(_) | Set::Look(..) | Set::Size(_) | Set::Remove | Set::Tune(_) => {
                if let Some(Page::Tile(u)) = self.stack.last().copied() {
                    self.edit_tile(u, s);
                }
                return;
            }
        }
        self.save_cfg();
    }

    fn arrange(&mut self, style: u8) {
        self.undo = Some(grid::save(&self.tiles));
        if style == 6 {
            self.setting(Set::Classic);
        }
        self.default_layout(style);
        self.keep_hosts();
        self.stack.clear();
        self.page_to = 0.0;
        self.start.to(0.0);
    }

    fn edit_tile(&mut self, u: u32, s: Set) {
        let Some(t) = self.find(u).cloned() else { return };
        let w = t.app().and_then(W::parse);
        match s {
            Set::Name => return self.ask(Ask::Name(u), t.name),
            Set::Color(c) => self.with_tile(u, |t| t.color = c),
            Set::Look(k, v) => self.with_tile(u, |t| t.look[k as usize % 5] = v),
            Set::Size(z) => {
                self.resize_to(u, z);
                self.before = None;
                let p = self.parent(u);
                grid::compact(self.tiles_in(p));
            }
            Set::Remove => {
                self.back();
                self.unpin(u);
                self.keep_hosts();
            }
            Set::Tune(_) if host_id(&t).is_some() => {
                let on = t.data.starts_with('1');
                self.with_tile(u, |t| t.data.replace_range(..1.min(t.data.len()), if on { "0" } else { "1" }));
            }
            Set::Tune(k) => match w {
                Some(W::Until) => {
                    let d = widgets::numbers(&t.data).first().copied().unwrap_or(self.today());
                    let (y, m, day) = wx::civil(d);
                    let months = |n: i64| {
                        let k = y * 12 + m as i64 - 1 + n;
                        let (y, m) = (k.div_euclid(12), k.rem_euclid(12) + 1);
                        let last = wx::days_from(if m == 12 { y + 1 } else { y }, m % 12 + 1, 1) - wx::days_from(y, m, 1);
                        wx::days_from(y, m, (day as i64).min(last))
                    };
                    let d = match k {
                        1 | -1 => d + k as i64,
                        2 | -2 => months(k.signum() as i64),
                        _ => months(k.signum() as i64 * 12),
                    };
                    self.with_tile(u, |t| t.data = d.to_string());
                }
                Some(W::World) => {
                    let mut v = widgets::numbers(&t.data);
                    v.resize(3, 0);
                    if t.data.is_empty() {
                        v = vec![0, 1, 2];
                    }
                    let i = (k as usize).saturating_sub(1).min(2);
                    v[i] = (v[i] + 1) % 6;
                    let d = v.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                    self.with_tile(u, |t| t.data = d);
                }
                Some(W::Todo) => {
                    let d = widgets::join(&widgets::todos(&t.data).into_iter().filter(|x| !x.0).collect::<Vec<_>>());
                    self.with_tile(u, |t| t.data = d);
                }
                Some(W::Contact) => return self.actions.push(Action::PickContact(u)),
                Some(W::Link) => return self.ask(Ask::Link(u), t.data),
                Some(W::Tube) => return self.ask(Ask::Tube(u), t.data),
                Some(W::Prayer | W::PrayerLeft) => return self.ask(Ask::City, String::new()),
                Some(W::Photo | W::PhotoClock) => return self.actions.push(Action::PickPhotos),
                Some(_) => self.with_tile(u, |t| t.data.clear()),
                None => {
                    if let Some(r) = t.app().and_then(role) {
                        return self.choose_role(r);
                    }
                }
            },
            _ => {}
        }
        self.save();
    }
}

/// Başka uygulamanın widget'ı ise Android'deki numarası
pub fn host_id(t: &Tile) -> Option<i32> {
    t.app()?.strip_prefix(HOST)?.parse().ok()
}
/// Widget'ın istediği piksel boyunu hücreye çevirir.
fn host_size(p: &Provider, u: f32, g: f32, cols: i32) -> Size {
    let n = |v: i32| ((v as f32 + g) / (u + g) - 0.15).ceil() as i32;
    Size::of(n(p.w), n(p.h), cols)
}

/// Rengin tonu ve ayardaki açıklık karşılığı
pub fn hue_of(c: [u8; 3]) -> (f32, f32) {
    let v = c.map(|x| x as f32 / 255.0);
    let (hi, lo) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
    let d = (hi - lo).max(1e-4);
    let h = if hi == v[0] { ((v[1] - v[2]) / d).rem_euclid(6.0) } else if hi == v[1] { (v[2] - v[0]) / d + 2.0 } else { (v[0] - v[1]) / d + 4.0 };
    ((h / 6.0).rem_euclid(1.0), (((hi + lo) / 2.0 - 0.22) / 0.42).clamp(0.25, 0.75))
}
fn compose_hint(k: usize) -> &'static str {
    crate::compose::hints()[k].0
}

fn first_after(d: &str) -> i64 {
    d.split(',').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0)
}

/// Galeri önizlemesi için geçici kutucuk
pub fn sample(w: W, size: Size) -> Tile {
    let mut t = Tile::new(0, What::App(format!("{}{}", widgets::PREFIX, w.key())), size);
    match w {
        W::Until => t.data = String::new(),
        W::Note => t.data = l("Süt, ekmek, çiçek", "Milk, bread, flowers").into(),
        W::Todo => t.data = widgets::join(&[(true, l("Çöpü at", "Take out the bin")), (false, l("Annemi ara", "Call mum")), (false, l("Kitap oku", "Read a book"))]),
        W::Counter => t.data = "7".into(),
        W::Title => t.name = l("Başlık", "Title").into(),
        W::Tube => t.data = "@".into(),
        W::Contact => (t.name, t.data) = (l("Ayşe Yılmaz", "Jane Doe").into(), "1".into()),
        W::Link => t.data = "https://karo.example".into(),
        W::Noughts => t.data = "xo--x-o--".into(),
        W::AiAsk => t.data = format!("{}{}{}", l("Güneş neden batarken kızarır?", "Why is the sunset red?"), widgets::SEP, l("Işık havada daha uzun yol alır; mavi saçılır, kırmızı bize ulaşır.", "Light crosses more air; blue scatters away and red reaches us.")),
        _ => {}
    }
    t
}

/// Önizleme alanı: kutucuk boyunu oranını koruyarak sığdırır.
pub fn fit(a: &App, size: Size, r: Rect) -> (Rect, f32) {
    let (w, h) = a.tile_wh(size);
    let k = (r.w / w).min(r.h / h);
    (Rect::new(r.cx() - w / 2.0, r.cy() - h / 2.0, w, h), k)
}
