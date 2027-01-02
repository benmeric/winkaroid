//! Sistem servisleri: uygulamalar, simgeler, bildirimler, duvar kağıdı, fotoğraflar, takvim.
use crate::activity::on_ui;
use crate::ffi::{self, BitmapInfo};
use crate::jni::{self, i, j, l, z, Env, Obj};
use crate::render::Msg;
use crate::store::{self, context, lock, BARS, EDIT, LISTENER, WANT_CALENDAR, WANT_PHOTOS, WANT_WALL};
use crate::log;
use karo_core::app::ICON;
use karo_core::power::Probe;
use karo_core::update::{File, Stage};
use karo_core::iconproc::{self, LAYER};
use karo_core::{Action, AppInfo, Device, Event, IconImage, Image, NetState, Notif, Phone, Req, Shortcut};
use std::collections::{HashMap, HashSet};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub const CTX: &str = "android/content/Context";
pub const INTENT: &str = "android/content/Intent";
const LAUNCHER: &str = "android/content/pm/LauncherApps";
const INFO: &str = "android/content/pm/LauncherActivityInfo";
const PKG: &str = "com.rumer.winkaroid";

#[derive(PartialEq, Clone, Debug)]
pub enum Task {
    Start,
    Apps,
    Status,
    Notifs,
    Phone,
    Locale,
    /// Seçilen resimler; `true` ise galeri kutucuğu için
    Picked(bool, Vec<String>),
    /// Hızlı arama kutucuğu için seçilen kişi
    Contact(u32, String),
    /// Kurulu widget listesi
    Providers,
    /// Uygulamanın uzun basınca çıkan kısayolları
    Shortcuts(String),
    NetTest,
    Locate,
    Tracks,
    LockImage(String),
    LockPicked(Vec<String>),
    /// Yeni konum (derecenin on binde biri)
    Place(i64, i64),
    Media(karo_core::mini::MediaCmd),
}

/// İstek kodu: PICK_CONTACT + kutucuk uid'si
pub const PICK_CONTACT: i32 = 1000;

pub const PICK_ONE: i32 = 41;
pub const PICK_MANY: i32 = 42;
pub const PICK_LOCK: i32 = 43;

fn ui(e: Event) {
    store::render(Msg::Ui(e));
}

pub fn service(e: &Env, name: &str) -> Option<Obj> {
    e.obj(CTX, context(), "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[l(e.str(name))])
}

// ---- pencere (ana iş parçacığı) ------------------------------------------------

pub fn window(e: &Env, act: Obj) {
    const W: &str = "android/view/Window";
    let Some(w) = e.obj("android/app/Activity", act, "getWindow", "()Landroid/view/Window;", &[]) else { return };
    e.call(W, w, "clearFlags", "(I)V", &[i(0x0c00_0000)]);
    e.call(W, w, "addFlags", "(I)V", &[i(0x8000_0000u32 as i32)]);
    e.call(W, w, "setStatusBarColor", "(I)V", &[i(0)]);
    e.call(W, w, "setNavigationBarColor", "(I)V", &[i(0)]);
    // Çentikli ekranda çizim alanı durum çubuğunun altına uzansın (SHORT_EDGES).
    if let Some(p) = e.obj(W, w, "getAttributes", "()Landroid/view/WindowManager$LayoutParams;", &[]) {
        e.set_int("android/view/WindowManager$LayoutParams", p, "layoutInDisplayCutoutMode", 1);
        e.call(W, w, "setAttributes", "(Landroid/view/WindowManager$LayoutParams;)V", &[l(p)]);
    }
    // Klavye açılınca pencere kaymasın (ADJUST_NOTHING); yerleşimi WinKaroid ayarlar.
    e.call(W, w, "setSoftInputMode", "(I)V", &[i(0x30)]);
    bars(e, act);
}

/// Yerleşimi çubukların altına yayar; WinKaroid'in kendi çubukları açıksa sisteminkini gizler
/// (kenardan kaydırınca sisteminki geçici olarak görünür).
pub fn bars(e: &Env, act: Obj) {
    let Some(w) = e.obj("android/app/Activity", act, "getWindow", "()Landroid/view/Window;", &[]) else { return };
    let Some(d) = e.obj("android/view/Window", w, "getDecorView", "()Landroid/view/View;", &[]) else { return };
    e.call("android/view/View", d, "setSystemUiVisibility", "(I)V", &[i(bar_flags())]);
}

pub fn bar_flags() -> i32 {
    let b = BARS.load(Ordering::Relaxed);
    let mut f = 0x700;
    if b & 1 == 0 {
        f |= 0x2010;
    }
    if b & 2 != 0 {
        f |= 0x1004;
    }
    if b & 4 != 0 {
        f |= 0x1002;
    }
    f
}

pub fn set_bars(dark: bool, status: bool, nav: bool) {
    BARS.store(dark as u8 | (status as u8) << 1 | (nav as u8) << 2, Ordering::Relaxed);
    on_ui(|e| {
        store::with_activity(|a, real| {
            if real {
                bars(e, a);
            }
        })
    });
}

/// Üst ve alt boşluk. Çubuklar gizliyken de çentik için durum çubuğu yüksekliği korunur.
pub fn insets(e: &Env, act: Obj) -> Option<(f32, f32)> {
    const WI: &str = "android/view/WindowInsets";
    const RES: &str = "android/content/res/Resources";
    let r = e.obj(CTX, act, "getResources", "()Landroid/content/res/Resources;", &[])?;
    let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I";
    let id = e.int(RES, r, "getIdentifier", sig, &[l(e.str("status_bar_height")), l(e.str("dimen")), l(e.str("android"))])?;
    let usual = if id == 0 { 0 } else { e.int(RES, r, "getDimensionPixelSize", "(I)I", &[i(id)]).unwrap_or(0) };
    let w = e.obj("android/app/Activity", act, "getWindow", "()Landroid/view/Window;", &[])?;
    let d = e.obj("android/view/Window", w, "getDecorView", "()Landroid/view/View;", &[])?;
    let (mut top, mut bottom) = (0, 0);
    if let Some(n) = e.obj("android/view/View", d, "getRootWindowInsets", "()Landroid/view/WindowInsets;", &[]) {
        top = e.int(WI, n, "getSystemWindowInsetTop", "()I", &[]).unwrap_or(0);
        bottom = e.int(WI, n, "getSystemWindowInsetBottom", "()I", &[]).unwrap_or(0);
    }
    (top.max(usual) > 0).then_some((top.max(usual) as f32, bottom as f32))
}

/// Android'in kendi dosya seçicisini açar: izin gerekmez, WinKaroid yalnız seçilen resimleri görür.
pub fn pick(many: bool) {
    pick_as(many, if many { PICK_MANY } else { PICK_ONE });
}
pub fn pick_as(many: bool, code: i32) {
    on_ui(move |e| {
        let go = || {
            let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.intent.action.OPEN_DOCUMENT"))])?;
            let sig = "(Ljava/lang/String;)Landroid/content/Intent;";
            e.obj(INTENT, x, "addCategory", sig, &[l(e.str("android.intent.category.OPENABLE"))]);
            e.obj(INTENT, x, "setType", sig, &[l(e.str("image/*"))]);
            if many {
                let sig = "(Ljava/lang/String;Z)Landroid/content/Intent;";
                e.obj(INTENT, x, "putExtra", sig, &[l(e.str("android.intent.extra.ALLOW_MULTIPLE")), z(true)]);
            }
            store::with_activity(|a, real| {
                if real {
                    e.call("android/app/Activity", a, "startActivityForResult", "(Landroid/content/Intent;I)V", &[l(x), i(code)]);
                }
            });
            Some(())
        };
        go();
    });
}

/// Android'in kişi seçicisi: rehber izni gerekmez, yalnız seçilen numara okunur.
pub fn pick_contact(uid: u32) {
    on_ui(move |e| {
        let go = || {
            let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.intent.action.PICK"))])?;
            let sig = "(Ljava/lang/String;)Landroid/content/Intent;";
            e.obj(INTENT, x, "setType", sig, &[l(e.str("vnd.android.cursor.dir/phone_v2"))]);
            let code = PICK_CONTACT + (uid % 60_000) as i32;
            store::with_activity(|a, real| {
                if real {
                    e.call("android/app/Activity", a, "startActivityForResult", "(Landroid/content/Intent;I)V", &[l(x), i(code)]);
                }
            });
            Some(())
        };
        go();
    });
}

fn contact(e: &Env, uid: u32, uri: &str) {
    query(e, uri, &["display_name", "data1"], None, "display_name", 1, |c| {
        let get = |k| e.text(CURSOR, c, "getString", "(I)Ljava/lang/String;", &[i(k)]).unwrap_or_default();
        ui(Event::Contact { uid, name: get(0), number: get(1) });
    });
}

// ---- telefonun kendi klavyesi -----------------------------------------------------
// Etkinliğe 1x1 boyutunda bir EditText eklenir; klavye ona yazar, WinKaroid metni okuyup çizer.

static IME: AtomicBool = AtomicBool::new(false);
static TYPED: Mutex<String> = Mutex::new(String::new());
const EDITOR: &str = "android/widget/EditText";
const TEXT: &str = "android/widget/TextView";
const VIEW: &str = "android/view/View";
const IMM: &str = "android/view/inputmethod/InputMethodManager";

pub fn ime_on() -> bool {
    IME.load(Ordering::Relaxed)
}

pub fn ime(text: Option<String>) {
    IME.store(text.is_some(), Ordering::Relaxed);
    on_ui(move |e| {
        let Some(imm) = service(e, "input_method") else { return };
        match text {
            Some(t) => {
                let Some(v) = editor(e) else { return };
                e.call(TEXT, v, "setText", "(Ljava/lang/CharSequence;)V", &[l(e.str(&t))]);
                e.call(EDITOR, v, "setSelection", "(I)V", &[i(t.encode_utf16().count() as i32)]);
                *lock(&TYPED) = t;
                e.call(VIEW, v, "requestFocus", "()Z", &[]);
                e.call(IMM, imm, "showSoftInput", "(Landroid/view/View;I)Z", &[l(v), i(0)]);
            }
            None => {
                let v = *lock(&EDIT) as Obj;
                if let Some(w) = e.obj(VIEW, v, "getWindowToken", "()Landroid/os/IBinder;", &[]) {
                    e.call(IMM, imm, "hideSoftInputFromWindow", "(Landroid/os/IBinder;I)Z", &[l(w), i(0)]);
                }
            }
        }
    });
}

fn editor(e: &Env) -> Option<Obj> {
    let old = *lock(&EDIT) as Obj;
    if !old.is_null() {
        return Some(old);
    }
    let v = store::with_activity(|a, real| {
        if !real {
            return None;
        }
        let v = e.new(EDITOR, "(Landroid/content/Context;)V", &[l(a)])?;
        // Metin, çok satır (Enter algılansın diye), cümle başı büyük
        e.call(TEXT, v, "setInputType", "(I)V", &[i(0x2_4001)]);
        // Tam ekran düzenleme yok
        e.call(TEXT, v, "setImeOptions", "(I)V", &[i(0x1200_0000)]);
        let p = e.new("android/view/ViewGroup$LayoutParams", "(II)V", &[i(1), i(1)])?;
        let sig = "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V";
        e.call("android/app/Activity", a, "addContentView", sig, &[l(v), l(p)])?;
        Some(v)
    })?;
    store::swap_global(&EDIT, e, Some(v));
    Some(v)
}

pub fn ime_poll() {
    on_ui(|e| {
        let v = *lock(&EDIT) as Obj;
        if !ime_on() || v.is_null() {
            return;
        }
        let Some(t) = e.text(TEXT, v, "getText", "()Ljava/lang/CharSequence;", &[]) else { return };
        let mut last = lock(&TYPED);
        if *last != t {
            last.clone_from(&t);
            ui(Event::Text(t));
        }
    });
}

// ---- ağ ----------------------------------------------------------------------------

/// Ağ iş parçacıklarına verilen iş
pub enum Net {
    Text(Req),
    /// Haber resmi: (yer, adres)
    Image(u8, String),
    Measure(u32),
    /// Yeni sürüm: indir, doğrula, kur
    Update { full: Option<File>, sade: Option<File> },
    /// Kilit ekranının günlük fotoğrafı
    Lock(String),
}

pub fn fetch(n: Net) {
    if let Some(s) = store::NET.get() {
        let _ = lock(s).send(n);
    }
}

/// Ağ iş parçacığı. Yavaş bir istek diğerlerini bekletmesin diye üç tanesi birlikte çalışır.
pub fn net(rx: std::sync::Arc<Mutex<Receiver<Net>>>) {
    let Some(e) = jni::attach() else { return };
    loop {
        let job = { lock(&rx).recv() };
        match job {
            Ok(Net::Text(r)) => {
                let tag = r.tag;
                let body = e.scope(|| get(&e, &r, 8_000_000)).map(|b| String::from_utf8_lossy(&b).into_owned());
                if let Err(x) = &body {
                    log!("ağ (istek {tag}): {x}");
                }
                ui(Event::Http { tag, body });
            }
            Ok(Net::Image(slot, url)) => {
                let r = Req { url: url.clone(), ..Req::default() };
                let image = e.scope(|| get(&e, &r, 6_000_000)).ok().and_then(|b| e.scope(|| shrink(&e, &b, 720)));
                ui(Event::NewsImage { slot, url, image });
            }
            Ok(Net::Lock(url)) => {
                let r = Req { url, ..Req::default() };
                let x = e.scope(|| get(&e, &r, 24_000_000)).ok().and_then(|b| e.scope(|| shrink(&e, &b, 4096))).map(tall);
                if let Some(x) = &x {
                    image_write("kilit-gun", x);
                }
                ui(Event::LockWall("kilit-gun".into(), x));
            }
            Ok(Net::Measure(n)) => ui(Event::Probe(measure(&e, n))),
            Ok(Net::Update { full, sade }) => {
                let s = e.scope(|| update(&e, full, sade));
                ui(Event::Update(s.unwrap_or_else(|x| {
                    log!("güncelleme: {x}");
                    Stage::Failed(x)
                })));
            }
            Err(_) => return,
        }
    }
}

/// Android kurma sonucunu bu yayınla bildirir. Sonundaki rastgele sayı, eski Android'lerde başka bir
/// uygulamanın aynı yayını taklit edip WinKaroid'e pencere açtırmasını önler.
pub fn installed_action() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        use std::io::Read;
        let mut b = [0u8; 16];
        let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_ok();
        assert!(ok, "urandom");
        b.iter().fold(String::from("com.rumer.winkaroid.KURULUM."), |s, x| s + &format!("{x:02x}"))
    })
}
const PM: &str = "android/content/pm/PackageManager";
const INSTALLER: &str = "android/content/pm/PackageInstaller";

/// Yeni sürümü indirip Android'in kurma penceresine verir. Dosyanın aynı anahtarla imzalı olduğunu
/// Android ayrıca denetler; başka imzalı bir dosya kurulu sürümün üstüne geçemez.
fn update(e: &Env, full: Option<File>, sade: Option<File>) -> Result<Stage, String> {
    let bad = |what: &str| {
        let m = jni::last_error();
        if m.is_empty() { what.to_string() } else { format!("{what}: {m}") }
    };
    let pm = e.obj(CTX, context(), "getPackageManager", "()Landroid/content/pm/PackageManager;", &[]).ok_or_else(|| bad("PackageManager"))?;
    if !e.bool(PM, pm, "canRequestPackageInstalls", "()Z", &[]) {
        let go = || {
            let uri = parse(e, &format!("package:{PKG}"))?;
            let sig = "(Ljava/lang/String;Landroid/net/Uri;)V";
            let x = e.new(INTENT, sig, &[l(e.str("android.settings.MANAGE_UNKNOWN_APP_SOURCES")), l(uri)])?;
            start(e, x).then_some(())
        };
        if go().is_none() {
            open(e, "android.settings.MANAGE_UNKNOWN_APP_SOURCES");
        }
        return Ok(Stage::Allow);
    }
    // Bildirim dinleyicisi olmayan "sade" sürüm kendi türüyle güncellenir.
    let own = e.new("android/content/ComponentName", "(Ljava/lang/String;Ljava/lang/String;)V", &[l(e.str(PKG)), l(e.str("com.rumer.winkaroid.Listener"))]).ok_or_else(|| bad("ComponentName"))?;
    let has = e.obj(PM, pm, "getServiceInfo", "(Landroid/content/ComponentName;I)Landroid/content/pm/ServiceInfo;", &[l(own), i(0x200)]).is_some();
    let f = if has { full.or(sade) } else { sade.or(full) }.ok_or_else(|| l2("dosya bulunamadı", "file not found"))?;
    let body = get(e, &Req { url: f.url.clone(), ..Req::default() }, 80_000_000)?;
    if f.size > 0 && body.len() as u64 != f.size {
        return Err(l2("dosya eksik indi, yeniden dene", "incomplete download, try again"));
    }
    if !f.sha.is_empty() {
        use sha2::{Digest, Sha256};
        let have: String = Sha256::digest(&body).iter().map(|b| format!("{b:02x}")).collect();
        if have != f.sha {
            return Err(l2("dosya GitHub'daki ile aynı değil, kurulmadı", "the file does not match GitHub, not installed"));
        }
    }

    const P: &str = "android/content/pm/PackageInstaller$SessionParams";
    const S: &str = "android/content/pm/PackageInstaller$Session";
    const OUT: &str = "java/io/OutputStream";
    let pi = e.obj(PM, pm, "getPackageInstaller", "()Landroid/content/pm/PackageInstaller;", &[]).ok_or_else(|| bad("PackageInstaller"))?;
    let p = e.new(P, "(I)V", &[i(1)]).ok_or_else(|| bad("SessionParams"))?;
    e.call(P, p, "setAppPackageName", "(Ljava/lang/String;)V", &[l(e.str(PKG))]);
    let id = e.int(INSTALLER, pi, "createSession", "(Landroid/content/pm/PackageInstaller$SessionParams;)I", &[l(p)]).ok_or_else(|| bad("createSession"))?;
    let run = || -> Result<(), String> {
        let s = e.obj(INSTALLER, pi, "openSession", "(I)Landroid/content/pm/PackageInstaller$Session;", &[i(id)]).ok_or_else(|| bad("openSession"))?;
        let o = e.obj(S, s, "openWrite", "(Ljava/lang/String;JJ)Ljava/io/OutputStream;", &[l(e.str("winkaroid.apk")), jni::j(0), jni::j(body.len() as i64)]).ok_or_else(|| bad("openWrite"))?;
        for c in body.chunks(1 << 20) {
            e.scope(|| {
                let b = e.bytes(c)?;
                e.call(OUT, o, "write", "([B)V", &[l(b)])
            })
            .ok_or_else(|| bad("write"))?;
        }
        e.call(S, s, "fsync", "(Ljava/io/OutputStream;)V", &[l(o)]).ok_or_else(|| bad("fsync"))?;
        e.call(OUT, o, "close", "()V", &[]);
        let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(installed_action()))]).ok_or_else(|| bad("Intent"))?;
        e.obj(INTENT, x, "setPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str(PKG))]);
        // FLAG_UPDATE_CURRENT | FLAG_MUTABLE: sonucu Android bu niyete yazar.
        let sig = "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;";
        let back = e.call_static("android/app/PendingIntent", "getBroadcast", sig, &[l(context()), i(id), l(x), i(0x0800_0000 | 0x0200_0000)]).ok_or_else(|| bad("PendingIntent"))?;
        let back = e.obj("android/app/PendingIntent", back, "getIntentSender", "()Landroid/content/IntentSender;", &[]).ok_or_else(|| bad("IntentSender"))?;
        e.call(S, s, "commit", "(Landroid/content/IntentSender;)V", &[l(back)]).ok_or_else(|| bad("commit"))?;
        e.call(S, s, "close", "()V", &[]);
        Ok(())
    };
    run().inspect_err(|_| {
        e.call(INSTALLER, pi, "abandonSession", "(I)V", &[i(id)]);
    })?;
    Ok(Stage::Installing)
}

/// Kurma oturumunun sonucu (`Receiver`): onay penceresi açılır ya da sorun yazılır.
pub fn installed(e: &Env, intent: Obj) {
    let sig = "(Ljava/lang/String;I)I";
    let status = e.int(INTENT, intent, "getIntExtra", sig, &[l(e.str("android.content.pm.extra.STATUS")), i(1)]).unwrap_or(1);
    match status {
        // STATUS_PENDING_USER_ACTION
        -1 => {
            let x = e.obj(INTENT, intent, "getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;", &[l(e.str("android.intent.extra.INTENT"))]);
            let ok = x.is_some_and(|x| start(e, x));
            ui(Event::Update(if ok { Stage::Installing } else { Stage::Failed(l2("Android kurma penceresi açılamadı", "could not open the Android installer")) }));
        }
        0 => ui(Event::Update(Stage::Idle)),
        // Kullanıcı vazgeçti
        3 => ui(Event::Update(Stage::Idle)),
        n => {
            let m = e.text(INTENT, intent, "getStringExtra", "(Ljava/lang/String;)Ljava/lang/String;", &[l(e.str("android.content.pm.extra.STATUS_MESSAGE"))]).unwrap_or_default();
            log!("kurulum {n}: {m}");
            let s = match n {
                6 => l2("telefonda yer yok", "not enough space"),
                5 => l2("bu dosya kurulu sürümle aynı imzayı taşımıyor", "the file is signed with a different key"),
                2 => l2("telefon kurulumu engelledi", "the phone blocked the install"),
                _ => format!("{} {m}", l2("kurulamadı", "could not install")),
            };
            ui(Event::Update(Stage::Failed(s)));
        }
    }
}

const NETWORK: &str = "android/net/Network";
const CM: &str = "android/net/ConnectivityManager";
const CAPS: &str = "android/net/NetworkCapabilities";

/// İnternete çıkabilen ağlar: (ağ, Wi-Fi mi, Android doğrulamış mı)
fn networks(e: &Env) -> Vec<(Obj, bool, bool)> {
    let mut v = vec![];
    let mut go = || {
        let m = service(e, "connectivity")?;
        let all = e.obj(CM, m, "getAllNetworks", "()[Landroid/net/Network;", &[])?;
        for k in 0..e.array_len(all) {
            let Some(n) = e.array_get(all, k) else { continue };
            let Some(c) = e.obj(CM, m, "getNetworkCapabilities", "(Landroid/net/Network;)Landroid/net/NetworkCapabilities;", &[l(n)]) else { continue };
            let has = |x: i32| e.bool(CAPS, c, "hasCapability", "(I)Z", &[i(x)]);
            const INTERNET: i32 = 12;
            const VALIDATED: i32 = 16;
            if has(INTERNET) {
                v.push((n, e.bool(CAPS, c, "hasTransport", "(I)Z", &[i(1)]), has(VALIDATED)));
            }
        }
        Some(())
    };
    go();
    // Doğrulanmış ağ önce denenir.
    v.sort_by_key(|x| !x.2);
    v
}

/// Telefonda bir VPN ağı açık mı
fn vpn(e: &Env) -> Option<bool> {
    let m = service(e, "connectivity")?;
    let all = e.obj(CM, m, "getAllNetworks", "()[Landroid/net/Network;", &[])?;
    Some((0..e.array_len(all)).any(|k| {
        let c = e.array_get(all, k).and_then(|n| e.obj(CM, m, "getNetworkCapabilities", "(Landroid/net/Network;)Landroid/net/NetworkCapabilities;", &[l(n)]));
        c.is_some_and(|c| e.bool(CAPS, c, "hasTransport", "(I)Z", &[i(4)]))
    }))
}
fn net_state(e: &Env) -> NetState {
    let v = networks(e);
    let mut s = NetState { up: !v.is_empty(), wifi: v.iter().any(|x| x.1), valid: v.iter().any(|x| x.2), vpn: vpn(e).unwrap_or(false), ..NetState::default() };
    let mut more = || {
        let m = service(e, "connectivity")?;
        const ENABLED: i32 = 3;
        s.saver = e.int(CM, m, "getRestrictBackgroundStatus", "()I", &[]) == Some(ENABLED);
        // Bu uygulama için ağ kapalıysa Android durumu "BLOCKED" verir.
        let i = e.obj(CM, m, "getActiveNetworkInfo", "()Landroid/net/NetworkInfo;", &[])?;
        let d = e.text("android/net/NetworkInfo", i, "getDetailedState", "()Landroid/net/NetworkInfo$DetailedState;", &[])?;
        s.blocked = d == "BLOCKED";
        Some(())
    };
    more();
    s
}

/// Önce telefonun seçtiği ağ; bağlantı hiç kurulamazsa diğer ağlar (ör. internetsiz Wi-Fi yerine mobil veri).
fn get(e: &Env, r: &Req, max: usize) -> Result<Vec<u8>, String> {
    let first = e.scope(|| fetch_on(e, r, max, None));
    let Err(x) = first else { return first };
    // Yanıt veren sunucunun hatası ağ değiştirmekle düzelmez; gövdeli istek ikinci kez gönderilmez.
    if x.starts_with("HTTP") || r.post.is_some() {
        return Err(x);
    }
    for (n, ..) in networks(e) {
        if let Ok(b) = e.scope(|| fetch_on(e, r, max, Some(n))) {
            return Ok(b);
        }
    }
    Err(x)
}

pub fn text(e: &Env, r: &Req) -> Result<String, String> {
    get(e, r, 2_000_000).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Bağlantıyı adım adım sınar; her satırın sorunu ayarlarda görünür.
fn net_test(e: &Env) {
    let mut v: Vec<(String, Option<String>)> = vec![];
    let ok = granted(e, "android.permission.INTERNET");
    v.push((l2("Android internet izni", "Android internet permission"), (!ok).then(|| "INTERNET".into())));
    let nets = networks(e);
    v.push((l2("Telefonun ağı", "Phone network"), nets.is_empty().then(|| l2("bağlı ağ yok", "no network"))));
    for (k, (n, wifi, valid)) in nets.iter().enumerate().take(3) {
        let name = if *wifi { "Wi-Fi".to_string() } else { l2("Mobil veri", "Mobile data") };
        let r = Req { url: "https://api.open-meteo.com/v1/forecast?latitude=41&longitude=29&current=temperature_2m".into(), ..Req::default() };
        let bad = e.scope(|| fetch_on(e, &r, 100_000, Some(*n))).err();
        let note = if *valid { String::new() } else { l2(" (internetsiz olabilir)", " (may have no internet)") };
        v.push((format!("{name}{note}: WinKaroid {}", l2("çıkabiliyor mu", "can go online")), bad));
        let _ = k;
    }
    for (name, url) in [
        (l2("Hava servisi", "Weather service"), "https://api.open-meteo.com/v1/forecast?latitude=41&longitude=29&current=temperature_2m"),
        (l2("Yedek hava servisi", "Backup weather"), "https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=41&lon=29"),
        (l2("Haberler", "News"), "https://www.trthaber.com/sondakika.rss"),
        (l2("Kurlar", "Rates"), "https://api.frankfurter.dev/v1/latest?base=EUR"),
    ] {
        let r = Req { url: url.into(), ..Req::default() };
        v.push((name, e.scope(|| fetch_on(e, &r, 1_500_000, None)).err()));
    }
    for (n, b) in &v {
        log!("sınama {n}: {}", b.as_deref().unwrap_or("tamam"));
    }
    ui(Event::NetTest(v));
}
fn l2(tr: &'static str, en: &'static str) -> String {
    karo_core::tr::l(tr, en).into()
}

/// Uygulamanın kendi kısayolları (WinKaroid varsayılan ana ekransa Android verir)
fn shortcuts(e: &Env, id: String) {
    const Q: &str = "android/content/pm/LauncherApps$ShortcutQuery";
    const S: &str = "android/content/pm/ShortcutInfo";
    let mut v = vec![];
    let mut go = || {
        let (p, _, _) = split(&id)?;
        let (_, user) = target(e, &id)?;
        let la = service(e, "launcherapps")?;
        if !e.bool(LAUNCHER, la, "hasShortcutHostPermission", "()Z", &[]) {
            return None;
        }
        let q = e.new(Q, "()V", &[])?;
        // DYNAMIC | MANIFEST
        e.obj(Q, q, "setQueryFlags", "(I)Landroid/content/pm/LauncherApps$ShortcutQuery;", &[i(1 | 8)]);
        e.obj(Q, q, "setPackage", "(Ljava/lang/String;)Landroid/content/pm/LauncherApps$ShortcutQuery;", &[l(e.str(p))]);
        let sig = "(Landroid/content/pm/LauncherApps$ShortcutQuery;Landroid/os/UserHandle;)Ljava/util/List;";
        let list = e.obj(LAUNCHER, la, "getShortcuts", sig, &[l(q), l(user)])?;
        each(e, list, |x| {
            let id = e.text(S, x, "getId", "()Ljava/lang/String;", &[])?;
            let label = e.text(S, x, "getShortLabel", "()Ljava/lang/CharSequence;", &[])?;
            if e.bool(S, x, "isEnabled", "()Z", &[]) {
                v.push(Shortcut { id, label });
            }
            Some(())
        });
        Some(())
    };
    go();
    v.truncate(4);
    ui(Event::Shortcuts(id, v));
}

/// Adresi indirir; hata metni kullanıcıya gösterilecek kadar açıktır.
fn fetch_on(e: &Env, r: &Req, max: usize, via: Option<Obj>) -> Result<Vec<u8>, String> {
    const U: &str = "java/net/URLConnection";
    const H: &str = "java/net/HttpURLConnection";
    const IN: &str = "java/io/InputStream";
    if !r.url.starts_with("https://") {
        return Err("yalnız https".into());
    }
    let _ = jni::last_error();
    let why = |what: &str| {
        let m = jni::last_error();
        if m.is_empty() { what.to_string() } else { m }
    };
    let u = e.new("java/net/URL", "(Ljava/lang/String;)V", &[l(e.str(&r.url))]).ok_or_else(|| why("adres"))?;
    // `via` verilirse istek o ağdan (Wi-Fi ya da mobil) gider.
    let c = match via {
        Some(n) => e.obj(NETWORK, n, "openConnection", "(Ljava/net/URL;)Ljava/net/URLConnection;", &[l(u)]),
        None => e.obj("java/net/URL", u, "openConnection", "()Ljava/net/URLConnection;", &[]),
    }
    .ok_or_else(|| why("bağlantı"))?;
    e.call(U, c, "setConnectTimeout", "(I)V", &[i(12_000)]);
    e.call(U, c, "setReadTimeout", "(I)V", &[i(if r.post.is_some() { 60_000 } else { 20_000 })]);
    let head = |k: &str, v: &str| e.call(U, c, "setRequestProperty", "(Ljava/lang/String;Ljava/lang/String;)V", &[l(e.str(k)), l(e.str(v))]);
    head("User-Agent", concat!("WinKaroid/", env!("CARGO_PKG_VERSION"), " (https://github.com/benmeric/winkaroid)"));
    for (k, v) in &r.head {
        head(k, v);
    }
    let run = || -> Result<Vec<u8>, String> {
        if let Some(p) = &r.post {
            const OUT: &str = "java/io/OutputStream";
            e.call(H, c, "setRequestMethod", "(Ljava/lang/String;)V", &[l(e.str("POST"))]);
            e.call(U, c, "setDoOutput", "(Z)V", &[z(true)]);
            let o = e.obj(U, c, "getOutputStream", "()Ljava/io/OutputStream;", &[]).ok_or_else(|| why("gönderilemedi"))?;
            let b = e.bytes(p.as_bytes()).ok_or_else(|| why("bellek"))?;
            e.call(OUT, o, "write", "([B)V", &[l(b)]).ok_or_else(|| why("gönderilemedi"))?;
            e.call(OUT, o, "close", "()V", &[]);
        }
        let code = e.int(H, c, "getResponseCode", "()I", &[]).ok_or_else(|| why("yanıt yok"))?;
        let good = (200..300).contains(&code);
        let s = if good { e.obj(U, c, "getInputStream", "()Ljava/io/InputStream;", &[]) } else { e.obj(H, c, "getErrorStream", "()Ljava/io/InputStream;", &[]) };
        let mut out = vec![];
        if let Some(s) = s {
            let buf = e.bytes(&[0u8; 32_768]).ok_or_else(|| why("bellek"))?;
            loop {
                let n = e.int(IN, s, "read", "([B)I", &[l(buf)]).ok_or_else(|| why("okuma yarıda kaldı"))?;
                if n <= 0 {
                    break;
                }
                e.read_bytes(buf, n as usize, &mut out);
                if out.len() > max {
                    return Err("yanıt çok büyük".into());
                }
            }
            e.call(IN, s, "close", "()V", &[]);
        }
        if good { Ok(out) } else { Err(format!("HTTP {code} {}", String::from_utf8_lossy(&out[..out.len().min(600)]))) }
    };
    let body = run();
    e.call(H, c, "disconnect", "()V", &[]);
    body
}

/// Sıkıştırılmış resmi en uzun kenarı `side` olacak kadar küçülterek açar.
fn shrink(e: &Env, b: &[u8], side: i32) -> Option<Image> {
    const O: &str = "android/graphics/BitmapFactory$Options";
    let a = e.bytes(b)?;
    let decode = |o: Obj| {
        let sig = "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;";
        e.call_static("android/graphics/BitmapFactory", "decodeByteArray", sig, &[l(a), i(0), i(b.len() as i32), l(o)])
    };
    let o = e.new(O, "()V", &[])?;
    e.set_bool(O, o, "inJustDecodeBounds", true);
    decode(o);
    let (w, h) = (e.field_int(O, o, "outWidth")?, e.field_int(O, o, "outHeight")?);
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut k = 1;
    while w.max(h) / k > side {
        k *= 2;
    }
    e.set_bool(O, o, "inJustDecodeBounds", false);
    e.set_int(O, o, "inSampleSize", k);
    let m = decode(o)?;
    let p = pixels(e, m);
    e.call("android/graphics/Bitmap", m, "recycle", "()V", &[]);
    p.map(|(w, h, rgba)| Image { w, h, rgba })
}

/// Resmin ortasından dik ekrana yetecek parçayı keser, 2048 pikselden uzunsa küçültür.
fn tall(x: Image) -> Image {
    let (w, h) = (x.w as usize, x.h as usize);
    // Telefonlar en çok 9:22; biraz pay bırakılır.
    let cw = ((h as f32 * 0.56) as usize).clamp(1, w);
    let nh = h.min(2048);
    let nw = (cw * nh / h).clamp(1, 2048);
    let left = (w - cw) / 2;
    if (nw, nh) == (w, h) {
        return x;
    }
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for q in 0..nw {
            let (x0, x1) = (left + q * cw / nw, left + ((q + 1) * cw / nw).max(q * cw / nw + 1));
            let mut s = [0u32; 4];
            for r in y0..y1 {
                for c in x0..x1 {
                    let k = (r * w + c) * 4;
                    for (a, b) in s.iter_mut().zip(&x.rgba[k..k + 4]) {
                        *a += *b as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(s.map(|v| (v / n) as u8));
        }
    }
    Image { w: nw as u32, h: nh as u32, rgba: out }
}

/// Panodaki yazıyı (kullanıcı "yapıştır"a dokununca) okur.
pub fn paste() {
    on_ui(|e| {
        const C: &str = "android/content/ClipboardManager";
        let go = || {
            let m = service(e, "clipboard")?;
            let d = e.obj(C, m, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?;
            let x = e.obj("android/content/ClipData", d, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[i(0)])?;
            let sig = "(Landroid/content/Context;)Ljava/lang/CharSequence;";
            e.text("android/content/ClipData$Item", x, "coerceToText", sig, &[l(context())])
        };
        // Pano boşsa da haber verilir: yedek bekleyen sayfa sonuçsuz kalmasın.
        ui(Event::Paste(go().unwrap_or_default()));
    });
}

/// WinKaroid'in kullandığı işlemci süresi (ms)
fn cpu_ms() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000
}
fn folder_kb(p: &std::path::Path) -> u64 {
    let Ok(d) = std::fs::read_dir(p) else { return 0 };
    d.flatten().map(|f| match std::fs::metadata(f.path()) {
        Ok(m) if m.is_dir() => folder_kb(&f.path()),
        Ok(m) => m.len().div_ceil(1024),
        _ => 0,
    }).sum()
}
/// "Ölçümü başlat": `secs` saniye boyunca yalnız ölçer, çizime karışmaz.
fn measure(e: &Env, secs: u32) -> Probe {
    const B: &str = "android/os/BatteryManager";
    const M: &str = "android/os/Debug$MemoryInfo";
    let (cpu, at) = (cpu_ms(), std::time::Instant::now());
    let mut v: Vec<u32> = vec![];
    while at.elapsed().as_secs() < secs as u64 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        // BATTERY_PROPERTY_CURRENT_NOW: mikroamper olmalı, bazı telefonlar miliamper verir; işareti de değişir.
        let now = e.scope(|| service(e, "batterymanager").and_then(|b| e.int(B, b, "getIntProperty", "(I)I", &[i(2)])));
        if let Some(x) = now.filter(|x| *x != 0 && *x != i32::MIN) {
            let x = x.unsigned_abs();
            v.push(if x > 20_000 { x / 1000 } else { x });
        }
    }
    let mut p = Probe { cpu: cpu_ms() - cpu, wall: at.elapsed().as_millis() as u64, ..Probe::default() };
    if !v.is_empty() {
        p.ma = v.iter().sum::<u32>() / v.len() as u32;
    }
    e.scope(|| {
        let m = e.new(M, "()V", &[])?;
        e.call_static("android/os/Debug", "getMemoryInfo", "(Landroid/os/Debug$MemoryInfo;)V", &[l(m)]);
        p.ram = e.int(M, m, "getTotalPss", "()I", &[])?.max(0) as u64;
        let g = e.text(M, m, "getMemoryStat", "(Ljava/lang/String;)Ljava/lang/String;", &[l(e.str("summary.graphics"))])?;
        p.gpu = g.trim().parse().unwrap_or(0);
        Some(())
    });
    let src = e.scope(|| {
        let a = e.obj(CTX, context(), "getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;", &[])?;
        e.string(e.field_obj("android/content/pm/ApplicationInfo", a, "sourceDir", "Ljava/lang/String;")?)
    });
    p.app = src.and_then(|s| std::fs::metadata(s).ok()).map_or(0, |m| m.len().div_ceil(1024));
    if let Some(d) = store::DIR.get() {
        p.data = folder_kb(std::path::Path::new(d));
    }
    p
}

pub fn copy(s: String) {
    on_ui(move |e| {
        let go = || {
            let m = service(e, "clipboard")?;
            let sig = "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;";
            let d = e.call_static("android/content/ClipData", "newPlainText", sig, &[l(e.str("WinKaroid")), l(e.str(&s))])?;
            e.call("android/content/ClipboardManager", m, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[l(d)])
        };
        if go().is_none() {
            log!("pano: yazılamadı");
        }
    });
}

pub fn picked(e: &Env, data: Obj) -> Vec<String> {
    const CLIP: &str = "android/content/ClipData";
    let text = |u: Obj| e.text("android/net/Uri", u, "toString", "()Ljava/lang/String;", &[]);
    let mut v = vec![];
    if let Some(c) = e.obj(INTENT, data, "getClipData", "()Landroid/content/ClipData;", &[]) {
        for k in 0..e.int(CLIP, c, "getItemCount", "()I", &[]).unwrap_or(0).min(8) {
            let item = e.obj(CLIP, c, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[i(k)]);
            let uri = item.and_then(|x| e.obj("android/content/ClipData$Item", x, "getUri", "()Landroid/net/Uri;", &[]));
            v.extend(uri.and_then(text));
        }
    }
    if v.is_empty() {
        v.extend(e.obj(INTENT, data, "getData", "()Landroid/net/Uri;", &[]).and_then(text));
    }
    v
}

pub fn granted(e: &Env, perm: &str) -> bool {
    e.int(CTX, context(), "checkSelfPermission", "(Ljava/lang/String;)I", &[l(e.str(perm))]) == Some(0)
}

pub fn ask(perm: &'static str) {
    on_ui(move |e| {
        if granted(e, perm) {
            store::work(Task::Status);
            return;
        }
        let Some(v) = e.strings(&[perm]) else { return };
        store::with_activity(|a, real| {
            if real {
                e.call("android/app/Activity", a, "requestPermissions", "([Ljava/lang/String;I)V", &[l(v), i(1)]);
            }
        });
    });
}

// ---- eylemler (çizim iş parçacığı) -------------------------------------------------

fn split(id: &str) -> Option<(&str, &str, i64)> {
    let (comp, user) = id.rsplit_once('#')?;
    let (p, c) = comp.split_once('/')?;
    Some((p, c, user.parse().ok()?))
}

pub fn service_of(e: &Env, name: &str) -> Option<Obj> {
    service(e, name)
}
pub fn parse_component(e: &Env, id: &str) -> Option<Obj> {
    target(e, id).map(|t| t.0)
}
pub fn user_of(e: &Env, id: &str) -> Option<Obj> {
    target(e, id).map(|t| t.1)
}

fn target(e: &Env, id: &str) -> Option<(Obj, Obj)> {
    let (p, c, serial) = split(id)?;
    let comp = e.new("android/content/ComponentName", "(Ljava/lang/String;Ljava/lang/String;)V", &[l(e.str(p)), l(e.str(c))])?;
    let um = service(e, "user")?;
    let user = e.obj("android/os/UserManager", um, "getUserForSerialNumber", "(J)Landroid/os/UserHandle;", &[j(serial)])?;
    Some((comp, user))
}

pub fn start(e: &Env, intent: Obj) -> bool {
    e.obj(INTENT, intent, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000)]);
    store::with_activity(|a, _| e.call(CTX, a, "startActivity", "(Landroid/content/Intent;)V", &[l(intent)])).is_some()
}

/// Android 13+ "kısıtlanmış ayarlar" kilidi: 0 açık, 1 açılabilir, 2 henüz denenmemiş; okunamazsa `None`
fn lock_state(e: &Env) -> Option<u8> {
    const OPS: &str = "android/app/AppOpsManager";
    let m = service(e, "appops")?;
    let uid = unsafe { libc::getuid() } as i32;
    let sig = "(Ljava/lang/String;ILjava/lang/String;)I";
    match e.int(OPS, m, "unsafeCheckOpNoThrow", sig, &[l(e.str("android:access_restricted_settings")), i(uid), l(e.str(PKG))])? {
        0 => Some(0),
        1 => Some(1),
        2 => Some(2),
        _ => None,
    }
}

fn open(e: &Env, action: &str) -> bool {
    e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(action))]).is_some_and(|x| start(e, x))
}

fn view(e: &Env, action: &str, uri: &str, own: Option<&str>) -> bool {
    let go = || {
        let x = e.new(INTENT, "(Ljava/lang/String;Landroid/net/Uri;)V", &[l(e.str(action)), l(parse(e, uri)?)])?;
        if let Some(p) = own {
            e.obj(INTENT, x, "setPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str(p))]);
        }
        Some(start(e, x))
    };
    go().unwrap_or(false)
}

pub fn act(e: &Env, a: Action) {
    match a {
        Action::Launch(id) => {
            let go = || {
                let (comp, user) = target(e, &id)?;
                let la = service(e, "launcherapps")?;
                let sig = "(Landroid/content/Context;II)Landroid/app/ActivityOptions;";
                // android.R.anim.fade_in / fade_out: kutucuk animasyonunun üstüne ikinci bir hareket binmez.
                let opt = e
                    .call_static("android/app/ActivityOptions", "makeCustomAnimation", sig, &[l(context()), i(0x010a_0000), i(0x010a_0001)])
                    .and_then(|o| e.obj("android/app/ActivityOptions", o, "toBundle", "()Landroid/os/Bundle;", &[]));
                let sig = "(Landroid/content/ComponentName;Landroid/os/UserHandle;Landroid/graphics/Rect;Landroid/os/Bundle;)V";
                e.call(LAUNCHER, la, "startMainActivity", sig, &[l(comp), l(user), l(null_mut()), l(opt.unwrap_or(null_mut()))])
            };
            if go().is_none() {
                log!("açılamadı: {id}");
                store::work(Task::Apps);
            }
        }
        Action::Info(id) => {
            let go = || {
                let (comp, user) = target(e, &id)?;
                let la = service(e, "launcherapps")?;
                let sig = "(Landroid/content/ComponentName;Landroid/os/UserHandle;Landroid/graphics/Rect;Landroid/os/Bundle;)V";
                e.call(LAUNCHER, la, "startAppDetailsActivity", sig, &[l(comp), l(user), l(null_mut()), l(null_mut())])
            };
            go();
        }
        Action::AskKeys => {
            crate::perm::page(e, "android.settings.ACCESSIBILITY_SETTINGS", false);
        }
        Action::AppInfo => {
            crate::perm::page(e, "android.settings.APPLICATION_DETAILS_SETTINGS", true);
        }
        Action::Voice => {
            if !["android.speech.action.WEB_SEARCH", "android.intent.action.VOICE_COMMAND"].iter().any(|a| open(e, a)) {
                ui(Event::Do(karo_core::bars::GOOGLE));
            }
        }
        Action::Uninstall(id) => {
            let go = || {
                let (p, _, _) = split(&id)?;
                let (_, user) = target(e, &id)?;
                let uri = parse(e, &format!("package:{p}"))?;
                let sig = "(Ljava/lang/String;Landroid/net/Uri;)V";
                let x = e.new(INTENT, sig, &[l(e.str("android.intent.action.DELETE")), l(uri)])?;
                let put = "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;";
                e.obj(INTENT, x, "putExtra", put, &[l(e.str("android.intent.extra.USER")), l(user)]);
                Some(start(e, x))
            };
            go();
        }
        Action::ChooseHome => {
            let _ = open(e, "android.settings.HOME_SETTINGS")
                || open(e, "android.settings.MANAGE_DEFAULT_APPS_SETTINGS")
                || open(e, "android.settings.SETTINGS");
        }
        Action::OwnInfo => {
            let go = || {
                let uri = parse(e, &format!("package:{PKG}"))?;
                let sig = "(Ljava/lang/String;Landroid/net/Uri;)V";
                let x = e.new(INTENT, sig, &[l(e.str("android.settings.APPLICATION_DETAILS_SETTINGS")), l(uri)])?;
                Some(start(e, x))
            };
            go();
        }
        Action::NotifList => {
            open(e, "android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS");
        }
        Action::AppList => {
            // Kilit menüsü yalnız telefonun kendi uygulama listesinden girilince çıkar.
            let _ = open(e, "android.settings.MANAGE_ALL_APPLICATIONS_SETTINGS")
                || open(e, "android.settings.APPLICATION_SETTINGS")
                || open(e, "android.settings.SETTINGS");
        }
        Action::NotifAccess => {
            // Android 11+: doğrudan WinKaroid'in izin sayfası; yoksa genel liste.
            let own = || {
                let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.settings.NOTIFICATION_LISTENER_DETAIL_SETTINGS"))])?;
                let sig = "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;";
                let key = "android.provider.extra.NOTIFICATION_LISTENER_COMPONENT_NAME";
                e.obj(INTENT, x, "putExtra", sig, &[l(e.str(key)), l(e.str(&format!("{PKG}/{PKG}.Listener")))])?;
                start(e, x).then_some(())
            };
            if own().is_none() {
                open(e, "android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS");
            }
        }
        Action::Shortcut(app, id) => {
            let go = || {
                let (p, _, _) = split(&app)?;
                let (_, user) = target(e, &app)?;
                let la = service(e, "launcherapps")?;
                let sig = "(Ljava/lang/String;Ljava/lang/String;Landroid/graphics/Rect;Landroid/os/Bundle;Landroid/os/UserHandle;)V";
                e.call(LAUNCHER, la, "startShortcut", sig, &[l(e.str(p)), l(e.str(&id)), l(null_mut()), l(null_mut()), l(user)])
            };
            go();
        }
        Action::NetFree => {
            let go = || {
                let uri = parse(e, &format!("package:{PKG}"))?;
                let sig = "(Ljava/lang/String;Landroid/net/Uri;)V";
                let x = e.new(INTENT, sig, &[l(e.str("android.settings.IGNORE_BACKGROUND_DATA_RESTRICTIONS_SETTINGS")), l(uri)])?;
                start(e, x).then_some(())
            };
            if go().is_none() {
                open(e, "android.settings.DATA_USAGE_SETTINGS");
            }
        }
        Action::Open(s) => {
            if !open(e, s) {
                open(e, "android.settings.SETTINGS");
            }
        }
        Action::Dial(n) => {
            let n: String = n.chars().filter(|c| c.is_ascii_digit() || matches!(c, '+' | '*' | '#')).collect();
            view(e, "android.intent.action.DIAL", &format!("tel:{}", n.replace('#', "%23")), None);
        }
        Action::OpenUrl(u, own) => {
            const V: &str = "android.intent.action.VIEW";
            if own.is_none() || !view(e, V, &u, own.as_deref()) {
                view(e, V, &u, None);
            }
        }
        Action::Torch(on) => {
            const C: &str = "android/hardware/camera2/CameraManager";
            let go = || {
                let c = service(e, "camera")?;
                let ids = e.obj(C, c, "getCameraIdList", "()[Ljava/lang/String;", &[])?;
                let id = e.array_get(ids, 0)?;
                e.call(C, c, "setTorchMode", "(Ljava/lang/String;Z)V", &[l(id), z(on)])
            };
            if go().is_some() {
                ui(Event::Torch(on));
            }
        }
        Action::Volume(d) => {
            if let Some(m) = service(e, "audio") {
                const MUSIC: i32 = 3;
                e.call("android/media/AudioManager", m, "adjustStreamVolume", "(III)V", &[i(MUSIC), i(d), i(0)]);
                store::work(Task::Phone);
            }
        }
        Action::MediaKey(k) => {
            if let Some(m) = service(e, "audio") {
                for down in [0, 1] {
                    if let Some(ev) = e.new("android/view/KeyEvent", "(II)V", &[i(down), i(k)]) {
                        e.call("android/media/AudioManager", m, "dispatchMediaKeyEvent", "(Landroid/view/KeyEvent;)V", &[l(ev)]);
                    }
                }
            }
        }
        Action::Buzz => {
            if let Some(v) = service(e, "vibrator") {
                e.call("android/os/Vibrator", v, "vibrate", "(J)V", &[j(1200)]);
            }
        }
        Action::ExpandShade => {
            if let Some(s) = service(e, "statusbar") {
                e.call("android/app/StatusBarManager", s, "expandNotificationsPanel", "()V", &[]);
            }
        }
        Action::Haptic => {
            if let Some(v) = service(e, "vibrator") {
                e.call("android/os/Vibrator", v, "vibrate", "(J)V", &[j(12)]);
            }
        }
        _ => {}
    }
}

// ---- arka plan iş parçacığı ----------------------------------------------------------

pub fn run(rx: Receiver<Task>) {
    let Some(e) = jni::attach() else { return };
    let mut st = State::default();
    while let Ok(first) = rx.recv() {
        // Peş peşe gelen bildirim/paket olayları tek seferde işlenir.
        if first != Task::Start {
            std::thread::sleep(Duration::from_millis(match first {
                Task::Shortcuts(_) => 0,
                Task::Status | Task::LockImage(_) | Task::Tracks => 30,
                _ => 220,
            }));
        }
        let mut tasks = vec![first];
        for t in rx.try_iter() {
            if !tasks.contains(&t) {
                tasks.push(t);
            }
        }
        for t in tasks {
            e.scope(|| match t {
                Task::Start => {
                    locale(&e);
                    st.cached();
                    st.images();
                    phone(&e);
                    device(&e);
                    receiver(&e);
                    crate::alarm::arm(&e);
                    crate::guard::watch(&e);
                    st.refresh(&e);
                    defaults(&e);
                    st.status(&e);
                }
                Task::Apps => {
                    st.refresh(&e);
                    defaults(&e);
                }
                Task::Providers => crate::host::providers(&e),
                Task::Shortcuts(id) => shortcuts(&e, id),
                Task::NetTest => {
                    ui(Event::Net(net_state(&e)));
                    net_test(&e);
                }
                Task::Contact(uid, uri) => contact(&e, uid, &uri),
                Task::Status => {
                    phone(&e);
                    device(&e);
                    st.images();
                    st.status(&e);
                    defaults(&e);
                }
                Task::Phone => {
                    phone(&e);
                    device(&e);
                }
                Task::Locale => {
                    locale(&e);
                }
                Task::Picked(many, uris) => st.picked(&e, many, &uris),
                Task::Notifs => notifs(&e),
                Task::Tracks => crate::guard::track(&e),
                Task::LockImage(n) => {
                    let x = image_read(&n);
                    ui(Event::LockWall(n, x));
                }
                Task::LockPicked(v) => {
                    // Tek tek işlenir ki büyük fotoğraflar belleği doldurmasın.
                    let n = v.iter().take(8).filter_map(|u| e.scope(|| photo(&e, u, 4096)).map(tall)).enumerate().map(|(k, x)| image_write(&format!("kilit{k}"), &x)).count();
                    if let Some(d) = store::DIR.get() {
                        for k in n..8 {
                            if n > 0 {
                                let _ = std::fs::remove_file(d.join(format!("kilit{k}")));
                            }
                        }
                    }
                    ui(Event::LockPicked(n as u32));
                }
                Task::Locate => {
                    crate::perm::locate(&e);
                }
                Task::Place(a, b) => crate::perm::name(&e, a as f64 / 1e4, b as f64 / 1e4),
                Task::Media(c) => crate::media::work(&e, c),
            });
        }
    }
}

#[derive(Default)]
struct State {
    apps: Vec<AppInfo>,
    icons: HashMap<String, u64>,
    wall: bool,
    photos: bool,
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

const ICON_BYTES: usize = (ICON * ICON * 4) as usize;

fn icon_file(id: &str, ver: u64) -> Option<std::path::PathBuf> {
    Some(store::DIR.get()?.join("simge3").join(format!("{:016x}-{ver:016x}", hash(id))))
}

/// Dosya: bayraklar, renk(3), ton(3), geçiş(12), resim
const ICON_HEAD: usize = 19;

fn icon_read(id: &str, ver: u64) -> Option<IconImage> {
    let b = std::fs::read(icon_file(id, ver)?).ok()?;
    if b.len() != ICON_BYTES + ICON_HEAD {
        return None;
    }
    let rgb = |k: usize| [b[k], b[k + 1], b[k + 2]];
    let flag = |k: u8| b[0] & k != 0;
    Some(IconImage {
        id: id.into(),
        rgba: b[ICON_HEAD..].to_vec(),
        mono: flag(1),
        full: flag(2),
        color: flag(4).then(|| rgb(1)),
        tone: rgb(4),
        grad: flag(8).then(|| [rgb(7), rgb(10), rgb(13), rgb(16)]),
    })
}

fn icon_write(ver: u64, x: &IconImage) {
    let Some(p) = icon_file(&x.id, ver) else { return };
    let mut b = vec![x.mono as u8 | (x.full as u8) << 1 | (x.color.is_some() as u8) << 2 | (x.grad.is_some() as u8) << 3];
    b.extend(x.color.unwrap_or_default());
    b.extend(x.tone);
    b.extend(x.grad.unwrap_or_default().concat());
    b.extend_from_slice(&x.rgba);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, b);
}

impl State {
    /// Önceki açılıştan kalan listeyi hemen gösterir; güncel liste ardından gelir.
    fn cached(&mut self) {
        let Some(s) = store::read("uygulamalar") else { return };
        for x in s.lines() {
            let f: Vec<&str> = x.split('\t').collect();
            let [id, label, system, installed, ver, cat] = f[..] else { continue };
            self.apps.push(AppInfo { id: id.into(), label: label.into(), system: system == "1", installed: installed.parse().unwrap_or(0), cat: cat.parse().unwrap_or(-1) });
            self.icons.insert(id.into(), ver.parse().unwrap_or(0));
        }
        if self.apps.is_empty() {
            return;
        }
        ui(Event::Apps(self.apps.clone()));
        let mut lost = vec![];
        for part in self.apps.chunks(24) {
            let mut v = vec![];
            for a in part {
                match icon_read(&a.id, self.icons[&a.id]) {
                    Some(x) => v.push(x),
                    None => lost.push(a.id.clone()),
                }
            }
            ui(Event::Icons(v));
        }
        for id in lost {
            self.icons.remove(&id);
        }
    }

    fn refresh(&mut self, e: &Env) {
        let Some(la) = service(e, "launcherapps") else { return };
        let Some(um) = service(e, "user") else { return };
        let Some(users) = e.obj(LAUNCHER, la, "getProfiles", "()Ljava/util/List;", &[]) else { return };
        let mut apps = vec![];
        let mut want: Vec<(String, u64, Obj)> = vec![];
        each(e, users, |user| {
            let serial = e.long("android/os/UserManager", um, "getSerialNumberForUser", "(Landroid/os/UserHandle;)J", &[l(user)])?;
            let sig = "(Ljava/lang/String;Landroid/os/UserHandle;)Ljava/util/List;";
            let list = e.obj(LAUNCHER, la, "getActivityList", sig, &[l(null_mut()), l(user)])?;
            each(e, list, |x| {
                let comp = e.obj(INFO, x, "getComponentName", "()Landroid/content/ComponentName;", &[])?;
                let p = e.text("android/content/ComponentName", comp, "getPackageName", "()Ljava/lang/String;", &[])?;
                let c = e.text("android/content/ComponentName", comp, "getClassName", "()Ljava/lang/String;", &[])?;
                if p == PKG {
                    return None;
                }
                let label = e.text(INFO, x, "getLabel", "()Ljava/lang/CharSequence;", &[]).unwrap_or_else(|| p.clone());
                let ai = e.obj(INFO, x, "getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;", &[])?;
                let flags = e.field_int("android/content/pm/ApplicationInfo", ai, "flags").unwrap_or(0);
                // Güncelleme sonrası kurulum yolu değişir; simge önbelleği buna göre yenilenir.
                let src = e
                    .field_obj("android/content/pm/ApplicationInfo", ai, "sourceDir", "Ljava/lang/String;")
                    .and_then(|s| e.string(s))
                    .unwrap_or_default();
                let installed = e.long(INFO, x, "getFirstInstallTime", "()J", &[]).unwrap_or(0);
                let id = format!("{p}/{c}#{serial}");
                let ver = hash(&src);
                if self.icons.get(&id) != Some(&ver) {
                    want.push((id.clone(), ver, e.global(x)));
                }
                let label = label.replace(['\n', '\t'], " ").trim().to_string();
                let cat = e.field_int("android/content/pm/ApplicationInfo", ai, "category").unwrap_or(-1) as i8;
                apps.push(AppInfo { id, label, system: flags & 1 != 0, installed, cat });
                Some(())
            });
            Some(())
        });
        if apps.is_empty() {
            return;
        }
        apps.sort_by(|a, b| a.id.cmp(&b.id));
        if apps != self.apps {
            self.apps = apps;
            ui(Event::Apps(self.apps.clone()));
        }
        let fresh = !want.is_empty();
        let mut batch = vec![];
        for (id, ver, x) in want {
            let img = e.scope(|| icon(e, &id, x));
            e.drop_global(x);
            if let Some(img) = img {
                icon_write(ver, &img);
                self.icons.insert(id, ver);
                batch.push(img);
            }
            if batch.len() >= 12 {
                ui(Event::Icons(std::mem::take(&mut batch)));
            }
        }
        ui(Event::Icons(batch));
        let known: HashSet<&str> = self.apps.iter().map(|a| a.id.as_str()).collect();
        let before = self.icons.len();
        self.icons.retain(|k, _| known.contains(k.as_str()));
        let mut s = String::new();
        for a in &self.apps {
            // Simgesi alınamayanlar 0 sürümüyle yazılır ve sonraki açılışta yeniden denenir.
            let v = self.icons.get(&a.id).copied().unwrap_or(0);
            s += &format!("{}\t{}\t{}\t{}\t{v}\t{}\n", a.id, a.label, a.system as u8, a.installed, a.cat);
        }
        store::write("uygulamalar", s.as_bytes());
        if fresh || before != self.icons.len() {
            self.sweep();
        }
    }

    fn sweep(&self) {
        let keep: HashSet<_> = self.icons.iter().filter_map(|(k, v)| icon_file(k, *v)).collect();
        let Some(d) = store::DIR.get() else { return };
        // 2.0'ın simge önbelleği artık kullanılmıyor.
        for f in std::fs::read_dir(d.join("simge2")).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
        for f in std::fs::read_dir(d.join("simge3")).into_iter().flatten().flatten() {
            if !keep.contains(&f.path()) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    fn status(&mut self, e: &Env) {
        ui(Event::Perms(e.scope(|| crate::perm::state(e))));
        if let Some(c) = e.scope(|| crate::perm::country(e)) {
            ui(Event::Country(c));
        }
        if let Some(b) = is_default(e) {
            ui(Event::IsDefault(b));
        }
        let cr = e.obj(CTX, context(), "getContentResolver", "()Landroid/content/ContentResolver;", &[]);
        let on = cr
            .and_then(|cr| {
                let sig = "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;";
                e.call_static("android/provider/Settings$Secure", "getString", sig, &[l(cr), l(e.str("enabled_notification_listeners"))])
            })
            .and_then(|s| e.string(s))
            .is_some_and(|s| s.split(':').any(|c| c.starts_with(&format!("{PKG}/"))));
        ui(Event::NotifAccess(on));
        ui(Event::NotifLock(if on { Some(0) } else { e.scope(|| lock_state(e)) }));
        if !on {
            ui(Event::Notifs(HashMap::new()));
        } else if *lock(&LISTENER) != 0 {
            notifs(e);
        }

        if WANT_CALENDAR.load(Ordering::Relaxed) && granted(e, "android.permission.READ_CALENDAR") {
            ui(Event::Calendar(e.scope(|| next_event(e))));
        }
    }

    /// Daha önce seçilmiş resimleri diskten yükler.
    fn images(&mut self) {
        if WANT_WALL.load(Ordering::Relaxed) && !self.wall {
            if let Some(x) = image_read("duvar") {
                self.wall = true;
                ui(Event::Wall(Some(x)));
            }
        }
        if WANT_PHOTOS.load(Ordering::Relaxed) && !self.photos {
            let v: Vec<Image> = (0..8).filter_map(|k| image_read(&format!("foto{k}"))).collect();
            if !v.is_empty() {
                self.photos = true;
                ui(Event::Photos(v));
            }
        }
    }

    /// Seçilen resimler küçültülüp WinKaroid'in kendi klasörüne kopyalanır.
    fn picked(&mut self, e: &Env, many: bool, uris: &[String]) {
        if !many {
            if let Some(x) = uris.first().and_then(|u| e.scope(|| photo(e, u, 2048))) {
                image_write("duvar", &x);
                self.wall = true;
                ui(Event::Wall(Some(x)));
            }
            return;
        }
        let v: Vec<Image> = uris.iter().take(8).filter_map(|u| e.scope(|| photo(e, u, 1100))).collect();
        if v.is_empty() {
            return;
        }
        for k in 0..8 {
            match v.get(k) {
                Some(x) => image_write(&format!("foto{k}"), x),
                None => {
                    if let Some(d) = store::DIR.get() {
                        let _ = std::fs::remove_file(d.join(format!("foto{k}")));
                    }
                }
            }
        }
        self.photos = true;
        ui(Event::Photos(v));
    }
}

fn image_read(name: &str) -> Option<Image> {
    let mut b = std::fs::read(store::DIR.get()?.join(name)).ok()?;
    let n = |k: usize| b.get(k..k + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (w, h) = (n(0)?, n(4)?);
    if w == 0 || h == 0 || w > 2048 || h > 2048 || b.len() != (w * h * 4) as usize + 8 {
        return None;
    }
    b.drain(..8);
    Some(Image { w, h, rgba: b })
}
fn image_write(name: &str, x: &Image) {
    let mut b = x.w.to_le_bytes().to_vec();
    b.extend(x.h.to_le_bytes());
    b.extend_from_slice(&x.rgba);
    store::write(name, &b);
}

/// Telefonun dili Türkçe değilse arayüz İngilizce olur.
fn locale(e: &Env) -> Option<()> {
    let d = e.call_static("java/util/Locale", "getDefault", "()Ljava/util/Locale;", &[])?;
    let s = e.text("java/util/Locale", d, "getLanguage", "()Ljava/lang/String;", &[])?;
    ui(Event::SystemEnglish(s != "tr"));
    Some(())
}

/// Depolama, bellek, ses, çalışma süresi ve sıradaki alarm
fn device(e: &Env) {
    const S: &str = "android/os/StatFs";
    const A: &str = "android/media/AudioManager";
    let mut d = Device::default();
    if let Some(x) = e.new(S, "(Ljava/lang/String;)V", &[l(e.str("/data"))]) {
        let mb = |n| (e.long(S, x, n, "()J", &[]).unwrap_or(0).max(0) >> 20) as u64;
        d.disk = (mb("getAvailableBytes"), mb("getTotalBytes"));
    }
    if let Ok(s) = std::fs::read_to_string("/proc/meminfo") {
        let kb = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0);
        d.ram = (kb("MemAvailable:") >> 10, kb("MemTotal:") >> 10);
    }
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
    d.uptime = t.tv_sec as u64;
    if let Some(m) = service(e, "audio") {
        let get = |n| e.int(A, m, n, "(I)I", &[i(3)]).unwrap_or(0).clamp(0, 255) as u8;
        d.volume = (get("getStreamVolume"), get("getStreamMaxVolume"));
    }
    d.alarm = service(e, "alarm").and_then(|m| {
        let sig = "()Landroid/app/AlarmManager$AlarmClockInfo;";
        let x = e.obj("android/app/AlarmManager", m, "getNextAlarmClock", sig, &[])?;
        e.long("android/app/AlarmManager$AlarmClockInfo", x, "getTriggerTime", "()J", &[])
    });
    ui(Event::Device(d));
}

/// Pil, Wi-Fi ve şebeke gücü. Hiçbiri kullanıcı izni gerektirmez.
fn phone(e: &Env) {
    const B: &str = "android/os/BatteryManager";
    const T: &str = "android/telephony/TelephonyManager";
    let mut p = Phone::default();
    if let Some(b) = service(e, "batterymanager") {
        p.battery = e.int(B, b, "getIntProperty", "(I)I", &[i(4)]).unwrap_or(0).clamp(0, 100) as u8;
        p.charging = e.bool(B, b, "isCharging", "()Z", &[]);
    }
    p.saver = service(e, "power").is_some_and(|m| e.bool("android/os/PowerManager", m, "isPowerSaveMode", "()Z", &[]));
    p.wifi = service(e, "wifi").and_then(|w| {
        let sig = "()Landroid/net/wifi/WifiInfo;";
        let x = e.obj("android/net/wifi/WifiManager", w, "getConnectionInfo", sig, &[])?;
        let rssi = e.int("android/net/wifi/WifiInfo", x, "getRssi", "()I", &[])?;
        (-126..0).contains(&rssi).then(|| ((rssi + 95) / 10).clamp(0, 4) as u8)
    });
    p.cell = service(e, "phone").and_then(|t| {
        const READY: i32 = 5;
        if e.int(T, t, "getSimState", "()I", &[])? != READY {
            return None;
        }
        let g = e.obj(T, t, "getSignalStrength", "()Landroid/telephony/SignalStrength;", &[])?;
        Some(e.int("android/telephony/SignalStrength", g, "getLevel", "()I", &[])?.clamp(0, 4) as u8)
    });
    ui(Event::Phone(p));
    ui(Event::Net(net_state(e)));
}

/// java.util.List üzerinde, her öğe için ayrı başvuru kapsamıyla gezer.
pub fn each(e: &Env, list: Obj, mut f: impl FnMut(Obj) -> Option<()>) {
    let n = e.int("java/util/List", list, "size", "()I", &[]).unwrap_or(0);
    for k in 0..n {
        e.scope(|| {
            if let Some(o) = e.obj("java/util/List", list, "get", "(I)Ljava/lang/Object;", &[i(k)]) {
                f(o);
            }
        });
    }
}

/// Bir isteği Android'in hangi uygulamayla açacağı (seçici ekranı çıkacaksa `None`)
fn resolve(e: &Env, x: Obj) -> Option<String> {
    let pm = e.obj(CTX, context(), "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?;
    let sig = "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;";
    let r = e.obj("android/content/pm/PackageManager", pm, "resolveActivity", sig, &[l(x), i(0x10000)])?;
    let a = e.field_obj("android/content/pm/ResolveInfo", r, "activityInfo", "Landroid/content/pm/ActivityInfo;")?;
    let p = e.string(e.field_obj("android/content/pm/ActivityInfo", a, "packageName", "Ljava/lang/String;")?)?;
    (p != "android" && !p.contains("resolver")).then_some(p)
}

/// Telefonda seçili varsayılan uygulamaları rollere eşler (sıra: `kinds::ROLES`).
fn defaults(e: &Env) {
    const MAIN: &str = "android.intent.action.MAIN";
    let of = |k: &str| -> Option<(&'static str, &'static str, &'static str)> {
        Some(match k {
            "telefon" => ("android.intent.action.DIAL", "tel:", ""),
            "mesaj" => ("android.intent.action.SENDTO", "smsto:", ""),
            "kisiler" => (MAIN, "", "android.intent.category.APP_CONTACTS"),
            "tarayici" => ("android.intent.action.VIEW", "https://example.com", ""),
            "galeri" => (MAIN, "", "android.intent.category.APP_GALLERY"),
            "kamera" => ("android.media.action.STILL_IMAGE_CAMERA", "", ""),
            "posta" => ("android.intent.action.SENDTO", "mailto:", ""),
            "muzik" => (MAIN, "", "android.intent.category.APP_MUSIC"),
            "harita" => ("android.intent.action.VIEW", "geo:0,0", ""),
            "takvim" => (MAIN, "", "android.intent.category.APP_CALENDAR"),
            "saat" => ("android.intent.action.SHOW_ALARMS", "", ""),
            "hesap" => (MAIN, "", "android.intent.category.APP_CALCULATOR"),
            _ => return None,
        })
    };
    let mut v = vec![];
    for (k, r) in karo_core::kinds::ROLES.iter().enumerate() {
        let Some((action, uri, cat)) = of(r.1) else { continue };
        let p = e.scope(|| {
            let x = if uri.is_empty() {
                e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(action))])?
            } else {
                e.new(INTENT, "(Ljava/lang/String;Landroid/net/Uri;)V", &[l(e.str(action)), l(parse(e, uri)?)])?
            };
            if !cat.is_empty() {
                e.obj(INTENT, x, "addCategory", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str(cat))]);
            }
            resolve(e, x)
        });
        v.extend(p.map(|p| (k, p)));
    }
    ui(Event::Defaults(v));
}

fn is_default(e: &Env) -> Option<bool> {
    let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.intent.action.MAIN"))])?;
    e.obj(INTENT, x, "addCategory", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str("android.intent.category.HOME"))]);
    Some(resolve(e, x).as_deref() == Some(PKG))
}

/// Uygulama kurma/kaldırma, dil ve şarj yayınlarını dinler.
fn receiver(e: &Env) -> Option<()> {
    const F: &str = "android/content/IntentFilter";
    let cl = e.obj(CTX, context(), "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?;
    let sig = "(Ljava/lang/String;)Ljava/lang/Class;";
    let c = e.obj("java/lang/ClassLoader", cl, "loadClass", sig, &[l(e.str("com.rumer.winkaroid.Receiver"))])?;
    let r = e.obj("java/lang/Class", c, "newInstance", "()Ljava/lang/Object;", &[])?;
    let groups: [(&[&str], bool); 2] = [
        (&["android.intent.action.PACKAGE_ADDED", "android.intent.action.PACKAGE_REMOVED", "android.intent.action.PACKAGE_CHANGED"], true),
        (&["android.intent.action.LOCALE_CHANGED", "android.intent.action.ACTION_POWER_CONNECTED", "android.intent.action.ACTION_POWER_DISCONNECTED", "android.media.AUDIO_BECOMING_NOISY",
            "android.intent.action.SCREEN_OFF", "android.intent.action.SCREEN_ON", "android.intent.action.USER_PRESENT"], false),
    ];
    for (acts, scheme) in groups {
        let f = e.new(F, "()V", &[])?;
        for a in acts {
            e.call(F, f, "addAction", "(Ljava/lang/String;)V", &[l(e.str(a))]);
        }
        if scheme {
            e.call(F, f, "addDataScheme", "(Ljava/lang/String;)V", &[l(e.str("package"))]);
        }
        let sig = "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;";
        e.call(CTX, context(), "registerReceiver", sig, &[l(r), l(f)]);
    }
    // Kurma sonucu yalnız kendi içimizden gelir. Android 13 öncesi bayrağı tanımaz.
    let f = e.new(F, "(Ljava/lang/String;)V", &[l(e.str(installed_action()))])?;
    let sig = "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;I)Landroid/content/Intent;";
    const NOT_EXPORTED: i32 = 4;
    if e.call(CTX, context(), "registerReceiver", sig, &[l(r), l(f), i(NOT_EXPORTED)]).is_none() {
        e.call(CTX, context(), "registerReceiver", "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;", &[l(r), l(f)]);
    }
    Some(())
}

// ---- resimler -----------------------------------------------------------------------

/// Çizilebiliri verilen boyda RGBA (önceden çarpılmış) piksellere çevirir.
fn draw(e: &Env, d: Obj, w: i32, h: i32) -> Option<Vec<u8>> {
    let cfg = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
    let sig = "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;";
    let b = e.call_static("android/graphics/Bitmap", "createBitmap", sig, &[i(w), i(h), l(cfg)])?;
    let c = e.new("android/graphics/Canvas", "(Landroid/graphics/Bitmap;)V", &[l(b)])?;
    e.call("android/graphics/drawable/Drawable", d, "setBounds", "(IIII)V", &[i(0), i(0), i(w), i(h)])?;
    e.call("android/graphics/drawable/Drawable", d, "draw", "(Landroid/graphics/Canvas;)V", &[l(c)])?;
    let r = pixels(e, b).map(|p| p.2);
    e.call("android/graphics/Bitmap", b, "recycle", "()V", &[]);
    r
}

pub fn pixels(e: &Env, b: Obj) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut n = BitmapInfo::default();
        if ffi::AndroidBitmap_getInfo(e.0, b, &mut n) != 0 || n.format != 1 {
            return None;
        }
        let mut p = null_mut();
        if ffi::AndroidBitmap_lockPixels(e.0, b, &mut p) != 0 || p.is_null() {
            return None;
        }
        let row = n.width as usize * 4;
        let mut v = Vec::with_capacity(row * n.height as usize);
        for y in 0..n.height as usize {
            v.extend_from_slice(std::slice::from_raw_parts((p as *const u8).add(y * n.stride as usize), row));
        }
        ffi::AndroidBitmap_unlockPixels(e.0, b);
        Some((n.width, n.height, v))
    }
}

fn icon(e: &Env, id: &str, info: Obj) -> Option<IconImage> {
    const A: &str = "android/graphics/drawable/AdaptiveIconDrawable";
    let d = e.obj(INFO, info, "getIcon", "(I)Landroid/graphics/drawable/Drawable;", &[i(0)])?;
    if e.is(d, A) {
        let get = |n| e.obj(A, d, n, "()Landroid/graphics/drawable/Drawable;", &[]);
        let n = LAYER as i32;
        let empty = || vec![0u8; (LAYER * LAYER * 4) as usize];
        let fg = get("getForeground").and_then(|x| draw(e, x, n, n)).unwrap_or_else(empty);
        let bg = get("getBackground").and_then(|x| draw(e, x, n, n)).unwrap_or_else(empty);
        let p = iconproc::adaptive(&fg, &bg);
        return Some(IconImage { id: id.into(), rgba: p.rgba, mono: p.mono, full: p.full, color: p.color, grad: p.grad, tone: p.tone });
    }
    let rgba = draw(e, d, ICON as i32, ICON as i32)?;
    let tone = iconproc::tone(&rgba);
    Some(IconImage { id: id.into(), rgba, mono: false, full: true, color: None, grad: None, tone })
}

pub fn parse(e: &Env, uri: &str) -> Option<Obj> {
    e.call_static("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[l(e.str(uri))])
}

pub fn resolver(e: &Env) -> Option<Obj> {
    e.obj(CTX, context(), "getContentResolver", "()Landroid/content/ContentResolver;", &[])
}

const CURSOR: &str = "android/database/Cursor";

#[allow(clippy::too_many_arguments)]
pub fn query(e: &Env, uri: &str, cols: &[&str], filter: Option<&str>, order: &str, max: usize, mut f: impl FnMut(Obj)) -> Option<()> {
    let (cr, uri, cols) = (resolver(e)?, parse(e, uri)?, e.strings(cols)?);
    let sig = "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;";
    let filter = filter.map_or(null_mut(), |s| e.str(s));
    let args = [l(uri), l(cols), l(filter), l(null_mut()), l(e.str(order))];
    let c = e.obj("android/content/ContentResolver", cr, "query", sig, &args)?;
    let mut n = 0;
    while n < max && e.bool(CURSOR, c, "moveToNext", "()Z", &[]) {
        e.scope(|| f(c));
        n += 1;
    }
    e.call(CURSOR, c, "close", "()V", &[]);
    Some(())
}
fn cursor_long(e: &Env, c: Obj, k: i32) -> i64 {
    e.long(CURSOR, c, "getLong", "(I)J", &[i(k)]).unwrap_or(0)
}

/// Resmi en uzun kenarı `side` değerini aşmayacak şekilde, bellek taşırmadan açar.
pub fn photo(e: &Env, uri: &str, side: i32) -> Option<Image> {
    const O: &str = "android/graphics/BitmapFactory$Options";
    let cr = resolver(e)?;
    let uri = parse(e, uri)?;
    let open = || e.obj("android/content/ContentResolver", cr, "openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;", &[l(uri)]);
    let close = |s: Obj| e.call("java/io/InputStream", s, "close", "()V", &[]);
    let decode = |o: Obj| {
        let s = open()?;
        let sig = "(Ljava/io/InputStream;Landroid/graphics/Rect;Landroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;";
        let b = e.call_static("android/graphics/BitmapFactory", "decodeStream", sig, &[l(s), l(null_mut()), l(o)]);
        close(s);
        b
    };
    let o = e.new(O, "()V", &[])?;
    e.set_bool(O, o, "inJustDecodeBounds", true);
    decode(o);
    let (w, h) = (e.field_int(O, o, "outWidth")?, e.field_int(O, o, "outHeight")?);
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut k = 1;
    while w.max(h) / k > side {
        k *= 2;
    }
    e.set_bool(O, o, "inJustDecodeBounds", false);
    e.set_int(O, o, "inSampleSize", k);
    let turn = open()
        .and_then(|s| {
            let x = e.new("android/media/ExifInterface", "(Ljava/io/InputStream;)V", &[l(s)]);
            let sig = "(Ljava/lang/String;I)I";
            let v = x.and_then(|x| e.int("android/media/ExifInterface", x, "getAttributeInt", sig, &[l(e.str("Orientation")), i(1)]));
            close(s);
            v
        })
        .map_or(0, |v| match v {
            3 => 180,
            6 => 90,
            8 => 270,
            _ => 0,
        });
    let b = decode(o)?;
    let p = pixels(e, b);
    e.call("android/graphics/Bitmap", b, "recycle", "()V", &[]);
    let (w, h, v) = p?;
    let x = rotate(w, h, v, turn);
    (x.w <= side.max(2048) as u32 && x.h <= side.max(2048) as u32).then_some(x)
}

fn rotate(w: u32, h: u32, v: Vec<u8>, turn: i64) -> Image {
    if !matches!(turn, 90 | 180 | 270) {
        return Image { w, h, rgba: v };
    }
    let (nw, nh) = if turn == 180 { (w, h) } else { (h, w) };
    let mut out = Vec::with_capacity(v.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match turn {
                90 => (y, h - 1 - x),
                180 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            let k = ((sy * w + sx) * 4) as usize;
            out.extend_from_slice(&v[k..k + 4]);
        }
    }
    Image { w: nw, h: nh, rgba: out }
}

// ---- bildirimler ve takvim -------------------------------------------------------------

fn notifs(e: &Env) {
    const S: &str = "android/service/notification/StatusBarNotification";
    const N: &str = "android/app/Notification";
    const B: &str = "android/os/Bundle";
    // Kilit yalnız yerel başvuru alınırken tutulur; servis çağrısı sırasında tutulmaz.
    let me = {
        let g = lock(&LISTENER);
        if *g == 0 {
            return;
        }
        e.local(*g as Obj)
    };
    let sig = "()[Landroid/service/notification/StatusBarNotification;";
    let Some(all) = e.obj("android/service/notification/NotificationListenerService", me, "getActiveNotifications", sig, &[]) else { return };
    // paket -> (en yeni zaman, özet mi, içerik)
    let mut out: HashMap<String, (i64, bool, Notif)> = HashMap::new();
    for k in 0..e.array_len(all) {
        e.scope(|| {
            let s = e.array_get(all, k)?;
            let p = e.text(S, s, "getPackageName", "()Ljava/lang/String;", &[])?;
            let n = e.obj(S, s, "getNotification", "()Landroid/app/Notification;", &[])?;
            let x = e.field_obj(N, n, "extras", "Landroid/os/Bundle;")?;
            let ongoing = e.bool(S, s, "isOngoing", "()Z", &[]);
            let media = e.bool(B, x, "containsKey", "(Ljava/lang/String;)Z", &[l(e.str("android.mediaSession"))]);
            if ongoing && !media {
                return None;
            }
            let summary = e.field_int(N, n, "flags").unwrap_or(0) & 0x200 != 0;
            let get = |key: &str| {
                e.text(B, x, "getCharSequence", "(Ljava/lang/String;)Ljava/lang/CharSequence;", &[l(e.str(key))]).unwrap_or_default()
            };
            let (title, text) = (get("android.title"), get("android.text"));
            let when = e.long(S, s, "getPostTime", "()J", &[]).unwrap_or(0);
            let one = (!media && !summary) as u32;
            let r = out.entry(p).or_insert((i64::MIN, true, Notif::default()));
            r.2.count += one;
            // Grup özeti yalnızca tek tek bildirim yoksa gösterilir.
            if (r.1 && !summary) || (r.1 == summary && when > r.0) {
                (r.0, r.1, r.2.title, r.2.text) = (when, summary, title, text);
                (r.2.when, r.2.media) = (when, media);
            }
            Some(())
        });
    }
    ui(Event::Notifs(
        out.into_iter()
            .map(|(k, (_, summary, mut n))| {
                if summary && n.count == 0 {
                    n.count = 1;
                }
                (k, n)
            })
            .collect(),
    ));
}

fn next_event(e: &Env) -> Option<(String, String)> {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_REALTIME, &mut t) };
    let now = t.tv_sec as i64 * 1000;
    let uri = format!("content://com.android.calendar/instances/when/{now}/{}", now + 2 * 86_400_000);
    let mut out = None;
    query(e, &uri, &["title", "begin", "allDay"], Some("allDay=0"), "begin ASC", 12, |c| {
        let begin = cursor_long(e, c, 1);
        if out.is_some() || begin < now {
            return;
        }
        let title = e.text(CURSOR, c, "getString", "(I)Ljava/lang/String;", &[i(0)]).unwrap_or_default();
        let tm = |ms: i64| unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&((ms / 1000) as libc::time_t), &mut tm);
            tm
        };
        let (b, n) = (tm(begin), tm(now));
        let day = if b.tm_yday == n.tm_yday { "" } else { karo_core::tr::day(b.tm_wday as u8) };
        out = Some((title, format!("{day} {:02}:{:02}", b.tm_hour, b.tm_min).trim().to_string()));
    });
    out
}
