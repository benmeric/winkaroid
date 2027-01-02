//! İnternet radyosu: Android'in oynatıcısı kendi iş parçacığında bağlanır, çalar, çağrı gelince susar.
//! Alarm ve geri sayım da burada: ikisini de telefonun kendi saat uygulaması kurar.
use crate::jni::{f, i, l, z, Env};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context};
use crate::sys::{service, start, INTENT};
use karo_core::mini::Alarm;
use karo_core::Event;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const PLAYER: &str = "android/media/MediaPlayer";
const AUDIO: &str = "android/media/AudioManager";
/// Her yeni istek numarayı artırır; eski iş parçacığı bunu görünce kapanır.
static TURN: AtomicU32 = AtomicU32::new(0);

fn tell(turn: u32, n: u32) {
    if TURN.load(Ordering::Relaxed) == turn {
        store::render(Msg::Ui(Event::Radio(n)));
    }
}

pub fn play(url: String) {
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    if url.is_empty() {
        return tell(turn, 0);
    }
    tell(turn, 1);
    let _ = std::thread::Builder::new().name("karo-radyo".into()).spawn(move || {
        let Some(e) = crate::jni::attach() else { return };
        if e.scope(|| run(&e, &url, turn)).is_none() {
            log!("yayın açılamadı");
            tell(turn, 3);
        }
        crate::jni::detach();
    });
}

fn run(e: &Env, url: &str, turn: u32) -> Option<()> {
    let p = e.new(PLAYER, "()V", &[])?;
    let done = || {
        e.call(PLAYER, p, "release", "()V", &[]);
    };
    let ready = || {
        let b = e.new("android/media/AudioAttributes$Builder", "()V", &[])?;
        const B: &str = "android/media/AudioAttributes$Builder";
        // 1: medya, 2: müzik
        e.obj(B, b, "setUsage", "(I)Landroid/media/AudioAttributes$Builder;", &[i(1)])?;
        e.obj(B, b, "setContentType", "(I)Landroid/media/AudioAttributes$Builder;", &[i(2)])?;
        let a = e.obj(B, b, "build", "()Landroid/media/AudioAttributes;", &[])?;
        e.call(PLAYER, p, "setAudioAttributes", "(Landroid/media/AudioAttributes;)V", &[l(a)])?;
        e.call(PLAYER, p, "setDataSource", "(Ljava/lang/String;)V", &[l(e.str(url))])?;
        e.call(PLAYER, p, "setWakeMode", "(Landroid/content/Context;I)V", &[l(context()), i(1)]);
        // Yayına bağlanana kadar bekler.
        e.call(PLAYER, p, "prepare", "()V", &[])?;
        if TURN.load(Ordering::Relaxed) != turn {
            return None;
        }
        // Çalan başka bir müzik varsa susması istenir.
        if let Some(m) = service(e, "audio") {
            e.int(AUDIO, m, "requestAudioFocus", "(Landroid/media/AudioManager$OnAudioFocusChangeListener;II)I", &[l(std::ptr::null_mut()), i(3), i(1)]);
        }
        e.call(PLAYER, p, "start", "()V", &[])
    };
    if ready().is_none() {
        done();
        return None;
    }
    tell(turn, 2);
    let (mut quiet, mut idle) = (false, 0);
    while TURN.load(Ordering::Relaxed) == turn {
        std::thread::sleep(Duration::from_millis(400));
        let more = e.scope(|| {
            // Telefon çalarken ve konuşurken ses kısılır.
            let call = service(e, "audio").and_then(|m| e.int(AUDIO, m, "getMode", "()I", &[])).unwrap_or(0) != 0;
            if call != quiet {
                quiet = call;
                let v = if call { 0.0 } else { 1.0 };
                e.call(PLAYER, p, "setVolume", "(FF)V", &[f(v), f(v)]);
            }
            e.bool(PLAYER, p, "isPlaying", "()Z", &[])
        });
        // Kopan yayın birkaç saniye beklenir, sonra bırakılır.
        idle = if more { 0 } else { idle + 1 };
        if idle > 20 {
            done();
            return None;
        }
    }
    done();
    Some(())
}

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
