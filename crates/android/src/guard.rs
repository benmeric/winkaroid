//! Kilit ekranının Android tarafı. Ekran kapanınca `Lock` penceresi Android'in kilidinin üstüne konur;
//! yukarı kaydırınca kilidi açmak yine Android'e bırakılır (PIN, desen, parmak izi). Burada hiçbir güvenlik kararı verilmez.
use crate::activity::on_ui;
use crate::alarm::{now_ms, own, PENDING, PKG};
use crate::jni::{self, i, j, l, z, Env, Obj};
use crate::log;
use crate::radio::{builder, l2, B};
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{self, service, Task, CTX, INTENT};
use karo_core::lock::Track;
use karo_core::{update, Event};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;

const A: &str = "android/app/Activity";
const KG: &str = "android/app/KeyguardManager";

/// Kilit penceresi (JNI genel başvurusu)
static LOCK: Mutex<usize> = Mutex::new(0);
/// Ayarlarda açık
static ON: AtomicBool = AtomicBool::new(false);
/// Kilit ekranı gösteriliyor
static LOCKED: AtomicBool = AtomicBool::new(false);
/// Android'in kilidinden yanıt bekleniyor; her istekte artan sayı, 0: beklenmiyor
static WAITING: AtomicU32 = AtomicU32::new(0);
static TURN: AtomicU32 = AtomicU32::new(0);
/// Bu kilitlenişte Android'in kilidi görüldü ("Yok" ayarında hiç görülmez)
static SEEN: AtomicBool = AtomicBool::new(false);
/// Ana ekran önde (ekran kapanınca değişmez)
static HOME: AtomicBool = AtomicBool::new(false);
/// Bu süreçte pencere en az bir kez istendi
static ASKED: AtomicBool = AtomicBool::new(false);
/// Kapatılan Android kilidi (KeyguardLock)
static GATE: Mutex<usize> = Mutex::new(0);
static FOCUS: AtomicBool = AtomicBool::new(false);

fn ui(e: Event) {
    store::render(Msg::Ui(e));
}
fn guarded(e: &Env) -> bool {
    let on = service(e, "keyguard").is_some_and(|k| e.bool(KG, k, "isKeyguardLocked", "()Z", &[]));
    if on {
        SEEN.store(true, SeqCst);
    }
    on
}
pub fn secure(e: &Env) -> bool {
    service(e, "keyguard").is_some_and(|k| e.bool(KG, k, "isDeviceSecure", "()Z", &[]))
}
pub fn lit(e: &Env) -> bool {
    service(e, "power").is_some_and(|m| e.bool("android/os/PowerManager", m, "isInteractive", "()Z", &[]))
}
/// Bu etkinlik kilit penceresi mi?
pub fn mine(e: &Env, a: Obj) -> bool {
    let name = || {
        let c = e.obj("java/lang/Object", a, "getClass", "()Ljava/lang/Class;", &[])?;
        e.text("java/lang/Class", c, "getName", "()Ljava/lang/String;", &[])
    };
    name().is_some_and(|n| n.ends_with(".Lock"))
}
/// Açık/kapalı; kapatılınca bekleyen pencere de gider.
pub fn set(on: bool) {
    if ON.swap(on, SeqCst) && !on {
        on_ui(done);
    }
    on_ui(keyguard);
}
/// Başka bir uygulama öndeyken ekran kullanılıyor mu (çubuklar yalnız o zaman görünür)
pub fn free(e: &Env) -> bool {
    !HOME.load(SeqCst) && !LOCKED.load(SeqCst) && lit(e) && !guarded(e)
}
pub fn home(front: bool) {
    HOME.store(front, SeqCst);
    crate::over::refresh();
}
/// Ana ekran durdu: ekran kapandığı için mi, başka uygulama açıldığı için mi?
pub fn home_gone(e: &Env) {
    if lit(e) {
        home(false);
    }
}

/// Şifresiz (kaydırmalı) Android kilidi, WinKaroid'inki açıkken kapatılır ki üst üste iki kilit ekranı olmasın.
/// PIN ya da desen varsa Android buna izin vermez. Süreç kapanırsa Android kendi kilidini kendisi geri açar.
fn keyguard(e: &Env) {
    const L: &str = "android/app/KeyguardManager$KeyguardLock";
    let want = ON.load(SeqCst) && crate::perm::overlay(e) && !secure(e);
    let mut g = lock(&GATE);
    if want && *g == 0 {
        let x = service(e, "keyguard").and_then(|k| e.obj(KG, k, "newKeyguardLock", "(Ljava/lang/String;)Landroid/app/KeyguardManager$KeyguardLock;", &[l(e.str("winkaroid"))]));
        if let Some(x) = x {
            if e.call(L, x, "disableKeyguard", "()V", &[]).is_some() {
                *g = e.global(x) as usize;
            } else {
                log!("Android kilidi kapatılamadı: {}", jni::last_error());
            }
        }
    } else if !want && *g != 0 {
        let x = std::mem::take(&mut *g) as Obj;
        e.call(L, x, "reenableKeyguard", "()V", &[]);
        e.drop_global(x);
    }
}

fn open(e: &Env) -> bool {
    ASKED.store(true, SeqCst);
    let go = || {
        let x = own(e, "Lock", "com.rumer.winkaroid.LOCK")?;
        // NEW_TASK | NO_ANIMATION | EXCLUDE_FROM_RECENTS
        e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000 | 0x0001_0000 | 0x0080_0000)]);
        e.call(CTX, context(), "startActivity", "(Landroid/content/Intent;)V", &[l(x)])
    };
    let ok = go().is_some();
    if !ok {
        log!("kilit ekranı açılamadı: {}", jni::last_error());
    }
    ok
}
fn say(e: &Env) {
    ui(Event::Lock(secure(e), HOME.load(SeqCst)));
}

/// Ekran ve kilit yayınları (ana iş parçacığı)
pub fn received(e: &Env, action: &str) -> bool {
    if action.ends_with("SCREEN_OFF") {
        keyguard(e);
    }
    if action.contains("SCREEN_O") || action.ends_with("USER_PRESENT") {
        crate::over::refresh();
        store::render(Msg::Bars);
    }
    match action {
        "android.intent.action.SCREEN_OFF" => {
            (SEEN.store(false, SeqCst), WAITING.store(0, SeqCst));
            // Görüşmede ya da alarm çalarken araya girilmez.
            let busy = service(e, "audio").is_some_and(|m| e.int("android/media/AudioManager", m, "getMode", "()I", &[]).unwrap_or(0) != 0);
            let home = HOME.load(SeqCst);
            if ON.load(SeqCst) && !busy && !crate::alarm::ringing() && (home || LOCKED.load(SeqCst) || crate::perm::overlay(e)) {
                LOCKED.store(true, SeqCst);
                say(e);
                open(e);
            }
        }
        "android.intent.action.SCREEN_ON" => {
            if LOCKED.load(SeqCst) {
                guarded(e);
            }
            if LOCKED.load(SeqCst) || crate::over::on() {
                store::work(Task::Phone);
            }
        }
        "android.intent.action.USER_PRESENT" => {
            // Ekran kilidi "Yok" olan telefonda bu haber ekran açılır açılmaz gelir; orada yalnız kaydırma açar.
            if LOCKED.load(SeqCst) && (secure(e) || SEEN.load(SeqCst) || WAITING.load(SeqCst) != 0) {
                done(e);
            }
        }
        _ => return false,
    }
    true
}

/// Kilit bitti: pencere iz bırakmadan kapanır, alttaki uygulama kaldığı yerden görünür.
fn done(e: &Env) {
    WAITING.store(0, SeqCst);
    if LOCKED.swap(false, SeqCst) {
        ui(Event::Unlocked);
        crate::over::refresh();
    }
    let a = std::mem::take(&mut *lock(&LOCK)) as Obj;
    if !a.is_null() {
        e.call(A, a, "finishAndRemoveTask", "()V", &[]);
        e.call(A, a, "overridePendingTransition", "(II)V", &[i(0), i(0)]);
        e.drop_global(a);
    }
}
/// Sayfa yukarı kalktı: Android'in kilidi açılsın.
pub fn unlock() {
    on_ui(|e| {
        if !guarded(e) {
            return done(e);
        }
        let n = TURN.fetch_add(1, SeqCst) + 1;
        WAITING.store(n, SeqCst);
        let ask = |a: Obj| e.call(KG, service(e, "keyguard")?, "requestDismissKeyguard", "(Landroid/app/Activity;Landroid/app/KeyguardManager$KeyguardDismissCallback;)V", &[l(a), l(null_mut())]);
        let own = *lock(&LOCK) as Obj;
        let asked = if own.is_null() { store::with_activity(|a, real| if real { ask(a) } else { None }) } else { ask(own) };
        if asked.is_none() {
            log!("kilit açma istenemedi: {}", jni::last_error());
        }
        // Android isteği yanıtsız bırakırsa sayfa siyah kalmasın.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1800));
            on_ui(move |e| {
                if WAITING.load(SeqCst) == n && FOCUS.load(SeqCst) {
                    settle(e);
                }
            });
        });
    });
}
/// PIN ekranı kapandı: ya kilit açıldı ya da vazgeçildi.
fn settle(e: &Env) {
    if WAITING.swap(0, SeqCst) != 0 {
        if guarded(e) {
            ui(Event::LockBack);
        } else {
            done(e);
        }
    }
}

// ---- Lock etkinliği (ana iş parçacığı) --------------------------------------------------------

pub fn created(e: &Env, a: Obj) {
    store::swap_global(&LOCK, e, Some(a));
    if e.call(A, a, "setShowWhenLocked", "(Z)V", &[z(true)]).is_none() {
        // Android 8.0: SHOW_WHEN_LOCKED
        if let Some(w) = e.obj(A, a, "getWindow", "()Landroid/view/Window;", &[]) {
            e.call("android/view/Window", w, "addFlags", "(I)V", &[i(0x0008_0000)]);
        }
    }
    if LOCKED.load(SeqCst) {
        return;
    }
    if ASKED.load(SeqCst) {
        // Pencere açılırken parmak izi kilidi çoktan açmış: hiç görünmeden kapanır.
        return done(e);
    }
    // Android süreci baştan başlattıysa kilit durumu da baştan kurulur.
    LOCKED.store(true, SeqCst);
    say(e);
}
/// Kilit sayfasında üst çubuk hep WinKaroid'indir, simgeler açık renklidir.
pub fn bars(e: &Env, a: Obj) {
    let go = || {
        let w = e.obj(A, a, "getWindow", "()Landroid/view/Window;", &[])?;
        let d = e.obj("android/view/Window", w, "getDecorView", "()Landroid/view/View;", &[])?;
        let nav = if store::BARS.load(SeqCst) & 4 != 0 { 0x1002 } else { 0 };
        e.call("android/view/View", d, "setSystemUiVisibility", "(I)V", &[i(0x700 | 0x1004 | nav)])
    };
    go();
}
pub fn focus(e: &Env, has: bool) {
    FOCUS.store(has, SeqCst);
    if has {
        guarded(e);
        settle(e);
    }
}
/// Pencere arkada kaldı. Android'in kilidi hiç yoksa ve başka bir uygulama öne geldiyse (arama gibi) kilit biter.
pub fn stopped(e: &Env) {
    if !lit(e) || !LOCKED.load(SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(700));
        on_ui(|e| {
            if LOCKED.load(SeqCst) && lit(e) && !HOME.load(SeqCst) && !FOCUS.load(SeqCst) && !guarded(e) {
                done(e);
            }
        });
    });
}
pub fn destroyed(e: &Env, a: Obj) {
    let mut g = lock(&LOCK);
    if *g != 0 && e.same(*g as Obj, a) {
        e.drop_global(*g as Obj);
        *g = 0;
    }
}
/// Alarm sustu: altında bekleyen kilit ekranı yeniden öne gelir.
pub fn again(e: &Env) {
    if LOCKED.load(SeqCst) && guarded(e) {
        open(e);
    }
}
/// Kilit açılmadan çekim yapan kamera; çekilenler dışında hiçbir şeye erişemez.
pub fn camera(e: &Env) {
    for s in ["android.media.action.STILL_IMAGE_CAMERA_SECURE", "android.media.action.STILL_IMAGE_CAMERA"] {
        let go = || {
            let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(s))])?;
            e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000)]);
            e.call(CTX, context(), "startActivity", "(Landroid/content/Intent;)V", &[l(x)])
        };
        if go().is_some() {
            return;
        }
    }
}

/// Çalan parça. Bildirim erişimi verilmişse okunabilir; yalnız ekranda gösterilir.
pub fn track(e: &Env) {
    const M: &str = "android/media/session/MediaSessionManager";
    const C: &str = "android/media/session/MediaController";
    const S: &str = "android/media/session/PlaybackState";
    const D: &str = "android/media/MediaMetadata";
    let go = || {
        let m = service(e, "media_session")?;
        let c = e.new("android/content/ComponentName", "(Ljava/lang/String;Ljava/lang/String;)V", &[l(e.str(PKG)), l(e.str(&format!("{PKG}.Listener")))])?;
        let v = e.obj(M, m, "getActiveSessions", "(Landroid/content/ComponentName;)Ljava/util/List;", &[l(c)])?;
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
        let now = t.tv_sec as i64 * 1000;
        let mut best: Option<Track> = None;
        sys::each(e, v, |x| {
            if best.as_ref().is_some_and(|b| b.playing) || e.text(C, x, "getPackageName", "()Ljava/lang/String;", &[])? == PKG {
                return None;
            }
            let s = e.obj(C, x, "getPlaybackState", "()Landroid/media/session/PlaybackState;", &[])?;
            // 3 çalıyor, 6 yükleniyor, 2 duraklatıldı
            let k = e.int(S, s, "getState", "()I", &[])?;
            let playing = matches!(k, 3 | 6);
            let fresh = now - e.long(S, s, "getLastPositionUpdateTime", "()J", &[]).unwrap_or(0) < 10 * 60_000;
            if !(playing || k == 2 && fresh && best.is_none()) {
                return None;
            }
            let d = e.obj(C, x, "getMetadata", "()Landroid/media/MediaMetadata;", &[])?;
            let get = |n: &str| e.text(D, d, "getText", "(Ljava/lang/String;)Ljava/lang/CharSequence;", &[l(e.str(&format!("android.media.metadata.{n}")))]).filter(|s| !s.trim().is_empty());
            let title = get("TITLE").or_else(|| get("DISPLAY_TITLE"))?;
            best = Some(Track { title, artist: get("ARTIST").or_else(|| get("DISPLAY_SUBTITLE")).or_else(|| get("ALBUM_ARTIST")).unwrap_or_default(), playing });
            Some(())
        });
        best
    };
    ui(Event::Track(go()));
}

// ---- yeni sürüm bildirimi ------------------------------------------------------------------------

pub const UPDATE: &str = "com.rumer.winkaroid.UPDATE";
const CHECK: &str = "com.rumer.winkaroid.UPDATE_CHECK";

fn setting(name: &str) -> bool {
    store::read("ayarlar").and_then(|s| s.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=').map(|v| v != "false"))).unwrap_or(true)
}
/// Günde iki kez, telefonu uyandırmadan, Android'in uygun gördüğü anda
pub fn watch(e: &Env) {
    let go = || {
        let m = service(e, "alarm")?;
        let x = own(e, "Receiver", CHECK)?;
        // Kuruluysa (FLAG_NO_CREATE) yeniden kurulmaz; yoksa her açılışta süre baştan başlardı.
        let p = |f: i32| e.call_static(PENDING, "getBroadcast", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[l(context()), i(9), l(x), i(f | crate::alarm::FIXED)]);
        if p(0x2000_0000).is_some_and(|p| !p.is_null()) {
            return Some(());
        }
        const RTC: i32 = 1;
        e.call("android/app/AlarmManager", m, "setInexactRepeating", "(IJJLandroid/app/PendingIntent;)V", &[i(RTC), j(now_ms() + 3_600_000), j(43_200_000), l(p(0x0800_0000)?)])?;
        Some(())
    };
    if go().is_none() {
        log!("sürüm denetimi kurulamadı: {}", jni::last_error());
    }
}
/// Denetim vakti. `me`: alıcı; iş bitene dek süreç açık tutulur.
pub fn check(e: &Env, me: Obj, action: &str) -> bool {
    if matches!(action, "android.intent.action.BOOT_COMPLETED" | "android.intent.action.MY_PACKAGE_REPLACED") {
        watch(e);
        return false;
    }
    if action != CHECK {
        return false;
    }
    if !setting("updates") || !setting("update_note") {
        return true;
    }
    let hold = e.obj("android/content/BroadcastReceiver", me, "goAsync", "()Landroid/content/BroadcastReceiver$PendingResult;", &[]).map(|o| e.global(o) as usize);
    std::thread::spawn(move || {
        let Some(e) = jni::attach() else { return };
        e.scope(|| {
            if let Ok(s) = sys::text(&e, &update::request()) {
                if let Some(r) = update::parse(&s).filter(|r| r.version > update::current() && r.full.is_some()) {
                    note(&e, &update::name(r.version), r.notes.lines().next().unwrap_or(""));
                }
            }
            if let Some(h) = hold {
                e.call("android/content/BroadcastReceiver$PendingResult", h as Obj, "finish", "()V", &[]);
                e.drop_global(h as Obj);
            }
        });
        jni::detach();
    });
    true
}
/// Aynı sürüm için yalnız bir kez
pub fn note(e: &Env, version: &str, text: &str) {
    if store::read("bildirilen").as_deref() == Some(version) {
        return;
    }
    let go = || {
        let b = builder(e, "surum", l2("WinKaroid güncellemeleri", "WinKaroid updates"), 3)?;
        let flag = |n: &str, v: bool| e.obj(B, b, n, "(Z)Landroid/app/Notification$Builder;", &[z(v)]);
        (flag("setOngoing", false), flag("setAutoCancel", true));
        let put = |n: &str, s: &str| e.obj(B, b, n, "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;", &[l(e.str(s))]);
        put("setContentTitle", &format!("WinKaroid {version} {}", l2("hazır", "is ready")));
        put("setContentText", if text.is_empty() { l2("Güncellemek için dokun", "Tap to update") } else { text });
        let x = own(e, "Main", UPDATE)?;
        e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000)]);
        let p = e.call_static(PENDING, "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[l(context()), i(10), l(x), i(0x0800_0000 | crate::alarm::FIXED)])?;
        e.obj(B, b, "setContentIntent", "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;", &[l(p)]);
        let n = e.obj(B, b, "build", "()Landroid/app/Notification;", &[])?;
        e.call("android/app/NotificationManager", service(e, "notification")?, "notify", "(ILandroid/app/Notification;)V", &[i(3), l(n)])
    };
    // İzin yoksa görülmemiştir; izin verilince yeniden denenir.
    if crate::perm::state(e) & karo_core::app::perm::NOTIFY != 0 && go().is_some() {
        store::write("bildirilen", version.as_bytes());
    }
}
