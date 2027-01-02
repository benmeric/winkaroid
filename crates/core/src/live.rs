//! Mağaza uygulamalarının telefonla bağı: çalan alarm ekranı, ana sayfadaki canlı karolar, konum ve tek yerden izinler.
use crate::app::{perm, Action, App, Ask, Hit, Page, Touch};
use crate::canvas::{Canvas, Color, Rect, WHITE};
use crate::icons as ic;
use crate::kinds::{role, ROLES};
use crate::mini::MINI;
use crate::text::Face::{Bold, Light};
use crate::tr::l;

/// Uygulamanın ana sayfada gösterdiği yazı
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub color: Option<Color>,
    pub title: String,
    pub text: String,
}
/// "karo:u:notlar:3" -> ("notlar", "3")
pub fn mini_id(id: &str) -> Option<(&str, &str)> {
    let x = id.strip_prefix(MINI)?;
    Some(x.split_once(':').unwrap_or((x, "")))
}
/// İşin WinKaroid'deki karşılığı; yüklüyse kendiliğinden o kullanılır.
pub fn ours(role: &str) -> Option<&'static str> {
    const V: [(&str, &str); 7] = [("saat", "karo:u:saat"), ("hava", "karo:u:hava"), ("not", "karo:u:notlar"), ("tarayici", "karo:u:internet"), ("galeri", "karo:u:fotograf"), ("hesap", "karo:u:hesap"), ("radyo", "karo:u:radyo")];
    V.iter().find(|x| x.0 == role).map(|x| x.1)
}
/// (bit, simge, tr ad, en ad, tr ne işe yarar, en ne işe yarar)
pub type Need = (u32, char, &'static str, &'static str, &'static str, &'static str);
pub const NEEDS: [Need; 8] = [
    (perm::NOTIFY, ic::NOTIFICATIONS, "Bildirim göstermek", "Show notifications", "Alarm ve radyo bildirimleri", "Alarm and radio notifications"),
    (perm::OVERLAY, ic::WIDGETS, "Ekranın üstünde görünmek", "Appear on top", "Alarm, başka uygulama açıkken de tam ekran çıkar", "The alarm fills the screen even over other apps"),
    (perm::EXACT, ic::ALARM, "Alarm kurmak", "Set alarms", "Alarm tam vaktinde çalar", "Alarms ring right on time"),
    (perm::FULL, ic::SCHEDULE, "Kilit ekranında tam ekran", "Full screen when locked", "Alarm kilit ekranında görünür", "The alarm shows on the lock screen"),
    (perm::PLACE, ic::PUBLIC, "Yaklaşık konum", "Approximate location", "Bulunduğun yerin havası", "Weather where you are"),
    (perm::PHOTOS, ic::IMAGE, "Fotoğraf ve videolar", "Photos and videos", "Fotoğraflar uygulaması", "The Photos app"),
    (perm::CALENDAR, ic::CALENDAR_MONTH, "Takvim", "Calendar", "Takvim kutusunda sıradaki etkinlik", "Next event on the Calendar tile"),
    (perm::AWAKE, ic::BATTERY_FULL, "Pil kısıtlamasından muaf", "No battery limits", "Radyo ve alarm arka planda kesilmez", "Radio and alarms are not cut off in the background"),
];

impl App {
    pub fn board(&self, id: &str, key: &str) -> Option<&Board> {
        self.boards.get(&if key.is_empty() { id.to_string() } else { format!("{id}:{key}") })
    }
    pub(crate) fn restore_boards(&mut self, read: &dyn Fn(&str) -> Option<String>) {
        for l in read("pano").unwrap_or_default().lines() {
            let p: Vec<&str> = l.splitn(4, '\t').collect();
            if let [id, c, title, text] = p[..] {
                self.boards.insert(id.into(), Board { color: u32::from_str_radix(c, 16).ok().map(Color::hex), title: title.into(), text: text.replace('\u{1}', "\n") });
            }
        }
        if let Some((u, t)) = read("radyo-son").as_deref().and_then(|s| s.split_once('\n')) {
            self.station = (u.replace(' ', "\n"), t.trim_end().into());
        }
        self.country = read("ulke").unwrap_or_default();
    }
    fn save_boards(&mut self) {
        let s = self.boards.iter().map(|(k, b)| format!("{k}\t{}\t{}\t{}\n", b.color.map_or("-".into(), |c| format!("{:02x}{:02x}{:02x}", c.0, c.1, c.2)), b.title, b.text.replace('\n', "\u{1}"))).collect();
        self.actions.push(Action::Save("pano", s));
    }
    pub(crate) fn set_board(&mut self, id: &str, key: &str, b: Board) {
        let k = if key.is_empty() { id.to_string() } else { format!("{id}:{key}") };
        if b.title.is_empty() && b.text.is_empty() {
            if self.boards.remove(&k).is_none() {
                return;
            }
            // Silinen notun karosu da gider.
            if !key.is_empty() {
                let app = format!("{MINI}{k}");
                let gone: Vec<u32> = self.all().filter(|t| t.app() == Some(app.as_str())).map(|t| t.uid).collect();
                gone.into_iter().for_each(|u| self.unpin(u));
            }
        } else {
            if self.boards.get(&k) == Some(&b) || self.boards.len() > 300 {
                return;
            }
            self.boards.insert(k, b);
        }
        self.save_boards();
    }
    pub(crate) fn drop_boards(&mut self, id: &str) {
        let n = self.boards.len();
        self.boards.retain(|k, _| k.split(':').next() != Some(id));
        if n != self.boards.len() {
            self.save_boards();
        }
    }
    /// Kutudan kendi uygulamamız: yüklüyse açılır, yoksa mağazadaki sayfası gösterilir.
    pub(crate) fn launch_ours(&mut self, key: &str, hit: Hit) {
        let id = format!("{}{key}", crate::kinds::ROLE);
        let Some(k) = role(&id) else { return };
        if self.real(&id) != id {
            return self.launch(&id, hit);
        }
        match ours(ROLES[k].1).and_then(|x| x.strip_prefix(MINI)) {
            Some(x) => {
                self.shop.pick = x.into();
                let known = self.shop.cards.iter().any(|c| c.id == x);
                self.open_shop();
                if known {
                    self.open(Page::Goods);
                }
            }
            None => self.choose_role(k),
        }
    }

    // ---- konum ----------------------------------------------------------------------------

    pub fn can(&self, bit: u32) -> bool {
        self.perms & bit != 0
    }
    /// Hava için yer gerekiyor: önce konum izni, olmazsa şehir adı sorulur.
    pub(crate) fn need_city(&mut self) {
        if self.cfg.auto_place && self.can(perm::PLACE) {
            self.place_at = 0;
            self.say(l("Konumun alınıyor…", "Finding your location…").into());
            self.actions.push(Action::Locate);
        } else if self.cfg.auto_place && !self.place_asked {
            (self.place_asked, self.place_wait) = (true, true);
            self.actions.push(Action::Perm(perm::PLACE));
        } else {
            self.ask(Ask::City, String::new());
        }
    }
    /// Uygulama ya da ayarlar "konumumu kullan" dedi.
    pub(crate) fn use_place(&mut self) {
        self.cfg.auto_place = true;
        self.save_cfg();
        if self.can(perm::PLACE) {
            self.place_at = self.clock.epoch_ms;
            self.actions.push(Action::Locate);
        } else {
            self.place_wait = true;
            self.actions.push(Action::Perm(perm::PLACE));
        }
    }
    /// Yarım saatte bir, yalnız ekran açıkken ve izin varsa
    pub(crate) fn tend_place(&mut self, now: i64) {
        if self.cfg.auto_place && self.can(perm::PLACE) && now - self.place_at > 30 * 60_000 {
            self.place_at = now;
            self.actions.push(Action::Locate);
        }
    }
    pub(crate) fn got_perms(&mut self, v: u32) {
        let new = v & !self.perms;
        self.perms = v;
        if new & perm::PLACE != 0 {
            self.place_wait = false;
            self.place_at = 0;
        } else if std::mem::take(&mut self.place_wait) && !self.can(perm::PLACE) {
            if self.in_mini() {
                self.mini_tell(32, 1, String::new());
                self.mini_out();
            } else if self.city.is_none() {
                self.ask(Ask::City, String::new());
            }
        }
    }
    pub(crate) fn got_place(&mut self, r: Result<(String, f64, f64), u8>) {
        match r {
            Ok((name, lat, lon)) => {
                if !self.cfg.auto_place {
                    return;
                }
                self.placed = true;
                let old = self.city.clone();
                let near = |c: &(String, f64, f64)| (c.1 - lat).abs() < 0.04 && (c.2 - lon).abs() < 0.04;
                let name = match (name.is_empty(), &old) {
                    (false, _) => name.replace(['\t', '\n', ';'], " "),
                    (true, Some(c)) if near(c) => c.0.clone(),
                    _ => l("Konumum", "My location").into(),
                };
                let moved = !old.as_ref().is_some_and(near);
                if moved || old.as_ref().is_some_and(|c| c.0 != name) {
                    self.actions.push(Action::Save("sehir", format!("{name}\t{lat}\t{lon}")));
                    self.city = Some((name.clone(), lat, lon));
                }
                if moved {
                    self.weather = None;
                    self.due[0] = 0;
                    self.live.tries[0] = 0;
                }
                self.mini_tell(32, 0, format!("{name};{lat};{lon}"));
            }
            Err(k) => {
                self.mini_tell(32, 1 + k as u32, String::new());
                if k == 1 && self.city.is_none() && !self.in_mini() {
                    self.say(l("Telefonun konumu kapalı", "Location is off on the phone").into());
                    self.actions.push(Action::Open("android.settings.LOCATION_SOURCE_SETTINGS"));
                }
            }
        }
        self.mini_out();
    }
    pub(crate) fn got_country(&mut self, c: String) {
        if self.country == c {
            return;
        }
        // Birimler ülkeye göre bir kez seçilir; sonrası kullanıcınındır.
        if self.country.is_empty() && matches!(c.as_str(), "US" | "PR" | "LR" | "BS" | "KY") {
            (self.cfg.fahrenheit, self.cfg.hour12) = (true, true);
            self.save_cfg();
        }
        self.actions.push(Action::Save("ulke", c.clone()));
        self.country = c;
    }

    // ---- radyo ----------------------------------------------------------------------------------

    pub(crate) fn radio_play(&mut self, urls: String, title: String) {
        if !urls.is_empty() {
            self.actions.push(Action::Save("radyo-son", format!("{}\n{title}", urls.replace('\n', " "))));
            self.station = (urls.clone(), title.clone());
        }
        self.actions.push(Action::Radio(urls, title));
    }
    pub(crate) fn radio_toggle(&mut self) {
        let (u, t) = self.station.clone();
        if matches!(self.radio, 1 | 2) {
            self.radio_play(String::new(), String::new());
        } else if !u.is_empty() {
            self.radio = 1;
            self.radio_play(u, t);
        } else {
            self.launch_ours("radyo", Hit::Page);
        }
    }

    // ---- çalan alarm -------------------------------------------------------------------------

    fn ring_keys(&self) -> [Rect; 2] {
        let s = self.s;
        let (m, h) = (24.0 * s, 74.0 * s);
        let y = self.h - self.bottom.max(24.0 * s) - h - 30.0 * s;
        let w = (self.w - 2.0 * m - 12.0 * s) / 2.0;
        [Rect::new(m, y, w, h), Rect::new(m + w + 12.0 * s, y, w, h)]
    }
    /// Alarm çalarken bütün dokunuşlar buraya gelir.
    pub(crate) fn ring_touch(&mut self, k: Touch, x: f32, y: f32) {
        let on = self.ring_keys().iter().position(|r| r.has(x, y));
        match k {
            Touch::Down => self.ring_down = on,
            Touch::Up => {
                if let Some(b) = self.ring_down.take().filter(|b| on == Some(*b)) {
                    self.haptic();
                    self.actions.push(Action::RingEnd(b == 0));
                    self.ring = None;
                }
            }
            Touch::Cancel => self.ring_down = None,
            _ => {}
        }
    }
    pub(crate) fn draw_ring(&self, cv: &mut Canvas) {
        let Some(r) = &self.ring else { return };
        let (s, w, h) = (self.s, self.w, self.h);
        let acc = self.acc;
        let dark = Color::hex(0x05070d);
        cv.rect(Rect::new(0.0, 0.0, w, h), dark);
        cv.mesh(Rect::new(0.0, 0.0, w, h), 1, 12, |_, y| acc.mix(dark, (y * 1.25).min(1.0)));
        // Çana göre genişleyen halkalar
        let (cx, cy) = (w / 2.0, h * 0.50);
        for k in 0..3 {
            let f = ((self.now * 0.55 + k as f64 / 3.0) % 1.0) as f32;
            cv.ring(cx, cy, (46.0 + f * 120.0) * s, 2.4 * s, WHITE.a((1.0 - f) * 0.55));
        }
        cv.disc(cx, cy, 46.0 * s, WHITE);
        let swing = (self.now * 16.0).sin() as f32 * 3.0 * s;
        cv.icon(if r.timer { ic::TIMER } else { ic::ALARM }, cx + swing, cy, 54.0 * s, acc);
        let t = self.hhmm(self.clock.hour, self.clock.min);
        let z = 104.0 * s;
        let tw = cv.measure(&t, Light, z);
        cv.text(&t, cx - tw / 2.0, h * 0.24, Light, z, WHITE);
        let day = format!("{}, {} {}", crate::tr::day(self.clock.wday), self.clock.day, crate::tr::month(self.clock.month));
        let day = if r.timer { l("süre doldu", "time is up").to_string() } else { day };
        let dw = cv.measure(&day, Light, 21.0 * s);
        cv.text(&day, cx - dw / 2.0, h * 0.24 + 36.0 * s, Light, 21.0 * s, WHITE.a(0.85));
        if !r.name.is_empty() {
            let nw = cv.measure(&r.name, Light, 34.0 * s).min(w - 48.0 * s);
            cv.text_fit(&r.name, cx - nw / 2.0, h * 0.71, Light, 34.0 * s, WHITE, w - 48.0 * s);
        }
        let names = if r.timer { [l("10 dk daha", "10 more min"), l("kapat", "stop")] } else { [l("10 dk ertele", "snooze 10 min"), l("kapat", "dismiss")] };
        for (k, q) in self.ring_keys().into_iter().enumerate() {
            let down = self.ring_down == Some(k);
            if k == 1 || down {
                cv.rect(q, if down { WHITE } else { acc });
            } else {
                cv.frame(q, 2.0 * s, WHITE);
            }
            let tw = cv.measure(names[k], Bold, 20.0 * s);
            cv.text(names[k], q.cx() - tw / 2.0, q.cy() + 7.0 * s, Bold, 20.0 * s, if down { dark } else { WHITE });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids() {
        assert_eq!((mini_id("karo:u:notlar:3"), mini_id("karo:u:saat"), mini_id("x")), (Some(("notlar", "3")), Some(("saat", "")), None));
        for r in ["saat", "hava", "not", "tarayici", "galeri", "hesap", "radyo"] {
            assert!(ours(r).is_some() && role(&format!("karo:r:{r}")).is_some(), "{r}");
        }
    }
}
