//! WinKaroid widget'ları: sıradan kutucuk gibi taşınıp boyutlandırılan canlı kutular.
//! Kimlikleri "karo:w:<anahtar>" biçimindedir, verileri kutucukla birlikte saklanır.
use crate::app::{App, Hit};
use crate::canvas::{Canvas, Color, Rect, Tex, WHITE};
use crate::grid::{Size, Tile};
use crate::icons as ic;
use crate::settings::{ACCENTS, ACCENTS_EN};
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::weather::{self as wx, Sky};
use std::f32::consts::TAU;

pub const PREFIX: &str = "karo:w:";
/// Liste öğelerini ayıran görünmez karakter
pub const SEP: char = '\u{1f}';

macro_rules! widgets {
    ($( $id:ident $key:literal $cat:literal $size:ident $icon:ident $tr:literal $en:literal; )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum W { $( $id, )* }
        impl W {
            pub const ALL: &'static [W] = &[ $( W::$id, )* ];
            pub fn key(self) -> &'static str { match self { $( W::$id => $key, )* } }
            pub fn cat(self) -> u8 { match self { $( W::$id => $cat, )* } }
            pub fn size(self) -> Size { match self { $( W::$id => Size::$size, )* } }
            pub fn icon(self) -> char { match self { $( W::$id => ic::$icon, )* } }
            pub fn name(self) -> &'static str { match self { $( W::$id => l($tr, $en), )* } }
            pub fn parse(id: &str) -> Option<W> {
                match id.strip_prefix(PREFIX)? { $( $key => Some(W::$id), )* _ => None }
            }
        }
    };
}

pub fn categories() -> [&'static str; 8] {
    [
        l("Saat ve tarih", "Time and date"), l("Hava durumu", "Weather"), l("Araçlar", "Tools"), l("Telefon", "Phone"),
        l("Kişisel ve kısayol", "Personal and shortcuts"), l("Eğlence", "Fun"),
        l("Yapay zekâ ve akıllı", "AI and smart"), l("Canlı bilgi", "Live information"),
    ]
}

widgets! {
    Digital "saat" 0 Wide SCHEDULE "Büyük saat" "Big clock";
    Analog "analog" 0 Medium SCHEDULE "Kollu saat" "Analog clock";
    Words "yazili" 0 Medium TRANSLATE "Yazıyla saat" "Word clock";
    World "dunya" 0 Medium PUBLIC "Dünya saatleri" "World clocks";
    Binary "ikili" 0 Medium GRID_3X3 "İkili saat" "Binary clock";
    Date "tarih" 0 Medium TODAY "Bugün" "Today";
    Month "ay" 0 Medium CALENDAR_MONTH "Aylık takvim" "Month calendar";
    Week "hafta" 0 Bar DATE_RANGE "Hafta şeridi" "Week strip";
    Day "gun" 0 Medium HOURGLASS_EMPTY "Günün ne kadarı geçti" "Day progress";
    Year "yil" 0 Medium TRENDING_UP "Yılın ne kadarı geçti" "Year progress";
    Until "gerisayim" 0 Medium EVENT "Güne geri sayım" "Countdown to a day";
    Moon "ayevresi" 0 Medium DARK_MODE "Ay evresi" "Moon phase";
    Alarm "alarm" 0 Medium ALARM "Sıradaki alarm" "Next alarm";
    Hello "selam" 0 Wide SENTIMENT_SATISFIED "Selamlama" "Greeting";

    ClockWeather "saathava" 0 Wide PARTLY_CLOUDY_DAY "Saat ve hava" "Clock and weather";
    Panorama "panorama" 0 Large DASHBOARD "Hepsi bir arada" "All in one";
    FlipClock "kapaksaat" 0 Wide SCHEDULE "Yapraklı saat" "Flip clock";
    StackClock "dikeysaat" 0 Medium SCHEDULE "Alt alta saat" "Stacked clock";
    PhotoClock "fotosaat" 0 Wide IMAGE "Fotoğraflı saat" "Photo clock";
    DayLine "gunseridi" 0 Wide TRENDING_UP "Günün çizgisi" "Day timeline";
    YearDots "yilnokta" 0 Wide GRID_VIEW "Yılın noktaları" "Year in dots";

    TempCurve "havagrafik" 1 Wide THERMOSTAT "Sıcaklık grafiği" "Temperature graph";
    RainBars "yagisgrafik" 1 Wide UMBRELLA "Yağış grafiği" "Rain graph";
    AirQ "havakalite" 1 Medium AIR "Hava kalitesi" "Air quality";
    Now "hava" 1 Wide PARTLY_CLOUDY_DAY "Hava durumu" "Weather now";
    Hours "havasaat" 1 Wide THERMOSTAT "Saatlik hava" "Hourly weather";
    Days "havahafta" 1 Large CALENDAR_VIEW_WEEK "Haftalık hava" "Weekly weather";
    Sun "gunes" 1 Medium WB_TWILIGHT "Gün doğumu ve batımı" "Sunrise and sunset";
    Air "nem" 1 Medium AIR "Rüzgâr, nem ve UV" "Wind, humidity and UV";
    Wear "giyim" 1 Medium UMBRELLA "Ne giysem?" "What to wear";

    Stopwatch "kronometre" 2 Medium TIMER "Kronometre" "Stopwatch";
    Timer "zamanlayici" 2 Medium HOURGLASS_EMPTY "Zamanlayıcı" "Timer";
    Focus "odak" 2 Medium SELF_IMPROVEMENT "Odak süresi" "Focus timer";
    Note "not" 2 Medium STICKY_NOTE_2 "Yapışkan not" "Sticky note";
    Notes "notlarim" 2 Large NOTE "Notlarım" "My notes";
    Radio "radyo" 2 Wide RADIO "Radyo" "Radio";
    Todo "yapilacak" 2 Large CHECKLIST "Yapılacaklar" "To-do list";
    Counter "sayac" 2 Medium EXPOSURE_PLUS_1 "Sayaç" "Counter";
    Water "su" 2 Medium LOCAL_DRINK "Su takibi" "Water tracker";
    Habit "aliskanlik" 2 Wide CHECK "Alışkanlık zinciri" "Habit streak";
    Eco "tasarruf" 2 Small ENERGY_SAVINGS_LEAF "Tasarruf modu" "Battery saver";
    Torch "fener" 2 Small FLASHLIGHT_ON "Fener" "Torch";
    Rates "doviz" 2 Medium CURRENCY_EXCHANGE "Döviz kurları" "Exchange rates";

    BatteryGraph "pilgrafik" 3 Wide BATTERY_FULL "Pil grafiği" "Battery graph";
    Hub "telefonozet" 3 Wide SPEED "Telefon özeti" "Phone overview";
    Rhythm "ritim" 3 Wide BAR_CHART "Günlük kullanım" "Usage by hour";
    Battery "pil" 3 Medium BATTERY_FULL "Pil halkası" "Battery ring";
    Storage "depolama" 3 Medium STORAGE "Depolama" "Storage";
    Memory "bellek" 3 Medium MEMORY "Bellek (RAM)" "Memory (RAM)";
    Uptime "calisma" 3 Medium SPEED "Çalışma süresi" "Uptime";
    Signal "sinyal" 3 Medium SIGNAL_CELLULAR_ALT "Bağlantı" "Connection";
    Media "muzik" 3 Wide MUSIC_NOTE "Müzik tuşları" "Music controls";
    Volume "ses" 3 Bar VOLUME_UP "Ses düzeyi" "Volume";
    Quick "hizli" 3 Wide TUNE "Hızlı ayarlar" "Quick settings";
    Inbox "bildirimler" 3 Large NOTIFICATIONS "Bildirimler" "Notifications";

    Photo "foto" 4 Medium IMAGE "Fotoğraf çerçevesi" "Photo frame";
    Contact "kisi" 4 Medium PERSON "Hızlı arama" "Speed dial";
    Link "baglanti" 4 Small LINK "Web bağlantısı" "Web link";
    Title "baslik" 4 Bar TITLE "Bölüm başlığı" "Section title";
    Search "ara" 4 Bar SEARCH "Arama kutusu" "Search box";
    Google "google" 4 Bar SEARCH "Google arama çubuğu" "Google search bar";
    Top "enCok" 4 Wide STAR "En çok açtıklarım" "Most used apps";
    Recent "sonAcilan" 4 Wide HISTORY "Son açtıklarım" "Recently opened";
    Fresh "yeniler" 4 Wide AUTO_AWESOME "Yeni yüklenenler" "Newly installed";

    Dice "zar" 5 Small CASINO "Zar" "Dice";
    Coin "para" 5 Small MONETIZATION_ON "Yazı tura" "Coin flip";
    Decide "karar" 5 Medium HELP "Karar ver" "Decide for me";
    Noughts "xox" 5 Medium GRID_3X3 "Üç taş (XOX)" "Noughts and crosses";
    Reflex "refleks" 5 Medium TOUCH_APP "Refleks testi" "Reflex test";
    Breath "nefes" 5 Medium SELF_IMPROVEMENT "Nefes egzersizi" "Breathing";
    Word "kelime" 5 Medium SCHOOL "Günün kelimesi" "Word of the day";
    Tint "renk" 5 Small PALETTE "Renk değiştir" "Change colour";
    Bubbles "baloncuk" 5 Medium BUBBLE_CHART "Baloncuklar" "Bubbles";
    Rain "yagmur" 5 Medium RAINY "Yağmur penceresi" "Rainy window";
    Snow "kar" 5 Medium AC_UNIT "Kar yağışı" "Snowfall";
    Fish "balik" 5 Wide WAVES "Akvaryum" "Aquarium";

    Proverb "atasozu" 5 Medium FORMAT_QUOTE "Günün atasözü" "Proverb of the day";

    Prayer "namaz" 7 Wide MOSQUE "Namaz vakitleri" "Prayer times";
    PrayerLeft "namazkalan" 7 Medium MOSQUE "Namaza geri sayım" "Next prayer countdown";
    Special "ozelgun" 7 Medium CELEBRATION "Bayram ve özel günler" "Holidays";
    Games "oyunlar" 7 Wide SPORTS_ESPORTS "Ücretsiz oyunlar" "Free games";
    Deals "firsat" 7 Wide SELL "Steam fırsatları" "Steam deals";
    Tube "youtube" 7 Medium SMART_DISPLAY "YouTube abone sayacı" "YouTube subscribers";
    Gold "altin" 7 Medium MONETIZATION_ON "Altın fiyatı" "Gold price";
    OnThisDay "tarihtebugun" 7 Wide HISTORY "Tarihte bugün" "On this day";
    Trend "vikigundem" 7 Wide TRENDING_UP "Merak edilenler" "Most read topics";
    Coins "kripto" 7 Medium CURRENCY_BITCOIN "Kripto fiyatları" "Crypto prices";
    Headline "manset" 7 Wide NEWSPAPER "Haber manşetleri" "News headlines";
    Quake "deprem" 7 Medium EARTHQUAKE "Son deprem" "Latest earthquake";

    AiBrief "yz-ozet" 6 Wide WAND_STARS "Günün özeti" "Daily brief";
    AiAsk "yz-sor" 6 Wide AUTO_AWESOME "Yapay zekâya sor" "Ask AI";
    AiSmart "yz-tahmin" 6 Wide ROCKET_LAUNCH "Şimdi lazım olanlar" "What you need now";
    AiIdea "yz-fikir" 6 Medium LIGHTBULB "Günün fikri" "Idea of the day";
    AiTranslate "yz-ceviri" 6 Wide TRANSLATE "Çevirmen" "Translator";
    AiHelper "yz-asistan" 6 Medium SMART_TOY "Asistanım" "My assistant";
}

#[path = "info.rs"]
pub mod info;
#[path = "stats.rs"]
mod stats;

const WORDS: [(&str, &str); 40] = [
    ("journey", "yolculuk"), ("bright", "parlak"), ("brave", "cesur"), ("harbour", "liman"), ("gather", "toplamak"), ("quiet", "sessiz"),
    ("promise", "söz vermek"), ("shelter", "barınak"), ("curious", "meraklı"), ("bridge", "köprü"), ("improve", "geliştirmek"),
    ("rare", "nadir"), ("honest", "dürüst"), ("reach", "ulaşmak"), ("weather", "hava durumu"), ("borrow", "ödünç almak"),
    ("lend", "ödünç vermek"), ("several", "birkaç"), ("knowledge", "bilgi"), ("wisdom", "bilgelik"), ("patient", "sabırlı"),
    ("narrow", "dar"), ("wide", "geniş"), ("steady", "istikrarlı"), ("effort", "çaba"), ("habit", "alışkanlık"), ("reward", "ödül"),
    ("belong", "ait olmak"), ("wonder", "merak etmek"), ("shadow", "gölge"), ("spark", "kıvılcım"), ("gentle", "nazik"),
    ("thunder", "gök gürültüsü"), ("puzzle", "bulmaca"), ("remember", "hatırlamak"), ("forget", "unutmak"), ("arrive", "varmak"),
    ("depart", "ayrılmak"), ("shine", "parlamak"), ("explore", "keşfetmek"),
];

pub const IDEAS: [(&str, &str); 16] = [
    ("Telefonundan bir fotoğraf seç ve birine anısını yaz.", "Pick an old photo and send someone its story."),
    ("Bugün hiç gitmediğin bir sokaktan geç.", "Walk down a street you have never taken."),
    ("On dakika boyunca tek bir işi bitir, bildirimleri kapat.", "Finish one thing in ten minutes, notifications off."),
    ("Uzun süredir aramadığın birini ara.", "Call someone you have not spoken to in a while."),
    ("Yarın sabah için kıyafetini şimdiden hazırla.", "Lay out tomorrow's clothes now."),
    ("Kullanmadığın üç uygulamayı kaldır.", "Remove three apps you never use."),
    ("Akşam yemeğinde yeni bir baharat dene.", "Try a new spice at dinner."),
    ("Pencereyi aç, iki dakika sadece dışarıyı izle.", "Open a window and just look out for two minutes."),
    ("Bugün öğrendiğin bir şeyi not kutusuna yaz.", "Write down one thing you learned today."),
    ("Sevdiğin bir şarkının başka bir yorumunu bul.", "Find another version of a song you love."),
    ("Çantanı ya da masanı beş dakikada düzenle.", "Tidy your bag or desk in five minutes."),
    ("Bir bardak su iç ve omuzlarını gevşet.", "Drink some water and relax your shoulders."),
    ("Yakında okumak istediğin bir kitabın ilk sayfasını oku.", "Read page one of a book you have meant to start."),
    ("Birine küçük bir teşekkür mesajı yolla.", "Send a small thank-you message."),
    ("Bu hafta sonu için tek bir plan yap.", "Make one plan for the weekend."),
    ("Asansör yerine merdiveni kullan.", "Take the stairs instead of the lift."),
];

const ZONES: [(&str, &str, i32); 6] = [
    ("Londra", "London", 0), ("New York", "New York", -300), ("Tokyo", "Tokyo", 540), ("Dubai", "Dubai", 240), ("Pekin", "Beijing", 480),
    ("Los Angeles", "Los Angeles", -480),
];

// ---- veri yardımcıları ----------------------------------------------------------

pub fn numbers(d: &str) -> Vec<i64> {
    d.split(',').filter_map(|x| x.parse().ok()).collect()
}
/// Yapılacaklar: her öğe "0metin" ya da "1metin" (1 = yapıldı)
pub fn todos(d: &str) -> Vec<(bool, &str)> {
    d.split(SEP).filter(|x| x.len() > 1).map(|x| (x.starts_with('1'), x.get(1..).unwrap_or(""))).collect()
}
pub fn join(v: &[(bool, &str)]) -> String {
    v.iter().map(|(b, t)| format!("{}{t}", *b as u8)).collect::<Vec<_>>().join(&SEP.to_string())
}
fn span(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}
fn percent(v: f32) -> String {
    if tr::english() { format!("{:.0}%", v) } else { format!("%{:.0}", v) }
}
fn hm(a: &App, min: u32) -> String {
    a.hhmm((min / 60 % 24) as u8, (min % 60) as u8)
}
pub(crate) fn deg(a: &App, c: f32) -> String {
    let v = if a.cfg.fahrenheit { c * 1.8 + 32.0 } else { c };
    format!("{:.0}°", v + 0.0)
}
/// Yeni aydan bu yana geçen kesir (0..1)
fn moon(epoch_ms: i64) -> f32 {
    const NEW: f64 = 947_182_440.0;
    (((epoch_ms as f64 / 1000.0 - NEW) / 86_400.0 / 29.530_588_853).rem_euclid(1.0)) as f32
}
fn moon_name(p: f32) -> &'static str {
    match (p * 8.0 + 0.5) as u32 % 8 {
        0 => l("Yeni ay", "New moon"),
        1 => l("Hilal", "Waxing crescent"),
        2 => l("İlk dördün", "First quarter"),
        3 => l("Şişkin ay", "Waxing gibbous"),
        4 => l("Dolunay", "Full moon"),
        5 => l("Şişkin ay", "Waning gibbous"),
        6 => l("Son dördün", "Last quarter"),
        _ => l("Hilal", "Waning crescent"),
    }
}

/// "ona beş var", "yarım", "üçü çeyrek geçiyor"
pub fn words(h: u8, m: u8) -> String {
    let five = (m as u32 + 2) / 5 * 5;
    let (h, m) = if five == 60 { (h as usize + 1, 0) } else { (h as usize, five) };
    let (now, next) = ((h + 11) % 12, h % 12);
    if tr::english() {
        const H: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
        let n = |m| match m {
            5 => "five",
            10 => "ten",
            15 => "quarter",
            20 => "twenty",
            _ => "twenty-five",
        };
        return match m {
            0 => format!("{} o'clock", H[now]),
            30 => format!("half past {}", H[now]),
            1..=29 => format!("{} past {}", n(m), H[now]),
            _ => format!("{} to {}", n(60 - m), H[next]),
        };
    }
    const H: [&str; 12] = ["bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz", "on", "on bir", "on iki"];
    const I: [&str; 12] =
        ["biri", "ikiyi", "üçü", "dördü", "beşi", "altıyı", "yediyi", "sekizi", "dokuzu", "onu", "on biri", "on ikiyi"];
    const E: [&str; 12] = ["bire", "ikiye", "üçe", "dörde", "beşe", "altıya", "yediye", "sekize", "dokuza", "ona", "on bire", "on ikiye"];
    let n = |m| match m {
        5 => "beş",
        10 => "on",
        15 => "çeyrek",
        20 => "yirmi",
        _ => "yirmi beş",
    };
    match m {
        0 => format!("saat {}", H[now]),
        30 if now == 11 => "yarım".into(),
        30 => format!("{} buçuk", H[now]),
        1..=29 => format!("{} {} geçiyor", I[now], n(m)),
        _ => format!("{} {} var", E[next], n(60 - m)),
    }
}

fn greeting(a: &App) -> &'static str {
    match a.clock.hour {
        5..=11 => l("Günaydın", "Good morning"),
        12..=17 => l("İyi günler", "Good afternoon"),
        18..=22 => l("İyi akşamlar", "Good evening"),
        _ => l("İyi geceler", "Good night"),
    }
}

fn advice(w: &wx::Weather) -> (&'static str, bool) {
    let rain = w.hours.iter().take(10).any(|h| h.3 >= 45);
    let t = match w.feels {
        f if f < 3.0 => l("Kalın mont, atkı ve bere", "Heavy coat, scarf and hat"),
        f if f < 11.0 => l("Mont ya da kaban", "A warm coat"),
        f if f < 17.0 => l("Ceket ya da hırka", "A jacket or cardigan"),
        f if f < 23.0 => l("İnce bir üst yeter", "A light layer is enough"),
        f if f < 29.0 => l("Tişört havası", "T-shirt weather"),
        _ => l("Çok sıcak: ince giyin, su iç", "Very hot: dress light, drink water"),
    };
    (t, rain)
}

pub(crate) fn weather_icon(code: u8, day: bool) -> char {
    match wx::sky(code) {
        Sky::Clear if day => ic::WB_SUNNY,
        Sky::Clear => ic::BEDTIME,
        Sky::Partly => ic::PARTLY_CLOUDY_DAY,
        Sky::Cloud => ic::CLOUD,
        Sky::Fog => ic::FOGGY,
        Sky::Rain => ic::RAINY,
        Sky::Snow => ic::WEATHER_SNOWY,
        Sky::Storm => ic::THUNDERSTORM,
    }
}

/// Üç taş: O oynar. Kazanır, engeller, ortayı ya da köşeyi alır.
pub fn reply(b: &mut [u8]) {
    let pick = |b: &[u8], c: u8| {
        LINES.iter().find_map(|w| {
            let n = w.iter().filter(|&&i| b[i] == c).count();
            (n == 2).then(|| w.iter().copied().find(|&i| b[i] == b'-'))?
        })
    };
    let spot = pick(b, b'o').or_else(|| pick(b, b'x')).or_else(|| [4, 0, 2, 6, 8, 1, 3, 5, 7].into_iter().find(|&i| b[i] == b'-'));
    if let Some(i) = spot {
        b[i] = b'o';
    }
}
const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
pub fn winner(b: &[u8]) -> Option<u8> {
    LINES.iter().find(|w| b[w[0]] != b'-' && w.iter().all(|&i| b[i] == b[w[0]])).map(|w| b[w[0]]).or(b.iter().all(|c| *c != b'-').then_some(b'='))
}

// ---- davranış --------------------------------------------------------------------

/// Saniyede bir yenilenmesi gereken kutucuk
pub fn ticking(w: W, t: &Tile) -> bool {
    match w {
        W::Analog | W::Binary | W::PrayerLeft => true,
        W::Prayer => t.size.class() != Size::Bar,
        W::Digital => t.size.0 >= 3 && t.size.1 >= 2,
        W::Stopwatch => t.data.starts_with("r,"),
        W::Timer | W::Focus => t.data.starts_with("r,"),
        _ => false,
    }
}
/// Saniyesi tasarruf modunda gösterilmeyen saatler
pub fn clockwork(w: W) -> bool {
    matches!(w, W::Digital | W::Analog | W::Binary | W::Prayer | W::PrayerLeft)
}
/// Kesintisiz canlandırma isteyen kutucuk (nefes, refleks bekleyişi)
pub fn busy(w: W, t: &Tile) -> bool {
    matches!(w, W::Breath | W::Reflex) && t.data.starts_with("r,")
}
/// Ortam hareketi olan kutucuk (hava, akvaryum...)
pub fn drifting(w: W) -> bool {
    matches!(w, W::Now | W::Bubbles | W::Rain | W::Snow | W::Fish | W::Photo | W::PhotoClock | W::Moon)
}
/// Eski, süsten ibaret kutular: ana sayfada duruyorsa çalışır ama yenisi önerilmez.
pub fn retired(w: W) -> bool {
    matches!(w, W::Bubbles | W::Rain | W::Snow | W::Fish)
}
pub fn needs_weather(w: W) -> bool {
    w.cat() == 1 || matches!(w, W::ClockWeather | W::Panorama)
}

// ---- çizim -------------------------------------------------------------------------

struct Q<'a> {
    a: &'a App,
    t: &'a Tile,
    r: Rect,
    /// Tasarım birimi: orta boy kutucuk 184 birimdir
    u: f32,
    w: f32,
    h: f32,
    ink: Color,
    /// Düğmeler çalışır mı (düzenleme ve önizlemede çalışmaz)
    on: bool,
}

impl Q<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.r.x + x * self.u, self.r.y + y * self.u)
    }
    fn txt(&self, cv: &mut Canvas, s: &str, x: f32, y: f32, z: f32, bold: bool) -> f32 {
        let (px, py) = self.p(x, y);
        cv.text_fit(s, px, py, if bold { Bold } else { Light }, z * self.u, self.ink, (self.w - x - 8.0).max(20.0) * self.u) / self.u
    }
    fn mid(&self, cv: &mut Canvas, s: &str, x: f32, y: f32, z: f32, bold: bool, max: f32) {
        let f = if bold { Bold } else { Light };
        let w = cv.measure(s, f, z * self.u).min(max * self.u);
        let (px, py) = self.p(x, y);
        cv.text_fit(s, px - w / 2.0, py, f, z * self.u, self.ink, max * self.u + 1.0);
    }
    fn right(&self, cv: &mut Canvas, s: &str, x: f32, y: f32, z: f32, bold: bool) {
        let f = if bold { Bold } else { Light };
        let w = cv.measure(s, f, z * self.u);
        let (px, py) = self.p(x, y);
        cv.text(s, px - w, py, f, z * self.u, self.ink);
    }
    fn para(&self, cv: &mut Canvas, s: &str, x: f32, y: f32, z: f32, lines: usize) -> usize {
        let (px, py) = self.p(x, y);
        cv.paragraph(s, px, py, Light, z * self.u, self.ink, (self.w - x - 10.0) * self.u, lines)
    }
    fn icon(&self, cv: &mut Canvas, i: char, x: f32, y: f32, z: f32) {
        let (px, py) = self.p(x, y);
        cv.icon(i, px, py, z * self.u, self.ink);
    }
    fn bar(&self, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, f: f32) {
        let (px, py) = self.p(x, y);
        cv.rect(Rect::new(px, py, w * self.u, h * self.u), self.ink.a(0.24));
        cv.rect(Rect::new(px, py, w * self.u * f.clamp(0.0, 1.0), h * self.u), self.ink);
    }
    fn ring(&self, cv: &mut Canvas, x: f32, y: f32, r: f32, t: f32, f: f32) {
        let (px, py) = self.p(x, y);
        cv.arc(px, py, r * self.u, t * self.u, 0.0, 1.0, self.ink.a(0.22));
        if f > 0.0 {
            cv.arc(px, py, r * self.u, t * self.u, 0.0, f.min(1.0), self.ink);
        }
    }
    /// Kutucuğun içindeki küçük düğme
    fn key(&self, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, part: u8, icon: char, text: &str) {
        let (px, py) = self.p(x, y);
        let r = Rect::new(px, py, w * self.u, h * self.u);
        let hit = Hit::W(self.t.uid, part);
        let down = self.a.tilt.as_ref().filter(|t| t.hit == hit).map_or(0.0, |t| t.amt);
        cv.rect(r, self.ink.a(0.16 + 0.34 * down));
        if text.is_empty() {
            cv.icon(icon, r.cx(), r.cy(), (h * 0.62).min(30.0) * self.u, self.ink);
        } else {
            self.mid(cv, text, x + w / 2.0, y + h / 2.0 + 5.0, 14.5, true, w - 4.0);
        }
        if self.on {
            cv.hit(r, hit);
        }
    }
    fn zone(&self, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, part: u8) {
        if self.on {
            let (px, py) = self.p(x, y);
            cv.hit(Rect::new(px, py, w * self.u, h * self.u), Hit::W(self.t.uid, part));
        }
    }
    fn foot(&self, cv: &mut Canvas, s: &str) {
        self.txt(cv, s, 10.0, self.h - 11.0, 13.5, false);
    }
    fn drift(&self) -> f32 {
        self.a.drift + self.t.uid as f32 * 3.7
    }
}

/// Küçük ve şerit boyları için tek bakışlık özet: (simge, büyük yazı, alt yazı)
fn brief(a: &App, w: W, t: &Tile) -> (char, String, String) {
    let c = &a.clock;
    let now = c.epoch_ms;
    let d = numbers(&t.data);
    let s = |x: &str| x.to_string();
    let none = || (w.icon(), String::new(), s(w.name()));
    let need = |x: &str| (w.icon(), String::new(), s(x));
    match w {
        W::Digital | W::Analog | W::Binary | W::Words => {
            let day = format!("{} {}", c.day, tr::month(c.month));
            (w.icon(), a.hhmm(c.hour, c.min), if w == W::Words { words(c.hour, c.min) } else { day })
        }
        W::World => {
            let z = ZONES[zone(t)[0]];
            (w.icon(), world(a, z.2), s(l(z.0, z.1)))
        }
        W::Date | W::Month | W::Week => (w.icon(), c.day.to_string(), s(tr::day(c.wday))),
        W::Day => (w.icon(), percent((day_part(a) * 100.0).floor()), s(l("gün geçti", "of the day"))),
        W::Year => (w.icon(), percent((year_part(a) * 100.0).floor()), s(l("yıl geçti", "of the year"))),
        W::Until => match d.first() {
            Some(z) => {
                let n = z - a.today();
                (w.icon(), n.abs().to_string(), if n < 0 { s(l("gün geçti", "days ago")) } else { s(l("gün kaldı", "days left")) })
            }
            None => need(l("Tarih seç", "Pick a date")),
        },
        W::Moon => (w.icon(), percent(lit(moon(now)) * 100.0), s(moon_name(moon(now)))),
        W::Alarm => match a.device.alarm {
            Some(x) => (w.icon(), a.local_hm(x), s(l("alarm", "alarm"))),
            None => need(l("Alarm yok", "No alarm")),
        },
        W::Hello => (w.icon(), s(greeting(a)), t.name.clone()),
        W::Now | W::Hours | W::Days | W::Air | W::Wear | W::Sun => {
            let Some(x) = &a.weather else { return need(&no_weather(a)) };
            match w {
                W::Sun => (w.icon(), hm(a, x.sunset), s(l("gün batımı", "sunset"))),
                W::Air => (w.icon(), format!("{:.0}", x.wind), s(l("km/sa rüzgâr", "km/h wind"))),
                W::Wear => (if advice(x).1 { ic::UMBRELLA } else { ic::WB_SUNNY }, deg(a, x.feels), s(advice(x).0)),
                _ => (weather_icon(x.code, x.day), deg(a, x.temp), s(wx::describe(x.code))),
            }
        }
        W::Stopwatch => (w.icon(), span(elapsed(t, now)), s(w.name())),
        W::Timer | W::Focus => (w.icon(), span(left(w, t, now)), s(w.name())),
        W::Notes => match a.board("notlar", "") {
            Some(b) => (w.icon(), String::new(), b.text.lines().next().unwrap_or("").trim_start_matches("• ").into()),
            None => need(l("Not yaz", "Write a note")),
        },
        W::Radio => (if matches!(a.radio, 1 | 2) { ic::PAUSE } else { w.icon() }, String::new(), if a.station.1.is_empty() { s(w.name()) } else { a.station.1.clone() }),
        W::Note if t.data.is_empty() => need(l("Not yaz", "Write a note")),
        W::Note => (w.icon(), String::new(), t.data.clone()),
        W::Todo => {
            let v = todos(&t.data);
            (w.icon(), v.iter().filter(|x| !x.0).count().to_string(), s(l("iş kaldı", "to do")))
        }
        W::Counter => (w.icon(), d.first().copied().unwrap_or(0).to_string(), s(w.name())),
        W::Water => (w.icon(), format!("{}/8", today(a, &d)), s(l("bardak", "glasses"))),
        W::Habit => (w.icon(), streak(a, &d).to_string(), s(l("gün üst üste", "day streak"))),
        W::Eco => (w.icon(), String::new(), s(if a.saving() { l("Tasarruf açık", "Saver on") } else { l("Tasarruf", "Saver") })),
        W::Torch => (w.icon(), String::new(), if a.device.torch { s(l("Açık", "On")) } else { s(l("Fener", "Torch")) }),
        W::Rates => match a.rates.as_ref().and_then(|r| r.rate("USD", "TRY")) {
            Some(v) => (w.icon(), format!("{v:.2}"), s("USD/TRY")),
            None => need(&no_rates(a)),
        },
        W::Battery => (w.icon(), percent(a.phone.battery as f32), s(if a.phone.charging { l("şarjda", "charging") } else { l("pil", "battery") })),
        W::Storage => (w.icon(), size(a.device.disk.0), s(l("boş", "free"))),
        W::Memory => (w.icon(), size(a.device.ram.0), s(l("boş", "free"))),
        W::Uptime => (w.icon(), uptime(a), s(l("açık", "up"))),
        W::Signal => {
            let x = a.phone.wifi.or(a.phone.cell).map_or("-".into(), |v| format!("{}/4", v));
            (w.icon(), x, s(if a.phone.wifi.is_some() { "Wi-Fi" } else { l("mobil", "mobile") }))
        }
        W::Volume => (w.icon(), format!("{}/{}", a.device.volume.0, a.device.volume.1), s(l("ses", "volume"))),
        W::Inbox => (w.icon(), a.notifs.values().map(|n| n.count).sum::<u32>().to_string(), s(l("bildirim", "notifications"))),
        W::Dice => (w.icon(), d.first().map_or("?".into(), |x| x.to_string()), s(w.name())),
        W::Word => {
            let x = WORDS[(a.today().rem_euclid(WORDS.len() as i64)) as usize];
            (w.icon(), s(if tr::english() { x.1 } else { x.0 }), s(if tr::english() { x.0 } else { x.1 }))
        }
        W::AiBrief => (w.icon(), String::new(), a.brief_text()),
        W::AiAsk | W::AiTranslate => (w.icon(), String::new(), talk(&t.data).map_or(s(w.name()), |x| s(x.1))),
        W::AiIdea => (w.icon(), String::new(), idea(a, t)),
        W::AiHelper => (w.icon(), String::new(), a.service().map_or(s(l("Asistan seç", "Pick an assistant")), |x| s(x.1.name))),
        W::Contact => (w.icon(), String::new(), if t.name.is_empty() { s(l("Kişi seç", "Pick a contact")) } else { t.name.clone() }),
        W::Coin => (w.icon(), String::new(), s(match d.first() {
            Some(0) => l("Yazı", "Tails"),
            Some(_) => l("Tura", "Heads"),
            None => l("At", "Flip"),
        })),
        W::Prayer | W::PrayerLeft | W::Special | W::Games | W::Deals | W::Coins | W::Tube | W::Quake | W::Headline | W::Proverb => info::brief(a, w, t),
        W::ClockWeather | W::Panorama | W::FlipClock | W::StackClock | W::PhotoClock | W::DayLine | W::YearDots | W::TempCurve | W::RainBars | W::AirQ | W::BatteryGraph | W::Hub | W::Rhythm | W::Gold | W::OnThisDay | W::Trend => stats::brief(a, w, t),
        W::Reflex => (w.icon(), t.data.strip_prefix("b,").map_or(String::new(), |x| format!("{x} ms")), s(w.name())),
        _ => none(),
    }
}

/// Ağ sorununun kısa açıklaması; internet WinKaroid'e kapalıysa çözümü de söyler
pub(crate) fn why(a: &App, e: &str) -> String {
    if a.cut_off() {
        l("İnternet WinKaroid'e kapalı. Dokunup izin ver.", "Internet is blocked for WinKaroid. Tap to allow it.").into()
    } else {
        format!("{} {}", l("Alınamadı:", "Failed:"), crate::feed::explain(e))
    }
}
/// Canlı kutucuğun ikinci yüzünde görünen kardeş widget
pub fn twin(w: W) -> Option<W> {
    Some(match w {
        W::Games | W::Deals | W::Headline | W::Tube | W::OnThisDay | W::Trend => w,
        W::TempCurve => W::RainBars,
        W::RainBars => W::TempCurve,
        W::AirQ => W::Air,
        W::PrayerLeft => W::Prayer,
        W::Now => W::Hours,
        W::Hours => W::Air,
        W::Sun => W::Wear,
        W::Air => W::Sun,
        W::Wear => W::Air,
        W::Digital => W::Month,
        W::Analog => W::Date,
        W::Words => W::Analog,
        W::Date => W::Moon,
        W::Day => W::Year,
        W::Year => W::Day,
        W::Battery => W::Storage,
        W::Storage => W::Memory,
        W::Memory => W::Uptime,
        W::Hello => W::Words,
        W::Moon => W::Date,
        _ => return None,
    })
}
pub(crate) fn no_weather(a: &App) -> String {
    match a.live.err.get(&crate::app::NET_WEATHER) {
        _ if a.city.is_none() => l("Dokunup şehrini seç", "Tap to choose a city").into(),
        Some(e) => why(a, e),
        None => l("Hava alınıyor…", "Getting weather…").into(),
    }
}
pub(crate) fn no_rates(a: &App) -> String {
    a.live.err.get(&crate::app::NET_RATES).map_or(l("Kurlar alınıyor…", "Getting rates…").into(), |e| why(a, e))
}
/// "soru SEP yanıt"
pub fn talk(d: &str) -> Option<(&str, &str)> {
    d.split_once(SEP)
}
/// Fikir kutusu: yapay zekâ yanıtı, kullanıcının çevirdiği ya da günün fikri
fn idea(a: &App, t: &Tile) -> String {
    if let Some((_, x)) = talk(&t.data) {
        return x.into();
    }
    let k = numbers(&t.data).first().copied().unwrap_or(a.today()).rem_euclid(IDEAS.len() as i64) as usize;
    l(IDEAS[k].0, IDEAS[k].1).into()
}
fn size(mb: u64) -> String {
    if mb >= 10_240 { format!("{} GB", mb / 1024) } else { format!("{:.1} GB", mb as f32 / 1024.0) }
}
fn uptime(a: &App) -> String {
    let m = a.device.uptime / 60;
    let (d, h) = (m / 1440, m / 60 % 24);
    if d > 0 { format!("{d}{} {h}{}", l("g", "d"), l("sa", "h")) } else { format!("{h}:{:02}", m % 60) }
}
fn day_part(a: &App) -> f32 {
    (a.clock.hour as f32 * 60.0 + a.clock.min as f32) / 1440.0
}
fn year_part(a: &App) -> f32 {
    let t = a.today();
    let y = wx::civil(t).0;
    let (s, e) = (wx::days_from(y, 1, 1), wx::days_from(y + 1, 1, 1));
    ((t - s) as f32 + day_part(a)) / (e - s) as f32
}
fn lit(p: f32) -> f32 {
    (1.0 - (p * TAU).cos()) / 2.0
}
fn zone(t: &Tile) -> [usize; 3] {
    let v = numbers(&t.data);
    [0, 1, 2].map(|i| v.get(i).map_or(i, |x| x.rem_euclid(ZONES.len() as i64) as usize))
}
/// Yaz saati uygulayan kentlerde kaba kural: mart sonu - ekim sonu (Londra) / mart ortası - kasım başı (ABD)
fn world(a: &App, off: i32) -> String {
    let (_, m, d) = wx::civil(a.clock.epoch_ms / 86_400_000);
    let md = m as u32 * 100 + d as u32;
    let summer = match off {
        0 => (330..1026).contains(&md),
        x if x < 0 => (310..1103).contains(&md),
        _ => false,
    };
    let min = (a.clock.epoch_ms / 60_000 + off as i64 + summer as i64 * 60).rem_euclid(1440);
    hm(a, min as u32)
}
pub fn elapsed(t: &Tile, now: i64) -> i64 {
    let v = numbers(t.data.trim_start_matches(['r', 's', ',']));
    match (t.data.chars().next(), v.first()) {
        (Some('r'), Some(x)) => now - x,
        (Some('s'), Some(x)) => *x,
        _ => 0,
    }
}
/// Zamanlayıcı süresi (dk) ve kalan süre
pub fn minutes(w: W, t: &Tile) -> i64 {
    if w == W::Focus { 25 } else { numbers(t.data.trim_start_matches(['r', 's', ','])).get(1).copied().unwrap_or(5).clamp(1, 600) }
}
pub fn left(w: W, t: &Tile, now: i64) -> i64 {
    let v = numbers(t.data.trim_start_matches(['r', 's', ',']));
    if t.data.starts_with("r,") { v.first().map_or(0, |e| (e - now).max(0)) } else { minutes(w, t) * 60_000 }
}
/// Su: "gün,adet"
pub fn today(a: &App, d: &[i64]) -> i64 {
    if d.first() == Some(&a.today()) { d.get(1).copied().unwrap_or(0) } else { 0 }
}
/// Alışkanlık: yapılan günlerin listesi
pub fn streak(a: &App, d: &[i64]) -> i64 {
    let t = a.today();
    let from = if d.contains(&t) { t } else { t - 1 };
    (0..).take_while(|i| d.contains(&(from - i))).count() as i64
}

pub fn draw(a: &App, cv: &mut Canvas, w: W, r: Rect, t: &Tile, ink: Color) {
    let med = a.tile_wh(Size::Medium).1.max(1.0);
    let class = t.size.class();
    // Uzun ince kutuda içerik ortalanır.
    let r = if class == Size::Small && (r.h - r.w).abs() > 1.0 && !matches!(w, W::Photo | W::PhotoClock | W::Bubbles | W::Rain | W::Snow | W::Fish) {
        let z = r.w.min(r.h);
        Rect::new(r.cx() - z / 2.0, r.cy() - z / 2.0, z, z)
    } else {
        r
    };
    let u = (r.w.min(r.h) / 184.0).min(med / 184.0 * 1.12);
    let q = Q { a, t, r, u, w: r.w / u, h: r.h / u, ink, on: t.uid != 0 && a.edit.is_none() };
    cv.save();
    cv.clip(r);
    match class {
        Size::Small => small(&q, cv, w),
        Size::Bar => bar(&q, cv, w),
        _ => full(&q, cv, w),
    }
    cv.restore();
}

fn small(q: &Q, cv: &mut Canvas, w: W) {
    if stats::tiny(q, cv, w) {
        return;
    }
    match w {
        W::Photo => return photo(q, cv),
        W::Analog => return hands(q, cv, 92.0, 92.0, 76.0),
        W::Dice => return pips(q, cv),
        W::AiSmart => return apps(q, cv, w, 2, 2),
        W::Moon => return globe(q, cv, 92.0, 92.0, 62.0),
        W::Bubbles | W::Rain | W::Snow | W::Fish => return scene(q, cv, w),
        _ => {}
    }
    let (icon, big, sub) = brief(q.a, w, q.t);
    if big.is_empty() {
        q.icon(cv, icon, 92.0, 76.0, 84.0);
    } else {
        let mut z = 68.0;
        while z > 30.0 && cv.measure(&big, Light, z * q.u) > 160.0 * q.u {
            z -= 4.0;
        }
        q.mid(cv, &big, 92.0, 94.0, z, false, 172.0);
    }
    q.mid(cv, &sub, 92.0, 152.0, 27.0, false, 172.0);
}

/// Windows Phone'daki arama çubuğu: düz beyaz alan, solda büyüteç, sağda tema renginde mikrofon
fn google(q: &Q, cv: &mut Canvas, high: f32) {
    let k = high / 150.0;
    let (m, y) = (12.0 * k, q.h / 2.0);
    let (x0, y0) = q.p(m, y - high / 2.0);
    let (w, h) = ((q.w - 2.0 * m) * q.u, high * q.u);
    cv.rect(Rect::new(x0, y0, w, h), WHITE);
    cv.rect(Rect::new(x0 + w - h, y0, h, h), q.a.acc);
    let at = |x: f32| q.p(x, y);
    let (x, yy) = at(m + 66.0 * k);
    cv.icon(ic::SEARCH, x, yy, 68.0 * k * q.u, Color::hex(0x2b2b2b));
    let z = 52.0 * k * q.u;
    let (x, _) = at(m + 122.0 * k);
    cv.text_fit(l("Google'da ara", "Search Google"), x, yy + z * 0.35, Light, z, Color::hex(0x555555), x0 + w - h - x - 8.0 * q.u);
    cv.icon(ic::MIC, x0 + w - h / 2.0, yy, 66.0 * k * q.u, crate::ground::ink(q.a.acc));
    q.zone(cv, q.w - m - high, y - high / 2.0, high + m, high, 1);
}

fn bar(q: &Q, cv: &mut Canvas, w: W) {
    let (wd, m) = (q.w, 92.0);
    match w {
        W::Title => {
            let s = if q.t.name.is_empty() { l("Başlık", "Title") } else { &q.t.name };
            q.txt(cv, s, 24.0, 118.0, 74.0, false);
        }
        W::Google => google(q, cv, 150.0),
        W::Search => {
            q.icon(cv, ic::SEARCH, 78.0, m, 66.0);
            q.txt(cv, l("Uygulama ara", "Search apps"), 140.0, 108.0, 46.0, false);
        }
        W::Week if wd > 480.0 => week(q, cv, 1.0),
        W::Volume => {
            let (v, max) = q.a.device.volume;
            q.key(cv, 16.0, 26.0, 132.0, 132.0, 1, ic::VOLUME_DOWN, "");
            q.key(cv, wd - 148.0, 26.0, 132.0, 132.0, 2, ic::VOLUME_UP, "");
            q.bar(cv, 178.0, 82.0, wd - 356.0, 20.0, v as f32 / max.max(1) as f32);
        }
        W::Media => media_keys(q, cv, 26.0, 132.0),
        W::Quick => quick_keys(q, cv, 1, 26.0, 132.0),
        W::Top | W::Recent | W::Fresh | W::AiSmart => apps(q, cv, w, ((wd / 180.0) as usize).clamp(2, 8), 1),
        W::Photo => photo(q, cv),
        W::Bubbles | W::Rain | W::Snow | W::Fish => scene(q, cv, w),
        W::Todo | W::Note if !q.t.data.is_empty() => {
            q.icon(cv, w.icon(), 78.0, m, 66.0);
            let v = todos(&q.t.data);
            let s = if w == W::Note { q.t.data.as_str() } else { v.iter().find(|x| !x.0).map_or(l("Hepsi bitti", "All done"), |x| x.1) };
            q.txt(cv, s, 140.0, 108.0, 44.0, false);
        }
        _ => {
            let (icon, big, sub) = brief(q.a, w, q.t);
            if wd < 480.0 {
                // Kısa şerit: iki satır
                q.icon(cv, icon, 62.0, m, 62.0);
                if big.is_empty() {
                    q.para(cv, &sub, 112.0, 84.0, 31.0, 2);
                } else {
                    q.txt(cv, &big, 112.0, 94.0, 60.0, false);
                    q.txt(cv, &sub, 113.0, 142.0, 29.0, false);
                }
                return;
            }
            q.icon(cv, icon, 78.0, m, 70.0);
            let x = 140.0;
            let used = if big.is_empty() { 0.0 } else { q.txt(cv, &big, x, 118.0, 78.0, false) + 24.0 };
            q.txt(cv, &sub, x + used, 112.0, 40.0, false);
        }
    }
}

fn full(q: &Q, cv: &mut Canvas, w: W) {
    let (a, t, wd, h) = (q.a, q.t, q.w, q.h);
    let c = &a.clock;
    let now = c.epoch_ms;
    let d = numbers(&t.data);
    let (cx, cy) = (wd / 2.0, h / 2.0);
    let large = t.size.class() == Size::Large;
    match w {
        W::Digital => {
            let s = a.hhmm(c.hour, c.min);
            let z = if large { 92.0 } else if wd > 250.0 { 96.0 } else { 58.0 };
            let y = if large { cy } else { z + 6.0 };
            let used = q.txt(cv, &s, 10.0, y, z, false);
            if wd > 330.0 && !a.saving() {
                q.txt(cv, &format!("{:02}", c.sec), 16.0 + used, y, z * 0.34, false);
            }
            q.txt(cv, tr::day(c.wday), 11.0, h - 33.0, 17.0, true);
            q.txt(cv, &format!("{} {}", c.day, tr::month(c.month)), 11.0, h - 12.0, 17.0, false);
        }
        W::Analog => hands(q, cv, cx, cy, wd.min(h) * 0.44),
        W::Words => {
            q.icon(cv, w.icon(), 24.0, 26.0, 22.0);
            q.para(cv, &words(c.hour, c.min), 11.0, 76.0, if wd > 250.0 { 40.0 } else { 29.0 }, 4);
        }
        W::World => {
            let z = zone(t);
            let n = if large { 6 } else { 3 };
            for i in 0..n {
                let k = if i < 3 { z[i] } else { (z[2] + i - 2) % ZONES.len() };
                let y = 42.0 + i as f32 * (h - 20.0) / n as f32;
                q.txt(cv, l(ZONES[k].0, ZONES[k].1), 11.0, y - 16.0, 13.0, false);
                q.txt(cv, &world(a, ZONES[k].2), 11.0, y + 14.0, 28.0, false);
            }
        }
        W::Binary => {
            let v = [c.hour / 10, c.hour % 10, c.min / 10, c.min % 10, c.sec / 10, c.sec % 10];
            let (sx, sy) = (wd / 7.0, (h - 30.0) / 4.4);
            for (i, n) in v.iter().enumerate().take(if a.saving() { 4 } else { 6 }) {
                for b in 0..4 {
                    let (px, py) = q.p(sx * (i as f32 + 1.0), h - 34.0 - b as f32 * sy);
                    let on = n >> b & 1 == 1;
                    cv.disc(px, py, 8.5 * q.u, q.ink.a(if on { 1.0 } else { 0.18 }));
                }
                q.mid(cv, &n.to_string(), sx * (i as f32 + 1.0), h - 7.0, 13.0, false, 20.0);
            }
        }
        W::Date => {
            q.txt(cv, tr::day(c.wday), 11.0, 28.0, 18.0, true);
            q.txt(cv, &c.day.to_string(), 8.0, 116.0, 96.0, false);
            q.txt(cv, &format!("{} {}", tr::month(c.month), wx::civil(a.today()).0), 11.0, h - 12.0, 16.0, false);
        }
        W::Month => crate::view::month(a, cv, q.r, q.ink),
        W::Day | W::Year => {
            let (f, s) = if w == W::Day { (day_part(a), l("gün geçti", "of today")) } else { (year_part(a), l("yıl geçti", "of the year")) };
            q.ring(cv, 62.0, 66.0, 48.0, 9.0, f);
            q.mid(cv, &percent((f * 100.0).floor()), 62.0, 73.0, 21.0, true, 76.0);
            q.foot(cv, s);
            let rest = if w == W::Day {
                let m = 1440 - c.hour as i32 * 60 - c.min as i32;
                format!("{} {} {} {}", m / 60, l("sa", "h"), m % 60, l("dk kaldı", "min left"))
            } else {
                let y = wx::civil(a.today()).0;
                format!("{} {}", wx::days_from(y + 1, 1, 1) - a.today(), l("gün kaldı", "days left"))
            };
            q.txt(cv, &rest, 10.0, h - 32.0, 15.0, true);
        }
        W::Until => match d.first() {
            Some(z) => {
                let n = z - a.today();
                q.txt(cv, if t.name.is_empty() { l("Geri sayım", "Countdown") } else { &t.name }, 11.0, 28.0, 17.0, true);
                q.txt(cv, &n.abs().to_string(), 8.0, 112.0, 76.0, false);
                let (y, m, k) = wx::civil(*z);
                let s = if n < 0 { l("gün geçti", "days ago") } else { l("gün kaldı", "days left") };
                q.txt(cv, s, 11.0, 134.0, 16.0, false);
                q.foot(cv, &format!("{k} {} {y}", tr::month(m - 1)));
            }
            None => empty(q, cv, w, l("Dokunup bir tarih seçin", "Tap to pick a date")),
        },
        W::Moon => {
            globe(q, cv, if wd > 330.0 { 86.0 } else { cx }, 80.0, 56.0);
            let p = moon(now);
            let full = ((0.5 - p).rem_euclid(1.0) * 29.53).round();
            if wd > 330.0 {
                q.txt(cv, moon_name(p), 164.0, 70.0, 26.0, false);
                q.txt(cv, &format!("{} {} {full:.0} {}", l("Dolunaya", "Full moon in"), "", l("gün", "days")).replace("  ", " "), 164.0, 98.0, 15.0, false);
            }
            q.foot(cv, &format!("{} · {}", moon_name(p), percent(lit(p) * 100.0)));
        }
        W::Week => week(q, cv, (wd / 774.0).max(0.32)),
        W::Alarm => match a.device.alarm {
            Some(x) => {
                q.icon(cv, w.icon(), 26.0, 28.0, 26.0);
                q.txt(cv, &a.local_hm(x), 9.0, 104.0, 56.0, false);
                let m = ((x - now) / 60_000).max(0);
                q.txt(cv, &format!("{} {} {} {}", m / 60, l("sa", "h"), m % 60, l("dk sonra", "min left")), 11.0, 134.0, 15.0, false);
                q.foot(cv, w.name());
            }
            None => empty(q, cv, w, l("Kurulu alarm yok", "No alarm set")),
        },
        W::Hello => {
            let s = if t.name.is_empty() { greeting(a).to_string() } else { format!("{}, {}", greeting(a), t.name) };
            q.para(cv, &s, 11.0, 48.0, if wd > 250.0 { 34.0 } else { 25.0 }, 2);
            q.txt(cv, &format!("{} {}, {}", c.day, tr::month(c.month), tr::day(c.wday)), 11.0, h - 32.0, 15.0, false);
            let extra = a.weather.as_ref().map(|x| format!("{} · {}", deg(a, x.temp), wx::describe(x.code)));
            q.foot(cv, &extra.unwrap_or_else(|| words(c.hour, c.min)));
        }
        W::Now | W::Hours | W::Days | W::Sun | W::Air | W::Wear => match &a.weather {
            Some(x) => forecast(q, cv, w, x),
            None => empty(q, cv, w, &no_weather(a)),
        },
        W::AiBrief | W::AiAsk | W::AiIdea | W::AiTranslate | W::AiHelper => ai(q, cv, w),
        W::Stopwatch => {
            let run = t.data.starts_with("r,");
            q.txt(cv, w.name(), 11.0, 26.0, 14.0, false);
            let s = span(elapsed(t, now));
            q.txt(cv, &s, 9.0, 88.0, if s.len() > 5 { 44.0 } else { 56.0 }, false);
            q.key(cv, 10.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 1, if run { ic::PAUSE } else { ic::PLAY_ARROW }, "");
            q.key(cv, wd / 2.0 + 4.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 2, ic::RESTART_ALT, "");
        }
        W::Timer | W::Focus => {
            let run = t.data.starts_with("r,");
            let rest = left(w, t, now);
            let done = run && rest == 0;
            q.txt(cv, if done { l("Süre doldu", "Time is up") } else { w.name() }, 11.0, 26.0, 14.0, done);
            let s = span(rest);
            q.txt(cv, &s, 9.0, 88.0, if s.len() > 5 { 44.0 } else { 56.0 }, false);
            q.bar(cv, 11.0, 104.0, wd - 22.0, 5.0, rest as f32 / (minutes(w, t) * 60_000) as f32);
            if w == W::Timer && !run {
                let k = (wd - 32.0) / 3.0;
                q.key(cv, 10.0, h - 58.0, k, 48.0, 2, ic::REMOVE, "");
                q.key(cv, 16.0 + k, h - 58.0, k, 48.0, 1, ic::PLAY_ARROW, "");
                q.key(cv, 22.0 + 2.0 * k, h - 58.0, k, 48.0, 3, ic::ADD, "");
            } else {
                q.key(cv, 10.0, h - 58.0, wd - 20.0, 48.0, 1, if run { ic::CLOSE } else { ic::PLAY_ARROW }, "");
            }
        }
        W::Notes => match a.board("notlar", "") {
            Some(b) => {
                q.txt(cv, w.name(), 11.0, 28.0, 17.0, true);
                q.icon(cv, ic::ADD, wd - 24.0, 24.0, 22.0);
                let fit = ((h - 42.0) / 25.0) as usize;
                for (i, s) in b.text.lines().take(fit).enumerate() {
                    q.txt(cv, s, 11.0, 58.0 + i as f32 * 25.0, 16.0, false);
                }
            }
            None => empty(q, cv, w, l("Dokunup ilk notunu yaz", "Tap to write your first note")),
        },
        W::Radio => {
            let on = matches!(a.radio, 1 | 2);
            q.txt(cv, if a.station.1.is_empty() { w.name() } else { &a.station.1 }, 11.0, 34.0, 23.0, false);
            let s = match a.radio {
                1 => l("bağlanıyor…", "connecting…"),
                2 => l("canlı yayın", "on air"),
                3 => l("açılamadı", "could not open"),
                _ if a.station.0.is_empty() => l("istasyon seç", "choose a station"),
                _ => l("durdu", "stopped"),
            };
            q.txt(cv, s, 11.0, 58.0, 15.0, false);
            q.key(cv, 11.0, h - 62.0, 74.0, 50.0, 1, if on { ic::PAUSE } else { ic::PLAY_ARROW }, "");
            // FM göstergesi
            for k in 0..((wd - 110.0) / 9.0) as usize {
                let (x, y) = q.p(98.0 + k as f32 * 9.0, h - 14.0);
                let t = if k % 5 == 0 { 26.0 } else { 14.0 } * q.u;
                cv.rect(Rect::new(x, y - t, 1.6 * q.u, t), q.ink.a(if k % 5 == 0 { 0.9 } else { 0.5 }));
            }
        }
        W::Note => {
            if t.data.is_empty() {
                empty(q, cv, w, l("Dokunup not yazın", "Tap to write a note"));
            } else {
                let z = if t.data.chars().count() < 40 && !large { 22.0 } else { 16.5 };
                q.para(cv, &t.data, 11.0, 10.0 + z * 1.2, z, ((h - 16.0) / (z * 1.28)) as usize);
            }
        }
        W::Todo => {
            let v = todos(&t.data);
            q.txt(cv, if t.name.is_empty() { w.name() } else { &t.name }, 11.0, 28.0, 17.0, true);
            q.key(cv, wd - 48.0, 6.0, 40.0, 34.0, 1, ic::ADD, "");
            let step = 36.0;
            let fit = ((h - 50.0) / step) as usize;
            for (i, (done, s)) in v.iter().take(fit).enumerate() {
                let y = 48.0 + i as f32 * step;
                let (px, py) = q.p(12.0, y + 4.0);
                let b = Rect::new(px, py, 20.0 * q.u, 20.0 * q.u);
                cv.save();
                cv.frame(b, 1.5 * q.u, q.ink);
                if *done {
                    cv.icon(ic::CHECK, b.cx(), b.cy(), 19.0 * q.u, q.ink);
                    cv.fade(0.55);
                }
                q.txt(cv, s, 42.0, y + 20.0, 16.0, false);
                cv.restore();
                q.zone(cv, 4.0, y - 3.0, wd - 8.0, step, 10 + i as u8);
            }
            if v.is_empty() {
                q.para(cv, l("Artıya dokunup iş ekleyin.", "Tap plus to add a task."), 11.0, 72.0, 16.0, 3);
            }
        }
        W::Counter => {
            q.txt(cv, if t.name.is_empty() { w.name() } else { &t.name }, 11.0, 26.0, 14.0, false);
            q.txt(cv, &d.first().copied().unwrap_or(0).to_string(), 9.0, 96.0, 66.0, false);
            q.key(cv, 10.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 1, ic::REMOVE, "");
            q.key(cv, wd / 2.0 + 4.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 2, ic::ADD, "");
        }
        W::Water => {
            let n = today(a, &d);
            let f = n as f32 / 8.0;
            let (px, py) = q.p(0.0, h * (1.0 - f.min(1.0) * 0.8));
            // Doldukça yükselen su
            cv.clip(q.r);
            for k in 0..2 {
                let y = py + k as f32 * 5.0 * q.u;
                let mut p = vec![(px, q.r.y + q.r.h)];
                p.extend((0..=16).map(|i| {
                    let x = i as f32 / 16.0;
                    (px + x * q.r.w, y + (x * 9.0 + q.drift() * (1.2 + k as f32 * 0.5)).sin() * 4.0 * q.u)
                }));
                p.push((px + q.r.w, q.r.y + q.r.h));
                if n > 0 {
                    // Dalga dışbükey olmadığından şerit şerit çizilir.
                    for s in p[1..18].windows(2) {
                        cv.poly(&[s[0], s[1], (s[1].0, q.r.y + q.r.h), (s[0].0, q.r.y + q.r.h)], WHITE.a(0.16));
                    }
                }
            }
            q.txt(cv, &format!("{n}/8"), 10.0, 70.0, 56.0, false);
            q.txt(cv, l("bardak su", "glasses today"), 12.0, 94.0, 15.0, false);
            q.key(cv, 10.0, h - 54.0, 54.0, 44.0, 1, ic::REMOVE, "");
            q.key(cv, wd - 64.0, h - 54.0, 54.0, 44.0, 2, ic::ADD, "");
        }
        W::Habit => {
            q.txt(cv, if t.name.is_empty() { w.name() } else { &t.name }, 11.0, 28.0, 17.0, true);
            let n = if wd > 250.0 { 14 } else { 7 };
            let cw = (wd - 20.0) / 7.0;
            for i in 0..n {
                let day = a.today() - (n - 1 - i);
                let (x, y) = (10.0 + (i % 7) as f32 * cw + cw / 2.0, 62.0 + (i / 7) as f32 * 34.0);
                let (px, py) = q.p(x, y);
                let r = 11.0 * q.u;
                if d.contains(&day) {
                    cv.disc(px, py, r, q.ink);
                } else {
                    cv.ring(px, py, r, 1.4 * q.u, q.ink.a(0.6));
                }
            }
            q.foot(cv, &format!("{} {} · {}", streak(a, &d), l("gün üst üste", "day streak"), l("bugün için dokun", "tap for today")));
        }
        W::Rates => match &a.rates {
            Some(r) => {
                q.txt(cv, l("Döviz", "Exchange"), 11.0, 26.0, 14.0, false);
                let list = if tr::english() { [("EUR", "USD"), ("GBP", "USD"), ("USD", "TRY"), ("USD", "JPY")] } else { [("USD", "TRY"), ("EUR", "TRY"), ("GBP", "TRY"), ("EUR", "USD")] };
                let n = if large { 4 } else { 3 };
                for (i, (f, to)) in list.iter().take(n).enumerate() {
                    let y = 58.0 + i as f32 * (h - 60.0) / n as f32;
                    q.txt(cv, &format!("{f}/{to}"), 11.0, y, 14.0, false);
                    q.right(cv, &r.rate(f, to).map_or("-".into(), |v| if v < 10.0 { format!("{v:.3}") } else { format!("{v:.2}") }), wd - 10.0, y, 21.0, false);
                }
                q.foot(cv, &r.date);
            }
            None => empty(q, cv, w, &no_rates(a)),
        },
        W::Battery => {
            let b = &a.phone;
            q.ring(cv, cx.min(92.0), 84.0, 62.0, 10.0, b.battery as f32 / 100.0);
            q.mid(cv, &percent(b.battery as f32), cx.min(92.0), 94.0, 30.0, false, 100.0);
            if b.charging {
                q.icon(cv, ic::BOLT, cx.min(92.0), 116.0, 22.0);
            }
            q.foot(cv, if b.charging { l("Şarj oluyor", "Charging") } else { l("Pil", "Battery") });
        }
        W::Storage | W::Memory => {
            let (free, total) = if w == W::Storage { a.device.disk } else { a.device.ram };
            let used = 1.0 - free as f32 / total.max(1) as f32;
            q.icon(cv, w.icon(), 26.0, 28.0, 28.0);
            q.txt(cv, &size(free), 10.0, 92.0, 36.0, false);
            q.txt(cv, &format!("{} / {}", l("boş", "free"), size(total)), 11.0, 114.0, 15.0, false);
            q.bar(cv, 11.0, 130.0, wd - 22.0, 8.0, used);
            q.foot(cv, w.name());
        }
        W::Uptime => {
            q.icon(cv, w.icon(), 26.0, 28.0, 28.0);
            q.txt(cv, &uptime(a), 10.0, 100.0, 44.0, false);
            q.para(cv, l("Telefon açıldığından beri", "Since the phone started"), 11.0, 128.0, 14.0, 2);
        }
        W::Signal => {
            for (i, (n, v)) in [("Wi-Fi", a.phone.wifi), (l("Mobil", "Mobile"), a.phone.cell)].into_iter().enumerate() {
                let y = 30.0 + i as f32 * 70.0;
                q.txt(cv, n, 11.0, y, 16.0, true);
                for k in 0..4 {
                    let on = v.is_some_and(|v| v > k);
                    let (px, py) = q.p(12.0 + k as f32 * 24.0, y + 40.0 - (k + 1) as f32 * 7.0);
                    cv.rect(Rect::new(px, py, 18.0 * q.u, (k + 1) as f32 * 7.0 * q.u), q.ink.a(if on { 1.0 } else { 0.22 }));
                }
                if v.is_none() {
                    q.txt(cv, l("bağlı değil", "off"), 112.0, y + 38.0, 13.0, false);
                }
            }
        }
        W::Media => {
            let n = a.notifs.values().find(|n| n.media);
            let title = n.map_or(l("Müzik", "Music"), |n| n.title.as_str());
            q.txt(cv, title, 11.0, 34.0, 21.0, true);
            q.txt(cv, n.map_or(l("Oynat tuşu son oynatıcıyı açar", "Play resumes the last player"), |n| n.text.as_str()), 11.0, 58.0, 15.0, false);
            media_keys(q, cv, h - 84.0, 68.0);
        }
        W::Volume => {
            let (v, max) = a.device.volume;
            q.txt(cv, w.name(), 11.0, 26.0, 14.0, false);
            q.txt(cv, &percent(v as f32 * 100.0 / max.max(1) as f32), 9.0, 80.0, 46.0, false);
            q.bar(cv, 11.0, 98.0, wd - 22.0, 8.0, v as f32 / max.max(1) as f32);
            q.key(cv, 10.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 1, ic::VOLUME_DOWN, "");
            q.key(cv, wd / 2.0 + 4.0, h - 58.0, wd / 2.0 - 14.0, 48.0, 2, ic::VOLUME_UP, "");
        }
        W::Quick => quick_keys(q, cv, if wd > 250.0 { 2 } else { 3 }, 10.0, h - 20.0),
        W::Inbox => {
            let mut v: Vec<(&String, &crate::app::Notif)> = a.notifs.iter().filter(|n| !n.1.title.is_empty()).collect();
            v.sort_by_key(|n| (std::cmp::Reverse(n.1.when), n.0.clone()));
            q.txt(cv, w.name(), 11.0, 28.0, 17.0, true);
            if !a.notif_access {
                q.para(cv, l("Bildirim erişimi kapalı. Açmak için dokunun.", "Notification access is off. Tap to turn it on."), 11.0, 60.0, 16.0, 5);
            } else if v.is_empty() {
                q.para(cv, l("Yeni bildirim yok.", "Nothing new."), 11.0, 60.0, 16.0, 2);
            }
            let step = 48.0;
            for (i, (_, n)) in v.iter().take(((h - 44.0) / step) as usize).enumerate() {
                let y = 58.0 + i as f32 * step;
                q.txt(cv, &n.title, 11.0, y, 15.5, true);
                q.txt(cv, &n.text, 11.0, y + 19.0, 14.5, false);
            }
        }
        W::Photo => photo(q, cv),
        W::Contact => {
            if t.data.is_empty() {
                return empty(q, cv, w, l("Dokunup kişi seçin", "Tap to pick a contact"));
            }
            let init: String = t.name.split_whitespace().take(2).filter_map(|x| x.chars().next()).map(tr::upper).collect();
            let (px, py) = q.p(cx, 74.0);
            cv.disc(px, py, 46.0 * q.u, q.ink.a(0.22));
            q.mid(cv, &init, cx, 88.0, 40.0, false, 90.0);
            q.mid(cv, &t.name, cx, h - 30.0, 17.0, true, wd - 16.0);
            q.mid(cv, l("ara", "call"), cx, h - 11.0, 13.0, false, wd - 16.0);
        }
        W::Title => {
            q.para(cv, if t.name.is_empty() { l("Başlık", "Title") } else { &t.name }, 12.0, 54.0, 40.0, 3);
        }
        W::Google => google(q, cv, 58.0),
        W::Search => empty(q, cv, w, l("Uygulama ara", "Search apps")),
        W::Link => {
            let host = t.data.trim_start_matches("https://").trim_start_matches("http://");
            if host.is_empty() {
                return empty(q, cv, w, l("Dokunup adres yazın", "Tap to enter an address"));
            }
            q.icon(cv, ic::PUBLIC, cx, 74.0, 70.0);
            q.mid(cv, if t.name.is_empty() { host } else { &t.name }, cx, h - 18.0, 16.0, false, wd - 16.0);
        }
        W::Top | W::Recent | W::Fresh | W::AiSmart => {
            q.txt(cv, w.name(), 11.0, 24.0, 14.0, false);
            let cols = if wd > 250.0 { 4 } else { 2 };
            apps(q, cv, w, cols, ((h - 34.0) / 74.0).round().max(1.0) as usize);
        }
        W::Dice => pips(q, cv),
        W::Coin => {
            let (px, py) = q.p(cx, 80.0);
            cv.disc(px, py, 56.0 * q.u, q.ink.a(0.2));
            cv.ring(px, py, 56.0 * q.u, 3.0 * q.u, q.ink);
            q.mid(cv, &brief(a, w, t).2, cx, 90.0, 28.0, false, 100.0);
            q.foot(cv, l("Atmak için dokunun", "Tap to flip"));
        }
        W::Decide => {
            let s = match d.first() {
                None => l("Sorunu düşün, dokun", "Think of a question, tap"),
                Some(0) => l("Evet", "Yes"),
                Some(1) => l("Hayır", "No"),
                Some(2) => l("Biraz bekle", "Wait a bit"),
                Some(3) => l("Kesinlikle", "Definitely"),
                Some(4) => l("Pek sanmam", "I doubt it"),
                _ => l("Bir daha sor", "Ask again"),
            };
            q.icon(cv, w.icon(), 26.0, 28.0, 28.0);
            q.para(cv, s, 11.0, 88.0, if d.is_empty() { 22.0 } else { 34.0 }, 3);
        }
        W::Noughts => {
            let b = board(&t.data);
            let z = (h - 16.0).min(wd - 16.0) / 3.0;
            let (x0, y0) = (cx - z * 1.5, 8.0);
            for i in 1..3 {
                let (p, s) = (i as f32 * z, 3.0 * z);
                cv.line(q.p(x0 + p, y0 + 4.0), q.p(x0 + p, y0 + s - 4.0), 1.8 * q.u, q.ink.a(0.6));
                cv.line(q.p(x0 + 4.0, y0 + p), q.p(x0 + s - 4.0, y0 + p), 1.8 * q.u, q.ink.a(0.6));
            }
            for (i, m) in b.iter().enumerate() {
                let (mx, my) = (x0 + (i % 3) as f32 * z + z / 2.0, y0 + (i / 3) as f32 * z + z / 2.0);
                let k = z * 0.26;
                match m {
                    b'x' => {
                        cv.line(q.p(mx - k, my - k), q.p(mx + k, my + k), 5.0 * q.u, q.ink);
                        cv.line(q.p(mx + k, my - k), q.p(mx - k, my + k), 5.0 * q.u, q.ink);
                    }
                    b'o' => {
                        let (px, py) = q.p(mx, my);
                        cv.ring(px, py, k * 1.15 * q.u, 5.0 * q.u, q.ink);
                    }
                    _ => {}
                }
                q.zone(cv, mx - z / 2.0, my - z / 2.0, z, z, 1 + i as u8);
            }
            if let Some(x) = winner(&b) {
                let s = match x {
                    b'x' => l("Kazandın!", "You win!"),
                    b'o' => l("Telefon kazandı", "Phone wins"),
                    _ => l("Berabere", "Draw"),
                };
                cv.rect(q.r, Color(0, 0, 0, 170));
                let (px, py) = q.p(cx, cy);
                let tw = cv.measure(s, Light, 26.0 * q.u);
                cv.text(s, px - tw / 2.0, py + 8.0 * q.u, Light, 26.0 * q.u, WHITE);
                q.zone(cv, 0.0, 0.0, wd, h, 20);
            }
        }
        W::Reflex => {
            let wait = t.data.strip_prefix("r,").and_then(|x| x.parse::<i64>().ok());
            match wait {
                Some(x) if now >= x => {
                    cv.rect(q.r, WHITE);
                    let (px, py) = q.p(cx, cy);
                    let s = l("ŞİMDİ!", "NOW!");
                    let tw = cv.measure(s, Bold, 36.0 * q.u);
                    cv.text(s, px - tw / 2.0, py + 12.0 * q.u, Bold, 36.0 * q.u, Color::hex(0x111111));
                }
                Some(_) => {
                    q.mid(cv, l("Bekle...", "Wait..."), cx, cy + 8.0, 28.0, false, wd);
                }
                None => {
                    q.icon(cv, w.icon(), 26.0, 28.0, 28.0);
                    match t.data.strip_prefix("b,") {
                        Some("0") => q.txt(cv, l("Erken bastın", "Too early"), 11.0, 92.0, 24.0, false),
                        Some(x) => q.txt(cv, &format!("{x} ms"), 10.0, 96.0, 42.0, false),
                        None => q.txt(cv, w.name(), 11.0, 92.0, 24.0, false),
                    };
                    q.para(cv, l("Dokun, beyaz olunca yeniden dokun", "Tap, then tap again when it turns white"), 11.0, 124.0, 14.0, 3);
                }
            }
        }
        W::Breath => {
            let from = t.data.strip_prefix("r,").and_then(|x| x.parse::<i64>().ok());
            let s = from.map_or(0.0, |x| ((now - x) as f32 / 1000.0).rem_euclid(12.0));
            // 4 sn al, 2 sn tut, 6 sn ver
            let (k, word) = match s {
                _ if from.is_none() => (0.45, l("Başlamak için dokun", "Tap to start")),
                s if s < 4.0 => (s / 4.0, l("Nefes al", "Breathe in")),
                s if s < 6.0 => (1.0, l("Tut", "Hold")),
                s => (1.0 - (s - 6.0) / 6.0, l("Nefes ver", "Breathe out")),
            };
            let k = k * k * (3.0 - 2.0 * k);
            let (px, py) = q.p(cx, cy - 10.0);
            for i in 0..3 {
                cv.disc(px, py, (24.0 + k * 40.0) * (1.0 - i as f32 * 0.24) * q.u, q.ink.a(0.18 + i as f32 * 0.1));
            }
            q.mid(cv, word, cx, h - 12.0, 15.0, false, wd - 12.0);
        }
        W::Word => {
            let (_, a1, a2) = brief(a, w, t);
            q.txt(cv, w.name(), 11.0, 26.0, 14.0, false);
            q.para(cv, &a1, 10.0, 86.0, 30.0, 2);
            q.txt(cv, &a2, 11.0, h - 34.0, 18.0, true);
            q.foot(cv, l("İngilizce - Türkçe", "Turkish - English"));
        }
        W::Tint => {
            let k = a.cfg.accent.min(ACCENTS.len() - 1);
            let n = 5;
            let z = (wd - 20.0) / n as f32;
            for i in 0..20.min(n * ((h - 50.0) / z).max(1.0) as usize) {
                let (px, py) = q.p(10.0 + (i % n) as f32 * z, 10.0 + (i / n) as f32 * z);
                cv.rect(Rect::new(px, py, (z - 5.0) * q.u, (z - 5.0) * q.u), Color::hex(ACCENTS[i].1));
            }
            q.foot(cv, l(ACCENTS[k].0, ACCENTS_EN[k]));
        }
        W::ClockWeather | W::Panorama | W::FlipClock | W::StackClock | W::PhotoClock | W::DayLine | W::YearDots | W::TempCurve | W::RainBars | W::AirQ | W::BatteryGraph | W::Hub | W::Rhythm | W::Gold | W::OnThisDay | W::Trend => stats::full(q, cv, w),
        W::Prayer | W::PrayerLeft | W::Special | W::Games | W::Deals | W::Coins | W::Tube | W::Quake | W::Headline | W::Proverb => info::full(q, cv, w),
        W::Bubbles | W::Rain | W::Snow | W::Fish => scene(q, cv, w),
        W::Eco => {
            let on = a.saving();
            if on {
                let (px, py) = q.p(cx, 78.0);
                cv.disc(px, py, 50.0 * q.u, q.ink.a(0.2));
            }
            q.icon(cv, w.icon(), cx, 78.0, if on { 66.0 } else { 78.0 });
            q.foot(cv, if on { l("Tasarruf açık", "Saver on") } else { l("Tasarruf kapalı", "Saver off") });
        }
        W::Torch => {
            q.icon(cv, w.icon(), cx, 78.0, 84.0);
            q.foot(cv, if a.device.torch { l("Açık", "On") } else { l("Kapalı", "Off") });
        }
    }
}

/// Haftanın günleri; `k` şerit boyuna göre küçültme oranıdır.
fn week(q: &Q, cv: &mut Canvas, k: f32) {
    let t = q.a.today();
    let first = t - (wx::weekday(t) as i64 + if tr::english() { 0 } else { 6 }) % 7;
    let (cw, top) = (q.w / 7.0, (q.h - 184.0 * k) / 2.0);
    for i in 0..7 {
        let (d, x) = (first + i, (i as f32 + 0.5) * cw);
        if d == t {
            let (px, py) = q.p(x - cw * 0.44, top + 16.0 * k);
            cv.rect(Rect::new(px, py, cw * 0.88 * q.u, 152.0 * k * q.u), q.ink.a(0.28));
        }
        let name = tr::day_short(wx::weekday(d));
        q.mid(cv, name, x, top + 66.0 * k, 30.0 * k, d == t, cw);
        q.mid(cv, &wx::civil(d).2.to_string(), x, top + 136.0 * k, 58.0 * k, false, cw);
    }
    if k < 0.99 {
        q.txt(cv, tr::month(wx::civil(t).1 - 1), 11.0, 28.0, 17.0, true);
    }
}

/// Yapay zekâ kutularının ışıltılı şeridi
fn shimmer(q: &Q, cv: &mut Canvas) {
    let t = q.drift() * 0.6;
    let r = Rect::new(q.r.x, q.r.y + q.r.h - 5.0 * q.u, q.r.w, 5.0 * q.u);
    cv.mesh(r, 12, 1, |x, _| Color::hsl((0.55 + 0.35 * (x * 3.0 + t).sin()).rem_euclid(1.0), 0.75, 0.62));
}

fn ai(q: &Q, cv: &mut Canvas, w: W) {
    let (a, wd, h) = (q.a, q.w, q.h);
    q.icon(cv, w.icon(), 24.0, 25.0, 22.0);
    q.txt(cv, w.name(), 42.0, 30.0, 14.5, true);
    let lines = |z: f32, top: f32, foot: f32| ((h - top - foot) / (z * 1.28)).max(1.0) as usize;
    let z = if h > 300.0 { 19.0 } else { 16.5 };
    match w {
        W::AiBrief => {
            let s = talk(&q.t.data).filter(|_| a.ai_key().is_some()).map_or_else(|| a.brief_text(), |x| x.1.to_string());
            q.para(cv, &s, 12.0, 58.0, z, lines(z, 46.0, 12.0));
        }
        W::AiIdea => {
            q.para(cv, &idea(a, q.t), 12.0, 60.0, if wd > 250.0 { 20.0 } else { 17.0 }, lines(17.0, 46.0, 12.0));
        }
        W::AiHelper => {
            q.icon(cv, w.icon(), wd / 2.0, h * 0.52, h.min(wd) * 0.42);
            q.foot(cv, a.service().map_or(l("Dokunup asistan seç", "Tap to pick one"), |x| x.1.name));
        }
        _ => {
            let bar = 40.0;
            match talk(&q.t.data) {
                Some((ask, ans)) => {
                    q.txt(cv, ask, 12.0, 54.0, 14.0, false);
                    q.para(cv, ans, 12.0, 76.0, z, lines(z, 62.0, bar + 14.0));
                }
                None => {
                    let s = if w == W::AiTranslate {
                        l("Türkçe yazarsan İngilizceye, başka dil yazarsan Türkçeye çevirir.", "Turkish text becomes English, anything else becomes Turkish.")
                    } else {
                        l("Aklına takılanı yaz; yanıt burada kalsın.", "Type what is on your mind; the answer stays here.")
                    };
                    q.para(cv, s, 12.0, 60.0, z, lines(z, 46.0, bar + 14.0));
                }
            }
            q.key(cv, 10.0, h - bar - 12.0, wd - 20.0, bar, 1, w.icon(), if w == W::AiTranslate { l("Metin yaz", "Type text") } else { l("Soru yaz", "Ask") });
        }
    }
    shimmer(q, cv);
}

fn empty(q: &Q, cv: &mut Canvas, w: W, s: &str) {
    q.icon(cv, w.icon(), 30.0, 34.0, 38.0);
    q.para(cv, s, 11.0, 84.0, 20.0, 3);
    q.foot(cv, w.name());
}

pub fn board(d: &str) -> Vec<u8> {
    if d.len() == 9 && d.bytes().all(|c| matches!(c, b'x' | b'o' | b'-')) { d.bytes().collect() } else { vec![b'-'; 9] }
}

fn media_keys(q: &Q, cv: &mut Canvas, y: f32, h: f32) {
    let k = (q.w - 32.0) / 3.0;
    for (i, icon) in [ic::SKIP_PREVIOUS, ic::PLAY_ARROW, ic::SKIP_NEXT].into_iter().enumerate() {
        q.key(cv, 10.0 + i as f32 * (k + 6.0), y, k, h, 1 + i as u8, icon, "");
    }
}

fn quick_keys(q: &Q, cv: &mut Canvas, rows: usize, y: f32, h: f32) {
    let v = [
        (ic::WIFI, "Wi-Fi"), (ic::BLUETOOTH, "Bluetooth"), (ic::SIGNAL_CELLULAR_ALT, l("Veri", "Data")), (ic::BRUSH, l("Ekran", "Display")),
        (ic::VOLUME_UP, l("Ses", "Sound")), (ic::BATTERY_FULL, l("Pil", "Battery")),
    ];
    let cols = v.len().div_ceil(rows);
    let (kw, kh) = ((q.w - 14.0) / cols as f32, h / rows as f32);
    for (i, (icon, name)) in v.into_iter().enumerate() {
        let (x, yy) = (10.0 + (i % cols) as f32 * kw, y + (i / cols) as f32 * kh);
        q.key(cv, x, yy, kw - 6.0, kh - 6.0, 1 + i as u8, icon, "");
        if rows == 2 {
            q.mid(cv, name, x + kw / 2.0 - 3.0, yy + kh - 14.0, 12.0, false, kw - 10.0);
        }
    }
}

fn apps(q: &Q, cv: &mut Canvas, w: W, cols: usize, rows: usize) {
    let ids = if w == W::AiSmart { q.a.smart(cols * rows) } else { q.a.picks(w, cols * rows) };
    let top = if q.t.size.1 == 1 { 0.0 } else { 32.0 };
    let (cw, ch) = ((q.w - 12.0) / cols as f32, (q.h - top - 4.0) / rows as f32);
    if ids.is_empty() {
        q.para(cv, l("Uygulama açtıkça burada görünür.", "Apps appear here as you open them."), 11.0, top + 40.0, 16.0, 3);
    }
    for (i, id) in ids.iter().enumerate() {
        let (x, y) = (6.0 + (i % cols) as f32 * cw, top + (i / cols) as f32 * ch);
        let named = ch > 60.0 && q.t.size.1 > 1;
        let z = (cw.min(ch) * if named { 0.68 } else { 0.8 }).min(if named { ch - 22.0 } else { ch }).max(30.0) * q.u;
        let (px, py) = q.p(x + cw / 2.0, y + ch / 2.0 - if named { 9.0 } else { 0.0 });
        crate::pages::app_plate(q.a, cv, &q.a.theme(), id, Rect::new(px - z / 2.0, py - z / 2.0, z, z));
        if named {
            q.mid(cv, q.a.label(id), x + cw / 2.0, y + ch - 5.0, 12.0, false, cw - 6.0);
        }
        q.zone(cv, x, y, cw, ch, 1 + i as u8);
    }
}

fn hands(q: &Q, cv: &mut Canvas, x: f32, y: f32, r: f32) {
    let c = &q.a.clock;
    let at = |t: f32, k: f32| {
        let a = (t - 0.25) * TAU;
        q.p(x + a.cos() * r * k, y + a.sin() * r * k)
    };
    for i in 0..12 {
        let t = i as f32 / 12.0;
        cv.line(at(t, if i % 3 == 0 { 0.82 } else { 0.9 }), at(t, 1.0), if i % 3 == 0 { 3.0 } else { 1.6 } * q.u, q.ink.a(0.8));
    }
    let (s, m) = (c.sec as f32, c.min as f32 + c.sec as f32 / 60.0);
    let hour = (c.hour % 12) as f32 + m / 60.0;
    cv.line(at(hour / 12.0 + 0.5, 0.1), at(hour / 12.0, 0.52), 6.0 * q.u, q.ink);
    cv.line(at(m / 60.0 + 0.5, 0.1), at(m / 60.0, 0.78), 4.0 * q.u, q.ink);
    if !q.a.saving() {
        cv.line(at(s / 60.0 + 0.5, 0.16), at(s / 60.0, 0.86), 1.6 * q.u, Color::hex(0xffb13d));
    }
    let p = q.p(x, y);
    cv.disc(p.0, p.1, 5.0 * q.u, q.ink);
}

fn globe(q: &Q, cv: &mut Canvas, x: f32, y: f32, r: f32) {
    let p = moon(q.a.clock.epoch_ms);
    let (cx, cy) = q.p(x, y);
    let r = r * q.u;
    cv.disc(cx, cy, r, Color::hex(0x2a2f38));
    // Aydınlık kısım yatay dilimlerle çizilir: bir kenar daire, diğeri elips yayı
    let k = (p * TAU).cos();
    let n = 28;
    let edge = |i: usize| {
        let v = (i as f32 / n as f32 * 2.0 - 1.0) * 0.9999;
        let half = (1.0 - v * v).sqrt() * r;
        let (a, b) = if p < 0.5 { (half * k, half) } else { (-half, -half * k) };
        (cx + a, cx + b, cy + v * r)
    };
    for i in 0..n {
        let ((a0, b0, y0), (a1, b1, y1)) = (edge(i), edge(i + 1));
        cv.poly(&[(a0, y0), (b0, y0), (b1, y1), (a1, y1)], Color::hex(0xf2edda));
    }
    for (dx, dy, k) in [(-0.3, -0.25, 0.16), (0.25, 0.3, 0.12), (0.3, -0.35, 0.09), (-0.2, 0.4, 0.08)] {
        cv.disc(cx + dx * r, cy + dy * r, k * r, Color(90, 90, 100, 46));
    }
}

fn pips(q: &Q, cv: &mut Canvas) {
    let n = numbers(&q.t.data).first().copied().unwrap_or(5);
    let z = q.w.min(q.h) * 0.66;
    let (x, y) = (q.w / 2.0 - z / 2.0, q.h / 2.0 - z / 2.0);
    let (px, py) = q.p(x, y);
    cv.tile(Rect::new(px, py, z * q.u, z * q.u), z * 0.2 * q.u, WHITE, None);
    let spots: &[(f32, f32)] = match n {
        1 => &[(0.5, 0.5)],
        2 => &[(0.27, 0.27), (0.73, 0.73)],
        3 => &[(0.25, 0.25), (0.5, 0.5), (0.75, 0.75)],
        4 => &[(0.27, 0.27), (0.73, 0.27), (0.27, 0.73), (0.73, 0.73)],
        5 => &[(0.27, 0.27), (0.73, 0.27), (0.5, 0.5), (0.27, 0.73), (0.73, 0.73)],
        _ => &[(0.27, 0.23), (0.73, 0.23), (0.27, 0.5), (0.73, 0.5), (0.27, 0.77), (0.73, 0.77)],
    };
    for (a, b) in spots {
        let (dx, dy) = q.p(x + a * z, y + b * z);
        cv.disc(dx, dy, z * 0.085 * q.u, Color::hex(0x222222));
    }
}

fn photo(q: &Q, cv: &mut Canvas) {
    let a = q.a;
    if a.photos.is_empty() {
        return if q.t.size.class() == Size::Small { q.icon(cv, ic::IMAGE, 92.0, 92.0, 84.0) } else { empty(q, cv, W::Photo, l("Dokunup fotoğraf seçin", "Tap to choose photos")) };
    }
    let i = (q.t.uid as usize + (a.now / 20.0) as usize) % a.photos.len();
    let (w, h) = a.photos[i];
    let zoom = 1.08 + 0.06 * (q.drift() * 0.3).sin();
    let k = (q.r.w / w).max(q.r.h / h) * zoom;
    let (dx, dy) = ((1.0 - q.r.w / (w * k)) / 2.0, (1.0 - q.r.h / (h * k)) / 2.0);
    let cut = if q.t.size.class() == Size::Small { 9.0 } else { 14.0 } * a.s;
    cv.tile(q.r, cut, WHITE, Some((Tex::Photo(i as u8), [dx, dy, 1.0 - dx, 1.0 - dy])));
}

fn rnd(i: u32, k: u32) -> f32 {
    let mut z = i.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b) ^ 0x5bd1;
    z = (z ^ z >> 15).wrapping_mul(0x2c1b_3c6d);
    z = (z ^ z >> 12).wrapping_mul(0x297a_2d39);
    ((z ^ z >> 15) % 10_000) as f32 / 10_000.0
}

fn drops(q: &Q, cv: &mut Canvas, n: u32, snow: bool, alpha: f32) {
    let t = q.drift();
    for i in 0..n {
        let (x, y, d) = (rnd(i, 1), rnd(i, 2), 0.5 + rnd(i, 3) * 0.5);
        if snow {
            let y = (y + t * 0.07 * d).fract();
            let x = (x + (t * 0.5 + i as f32).sin() * 0.03).rem_euclid(1.0);
            let r = (1.0 + 2.2 * d) * q.u;
            let (px, py) = (q.r.x + x * q.r.w, q.r.y + y * q.r.h);
            cv.poly(&[(px, py - r), (px + r, py), (px, py + r), (px - r, py)], WHITE.a(alpha * d));
        } else {
            let y = (y + t * 0.75 * d).fract();
            let (px, py) = (q.r.x + x * q.r.w, q.r.y + y * q.r.h);
            cv.line((px, py), (px - 2.0 * q.u, py + (8.0 + 8.0 * d) * q.u), 1.3 * q.u, WHITE.a(alpha * d));
        }
    }
}

/// Bulut rengi: saydam değil, kutucuğun rengine beyaz karıştırılır ki üst üste binen yuvarlaklar belli olmasın.
fn haze(q: &Q, k: f32) -> Color {
    let base = q.t.color.and_then(|c| ACCENTS.get(c)).map_or(q.a.acc, |c| Color::hex(c.1));
    base.mix(WHITE, k)
}

fn puff(cv: &mut Canvas, x: f32, y: f32, r: f32, c: Color) {
    for (dx, dy, k) in [(-0.9, 0.15, 0.62), (0.0, -0.2, 0.9), (0.95, 0.1, 0.7), (0.45, 0.3, 0.6), (-0.4, 0.3, 0.6)] {
        cv.disc(x + dx * r, y + dy * r, r * k, c);
    }
}

fn scene(q: &Q, cv: &mut Canvas, w: W) {
    let t = q.drift();
    cv.clip(q.r);
    match w {
        W::Rain => {
            for i in 0..3 {
                puff(cv, q.r.x + q.r.w * (0.2 + 0.32 * i as f32), q.r.y + 16.0 * q.u, 26.0 * q.u, haze(q, 0.22));
            }
            drops(q, cv, 34, false, 0.7);
        }
        W::Snow => {
            drops(q, cv, 46, true, 0.95);
            cv.rect(Rect::new(q.r.x, q.r.y + q.r.h - 12.0 * q.u, q.r.w, 12.0 * q.u), WHITE.a(0.75));
        }
        W::Bubbles => {
            for i in 0..14 {
                let (x, y, d) = (rnd(i, 4), rnd(i, 5), 0.3 + rnd(i, 6) * 0.7);
                let y = 1.1 - (y + t * 0.05 * d).fract() * 1.25;
                let x = x + (t * 0.6 + i as f32 * 2.0).sin() * 0.03;
                let r = (7.0 + 20.0 * d) * q.u;
                let (px, py) = (q.r.x + x * q.r.w, q.r.y + y * q.r.h);
                cv.disc(px, py, r, WHITE.a(0.14));
                cv.ring(px, py, r, 1.3 * q.u, WHITE.a(0.5));
                cv.disc(px - r * 0.35, py - r * 0.35, r * 0.16, WHITE.a(0.8));
            }
        }
        _ => {
            for i in 0..5 {
                let x = q.r.x + q.r.w * (0.1 + 0.2 * i as f32);
                for k in 0..5 {
                    let y0 = q.r.y + q.r.h - k as f32 * 12.0 * q.u;
                    let sway = |k: f32| (t * 1.1 + i as f32 + k * 0.6).sin() * k * 1.6 * q.u;
                    cv.line((x + sway(k as f32), y0), (x + sway(k as f32 + 1.0), y0 - 12.0 * q.u), 4.0 * q.u, Color(120, 230, 170, 120));
                }
            }
            let n = if q.w > 250.0 { 6 } else { 3 };
            for i in 0..n {
                let (dir, sp, y, z) = (if i % 2 == 0 { 1.0 } else { -1.0 }, 0.04 + rnd(i, 7) * 0.05, 0.15 + 0.62 * rnd(i, 8), 0.7 + rnd(i, 9) * 0.7);
                let f = (rnd(i, 10) + t * sp).fract() * 1.3 - 0.15;
                let x = q.r.x + if dir > 0.0 { f } else { 1.0 - f } * q.r.w;
                let y = q.r.y + y * q.r.h + (t * 1.4 + i as f32).sin() * 4.0 * q.u;
                let r = 11.0 * z * q.u;
                let col = Color::hsl(0.02 + 0.13 * i as f32, 0.85, 0.62);
                let wag = (t * 7.0 + i as f32).sin() * r * 0.3;
                cv.poly(&[(x - dir * r * 0.9, y), (x - dir * r * 2.0, y - r * 0.75 + wag), (x - dir * r * 2.0, y + r * 0.75 + wag)], col);
                let body: Vec<(f32, f32)> = (0..18).map(|k| k as f32 / 18.0 * TAU).map(|a| (x + a.cos() * r * 1.35, y + a.sin() * r * 0.8)).collect();
                cv.poly(&body, col);
                cv.disc(x + dir * r * 0.75, y - r * 0.15, r * 0.17, Color::hex(0x101418));
            }
            for i in 0..8 {
                let y = 1.0 - (rnd(i, 11) + t * 0.12).fract();
                cv.ring(q.r.x + rnd(i, 12) * q.r.w, q.r.y + y * q.r.h, 3.2 * q.u, 1.0 * q.u, WHITE.a(0.55));
            }
        }
    }
}

/// Havaya göre canlanan arka plan
fn sky(q: &Q, cv: &mut Canvas, x: &wx::Weather) {
    let t = q.drift();
    let k = wx::sky(x.code);
    cv.save();
    cv.clip(q.r);
    let (sx, sy) = (q.r.x + q.r.w - 46.0 * q.u, q.r.y + 44.0 * q.u);
    if matches!(k, Sky::Clear | Sky::Partly) {
        if x.day {
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU + t * 0.12;
                let (a0, a1) = (34.0 * q.u, (46.0 + 5.0 * (t * 1.3 + i as f32).sin()) * q.u);
                cv.line((sx + a.cos() * a0, sy + a.sin() * a0), (sx + a.cos() * a1, sy + a.sin() * a1), 3.0 * q.u, Color(255, 214, 90, 230));
            }
            cv.disc(sx, sy, 27.0 * q.u, Color::hex(0xffcf4a));
        } else {
            for i in 0..14 {
                let b = 0.4 + 0.5 * (t * 1.2 + i as f32 * 2.1).sin().abs();
                cv.disc(q.r.x + rnd(i, 21) * q.r.w, q.r.y + rnd(i, 22) * q.r.h * 0.6, 1.4 * q.u, WHITE.a(b));
            }
            cv.disc(sx, sy, 25.0 * q.u, Color::hex(0xf2edda));
        }
    }
    let clouds = match k {
        Sky::Clear => 0,
        Sky::Partly => 1,
        _ => 3,
    };
    for i in 0..clouds {
        // Bulutlar sıcaklık yazısının üstüne gelmesin diye sağ yarıda dolaşır.
        let f = 0.52 + (0.62 - i as f32 * 0.24 + t * 0.012 * (1.0 + i as f32 * 0.4)).rem_euclid(0.72);
        let grey = if k == Sky::Storm { haze(q, 0.1).mix(Color::hex(0x7c8494), 0.6) } else { haze(q, 0.24 + 0.05 * i as f32) };
        puff(cv, q.r.x + f * q.r.w, q.r.y + (34.0 + 16.0 * (i % 2) as f32) * q.u, 24.0 * q.u, grey);
    }
    match k {
        Sky::Rain => drops(q, cv, 26, false, 0.55),
        Sky::Snow => drops(q, cv, 30, true, 0.85),
        Sky::Storm => {
            drops(q, cv, 30, false, 0.6);
            if (t * 0.7).fract() < 0.06 {
                cv.rect(q.r, WHITE.a(0.35));
            }
        }
        Sky::Fog => {
            for i in 0..4 {
                let dx = (t * 0.4 + i as f32 * 1.7).sin() * 14.0 * q.u;
                cv.rect(Rect::new(q.r.x + dx + 8.0 * q.u, q.r.y + (30.0 + 22.0 * i as f32) * q.u, q.r.w - 16.0 * q.u, 7.0 * q.u), WHITE.a(0.16));
            }
        }
        _ => {}
    }
    cv.restore();
}

fn forecast(q: &Q, cv: &mut Canvas, w: W, x: &wx::Weather) {
    let (a, wd, h) = (q.a, q.w, q.h);
    let city = a.city.as_ref().map_or("", |c| c.0.split(',').next().unwrap_or(""));
    match w {
        W::Now => {
            sky(q, cv, x);
            q.txt(cv, &deg(a, x.temp), 9.0, 66.0, 62.0, false);
            let y = if q.t.size.class() == Size::Medium { h - 50.0 } else { 94.0 };
            q.txt(cv, wx::describe(x.code), 11.0, y, 17.0, true);
            let hi = x.days.first().map(|d| format!("↑{} · ↓{}", deg(a, d.2), deg(a, d.3)).replace('↑', l("en çok ", "high ")).replace('↓', l("en az ", "low ")));
            if q.t.size.class() != Size::Medium {
                q.txt(cv, &format!("{} {}", l("Hissedilen", "Feels like"), deg(a, x.feels)), 11.0, y + 22.0, 15.0, false);
                if let Some(s) = hi {
                    q.txt(cv, &s, 11.0, y + 42.0, 15.0, false);
                }
            }
            if q.t.size.class() == Size::Large {
                hours(q, cv, x, h - 118.0, 6);
            }
            q.foot(cv, city);
        }
        W::Hours => {
            q.txt(cv, &format!("{city} · {}", deg(a, x.temp)), 11.0, 28.0, 17.0, true);
            let n = if wd > 250.0 { 7 } else { 4 };
            // Sıcaklık eğrisi
            let v: Vec<f32> = x.hours.iter().take(n).map(|h| h.1).collect();
            let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |r, t| (r.0.min(*t), r.1.max(*t)));
            let cw = (wd - 16.0) / n as f32;
            let at = |i: usize| q.p(8.0 + (i as f32 + 0.5) * cw, 74.0 - (v[i] - lo) / (hi - lo).max(1.0) * 26.0);
            for i in 1..v.len() {
                cv.line(at(i - 1), at(i), 2.4 * q.u, q.ink.a(0.75));
            }
            hours(q, cv, x, h - 100.0, n);
        }
        W::Days => {
            q.txt(cv, city, 11.0, 28.0, 18.0, true);
            let n = ((h - 40.0) / 34.0).min(7.0) as usize;
            let step = (h - 44.0) / n as f32;
            let (lo, hi) = x.days.iter().fold((f32::MAX, f32::MIN), |r, d| (r.0.min(d.3), r.1.max(d.2)));
            for (i, d) in x.days.iter().take(n).enumerate() {
                let y = 40.0 + (i as f32 + 0.5) * step;
                let name = if d.0 == a.today() { l("Bugün", "Today") } else { tr::day(wx::weekday(d.0)) };
                let name = if wd > 250.0 { name } else { tr::day_short(wx::weekday(d.0)) };
                q.txt(cv, name, 11.0, y + 6.0, 16.0, i == 0);
                let bx = if wd > 250.0 { 152.0 } else { 84.0 };
                q.icon(cv, weather_icon(d.1, true), bx - 22.0, y, 24.0);
                q.right(cv, &deg(a, d.3), bx + 34.0, y + 6.0, 15.0, false);
                q.right(cv, &deg(a, d.2), wd - 10.0, y + 6.0, 15.0, true);
                let (x0, x1) = (bx + 42.0, wd - 48.0);
                if x1 - x0 > 20.0 {
                    let f = |t: f32| x0 + (t - lo) / (hi - lo).max(1.0) * (x1 - x0);
                    let (p, r) = (q.p(x0, y - 3.0), q.p(f(d.3), y - 3.0));
                    cv.rect(Rect::new(p.0, p.1, (x1 - x0) * q.u, 6.0 * q.u), q.ink.a(0.2));
                    cv.rect(Rect::new(r.0, r.1, ((f(d.2) - f(d.3)).max(4.0)) * q.u, 6.0 * q.u), q.ink);
                }
            }
        }
        W::Sun => {
            let now = a.clock.hour as f32 * 60.0 + a.clock.min as f32;
            let f = ((now - x.sunrise as f32) / (x.sunset as f32 - x.sunrise as f32).max(1.0)).clamp(0.0, 1.0);
            let (cx, cy, r) = (wd / 2.0, 108.0, 66.0f32.min(wd / 2.0 - 16.0));
            let (px, py) = q.p(cx, cy);
            cv.arc(px, py, r * q.u, 3.0 * q.u, -0.25, 0.25, q.ink.a(0.3));
            cv.arc(px, py, r * q.u, 3.0 * q.u, -0.25, -0.25 + 0.5 * f, q.ink);
            let an = std::f32::consts::PI * (1.0 + f);
            cv.disc(px + an.cos() * r * q.u, py + an.sin() * r * q.u, 9.0 * q.u, Color::hex(0xffcf4a));
            q.mid(cv, l("güneş", "sun"), cx, 98.0, 15.0, false, 80.0);
            q.txt(cv, &hm(a, x.sunrise), 11.0, h - 28.0, 18.0, true);
            q.right(cv, &hm(a, x.sunset), wd - 11.0, h - 28.0, 18.0, true);
            q.txt(cv, l("doğuş", "rise"), 11.0, h - 11.0, 13.0, false);
            q.right(cv, l("batış", "set"), wd - 11.0, h - 11.0, 13.0, false);
        }
        W::Air => {
            let uv = match x.uv {
                u if u < 3.0 => l("düşük", "low"),
                u if u < 6.0 => l("orta", "moderate"),
                _ => l("yüksek", "high"),
            };
            for (i, (icon, v, s)) in [
                (ic::AIR, format!("{:.0} {}", x.wind, l("km/sa", "km/h")), l("rüzgâr", "wind")),
                (ic::WATER_DROP, percent(x.humidity as f32), l("nem", "humidity")),
                (ic::WB_SUNNY, format!("{:.0}", x.uv), uv),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 34.0 + i as f32 * (h - 14.0) / 3.0;
                q.icon(cv, icon, 28.0, y, 30.0);
                q.txt(cv, &v, 54.0, y + 1.0, 21.0, false);
                q.txt(cv, if i == 2 { l("UV: ", "UV: ") } else { "" }, 54.0, y + 19.0, 13.0, false);
                q.txt(cv, s, if i == 2 { 78.0 } else { 54.0 }, y + 19.0, 13.0, false);
            }
        }
        _ => {
            let (s, rain) = advice(x);
            q.icon(cv, if rain { ic::UMBRELLA } else { weather_icon(x.code, x.day) }, 30.0, 34.0, 38.0);
            q.txt(cv, &deg(a, x.feels), 62.0, 46.0, 34.0, false);
            let n = q.para(cv, s, 11.0, 84.0, 19.0, 3);
            q.para(cv, if rain { l("Şemsiyeni al.", "Take an umbrella.") } else { l("Şemsiye gerekmez.", "No umbrella needed.") }, 11.0, 86.0 + n as f32 * 24.0, 15.0, 2);
        }
    }
}

fn hours(q: &Q, cv: &mut Canvas, x: &wx::Weather, y: f32, n: usize) {
    let cw = (q.w - 16.0) / n as f32;
    for (i, h) in x.hours.iter().take(n).enumerate() {
        let c = 8.0 + (i as f32 + 0.5) * cw;
        let day = (x.sunrise..x.sunset).contains(&(h.0 as u32 * 60));
        q.mid(cv, &deg(q.a, h.1), c, y + 16.0, 16.0, true, cw);
        q.icon(cv, weather_icon(h.2, day), c, y + 37.0, 25.0);
        q.mid(cv, &if h.3 >= 20 { percent(h.3 as f32) } else { String::new() }, c, y + 65.0, 11.5, false, cw);
        q.mid(cv, &if i == 0 { l("şimdi", "now").to_string() } else { format!("{:02}", h.0) }, c, y + 86.0, 13.5, false, cw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turkish_clock() {
        assert_eq!(words(9, 41), "ona yirmi var");
        assert_eq!(words(12, 30), "yarım");
        assert_eq!(words(3, 15), "üçü çeyrek geçiyor");
        assert_eq!(words(23, 58), "saat on iki");
        assert_eq!(words(0, 45), "bire çeyrek var");
    }
    #[test]
    fn noughts_never_loses_center_and_blocks() {
        let mut b = *b"xx-------";
        reply(&mut b);
        assert_eq!(b[2], b'o');
        assert_eq!(winner(b"xxx-oo---"), Some(b'x'));
        assert_eq!(winner(b"xoxxoxoxo"), Some(b'='));
        assert_eq!(winner(b"---------"), None);
    }
    #[test]
    fn unique_keys() {
        for (i, a) in W::ALL.iter().enumerate() {
            assert_eq!(W::parse(&format!("{PREFIX}{}", a.key())), Some(*a));
            assert!(W::ALL[i + 1..].iter().all(|b| b.key() != a.key()));
        }
        assert!(W::ALL.len() >= 55);
        assert_eq!(todos(&join(&[(true, "a 1"), (false, "0b")])).len(), 2);
    }
}
