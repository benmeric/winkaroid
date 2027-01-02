//! Hakkında sayfasının verisi: GitHub'daki yeni sürüm ve bağış adresi. İkisi de herkese açık adreslerden okunur;
//! telefondan hiçbir bilgi gönderilmez. İndirme ve kurma `Action::Update` ile Android katmanındadır.
use crate::app::{Action, App, Req};
use crate::feed::plain;
use crate::tr::l;
use crate::weather::Json;

/// Kaynağın adresi. Projeyi çatallayan yalnız bu satırı değiştirir.
pub const REPO: &str = "benmeric/winkaroid";
pub const NET_UPDATE: u8 = 20;
pub const NET_FUND: u8 = 21;
const HOUR: i64 = 3_600_000;

pub type Version = (u32, u32, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub url: String,
    pub size: u64,
    /// GitHub'ın verdiği sha256 (onaltılık); eski sürümlerde boş olabilir
    pub sha: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub full: Option<File>,
    /// Bildirim ve takvim izni istemeyen sürüm
    pub sade: Option<File>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    Checking,
    Downloading,
    /// Android'in kurma penceresi açık
    Installing,
    /// "Bilinmeyen uygulama kurma" izni bekleniyor
    Allow,
    Failed(String),
}
#[derive(Default)]
pub struct Update {
    pub stage: Stage,
    pub found: Option<Release>,
    /// Bir kez de olsa denetlendi
    pub known: bool,
    /// Bağış adresi (`.github/FUNDING.yml`); yoksa düğme görünmez
    pub fund: Option<String>,
    due: i64,
    fund_due: i64,
    /// "Sonra" denen sürüm: ana sayfada yeniden sorulmaz
    later: Version,
    /// Elle denetlendi: hata da gösterilir
    asked: bool,
}

pub fn current() -> Version {
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}
pub fn version(s: &str) -> Option<Version> {
    let mut p = s.trim().trim_start_matches(['v', 'V']).split('.').map(|x| x.parse::<u32>());
    Some((p.next()?.ok()?, p.next().unwrap_or(Ok(0)).ok()?, p.next().unwrap_or(Ok(0)).ok()?))
}
pub fn name(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

pub fn parse(s: &str) -> Option<Release> {
    let j = Json::parse(s)?;
    let mut r = Release { version: version(j.get("tag_name")?.text()?)?, ..Release::default() };
    let from = format!("https://github.com/{REPO}/releases/download/");
    for a in j.get("assets").map(Json::list).unwrap_or(&[]) {
        let t = |k: &str| a.get(k).and_then(Json::text).unwrap_or("");
        let f = File { url: t("browser_download_url").into(), size: a.get("size").and_then(Json::num).unwrap_or(0.0) as u64, sha: t("digest").strip_prefix("sha256:").unwrap_or("").to_lowercase() };
        // Yalnız bu deponun kendi dosyaları kurulur.
        if !f.url.starts_with(&from) || !t("name").ends_with(".apk") {
            continue;
        }
        if t("name").contains("sade") { r.sade = Some(f) } else { r.full = Some(f) }
    }
    // Sürüm notu Markdown'dır; işaretleri atılır.
    let body = j.get("body").and_then(Json::text).unwrap_or("");
    r.notes = body
        .lines()
        .map(|x| x.trim().trim_start_matches(['#', '>']).trim().replace(['*', '`'], ""))
        .map(|x| x.strip_prefix("- ").map(|y| format!("· {y}")).unwrap_or(x))
        .filter(|x| !x.is_empty())
        .take(12)
        .map(|x| x.chars().take(220).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    Some(r)
}

/// GitHub'ın "Sponsor" düğmesinin de okuduğu dosya: "servis: ad" satırları
pub fn fund(s: &str) -> Option<String> {
    let clean = |v: &str| v.split('#').next().unwrap_or("").trim().trim_matches(['[', ']', '"', '\'', ' ']).split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string();
    let get = |k: &str| {
        s.lines().find_map(|x| x.trim_end().strip_prefix(k)?.strip_prefix(':').map(clean)).filter(|v| !v.is_empty())
    };
    let user = |k: &str| get(k).filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
    user("buy_me_a_coffee").map(|u| format!("https://buymeacoffee.com/{u}"))
        .or_else(|| user("ko_fi").map(|u| format!("https://ko-fi.com/{u}")))
        .or_else(|| get("custom").filter(|u| u.starts_with("https://")))
        .or_else(|| user("github").map(|u| format!("https://github.com/sponsors/{u}")))
}

/// Son sürümü soran istek; GitHub'a hiçbir kişisel bilgi gitmez.
pub fn request() -> Req {
    let head = vec![("Accept".into(), "application/vnd.github+json".into())];
    Req { tag: NET_UPDATE, url: format!("https://api.github.com/repos/{REPO}/releases/latest"), head, ..Req::default() }
}

impl App {
    pub(crate) fn restore_update(&mut self, s: &str) {
        for x in s.lines() {
            match x.split_once(' ') {
                Some(("due", v)) => self.update.due = v.parse().unwrap_or(0),
                // Bilinen yeni sürüm: ayrıntısı hemen yeniden sorulur.
                Some(("new", v)) if version(v) > Some(current()) => self.update.due = 0,
                Some(("later", v)) => self.update.later = version(v).unwrap_or_default(),
                Some(("fund", v)) if v.starts_with("https://") => self.update.fund = Some(v.into()),
                _ => {}
            }
        }
    }
    fn save_update(&mut self) {
        let u = &self.update;
        let new = u.found.as_ref().map_or(String::new(), |r| format!("new {}\n", name(r.version)));
        let s = format!("due {}\n{new}later {}\nfund {}\n", u.due, name(u.later), u.fund.as_deref().unwrap_or(""));
        self.actions.push(Action::Save("guncelleme", s));
    }
    pub(crate) fn tend_update(&mut self, now: i64) {
        // Saat geri alındıysa sonsuza dek beklenmez.
        if self.cfg.updates && (now >= self.update.due || self.update.due - now > 48 * HOUR) && self.live.net.up {
            self.check_update(false);
        }
    }
    pub(crate) fn check_update(&mut self, by_hand: bool) {
        if matches!(self.update.stage, Stage::Checking | Stage::Downloading) {
            return;
        }
        self.update.asked = by_hand;
        self.update.stage = Stage::Checking;
        // Yanıt gelmezse bir saat sonra yeniden denenir.
        self.update.due = self.clock.epoch_ms + HOUR;
        self.actions.push(Action::Http(request()));
    }
    /// Hakkında sayfası açılınca: bağış adresi günde bir tazelenir.
    pub(crate) fn about_opened(&mut self) {
        let now = self.clock.epoch_ms;
        if now >= self.update.fund_due {
            self.update.fund_due = now + 24 * HOUR;
            self.actions.push(Action::Http(Req { tag: NET_FUND, url: format!("https://raw.githubusercontent.com/{REPO}/HEAD/.github/FUNDING.yml"), ..Req::default() }));
        }
    }
    pub(crate) fn got_update(&mut self, tag: u8, body: Result<String, String>) {
        let now = self.clock.epoch_ms;
        if tag == NET_FUND {
            match body {
                Ok(b) => self.update.fund = fund(&b),
                Err(e) if e.starts_with("HTTP 404") => self.update.fund = None,
                Err(_) => return self.update.fund_due = 0,
            }
            return self.save_update();
        }
        self.update.stage = Stage::Idle;
        match body.map(|b| parse(&b)) {
            Ok(Some(r)) => {
                self.update.known = true;
                self.update.found = Some(r).filter(|r| r.version > current() && (r.full.is_some() || r.sade.is_some()));
                self.update.due = now + 12 * HOUR;
                // Aynı sürüm için Android katmanı yalnız bir kez bildirim gösterir.
                if let Some(r) = self.update.found.as_ref().filter(|_| self.cfg.update_note) {
                    let note = r.notes.lines().next().unwrap_or("").to_string();
                    self.actions.push(Action::UpdateNote(name(r.version), note));
                }
            }
            // Henüz sürüm yayımlanmamış
            Err(e) if e.starts_with("HTTP 404") => {
                (self.update.known, self.update.found) = (true, None);
                self.update.due = now + 12 * HOUR;
            }
            bad => {
                self.update.due = now + 2 * HOUR;
                if self.update.asked {
                    self.update.stage = Stage::Failed(match bad {
                        Err(e) => crate::feed::explain(&e),
                        _ => l("yanıt okunamadı", "unreadable answer").into(),
                    });
                }
            }
        }
        self.save_update();
    }
    /// "Güncelle" düğmesi: indir ve kur
    pub(crate) fn install_update(&mut self) {
        let Some(r) = &self.update.found else { return self.check_update(true) };
        if self.update.stage == Stage::Downloading {
            return;
        }
        self.actions.push(Action::Update { full: r.full.clone(), sade: r.sade.clone() });
        self.update.stage = Stage::Downloading;
    }
    /// Ana sayfadaki bildirim: "Sonra" denene kadar durur.
    pub fn update_news(&self) -> Option<&Release> {
        self.update.found.as_ref().filter(|r| r.version != self.update.later)
    }
    pub(crate) fn update_later(&mut self) {
        if let Some(r) = &self.update.found {
            self.update.later = r.version;
            self.save_update();
        }
    }
    pub fn update_text(&self) -> (String, String) {
        let u = &self.update;
        let now = format!("{} {}", l("Kurulu sürüm:", "Installed:"), env!("CARGO_PKG_VERSION"));
        match (&u.stage, &u.found) {
            (Stage::Checking, _) => (l("Denetleniyor…", "Checking…").into(), now),
            (Stage::Downloading, _) => (l("İndiriliyor…", "Downloading…").into(), l("Bitince Android kurmak için onayını ister.", "Android will ask you to confirm when it is done.").into()),
            (Stage::Installing, _) => (l("Onayını bekliyor", "Waiting for you").into(), l("Açılan pencerede \"Güncelle\"ye dokun. Ayarların kalır.", "Tap \"Update\" in the window. Your settings stay.").into()),
            (Stage::Allow, _) => (l("Bir izin gerekiyor", "One permission needed").into(), l("Açılan sayfada WinKaroid'in anahtarını aç, geri gel ve yeniden dokun.", "Turn on the switch for WinKaroid, come back and tap again.").into()),
            (Stage::Failed(e), _) => (l("Olmadı", "That did not work").into(), plain(e)),
            (_, Some(r)) => (format!("{} {}", l("Yeni sürüm hazır:", "New version:"), name(r.version)), now),
            (_, None) if u.known => (l("WinKaroid güncel", "WinKaroid is up to date").into(), now),
            _ => (now, l("Yeni sürüm var mı diye bakmak için dokun.", "Tap to check for a new version.").into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!((version("v4.2.0"), version("4.10"), version("deneme"), version("")), (Some((4, 2, 0)), Some((4, 10, 0)), None, None));
        assert!(version("4.10.0") > version("4.9.9"));
        assert!(current() >= (4, 2, 0));
    }
    #[test]
    fn release() {
        let s = format!(
            r###"{{"tag_name":"v9.1.0","body":"## Yenilikler\r\n- **Hızlı** açılış\n\n- `x`","assets":[
            {{"name":"WinKaroid.apk","size":4103956,"digest":"sha256:ABcd","browser_download_url":"https://github.com/{REPO}/releases/download/v9.1.0/WinKaroid.apk"}},
            {{"name":"WinKaroid-sade.apk","size":1,"browser_download_url":"https://github.com/{REPO}/releases/download/v9.1.0/WinKaroid-sade.apk"}},
            {{"name":"kotu.apk","size":1,"browser_download_url":"https://github.com/baska/depo/releases/download/v9/kotu.apk"}}]}}"###
        );
        let r = parse(&s).unwrap();
        assert_eq!((r.version, r.notes.as_str()), ((9, 1, 0), "Yenilikler\n· Hızlı açılış\n· x"));
        let f = r.full.unwrap();
        assert!(f.url.ends_with("/WinKaroid.apk") && f.size == 4_103_956 && f.sha == "abcd");
        assert!(r.sade.unwrap().url.ends_with("-sade.apk"));
        for bad in ["", "{}", "[]", "{\"tag_name\":\"x\"}", "{\"tag_name\":3}"] {
            assert_eq!(parse(bad), None);
        }
    }
    #[test]
    fn funding() {
        assert_eq!(fund("# buy_me_a_coffee: ornek\ngithub: # ad\n"), None);
        assert_eq!(fund("github: [ali, veli]\nbuy_me_a_coffee: ali # kahve").as_deref(), Some("https://buymeacoffee.com/ali"));
        assert_eq!(fund("github: [ali, veli]").as_deref(), Some("https://github.com/sponsors/ali"));
        assert_eq!(fund("custom: ['http://kotu', x]"), None);
        assert_eq!(fund("custom: [\"https://kreosus.com/ali\"]").as_deref(), Some("https://kreosus.com/ali"));
        assert_eq!(fund("buy_me_a_coffee: ../kotu yol"), None);
    }
}
