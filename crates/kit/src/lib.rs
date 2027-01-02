//! WinKaroid içinde çalışan uygulamalar için kit. Uygulama Rust ile yazılır, WASM'a derlenir ve
//! WinKaroid'in kapalı kutusunda çalışır: dosyalara, bildirimlere ya da ağa kendiliğinden erişemez.
//! Ölçüler dp'dir; yazının `y` değeri taban çizgisidir.
pub type Color = u32;
/// 0xRRGGBB, saydamlık 0..1
pub const fn rgb(hex: u32) -> Color {
    hex << 8 | 0xff
}
pub fn fade(c: Color, a: f32) -> Color {
    c & !0xff | ((c & 0xff) as f32 * a.clamp(0.0, 1.0)) as u32
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let f = |s: u32| {
        let (x, y) = ((a >> s & 0xff) as f32, (b >> s & 0xff) as f32);
        ((x + (y - x) * t.clamp(0.0, 1.0)) as u32) << s
    };
    f(24) | f(16) | f(8) | f(0)
}
pub const WHITE: Color = 0xffff_ffff;
pub const BLACK: Color = 0x0000_00ff;

mod sys {
    #[link(wasm_import_module = "wk")]
    extern "C" {
        pub fn fill(x: f32, y: f32, w: f32, h: f32, c: u32);
        pub fn tile(x: f32, y: f32, w: f32, h: f32, cut: f32, c: u32);
        pub fn disc(x: f32, y: f32, r: f32, c: u32);
        pub fn ring(x: f32, y: f32, r: f32, t: f32, c: u32);
        pub fn line(x: f32, y: f32, x1: f32, y1: f32, t: f32, c: u32);
        pub fn poly(p: *const [f32; 2], n: usize, c: u32);
        pub fn text(p: *const u8, n: usize, x: f32, y: f32, z: f32, bold: u32, c: u32, max: f32) -> f32;
        pub fn measure(p: *const u8, n: usize, z: f32, bold: u32) -> f32;
        pub fn para(p: *const u8, n: usize, x: f32, y: f32, z: f32, bold: u32, c: u32, max: f32, lines: u32) -> u32;
        pub fn icon(name: *const u8, n: usize, x: f32, y: f32, z: f32, c: u32);
        pub fn clip(x: f32, y: f32, w: f32, h: f32);
        pub fn unclip();
        pub fn num(k: u32) -> f64;
        pub fn wake(s: f32);
        pub fn haptic();
        pub fn close();
        pub fn get(k: *const u8, kn: usize, p: *mut u8, cap: usize) -> i32;
        pub fn set(k: *const u8, kn: usize, p: *const u8, n: usize);
        pub fn ask(id: u32, kind: u32, t: *const u8, tn: usize, h: *const u8, hn: usize);
        pub fn open(p: *const u8, n: usize);
        pub fn toast(p: *const u8, n: usize);
        pub fn copy(p: *const u8, n: usize);
        pub fn fetch(id: u32, p: *const u8, n: usize);
        pub fn radio(p: *const u8, n: usize);
        pub fn alarm(k: u32, a: u32, b: u32, p: *const u8, n: usize);
        pub fn station(p: *const u8, n: usize, t: *const u8, tn: usize);
        pub fn alarms(p: *const u8, n: usize);
        pub fn tone(p: *const u8, n: usize);
        pub fn board(k: *const u8, kn: usize, c: u32, p: *const u8, n: usize);
        pub fn pin(k: *const u8, kn: usize);
        pub fn permit(bits: u32);
        pub fn locate();
        pub fn country(p: *mut u8, cap: usize) -> i32;
        pub fn share(p: *const u8, n: usize);
        pub fn city(p: *mut u8, cap: usize) -> i32;
        pub fn image(slot: u32, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, a: f32);
        pub fn raw(slot: u32, p: *const u8, w: u32, h: u32);
        pub fn rates(p: *mut u8, cap: usize) -> i32;
        pub fn media(cmd: u32, slot: u32, id: i64, size: u32, p: *const u8, n: usize);
        pub fn web(cmd: u32, p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

pub fn lang(tr: &'static str, en: &'static str) -> &'static str {
    if unsafe { sys::num(7) } > 0.0 { en } else { tr }
}
/// Saniye; yalnız ilerler
pub fn now() -> f64 {
    unsafe { sys::num(4) }
}
pub fn random() -> u32 {
    unsafe { sys::num(10) as u32 }
}
pub fn haptic() {
    unsafe { sys::haptic() }
}
/// Uygulamayı kapatır.
pub fn close() {
    unsafe { sys::close() }
}
/// `s` saniye sonra yeniden çizilsin; 0: kesintisiz canlandırma
pub fn wake(s: f32) {
    unsafe { sys::wake(s) }
}
/// Uygulamanın kendi küçük deposu (toplam 256 KB); telefonda kalır.
pub fn load(key: &str) -> Option<String> {
    let mut v = vec![0u8; 4096];
    loop {
        let n = unsafe { sys::get(key.as_ptr(), key.len(), v.as_mut_ptr(), v.len()) };
        let n = usize::try_from(n).ok()?;
        if n <= v.len() {
            v.truncate(n);
            return String::from_utf8(v).ok();
        }
        v = vec![0; n];
    }
}
pub fn store(key: &str, v: &str) {
    unsafe { sys::set(key.as_ptr(), key.len(), v.as_ptr(), v.len()) }
}
/// Klavyeyi açar; sonuç `App::text` ile gelir. `address`: web adresi klavyesi
pub fn ask(id: u32, address: bool, text: &str, hint: &str) {
    unsafe { sys::ask(id, address as u32, text.as_ptr(), text.len(), hint.as_ptr(), hint.len()) }
}
/// Tam sayfa adres ve arama girişi, yazdıkça önerilerle. `engine`: WinKaroid'in motor sırası
pub fn ask_web(id: u32, text: &str, engine: u32) {
    unsafe { sys::ask(id, 10 + engine, text.as_ptr(), text.len(), "".as_ptr(), 0) }
}
/// Adresi telefondaki başka bir uygulamada açar.
pub fn open(url: &str) {
    unsafe { sys::open(url.as_ptr(), url.len()) }
}
pub fn toast(s: &str) {
    unsafe { sys::toast(s.as_ptr(), s.len()) }
}

/// Panoya kopyalar.
pub fn copy(s: &str) {
    unsafe { sys::copy(s.as_ptr(), s.len()) }
}
/// Uzun yazı ister; sonucu `App::text` ile gelir.
pub fn ask_long(id: u32, text: &str, hint: &str) {
    unsafe { sys::ask(id, 2, text.as_ptr(), text.len(), hint.as_ptr(), hint.len()) }
}
/// Bildirimdeki `hosts` sunucularından metin ister; sonucu `App::got` ile gelir.
pub fn fetch(id: u32, url: &str) {
    unsafe { sys::fetch(id, url.as_ptr(), url.len()) }
}
/// İnternet yayınını çalar (`""`: durdurur); uygulama kapansa da sürer. Durumu `radio_state`.
pub fn radio(url: &str) {
    unsafe { sys::radio(url.as_ptr(), url.len()) }
}
/// Yayını çalar: satır satır yedek adresler ve istasyonun adı
pub fn station(urls: &str, name: &str) {
    unsafe { sys::station(urls.as_ptr(), urls.len(), name.as_ptr(), name.len()) }
}
/// WinKaroid'in çalacağı alarmların bütün listesi; biçimi `karo_core::alarms` içinde
pub fn alarms(list: &str) {
    unsafe { sys::alarms(list.as_ptr(), list.len()) }
}
/// Telefonun ses seçicisi; sonucu `App::live` ile gelir.
pub fn pick_tone(now: &str) {
    unsafe { sys::tone(now.as_ptr(), now.len()) }
}
/// Ana sayfadaki karonun yazısı. `key` boşsa uygulamanın kendi karosu; `color` 0 ise tema rengi. Yazı boşsa kaldırır.
pub fn board(key: &str, color: Color, title: &str, text: &str) {
    let s = if title.is_empty() && text.is_empty() { String::new() } else { format!("{}\n{text}", title.replace('\n', " ")) };
    unsafe { sys::board(key.as_ptr(), key.len(), color, s.as_ptr(), s.len()) }
}
/// Ana sayfaya karo ekler; dokununca `Live::Open(key)` gelir.
pub fn pin(key: &str) {
    unsafe { sys::pin(key.as_ptr(), key.len()) }
}
/// İzinler: `need` WinKaroid'in izinleridir, bir kez verilir.
pub mod need {
    pub const NOTIFY: u32 = 1;
    pub const OVERLAY: u32 = 2;
    pub const EXACT: u32 = 4;
    pub const PLACE: u32 = 8;
    pub const AWAKE: u32 = 64;
    pub const FULL: u32 = 128;
}
pub fn allowed(bits: u32) -> bool {
    unsafe { sys::num(15) as u32 & bits == bits }
}
pub fn permit(bits: u32) {
    unsafe { sys::permit(bits) }
}
/// Bulunulan yeri ister (izin yoksa sorar); `Live::Place` ile gelir.
pub fn locate() {
    unsafe { sys::locate() }
}
/// `city()` bulunulan yeri mi gösteriyor
pub fn here() -> bool {
    unsafe { sys::num(14) > 0.0 }
}
/// İki harfli ülke kodu (ör. "TR")
pub fn country() -> Option<String> {
    let mut v = vec![0u8; 8];
    let n = unsafe { sys::country(v.as_mut_ptr(), v.len()) };
    v.truncate(n.max(0) as usize);
    String::from_utf8(v).ok().filter(|s| s.len() == 2)
}
/// Kullanıcının WinKaroid'deki seçimleri: 12 saat düzeni, Fahrenhayt
pub fn half_day() -> bool {
    unsafe { sys::num(16) > 0.0 }
}
pub fn fahrenheit() -> bool {
    unsafe { sys::num(17) > 0.0 }
}
/// Tasarruf modu açık: süs hareketleri çizilmemeli
pub fn saver() -> bool {
    unsafe { sys::num(9) > 0.0 }
}
/// 0 durdu, 1 bağlanıyor, 2 çalıyor, 3 açılamadı
pub fn radio_state() -> u32 {
    unsafe { sys::num(13) as u32 }
}
/// Telefonun saat uygulamasına alarm kurar.
pub fn alarm(hour: u32, min: u32, name: &str) {
    unsafe { sys::alarm(0, hour, min, name.as_ptr(), name.len()) }
}
/// Telefonun saat uygulamasında geri sayım başlatır.
pub fn countdown(secs: u32, name: &str) {
    unsafe { sys::alarm(1, secs, 0, name.as_ptr(), name.len()) }
}
pub fn show_alarms() {
    unsafe { sys::alarm(2, 0, 0, core::ptr::null(), 0) }
}
/// Yazıyı Android'in paylaşma penceresine verir.
pub fn share(s: &str) {
    unsafe { sys::share(s.as_ptr(), s.len()) }
}
/// WinKaroid'de seçili şehir: (ad, enlem, boylam)
pub fn city() -> Option<(String, f64, f64)> {
    let mut v = vec![0u8; 200];
    let n = unsafe { sys::city(v.as_mut_ptr(), v.len()) };
    v.truncate(n.max(0) as usize);
    let s = String::from_utf8(v).ok()?;
    let mut p = s.split(';');
    Some((p.next()?.into(), p.next()?.parse().ok()?, p.next()?.parse().ok()?))
}
/// Döviz kurları: (tarih, [(para, 1 avro kaç eder)]). Henüz yoksa WinKaroid ister, sonraki karelerde gelir.
pub fn rates() -> Option<(String, Vec<(String, f64)>)> {
    let mut v = vec![0u8; 4096];
    let n = unsafe { sys::rates(v.as_mut_ptr(), v.len()) };
    v.truncate(n.max(0) as usize);
    let s = String::from_utf8(v).ok()?;
    let (day, list) = s.split_once(';')?;
    Some((day.into(), list.split(';').filter_map(|x| x.split_once(' ')).filter_map(|(k, n)| Some((k.to_string(), n.parse().ok()?))).collect()))
}
/// Telefonda VPN açık mı
pub fn vpn() -> bool {
    unsafe { sys::num(11) > 0.0 }
}
/// Yerel saat, 0..24 (ör. 13.5)
pub fn hour() -> f32 {
    unsafe { sys::num(12) as f32 }
}
/// Şu an, 1970'ten beri milisaniye (UTC)
pub fn epoch() -> f64 {
    unsafe { sys::num(5) }
}

/// Fotoğraf arşivi; yalnız bildiriminde "photos" izni olan uygulamalarda çalışır. Sonuçlar `App::media` ile gelir.
pub mod media {
    use super::sys;
    fn cmd(k: u32, slot: u32, id: i64, size: u32, s: &str) {
        unsafe { sys::media(k, slot, id, size, s.as_ptr(), s.len()) }
    }
    pub fn list() {
        cmd(0, 0, 0, 0, "")
    }
    pub fn permit() {
        cmd(7, 0, 0, 0, "")
    }
    /// Resmi `slot` yerine açar. `ops`: düzenleme işleri (ör. "r90 b20")
    pub fn load(slot: u32, id: i64, size: u32, ops: &str) {
        cmd(1, slot, id, size, ops)
    }
    pub fn share(id: i64) {
        cmd(2, 0, id, 0, "")
    }
    pub fn delete(id: i64) {
        cmd(3, 0, id, 0, "")
    }
    pub fn attach(id: i64) {
        cmd(4, 0, id, 0, "")
    }
    pub fn open(id: i64) {
        cmd(5, 0, id, 0, "")
    }
    pub fn save(id: i64, ops: &str) {
        cmd(6, 0, id, 0, ops)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Media {
    /// Her satır: kimlik, tür (1 resim, 3 video), yerel saniye, en, boy, süre (ms), bayt, albüm, ad; sekmeyle ayrılır
    List(String),
    /// Resim geldi: yer, kimlik, en, boy (en 0: açılamadı)
    Image(u32, i64, f32, f32),
    Saved(bool),
    /// 0: izin yok, 1: var, 2: yalnız seçilenler
    Access(u32),
}

/// Web sayfası alanı; yalnız bildiriminde "web" izni olan uygulamalarda çalışır.
pub mod web {
    use super::sys;
    fn cmd(k: u32, s: &str) {
        unsafe { sys::web(k, s.as_ptr(), s.len(), 0.0, 0.0, 0.0, 0.0) }
    }
    pub fn load(url: &str) {
        cmd(0, url)
    }
    pub fn place(r: super::Rect) {
        unsafe { sys::web(1, std::ptr::null(), 0, r.x, r.y, r.w, r.h) }
    }
    pub fn hide() {
        cmd(2, "")
    }
    pub fn back() {
        cmd(3, "")
    }
    pub fn forward() {
        cmd(4, "")
    }
    pub fn reload() {
        cmd(5, "")
    }
    pub fn stop() {
        cmd(6, "")
    }
    /// Çerezler, geçmiş, önbellek ve sitelerin sakladığı her şey silinir.
    pub fn erase() {
        cmd(7, "")
    }
    /// Sayfada bul; boş yazı aramayı kapatır, "\n" sonrakine gider
    pub fn find(s: &str) {
        cmd(8, s)
    }
    /// Seçenekler: her harf bir ayar. j: JavaScript, c: çerez, t: izleyici engelle, d: masaüstü görünümü, n: koyu tema, i: resimsiz, 1..5: yazı boyu
    pub fn options(s: &str) {
        cmd(9, s)
    }
    pub fn download(url: &str) {
        cmd(10, url)
    }
    /// Sekmeye geçer, yoksa açar. Sonraki komutlar ve haberler bu sekmenindir.
    pub fn tab(id: u32) {
        cmd(11, &id.to_string())
    }
    pub fn close_tab(id: u32) {
        cmd(12, &id.to_string())
    }
    /// Android'in paylaşma penceresi
    pub fn share(s: &str) {
        cmd(13, s)
    }
    /// Düzenleme sayfasını açar; ağa bağlanamaz. Sayfa `prompt(başlık, yazı)` ile seslenir: `Live::Page`.
    pub fn edit(html: &str) {
        cmd(17, html)
    }
    /// Düzenleme sayfasında betiği işletir; sonucu (JSON) `Live::Page("", …)` ile gelir.
    pub fn pull(js: &str) {
        cmd(19, js)
    }
    pub fn keys() {
        cmd(18, "")
    }
    /// Betiği öndeki sayfada çalıştırır.
    pub fn script(js: &str) {
        cmd(15, js)
    }
    /// Öndeki sayfanın küçük resmini `slot` yerine ister; `App::media` ile gelir.
    pub fn shot(slot: u32) {
        cmd(16, &slot.to_string())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Web {
    Start(String),
    Done(String),
    Progress(u32),
    Title(String),
    /// Bu oturumda engellenen izleyici sayısı
    Blocked(u32),
    /// Geri (1) ve ileri (2) gidilebilir mi
    Nav(u32),
    /// Sayfa başka uygulama açmak istiyor
    Outside(String),
    Download(String),
    Failed(String),
    Found(u32),
    /// Bağlantıya (`false`) ya da resme (`true`) basılı tutuldu
    Held(bool, String),
    /// Site simgesi: 32x32 RGBA, base64
    Icon(String),
    /// Sayfa görünmeye başladı; betikler çalışabilir
    /// `true`: telefon eski, koyu sayfayı uygulama kendisi yapmalı
    Ready(bool),
    /// Sayfa kendi içinde adres değiştirdi (YouTube gibi)
    Url(String),
    /// WinKaroid'in başka yerinden açılan adres
    Open(String),
}

/// WinKaroid'den haberler
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    /// Bulunulan yer; `Err`: 1 izin yok, 2 telefonun konumu kapalı
    Place(Result<(String, f64, f64), u32>),
    /// Seçilen ses: (adres, ad); adres "-" ise sessiz
    Tone(String, String),
    /// Alarm çalmaya başladı ya da sustu
    Ring(bool),
    /// Ana sayfadaki karosundan açıldı
    Open(String),
    /// Düzenleme sayfası seslendi: (başlık, yazı)
    Page(String, String),
    /// Düzenleme sayfası bellekten atıldı, yeniden açılmalı
    Lost,
}

pub mod json;
pub mod wp;

/// Bir karelik çizim ve dokunma alanları
pub struct Ui {
    pub w: f32,
    pub h: f32,
    /// Durum çubuğunun altı ve alt tuşların üstü
    pub top: f32,
    pub bottom: f32,
    pub accent: Color,
    pub dark: bool,
    pub fg: Color,
    pub bg: Color,
    pub dim: Color,
    /// Kaymış içerik için: dokunma alanlarına da uygulanır
    hits: Vec<(Rect, u32)>,
    down: Option<u32>,
}
impl Ui {
    pub fn fill(&mut self, r: Rect, c: Color) {
        unsafe { sys::fill(r.x, r.y, r.w, r.h, c) }
    }
    /// Köşesi temaya uygun kutu
    pub fn tile(&mut self, r: Rect, cut: f32, c: Color) {
        unsafe { sys::tile(r.x, r.y, r.w, r.h, cut, c) }
    }
    pub fn frame(&mut self, r: Rect, t: f32, c: Color) {
        self.fill(Rect::new(r.x, r.y, r.w, t), c);
        self.fill(Rect::new(r.x, r.y + r.h - t, r.w, t), c);
        self.fill(Rect::new(r.x, r.y + t, t, r.h - 2.0 * t), c);
        self.fill(Rect::new(r.x + r.w - t, r.y + t, t, r.h - 2.0 * t), c);
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: Color) {
        unsafe { sys::disc(x, y, r, c) }
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, t: f32, c: Color) {
        unsafe { sys::ring(x, y, r, t, c) }
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), t: f32, c: Color) {
        unsafe { sys::line(a.0, a.1, b.0, b.1, t, c) }
    }
    /// Dışbükey çokgen, en çok 128 köşe
    pub fn image(&mut self, slot: u32, r: Rect, uv: [f32; 4], a: f32) {
        unsafe { sys::image(slot, r.x, r.y, r.w, r.h, uv[0], uv[1], uv[2], uv[3], a) }
    }
    /// Resmi alanı dolduracak şekilde, ortasından kırparak çizer. `w, h`: resmin boyu
    pub fn cover(&mut self, slot: u32, r: Rect, w: f32, h: f32, a: f32) {
        let k = (r.w / w.max(1.0)).max(r.h / h.max(1.0));
        let (u, v) = ((1.0 - r.w / (w * k)) / 2.0, (1.0 - r.h / (h * k)) / 2.0);
        self.image(slot, r, [u, v, 1.0 - u, 1.0 - v], a);
    }
    /// Kendi küçük resmin (RGBA, en çok 256x256); yalnız çizim sırasında
    pub fn raw(&mut self, slot: u32, w: u32, h: u32, rgba: &[u8]) {
        if rgba.len() == (w * h * 4) as usize {
            unsafe { sys::raw(slot, rgba.as_ptr(), w, h) }
        }
    }
    pub fn poly(&mut self, p: &[[f32; 2]], c: Color) {
        unsafe { sys::poly(p.as_ptr(), p.len(), c) }
    }
    pub fn text(&mut self, s: &str, x: f32, y: f32, z: f32, bold: bool, c: Color, max: f32) -> f32 {
        unsafe { sys::text(s.as_ptr(), s.len(), x, y, z, bold as u32, c, max) }
    }
    pub fn measure(&mut self, s: &str, z: f32, bold: bool) -> f32 {
        unsafe { sys::measure(s.as_ptr(), s.len(), z, bold as u32) }
    }
    pub fn center(&mut self, s: &str, x: f32, y: f32, z: f32, bold: bool, c: Color, max: f32) {
        let w = self.measure(s, z, bold).min(max);
        self.text(s, x - w / 2.0, y, z, bold, c, max);
    }
    /// Satırlara böler; kullanılan satır sayısını döndürür.
    pub fn para(&mut self, s: &str, x: f32, y: f32, z: f32, c: Color, max: f32, lines: u32) -> u32 {
        unsafe { sys::para(s.as_ptr(), s.len(), x, y, z, 0, c, max, lines) }
    }
    /// Material Symbols adı, WinKaroid'de bulunanlar (ör. "search")
    pub fn icon(&mut self, name: &str, x: f32, y: f32, z: f32, c: Color) {
        unsafe { sys::icon(name.as_ptr(), name.len(), x, y, z, c) }
    }
    pub fn clip(&mut self, r: Rect) {
        unsafe { sys::clip(r.x, r.y, r.w, r.h) }
    }
    pub fn unclip(&mut self) {
        unsafe { sys::unclip() }
    }
    /// Dokunma alanı; sonra eklenen üsttedir. Basılıysa `true` döner.
    pub fn hit(&mut self, r: Rect, id: u32) -> bool {
        self.hits.push((r, id));
        self.down == Some(id)
    }
    /// Lumia tarzı çerçeveli düğme
    pub fn button(&mut self, r: Rect, s: &str, id: u32) {
        let on = self.hit(r, id);
        let (fg, bg) = (self.fg, self.bg);
        if on {
            self.fill(r, fg);
        } else {
            self.frame(r, 1.8, fg);
        }
        self.center(s, r.cx(), r.cy() + 6.0, 17.0, false, if on { bg } else { fg }, r.w - 10.0);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

pub trait App {
    fn new() -> Self;
    fn draw(&mut self, ui: &mut Ui);
    /// `Ui::hit` ile verilen alana dokunuldu
    fn tap(&mut self, _id: u32) {}
    /// Ham dokunuş; `dx, dy` önceki noktadan farktır
    fn touch(&mut self, _k: Touch, _x: f32, _y: f32, _dx: f32, _dy: f32) {}
    /// Geri tuşu; `false` dönerse uygulama kapanır
    fn back(&mut self) -> bool {
        false
    }
    fn text(&mut self, _id: u32, _s: String) {}
    fn web(&mut self, _e: Web) {}
    fn media(&mut self, _e: Media) {}
    /// `fetch` sonucu: metin ya da hata yazısı
    fn got(&mut self, _id: u32, _r: Result<String, String>) {}
    /// Yayının durumu değişti
    fn radio(&mut self, _n: u32) {}
    fn live(&mut self, _e: Live) {}
    /// İki parmakla büyütme: önceki ölçeğe oran
    fn pinch(&mut self, _k: f32) {}
}

/// Kit ile WinKaroid arasındaki bağ; `app!` kullanır.
pub struct Shell<A> {
    pub app: A,
    hits: Vec<(Rect, u32)>,
    down: Option<u32>,
    at: (f32, f32),
    from: (f32, f32),
}
impl<A: App> Shell<A> {
    pub fn new() -> Shell<A> {
        std::panic::set_hook(Box::new(|p| toast(&p.to_string())));
        Shell { app: A::new(), hits: vec![], down: None, at: (0.0, 0.0), from: (0.0, 0.0) }
    }
    pub fn frame(&mut self) {
        let n = |k| unsafe { sys::num(k) };
        let dark = n(6) > 0.0;
        let (fg, bg) = if dark { (WHITE, BLACK) } else { (rgb(0x111111), WHITE) };
        let mut ui = Ui {
            w: n(0) as f32, h: n(1) as f32, top: n(2) as f32, bottom: n(3) as f32, accent: n(8) as u32, dark, fg, bg, dim: fade(fg, 0.62),
            hits: std::mem::take(&mut self.hits), down: self.down,
        };
        ui.hits.clear();
        self.app.draw(&mut ui);
        self.hits = ui.hits;
    }
    pub fn touch(&mut self, k: u32, x: f32, y: f32) {
        if k == 4 {
            self.down = None;
            return self.app.pinch(x);
        }
        let hit = || self.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1);
        let k = [Touch::Down, Touch::Move, Touch::Up, Touch::Cancel][k.min(3) as usize];
        let (dx, dy) = if k == Touch::Down { (0.0, 0.0) } else { (x - self.at.0, y - self.at.1) };
        self.at = (x, y);
        let mut tap = None;
        match k {
            Touch::Down => (self.down, self.from) = (hit(), (x, y)),
            Touch::Move if (x - self.from.0).hypot(y - self.from.1) > 10.0 => self.down = None,
            Touch::Move => {}
            Touch::Up => tap = self.down.take().filter(|d| hit() == Some(*d)),
            Touch::Cancel => self.down = None,
        }
        self.app.touch(k, x, y, dx, dy);
        if let Some(t) = tap {
            self.app.tap(t);
        }
    }
    pub fn web(&mut self, k: u32, n: u32, s: String) {
        let m = match k {
            20 => Media::List(s),
            21 => {
                let v: Vec<&str> = s.split(' ').collect();
                let f = |i: usize| v.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                Media::Image(n, v[0].parse().unwrap_or(0), f(1), f(2))
            }
            22 => Media::Saved(n > 0),
            23 => Media::Access(n),
            30 => {
                let r = match s.strip_prefix('1') {
                    Some(b) => Ok(b.to_string()),
                    None => Err(s.get(1..).unwrap_or("").to_string()),
                };
                return self.app.got(n, r);
            }
            31 => return self.app.radio(n),
            16 => return self.app.live(Live::Lost),
            17 => {
                let (a, b) = s.split_once('\n').unwrap_or((&s, ""));
                return self.app.live(Live::Page(a.into(), b.into()));
            }
            18 => return self.app.live(Live::Page(String::new(), s)),
            32 => {
                let p: Vec<&str> = s.split(';').collect();
                let at = |i: usize| p.get(i).and_then(|x| x.parse::<f64>().ok());
                return self.app.live(Live::Place(match (at(1), at(2)) {
                    (Some(a), Some(b)) => Ok((p[0].into(), a, b)),
                    _ => Err(n),
                }));
            }
            33 => {
                let (a, b) = s.split_once('\n').unwrap_or((&s, ""));
                return self.app.live(Live::Tone(a.into(), b.into()));
            }
            34 => return self.app.live(Live::Ring(n > 0)),
            35 => return self.app.live(Live::Open(s)),
            _ => return self.news(k, n, s),
        };
        self.app.media(m);
    }
    fn news(&mut self, k: u32, n: u32, s: String) {
        self.app.web(match k {
            0 => Web::Start(s),
            1 => Web::Done(s),
            2 => Web::Progress(n),
            3 => Web::Title(s),
            4 => Web::Blocked(n),
            5 => Web::Nav(n),
            6 => Web::Outside(s),
            7 => Web::Download(s),
            8 => Web::Failed(s),
            9 => Web::Found(n),
            11 => Web::Icon(s),
            13 => Web::Ready(n > 0),
            15 => Web::Url(s),
            14 => Web::Open(s),
            _ => Web::Held(n > 0, s),
        });
    }
}
impl<A: App> Default for Shell<A> {
    fn default() -> Self {
        Self::new()
    }
}

/// WinKaroid yazıyı `wk_alloc` ile ayrılan yere koyar; buradan geri alınır.
///
/// # Safety
/// `p`, `wk_alloc(n)` sonucudur ve yalnız bir kez verilir.
pub unsafe fn take(p: *mut u8, n: usize) -> String {
    String::from_utf8_lossy(&Vec::from_raw_parts(p, n, n.max(1))).into_owned()
}
pub fn alloc(n: usize) -> *mut u8 {
    let mut v = std::mem::ManuallyDrop::new(Vec::<u8>::with_capacity(n.max(1)));
    // `take` kapasiteyi n sayar.
    v.shrink_to(n.max(1));
    v.as_mut_ptr()
}

/// Uygulamayı WinKaroid'e açar: `karo_kit::app!(Uygulamam);`
#[macro_export]
macro_rules! app {
    ($t:ty) => {
        thread_local! {
            static SHELL: std::cell::RefCell<$crate::Shell<$t>> = std::cell::RefCell::new($crate::Shell::new());
        }
        #[no_mangle]
        pub extern "C" fn wk_alloc(n: usize) -> *mut u8 {
            $crate::alloc(n)
        }
        #[no_mangle]
        pub extern "C" fn wk_frame() {
            SHELL.with_borrow_mut(|s| s.frame())
        }
        #[no_mangle]
        pub extern "C" fn wk_touch(k: u32, x: f32, y: f32) {
            SHELL.with_borrow_mut(|s| s.touch(k, x, y))
        }
        #[no_mangle]
        pub extern "C" fn wk_back() -> u32 {
            SHELL.with_borrow_mut(|s| $crate::App::back(&mut s.app) as u32)
        }
        /// # Safety
        /// WinKaroid çağırır
        #[no_mangle]
        pub unsafe extern "C" fn wk_text(id: u32, p: *mut u8, n: usize) {
            let t = $crate::take(p, n);
            SHELL.with_borrow_mut(|s| $crate::App::text(&mut s.app, id, t))
        }
        /// # Safety
        /// WinKaroid çağırır
        #[no_mangle]
        pub unsafe extern "C" fn wk_web(k: u32, v: u32, p: *mut u8, n: usize) {
            let t = $crate::take(p, n);
            SHELL.with_borrow_mut(|s| s.web(k, v, t))
        }
    };
}
