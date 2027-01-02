//! Launcher'ın durumu ve davranışı. Çizim `view.rs` içindedir.
use crate::canvas::{Canvas, Color, Rect, Tex, TexOp};
use crate::grid::{self, Size, Tile, What};
use crate::kinds::{classify, package, role, Kind, KARO_ID};
use crate::settings::{Settings, ACCENTS};
use crate::tr;
use crate::weather::{Rates, Weather};
use crate::widgets::{self, W};
use std::collections::{HashMap, HashSet};

/// Başka uygulamaların widget kutucukları: "karo:h:<widget no>"
pub const HOST: &str = "karo:h:";
/// Düzenleme çubuğunun yüksekliği
pub const EDIT_BAR: f32 = 124.0;
pub const ICON: u32 = 192;
pub const CELL: u32 = 204;
pub const ICON_PAGE: u32 = 2048;
const PER_ROW: u32 = ICON_PAGE / CELL;
const PER_PAGE: u32 = PER_ROW * PER_ROW;

#[derive(Clone, Debug, PartialEq)]
pub struct AppInfo {
    pub id: String,
    pub label: String,
    pub system: bool,
    /// Kurulum zamanı (epoch ms); son 24 saatte kurulanlar "yeni" görünür.
    pub installed: i64,
    /// Android'in bildirdiği tür (0 oyun, 1 ses, 2 video, 3 resim, 4 sosyal, 5 haber, 6 harita, 7 üretkenlik), yoksa -1
    pub cat: i8,
}

pub struct IconImage {
    pub id: String,
    /// ICON x ICON, önceden alfa ile çarpılmış RGBA.
    pub rgba: Vec<u8>,
    pub mono: bool,
    pub full: bool,
    pub color: Option<[u8; 3]>,
    pub grad: Option<[[u8; 3]; 4]>,
    pub tone: [u8; 3],
}

/// Ağ isteği; `post` doluysa gövdeli istek
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Req {
    pub tag: u8,
    pub url: String,
    pub head: Vec<(String, String)>,
    pub post: Option<String>,
}

/// Telefonun ağ durumu
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetState {
    /// Bağlı bir ağ var
    pub up: bool,
    pub wifi: bool,
    /// Android bu ağda internetin çalıştığını doğruladı
    pub valid: bool,
    /// Android, WinKaroid'in ağını kapattığını bildirdi
    pub blocked: bool,
    pub saver: bool,
    /// Telefonda VPN açık
    pub vpn: bool,
}

/// Uygulamanın uzun basınca çıkan kısayolu
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub id: String,
    pub label: String,
}

/// Telefondaki bir uygulamanın sunduğu widget
#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    /// "paket/sınıf#profil"
    pub id: String,
    pub app: String,
    pub label: String,
    /// En küçük boyu, piksel
    pub w: i32,
    pub h: i32,
}

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notif {
    pub count: u32,
    pub title: String,
    pub text: String,
    pub when: i64,
    /// Müzik çalar bildirimi
    pub media: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
    /// 0 = Pazar
    pub wday: u8,
    pub day: u8,
    /// 0 = Ocak
    pub month: u8,
    pub epoch_ms: i64,
    /// Yerel saatin UTC'den farkı (sn)
    pub offset: i32,
}

/// Üst çubukta gösterilen telefon durumu
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Phone {
    pub battery: u8,
    pub charging: bool,
    /// 0..=4; `None`: bağlı değil / SIM yok
    pub wifi: Option<u8>,
    pub cell: Option<u8>,
    /// Android'in kendi pil tasarrufu
    pub saver: bool,
}

/// Uygulamanın WinKaroid'den açılma sayacı (yalnız telefonda tutulur)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub last: i64,
    pub day: (u8, u8),
    pub count: u32,
    pub total: u32,
}

/// Telefonun anlık bilgileri (hiçbiri izin gerektirmez)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// (boş, toplam) MB
    pub disk: (u64, u64),
    pub ram: (u64, u64),
    /// sn
    pub uptime: u64,
    pub volume: (u8, u8),
    /// Sıradaki alarm, epoch ms
    pub alarm: Option<i64>,
    pub torch: bool,
}

/// Ağ isteği türleri
pub const NET_WEATHER: u8 = 0;
pub const NET_RATES: u8 = 1;
pub const NET_CITY: u8 = 2;
/// Yedek hava servisi (MET Norway)
pub const NET_WEATHER2: u8 = 3;
pub const NET_AI: u8 = 4;
pub const NET_QUAKE: u8 = 5;
/// Haber kaynakları: NET_NEWS + sıra
pub const NET_NEWS: u8 = 32;

/// Dönen kutucuğun arka yüzü
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Back {
    Notif,
    Battery,
    Month,
    Usage,
    /// Büyük simgeli ikinci yüz
    Big,
    /// Widget'ın kardeş görünümü (ör. hava -> saatlik hava)
    Twin,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

pub enum Event {
    Probe(crate::power::Probe),
    /// Güncellemenin durumu
    Update(crate::update::Stage),
    Resize { w: f32, h: f32, density: f32, top: f32, bottom: f32 },
    Touch { kind: Touch, x: f32, y: f32, t: f64 },
    Back,
    Home,
    Pause,
    /// Ekran tamamen kapandı (başka uygulama öne geçti).
    Stop,
    Resume,
    Focus,
    Apps(Vec<AppInfo>),
    Icons(Vec<IconImage>),
    Notifs(HashMap<String, Notif>),
    Wall(Option<Image>),
    Photos(Vec<Image>),
    Calendar(Option<(String, String)>),
    IsDefault(bool),
    NotifAccess(bool),
    NotifLock(Option<u8>),
    Phone(Phone),
    Device(Device),
    Torch(bool),
    SystemEnglish(bool),
    Http { tag: u8, body: Result<String, String> },
    /// Haber resmi: (yer, adres, resim)
    NewsImage { slot: u8, url: String, image: Option<Image> },
    Net(NetState),
    /// Bağlantı sınamasının satırları: (adım, sorun)
    NetTest(Vec<(String, Option<String>)>),
    Shortcuts(String, Vec<Shortcut>),
    Providers(Vec<Provider>),
    /// Kullanıcı başka uygulamanın widget'ını ekledi
    Hosted { id: i32, provider: Provider },
    HostImage { id: i32, image: Option<Image> },
    Contact { uid: u32, name: String, number: String },
    /// Telefonun kendi klavyesinden gelen yazı
    Text(String),
    /// Panodaki yazı
    Paste(String),
    /// Android'de seçili varsayılan uygulamalar: (rol sırası, paket)
    Defaults(Vec<(usize, String)>),
    /// Mağaza uygulamasının web sayfasından haber
    Web(crate::mini::WebNews),
    /// Verilmiş izinler (perm::* bitleri)
    Perms(u32),
    /// Bulunulan ülke (iki harf)
    Country(String),
    /// Konum: (yer adı, enlem, boylam); 0: izin yok, 1: telefonun konumu kapalı
    Place(Result<(String, f64, f64), u8>),
    /// Alarm sesi seçildi: (adres, ad)
    Tone(String, String),
    /// Alarm çalıyor ya da sustu
    Ring(Option<crate::alarms::Ring>),
    /// Ekran kapandı: (PIN var, önde WinKaroid vardı)
    Lock(bool, bool),
    /// Android'in kilidi açıldı
    Unlocked,
    /// Kilit sayfası yeniden önde ama kilit açılmadı
    LockBack,
    /// Kilit ekranı resmi: (dosya adı, resim)
    LockWall(String, Option<Image>),
    /// Kilit ekranı için seçilen fotoğraf sayısı
    LockPicked(u32),
    /// Telefonda çalan parça
    Track(Option<crate::lock::Track>),
    /// Güncelleme bildirimine dokunuldu
    OpenUpdate,
    /// Başka uygulamadayken alt tuş: (ekrandaki yeri, basılı tutuldu)
    OverKey(u8, bool),
    /// Başka uygulamadayken üst çubuk: (aşağı çekildi, sağ yarı)
    OverTop(bool, bool),
    /// Ana ekran öne geldi, istenen iş
    Do(u8),
    /// Yayın: 0 durdu, 1 bağlanıyor, 2 çalıyor, 3 açılamadı
    Radio(u32),
    /// Mağaza uygulamasının istediği resim: (yer, resim kimliği)
    MiniImage { slot: u8, id: i64, image: Option<Image> },
    /// İki parmak: önceki ölçeğe oran
    Pinch(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Launch(String),
    Info(String),
    Uninstall(String),
    Save(&'static str, String),
    Web(crate::mini::WebCmd),
    Media(crate::mini::MediaCmd),
    /// İnternet yayınını çal: (satır satır adresler, istasyon adı); boş: durdur
    Radio(String, String),
    /// WinKaroid'in kendi alarmlarının listesi
    Alarms(String),
    /// Çalan alarmı kapat ya da ertele
    RingEnd(bool),
    PickTone(String),
    /// Kilit sayfası kalktı: Android'in kilidini aç ya da pencereyi kapat
    Unlock,
    /// Android'in kendi tuşu (erişilebilirlik hizmetiyle)
    Global(u8),
    /// Ana ekranı öne getir, sonra `gesture` işini yap
    Bring(u8),
    /// Çubuk hizmetinin izin sayfası
    AskKeys,
    AppInfo,
    /// Sesle arama
    Voice,
    /// Başka uygulamalarda gösterilecek çubuklar: (üst, alt)
    Over(bool, bool),
    /// Kilit ekranı açık mı; her değişiklikte Android katmanına bildirilir
    LockOn(bool),
    LockImage(String),
    LockDaily(String),
    LockPick,
    LockCamera,
    /// Çalan parçayı öğren
    Tracks,
    /// Yeni sürüm bildirimi: (sürüm, kısa not)
    UpdateNote(String, String),
    /// Android'den izin iste (perm::* bitleri)
    Perm(u32),
    Locate,
    /// Telefonun saat uygulamasına alarm ya da geri sayım kurar
    Alarm(crate::mini::Alarm),
    /// Yazıyı Android'in paylaşma penceresine verir
    ShareText(String),
    Http(Req),
    NewsImage { slot: u8, url: String },
    NetTest,
    /// Yeni sürümü indir ve kur (uygulamanın türüne uyanı)
    Update { full: Option<crate::update::File>, sade: Option<crate::update::File> },
    /// Veri tasarrufundan muaf tutma sayfası
    NetFree,
    Shortcuts(String),
    Shortcut(String, String),
    /// Kurulu widget'ları listele
    Providers,
    HostAdd(Provider),
    /// Verilen boyda çiz ve değiştikçe yenile
    HostDraw { id: i32, w: i32, h: i32 },
    HostTap { id: i32, x: f32, y: f32 },
    /// Listedekilerin dışındaki widget'ları bırak
    HostKeep(Vec<i32>),
    /// Şu an ekranda olanlar (yalnız bunlar izlenir)
    HostShow(Vec<i32>),
    PickContact(u32),
    Dial(String),
    /// Adres ve kullanıcının seçtiği tarayıcının paketi
    OpenUrl(String, Option<String>),
    /// Android ayar ekranı
    Open(&'static str),
    Torch(bool),
    Volume(i32),
    MediaKey(i32),
    /// Süre dolunca uzun titreşim
    Buzz,
    /// Telefon klavyesini aç (başlangıç yazısıyla) ya da kapat
    Ime(Option<String>),
    Paste,
    /// Verilen süre (sn) boyunca işlemci, RAM ve akım ölç
    Measure(u32),
    /// Panoya yaz
    Copy(String),
    PickWall,
    PickPhotos,
    NeedCalendar,
    OwnInfo,
    ChooseHome,
    NotifAccess,
    /// Bildirim erişimi listesi ve telefonun uygulama listesi
    NotifList,
    AppList,
    ExpandShade,
    Haptic,
    Bars { dark: bool, status: bool, nav: bool },
}

/// Mağaza uygulamalarının da yararlandığı izinler
pub mod perm {
    pub const NOTIFY: u32 = 1;
    pub const OVERLAY: u32 = 2;
    pub const EXACT: u32 = 4;
    pub const PLACE: u32 = 8;
    pub const PHOTOS: u32 = 16;
    pub const CALENDAR: u32 = 32;
    pub const AWAKE: u32 = 64;
    pub const FULL: u32 = 128;
    pub const ALL: u32 = 255;
    /// İzin değil durum: Android'de PIN ya da desen var
    pub const SECURE: u32 = 256;
    /// Çubuk hizmeti açık (erişilebilirlik)
    pub const KEYS: u32 = 512;
    /// Telefon kaydırma hareketleriyle kullanılıyor, alt tuş çubuğu yok
    pub const SWIPES: u32 = 1024;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Ch(char),
    Erase,
    Space,
    Enter,
    Shift,
    Sym,
}

/// Aç/kapa ayarları
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag {
    Dark, Daily, Labels, Bold, Outline, Mono, Live, Photos, Calendar, Haptic, Status, Percent, Nav, Hour12, Fahrenheit,
    Pack, Glyphs, BackNotif, BackUsage, BackInfo, Badge, ShowSignal, ShowClock, ShowBattery, Feed, NewsImages,
    BackBig, Wave, Mosaic, Saver, FxFront, Ends, Updates, Blend, ShowDate, Eco, EcoSys, EcoPlain, Strip, Folders, Topics, FeedTitle, NavSwap, BarNotes, BarAlarm, BarThin, BarLine, BarHide, OverBar, OverNav, Suggest, AutoPlace, AutoApps, LockOn, LockMusic, LockCam, LockTorch, UpdateNote,
}
/// Seçenekli ayarlar
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Lang, Bg, Shape, Shine, Gap, Grid, Scale, Icon, Flip, Motion, Menu, Sort, Ime,
    Drawer, Columns, Pull, Double, Ground, Plate, Cut, Margin, Align, Speed, Engine, Ai,
    Tempo, Auto, Fx, FxMany, AppFx, TapFx, FeedStyle, NewsLook, NewsCount, Quake,
    NavBackIcon, NavIcon, HoldLeft, HoldMid, HoldRight, BarBack, BarSize, OverPull, LockSrc, LockLook, LockNews,
    EcoAt, Palette, Spread, NavStyle, NavMark, NavRight, NavSize, ClockAt, NameSize,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide {
    Opacity, Hue, Tone, Dim,
}

/// Ayar sayfaları ve kutucuk sayfaları
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    About,
    Power, Center,
    Index, Lock, Look, Back, Tiles, Menu, Roles, Bars, Typing, System, Layouts,
    /// Sol sayfa, yapay zekâ ve hareketler
    Feed, Ai, Moves,
    /// İnternet izni ve bağlantı sınaması
    Net,
    Icons, Faces, Weather,
    Gallery,
    Tile(u32),
    Choose,
    /// Mağaza, bir uygulamanın ayrıntısı ve çalışan uygulama
    Store,
    Goods,
    Run,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ShopAct {
    Tab(usize),
    /// Hangi başlık altındaki kaçıncı uygulama
    Show(u8, u8),
    Load,
    Get,
    Run,
    Pin,
    Remove,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Set {
    /// Kendi temam: uygula (boşsa sakla) ya da üstüne yaz
    Mine(usize, bool),
    Backup,
    Shop(ShopAct),
    Eco,
    Lab,
    /// Hızlı düğme, tüm düğmeler, bildirimi aç (sıra)
    Quick(u8),
    More,
    Notif(usize),
    Unpack,
    /// 0 depo, 1 sorun bildir, 2 sürümler, 3 bağış, 4 lisans, 5 mağaza uygulamalarının kodu
    Web(u8),
    Update,
    UpdateCheck,
    NotifList,
    AppList,
    Flag(Flag),
    Pick(Pick, u8),
    Slide(Slide),
    Accent(usize),
    Theme(usize),
    Go(Page),
    PickWall,
    PickPhotos,
    OwnInfo,
    Home,
    Notifs,
    Reset,
    /// Hazır başlangıç düzeni
    Layout(u8),
    Undo,
    Role(usize),
    Perm(u32),
    /// Kilit ekranı: dene, fotoğraf seç, ayrıntılı durum, hızlı durum kutusu
    LockTry,
    LockPhotos,
    LockDetail,
    LockSlot(u8),
    LockAndroid,
    /// Çubuk hizmetinin izni, telefonun gezinme ayarı
    Keys,
    NavMode,
    /// WinKaroid'in Android'deki uygulama bilgisi sayfası
    AppInfo,
    City,
    Hidden,
    CardOn(usize),
    CardUp(usize),
    Source(usize),
    AddSource,
    AiKey,
    AiModel,
    Assistant,
    ClearChat,
    NetInfo,
    NetFree,
    NetTest,
    Find,
    Site(usize),
    AddSite,
    /// Vurgu rengini fotoğraftan al
    FromPhoto,
    /// Başka uygulamanın widget'ını seç
    Hosts,
    /// Klasik Android görünümü (tek dokunuş)
    Classic,
    /// Galeriden widget ekle (W::ALL sırası)
    Add(usize),
    /// Seçim listesinde dokunulan satır
    Item(usize),
    // Kutucuk düzenleyici
    Name,
    Color(Option<usize>),
    /// (görünümün hangi parçası, değeri)
    Look(u8, u8),
    Size(Size),
    Remove,
    /// Widget'a özel düğmeler
    Tune(i8),
}

/// Klavyeyle ne yazılıyor
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Note(u32),
    Todo(u32),
    Name(u32),
    Link(u32),
    Tube(u32),
    City,
    Group(String),
    Web,
    /// Belli bir motorla arama (feed::ENGINES sırası)
    On(u8),
    /// Kutucuk (0: akış) ve hangi widget
    Ai(u32, W),
    Source,
    /// Sol sayfadaki iş listesi
    Job,
    Site,
    /// Ayarlarda ara
    Find,
    /// Grubun yeni adı
    Regroup(String),
    AiKey,
    AiModel,
    /// Mağaza uygulamasının istediği yazı: (kimlik, adres mi, başlık)
    /// Tür: 0 yazı, 1 adres, 2 uzun yazı
    Mini(u32, u8, String),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Input {
    pub what: Ask,
    pub text: String,
}

/// Seçim listesi satırının işi
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    Role(usize, Option<String>),
    Group(String, Option<String>),
    NewGroup(String),
    City(String, f64, f64),
    Show(String),
    Host(usize),
    LockDetail(String),
    LockSlot(usize, String),
}
pub struct Item {
    pub label: String,
    pub app: Option<String>,
    pub on: bool,
    pub act: Do,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuAct {
    Widgets,
    Pin,
    /// Uygulamanın kendi kısayolu
    Short(u8),
    Ungroup,
    Group,
    Hide,
    Info,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    UpdateHide,
    Tile(u32),
    Unpin(u32),
    Resize(u32),
    FolderName(u32),
    FolderArea,
    Arrow,
    EditDone,
    EditSettings,
    EditColor,
    EditMore,
    EditUndo,
    EditPack,
    EditSize(Size),
    /// Widget galerisi
    Add,
    News(usize),
    /// Akış kartı
    Card(u8),
    /// Aramayı internette sürdür
    Web,
    /// Menüdeki klasör
    Stack(usize),
    StackName,
    /// Sürüklerken üstteki bırakma alanları
    DropHome,
    DropHide,
    Topic(u8),
    Job(usize),
    Site(usize),
    Media(u8),
    Engine(u8),
    Recent(usize),
    ClearRecent,
    /// Sohbetteki hazır öneri
    Hint(u8),
    InputClear,
    Found(usize),
    NetFix,
    NetHide,
    /// Widget içindeki düğme
    W(u32, u8),
    Group(usize),
    MenuStyle,
    MenuSort,
    InputOk,
    Paste,
    InputCancel,
    Status,
    Sugg(u8),
    NavBack,
    NavHome,
    NavSearch,
    App(usize),
    Head(char),
    Jump(char),
    Search,
    Key(Key),
    Menu(MenuAct),
    Set(Set),
    Dismiss,
    Block,
    /// Ayarlar sayfasının boş yeri: dokunulmaz ama kaydırılır
    Page,
}

#[derive(Clone, Copy, Debug)]
pub enum Row {
    Head(char),
    Group(usize),
    App(usize),
    Web,
    Stack(usize),
}

#[derive(Clone, Copy)]
pub struct IconRef {
    pub slot: u32,
    pub mono: bool,
    pub full: bool,
    pub color: Option<Color>,
    pub grad: Option<[Color; 4]>,
    pub tone: Color,
}
impl IconRef {
    pub fn tex(&self) -> (Tex, [f32; 4]) {
        let i = self.slot % PER_PAGE;
        let (x, y) = ((i % PER_ROW * CELL + 6) as f32, (i / PER_ROW * CELL + 6) as f32);
        let (k, s) = (ICON_PAGE as f32, ICON as f32);
        (Tex::Icons((self.slot / PER_PAGE) as u8), [x / k, y / k, (x + s) / k, (y + s) / k])
    }
}

/// Kaydırma fiziği: sürtünme, savurma ve kenarda yaylanma.
#[derive(Default, Clone)]
pub struct Scroller {
    pub pos: f32,
    pub max: f32,
    vel: f32,
    held: bool,
    target: Option<f32>,
}
impl Scroller {
    pub fn shown(&self) -> f32 {
        let lim = 220.0;
        let soft = |o: f32| lim * (1.0 - 1.0 / (o * 0.55 / lim + 1.0));
        if self.pos < 0.0 {
            -soft(-self.pos)
        } else if self.pos > self.max {
            self.max + soft(self.pos - self.max)
        } else {
            self.pos
        }
    }
    fn grab(&mut self) {
        self.held = true;
        self.vel = 0.0;
        self.target = None;
    }
    fn release(&mut self, v: f32) {
        self.held = false;
        self.vel = v.clamp(-14000.0, 14000.0);
    }
    pub fn moving(&self) -> bool {
        self.vel.abs() > 60.0
    }
    pub fn to(&mut self, y: f32) {
        self.vel = 0.0;
        self.target = Some(y.clamp(0.0, self.max));
    }
    pub(crate) fn jump(&mut self, y: f32) {
        self.vel = 0.0;
        self.target = None;
        self.pos = y.clamp(0.0, self.max);
    }
    fn update(&mut self, dt: f32) -> bool {
        if self.held {
            return false;
        }
        if let Some(t) = self.target {
            self.pos += (t - self.pos) * (1.0 - (-dt * 13.0).exp());
            if (t - self.pos).abs() < 0.5 {
                self.pos = t;
                self.target = None;
            }
            return true;
        }
        let edge = if self.pos < 0.0 { Some(0.0) } else if self.pos > self.max { Some(self.max) } else { None };
        if let Some(e) = edge {
            self.vel *= (-dt * 18.0).exp();
            self.pos += self.vel * dt;
            self.pos += (e - self.pos) * (1.0 - (-dt * 13.0).exp());
            if (self.pos - e).abs() < 0.5 && self.vel.abs() < 30.0 {
                self.pos = e;
                self.vel = 0.0;
            }
            return true;
        }
        if self.vel == 0.0 {
            return false;
        }
        self.pos += self.vel * dt;
        self.vel *= (-dt * 2.6).exp();
        if self.vel.abs() < 12.0 {
            self.vel = 0.0;
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Surf {
    Start,
    List,
    Feed,
    Settings,
    Slider(Rect, Slide),
    /// Menünün sağındaki harf şeridi
    Strip,
    Fixed,
}

struct Press {
    x0: f32,
    y0: f32,
    x: f32,
    y: f32,
    lx: f32,
    ly: f32,
    t0: f64,
    hit: Option<Hit>,
    surf: Surf,
    mode: Mode,
    trail: Vec<(f64, f32, f32)>,
}
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Wait,
    Scroll,
    Pan,
    Drag,
    /// Köşeden boyutlandırma
    Size,
    /// Alttan yukarı çekmece
    Lift,
    Dead,
}

pub struct Drag {
    pub uid: u32,
    dx: f32,
    dy: f32,
    cell: (i32, i32),
    applied: (i32, i32),
    cell_t: f64,
    base: Vec<Tile>,
    pub merge: Option<u32>,
    /// Klasör için üstünde beklenen kutucuk ve başlangıç anı
    over: Option<(u32, f64)>,
    moved: bool,
}

/// Sürmekte olan boyutlandırma
pub struct Resize {
    pub uid: u32,
    w0: f32,
    h0: f32,
    pub moved: bool,
}

/// Boyutlandırma öncesi diziliş: kutucuk küçülünce çevresi buradan geri kurulur.
pub(crate) struct Before {
    uid: u32,
    folder: Option<u32>,
    tiles: Vec<Tile>,
}

pub enum Trans {
    None,
    Out { t0: f64, hit: Option<Hit>, act: Action },
    Hidden { since: f64 },
    In { t0: f64 },
}
pub const OUT: f64 = 0.26;
pub const IN: f64 = 0.42;

pub struct Tilt {
    pub hit: Hit,
    pub nx: f32,
    pub ny: f32,
    pub amt: f32,
    pub on: bool,
}

pub struct Geo {
    pub m: f32,
    pub g: f32,
    pub u: f32,
}
impl Geo {
    pub fn step(&self) -> f32 {
        self.u + self.g
    }
}

/// Açık klasörün başlangıç ekranında kapladığı şerit.
#[derive(Clone, Copy)]
pub struct Block {
    pub split: i32,
    pub y: f32,
    pub head: f32,
    pub h: f32,
}

pub struct App {
    /// Mağaza ve o an çalışan uygulaması (çizim `&App` ile yapıldığından hücrede)
    pub shop: crate::pages::shop::Shop,
    pub(crate) mini: std::cell::RefCell<Option<crate::mini::Running>>,
    pub(crate) web_at: Option<[i32; 4]>,
    pub(crate) web_left: bool,
    /// Mağaza uygulamasının bekleyen internet istekleri: (uygulama, kimlik)
    pub(crate) mini_net: [Option<(String, u32)>; 4],
    /// Boş yer bekleyen istekler: (uygulama, kimlik, adres)
    pub(crate) mini_wait: Vec<(String, u32, String)>,
    pub radio: u32,
    /// Son istasyon: (adresler, ad)
    pub(crate) station: (String, String),
    pub boards: HashMap<String, crate::live::Board>,
    pub perms: u32,
    pub country: String,
    pub(crate) place_at: i64,
    /// `city` bulunulan yerden geldi
    pub(crate) placed: bool,
    pub(crate) place_asked: bool,
    pub(crate) place_wait: bool,
    pub ring: Option<crate::alarms::Ring>,
    pub lock: Option<crate::lock::Lock>,
    pub guard: crate::lock::LockBook,
    lock_told: Option<bool>,
    over_told: Option<(bool, bool)>,
    /// Üst çubuğun gizli simgeleri ne zaman indirildi
    pub(crate) bar_at: f64,
    /// (yazı, öneriler) ve sonucu beklenen yazı
    pub hints: (String, Vec<String>),
    pub(crate) hint_busy: Option<String>,
    pub(crate) ring_down: Option<usize>,
    /// Parmak mağaza uygulamasının üstünde
    pub(crate) mini_down: bool,
    pub(crate) shop_tile: bool,
    pub w: f32,
    pub h: f32,
    pub s: f32,
    pub top: f32,
    pub bottom: f32,
    pub(crate) inset: f32,
    pub(crate) density: f32,
    pub phone: Phone,
    pub usage: HashMap<String, Usage>,
    pub system_en: bool,
    /// Renk değişimi yumuşak geçer
    pub acc: Color,
    acc_from: Color,
    acc_to: Color,
    acc_t: f32,
    /// Arka plan zamanı: dokunduktan sonra bir süre akar, sonra yavaşlayıp durur (pil için)
    pub drift: f32,
    pub(crate) drift_v: f32,
    /// Son dokunuşlar: (x, y, an)
    pub(crate) taps: Vec<(f32, f32, f64)>,
    pub(crate) touched: f64,
    pub cfg: Settings,
    pub tiles: Vec<Tile>,
    pub(crate) uid: u32,
    has_layout: bool,
    pub apps: Vec<AppInfo>,
    pub kinds: HashMap<String, Kind>,
    pub icons: HashMap<String, IconRef>,
    next_slot: u32,
    pages: u8,
    pub notifs: HashMap<String, Notif>,
    pub event: Option<(String, String)>,
    pub wall: Option<(f32, f32)>,
    pub photos: Vec<(f32, f32)>,
    pub is_default: bool,
    pub notif_access: bool,
    pub page: f32,
    pub page_to: f32,
    pub start: Scroller,
    pub list: Scroller,
    pub set: Scroller,
    pub rows: Vec<(Rect, Row)>,
    pub group_names: Vec<(String, usize)>,
    pub groups: HashMap<String, String>,
    pub closed: HashSet<String>,
    pub hidden: HashSet<String>,
    pub roles: HashMap<usize, String>,
    pub defaults: HashMap<usize, String>,
    pub stack: Vec<Page>,
    pub shown: Page,
    pub turn: f32,
    pub items: Vec<Item>,
    pub items_title: String,
    pub input: Option<Input>,
    pub input_a: f32,
    pub shift: bool,
    pub sym: bool,
    pub(crate) ime_on: bool,
    pub weather: Option<Weather>,
    pub rates: Option<Rates>,
    pub city: Option<(String, f64, f64)>,
    pub device: Device,
    /// Bir sonraki hava ve kur isteğinin zamanı (epoch ms)
    pub(crate) due: [i64; 2],
    pub undo: Option<String>,
    pub(crate) buzzed: HashSet<u32>,
    pub(crate) seed: u32,
    calm: bool,
    pub edit: Option<u32>,
    pub edit_a: f32,
    pub drag: Option<Drag>,
    pub resize: Option<Resize>,
    pub(crate) before: Option<Before>,
    /// Düzenleme adımları (geri al)
    pub past: Vec<String>,
    pub feed: Scroller,
    pub live: crate::feed::Live,
    /// Akıştan sorulan sorunun yanıtı ("soru SEP yanıt")
    pub answer: String,
    blank_tap: f64,
    /// Uygulama listesinde yapılan işin kısa bildirimi
    pub toast: Option<(String, f64)>,
    pub update: crate::update::Update,
    pub lab: crate::power::Lab,
    /// Kendiliğinden açılan tasarruf modu elle kapatıldı
    pub(crate) eco_skip: bool,
    pub(crate) quick_all: bool,
    pub mine: [Option<String>; crate::style::SLOTS],
    /// Panodan yedek bekleniyor
    pub(crate) unpacking: bool,
    /// Bildirim erişiminin kilidi (Android 13+): 0 açık, 1 açılabilir, 2 önce denenmeli
    pub notif_lock: Option<u8>,
    /// Uzun basılan uygulama: parmak kayarsa sürükleme başlar
    held: Option<(String, f32, f32)>,
    pub lift: Option<crate::drawer::Lift>,
    /// Açık menü klasörü
    pub fold: Option<String>,
    pub fold_a: f32,
    /// Harf şeridinde parmağın altındaki harf
    pub letter: Option<(char, f32)>,
    pub shortcuts: Vec<Shortcut>,
    pub(crate) arrived: f64,
    /// Ekrana yeni dönüldü: süreler ilk karenin saatiyle başlar
    woke: bool,
    pub folder: Option<u32>,
    pub folder_a: f32,
    pub rename: Option<(u32, String)>,
    pub search: Option<String>,
    pub kb_a: f32,
    pub jump: bool,
    pub jump_a: f32,
    pub menu: Option<(String, f32)>,
    pub menu_a: f32,
    pub settings_a: f32,
    pub reset_armed: bool,
    pub trans: Trans,
    pub tilt: Option<Tilt>,
    press: Option<Press>,
    pub(crate) paused: bool,
    pub clock: Clock,
    pub now: f64,
    last: f64,
    pub actions: Vec<Action>,
    pub(crate) ops: Vec<TexOp>,
    hits: Vec<(Rect, Hit)>,
}

fn save_usage(u: &HashMap<String, Usage>) -> String {
    u.iter().map(|(k, v)| format!("{}\t{}\t{}\t{}\t{}\t{k}\n", v.last, v.day.0, v.day.1, v.count, v.total)).collect()
}
fn load_usage(s: &str) -> HashMap<String, Usage> {
    s.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            // 1.1 kayıtlarında toplam sayısı yoktu
            let (last, d, m, n, total, id) = match f[..] {
                [a, b, c, d, id] => (a, b, c, d, d, id),
                [a, b, c, d, e, id] => (a, b, c, d, e, id),
                _ => return None,
            };
            let (day, count, total) = ((d.parse().ok()?, m.parse().ok()?), n.parse().ok()?, total.parse().ok()?);
            Some((id.into(), Usage { last: last.parse().ok()?, day, count, total }))
        })
        .collect()
}

fn approach(v: &mut f32, to: f32, dt: f32, k: f32) -> bool {
    if *v == to {
        return false;
    }
    *v += (to - *v) * (1.0 - (-dt * k).exp());
    if (*v - to).abs() < 0.002 {
        *v = to;
    }
    true
}

impl App {
    /// `read`: kayıtlı dosyayı adıyla okur
    pub fn new(read: &dyn Fn(&str) -> Option<String>) -> App {
        let cfg = read("ayarlar").map(|s| Settings::load(&s)).unwrap_or_default();
        let mut uid = 0;
        let tiles = read("duzen").and_then(|l| grid::load(&l, &mut uid, cfg.cols()));
        let usage = read("kullanim").unwrap_or_default();
        let mut app = App {
            shop: Default::default(), mini: Default::default(), web_at: None, web_left: false, mini_net: Default::default(), mini_wait: vec![], radio: 0, station: Default::default(), boards: HashMap::new(), perms: 0, country: String::new(), place_at: 0, placed: false, place_asked: false, place_wait: false, ring: None, lock: None, guard: Default::default(), lock_told: None, over_told: None, bar_at: -99.0, hints: Default::default(), hint_busy: None, ring_down: None, mini_down: false, shop_tile: read("magaza-karo").is_some(),
            w: 1080.0, h: 2340.0, s: 2.75, top: 80.0, bottom: 0.0, inset: 0.0, density: 2.75,
            phone: Phone::default(), usage: load_usage(&usage), system_en: false,
            acc: cfg.accent(0), acc_from: cfg.accent(0), acc_to: cfg.accent(0), acc_t: 1.0, drift: 20.0, drift_v: 0.0, taps: vec![], touched: 0.0,
            has_layout: tiles.is_some(),
            tiles: tiles.unwrap_or_default(),
            cfg, uid,
            apps: vec![], kinds: HashMap::new(), icons: HashMap::new(), next_slot: 0, pages: 0,
            notifs: HashMap::new(), event: None, wall: None, photos: vec![],
            is_default: true, notif_access: true,
            page: 0.0, page_to: 0.0,
            start: Scroller::default(), list: Scroller::default(), set: Scroller::default(),
            rows: vec![], group_names: vec![], groups: HashMap::new(), closed: HashSet::new(), hidden: HashSet::new(),
            roles: HashMap::new(), defaults: HashMap::new(), stack: vec![], shown: Page::Index, turn: 1.0,
            items: vec![], items_title: String::new(), input: None, input_a: 0.0, shift: false, sym: false, ime_on: false,
            weather: None, rates: None, city: None, device: Device::default(), due: [0; 2], undo: None, buzzed: HashSet::new(),
            seed: 0x2f6e_2b1, calm: false,
            edit: None, edit_a: 0.0, drag: None, resize: None, before: None, past: vec![], feed: Scroller::default(), live: Default::default(), answer: String::new(), blank_tap: -9.0, toast: None, update: Default::default(), lab: Default::default(), eco_skip: false, quick_all: false, mine: Default::default(), unpacking: false, notif_lock: None, held: None, lift: None, fold: None, fold_a: 0.0, letter: None, shortcuts: vec![], arrived: -9.0, woke: true, folder: None, folder_a: 0.0, rename: None,
            search: None, kb_a: 0.0, jump: false, jump_a: 0.0, menu: None, menu_a: 0.0,
            settings_a: 0.0, reset_armed: false,
            trans: Trans::In { t0: -1.0 },
            tilt: None, press: None, paused: false, clock: Clock::default(), now: 0.0, last: 0.0,
            actions: vec![], ops: vec![], hits: vec![],
        };
        app.restore(read);
        app.restore_live(read);
        app.restore_shop(read);
        app.language();
        app.bars();
        // Ana ekran hiç çizilmeden de (telefon yeni açıldığında) bilinsin.
        (app.lock_told, app.over_told) = (Some(app.cfg.lock_on), Some((app.cfg.over_bar, app.cfg.over_nav)));
        app.actions.extend([Action::LockOn(app.cfg.lock_on), Action::Over(app.cfg.over_bar, app.cfg.over_nav)]);
        app
    }

    // ---- görünüm yardımcıları ---------------------------------------------

    /// Parmağın altındaki dokunma alanları, üsttekinden başlayarak
    pub(crate) fn touchable(&self, x: f32, y: f32) -> impl Iterator<Item = Hit> + '_ {
        self.hits.iter().rev().filter(move |h| h.0.has(x, y)).map(|h| h.1)
    }
    pub(crate) fn acc_goal(&self) -> Color {
        self.acc_to
    }
    pub(crate) fn bars(&mut self) {
        self.bottom = if self.cfg.nav { [42.0, 50.0, 60.0][self.cfg.nav_size.min(2) as usize] * self.s } else { self.inset };
        let c = &self.cfg;
        self.actions.push(Action::Bars { dark: c.dark, status: c.status, nav: c.nav });
    }
    pub(crate) fn language(&mut self) {
        tr::set_english(match self.cfg.lang {
            1 => false,
            2 => true,
            _ => self.system_en,
        });
    }
    pub fn back_of(&self, t: &Tile) -> Option<Back> {
        if !self.cfg.live || t.size == Size::Small || t.look[4] == 1 {
            return None;
        }
        let id = t.app()?;
        if let Some(w) = W::parse(id) {
            return (widgets::twin(w).is_some() && t.size.class() != Size::Bar && self.ready(w)).then_some(Back::Twin);
        }
        if id.starts_with(HOST) {
            return None;
        }
        if self.cfg.back_notif && self.notif(id).is_some_and(|n| !n.title.is_empty() || !n.text.is_empty()) {
            return Some(Back::Notif);
        }
        match self.kind(id) {
            Kind::Clock | Kind::Settings if self.cfg.back_info => Some(Back::Battery),
            Kind::Calendar if self.cfg.back_info => Some(Back::Month),
            Kind::Contacts if self.cfg.mosaic => None,
            Kind::Gallery if self.cfg.photos && !self.photos.is_empty() => None,
            _ if self.cfg.back_usage && self.usage.contains_key(self.real(id)) => Some(Back::Usage),
            _ => self.cfg.back_big.then_some(Back::Big),
        }
    }

    // ---- geometri -------------------------------------------------------

    pub fn geo(&self) -> Geo {
        let c = self.cfg.cols() as f32;
        let (m, g) = (([4.0, 10.0, 18.0][self.cfg.margin.min(2) as usize] * self.s).round(), ([2.0, 5.0, 10.0][self.cfg.gap.min(2) as usize] * self.s).round());
        Geo { m, g, u: ((self.w - 2.0 * m - (c - 1.0) * g) / c).floor() }
    }
    pub fn tile_wh(&self, size: Size) -> (f32, f32) {
        let g = self.geo();
        let (w, h) = size.span();
        (w as f32 * g.step() - g.g, h as f32 * g.step() - g.g)
    }
    /// Kutucuğun o anda ekrandaki boyu (boyutlandırırken parmağı izler)
    pub fn wh(&self, t: &Tile) -> (f32, f32) {
        t.wh.unwrap_or_else(|| self.tile_wh(t.size))
    }
    /// Sayfaların sınırı: -1 akış, 0 ana sayfa, 1 uygulamalar
    pub fn range(&self) -> (f32, f32) {
        (if self.cfg.feed { -1.0 } else { 0.0 }, if self.cfg.drawer == 0 { 1.0 } else { 0.0 })
    }
    pub fn pad_top(&self) -> f32 {
        self.top + 12.0 * self.s
    }
    pub fn kb_height(&self) -> f32 {
        5.0 * 50.0 * self.s + 8.0 * self.s + self.bottom
    }

    pub fn block(&self) -> Option<Block> {
        let f = self.find(self.folder?)?;
        let kids = f.kids()?;
        let mut split = f.bottom();
        loop {
            let n = self.tiles.iter().filter(|t| t.row < split).map(Tile::bottom).max().unwrap_or(split);
            if n <= split {
                break;
            }
            split = n;
        }
        let st = self.geo().step();
        let head = 44.0 * self.s;
        let full = head + grid::rows(kids).max(1) as f32 * st + 14.0 * self.s;
        Some(Block { split, y: self.pad_top() + split as f32 * st, head, h: full * self.folder_a })
    }

    fn cell_at(&self, b: &Option<Block>, inside: bool, col: i32, row: i32) -> (f32, f32) {
        let g = self.geo();
        let x = g.m + col as f32 * g.step();
        let r = row as f32 * g.step();
        let y = match b {
            Some(b) if inside => b.y + b.head + r,
            Some(b) if row >= b.split => self.pad_top() + r + b.h,
            _ => self.pad_top() + r,
        };
        (x, y)
    }

    fn start_height(&self) -> f32 {
        let b = self.block().map_or(0.0, |b| b.h);
        self.pad_top() + grid::rows(&self.tiles) as f32 * self.geo().step() + b + 92.0 * self.s
            + if self.rename.is_some() { self.kb_height() } else { self.bottom + self.edit_a * 62.0 * self.s }
    }

    // ---- kutucuk erişimi ------------------------------------------------

    pub fn find(&self, uid: u32) -> Option<&Tile> {
        self.tiles.iter().find_map(|t| {
            if t.uid == uid { Some(t) } else { t.kids().and_then(|k| k.iter().find(|c| c.uid == uid)) }
        })
    }
    pub(crate) fn parent(&self, uid: u32) -> Option<u32> {
        self.tiles.iter().find(|t| t.kids().is_some_and(|k| k.iter().any(|c| c.uid == uid))).map(|t| t.uid)
    }
    pub(crate) fn tiles_in(&mut self, folder: Option<u32>) -> &mut Vec<Tile> {
        if let Some(i) = folder.and_then(|f| self.tiles.iter().position(|t| t.uid == f && t.kids().is_some())) {
            match &mut self.tiles[i].what {
                What::Folder { kids, .. } => return kids,
                What::App(_) => unreachable!(),
            }
        }
        &mut self.tiles
    }
    pub(crate) fn new_uid(&mut self) -> u32 {
        self.uid += 1;
        self.uid
    }
    pub fn pinned(&self, id: &str) -> bool {
        self.tiles.iter().any(|t| t.app() == Some(id) || t.kids().is_some_and(|k| k.iter().any(|c| c.app() == Some(id))))
    }
    pub fn app(&self, id: &str) -> Option<&AppInfo> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn kind(&self, id: &str) -> Kind {
        self.kinds.get(id).copied().unwrap_or_else(|| classify(id))
    }
    /// WinKaroid'in kendi simgesiyle mi gösterilecek
    pub fn glyph(&self, id: &str) -> Option<char> {
        let id = self.real(id);
        let g = self.kind(id).glyph()?;
        (self.cfg.glyphs || id == KARO_ID || !self.icons.contains_key(id)).then_some(g)
    }
    /// Animasyon süresi çarpanı
    pub fn pace(&self) -> f64 {
        [1.5, 1.0, 0.65][self.cfg.speed.min(2) as usize]
    }
    pub fn notif(&self, id: &str) -> Option<&Notif> {
        let kind = self.kind(id);
        let id = self.real(id);
        match kind {
            Kind::Contacts => None,
            Kind::Phone => [package(id), "com.android.server.telecom", "com.android.phone", "com.android.incallui"]
                .iter()
                .find_map(|p| self.notifs.get(*p)),
            _ => self.notifs.get(package(id)),
        }
    }
    pub(crate) fn save(&mut self) {
        let s = grid::save(&self.tiles);
        self.actions.push(Action::Save("duzen", s));
    }
    pub(crate) fn save_cfg(&mut self) {
        self.actions.push(Action::Save("ayarlar", self.cfg.save()));
    }

    /// Boşalan klasörleri siler, tek kutucuğu kalanı çözer ve boş satırları kapatır.
    pub(crate) fn tidy(&mut self) {
        for i in (0..self.tiles.len()).rev() {
            let n = self.tiles[i].kids().map(|k| k.len());
            match n {
                Some(0) => {
                    self.tiles.remove(i);
                }
                Some(1) => {
                    if let What::Folder { kids, .. } = &mut self.tiles[i].what {
                        let kid = kids.remove(0);
                        let t = &mut self.tiles[i];
                        (t.what, t.name, t.data, t.color) = (kid.what, kid.name, kid.data, kid.color);
                    }
                }
                _ => {
                    if let What::Folder { kids, .. } = &mut self.tiles[i].what {
                        grid::compact(kids);
                    }
                }
            }
        }
        if self.folder.is_some_and(|f| self.find(f).is_none_or(|t| t.kids().is_none())) {
            self.folder = None;
            self.folder_a = 0.0;
        }
        if self.edit.is_some_and(|e| self.find(e).is_none()) {
            self.edit = None;
        }
        grid::compact(&mut self.tiles);
    }

    pub(crate) fn unpin(&mut self, uid: u32) {
        let p = self.parent(uid);
        self.tiles_in(p).retain(|t| t.uid != uid);
        self.tidy();
        self.save();
    }

    /// `preview` aracı için: bir iş için uygulama seçer (boş: seçimi kaldırır)
    pub fn set_role_for_test(&mut self, k: usize, id: &str) {
        if id.is_empty() {
            self.roles.remove(&k);
        } else {
            self.roles.insert(k, id.into());
        }
    }
    /// `preview` aracı için: kutuyu en alta ekler
    pub fn place_for_test(&mut self, id: &str) {
        self.place(id, Size::Medium);
    }
    pub(crate) fn pin(&mut self, id: &str) {
        self.place(id, Size::Medium);
        self.save();
        self.reveal_end();
    }

    /// Kutucuğu en alta ekler ve uid'sini döndürür.
    pub(crate) fn place(&mut self, id: &str, size: Size) -> u32 {
        let u = self.new_uid();
        let cols = self.cfg.cols();
        grid::append(&mut self.tiles, Tile::new(u, What::App(id.into()), size), cols);
        u
    }

    pub(crate) fn reveal_end(&mut self) {
        self.page_to = 0.0;
        self.start.max = (self.start_height() - self.h).max(0.0);
        let m = self.start.max;
        self.start.to(m);
    }

    /// Hazır düzen (sıra: `layouts::name`)
    pub(crate) fn default_layout(&mut self, style: u8) {
        const LIKED: [&str; 12] = [
            "com.whatsapp", "com.instagram.android", "com.google.android.youtube", "org.telegram.messenger", "com.spotify.music",
            "com.zhiliaoapp.musically", "com.twitter.android", "com.google.android.gm", "com.android.chrome", "com.google.android.apps.maps",
            "com.android.vending", "com.netflix.mediaclient",
        ];
        // Önce gerçekten kullanılanlar, sonra bilinenler, sonra kullanıcının kurdukları.
        // Düzenlerde zaten işi (telefon, tarayıcı...) olan uygulamalar tekrar konmaz.
        let mut v: Vec<(u32, usize, &AppInfo)> = self
            .apps
            .iter()
            .filter(|a| a.id != KARO_ID && !self.hidden.contains(&a.id) && self.kind(&a.id).glyph().is_none())
            .filter_map(|a| {
                let used = self.usage.get(&a.id).map_or(0, |u| u.total);
                let known = LIKED.iter().position(|p| *p == package(&a.id));
                (used > 2 || known.is_some() || !a.system).then_some((used, known.unwrap_or(99), a))
            })
            .collect();
        v.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
        let apps: Vec<String> = v.into_iter().map(|x| x.2.id.clone()).collect();
        let cols = self.cfg.cols();
        self.tiles = crate::layouts::build(style as usize, &apps, cols, &mut self.uid);
        if !std::mem::replace(&mut self.shop_tile, true) {
            self.actions.push(Action::Save("magaza-karo", "1".into()));
        }
        self.folder = None;
        self.edit = None;
        self.before = None;
        self.has_layout = true;
        self.save();
    }

    // ---- uygulama listesi ------------------------------------------------

    pub fn list_top(&self) -> f32 {
        self.top + 70.0 * self.s
    }

    pub(crate) fn rebuild(&mut self) {
        let s = self.s;
        let m = 16.0 * s;
        // Tarza göre hücre: (sütun, yükseklik)
        let (cols, ch) = match self.cfg.menu {
            1 => (1, 46.0 * s),
            2 => {
                let n = [4, 5, 6][self.cfg.columns.min(2) as usize];
                (n, [94.0, 86.0, 78.0][n - 4] * s)
            }
            3 => (3, (self.w - 2.0 * m - if self.has_strip() { 20.0 * s } else { 0.0 }) / 3.0),
            _ => (1, 60.0 * s),
        };
        let side = if self.has_strip() { 20.0 * s } else { 0.0 };
        let wide = self.w - side;
        let cw = if cols == 1 { wide } else { (wide - 2.0 * m) / cols as f32 };
        let x0 = if cols == 1 { 0.0 } else { m };
        let mut rows: Vec<(Rect, Row)> = vec![];
        let (mut y, mut n) = (0.0, 0usize);
        let mut add = |row: Row, y: &mut f32| match row {
            Row::App(_) | Row::Stack(_) => {
                rows.push((Rect::new(x0 + (n % cols) as f32 * cw, *y, cw, ch), row));
                n += 1;
                if n % cols == 0 {
                    *y += ch;
                }
            }
            _ => {
                if n % cols != 0 {
                    *y += ch;
                }
                n = 0;
                let h = if matches!(row, Row::Group(_)) { 50.0 } else { 60.0 } * s;
                rows.push((Rect::new(0.0, *y, self.w, h), row));
                *y += h;
            }
        };
        let mut names: Vec<(String, usize)> = vec![];
        let mut shown: Vec<usize> = (0..self.apps.len()).filter(|&i| !self.hidden.contains(&self.apps[i].id)).collect();
        if let Some(q) = self.search.as_ref().filter(|q| !q.trim().is_empty()) {
            let mut hit: Vec<(u8, usize)> =
                self.apps.iter().enumerate().filter_map(|(i, a)| tr::match_rank(&a.label, q).map(|r| (r, i))).collect();
            hit.sort();
            for (_, i) in hit {
                add(Row::App(i), &mut y);
            }
            add(Row::Web, &mut y);
        } else {
            if self.cfg.sort != 1 && self.cfg.folders {
                // Kullanıcının kendi grupları menünün başında klasör olarak durur.
                for &i in &shown {
                    if let Some(g) = self.groups.get(&self.apps[i].id) {
                        match names.iter_mut().find(|n| n.0 == *g) {
                            Some(n) => n.1 += 1,
                            None => names.push((g.clone(), 1)),
                        }
                    }
                }
                names.sort_by_key(|n| tr::sort_key(&n.0));
                (0..names.len()).for_each(|k| add(Row::Stack(k), &mut y));
                shown.retain(|&i| !self.groups.contains_key(&self.apps[i].id));
            }
            match self.cfg.sort {
                1 => {
                    let of: Vec<(usize, String)> = shown.iter().map(|&i| (i, self.group_of(&self.apps[i]))).collect();
                    for (_, g) in &of {
                        match names.iter_mut().find(|n| n.0 == *g) {
                            Some(n) => n.1 += 1,
                            None => names.push((g.clone(), 1)),
                        }
                    }
                    names.sort_by_key(|n| tr::sort_key(&n.0));
                    for (k, (name, _)) in names.iter().enumerate() {
                        add(Row::Group(k), &mut y);
                        if !self.closed.contains(name) {
                            of.iter().filter(|x| x.1 == *name).for_each(|x| add(Row::App(x.0), &mut y));
                        }
                    }
                }
                k @ (2 | 3) => {
                    let mut v = shown;
                    v.sort_by_key(|&i| {
                        let a = &self.apps[i];
                        std::cmp::Reverse(if k == 2 { self.usage.get(&a.id).map_or(0, |u| u.total as i64) } else { a.installed })
                    });
                    v.into_iter().for_each(|i| add(Row::App(i), &mut y));
                }
                _ => {
                    let mut last = None;
                    for i in shown {
                        let c = tr::section(&self.apps[i].label);
                        // Izgarada harf başlıkları yer kaybettirir; düz sıralanır.
                        if last != Some(c) && self.cfg.menu != 2 {
                            add(Row::Head(c), &mut y);
                            last = Some(c);
                        }
                        add(Row::App(i), &mut y);
                    }
                }
            }
        }
        self.rows = rows;
        self.group_names = names;
        self.list_bounds();
    }

    pub(crate) fn list_bounds(&mut self) {
        let end = self.rows.last().map_or(0.0, |r| r.0.y + r.0.h);
        let kb = if self.search.is_some() { self.kb_height() } else { self.bottom };
        self.list.max = (self.list_top() + end + 24.0 * self.s + kb - self.h).max(0.0);
        self.list.pos = self.list.pos.min(self.list.max);
    }

    pub(crate) fn set_apps(&mut self, mut v: Vec<AppInfo>) {
        v.retain(|a| a.id != KARO_ID);
        v.retain(|a| a.id != crate::mini::SHOP && !a.id.starts_with(crate::mini::MINI));
        v.extend(self.own_apps());
        v.push(AppInfo { id: KARO_ID.into(), label: tr::l("WinKaroid ayarları", "WinKaroid settings").into(), system: true, installed: 0, cat: -1 });
        v.sort_by_cached_key(|a| (tr::sort_key(&a.label), a.id.clone()));
        v.dedup_by(|a, b| a.id == b.id);
        let ids: std::collections::HashSet<&str> = v.iter().map(|a| a.id.as_str()).collect();
        self.usage.retain(|k, _| ids.contains(k.as_str()));
        self.kinds = v.iter().map(|a| (a.id.clone(), classify(&a.id))).collect();
        self.apps = v;
        self.menu = None;
        let known = &self.kinds;
        let mut gone = 0;
        let mut keep = |t: &Tile| {
            // Widget ve rol kutucukları uygulamalara bağlı değildir.
            let ok = t.app().is_none_or(|a| a.starts_with("karo:") || known.contains_key(a));
            gone += !ok as u32;
            ok
        };
        for t in self.tiles.iter_mut() {
            if let What::Folder { kids, .. } = &mut t.what {
                kids.retain(&mut keep);
            }
        }
        self.tiles.retain(&mut keep);
        if !self.has_layout {
            self.default_layout(0);
        } else if !std::mem::replace(&mut self.shop_tile, true) {
            // 5.0'dan önceki ana sayfalara mağaza bir kez eklenir; silinirse geri gelmez.
            if !self.pinned(crate::mini::SHOP) {
                self.place(crate::mini::SHOP, Size::Medium);
            }
            self.tidy();
            self.save();
            self.actions.push(Action::Save("magaza-karo", "1".into()));
        } else if gone > 0 || std::mem::take(&mut self.shop.cleaned) {
            self.drag = None;
            self.tidy();
            self.save();
        }
        self.rebuild();
    }

    fn set_icons(&mut self, v: Vec<IconImage>) {
        for i in v {
            if i.rgba.len() != (ICON * ICON * 4) as usize {
                continue;
            }
            let slot = match self.icons.get(&i.id) {
                Some(r) => r.slot,
                None => {
                    self.next_slot += 1;
                    self.next_slot - 1
                }
            };
            let page = slot / PER_PAGE;
            if page > 7 {
                continue;
            }
            while (self.pages as u32) <= page {
                let tex = Tex::Icons(self.pages);
                self.ops.push(TexOp::Create { tex, w: ICON_PAGE, h: ICON_PAGE, alpha: false, mips: true });
                self.pages += 1;
            }
            let k = slot % PER_PAGE;
            self.ops.push(TexOp::Upload {
                tex: Tex::Icons(page as u8),
                x: k % PER_ROW * CELL + 6,
                y: k / PER_ROW * CELL + 6,
                w: ICON,
                h: ICON,
                data: i.rgba,
            });
            let rgb = |c: [u8; 3]| Color(c[0], c[1], c[2], 255);
            let (color, grad, tone) = (i.color.map(rgb), i.grad.map(|g| g.map(rgb)), rgb(i.tone));
            self.icons.insert(i.id, IconRef { slot, mono: i.mono, full: i.full, color, grad, tone });
        }
    }

    pub(crate) fn put_image(&mut self, tex: Tex, i: Image) -> Option<(f32, f32)> {
        if i.w == 0 || i.h == 0 || i.rgba.len() != (i.w * i.h * 4) as usize {
            return None;
        }
        self.ops.push(TexOp::Create { tex, w: i.w, h: i.h, alpha: false, mips: false });
        self.ops.push(TexOp::Upload { tex, x: 0, y: 0, w: i.w, h: i.h, data: i.rgba });
        Some((i.w as f32, i.h as f32))
    }

    // ---- olaylar -----------------------------------------------------------

    pub fn event(&mut self, e: Event) {
        match e {
            Event::Resize { w, h, density, top, bottom } => {
                (self.w, self.h, self.s, self.top, self.inset) = (w, h, density, top, bottom);
                self.density = density;
                self.rescale();
                for t in self.tiles.iter_mut() {
                    (t.at, t.wh) = (None, None);
                }
                self.rebuild();
            }
            Event::Touch { kind, x, y, t } => self.touch(kind, x, y, t),
            Event::Back => self.back(),
            Event::Perms(v) => {
                self.got_perms(v);
                // Yeni kilit ekranı bir kez tanıtılır.
                if !self.guard.seen && self.is_default && !self.apps.is_empty() && self.stack.is_empty() && self.lock.is_none() {
                    self.guard.seen = true;
                    self.save_lock();
                    self.open(Page::Lock);
                    self.lock_picture(false);
                }
            }
            Event::Lock(secure, home) => self.lock_now(secure, home),
            Event::Unlocked => self.unlocked(),
            Event::LockBack => self.lock_back(),
            Event::LockWall(n, i) => self.lock_wall(&n, i),
            Event::LockPicked(n) => self.lock_picked(n),
            Event::Track(t) => self.guard.track = t.filter(|t| !t.title.is_empty()),
            Event::OverKey(k, held) => self.over_key(k, held),
            Event::OverTop(down, right) => self.over_top(down, right),
            Event::Do(k) => {
                self.home();
                if self.ring.is_none() && self.lock.is_none() {
                    self.gesture(k);
                }
            }
            Event::OpenUpdate => {
                self.home();
                self.open(Page::About);
            }
            Event::Country(c) => self.got_country(c),
            Event::Place(r) => self.got_place(r),
            Event::Tone(u, n) => {
                self.mini_tell(33, 0, format!("{u}\n{n}"));
                self.mini_out();
            }
            Event::Ring(r) => {
                (self.ring, self.ring_down) = (r, None);
                self.mini_tell(34, self.ring.is_some() as u32, String::new());
            }
            Event::Radio(n) => {
                self.radio = n;
                self.mini_tell(31, n, String::new());
            }
            Event::MiniImage { slot, id, image } => {
                let (w, h) = image.and_then(|i| self.put_image(Tex::Mini(slot), i)).unwrap_or_default();
                self.mini_web(crate::mini::WebNews { kind: 21, n: slot as u32, text: format!("{id} {w} {h}") });
                self.mini_out();
            }
            Event::Pinch(k) => {
                if self.in_mini() && self.input.is_none() {
                    self.mini_pinch(k);
                    self.mini_out();
                }
            }
            Event::Web(w) => {
                self.mini_web(w);
                self.mini_out();
            }
            Event::Home => self.home(),
            Event::Pause => {
                self.touch(Touch::Cancel, 0.0, 0.0, self.now);
                self.paused = true;
                self.lab_stop();
                if matches!(self.trans, Trans::Out { .. }) {
                    self.trans = Trans::Hidden { since: self.now };
                }
            }
            Event::Stop => {
                self.paused = true;
                self.trans = Trans::Hidden { since: self.now };
            }
            Event::Resume => {
                self.paused = false;
                self.live.host_ask.clear();
                // Bağlantı geri gelmiş olabilir: beklemeden yeniden denenir.
                self.retry_net();
                self.woke = true;
                if self.in_mini() && self.mini.borrow().as_ref().is_some_and(|r| r.photos) {
                    self.actions.push(Action::Media(crate::mini::MediaCmd::List));
                }
                if !matches!(self.trans, Trans::None | Trans::In { .. }) {
                    self.trans = Trans::In { t0: -1.0 };
                }
            }
            // Odak geldiyse ekran görünüyordur; "devam" haberi kaçmış olsa bile hareket sürsün.
            Event::Focus => {
                if self.paused || matches!(self.trans, Trans::Hidden { .. }) {
                    self.event(Event::Resume);
                }
            }
            Event::Apps(v) => self.set_apps(v),
            Event::Icons(v) => self.set_icons(v),
            Event::Notifs(n) => {
                // Yeni bildirimi olan kutucuk beklemeden döner.
                let fresh: Vec<u32> = self
                    .tiles
                    .iter()
                    .filter(|t| t.app().map(|a| package(self.real(a))).is_some_and(|p| n.contains_key(p) && n.get(p) != self.notifs.get(p)))
                    .map(|t| t.uid)
                    .collect();
                self.tiles.iter_mut().filter(|t| fresh.contains(&t.uid)).for_each(|t| t.next_flip = 0.0);
                self.notifs = n;
            }
            Event::Wall(i) => {
                self.live.photo_tone = i.as_ref().map(|i| crate::iconproc::tone(&i.rgba));
                self.wall = i.and_then(|i| self.put_image(Tex::Wall, i));
            }
            Event::Photos(v) => {
                let mut out = vec![];
                for i in v.into_iter().take(8) {
                    if let Some(z) = self.put_image(Tex::Photo(out.len() as u8), i) {
                        out.push(z);
                    }
                }
                self.photos = out;
            }
            Event::Calendar(c) => self.event = c,
            Event::IsDefault(b) => self.is_default = b,
            Event::NotifAccess(b) => self.notif_access = b,
            Event::NotifLock(k) => self.notif_lock = k,
            Event::Phone(p) => self.phone_state(p),
            Event::Probe(p) => self.lab_got(p),
            Event::Device(d) => self.device = Device { torch: self.device.torch, ..d },
            Event::Torch(b) => self.device.torch = b,
            Event::Http { tag, body } => self.http(tag, body),
            Event::NewsImage { slot, url, image } => {
                if let Some((w, h)) = image.and_then(|i| self.put_image(Tex::News(slot), i)) {
                    self.live.shots.insert(url, crate::feed::Shot { slot, w, h });
                }
            }
            Event::Providers(v) => self.choose_host(v),
            Event::Net(n) => {
                let was = std::mem::replace(&mut self.live.net, n);
                if n.up && !n.blocked && (!was.up || was.blocked) {
                    self.retry_net();
                }
            }
            Event::NetTest(v) => self.tested(v),
            Event::Update(s) => {
                use crate::update::Stage;
                self.update.stage = match s {
                    Stage::Failed(e) => Stage::Failed(crate::feed::explain(&e)),
                    s => s,
                }
            }
            Event::Shortcuts(id, v) => {
                if self.menu.as_ref().is_some_and(|m| m.0 == id) {
                    self.shortcuts = v;
                }
            }
            Event::Hosted { id, provider } => self.hosted(id, provider),
            Event::HostImage { id, image } => self.host_image(id, image),
            Event::Contact { uid, name, number } => {
                self.with_tile(uid, |t| (t.name, t.data) = (name, number));
                self.save();
            }
            Event::Text(s) => self.typed(s),
            Event::Paste(s) if std::mem::take(&mut self.unpacking) => {
                let ok = self.unpack(&s);
                self.say(if ok { tr::l("Yedek geri yüklendi", "Backup restored") } else { tr::l("Panoda WinKaroid yedeği yok", "No WinKaroid backup on the clipboard") }.into());
            }
            Event::Paste(s) => self.pasted(&s),
            Event::Defaults(v) => {
                self.defaults = v.into_iter().collect();
            }
            Event::SystemEnglish(b) => {
                self.system_en = b;
                self.language();
                if !self.apps.is_empty() {
                    let v = self.apps.clone();
                    self.set_apps(v);
                }
            }
        }
    }

    fn close_search(&mut self) {
        if self.search.take().is_some() {
            self.rebuild();
            self.list.jump(0.0);
        }
    }

    fn end_edit(&mut self) {
        self.finish_rename();
        self.edit = None;
        self.drag = None;
        self.resize = None;
        self.before = None;
        self.past.clear();
        self.tidy();
        self.save();
        self.keep_hosts();
    }

    pub(crate) fn finish_rename(&mut self) {
        if let Some((uid, n)) = self.rename.take() {
            let n = n.trim().to_string();
            if let Some(t) = self.tiles.iter_mut().find(|t| t.uid == uid) {
                if let What::Folder { name, .. } = &mut t.what {
                    *name = n;
                }
            }
            self.save();
        }
    }

    pub fn back(&mut self) {
        // Çalan alarm ve kilit geri tuşuyla geçilmez.
        if self.ring.is_some() || self.lock.is_some() {
            return;
        }
        if self.input.is_some() {
            self.input = None;
        } else if self.menu.is_some() {
            self.menu = None;
        } else if self.fold.is_some() {
            self.fold = None;
        } else if self.jump {
            self.jump = false;
        } else if self.rename.is_some() {
            self.finish_rename();
        } else if self.in_mini() && self.mini_back() {
            self.mini_out();
        } else if !self.stack.is_empty() {
            self.leave();
        } else if self.search.is_some() {
            self.close_search();
        } else if self.edit.is_some() {
            self.end_edit();
        } else if self.page_to.abs() > 0.5 {
            self.page_to = 0.0;
        } else if self.folder.is_some() {
            self.folder = None;
        } else {
            self.start.to(0.0);
        }
    }

    /// Üstteki sayfayı kapatır.
    pub(crate) fn leave(&mut self) {
        self.stack.pop();
        self.turn = 0.0;
        self.reset_armed = false;
        match self.stack.last() {
            Some(p) => {
                self.shown = *p;
                self.set.jump(0.0);
            }
            None => self.turn = 1.0,
        }
    }

    pub(crate) fn home(&mut self) {
        let instant = matches!(self.trans, Trans::Hidden { .. } | Trans::Out { .. });
        self.menu = None;
        self.jump = false;
        self.input = None;
        self.stack.clear();
        if self.edit.is_some() {
            self.end_edit();
        }
        self.close_search();
        self.folder = None;
        self.fold = None;
        if self.page.abs() > 0.5 || instant {
            self.arrived = self.now;
        }
        self.page_to = 0.0;
        if instant {
            (self.page, self.settings_a, self.folder_a, self.jump_a) = (0.0, 0.0, 0.0, 0.0);
            (self.menu_a, self.kb_a, self.input_a) = (0.0, 0.0, 0.0);
            self.start.jump(0.0);
        } else {
            self.start.to(0.0);
        }
    }

    pub(crate) fn launch(&mut self, id: &str, hit: Hit) {
        if id == KARO_ID {
            self.open(Page::Index);
            return;
        }
        if id == crate::mini::SHOP {
            return self.open_shop();
        }
        if let Some((x, key)) = crate::live::mini_id(id) {
            return self.open_mini_at(&x.to_string(), &key.to_string());
        }
        if let (Some(k), true) = (role(id), self.real(id) == id) {
            // Bu iş için henüz uygulama yok: kullanıcı seçsin.
            self.choose_role(k);
            return;
        }
        let id = &self.real(id).to_string();
        if let Some(x) = id.strip_prefix(crate::mini::MINI) {
            return self.open_mini(&x.to_string());
        }
        let today = (self.clock.day, self.clock.month);
        self.note_hour(id);
        let u = self.usage.entry(id.into()).or_default();
        if u.day != today {
            (u.day, u.count) = (today, 0);
        }
        u.count += 1;
        u.total += 1;
        u.last = self.clock.epoch_ms;
        let s = save_usage(&self.usage);
        self.actions.push(Action::Save("kullanim", s));
        self.trans = Trans::Out { t0: self.now, hit: Some(hit), act: Action::Launch(id.into()) };
    }

    pub(crate) fn haptic(&mut self) {
        if self.cfg.haptic {
            self.actions.push(Action::Haptic);
        }
    }

    // ---- dokunma -------------------------------------------------------------

    fn touch(&mut self, kind: Touch, x: f32, y: f32, t: f64) {
        self.touched = self.now;
        if self.ring.is_some() {
            return self.ring_touch(kind, x, y);
        }
        if self.lock.is_some() {
            return self.lock_touch(kind, x, y, t);
        }
        if kind == Touch::Down {
            self.lab_stop();
            if self.cfg.tap_fx > 0 && !self.typing() {
                self.taps.truncate(5);
                self.taps.insert(0, (x, y, self.now));
            }
            self.live.last_tap = (x, y);
        }
        if kind != Touch::Down && self.mini_down {
            self.mini_down = kind == Touch::Move;
            self.mini_touch(kind, x, y);
            self.mini_out();
            return;
        }
        // Mağazada yana kaydırınca sıradaki başlığa geçilir.
        if kind == Touch::Up && self.stack.last() == Some(&Page::Store) && self.input.is_none() {
            if let Some((dx, dy)) = self.press.as_ref().filter(|p| p.surf == Surf::Settings).map(|p| (x - p.x0, y - p.y0)) {
                if dx.abs() > 56.0 * self.s && dx.abs() > 2.0 * dy.abs() {
                    (self.press, self.tilt) = (None, None);
                    return self.shop_act(ShopAct::Tab((self.shop.tab + if dx < 0.0 { 1 } else { 2 }) % 3));
                }
            }
        }
        match kind {
            Touch::Down => {
                if matches!(self.trans, Trans::Out { .. } | Trans::Hidden { .. }) {
                    return;
                }
                let found = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).copied();
                let hit = found.map(|f| f.1);
                if self.in_mini() && self.input.is_none() && self.settings_a > 0.9 && !matches!(hit, Some(Hit::NavBack | Hit::NavHome | Hit::NavSearch)) {
                    (self.press, self.tilt) = (None, None);
                    self.mini_down = true;
                    self.mini_touch(kind, x, y);
                    self.mini_out();
                    return;
                }
                let surf = match hit {
                    Some(Hit::Set(Set::Slide(k))) => Surf::Slider(found.unwrap().0, k),
                    Some(
                        Hit::Key(_) | Hit::InputOk | Hit::Paste | Hit::InputCancel | Hit::Menu(_) | Hit::Dismiss | Hit::Jump(_) | Hit::Block | Hit::NavBack | Hit::NavHome | Hit::NavSearch,
                    ) => Surf::Fixed,
                    _ if self.input.is_some() => Surf::Fixed,
                    _ if !self.stack.is_empty() => Surf::Settings,
                    _ if self.page_to > 0.5 => Surf::List,
                    _ if self.page_to < -0.5 => Surf::Feed,
                    _ => Surf::Start,
                };
                let surf = if surf == Surf::List && self.on_strip(x, y) { Surf::Strip } else { surf };
                let hit = if surf == Surf::Strip { None } else { hit };
                self.held = None;
                let flying = match surf {
                    Surf::Start => self.start.moving(),
                    Surf::List => self.list.moving(),
                    Surf::Feed => self.feed.moving(),
                    Surf::Settings => self.set.moving(),
                    _ => false,
                };
                match surf {
                    Surf::Start => self.start.grab(),
                    Surf::List => self.list.grab(),
                    Surf::Feed => self.feed.grab(),
                    Surf::Settings => self.set.grab(),
                    _ => {}
                }
                // Kayan listeye dokunmak yalnızca durdurur, uygulama açmaz.
                let hit = if flying { None } else { hit };
                self.tilt = match (hit, found) {
                    (Some(h), Some((r, _))) if !matches!(h, Hit::Dismiss | Hit::FolderArea | Hit::Block | Hit::Page) => Some(Tilt {
                        hit: h,
                        nx: ((x - r.cx()) / r.w * 2.0).clamp(-1.0, 1.0),
                        ny: ((y - r.cy()) / r.h * 2.0).clamp(-1.0, 1.0),
                        amt: 0.0,
                        on: true,
                    }),
                    _ => None,
                };
                self.press = Some(Press {
                    x0: x, y0: y, x, y, lx: x, ly: y, t0: t, hit, surf, mode: Mode::Wait, trail: vec![(t, x, y)],
                });
                if surf == Surf::Strip {
                    self.strip_to(y);
                }
                if let Surf::Slider(r, k) = surf {
                    self.slide(r, k, x);
                }
                if let Some(Hit::Resize(u)) = hit {
                    self.begin_resize(u);
                }
                // Düzenleme kipinde seçili kutucuk beklemeden sürüklenebilir.
                if let (Some(Hit::Tile(u)), Some(e)) = (hit, self.edit) {
                    if u == e {
                        self.begin_drag(u, x, y);
                    }
                }
            }
            Touch::Move => {
                let slop = 9.0 * self.s;
                let Some(p) = &mut self.press else { return };
                let (dx, dy) = (x - p.lx, y - p.ly);
                (p.x, p.y, p.lx, p.ly) = (x, y, x, y);
                p.trail.push((t, x, y));
                if p.trail.len() > 12 {
                    p.trail.remove(0);
                }
                let (tx, ty) = (x - p.x0, y - p.y0);
                let far = tx.abs().max(ty.abs()) > slop;
                if p.mode == Mode::Wait && far {
                    let nav = matches!(p.hit, Some(Hit::NavBack | Hit::NavHome | Hit::NavSearch));
                    let up = self.cfg.drawer == 1 && self.edit.is_none() && ty < 0.0 && ty.abs() > tx.abs();
                    p.mode = if self.drag.is_some() {
                        Mode::Drag
                    } else if self.resize.is_some() {
                        Mode::Size
                    } else if up && nav && self.stack.is_empty() && self.input.is_none() && self.page_to.abs() < 0.5 {
                        Mode::Lift
                    } else {
                        match p.surf {
                            Surf::Slider(..) | Surf::Strip => Mode::Dead,
                            Surf::Fixed => Mode::Dead,
                            Surf::Settings => Mode::Scroll,
                            Surf::List if self.cfg.drawer == 1 => Mode::Scroll,
                            _ if tx.abs() > ty.abs() && self.edit.is_none() && self.search.is_none() => Mode::Pan,
                            _ => Mode::Scroll,
                        }
                    };
                    if let Some(t) = &mut self.tilt {
                        t.on = false;
                    }
                    if let Some(d) = &mut self.drag {
                        d.moved = true;
                    }
                    if let Some(z) = &mut self.resize {
                        z.moved = true;
                    }
                }
                let (mode, surf) = (p.mode, p.surf);
                if surf == Surf::Strip {
                    return self.strip_to(y);
                }
                if let Some((id, x0, y0)) = self.held.clone() {
                    if (x - x0).hypot(y - y0) > 12.0 * self.s {
                        self.held = None;
                        self.begin_lift(id, x, y);
                    }
                }
                if let Some(l) = &mut self.lift {
                    (l.x, l.y) = (x, y);
                    return;
                }
                if let Surf::Slider(r, k) = surf {
                    self.slide(r, k, x);
                }
                match mode {
                    Mode::Scroll => match surf {
                        Surf::Start => self.start.pos -= dy,
                        Surf::List => self.list.pos -= dy,
                        Surf::Feed => self.feed.pos -= dy,
                        Surf::Settings => self.set.pos -= dy,
                        _ => {}
                    },
                    Mode::Pan => {
                        let (lo, hi) = self.range();
                        self.page = (self.page - dx / self.w).clamp(lo, hi.max(self.page));
                    }
                    Mode::Lift => self.page = (self.page - dy / (self.h * 0.7)).clamp(0.0, 1.0),
                    Mode::Size => self.update_resize(tx, ty),
                    _ => {}
                }
            }
            Touch::Up | Touch::Cancel => {
                let Some(p) = self.press.take() else { return };
                self.held = None;
                self.letter = None;
                if self.lift.is_some() {
                    return self.end_lift(kind == Touch::Up);
                }
                if let Some(t) = &mut self.tilt {
                    t.on = false;
                }
                let (mut vx, mut vy) = (0.0, 0.0);
                if let Some(&(t1, x1, y1)) = p.trail.last() {
                    if let Some(&(t0, x0, y0)) = p.trail.iter().find(|q| t1 - q.0 < 0.09) {
                        let d = (t1 - t0) as f32;
                        if d > 0.004 && t - t1 < 0.06 {
                            (vx, vy) = ((x1 - x0) / d, (y1 - y0) / d);
                        }
                    }
                }
                let v = if p.mode == Mode::Scroll { -vy } else { 0.0 };
                match p.surf {
                    Surf::Start => {
                        let (pulled, over) = (-self.start.pos, self.start.pos - self.start.max);
                        self.start.release(v);
                        if p.mode == Mode::Scroll && kind == Touch::Up && self.edit.is_none() {
                            if pulled > 130.0 * self.s {
                                self.gesture(self.cfg.pull);
                            } else if over > 110.0 * self.s && self.cfg.drawer == 1 {
                                self.page_to = 1.0;
                            }
                        }
                    }
                    Surf::List => {
                        // Alttan açılan çekmece aşağı çekilince kapanır.
                        if self.cfg.drawer == 1 && p.mode == Mode::Scroll && -self.list.pos > 110.0 * self.s {
                            self.close_search();
                            self.page_to = 0.0;
                        }
                        self.list.release(v)
                    }
                    Surf::Feed => {
                        if p.mode == Mode::Scroll && kind == Touch::Up && -self.feed.pos > 120.0 * self.s {
                            self.refresh_feed();
                        }
                        self.feed.release(v)
                    }
                    Surf::Settings => self.set.release(v),
                    Surf::Slider(..) => self.save_cfg(),
                    Surf::Fixed | Surf::Strip => {}
                }
                if p.mode == Mode::Pan {
                    let fast = 500.0 * self.s / 2.75;
                    let (lo, hi) = self.range();
                    let to = if vx < -fast { self.page.floor() + 1.0 } else if vx > fast { self.page.ceil() - 1.0 } else { self.page.round() };
                    self.page_to = to.clamp(lo, hi.max(self.page.ceil()));
                }
                if p.mode == Mode::Lift {
                    self.page_to = (vy < -400.0 || (self.page > 0.3 && vy < 400.0)) as u8 as f32;
                    return;
                }
                if self.resize.is_some() {
                    self.end_resize();
                    return;
                }
                if self.drag.is_some() {
                    self.drop_tile();
                    if p.mode != Mode::Wait || self.edit.is_none() {
                        return;
                    }
                    // Seçili kutucuğa kısa dokunuş: klasörse açılır, değilse düzenleme biter.
                    if kind == Touch::Up && t - p.t0 < 0.3 {
                        if let Some(Hit::Tile(u)) = p.hit {
                            if self.find(u).is_some_and(|t| t.kids().is_some()) {
                                self.toggle_folder(u);
                            } else {
                                self.end_edit();
                            }
                        }
                    }
                    return;
                }
                if kind == Touch::Up && p.mode == Mode::Wait {
                    match p.hit {
                        Some(h) => self.tap(h),
                        None if self.edit.is_some() && p.surf == Surf::Start => self.end_edit(),
                        // Boş yere çift dokunma
                        None if p.surf == Surf::Start => {
                            if t - self.blank_tap < 0.35 {
                                self.blank_tap = -9.0;
                                self.gesture(self.cfg.double);
                            } else {
                                self.blank_tap = t;
                            }
                        }
                        None => {}
                    }
                }
            }
        }
    }

    fn slide(&mut self, r: Rect, k: Slide, x: f32) {
        let v = ((x - r.x) / r.w).clamp(0.0, 1.0);
        match k {
            Slide::Opacity => self.cfg.opacity = v,
            Slide::Hue => self.cfg.hue = v,
            Slide::Tone => self.cfg.tone = v,
            Slide::Dim => self.cfg.dim = v,
        }
    }

    /// Açılan klasörü (ve ad yazarken başlığını) görünür alana kaydırır.
    fn reveal(&mut self) {
        let a = std::mem::replace(&mut self.folder_a, 1.0);
        if let Some(b) = self.block() {
            let cover = if self.rename.is_some() { self.kb_height() } else if self.edit.is_some() { EDIT_BAR * self.s + self.bottom } else { self.bottom };
            let folder_top = self.folder.and_then(|f| self.find(f)).map_or(b.y, |t| self.pad_top() + t.row as f32 * self.geo().step());
            let need = b.y + b.h + 12.0 * self.s - (self.h - cover);
            let limit = if self.rename.is_some() { b.y - self.top - 60.0 * self.s } else { folder_top - self.pad_top() };
            let to = need.min(limit).max(0.0);
            if to > self.start.pos {
                self.start.vel = 0.0;
                self.start.target = Some(to);
            }
        }
        self.folder_a = a;
    }

    fn toggle_folder(&mut self, uid: u32) {
        self.finish_rename();
        if self.folder == Some(uid) {
            self.folder = None;
        } else {
            self.folder = Some(uid);
            self.folder_a = 0.0;
            self.reveal();
        }
    }

    pub fn tap(&mut self, h: Hit) {
        match h {
            Hit::Tile(u) => {
                if self.edit.is_some() {
                    self.finish_rename();
                    if self.edit != Some(u) {
                        self.before = None;
                    }
                    self.edit = Some(u);
                    return;
                }
                match self.find(u).map(|t| t.what.clone()) {
                    Some(What::App(id)) if W::parse(&id).is_some() => self.widget_tap(u, 0, h),
                    Some(What::App(id)) if id.starts_with(HOST) => self.host_tap(u),
                    Some(What::App(id)) => self.launch(&id, h),
                    Some(What::Folder { .. }) => self.toggle_folder(u),
                    None => {}
                }
            }
            Hit::Unpin(u) => {
                self.haptic();
                self.remember();
                self.before = None;
                self.unpin(u);
            }
            Hit::Resize(_) => {}
            Hit::EditSize(z) => {
                if let Some(u) = self.edit {
                    self.haptic();
                    self.resize_to(u, z);
                    self.end_step();
                }
            }
            Hit::EditUndo => self.step_back(),
            Hit::EditPack => {
                self.haptic();
                self.remember();
                self.before = None;
                let cols = self.cfg.cols();
                grid::pack(&mut self.tiles, cols);
                for t in self.tiles.iter_mut() {
                    if let What::Folder { kids, .. } = &mut t.what {
                        grid::pack(kids, cols);
                    }
                }
                self.save();
            }
            Hit::FolderName(u) => {
                if let Some(What::Folder { name, .. }) = self.find(u).map(|t| &t.what) {
                    self.rename = Some((u, name.clone()));
                    self.reveal();
                }
            }
            Hit::FolderArea => {}
            Hit::Arrow => self.page_to = 1.0,
            Hit::EditDone => self.end_edit(),
            Hit::EditSettings => {
                self.end_edit();
                self.launch(KARO_ID, h);
            }
            Hit::EditMore => {
                if let Some(u) = self.edit {
                    self.finish_rename();
                    self.open(Page::Tile(u));
                }
            }
            Hit::Add => self.open(Page::Gallery),
            Hit::News(i) => {
                if let Some(n) = self.live.news.get(i).map(|n| n.link.clone()) {
                    self.haptic();
                    self.web(n);
                }
            }
            Hit::Card(k) => self.card_tap(k, h),
            Hit::Web => {
                if let Some(q) = self.search.clone().filter(|q| !q.trim().is_empty()) {
                    self.search_web(&q);
                    self.close_search();
                }
            }
            Hit::W(u, part) => self.widget_tap(u, part, h),
            Hit::Group(k) => {
                if let Some((n, _)) = self.group_names.get(k).cloned() {
                    if !self.closed.remove(&n) {
                        self.closed.insert(n);
                    }
                    self.save_apps();
                    self.rebuild();
                }
            }
            Hit::MenuStyle => {
                self.cfg.menu = (self.cfg.menu + 1) % 4;
                self.save_cfg();
                self.rebuild();
            }
            Hit::MenuSort => {
                self.cfg.sort = (self.cfg.sort + 1) % 4;
                self.save_cfg();
                self.list.jump(0.0);
                self.rebuild();
            }
            Hit::InputOk => self.commit(),
            Hit::Paste => self.actions.push(Action::Paste),
            Hit::InputCancel => self.input = None,
            Hit::EditColor => {
                if let Some(u) = self.edit {
                    let p = self.parent(u);
                    if let Some(t) = self.tiles_in(p).iter_mut().find(|t| t.uid == u) {
                        // Önce zemin türleri, sonra palet
                        use crate::ground::{MODES, OWN};
                        t.color = match t.color {
                            None => Some(OWN + 1),
                            Some(c) if c >= OWN && c + 1 < OWN + MODES => Some(c + 1),
                            Some(c) if c >= OWN => Some(0),
                            Some(c) if c + 1 < ACCENTS.len() => Some(c + 1),
                            _ => None,
                        };
                    }
                    self.haptic();
                    self.save();
                }
            }
            Hit::NavBack => {
                self.haptic();
                self.back();
            }
            Hit::NavHome => {
                self.haptic();
                self.home();
            }
            Hit::NavSearch => {
                self.haptic();
                self.right_key();
            }
            Hit::App(i) => {
                if let Some(id) = self.apps.get(i).map(|a| a.id.clone()) {
                    self.fold = None;
                    self.launch(&id, h);
                }
            }
            Hit::Head(_) => self.jump = true,
            Hit::Jump(c) => {
                if let Some(y) = self.rows.iter().find_map(|r| matches!(r.1, Row::Head(x) if x == c).then_some(r.0.y)) {
                    self.jump = false;
                    self.list.jump(y);
                }
            }
            Hit::Search => {
                if self.search.is_some() {
                    self.close_search();
                } else {
                    self.search = Some(String::new());
                    self.list.jump(0.0);
                    self.list_bounds();
                }
            }
            Hit::Key(k) => self.key(k),
            Hit::Menu(a) => {
                let Some((id, _)) = self.menu.take() else { return };
                match a {
                    MenuAct::Pin => match self.tiles_with(&id) {
                        Some(u) => self.unpin(u),
                        None => {
                            self.close_search();
                            self.pin(&id)
                        }
                    },
                    MenuAct::Group => self.choose_group(&id),
                    MenuAct::Ungroup => self.regroup(&id, None),
                    MenuAct::Short(k) => {
                        if let Some(x) = self.shortcuts.get(k as usize) {
                            self.actions.push(Action::Shortcut(id, x.id.clone()));
                        }
                    }
                    MenuAct::Widgets => {
                        self.live.host_of = Some(package(&id).to_string());
                        self.actions.push(Action::Providers);
                    }
                    MenuAct::Hide => {
                        self.hidden.insert(id);
                        self.save_apps();
                        self.rebuild();
                    }
                    MenuAct::Info | MenuAct::Uninstall if id.starts_with("karo:") => {
                        match crate::live::mini_id(&id) {
                            Some((x, _)) => {
                                self.shop.pick = x.into();
                                self.open(Page::Goods);
                            }
                            None => self.launch(&id, Hit::Page),
                        }
                    }
                    MenuAct::Info => self.actions.push(Action::Info(id)),
                    MenuAct::Uninstall => self.actions.push(Action::Uninstall(id)),
                }
            }
            Hit::Set(s) => self.setting(s),
            Hit::Dismiss => {
                if self.menu.is_none() {
                    self.fold = None;
                }
                self.menu = None;
                self.jump = false;
            }
            Hit::Stack(k) => {
                self.haptic();
                self.fold = self.group_names.get(k).map(|n| n.0.clone());
            }
            Hit::StackName => {
                if let Some(n) = self.fold.clone() {
                    self.ask(Ask::Regroup(n.clone()), n);
                }
            }
            Hit::DropHome | Hit::DropHide => {}
            Hit::Topic(k) => {
                self.haptic();
                self.live.topic = k;
            }
            Hit::Job(i) => self.job_tap(i),
            Hit::Site(i) => {
                if let Some(s) = self.live.sites.get(i).map(|s| s.1.clone()) {
                    self.haptic();
                    self.web(s);
                }
            }
            Hit::Media(k) => {
                self.haptic();
                self.actions.push(Action::MediaKey([88, 85, 87][k.min(2) as usize]));
            }
            Hit::Engine(k) => {
                self.haptic();
                self.cfg.engine = k;
                self.save_cfg();
            }
            Hit::Recent(i) => {
                if let Some(q) = self.live.recent.get(i).cloned() {
                    let on = self.input.take().and_then(|i| if let Ask::On(k) = i.what { Some(k) } else { None });
                    self.search_on(&q, on);
                }
            }
            Hit::ClearRecent => {
                self.live.recent.clear();
                self.actions.push(Action::Save("aramalar", String::new()));
            }
            Hit::Hint(k) => self.hint(k),
            Hit::InputClear => {
                if let Some(i) = &mut self.input {
                    i.text.clear();
                }
                self.sync_ime();
            }
            Hit::Found(i) => {
                let q = self.input.take().map(|i| i.text).unwrap_or_default();
                if let Some(p) = crate::pages::find(&q).get(i).map(|f| f.0) {
                    self.open(p);
                }
            }
            Hit::NetFix => self.open(Page::Net),
            Hit::UpdateHide => self.update_later(),
            Hit::NetHide => self.live.net_quiet = true,
            Hit::Status => self.show_icons(),
            Hit::Sugg(i) => self.take_hint(i),
            Hit::Block | Hit::Page => {}
        }
    }

    fn tiles_with(&self, id: &str) -> Option<u32> {
        self.tiles.iter().find_map(|t| {
            if t.app() == Some(id) {
                return Some(t.uid);
            }
            t.kids().and_then(|k| k.iter().find(|c| c.app() == Some(id))).map(|c| c.uid)
        })
    }

    fn key(&mut self, k: Key) {
        self.haptic();
        match k {
            Key::Shift => self.shift = !self.shift,
            Key::Sym => self.sym = !self.sym,
            Key::Enter => self.enter(),
            _ => {
                let max = self.limit();
                let caps = self.caps();
                let shift = std::mem::take(&mut self.shift);
                let Some(s) = self.sink() else { return };
                let n = s.chars().count();
                match k {
                    Key::Ch(c) if n < max => {
                        let start = caps && (s.is_empty() || s.ends_with(". "));
                        s.push(if start || shift { tr::upper(c) } else { c });
                    }
                    Key::Space if n > 0 && n < max => s.push(' '),
                    Key::Erase => {
                        s.pop();
                    }
                    _ => {}
                }
                self.wrote();
            }
        }
    }

    fn long_press(&mut self) {
        let Some(p) = &mut self.press else { return };
        let (hit, x, y, surf) = (p.hit, p.x, p.y, p.surf);
        match hit {
            Some(Hit::Tile(u) | Hit::W(u, _)) if self.edit != Some(u) => {
                self.finish_rename();
                self.edit = Some(u);
                self.begin_drag(u, x, y);
                self.haptic();
            }
            Some(Hit::App(i)) => {
                p.mode = Mode::Dead;
                if let Some(a) = self.apps.get(i) {
                    self.held = Some((a.id.clone(), x, y));
                    self.shortcuts.clear();
                    self.actions.push(Action::Shortcuts(a.id.clone()));
                    self.menu = Some((a.id.clone(), y));
                    self.menu_a = 0.0;
                    self.haptic();
                }
            }
            Some(h @ (Hit::NavBack | Hit::NavHome | Hit::NavSearch)) => {
                p.mode = Mode::Dead;
                self.hold_key(h);
            }
            Some(Hit::Key(Key::Erase)) => {
                p.mode = Mode::Dead;
                if let Some(s) = self.sink() {
                    s.clear();
                }
                self.wrote();
            }
            None if surf == Surf::Start && self.edit.is_none() => {
                p.mode = Mode::Dead;
                self.edit = self.tiles.first().map(|t| t.uid);
                self.haptic();
            }
            _ => return,
        }
        if let Some(t) = &mut self.tilt {
            t.on = false;
        }
    }

    // ---- boyutlandırma ------------------------------------------------------------

    /// Geri alınabilir bir adımın başı
    pub(crate) fn remember(&mut self) {
        let now = grid::save(&self.tiles);
        if self.past.last() != Some(&now) {
            self.past.push(now);
        }
        if self.past.len() > 30 {
            self.past.remove(0);
        }
    }
    fn step_back(&mut self) {
        let Some(s) = self.past.pop() else { return };
        self.haptic();
        let sel = self.edit.and_then(|u| self.find(u)).map(|t| t.what.clone());
        let mut uid = self.new_uid();
        if let Some(t) = grid::load(&s, &mut uid, self.cfg.cols()) {
            self.tiles = t;
            self.uid = uid;
            self.folder = None;
            self.before = None;
            self.edit = self.tiles.iter().find(|t| Some(&t.what) == sel.as_ref()).or(self.tiles.first()).map(|t| t.uid);
            self.save();
        }
    }

    fn begin_resize(&mut self, uid: u32) {
        let Some(t) = self.find(uid) else { return };
        let (w0, h0) = self.tile_wh(t.size);
        self.resize = Some(Resize { uid, w0, h0, moved: false });
    }

    fn update_resize(&mut self, dx: f32, dy: f32) {
        let Some(z) = &self.resize else { return };
        let (uid, w, h) = (z.uid, z.w0 + dx, z.h0 + dy);
        let Some(t) = self.find(uid) else { return };
        let g = self.geo();
        let max_w = self.tile_wh(Size(self.cfg.cols() as u8 - t.col as u8, 1)).0;
        let max_h = self.tile_wh(Size(1, grid::MAX_H as u8)).1;
        let live = (w.clamp(g.u * 0.8, max_w), h.clamp(g.u * 0.8, max_h));
        let cells = |v: f32| ((v + g.g) / g.step()).round() as i32;
        let to = Size::of(cells(live.0), cells(live.1), self.cfg.cols() - t.col);
        if to != t.size {
            self.haptic();
            self.resize_to(uid, to);
        }
        self.with_tile(uid, |t| t.wh = Some(live));
    }

    /// Boyu değiştirir; çevre her seferinde boyutlandırma öncesi dizilişten hesaplanır.
    /// Böylece büyütüp geri küçültmek hiçbir şeyi yerinden oynatmış olmaz.
    pub(crate) fn resize_to(&mut self, uid: u32, size: Size) {
        let folder = self.parent(uid);
        if self.before.as_ref().is_none_or(|b| b.uid != uid || b.folder != folder) {
            self.remember();
            let tiles = self.tiles_in(folder).clone();
            self.before = Some(Before { uid, folder, tiles });
        }
        let Some(b) = self.before.take() else { return };
        let cols = self.cfg.cols();
        let v = self.tiles_in(folder);
        for t in v.iter_mut() {
            if let Some(o) = b.tiles.iter().find(|o| o.uid == t.uid) {
                (t.col, t.row) = (o.col, o.row);
                if t.uid == uid {
                    t.size = Size::of(size.0 as i32, size.1 as i32, cols);
                    t.col = t.col.min(cols - t.size.0 as i32);
                }
            }
        }
        grid::arrange(v, uid, cols, None);
        self.before = Some(b);
    }

    fn end_resize(&mut self) {
        let Some(z) = self.resize.take() else { return };
        if !z.moved {
            // Köşeye kısa dokunuş: sık kullanılan sıradaki boy
            self.haptic();
            let next = self.find(z.uid).map(|t| {
                const TURN: [Size; 5] = [Size::Small, Size::Medium, Size::Wide, Size::Large, Size::Bar];
                let k = TURN.iter().position(|s| *s == t.size).map_or(1, |k| k + 1);
                TURN[k % TURN.len()]
            });
            if let Some(n) = next {
                self.resize_to(z.uid, n);
            }
        }
        self.end_step();
    }
    fn end_step(&mut self) {
        let cols = self.cfg.cols();
        if self.cfg.pack {
            grid::pack(&mut self.tiles, cols);
        } else {
            grid::compact(&mut self.tiles);
        }
        self.save();
    }

    /// Aşağı çekme ve çift dokunma için seçilen iş
    /// Açık menü, yazı ve ayar sayfalarını kapatır.
    fn clear_way(&mut self) {
        self.menu = None;
        self.jump = false;
        self.input = None;
        self.search = None;
        self.stack.clear();
        if self.edit.is_some() {
            self.end_edit();
        }
    }
    pub(crate) fn open_search(&mut self) {
        let was = self.search.take();
        self.clear_way();
        self.search = was;
        self.page_to = 1.0;
        if self.search.is_none() {
            self.tap(Hit::Search);
        }
    }
    pub(crate) fn gesture(&mut self, k: u8) {
        match k {
            0 => self.actions.push(Action::ExpandShade),
            1 => self.open_search(),
            2 => self.open(Page::Gallery),
            3 => self.open(Page::Index),
            4 => self.actions.push(Action::Torch(!self.device.torch)),
            6 | 7 => {
                self.clear_way();
                self.page_to = if k == 6 { 1.0 } else if self.cfg.feed { -1.0 } else { 0.0 };
            }
            8 => {
                self.clear_way();
                self.open(Page::Center);
            }
            9 => self.eco_toggle(),
            crate::bars::GOOGLE => self.ask(Ask::On(0), String::new()),
            _ => {}
        }
    }

    // ---- sürükleme -------------------------------------------------------------

    fn begin_drag(&mut self, uid: u32, x: f32, y: f32) {
        self.remember();
        let Some(t) = self.find(uid) else { return };
        let (ax, ay) = t.at.unwrap_or((x, y));
        let cell = (t.col, t.row);
        let (dx, dy) = (x - ax, y - (ay - self.start.shown()));
        let p = self.parent(uid);
        let base = self.tiles_in(p).clone();
        self.drag = Some(Drag { uid, dx, dy, cell, applied: cell, cell_t: self.now, base, merge: None, over: None, moved: false });
        self.before = None;
    }

    fn update_drag(&mut self, dt: f32) {
        let Some(press) = &self.press else { return };
        let (fx, fy) = (press.x, press.y);
        let Some(d) = &self.drag else { return };
        if !d.moved {
            return;
        }
        let (uid, dx, dy) = (d.uid, d.dx, d.dy);
        // Ekran kenarında kendiliğinden kaydırma.
        let zone = 90.0 * self.s;
        let v = if fy < zone + self.top {
            -(zone + self.top - fy)
        } else if fy > self.h - zone - self.bottom {
            fy - (self.h - zone - self.bottom)
        } else {
            0.0
        };
        self.start.pos = (self.start.pos + v * 7.0 * dt).clamp(0.0, self.start.max.max(0.0));

        let scroll = self.start.shown();
        let (px, py) = (fx - dx, fy - dy + scroll);
        let Some(t) = self.find(uid) else { return };
        let (tw, th) = self.tile_wh(t.size);
        let is_folder = t.kids().is_some();
        let (cx, cy) = (px + tw / 2.0, py + th / 2.0);
        let b = self.block();
        let st = self.geo().step();

        // Açık klasöre girme / klasörden çıkma.
        let cur = self.parent(uid);
        let inside = b.is_some_and(|b| fy + scroll > b.y && fy + scroll < b.y + b.h) && !is_folder;
        let want = if inside { self.folder } else { None };
        let row_of = |inside: bool| -> i32 {
            let y = match &b {
                Some(b) if inside => py - b.y - b.head,
                Some(b) if py > b.y + b.h / 2.0 => py - self.pad_top() - b.h,
                _ => py - self.pad_top(),
            };
            (y / st).round() as i32
        };
        let col = ((px - self.geo().m) / st).round() as i32;
        let cols = self.cfg.cols();
        if want != cur {
            let (row, col) = (row_of(inside), col);
            let src = self.tiles_in(cur);
            let Some(i) = src.iter().position(|t| t.uid == uid) else { return };
            let mut t = src.remove(i);
            (t.col, t.row) = (col, row.max(0));
            let dst = self.tiles_in(want);
            dst.push(t);
            let base = dst.clone();
            grid::arrange(dst, uid, cols, None);
            if let Some(d) = &mut self.drag {
                (d.base, d.cell, d.applied, d.cell_t, d.merge) = (base, (col, row), (col, row), self.now, None);
            }
            return;
        }

        // Başka bir kutucuğun tam ortasında yarım saniye beklemek klasör oluşturur;
        // beklemeden bırakmak yer değiştirir.
        let over = if is_folder || cur.is_some() {
            None
        } else {
            self.tiles.iter().filter(|o| o.uid != uid).find_map(|o| {
                let (ox, oy) = o.at?;
                let (ow, oh) = self.tile_wh(o.size);
                let near = (cx - ox - ow / 2.0).abs() < ow * 0.2 && (cy - oy - oh / 2.0).abs() < oh * 0.2;
                near.then_some(o.uid)
            })
        };
        let cell = (col, row_of(cur.is_some()));
        let now = self.now;
        let mut go = false;
        if let Some(d) = &mut self.drag {
            d.over = over.map(|o| (o, d.over.filter(|x| x.0 == o).map_or(now, |x| x.1)));
            d.merge = d.over.filter(|x| now - x.1 > 0.5).map(|x| x.0);
            if cell != d.cell {
                d.cell = cell;
                d.cell_t = now;
            } else if over.is_none() && d.applied != cell && now - d.cell_t > 0.1 {
                go = true;
            }
        }
        if go {
            self.apply_cell();
        }
    }

    /// Sürüklenen kutucuğu altındaki hücreye oturtur; çevre sürükleme öncesinden hesaplanır.
    fn apply_cell(&mut self) {
        let Some(d) = &mut self.drag else { return };
        d.applied = d.cell;
        let (uid, cell, base) = (d.uid, d.cell, d.base.clone());
        let was = base.iter().find(|t| t.uid == uid).map(|t| (t.col, t.row));
        let (cur, cols) = (self.parent(uid), self.cfg.cols());
        let v = self.tiles_in(cur);
        let limit = grid::rows(&base);
        for t in v.iter_mut() {
            if t.uid == uid {
                (t.col, t.row) = (cell.0, cell.1.clamp(0, limit));
            } else if let Some(o) = base.iter().find(|o| o.uid == t.uid) {
                (t.col, t.row) = (o.col, o.row);
            }
        }
        grid::arrange(v, uid, cols, was);
    }

    fn drop_tile(&mut self) {
        // Hızlı bırakmada son hücre henüz uygulanmamış olabilir.
        if self.drag.as_ref().is_some_and(|d| d.moved && d.merge.is_none() && d.applied != d.cell) {
            self.apply_cell();
        }
        let Some(d) = self.drag.take() else { return };
        if !d.moved {
            return;
        }
        let cols = self.cfg.cols();
        if let Some(target) = d.merge {
            if let Some(i) = self.tiles.iter().position(|t| t.uid == d.uid) {
                let mut kid = self.tiles.remove(i);
                kid.at = None;
                let u = self.new_uid();
                if let Some(t) = self.tiles.iter_mut().find(|t| t.uid == target) {
                    match &mut t.what {
                        What::Folder { kids, .. } => grid::append(kids, kid, cols),
                        What::App(_) => {
                            let first = Tile::new(u, t.what.clone(), t.size);
                            let mut kids = vec![];
                            grid::append(&mut kids, first, cols);
                            grid::append(&mut kids, kid, cols);
                            t.what = What::Folder { name: tr::l("Klasör", "Folder").into(), kids };
                            if t.size == Size::Small {
                                t.size = Size::Medium;
                            }
                        }
                    }
                    grid::arrange(&mut self.tiles, target, cols, None);
                    self.edit = Some(target);
                    self.folder = Some(target);
                    self.folder_a = 0.0;
                    self.haptic();
                }
            }
        }
        self.tidy();
        if self.cfg.pack {
            grid::pack(&mut self.tiles, cols);
        }
        self.save();
        if d.merge.is_some() {
            self.reveal();
        }
    }

    // ---- zaman -------------------------------------------------------------------

    /// Bir kare ilerletir ve çizer. Animasyon sürüyorsa `true` döner.
    pub fn frame(&mut self, now: f64, clock: Clock, cv: &mut Canvas) -> bool {
        let dt = ((now - self.last) as f32).clamp(0.0, 0.034);
        self.last = now;
        self.now = now;
        if std::mem::take(&mut self.woke) {
            (self.touched, self.arrived) = (now, now);
        }
        self.clock = clock;
        self.sun();
        self.lab_step();
        self.lab.drawn += 1;
        if matches!(self.lab.on, Some((0, ..))) {
            self.touched = now;
        }
        // Tasarruf modunda ve ölçümde yalnız bu karenin ayarları değişir, kayıtlı olanlar değil.
        let own = self.worn().map(|c| std::mem::replace(&mut self.cfg, c));
        // Kilit sayfası her yeri kaplarken arkadaki hareketler kare harcamaz.
        let behind = self.update(dt);
        let page = self.lock_step(dt);
        if self.lock.is_some() {
            self.calm = page && self.lock_still();
        }
        let moving = page | (behind && (self.ring.is_some() || !self.lock_covers()));
        if self.lock_told != Some(self.cfg.lock_on) {
            self.lock_told = Some(self.cfg.lock_on);
            self.actions.push(Action::LockOn(self.cfg.lock_on));
        }
        let over = (self.cfg.over_bar, self.cfg.over_nav);
        if self.over_told != Some(over) {
            self.over_told = Some(over);
            self.actions.push(Action::Over(over.0, over.1));
        }
        if self.saving() {
            self.clock.sec = 0;
        }
        cv.shape = self.cfg.shape;
        cv.shine = self.cfg.shine == 1;
        cv.begin();
        cv.ops.append(&mut self.ops);
        crate::view::draw(self, cv);
        if cv.needs_redraw() {
            cv.begin();
            crate::view::draw(self, cv);
        }
        self.set.max = (cv.extent - self.h).max(0.0);
        self.feed.max = (cv.extent2 - self.h).max(0.0);
        self.hits.clone_from(&cv.hits);
        let moving = self.mini_out() || moving || self.ring.is_some() || (self.cfg.status && self.bar_wait().0);
        self.clock = clock;
        if let Some(c) = own {
            self.cfg = c;
        }
        moving
    }

    fn sun(&mut self) {
        // Güneşe göre koyu/açık
        if self.cfg.auto == 1 {
            let (up, down) = self.weather.as_ref().filter(|w| w.sunset > w.sunrise).map_or((420, 1140), |w| (w.sunrise, w.sunset));
            let m = self.clock.hour as u32 * 60 + self.clock.min as u32;
            let dark = m < up || m >= down;
            if dark != self.cfg.dark && self.clock.epoch_ms > 0 {
                self.cfg.dark = dark;
                self.bars();
                self.save_cfg();
            }
        }
    }

    fn update(&mut self, dt: f32) -> bool {
        let mut a = false;
        let now = self.now;
        let real = dt;
        let dt = dt / self.pace() as f32;
        if let Some(p) = &self.press {
            let hold = if self.edit.is_some() { 0.16 } else { 0.42 };
            if p.mode == Mode::Wait && now - p.t0 > hold && self.drag.is_none() {
                self.long_press();
            }
            a = true;
        }
        let panning = self.press.as_ref().is_some_and(|p| matches!(p.mode, Mode::Pan | Mode::Lift));
        if !panning {
            a |= approach(&mut self.page, self.page_to, dt, 13.0);
        }
        a |= approach(&mut self.edit_a, self.edit.is_some() as u8 as f32, dt, 16.0);
        a |= approach(&mut self.folder_a, self.folder.is_some() as u8 as f32, dt, 14.0);
        a |= approach(&mut self.jump_a, self.jump as u8 as f32, dt, 16.0);
        a |= approach(&mut self.fold_a, self.fold.is_some() as u8 as f32, dt, 16.0);
        if self.lift.is_some() {
            self.update_lift(real);
            a = true;
        }
        if let Some((_, t)) = &self.toast {
            a |= now - t < 0.4 || now - t > 2.0;
            if now - t > 2.4 {
                self.toast = None;
            }
        }
        a |= approach(&mut self.menu_a, self.menu.is_some() as u8 as f32, dt, 20.0);
        a |= approach(&mut self.settings_a, !self.stack.is_empty() as u8 as f32, dt, 12.0);
        let typing = self.typing();
        a |= approach(&mut self.kb_a, typing as u8 as f32, dt, 18.0);

        // Renk geçişi, arka plan akışı ve düzenlemede süzülen kutucuklar
        let want = self.cfg.accent(self.today());
        if want != self.acc_to {
            (self.acc_from, self.acc_to, self.acc_t) = (self.acc, want, 0.0);
        }
        if self.acc_t < 1.0 {
            self.acc_t = (self.acc_t + dt / 0.35).min(1.0);
            a = true;
        }
        self.acc = self.acc_from.mix(self.acc_to, self.acc_t);
        let hold = [0.0, 30.0, 180.0][self.cfg.motion.min(2) as usize];
        let low = self.saving();
        let flowing = self.cfg.moving_bg()
            || self.cfg.fx > 0
            || (self.cfg.app_fx > 0 && self.page.abs() < 0.99)
            || (self.cfg.photos && !self.photos.is_empty())
            || (self.cfg.mosaic && self.cfg.live && self.contacts_seen())
            || self.seen().any(|(w, _)| widgets::drifting(w));
        let gallery = self.stack.last() == Some(&Page::Gallery);
        let awake = flowing && !low && now - self.touched < hold && (self.stack.is_empty() || gallery) && !self.paused;
        let had = self.drift_v;
        approach(&mut self.drift_v, awake as u8 as f32, dt, 1.6);
        // Üstünü bir sayfa tümüyle kapattıysa arka planın yavaşlaması görünmez, hemen durur.
        let covered = self.settings_a > 0.999 && !gallery;
        if (self.drift_v < 0.01 || covered) && !awake {
            self.drift_v = 0.0;
        }
        self.drift += dt * self.drift_v;
        let drifting = had > 0.0 || awake;
        a |= self.edit.is_some() || self.seen().any(|(w, t)| widgets::busy(w, t));
        a |= approach(&mut self.turn, 1.0, dt, 14.0);
        a |= approach(&mut self.input_a, self.input.is_some() as u8 as f32, dt, 16.0);
        self.taps.retain(|t| now - t.2 < crate::fun::TAP);
        a |= !self.taps.is_empty();
        self.tend();
        a |= !self.live.wait.is_empty() && self.page < -0.01 || self.live.ai_wait.is_some() || self.live.testing || (self.stack.last() == Some(&Page::Faces) && self.cfg.live);

        self.start.max = (self.start_height() - self.h).max(0.0);
        a |= self.start.update(real);
        a |= self.list.update(real);
        a |= self.set.update(real);
        a |= self.feed.update(real);
        a |= self.resize.is_some();

        if self.drag.is_some() {
            self.update_drag(real);
            a = true;
        }
        a |= self.settle(dt);
        a |= self.flips(dt);

        if let Some(t) = &mut self.tilt {
            a |= approach(&mut t.amt, t.on as u8 as f32, dt, if t.on { 30.0 } else { 14.0 });
            if !t.on && t.amt == 0.0 {
                self.tilt = None;
            }
        }
        let pace = self.pace();
        match &mut self.trans {
            Trans::None => {}
            Trans::Out { t0, act, .. } => {
                a = true;
                if now - *t0 > OUT * pace {
                    let act = act.clone();
                    self.actions.push(act);
                    self.trans = Trans::Hidden { since: now };
                }
            }
            // Uygulama açılamadıysa ekran boş kalmasın.
            Trans::Hidden { since } => {
                a |= !self.paused;
                if !self.paused && now - *since > 1.6 {
                    self.trans = Trans::In { t0: now };
                }
            }
            Trans::In { t0 } => {
                a = true;
                if *t0 < 0.0 {
                    *t0 = now;
                } else if now - *t0 > IN * pace {
                    self.trans = Trans::None;
                }
            }
        }
        self.mini_place();
        a |= self.in_mini() && self.mini.borrow().as_ref().is_some_and(|r| r.wake_at <= now + 0.004);
        a |= self.shop.busy.is_some() && self.shown == Page::Goods && !self.stack.is_empty();
        self.calm = !a && drifting;
        a || drifting
    }

    fn settle(&mut self, dt: f32) -> bool {
        let b = self.block();
        let k = 1.0 - (-dt * 17.0).exp();
        let mut a = false;
        let drag = self.drag.as_ref().filter(|d| d.moved).map(|d| (d.uid, d.dx, d.dy));
        let finger = self.press.as_ref().map(|p| (p.x, p.y));
        let scroll = self.start.shown();
        let mut list = std::mem::take(&mut self.tiles);
        let mut one = |t: &mut Tile, inside: bool| {
            if let (Some((u, dx, dy)), Some((x, y))) = (drag, finger) {
                if u == t.uid {
                    t.at = Some((x - dx, y - dy + scroll));
                    return;
                }
            }
            // Boy: boyutlandırılırken parmağı izler, sonra hücreye oturur.
            let full = self.tile_wh(t.size);
            if self.resize.as_ref().is_none_or(|z| z.uid != t.uid || !z.moved) {
                match &mut t.wh {
                    Some(w) if (w.0 - full.0).abs() + (w.1 - full.1).abs() > 0.8 => {
                        *w = (w.0 + (full.0 - w.0) * k, w.1 + (full.1 - w.1) * k);
                        a = true;
                    }
                    w => *w = Some(full),
                }
            }
            let to = self.cell_at(&b, inside, t.col, t.row);
            match &mut t.at {
                // Klasör açılıp kapanırken alttaki kutucuklar gecikmeden kayar.
                Some(p) => {
                    let (dx, dy) = (to.0 - p.0, to.1 - p.1);
                    if dx.abs() + dy.abs() < 0.6 {
                        *p = to;
                    } else {
                        *p = (p.0 + dx * k, p.1 + dy * k);
                        a = true;
                    }
                }
                None => t.at = Some(to),
            }
        };
        for t in list.iter_mut() {
            let open = Some(t.uid) == self.folder;
            one(t, false);
            if let What::Folder { kids, .. } = &mut t.what {
                for c in kids.iter_mut() {
                    if open { one(c, true) } else { c.at = None }
                }
            }
        }
        self.tiles = list;
        a
    }

    fn live(&self, t: &Tile) -> bool {
        self.back_of(t).is_some()
    }

    fn flips(&mut self, dt: f32) -> bool {
        let now = self.now;
        let quiet = self.edit.is_some() || self.page.abs() > 0.99 || !self.stack.is_empty();
        let low = self.saving();
        // Ana sayfaya varınca soldan sağa, yukarıdan aşağı bir dalga geçer.
        let ready = now - self.arrived > 0.5 && !quiet && self.arrived > 0.0;
        let wave = ready && self.cfg.wave && self.cfg.motion > 0;
        if ready {
            self.arrived = -9.0;
        }
        let (sc, h) = (self.start.shown(), self.h);
        let gap: f64 = [16.0, 9.0, 5.0][self.cfg.tempo.min(2) as usize];
        let mut list = std::mem::take(&mut self.tiles);
        let mut a = false;
        let mut one = |t: &mut Tile| {
            if wave && t.at.is_some_and(|p| p.1 - sc < h && p.1 - sc > -300.0) {
                t.next_flip = now + 0.05 + (t.col as f64 * 0.09 + (t.row as f64 - (sc / 260.0) as f64).max(0.0) * 0.12);
            }
            let live = self.live(t);
            if !live || quiet || (low && t.flip_to == 0.0) {
                t.flip_to = 0.0;
            } else if t.next_flip == 0.0 && self.back_of(t) != Some(Back::Notif) {
                // Bilgi kutucukları açılışta değil, birer birer ve sırayla döner.
                t.next_flip = now + 1.5 + ((t.uid * 7919) % 70) as f64 / 10.0;
            } else if now >= t.next_flip {
                t.flip_to = 1.0 - t.flip_to;
                // Kutucuklar aynı anda dönmesin diye uid'ye göre dağıtılır.
                let urgent = self.back_of(t) == Some(Back::Notif);
                // Arka yüz kısa, ön yüz uzun kalır.
                let stay = if t.flip_to > 0.5 { gap * 0.55 } else { gap };
                t.next_flip = now + if urgent { stay.min(5.0) } else { stay } + ((t.uid * 7919) % 60) as f64 / 60.0 * gap * 0.8;
            }
            let step = dt / 0.62;
            if t.flip != t.flip_to {
                t.flip = if t.flip < t.flip_to { (t.flip + step).min(t.flip_to) } else { (t.flip - step).max(t.flip_to) };
                a = true;
            }
        };
        for t in list.iter_mut() {
            one(t);
            if let What::Folder { kids, .. } = &mut t.what {
                kids.iter_mut().for_each(&mut one);
            }
        }
        self.tiles = list;
        // Galeri kutucuğundaki geçiş
        a || (!quiet && !low && self.photos.len() > 1 && self.cfg.photos && now % 7.0 < 0.8)
    }

    /// Yalnızca arka plan akıyorsa `true`: 30 kare/sn yeter, telefon ısınmaz.
    pub fn calm(&self) -> bool {
        self.calm
    }

    /// Hiçbir şey hareket etmiyorken bir sonraki kareye kadar beklenecek süre (sn).
    pub fn idle(&self) -> f64 {
        if let Some((_, t)) = &self.toast {
            return (2.05 - (self.now - t)).clamp(0.01, 2.0);
        }
        let low = self.saving();
        if self.ring.is_none() && self.lock_covers() {
            // Kilit ekranında yalnız dakika ve çalan parça izlenir.
            let w = 60.05 - self.clock.sec as f64;
            return if self.guard.track.is_some() && !self.paused { w.min(2.05) } else { w }.max(0.01);
        }
        let bar = if self.cfg.status { self.bar_wait().1 } else { 60.0 };
        let mut w = bar.min(60.05 - self.clock.sec as f64).min(self.lab_wait());
        if self.stack.is_empty() && self.page.abs() < 0.99 && self.seen().any(|(w, t)| widgets::ticking(w, t) && !(low && widgets::clockwork(w))) {
            w = w.min(1.002 - self.clock.epoch_ms.rem_euclid(1000) as f64 / 1000.0);
        }
        if self.page.abs() < 0.99 && self.stack.is_empty() && self.edit.is_none() {
            let all = self.tiles.iter().chain(self.tiles.iter().filter_map(|t| t.kids()).flatten());
            for t in all.filter(|t| (!low || t.flip_to > 0.0) && self.live(t)) {
                w = w.min(t.next_flip - self.now);
            }
            if self.arrived > 0.0 && !low {
                w = w.min(self.arrived + 0.52 - self.now);
            }
            if self.photos.len() > 1 && self.cfg.photos && !low {
                w = w.min(7.0 - self.now % 7.0);
            }
        }
        if self.in_mini() {
            w = w.min(self.mini.borrow().as_ref().map_or(60.0, |r| r.wake_at - self.now));
        }
        if !low {
            w = w.min(self.next_net());
        }
        w.clamp(0.01, 60.0)
    }
}
