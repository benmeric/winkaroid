//! WinKaroid'in üst ve alt çubuğu başka uygulamaların üstünde. Android buna yalnız erişilebilirlik hizmetiyle izin verir.
//! Hizmet ekrandaki yazıları okuyamaz (canRetrieveWindowContent kapalı); yalnız pencere değişti haberi alır.
use crate::activity::on_ui;
use crate::alarm::own;
use crate::ffi::{AndroidBitmap_getInfo, AndroidBitmap_lockPixels, AndroidBitmap_unlockPixels, BitmapInfo};
use crate::jni::{self, i, l, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{Task, CTX, INTENT};
use karo_core::Event;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;

const V: &str = "android/view/View";
const WM: &str = "android/view/WindowManager";
const LP: &str = "android/view/WindowManager$LayoutParams";
const SERVICE: &str = "android/accessibilityservice/AccessibilityService";
pub const DO: &str = "com.rumer.winkaroid.DO";

static ME: Mutex<usize> = Mutex::new(0);
/// Üst ve alt şerit, ardından ekran boşluklarını dinleyen görünmez şerit
static VIEWS: Mutex<[usize; 3]> = Mutex::new([0; 3]);
/// İstenen çubuklar: 1 üst, 2 alt
static WANT: AtomicU8 = AtomicU8::new(0);
/// Telefonun kendi çubukları şu an görünür mü (tam ekran videoda görünmez)
static OPEN: [AtomicBool; 2] = [AtomicBool::new(true), AtomicBool::new(true)];
static TALL: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
/// Basılı alt tuş + 1
static DOWN: AtomicU8 = AtomicU8::new(0);
static PRESS: AtomicU32 = AtomicU32::new(0);
/// Basış: (başladığı nokta, iş yapıldı)
static FROM: Mutex<Option<(f32, f32, bool)>> = Mutex::new(None);
static JOB: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Geo {
    pub w: i32,
    /// Görünmeyen şeridin boyu 0
    pub high: [i32; 2],
}
static GEO: Mutex<Option<Geo>> = Mutex::new(None);

pub fn geo() -> Option<Geo> {
    *lock(&GEO)
}
pub fn pressed() -> Option<u8> {
    DOWN.load(SeqCst).checked_sub(1)
}
pub fn on() -> bool {
    *lock(&ME) != 0
}
pub fn want(top: bool, nav: bool) {
    WANT.store(top as u8 | (nav as u8) << 1, SeqCst);
    refresh();
}
/// Görünürlüğü etkileyen bir şey değişti.
pub fn refresh() {
    if on() {
        on_ui(sync);
    }
}
pub fn swipes(e: &Env) -> bool {
    let go = || {
        let c = e.obj(CTX, context(), "getContentResolver", "()Landroid/content/ContentResolver;", &[])?;
        e.static_num("android/provider/Settings$Secure", "getInt", "(Landroid/content/ContentResolver;Ljava/lang/String;I)I", &[l(c), l(e.str("navigation_mode")), i(0)])
    };
    go() == Some(2)
}

fn manager(e: &Env, me: Obj) -> Option<Obj> {
    e.obj(CTX, me, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[l(e.str("window"))])
}
fn add(e: &Env, ctx: Obj, view: Obj, [x, y, w, h]: [i32; 4], kind: i32, flags: i32, alpha: f32) -> Option<()> {
    let p = params(e, [x, y, w, h], kind, flags, alpha)?;
    e.call("android/view/ViewManager", manager(e, ctx)?, "addView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", &[l(view), l(p)])?;
    Some(())
}
fn params(e: &Env, [x, y, w, h]: [i32; 4], kind: i32, flags: i32, alpha: f32) -> Option<Obj> {
    // NOT_FOCUSABLE | NOT_TOUCH_MODAL | LAYOUT_IN_SCREEN | LAYOUT_NO_LIMITS | HARDWARE_ACCELERATED
    let p = e.new(LP, "(IIIII)V", &[i(w), i(h), i(kind), i(0x8 | 0x20 | 0x100 | 0x200 | 0x0100_0000 | flags), i(-3)])?;
    for (k, v) in [("gravity", 0x33), ("x", x), ("y", y), ("layoutInDisplayCutoutMode", 1)] {
        e.set_int(LP, p, k, v);
    }
    e.set_float(LP, p, "alpha", alpha);
    // Android 11+: pencere çubukların altına ve üstüne tam otursun.
    e.call(LP, p, "setFitInsetsTypes", "(I)V", &[i(0)]);
    Some(p)
}
fn show(e: &Env, view: Obj, yes: bool) {
    e.call(V, view, "setVisibility", "(I)V", &[i(if yes { 0 } else { 8 })]);
}
fn screen(e: &Env, me: Obj) -> Option<(i32, i32)> {
    const P: &str = "android/graphics/Point";
    let d = e.obj(WM, manager(e, me)?, "getDefaultDisplay", "()Landroid/view/Display;", &[])?;
    let p = e.new(P, "()V", &[])?;
    e.call("android/view/Display", d, "getRealSize", "(Landroid/graphics/Point;)V", &[l(p)])?;
    Some((e.field_int(P, p, "x")?, e.field_int(P, p, "y")?))
}
/// Android'in çubuk boyu (dp değil piksel)
fn dimen(e: &Env, name: &str) -> i32 {
    const RES: &str = "android/content/res/Resources";
    let go = || {
        let r = e.obj(CTX, context(), "getResources", "()Landroid/content/res/Resources;", &[])?;
        let id = e.int(RES, r, "getIdentifier", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I", &[l(e.str(name)), l(e.str("dimen")), l(e.str("android"))]).filter(|n| *n != 0)?;
        e.int(RES, r, "getDimensionPixelSize", "(I)I", &[i(id)])
    };
    go().unwrap_or(0)
}

/// Şeritleri olması gereken hâle getirir (ana iş parçacığı).
pub fn sync(e: &Env) {
    let me = *lock(&ME) as Obj;
    if me.is_null() {
        return;
    }
    let want = WANT.load(SeqCst);
    let mut v = *lock(&VIEWS);
    if want == 0 {
        if v != [0; 3] {
            remove(e, me);
        }
        *lock(&GEO) = None;
        return;
    }
    let Some((w, h)) = screen(e, me) else { return };
    // Ekran boşluklarını dinleyen şerit: 1 piksel, görünmez, dokunulmaz. Durum çubuğunun altındaki katmanda durmalıdır.
    if v[2] == 0 {
        let go = || {
            let x = e.new(V, "(Landroid/content/Context;)V", &[l(context())])?;
            e.call(V, x, "setOnApplyWindowInsetsListener", "(Landroid/view/View$OnApplyWindowInsetsListener;)V", &[l(me)])?;
            const NOT_TOUCHABLE: i32 = 0x10;
            add(e, context(), x, [0, 0, 1, -1], 2038, NOT_TOUCHABLE, 0.3)?;
            Some(e.global(x) as usize)
        };
        match go() {
            Some(x) => v[2] = x,
            None => log!("boşluk dinleyici kurulamadı: {}", jni::last_error()),
        }
    }
    let free = crate::guard::free(e) && w < h;
    let mut geo = Geo { w, high: [0; 2] };
    for k in 0..2 {
        let mut tall = TALL[k].load(SeqCst);
        if tall <= 0 {
            tall = dimen(e, ["status_bar_height", "navigation_bar_height"][k]);
        }
        // Kaydırma hareketli gezinmede altta yalnız ince bir çizgi vardır; tuşlar oraya sığmaz.
        let fits = k == 0 || (tall as f32 > 30.0 * store::density() && !swipes(e));
        let yes = free && want >> k & 1 == 1 && tall > 0 && fits && OPEN[k].load(SeqCst);
        if yes && v[k] == 0 {
            let go = || {
                let x = e.new("android/widget/ImageView", "(Landroid/content/Context;)V", &[l(me)])?;
                let fit = e.static_obj("android/widget/ImageView$ScaleType", "FIT_XY", "Landroid/widget/ImageView$ScaleType;")?;
                e.call("android/widget/ImageView", x, "setScaleType", "(Landroid/widget/ImageView$ScaleType;)V", &[l(fit)]);
                e.call(V, x, "setOnTouchListener", "(Landroid/view/View$OnTouchListener;)V", &[l(me)])?;
                // TYPE_ACCESSIBILITY_OVERLAY: telefonun kendi çubuklarının üstünde kalan tek katman
                add(e, me, x, [0, if k == 0 { 0 } else { h - tall }, w, tall], 2032, 0, 1.0)?;
                Some(e.global(x) as usize)
            };
            match go() {
                Some(x) => v[k] = x,
                None => log!("çubuk konamadı: {}", jni::last_error()),
            }
        }
        if v[k] != 0 {
            show(e, v[k] as Obj, yes);
            if yes {
                geo.high[k] = tall;
            }
        }
    }
    *lock(&VIEWS) = v;
    let new = (geo.high != [0; 2]).then_some(geo);
    if std::mem::replace(&mut *lock(&GEO), new) != new {
        // Ölçü değişmişse pencere yeniden yerleşir.
        for k in 0..2 {
            if geo.high[k] > 0 {
                if let (Some(p), Some(m)) = (params(e, [0, if k == 0 { 0 } else { h - geo.high[k] }, w, geo.high[k]], 2032, 0, 1.0), manager(e, me)) {
                    e.call("android/view/ViewManager", m, "updateViewLayout", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", &[l(v[k] as Obj), l(p)]);
                }
            }
        }
        store::work(Task::Phone);
        store::render(Msg::Bars);
    }
}
fn remove(e: &Env, me: Obj) {
    let v = std::mem::take(&mut *lock(&VIEWS));
    if let Some(m) = manager(e, me) {
        for (k, x) in v.into_iter().enumerate().filter(|x| x.1 != 0) {
            let m = if k == 2 { manager(e, context()).unwrap_or(m) } else { m };
            e.call("android/view/ViewManager", m, "removeView", "(Landroid/view/View;)V", &[l(x as Obj)]);
            e.drop_global(x as Obj);
        }
    }
}
/// Çizilen şeridi ekrana koyar. `px`: üst satırdan başlayan, önceden çarpılmış RGBA
pub fn paint(k: usize, w: i32, h: i32, px: Vec<u8>) {
    on_ui(move |e| {
        let view = lock(&VIEWS)[k] as Obj;
        if view.is_null() {
            return;
        }
        let go = || {
            let cfg = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
            let b = e.call_static("android/graphics/Bitmap", "createBitmap", "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;", &[i(w), i(h), l(cfg)])?;
            let (mut n, mut p) = (BitmapInfo::default(), null_mut());
            unsafe {
                if AndroidBitmap_getInfo(e.0, b, &mut n) != 0 || n.height != h as u32 || AndroidBitmap_lockPixels(e.0, b, &mut p) != 0 {
                    return None;
                }
                let row = w as usize * 4;
                for (y, r) in px.chunks_exact(row).enumerate() {
                    std::ptr::copy_nonoverlapping(r.as_ptr(), (p as *mut u8).add(y * n.stride as usize), row);
                }
                AndroidBitmap_unlockPixels(e.0, b);
            }
            e.call("android/widget/ImageView", view, "setImageBitmap", "(Landroid/graphics/Bitmap;)V", &[l(b)])
        };
        if go().is_none() {
            log!("çubuk çizilemedi: {}", jni::last_error());
        }
    });
}

// ---- istekler --------------------------------------------------------------------------------

pub fn global(k: u8) {
    on_ui(move |e| {
        let me = *lock(&ME) as Obj;
        if !me.is_null() && !e.bool(SERVICE, me, "performGlobalAction", "(I)Z", &[i(k as i32)]) {
            log!("tuş çalışmadı: {k}");
        }
    });
}
/// Ana ekranı öne getirir; iş, pencere açılınca yapılır.
pub fn bring(k: u8) {
    JOB.store(k + 1, SeqCst);
    on_ui(|e| {
        let me = *lock(&ME) as Obj;
        let go = || {
            let x = own(e, "Main", DO)?;
            e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(0x1000_0000)]);
            e.call(CTX, if me.is_null() { context() } else { me }, "startActivity", "(Landroid/content/Intent;)V", &[l(x)])
        };
        if go().is_none() {
            log!("ana ekran açılamadı: {}", jni::last_error());
        }
    });
}
/// Gelen niyet bizim isteğimizse işi başlatır.
pub fn arrived(action: &str) -> bool {
    if action != DO {
        return false;
    }
    if let Some(k) = JOB.swap(0, SeqCst).checked_sub(1) {
        store::render(Msg::Ui(Event::Do(k)));
    }
    true
}

// ---- hizmet ------------------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onServiceConnected(env: *mut jni_sys::JNIEnv, me: Obj) {
    let e = crate::alarm::wake_process(env, me);
    e.scope(|| {
        // Telefon yeni açıldıysa ana ekran daha başlamamış olabilir.
        crate::activity::prepare(&e, context());
        store::swap_global(&ME, &e, Some(me));
        sync(&e);
    });
    store::work(Task::Status);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onDestroy(env: *mut jni_sys::JNIEnv, me: Obj) {
    let e = Env(env);
    e.scope(|| {
        remove(&e, me);
        store::swap_global(&ME, &e, None);
        *lock(&GEO) = None;
    });
    store::work(Task::Status);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onInterrupt(_: *mut jni_sys::JNIEnv, _: Obj) {}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onAccessibilityEvent(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) {
    if WANT.load(SeqCst) != 0 {
        refresh();
    }
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onConfigurationChanged(_: *mut jni_sys::JNIEnv, _: Obj, _: Obj) {
    TALL.iter().for_each(|t| t.store(0, SeqCst));
    refresh();
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onApplyWindowInsets(env: *mut jni_sys::JNIEnv, _: Obj, _: Obj, x: Obj) -> Obj {
    const WI: &str = "android/view/WindowInsets";
    let e = Env(env);
    e.scope(|| {
        let new = e.static_int("android/os/Build$VERSION", "SDK_INT").unwrap_or(26) >= 30;
        for (k, side) in ["Top", "Bottom"].into_iter().enumerate() {
            let seen = if new { e.bool(WI, x, "isVisible", "(I)Z", &[i(1 << k)]) } else { e.int(WI, x, &format!("getSystemWindowInset{side}"), "()I", &[]).unwrap_or(1) > 0 };
            OPEN[k].store(seen, SeqCst);
            if let Some(n) = e.int(WI, x, &format!("getStableInset{side}"), "()I", &[]).filter(|n| *n > 0) {
                TALL[k].store(n, SeqCst);
            }
        }
    });
    refresh();
    x
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_Keys_onTouch(env: *mut jni_sys::JNIEnv, _: Obj, view: Obj, x: Obj) -> jni_sys::jboolean {
    const M: &str = "android/view/MotionEvent";
    let e = Env(env);
    let nav = e.same(view, lock(&VIEWS)[1] as Obj);
    let (Some(act), Some(px), Some(py)) = (e.int(M, x, "getActionMasked", "()I", &[]), e.float(M, x, "getRawX", "()F", &[]), e.float(M, x, "getRawY", "()F", &[])) else { return 1 };
    let Some(g) = geo() else { return 1 };
    let zone = ((px * 3.0 / g.w.max(1) as f32) as i32).clamp(0, 2) as u8;
    let right = px > g.w as f32 / 2.0;
    let d = store::density();
    let send = |ev| store::render(Msg::Ui(ev));
    let mut from = lock(&FROM);
    match act {
        0 => {
            *from = Some((px, py, false));
            let n = PRESS.fetch_add(1, SeqCst) + 1;
            if nav {
                DOWN.store(zone + 1, SeqCst);
                store::render(Msg::Bars);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(430));
                    if PRESS.load(SeqCst) == n {
                        if let Some(f) = lock(&FROM).as_mut().filter(|f| !f.2) {
                            f.2 = true;
                            store::render(Msg::Ui(Event::OverKey(zone, true)));
                        }
                    }
                });
            }
        }
        2 => {
            if let Some(f) = from.as_mut().filter(|f| !f.2) {
                if !nav && py - f.1 > 16.0 * d {
                    f.2 = true;
                    send(Event::OverTop(true, right));
                } else if nav && ((px - f.0).abs() > g.w as f32 / 6.0 || f.1 - py > 60.0 * d) {
                    // Parmak tuştan kaydı: vazgeçildi.
                    f.2 = true;
                    DOWN.store(0, SeqCst);
                    store::render(Msg::Bars);
                }
            }
        }
        1 | 3 => {
            PRESS.fetch_add(1, SeqCst);
            DOWN.store(0, SeqCst);
            match from.take() {
                Some((.., false)) if act == 1 => send(if nav { Event::OverKey(zone, false) } else { Event::OverTop(false, right) }),
                _ => {}
            }
            store::render(Msg::Bars);
        }
        _ => {}
    }
    1
}
