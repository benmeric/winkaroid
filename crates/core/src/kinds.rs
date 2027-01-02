//! Bilinen uygulama türleri: kendi simgesi ve varsayılan başlangıç düzeni olanlar.
use crate::icons as i;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Other,
    Phone,
    Sms,
    Contacts,
    Camera,
    Gallery,
    Browser,
    Settings,
    Calendar,
    Clock,
    Calc,
    Files,
    Notes,
    Recorder,
    Radio,
    Security,
    Music,
    Mail,
    Maps,
    Store,
    Weather,
    Karo,
}

pub const KARO_ID: &str = "karo:settings";

/// Kullanıcının hangi uygulamayla açılacağını seçtiği işler. Kutucuk kimliği "karo:r:<anahtar>".
pub const ROLE: &str = "karo:r:";
pub const ROLES: [(Kind, &str, &str, &str); 16] = [
    (Kind::Phone, "telefon", "Telefon", "Phone"),
    (Kind::Sms, "mesaj", "Mesajlar", "Messages"),
    (Kind::Contacts, "kisiler", "Kişiler", "Contacts"),
    (Kind::Browser, "tarayici", "Tarayıcı", "Browser"),
    (Kind::Gallery, "galeri", "Galeri", "Gallery"),
    (Kind::Camera, "kamera", "Kamera", "Camera"),
    (Kind::Mail, "posta", "E-posta", "Mail"),
    (Kind::Music, "muzik", "Müzik", "Music"),
    (Kind::Maps, "harita", "Harita", "Maps"),
    (Kind::Calendar, "takvim", "Takvim", "Calendar"),
    (Kind::Clock, "saat", "Saat", "Clock"),
    (Kind::Files, "dosya", "Dosyalar", "Files"),
    (Kind::Notes, "not", "Notlar", "Notes"),
    (Kind::Calc, "hesap", "Hesap makinesi", "Calculator"),
    // Android katmanı sırayı kullanır; yenileri sona eklenir.
    (Kind::Weather, "hava", "Hava durumu", "Weather"),
    (Kind::Radio, "radyo", "Radyo", "Radio"),
];
pub fn role(id: &str) -> Option<usize> {
    let k = id.strip_prefix(ROLE)?;
    ROLES.iter().position(|r| r.1 == k)
}

/// Uygulama kimliği "paket/sınıf#kullanıcı" biçimindedir.
pub fn package(id: &str) -> &str {
    id.split(['/', '#']).next().unwrap_or(id)
}

pub fn classify(id: &str) -> Kind {
    use Kind::*;
    if id == KARO_ID {
        return Karo;
    }
    if let Some(r) = role(id) {
        return ROLES[r].0;
    }
    let pkg = package(id);
    let cls = id.split('/').nth(1).unwrap_or("").to_lowercase();
    match pkg {
        "com.android.contacts" | "com.google.android.contacts" | "com.samsung.android.app.contacts" => {
            if cls.contains("dial") || cls.contains("twelvekey") { Phone } else { Contacts }
        }
        "com.android.dialer" | "com.google.android.dialer" | "com.samsung.android.dialer" | "com.android.phone" => Phone,
        "com.android.mms" | "com.google.android.apps.messaging" | "com.android.messaging" => Sms,
        "com.android.camera" | "com.android.camera2" | "org.codeaurora.snapcam" | "com.google.android.GoogleCamera"
        | "org.lineageos.aperture" | "org.lineageos.snap" => Camera,
        "com.miui.gallery" | "com.google.android.apps.photos" | "com.android.gallery3d" | "org.lineageos.glimpse" => Gallery,
        "com.android.chrome" | "com.mi.globalbrowser" | "com.android.browser" | "org.mozilla.firefox"
        | "org.lineageos.jelly" => Browser,
        "com.android.settings" => Settings,
        "com.android.calendar" | "com.google.android.calendar" | "com.xiaomi.calendar" | "org.lineageos.etar" => Calendar,
        "com.android.deskclock" | "com.google.android.deskclock" => Clock,
        "com.miui.calculator" | "com.google.android.calculator" | "com.android.calculator2" => Calc,
        "com.mi.android.globalFileexplorer" | "com.android.fileexplorer" | "com.google.android.apps.nbu.files"
        | "com.google.android.documentsui" | "com.android.documentsui" => Files,
        "com.miui.weather2" | "org.lineageos.weather" | "com.google.android.apps.weather" | "com.sec.android.daemonapp" | "org.breezyweather" => Weather,
        "com.miui.notes" => Notes,
        "com.android.soundrecorder" | "org.lineageos.recorder" => Recorder,
        "com.miui.fm" | "com.android.fmradio" | "com.caf.fmradio" => Radio,
        "com.miui.securitycenter" => Security,
        "com.miui.player" | "org.lineageos.eleven" | "org.lineageos.twelve" => Music,
        "com.android.email" => Mail,
        "com.google.android.apps.maps" => Maps,
        "com.android.vending" => Store,
        _ => Other,
    }
}

impl Kind {
    pub fn glyph(self) -> Option<char> {
        use Kind::*;
        Some(match self {
            Phone => i::CALL,
            Sms => i::SMS,
            Contacts => i::PERSON,
            Camera => i::PHOTO_CAMERA,
            Gallery => i::IMAGE,
            Browser => i::LANGUAGE,
            Settings => i::SETTINGS,
            Calendar => i::CALENDAR_MONTH,
            Clock => i::SCHEDULE,
            Calc => i::CALCULATE,
            Files => i::FOLDER,
            Notes => i::NOTE,
            Recorder => i::MIC,
            Radio => i::RADIO,
            Security => i::SECURITY,
            Music => i::MUSIC_NOTE,
            Mail => i::MAIL,
            Weather => i::PARTLY_CLOUDY_DAY,
            Karo => i::PALETTE,
            // Mağaza ve harita gibi markalı uygulamalar kendi simgesiyle gösterilir.
            Maps | Store | Other => return None,
        })
    }
}
