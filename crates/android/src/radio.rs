//! İnternet radyosu. Yayınların biçimi çok çeşitlidir; en çoğunu web motorunun ses çözücüsü açar, olmazsa Android'in
//! oynatıcısı denenir. Çalarken bir hizmet süreci ayakta tutar ve bildirimden susturulabilir.
use crate::activity::on_ui;
use crate::alarm::{later, own, FIXED};
use crate::jni::{self, i, j, l, z, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{service, start, CTX, INTENT};
use karo_core::mini::Alarm;
use karo_core::Event;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PLAYER: &str = "android/media/MediaPlayer";
const WEB: &str = "android/webkit/WebView";
const SET: &str = "android/webkit/WebSettings";
pub const B: &str = "android/app/Notification$Builder";
const NM: &str = "android/app/NotificationManager";
const SERVICE: &str = "android/app/Service";
const LOCK: &str = "android/os/PowerManager$WakeLock";
const PLAY: &str = "com.rumer.winkaroid.RADIO";
const STOP: &str = "com.rumer.winkaroid.RADIO_STOP";
/// Web sayfasının bizimle konuşurken kullandığı başlık
pub const SAYS: &str = "karo-radyo";

/// Her yeni istek numarayı artırır; eski iş parçacığı bunu görünce kapanır.
static TURN: AtomicU32 = AtomicU32::new(0);
/// Çalan: (adresler, istasyon adı)
static NOW: Mutex<Option<(Vec<String>, String)>> = Mutex::new(None);
static VIEW: Mutex<usize> = Mutex::new(0);
static HELD: Mutex<usize> = Mutex::new(0);
static ME: Mutex<usize> = Mutex::new(0);

pub fn l2(tr: &'static str, en: &'static str) -> &'static str {
    if karo_core::tr::english() { en } else { tr }
}
fn tell(n: u32) {
    store::render(Msg::Ui(Event::Radio(n)));
}

pub fn play(urls: String, title: String) {
    on_ui(move |e| {
        let v: Vec<String> = urls.lines().filter(|u| u.starts_with("http")).map(String::from).collect();
        if v.is_empty() {
            return stop(e);
        }
        silence(e);
        let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
        *lock(&NOW) = Some((v.clone(), title));
        tell(1);
        let held = wakelock(e, "karo:radyo", 0);
        *lock(&HELD) = held;
        if let Some(x) = own(e, "Work", PLAY) {
            if e.obj(CTX, context(), "startForegroundService", "(Landroid/content/Intent;)Landroid/content/ComponentName;", &[l(x)]).is_none() {
                log!("radyo hizmeti açılamadı: {}", jni::last_error());
            }
        }
        if page(e, &v).is_none() {
            native(v, turn);
        }
    });
}
/// Yayını keser; hizmet kalır.
fn silence(e: &Env) {
    TURN.fetch_add(1, Ordering::SeqCst);
    let v = std::mem::take(&mut *lock(&VIEW)) as Obj;
    if !v.is_null() {
        e.call(WEB, v, "loadUrl", "(Ljava/lang/String;)V", &[l(e.str("about:blank"))]);
        e.call(WEB, v, "destroy", "()V", &[]);
        e.drop_global(v);
    }
    wakelock_off(e, std::mem::take(&mut *lock(&HELD)));
}
pub fn stop(e: &Env) {
    let was = lock(&NOW).take().is_some();
    silence(e);
    tell(0);
    if was {
        release(e, 2);
    }
}

/// Sayfaya gömülecek metin
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' | '<' | '>' | '&' | '\'' | '\u{2028}' | '\u{2029}' => o += &format!("\\u{:04x}", c as u32),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o + "\""
}
pub fn html(v: &[String]) -> String {
    let list = v.iter().map(|u| quoted(u)).collect::<Vec<_>>().join(",");
    // Kopan yayına birkaç kez yeniden bağlanılır; hiç açılmayan adreste sıradakine geçilir.
    format!("<!doctype html><audio id=a></audio><script>var U=[{list}],i=0,ok=0,tries=0,t,a=document.getElementById('a');function S(s){{prompt('{SAYS}',s)}}function go(){{clearTimeout(t);S('1');a.src=U[i];var p=a.play();if(p)p.catch(function(){{}});t=setTimeout(bad,15000)}}function bad(){{clearTimeout(t);if(ok&&tries<6){{tries++;t=setTimeout(go,1500*tries);return}}i++;if(i<U.length)go();else S('3')}}a.onplaying=function(){{clearTimeout(t);ok=1;tries=0;S('2')}};a.onwaiting=function(){{if(ok){{S('1');clearTimeout(t);t=setTimeout(bad,15000)}}}};a.onerror=bad;a.onended=bad;a.onpause=function(){{if(ok&&!a.ended&&!a.error)S('0')}};go()</script>")
}
fn page(e: &Env, v: &[String]) -> Option<()> {
    let w = store::with_activity(|a, real| real.then(|| e.new(WEB, "(Landroid/content/Context;)V", &[l(a)]))?).or_else(|| e.new(WEB, "(Landroid/content/Context;)V", &[l(context())]))?;
    let chrome = e.own(context(), "com.rumer.winkaroid.WebChrome", "()V", &[])?;
    e.call(WEB, w, "setWebChromeClient", "(Landroid/webkit/WebChromeClient;)V", &[l(chrome)])?;
    let s = e.obj(WEB, w, "getSettings", "()Landroid/webkit/WebSettings;", &[])?;
    for (n, on) in [("setJavaScriptEnabled", true), ("setMediaPlaybackRequiresUserGesture", false), ("setAllowFileAccess", false), ("setAllowContentAccess", false), ("setGeolocationEnabled", false)] {
        e.call(SET, s, n, "(Z)V", &[z(on)]);
    }
    // Sayfa bizimdir, içinde yalnız ses vardır; şifresiz yayın da açılabilir.
    e.call(SET, s, "setMixedContentMode", "(I)V", &[i(0)]);
    let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
    e.call(WEB, w, "loadDataWithBaseURL", sig, &[l(e.str("http://radyo.winkaroid.invalid/")), l(e.str(&html(v))), l(e.str("text/html")), l(e.str("utf-8")), l(null_mut())])?;
    *lock(&VIEW) = e.global(w) as usize;
    Some(())
}
/// Ses sayfasından haber: yalnız şu an çalan görünümünki geçerlidir.
pub fn says(e: &Env, view: Obj, s: &str) {
    let now = *lock(&VIEW) as Obj;
    if now.is_null() || !e.same(now, view) {
        return;
    }
    match s {
        "3" => {
            let (v, turn) = (lock(&NOW).as_ref().map(|n| n.0.clone()).unwrap_or_default(), TURN.load(Ordering::SeqCst));
            native(v, turn);
        }
        "0" | "1" | "2" => tell(s.parse().unwrap_or(0)),
        _ => {}
    }
}

// ---- yedek oynatıcı ------------------------------------------------------------------------

fn native(v: Vec<String>, turn: u32) {
    let live = move || TURN.load(Ordering::SeqCst) == turn;
    let _ = std::thread::Builder::new().name("karo-radyo".into()).spawn(move || {
        let Some(e) = jni::attach() else { return };
        let played = v.iter().take(3).any(|u| live() && e.scope(|| run(&e, u, turn)).is_some());
        if live() && !played {
            log!("yayın açılamadı");
            on_ui(move |e| {
                if live() {
                    lock(&NOW).take();
                    silence(e);
                    tell(3);
                    release(e, 2);
                }
            });
        }
        jni::detach();
    });
}
fn run(e: &Env, url: &str, turn: u32) -> Option<()> {
    let live = || TURN.load(Ordering::SeqCst) == turn;
    let p = e.new(PLAYER, "()V", &[])?;
    let go = || {
        const A: &str = "android/media/AudioAttributes$Builder";
        let b = e.new(A, "()V", &[])?;
        e.obj(A, b, "setUsage", "(I)Landroid/media/AudioAttributes$Builder;", &[i(1)])?;
        e.obj(A, b, "setContentType", "(I)Landroid/media/AudioAttributes$Builder;", &[i(2)])?;
        let a = e.obj(A, b, "build", "()Landroid/media/AudioAttributes;", &[])?;
        e.call(PLAYER, p, "setAudioAttributes", "(Landroid/media/AudioAttributes;)V", &[l(a)])?;
        e.call(PLAYER, p, "setDataSource", "(Ljava/lang/String;)V", &[l(e.str(url))])?;
        // Bağlantı ayrı yürür; burada en çok 15 saniye beklenir.
        e.call(PLAYER, p, "prepareAsync", "()V", &[])?;
        let from = Instant::now();
        while e.call(PLAYER, p, "start", "()V", &[]).is_none() || !e.bool(PLAYER, p, "isPlaying", "()Z", &[]) {
            if !live() || from.elapsed() > Duration::from_secs(15) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        tell(2);
        let mut idle = 0;
        while live() && idle < 20 {
            std::thread::sleep(Duration::from_millis(400));
            idle = if e.bool(PLAYER, p, "isPlaying", "()Z", &[]) { 0 } else { idle + 1 };
        }
        (idle < 20).then_some(())
    };
    let r = go();
    e.call(PLAYER, p, "release", "()V", &[]);
    r
}

// ---- hizmet ve bildirim -------------------------------------------------------------------------

pub fn builder(e: &Env, id: &str, name: &str, importance: i32) -> Option<Obj> {
    const C: &str = "android/app/NotificationChannel";
    let c = e.new(C, "(Ljava/lang/String;Ljava/lang/CharSequence;I)V", &[l(e.str(id)), l(e.str(name)), i(importance)])?;
    // Sesi kendimiz çalarız.
    e.call(C, c, "setSound", "(Landroid/net/Uri;Landroid/media/AudioAttributes;)V", &[l(null_mut()), l(null_mut())]);
    e.call(C, c, "setShowBadge", "(Z)V", &[z(false)]);
    e.call(NM, service(e, "notification")?, "createNotificationChannel", "(Landroid/app/NotificationChannel;)V", &[l(c)])?;
    let b = e.new(B, "(Landroid/content/Context;Ljava/lang/String;)V", &[l(context()), l(e.str(id))])?;
    e.obj(B, b, "setSmallIcon", "(I)Landroid/app/Notification$Builder;", &[i(0x7f02_0002)]);
    e.obj(B, b, "setOngoing", "(Z)Landroid/app/Notification$Builder;", &[z(true)]);
    // Android 12 bildirimi 10 saniye bekletmesin.
    e.obj(B, b, "setForegroundServiceBehavior", "(I)Landroid/app/Notification$Builder;", &[i(1)]);
    Some(b)
}
pub fn button(e: &Env, b: Obj, name: &str, action: &str) {
    const A: &str = "android/app/Notification$Action$Builder";
    let go = || {
        let p = later(e, action, FIXED)?;
        let a = e.new(A, "(ILjava/lang/CharSequence;Landroid/app/PendingIntent;)V", &[i(0x7f02_0002), l(e.str(name)), l(p)])?;
        let a = e.obj(A, a, "build", "()Landroid/app/Notification$Action;", &[])?;
        e.obj(B, b, "addAction", "(Landroid/app/Notification$Action;)Landroid/app/Notification$Builder;", &[l(a)])
    };
    go();
}
pub fn foreground(e: &Env, me: Obj, b: Obj, id: i32) -> Option<()> {
    let n = e.obj(B, b, "build", "()Landroid/app/Notification;", &[])?;
    // 2: ses çalma hizmeti
    let r = e
        .call(SERVICE, me, "startForeground", "(ILandroid/app/Notification;I)V", &[i(id), l(n), i(2)])
        .or_else(|| e.call(SERVICE, me, "startForeground", "(ILandroid/app/Notification;)V", &[i(id), l(n)]));
    if r.is_none() {
        log!("ön plan hizmeti: {}", jni::last_error());
    }
    r.map(|_| ())
}
fn serve(e: &Env, me: Obj) -> Option<()> {
    let name = lock(&NOW).as_ref().map(|n| n.1.clone());
    let b = builder(e, "radyo", l2("Radyo", "Radio"), 2)?;
    let text = |n: &str, s: &str| e.obj(B, b, n, "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;", &[l(e.str(s))]);
    text("setContentTitle", name.as_deref().unwrap_or(""));
    text("setContentText", l2("WinKaroid Radyo çalıyor", "Playing in WinKaroid Radio"));
    e.obj(B, b, "setVisibility", "(I)Landroid/app/Notification$Builder;", &[i(1)]);
    button(e, b, l2("Sustur", "Stop"), STOP);
    foreground(e, me, b, 2);
    if name.is_none() {
        quit(e, me);
    }
    Some(())
}
pub fn quit(e: &Env, me: Obj) {
    e.call(SERVICE, me, "stopForeground", "(Z)V", &[z(true)]);
    e.call(SERVICE, me, "stopSelf", "()V", &[]);
}
/// İşi biten (1: alarm, 2: radyo) hizmeti bırakır.
pub fn release(e: &Env, _: i32) {
    let me = std::mem::take(&mut *lock(&ME)) as Obj;
    if !me.is_null() {
        quit(e, me);
        e.drop_global(me);
    }
}
pub fn received(e: &Env, action: &str) -> bool {
    // Kulaklık çıkınca yayın hoparlörden devam etmez.
    if action == STOP || action == "android.media.AUDIO_BECOMING_NOISY" {
        if lock(&NOW).is_some() || action == STOP {
            stop(e);
        }
        return true;
    }
    false
}

#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Work_onBind(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) -> Obj {
    null_mut()
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Work_onStartCommand(env: *mut jni_sys::JNIEnv, this: Obj, x: Obj, _: i32, _: i32) -> i32 {
    let e = crate::alarm::wake_process(env, this);
    let action = e.text(INTENT, x, "getAction", "()Ljava/lang/String;", &[]).unwrap_or_default();
    store::swap_global(&ME, &e, Some(this));
    e.scope(|| {
        if action == PLAY {
            serve(&e, this);
        } else {
            // Alarm radyoyu susturur.
            if lock(&NOW).take().is_some() {
                silence(&e);
                tell(0);
            }
            crate::alarm::serve(&e, this);
        }
    });
    // Öldürülürse kendiliğinden yeniden başlamasın.
    2
}

/// Ekran kapalıyken işlemci uyumasın; `ms` 0 ise bırakılana dek
pub fn wakelock(e: &Env, tag: &str, ms: i64) -> usize {
    let go = || {
        let w = e.obj("android/os/PowerManager", service(e, "power")?, "newWakeLock", "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;", &[i(1), l(e.str(tag))])?;
        // Radyo unutulursa da sonsuza dek tutmaz.
        e.call(LOCK, w, "acquire", "(J)V", &[j(if ms > 0 { ms } else { 12 * 3_600_000 })])?;
        Some(e.global(w) as usize)
    };
    go().unwrap_or(0)
}
pub fn wakelock_off(e: &Env, w: usize) {
    if w != 0 {
        if e.bool(LOCK, w as Obj, "isHeld", "()Z", &[]) {
            e.call(LOCK, w as Obj, "release", "()V", &[]);
        }
        e.drop_global(w as Obj);
    }
}

/// Eski saat uygulaması (1.0) için: alarmı telefonun saat uygulamasına kurar.
pub fn alarm(e: &Env, a: &Alarm) {
    const P: &str = "android.intent.extra.alarm.";
    let go = || {
        let act = match a {
            Alarm::At(..) => "SET_ALARM",
            Alarm::In(..) => "SET_TIMER",
            Alarm::Show => "SHOW_ALARMS",
        };
        let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(&format!("android.intent.action.{act}")))])?;
        let int = |k: &str, v: u32| e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[l(e.str(&format!("{P}{k}"))), i(v as i32)]);
        let text = |v: &str| e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str(&format!("{P}MESSAGE"))), l(e.str(v))]);
        match a {
            Alarm::At(h, m, t) => {
                int("HOUR", *h);
                int("MINUTES", *m);
                text(t);
            }
            Alarm::In(s, t) => {
                int("LENGTH", *s);
                text(t);
            }
            Alarm::Show => {}
        }
        e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Z)Landroid/content/Intent;", &[l(e.str(&format!("{P}SKIP_UI"))), z(true)]);
        start(e, x).then_some(())
    };
    if go().is_none() {
        log!("saat uygulaması açılamadı");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_is_safe() {
        let h = super::html(&["http://a/\"</script>".into(), "https://b".into()]);
        assert!(h.contains(r#"U=["http://a/\u0022\u003c/script\u003e","https://b"]"#));
    }
}
