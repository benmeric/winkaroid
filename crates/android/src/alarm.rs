//! WinKaroid'in kendi alarmı: telefon uyurken de vaktinde uyanır, çalar, kilit ekranının üstünde görünür.
//! Kayıtlar dosyadadır; telefon yeniden başlayınca ya da saat değişince yeniden kurulur.
use crate::activity::on_ui;
use crate::jni::{self, f, i, j, l, z, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{service, start, CTX, INTENT};
use karo_core::alarms::{parse, soonest, Ring};
use karo_core::Event;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const PKG: &str = "com.rumer.winkaroid";
const FIRE: &str = "com.rumer.winkaroid.ALARM";
const STOP: &str = "com.rumer.winkaroid.ALARM_STOP";
const SNOOZE: &str = "com.rumer.winkaroid.ALARM_SNOOZE";
pub const SHOW: &str = "com.rumer.winkaroid.RING";
const MANAGER: &str = "android/app/AlarmManager";
pub const PENDING: &str = "android/app/PendingIntent";
const UPDATE: i32 = 0x0800_0000;
pub const FIXED: i32 = 0x0400_0000;
/// Ertelemede kaç dakika sonra
const LATER: i64 = 10;

/// Şu an çalan
static RINGING: Mutex<Option<Ring>> = Mutex::new(None);
/// Her çalışta artar; eski iş parçacığı bunu görünce susar.
static TURN: AtomicU32 = AtomicU32::new(0);

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
fn offset(ms: i64) -> i64 {
    let t = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_gmtoff as i64
}
/// Kendi bileşenimize giden niyet
pub fn own(e: &Env, class: &str, action: &str) -> Option<Obj> {
    let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(action))])?;
    e.obj(INTENT, x, "setClassName", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str(PKG)), l(e.str(&format!("{PKG}.{class}")))])?;
    Some(x)
}
/// Kendi alıcımıza giden, sonradan çalışacak niyet
pub fn later(e: &Env, action: &str, flags: i32) -> Option<Obj> {
    let x = own(e, "Receiver", action)?;
    e.call_static(PENDING, "getBroadcast", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[l(context()), i(7), l(x), i(UPDATE | flags)])
}
fn screen(e: &Env) -> Option<Obj> {
    let x = own(e, "Main", SHOW)?;
    // NEW_TASK
    e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000)]);
    Some(x)
}
fn screen_later(e: &Env) -> Option<Obj> {
    e.call_static(PENDING, "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[l(context()), i(8), l(screen(e)?), i(UPDATE | FIXED)])
}

/// Erteleneni de hesaba katarak sıradaki çalış
fn upcoming(after: i64) -> Option<(i64, Ring)> {
    let v = parse(&store::read("alarmlar").unwrap_or_default());
    let snoozed = store::read("ertelenen").and_then(|s| Ring::read(&s)).filter(|r| r.at > after).map(|r| (r.at, r));
    soonest(&v, after, &offset).into_iter().chain(snoozed).min_by_key(|x| x.0)
}

/// Listeyi saklar ve sıradakini kurar.
pub fn set(e: &Env, text: &str) {
    store::write("alarmlar", text.as_bytes());
    arm(e);
}
pub fn arm(e: &Env) {
    let go = || {
        let m = service(e, "alarm")?;
        let p = later(e, FIRE, FIXED)?;
        let Some((at, r)) = upcoming(now_ms()) else {
            store::write("kurulu", b"");
            return e.call(MANAGER, m, "cancel", "(Landroid/app/PendingIntent;)V", &[l(p)]);
        };
        store::write("kurulu", r.write().as_bytes());
        // Alarm saati olarak kurulan, pil tasarrufunda da vaktinde çalar ve durum çubuğunda görünür.
        let exact = || {
            let c = e.new("android/app/AlarmManager$AlarmClockInfo", "(JLandroid/app/PendingIntent;)V", &[j(at), l(screen_later(e)?)])?;
            e.call(MANAGER, m, "setAlarmClock", "(Landroid/app/AlarmManager$AlarmClockInfo;Landroid/app/PendingIntent;)V", &[l(c), l(p)])
        };
        exact().or_else(|| e.call(MANAGER, m, "setAndAllowWhileIdle", "(IJLandroid/app/PendingIntent;)V", &[i(0), j(at), l(p)]))
    };
    if go().is_none() {
        log!("alarm kurulamadı: {}", jni::last_error());
    }
}

/// Alıcıya gelen niyet alarmınsa işler.
pub fn received(e: &Env, action: &str) -> bool {
    match action {
        FIRE => {
            let r = store::read("kurulu").and_then(|s| Ring::read(&s)).filter(|r| r.at <= now_ms() + 2_000);
            // Saat ileri alınıp saatler önceki alarm düşerse çalmaz.
            if let Some(r) = r.filter(|r| now_ms() - r.at < 15 * 60_000) {
                fire(e, r);
            }
            arm(e);
        }
        STOP => answer(e, false),
        SNOOZE => answer(e, true),
        "android.intent.action.BOOT_COMPLETED" | "android.intent.action.MY_PACKAGE_REPLACED" | "android.intent.action.TIME_SET" | "android.intent.action.TIMEZONE_CHANGED"
        | "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" => arm(e),
        _ => return false,
    }
    true
}

fn fire(e: &Env, r: Ring) {
    *lock(&RINGING) = Some(r);
    let go = || {
        let x = own(e, "Work", FIRE)?;
        e.obj(CTX, context(), "startForegroundService", "(Landroid/content/Intent;)Landroid/content/ComponentName;", &[l(x)])
    };
    if go().is_none() {
        // Hizmet başlatılamazsa da ses çıksın.
        log!("alarm hizmeti açılamadı: {}", jni::last_error());
        ring();
    }
}
/// Hizmet başladı: bildirim, ses ve ekran (ana iş parçacığı)
pub fn serve(e: &Env, me: Obj) {
    let Some(r) = lock(&RINGING).clone() else {
        // Ön plan sözü verildiği için bildirim gösterilip hemen kapatılır.
        show(e, me, &Ring::default());
        return crate::radio::quit(e, me);
    };
    show(e, me, &r);
    ring();
    wake(e);
    store::render(Msg::Ui(Event::Ring(Some(r))));
    // Üstte gösterme izni varsa başka uygulama açıkken de tam ekran gelir; yoksa bildirim olarak düşer.
    if crate::perm::overlay(e) {
        if let Some(x) = screen(e) {
            start(e, x);
        }
    }
}
fn show(e: &Env, me: Obj, r: &Ring) -> Option<()> {
    use crate::radio::{button, builder, l2, B};
    let b = builder(e, "alarm", l2("Alarmlar", "Alarms"), 4)?;
    let text = |n: &str, s: &str| e.obj(B, b, n, "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;", &[l(e.str(s))]);
    let what = if r.timer { l2("Süre doldu", "Time is up") } else { l2("Alarm", "Alarm") };
    text("setContentTitle", if r.name.is_empty() { what } else { &r.name });
    let t = (r.at / 1000 + offset(r.at)).rem_euclid(86_400);
    text("setContentText", &format!("{what} · {:02}:{:02}", t / 3600, t / 60 % 60));
    e.obj(B, b, "setCategory", "(Ljava/lang/String;)Landroid/app/Notification$Builder;", &[l(e.str("alarm"))]);
    // Kilit ekranında da bütünüyle görünür.
    e.obj(B, b, "setVisibility", "(I)Landroid/app/Notification$Builder;", &[i(1)]);
    if let Some(p) = screen_later(e) {
        e.obj(B, b, "setContentIntent", "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;", &[l(p)]);
        e.obj(B, b, "setFullScreenIntent", "(Landroid/app/PendingIntent;Z)Landroid/app/Notification$Builder;", &[l(p), z(true)]);
    }
    button(e, b, l2("Ertele", "Snooze"), SNOOZE);
    button(e, b, l2("Kapat", "Dismiss"), STOP);
    crate::radio::foreground(e, me, b, 1)
}
/// Ekranı açar, kilidin üstünde görünmeye izin verir.
fn wake(e: &Env) {
    store::with_activity(|a, real| {
        if real {
            over_lock(e, a, true);
        }
    });
}
fn over_lock(e: &Env, a: Obj, on: bool) {
    const A: &str = "android/app/Activity";
    // Android 8.1 öncesinde yöntem yoktur, pencere bayrağı kullanılır.
    let new = e.call(A, a, "setShowWhenLocked", "(Z)V", &[z(on)]).is_some();
    e.call(A, a, "setTurnScreenOn", "(Z)V", &[z(on)]);
    let Some(w) = e.obj(A, a, "getWindow", "()Landroid/view/Window;", &[]) else { return };
    let bits = 0x80 | if new { 0 } else { 0x0008_0000 | 0x0020_0000 };
    e.call("android/view/Window", w, if on { "addFlags" } else { "clearFlags" }, "(I)V", &[i(bits)]);
}
/// Etkinlik alarm çalarken açıldıysa
pub fn opened(e: &Env, a: Obj) {
    if let Some(r) = lock(&RINGING).clone() {
        over_lock(e, a, true);
        store::render(Msg::Ui(Event::Ring(Some(r))));
    }
}
pub fn ringing() -> bool {
    lock(&RINGING).is_some()
}
fn hush(e: &Env) {
    TURN.fetch_add(1, Ordering::SeqCst);
    *lock(&RINGING) = None;
    crate::guard::again(e);
    store::with_activity(|a, real| {
        if real {
            over_lock(e, a, false);
        }
    });
    store::render(Msg::Ui(Event::Ring(None)));
    crate::radio::release(e, 1);
}
/// Kullanıcı düğmeye bastı.
pub fn answer(e: &Env, later: bool) {
    MISSED.store(0, Ordering::SeqCst);
    if later { snooze(e) } else { stop(e) }
}
fn stop(e: &Env) {
    hush(e);
    arm(e);
}
fn snooze(e: &Env) {
    let Some(mut r) = lock(&RINGING).clone() else { return stop(e) };
    r.at = now_ms() + LATER * 60_000;
    r.timer = false;
    store::write("ertelenen", r.write().as_bytes());
    stop(e);
}

/// Üst üste kaç kez ilgilenilmedi
static MISSED: AtomicU32 = AtomicU32::new(0);
/// Ses ve titreşim kendi iş parçacığında; on dakika ilgilenilmezse ertelenir.
fn ring() {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(r) = lock(&RINGING).clone() else { return };
    let _ = std::thread::Builder::new().name("karo-alarm".into()).spawn(move || {
        let Some(e) = jni::attach() else { return };
        e.scope(|| sound(&e, &r, turn));
        let forgotten = TURN.load(Ordering::SeqCst) == turn;
        if forgotten {
            let again = !r.timer && MISSED.fetch_add(1, Ordering::SeqCst) < 3;
            // Pencere işleri ana iş parçacığında yapılır; pencere yoksa doğrudan susturulur.
            if *lock(&store::ACTIVITY) != 0 {
                on_ui(move |e| {
                    if TURN.load(Ordering::SeqCst) == turn {
                        if again { snooze(e) } else { stop(e) }
                    }
                });
            } else {
                e.scope(|| if again { snooze(&e) } else { stop(&e) });
            }
        }
        jni::detach();
    });
}
fn player(e: &Env, tone: &str) -> Option<Obj> {
    const P: &str = "android/media/MediaPlayer";
    const A: &str = "android/media/AudioAttributes$Builder";
    let p = e.new(P, "()V", &[])?;
    let go = || {
        let b = e.new(A, "()V", &[])?;
        // 4: alarm, 4: kısa ses
        e.obj(A, b, "setUsage", "(I)Landroid/media/AudioAttributes$Builder;", &[i(4)])?;
        e.obj(A, b, "setContentType", "(I)Landroid/media/AudioAttributes$Builder;", &[i(4)])?;
        let a = e.obj(A, b, "build", "()Landroid/media/AudioAttributes;", &[])?;
        e.call(P, p, "setAudioAttributes", "(Landroid/media/AudioAttributes;)V", &[l(a)])?;
        if let Some(path) = tone.strip_prefix("file:") {
            e.call(P, p, "setDataSource", "(Ljava/lang/String;)V", &[l(e.str(path))])?;
        } else {
            e.call(P, p, "setDataSource", "(Landroid/content/Context;Landroid/net/Uri;)V", &[l(context()), l(crate::sys::parse(e, tone)?)])?;
        }
        e.call(P, p, "setLooping", "(Z)V", &[z(true)])?;
        e.call(P, p, "prepare", "()V", &[])?;
        e.call(P, p, "setVolume", "(FF)V", &[f(0.15), f(0.15)]);
        e.call(P, p, "start", "()V", &[])
    };
    if go().is_none() {
        e.call(P, p, "release", "()V", &[]);
        return None;
    }
    Some(p)
}
/// Telefonda hiç alarm sesi yoksa kullanılacak küçük zil
fn bell() -> Option<String> {
    let at = store::DIR.get()?.join("zil.wav");
    if !at.exists() {
        const HZ: u32 = 22_050;
        let n = HZ * 2;
        let s: Vec<u8> = (0..n)
            .flat_map(|k| {
                let t = k as f32 / HZ as f32;
                let (beat, on) = (t % 0.25, t < 1.0);
                let v = if on { (-beat * 14.0).exp() * ((t * 880.0 * std::f32::consts::TAU).sin() * 0.6 + (t * 1318.5 * std::f32::consts::TAU).sin() * 0.35) } else { 0.0 };
                ((v * 30_000.0) as i16).to_le_bytes()
            })
            .collect();
        let mut w = b"RIFF".to_vec();
        w.extend((36 + s.len() as u32).to_le_bytes());
        w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        w.extend(HZ.to_le_bytes());
        w.extend((HZ * 2).to_le_bytes());
        w.extend(b"\x02\0\x10\0data");
        w.extend((s.len() as u32).to_le_bytes());
        w.extend(s);
        std::fs::write(&at, w).ok()?;
    }
    Some(format!("file:{}", at.display()))
}
fn sound(e: &Env, r: &Ring, turn: u32) {
    const P: &str = "android/media/MediaPlayer";
    const V: &str = "android/os/Vibrator";
    const R: &str = "android/media/RingtoneManager";
    let held = crate::radio::wakelock(e, "karo:alarm", 11 * 60_000);
    let usual = || {
        let u = e
            .call_static(R, "getActualDefaultRingtoneUri", "(Landroid/content/Context;I)Landroid/net/Uri;", &[l(context()), i(4)])
            .or_else(|| e.call_static(R, "getDefaultUri", "(I)Landroid/net/Uri;", &[i(4)]))?;
        e.text("android/net/Uri", u, "toString", "()Ljava/lang/String;", &[])
    };
    let p = if r.tone == "-" {
        None
    } else {
        Some(r.tone.clone()).filter(|t| !t.is_empty()).and_then(|t| player(e, &t)).or_else(|| usual().and_then(|t| player(e, &t))).or_else(|| bell().and_then(|t| player(e, &t)))
    };
    let shake = service(e, "vibrator").filter(|_| r.buzz);
    let from = Instant::now();
    let mut next = Duration::ZERO;
    while TURN.load(Ordering::SeqCst) == turn && from.elapsed() < Duration::from_secs(600) {
        let t = from.elapsed();
        // Ses yarım dakikada yavaşça açılır.
        if let Some(p) = p {
            let v = (0.15 + t.as_secs_f32() / 30.0).min(1.0);
            e.call(P, p, "setVolume", "(FF)V", &[f(v), f(v)]);
        }
        if let (Some(v), true) = (shake, t >= next) {
            e.call(V, v, "vibrate", "(J)V", &[j(600)]);
            next = t + Duration::from_millis(1400);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if let Some(p) = p {
        e.call(P, p, "stop", "()V", &[]);
        e.call(P, p, "release", "()V", &[]);
    }
    if let Some(v) = shake {
        e.call(V, v, "cancel", "()V", &[]);
    }
    crate::radio::wakelock_off(e, held);
}

/// Telefonun ses seçicisi
pub const PICK_TONE: i32 = 54;
pub fn pick_tone(now: String) {
    on_ui(move |e| {
        let go = || {
            const K: &str = "android.intent.extra.ringtone.";
            let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.intent.action.RINGTONE_PICKER"))])?;
            e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[l(e.str(&format!("{K}TYPE"))), i(4)]);
            for k in ["SHOW_DEFAULT", "SHOW_SILENT"] {
                e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Z)Landroid/content/Intent;", &[l(e.str(&format!("{K}{k}"))), z(true)]);
            }
            if let Some(u) = Some(&now).filter(|n| n.contains("://")).and_then(|n| crate::sys::parse(e, n)) {
                e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;", &[l(e.str(&format!("{K}EXISTING_URI"))), l(u)]);
            }
            store::with_activity(|a, real| real.then(|| e.call("android/app/Activity", a, "startActivityForResult", "(Landroid/content/Intent;I)V", &[l(x), i(PICK_TONE)]))?)
        };
        if go().is_none() {
            log!("ses seçici açılamadı");
        }
    });
}
pub fn toned(e: &Env, data: Obj) {
    const R: &str = "android/media/RingtoneManager";
    let u = e.obj(INTENT, data, "getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;", &[l(e.str("android.intent.extra.ringtone.PICKED_URI"))]);
    let Some(u) = u else { return store::render(Msg::Ui(Event::Tone("-".into(), String::new()))) };
    let uri = e.text("android/net/Uri", u, "toString", "()Ljava/lang/String;", &[]).unwrap_or_default();
    let name = e
        .call_static(R, "getRingtone", "(Landroid/content/Context;Landroid/net/Uri;)Landroid/media/Ringtone;", &[l(context()), l(u)])
        .and_then(|r| e.text("android/media/Ringtone", r, "getTitle", "(Landroid/content/Context;)Ljava/lang/String;", &[l(context())]));
    store::render(Msg::Ui(Event::Tone(uri, name.unwrap_or_default())));
}

/// Hizmet, süreç hiç açık değilken de başlatılabilir: bağlam ve klasör buradan kurulur.
pub fn wake_process(env: *mut jni_sys::JNIEnv, ctx: Obj) -> Env {
    let e = Env(env);
    let mut vm = null_mut();
    if unsafe { ((**env).GetJavaVM.unwrap())(env, &mut vm) } == 0 {
        jni::set_vm(vm);
    }
    if context().is_null() {
        let app = e.obj(CTX, ctx, "getApplicationContext", "()Landroid/content/Context;", &[]).unwrap_or(ctx);
        store::CONTEXT.store(e.global(app), Ordering::SeqCst);
    }
    let first = store::DIR.get().is_none();
    if first {
        let d = e.obj(CTX, ctx, "getFilesDir", "()Ljava/io/File;", &[]).and_then(|d| e.text("java/io/File", d, "getAbsolutePath", "()Ljava/lang/String;", &[]));
        if let Some(d) = d {
            let _ = store::DIR.set(d.into());
        }
        // Bildirim, uygulama hiç açılmadan da doğru dilde olsun.
        let own = store::read("ayarlar").and_then(|s| s.lines().find_map(|l| l.strip_prefix("lang=").map(String::from)));
        let phone = || {
            let x = e.call_static("java/util/Locale", "getDefault", "()Ljava/util/Locale;", &[])?;
            e.text("java/util/Locale", x, "getLanguage", "()Ljava/lang/String;", &[])
        };
        karo_core::tr::set_english(match own.as_deref() {
            Some("1") => false,
            Some("2") => true,
            _ => phone().is_some_and(|s| s != "tr"),
        });
    }
    e
}
