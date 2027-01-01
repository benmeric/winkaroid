//! Tasarruf modu, hızlı düğmeler ve ölçüm.
use crate::app::{Action, App, Phone};
use crate::settings::{Settings, BG_AURORA, BG_PLAIN};
use crate::tr::l;

/// "Şarj şunun altına inince" seçenekleri
pub const LEVELS: [u8; 4] = [15, 20, 30, 50];
/// Ölçümün bir bölümü (sn); öncesinde ekranın yerleşmesi için kısa bir bekleme vardır
pub const SPAN: u32 = 20;
const SETTLE: f64 = 3.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    Off,
    Manual,
    Low,
    /// Telefonun kendi pil tasarrufu açık
    Android,
}

/// Android'in bir ölçüm süresince topladıkları
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Probe {
    /// WinKaroid'in kullandığı işlemci süresi (ms) ve geçen süre (ms)
    pub cpu: u64,
    pub wall: u64,
    /// RAM (KB): toplam ve içindeki grafik belleği
    pub ram: u64,
    pub gpu: u64,
    /// Bütün telefonun çektiği ortalama akım (mA); 0: telefon bildirmiyor
    pub ma: u32,
    /// Uygulama dosyası ve verisi (KB)
    pub app: u64,
    pub data: u64,
}
/// Bir bölümün sonucu
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub p: Probe,
    pub frames: u32,
}
impl Row {
    pub fn cpu(&self) -> f32 {
        self.p.cpu as f32 * 100.0 / self.p.wall.max(1) as f32
    }
    pub fn fps(&self) -> f32 {
        self.frames as f32 * 1000.0 / self.p.wall.max(1) as f32
    }
}
#[derive(Default)]
pub struct Lab {
    /// Sürüyorsa: bölüm (0 tüm efektler, 1 tasarruf), başlangıç anı, ölçüm başladı mı
    pub on: Option<(usize, f64, bool)>,
    from: u32,
    /// Çizilen kare sayısı
    pub drawn: u32,
    pub rows: [Option<Row>; 2],
    pub plugged: bool,
}

/// Düşük şarj koşulu
fn low(c: &Settings, p: &Phone) -> bool {
    c.eco_auto && p.battery > 0 && p.battery <= LEVELS[c.eco_at.min(3) as usize] && !p.charging
}

impl App {
    pub fn eco(&self) -> Why {
        match self.lab.on {
            Some((0, ..)) => return Why::Off,
            Some(_) => return Why::Manual,
            None => {}
        }
        if self.cfg.eco {
            Why::Manual
        } else if self.eco_skip {
            Why::Off
        } else if low(&self.cfg, &self.phone) {
            Why::Low
        } else if self.cfg.eco_sys && self.phone.saver && !self.phone.charging {
            Why::Android
        } else {
            Why::Off
        }
    }
    pub fn saving(&self) -> bool {
        self.eco() != Why::Off
    }
    /// Düğme, kutu ya da hareketle aç/kapat. Kendiliğinden açıldıysa kapatmak o şarj boyunca geçerlidir.
    pub(crate) fn eco_toggle(&mut self) {
        let on = self.saving();
        (self.cfg.eco, self.eco_skip) = (!on, on);
        self.save_cfg();
        self.say(if on { l("Tasarruf modu kapandı", "Battery saver off") } else { l("Tasarruf modu açıldı", "Battery saver on") }.into());
    }
    pub(crate) fn phone_state(&mut self, p: Phone) {
        let was = self.saving();
        self.phone = p;
        if !low(&self.cfg, &p) && !p.saver {
            self.eco_skip = false;
        }
        // Sessizce durmasın: neden sadeleştiği söylenir.
        match (was, self.eco()) {
            (false, Why::Low) => self.say(format!("{} %{}", l("Tasarruf modu açıldı: şarj", "Battery saver on: charge"), p.battery)),
            (false, Why::Android) => self.say(l("Telefonla birlikte tasarruf modu açıldı", "Battery saver on with the phone").into()),
            (true, Why::Off) => self.say(l("Tasarruf modu kapandı", "Battery saver off").into()),
            _ => {}
        }
        self.note_battery();
    }
    /// Ana ekran çizilirken geçerli olan ayarlar; kayıtlı ayarlara dokunmaz.
    pub(crate) fn worn(&self) -> Option<Settings> {
        let mut c = self.cfg.clone();
        if let Some((0, ..)) = self.lab.on {
            if !c.moving_bg() {
                c.bg = BG_AURORA;
            }
            (c.fx, c.fx_many, c.app_fx, c.tempo, c.motion, c.live, c.wave) = (c.fx.max(1), 2, 2, 2, 2, true, true);
            return Some(c);
        }
        if !self.saving() || !self.stack.is_empty() {
            return None;
        }
        if c.eco_plain {
            c.bg = BG_PLAIN;
        }
        (c.fx, c.app_fx, c.tap_fx, c.motion, c.wave, c.blend) = (0, 0, 0, 0, false, false);
        Some(c)
    }

    // ---- ölçüm ---------------------------------------------------------------------

    pub(crate) fn lab_start(&mut self) {
        self.home();
        self.start.to(0.0);
        self.lab.rows = [None; 2];
        self.lab.plugged = self.phone.charging;
        self.lab.on = Some((0, self.now, false));
    }
    pub(crate) fn lab_stop(&mut self) {
        if self.lab.on.take().is_some() {
            self.say(l("Ölçüm yarıda kaldı", "Measurement stopped").into());
        }
    }
    pub(crate) fn lab_step(&mut self) {
        let now = self.now;
        if let Some((k, at, false)) = self.lab.on {
            if now - at > SETTLE {
                self.lab.on = Some((k, now, true));
                self.lab.from = self.lab.drawn;
                self.actions.push(Action::Measure(SPAN));
            }
        }
    }
    /// Ölçüm sürerken bir sonraki uyanışa kalan süre
    pub(crate) fn lab_wait(&self) -> f64 {
        match self.lab.on {
            Some((_, at, false)) => (at + SETTLE + 0.05 - self.now).max(0.02),
            _ => 60.0,
        }
    }
    pub(crate) fn lab_got(&mut self, p: Probe) {
        let Some((k, _, true)) = self.lab.on else { return };
        // Sonucu getiren olayın kendi karesi sayılmaz.
        self.lab.rows[k] = Some(Row { p, frames: self.lab.drawn - self.lab.from });
        if k == 0 {
            self.lab.on = Some((1, self.now, false));
        } else {
            self.lab.on = None;
            self.open(crate::app::Page::Power);
        }
    }
}
