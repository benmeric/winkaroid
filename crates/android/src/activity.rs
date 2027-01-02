//! Etkinlik yaşam döngüsü, dokunma kuyruğu ve ana iş parçacığı görevleri.
use crate::ffi::*;
use crate::jni::{self, Env, Obj};
use crate::render::{self, Msg};
use crate::store::{self, lock, ACTIVITY, CONTEXT, DIR, LISTENER, RENDER, WORK};
use crate::sys::{self, Task};
use crate::log;
use karo_core::{Event, Touch};
use std::collections::VecDeque;
use std::ffi::{c_int, CStr};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{channel, sync_channel};
use std::sync::{Mutex, Once};
use std::time::Duration;

type Job = Box<dyn FnOnce(&Env) + Send>;
static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
static PIPE: AtomicI32 = AtomicI32::new(-1);

/// İşi Android'in ana (UI) iş parçacığında çalıştırır.
pub fn on_ui(f: impl FnOnce(&Env) + Send + 'static) {
    lock(&JOBS).push_back(Box::new(f));
    let fd = PIPE.load(Ordering::SeqCst);
    if fd >= 0 {
        unsafe { libc::write(fd, [1u8].as_ptr() as P, 1) };
    }
}

unsafe extern "C" fn jobs(fd: c_int, _: c_int, _: P) -> c_int {
    let mut b = [0u8; 64];
    while libc::read(fd, b.as_mut_ptr() as P, 64) == 64 {}
    if let Some(e) = jni::attach() {
        loop {
            let Some(j) = lock(&JOBS).pop_front() else { break };
            e.scope(|| j(&e));
        }
    }
    1
}

/// Süreçte bir kez: iş parçacıklarını ve kanalları kurar.
fn boot(e: &Env, ctx: Obj) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        CONTEXT.store(e.global(ctx), Ordering::SeqCst);
        std::panic::set_hook(Box::new(|p| {
            log!("ÇÖKME: {p}");
            store::write("cokme.txt", format!("{p}\n").as_bytes());
        }));
        let (tx, rx) = channel();
        let (wtx, wrx) = channel();
        let _ = RENDER.set(Mutex::new(tx));
        let _ = WORK.set(Mutex::new(wtx));
        let _ = std::thread::Builder::new().name("karo-cizim".into()).stack_size(4 << 20).spawn(move || render::run(rx));
        let (ntx, nrx) = channel();
        let _ = store::NET.set(Mutex::new(ntx));
        let nrx = std::sync::Arc::new(Mutex::new(nrx));
        for _ in 0..3 {
            let rx = nrx.clone();
            let _ = std::thread::Builder::new().name("karo-ag".into()).stack_size(2 << 20).spawn(move || sys::net(rx));
        }
        let _ = std::thread::Builder::new().name("karo-is".into()).stack_size(4 << 20).spawn(move || sys::run(wrx));
    });
}

/// Ana iş parçacığının iş kuyruğunu ve arka plan iş parçacıklarını kurar. Ana iş parçacığında çağrılmalıdır.
pub fn prepare(e: &Env, ctx: Obj) {
    if PIPE.load(Ordering::SeqCst) < 0 {
        let mut p = [0; 2];
        unsafe {
            if libc::pipe2(p.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) == 0 {
                let l = ALooper_forThread();
                ALooper_acquire(l);
                ALooper_addFd(l, p[0], -2, 1, Some(jobs), null_mut());
                PIPE.store(p[1], Ordering::SeqCst);
            }
        }
    }
    boot(e, ctx);
}

#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(a: *mut Activity, _: P, _: usize) {
    let act = &*a;
    jni::set_vm(act.vm);
    let e = Env(act.env);
    let _ = DIR.set(CStr::from_ptr(act.internalDataPath).to_string_lossy().into_owned().into());
    if let Some(d) = DIR.get() {
        let _ = std::fs::create_dir_all(d);
    }
    ANativeActivity_setWindowFormat(a, 1);
    let guard = e.scope(|| crate::guard::mine(&e, act.clazz));
    if guard {
        lock(&GUARDS).push(a as usize);
    } else {
        main_opened(&e, act.clazz);
    }

    let ctx = e.obj("android/content/Context", act.clazz, "getApplicationContext", "()Landroid/content/Context;", &[]);
    prepare(&e, ctx.unwrap_or(act.clazz));
    e.scope(|| sys::window(&e, act.clazz));
    e.scope(|| {
        if guard {
            crate::guard::bars(&e, act.clazz);
            crate::guard::created(&e, act.clazz);
        } else {
            crate::alarm::opened(&e, act.clazz);
            let x = e.obj("android/app/Activity", act.clazz, "getIntent", "()Landroid/content/Intent;", &[]);
            let what = x.and_then(|x| e.text("android/content/Intent", x, "getAction", "()Ljava/lang/String;", &[])).unwrap_or_default();
            crate::over::arrived(&what);
            if what == crate::guard::UPDATE {
                store::render(Msg::Ui(Event::OpenUpdate));
            }
        }
    });

    let cb = &mut *act.callbacks;
    cb.onResume = Some(on_resume);
    cb.onPause = Some(on_pause);
    cb.onStop = Some(on_stop);
    cb.onDestroy = Some(on_destroy);
    cb.onWindowFocusChanged = Some(on_focus);
    cb.onNativeWindowCreated = Some(on_window);
    cb.onNativeWindowResized = Some(on_resized);
    cb.onNativeWindowRedrawNeeded = Some(on_redraw);
    cb.onNativeWindowDestroyed = Some(on_window_gone);
    cb.onInputQueueCreated = Some(on_queue);
    cb.onInputQueueDestroyed = Some(on_queue_gone);
    cb.onConfigurationChanged = Some(metrics);
}

/// Açık WinKaroid pencereleri: (etkinlik, yüzey). WinKaroid hem ana ekran hem de uygulama olarak
/// açılmışsa Android iki etkinlik tutabilir; çizim her zaman öndekine yapılır.
static WINDOWS: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);

/// Kilit ekranı pencereleri
static GUARDS: Mutex<Vec<usize>> = Mutex::new(vec![]);
/// Çizimin yapıldığı, öndeki pencerenin etkinliği
static FRONT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn is_guard(a: *mut Activity) -> bool {
    lock(&GUARDS).contains(&(a as usize))
}
fn main_opened(e: &Env, a: Obj) {
    store::swap_global(&ACTIVITY, e, Some(a));
    store::swap_global(&store::EDIT, e, None);
    crate::host::forget(e);
    crate::web::forget(e);
}
unsafe fn is_main(a: *mut Activity) -> bool {
    let g = lock(&ACTIVITY);
    *g != 0 && Env((*a).env).same(*g as Obj, (*a).clazz)
}
/// Bu etkinlik öne geldi: iş ve çizim ona geçer.
unsafe fn front(a: *mut Activity) {
    // Kilit penceresi ana ekranın yerine geçmez: kutular ve açık sayfalar ana ekranda durur.
    if !is_guard(a) && !is_main(a) {
        main_opened(&Env((*a).env), (*a).clazz);
    }
    if FRONT.swap(a as usize, Ordering::SeqCst) == a as usize {
        return;
    }
    let w = lock(&WINDOWS).iter().find(|x| x.0 == a as usize).map(|x| x.1);
    if let Some(w) = w {
        ANativeWindow_acquire(w as P);
        store::render(Msg::Window(w));
    }
}

unsafe extern "C" fn on_resume(a: *mut Activity) {
    front(a);
    store::render(Msg::Ui(Event::Resume));
    store::work(Task::Status);
    if is_guard(a) {
        store::work(Task::Tracks);
    } else {
        crate::guard::home(true);
        crate::host::listen(true);
        crate::web::awake(true);
    }
    metrics(a);
}
unsafe extern "C" fn on_pause(a: *mut Activity) {
    if FRONT.load(Ordering::SeqCst) == a as usize {
        store::render(Msg::Ui(Event::Pause));
    }
}
unsafe extern "C" fn on_stop(a: *mut Activity) {
    // Arkada kalan eski pencerenin kapanması öndekini durdurmasın.
    let front = FRONT.load(Ordering::SeqCst) == a as usize;
    if front {
        store::render(Msg::Ui(Event::Stop));
    }
    let e = Env((*a).env);
    if is_guard(a) {
        return e.scope(|| crate::guard::stopped(&e));
    }
    if is_main(a) {
        e.scope(|| crate::guard::home_gone(&e));
        crate::host::listen(false);
        crate::web::awake(false);
    }
}
unsafe extern "C" fn on_destroy(a: *mut Activity) {
    // Yeni etkinlik eskisi yok edilmeden açılmış olabilir; yalnız kendi başvurumuzu bırakırız.
    let e = Env((*a).env);
    let _ = FRONT.compare_exchange(a as usize, 0, Ordering::SeqCst, Ordering::SeqCst);
    if is_guard(a) {
        lock(&GUARDS).retain(|x| *x != a as usize);
        return crate::guard::destroyed(&e, (*a).clazz);
    }
    if is_main(a) {
        crate::web::forget(&e);
    }
    let mut g = lock(&ACTIVITY);
    if *g != 0 && e.same(*g as Obj, (*a).clazz) {
        e.drop_global(*g as Obj);
        *g = 0;
    }
}
unsafe extern "C" fn on_focus(a: *mut Activity, has: c_int) {
    let guard = is_guard(a);
    if guard {
        let e = Env((*a).env);
        e.scope(|| crate::guard::focus(&e, has != 0));
    }
    if has != 0 {
        front(a);
        store::render(Msg::Ui(Event::Focus));
        // Klavye, izin penceresi vb. sonrası çubuklar geri gelir; yeniden gizlenir.
        let e = Env((*a).env);
        e.scope(|| if guard { crate::guard::bars(&e, (*a).clazz) } else { sys::bars(&e, (*a).clazz) });
        metrics(a);
    }
}
unsafe extern "C" fn on_window(a: *mut Activity, w: P) {
    metrics(a);
    {
        let mut g = lock(&WINDOWS);
        g.retain(|x| x.0 != a as usize);
        g.push((a as usize, w as usize));
    }
    // Kilit ekranı öndeyken arkadaki pencerenin yüzeyi yalnız saklanır.
    let _ = FRONT.compare_exchange(0, a as usize, Ordering::SeqCst, Ordering::SeqCst);
    if FRONT.load(Ordering::SeqCst) == a as usize {
        ANativeWindow_acquire(w);
        store::render(Msg::Window(w as usize));
    }
}
unsafe extern "C" fn on_resized(a: *mut Activity, _: P) {
    metrics(a);
}
unsafe extern "C" fn on_redraw(_: *mut Activity, _: P) {
    let (tx, rx) = sync_channel(1);
    store::render(Msg::Redraw(tx));
    let _ = rx.recv_timeout(Duration::from_millis(400));
}
unsafe extern "C" fn on_window_gone(_: *mut Activity, w: P) {
    lock(&WINDOWS).retain(|x| x.1 != w as usize);
    // Yüzey bu işlev dönünce geçersizleşir; çizim iş parçacığının bırakması beklenir.
    let (tx, rx) = sync_channel(1);
    store::render(Msg::WindowGone(w as usize, tx));
    let _ = rx.recv_timeout(Duration::from_secs(3));
}

unsafe extern "C" fn metrics(a: *mut Activity) {
    let act = &*a;
    let c = AConfiguration_new();
    AConfiguration_fromAssetManager(c, act.assetManager);
    let d = AConfiguration_getDensity(c);
    AConfiguration_delete(c);
    let density = if (80..=1200).contains(&d) { d as f32 / 160.0 } else { 2.75 };
    store::set_density(density);
    let e = Env(act.env);
    let (top, bottom) = e.scope(|| sys::insets(&e, act.clazz)).unwrap_or((24.0 * density, 0.0));
    store::render(Msg::Metrics { density, top, bottom });
}

// ---- dokunma ---------------------------------------------------------------

static SPREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FINGER: AtomicI32 = AtomicI32::new(-1);

unsafe extern "C" fn on_queue(_: *mut Activity, q: P) {
    AInputQueue_attachLooper(q, ALooper_forThread(), -2, Some(input), q);
}
unsafe extern "C" fn on_queue_gone(_: *mut Activity, q: P) {
    AInputQueue_detachLooper(q);
}

unsafe extern "C" fn input(_: c_int, _: c_int, q: P) -> c_int {
    let mut ev = null_mut();
    while AInputQueue_getEvent(q, &mut ev) >= 0 {
        if AInputQueue_preDispatchEvent(q, ev) != 0 {
            continue;
        }
        let handled = match AInputEvent_getType(ev) {
            1 => key(ev),
            2 => {
                motion(ev);
                true
            }
            _ => false,
        };
        AInputQueue_finishEvent(q, ev, handled as c_int);
    }
    1
}

unsafe fn key(ev: P) -> bool {
    const BACK: i32 = 4;
    const CANCELED: i32 = 0x20;
    if AKeyEvent_getKeyCode(ev) != BACK {
        return false;
    }
    if AKeyEvent_getAction(ev) == 1 && AKeyEvent_getFlags(ev) & CANCELED == 0 {
        store::render(Msg::Ui(Event::Back));
    }
    true
}

unsafe fn motion(ev: P) {
    let act = AMotionEvent_getAction(ev);
    let t = AMotionEvent_getEventTime(ev) as f64 * 1e-9;
    let send = |kind, i: usize| {
        store::render(Msg::Ui(Event::Touch { kind, x: AMotionEvent_getX(ev, i), y: AMotionEvent_getY(ev, i), t }));
    };
    // İki parmak: aralarındaki uzaklığın öncekine oranı
    if AMotionEvent_getPointerCount(ev) >= 2 {
        let d = (AMotionEvent_getX(ev, 0) - AMotionEvent_getX(ev, 1)).hypot(AMotionEvent_getY(ev, 0) - AMotionEvent_getY(ev, 1)).max(1.0);
        let was = f32::from_bits(SPREAD.swap(d.to_bits(), Ordering::Relaxed));
        if act & 0xff == 2 && was > 0.0 {
            store::render(Msg::Ui(Event::Pinch((d / was).clamp(0.5, 2.0))));
        }
        if act & 0xff == 6 {
            SPREAD.store(0, Ordering::Relaxed);
        }
    } else {
        SPREAD.store(0, Ordering::Relaxed);
    }
    let id = FINGER.load(Ordering::Relaxed);
    let find = || (0..AMotionEvent_getPointerCount(ev)).find(|&i| AMotionEvent_getPointerId(ev, i) == id);
    match act & 0xff {
        0 => {
            FINGER.store(AMotionEvent_getPointerId(ev, 0), Ordering::Relaxed);
            send(Touch::Down, 0);
        }
        2 => {
            if let Some(i) = find() {
                send(Touch::Move, i);
            }
        }
        k @ (1 | 6) => {
            let i = if k == 1 { 0 } else { (act >> 8 & 0xff) as usize };
            if AMotionEvent_getPointerId(ev, i) == id {
                FINGER.store(-1, Ordering::Relaxed);
                send(Touch::Up, i);
            }
        }
        3 => {
            FINGER.store(-1, Ordering::Relaxed);
            send(Touch::Cancel, 0);
        }
        _ => {}
    }
}

// ---- Java'dan çağrılan yöntemler ---------------------------------------------

#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Main_onNewIntent(env: *mut jni_sys::JNIEnv, this: Obj, intent: Obj) {
    let e = Env(env);
    if e.text("android/content/Intent", intent, "getAction", "()Ljava/lang/String;", &[]).as_deref() == Some(crate::alarm::SHOW) {
        return e.scope(|| crate::alarm::opened(&e, this));
    }
    if e.text("android/content/Intent", intent, "getAction", "()Ljava/lang/String;", &[]).as_deref() == Some(crate::guard::UPDATE) {
        return store::render(Msg::Ui(Event::OpenUpdate));
    }
    let what = e.text("android/content/Intent", intent, "getAction", "()Ljava/lang/String;", &[]).unwrap_or_default();
    if crate::over::arrived(&what) {
        return;
    }
    store::render(Msg::Ui(Event::Home));
}
/// Kilit penceresi yeniden öne çağrıldı; durumunu yayın alıcısı zaten bildirdi.
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Lock_onNewIntent(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) {}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Receiver_onReceive(env: *mut jni_sys::JNIEnv, me: Obj, ctx: Obj, intent: Obj) {
    let e = crate::alarm::wake_process(env, ctx);
    let action = e.text("android/content/Intent", intent, "getAction", "()Ljava/lang/String;", &[]).unwrap_or_default();
    if action == sys::installed_action() {
        return e.scope(|| sys::installed(&e, intent));
    }
    if e.scope(|| crate::guard::check(&e, me, &action) || crate::guard::received(&e, &action) || crate::alarm::received(&e, &action) || crate::radio::received(&e, &action)) {
        return;
    }
    if action == crate::perm::PLACE {
        return e.scope(|| crate::perm::located(&e, intent));
    }
    if action.contains("LOCALE") {
        store::work(Task::Locale);
    }
    store::work(if action.contains("POWER") { Task::Phone } else { Task::Apps });
}

/// Fotoğraf seçici kapandığında
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Main_onActivityResult(
    env: *mut jni_sys::JNIEnv, _: Obj, request: i32, result: i32, data: Obj,
) {
    const OK: i32 = -1;
    let e = Env(env);
    if request == crate::web::PICK_FILE {
        return e.scope(|| crate::web::picked(&e, result, data));
    }
    if request == crate::alarm::PICK_TONE {
        if result == OK && !data.is_null() {
            e.scope(|| crate::alarm::toned(&e, data));
        }
        return;
    }
    if request == crate::media::ASK {
        return crate::media::again();
    }
    if matches!(request, crate::host::BIND | crate::host::CONFIGURE) {
        e.scope(|| crate::host::result(&e, request, result == OK));
        return;
    }
    if result == OK && !data.is_null() && request == sys::PICK_LOCK {
        return store::work(Task::LockPicked(e.scope(|| sys::picked(&e, data))));
    }
    if result == OK && !data.is_null() {
        let uris = e.scope(|| sys::picked(&e, data));
        if let (Some(uid), Some(uri)) = (request.checked_sub(sys::PICK_CONTACT).filter(|u| *u >= 0), uris.first()) {
            store::work(Task::Contact(uid as u32, uri.clone()));
        } else if !uris.is_empty() {
            store::work(Task::Picked(request == sys::PICK_MANY, uris));
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Listener_onListenerConnected(env: *mut jni_sys::JNIEnv, this: Obj) {
    let e = Env(env);
    let mut vm = null_mut();
    if ((**env).GetJavaVM.unwrap())(env, &mut vm) == 0 {
        jni::set_vm(vm);
    }
    store::swap_global(&LISTENER, &e, Some(this));
    store::work(Task::Notifs);
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Listener_onListenerDisconnected(env: *mut jni_sys::JNIEnv, _: Obj) {
    store::swap_global(&LISTENER, &Env(env), None);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Listener_onNotificationPosted(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) {
    store::work(Task::Notifs);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Listener_onNotificationRemoved(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) {
    store::work(Task::Notifs);
}
