//! Başka uygulamaların Android widget'ları. Görünümleri etkinliğe eklenir ama ekrana Android
//! çizmez (yüzey WinKaroid'indur); WinKaroid onları resme çevirip kutucuk olarak gösterir, dokunuşu iletir.
use crate::activity::on_ui;
use crate::jni::{f, i, j, l, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{parse_component, pixels, service_of, user_of, CTX, INTENT};
use karo_core::{Event, Image, Provider};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const HOST: &str = "android/appwidget/AppWidgetHost";
const HOST_VIEW: &str = "android/appwidget/AppWidgetHostView";
const MANAGER: &str = "android/appwidget/AppWidgetManager";
const INFO: &str = "android/appwidget/AppWidgetProviderInfo";
const VIEW: &str = "android/view/View";
const COMP: &str = "android/content/ComponentName";
const BMP: &str = "android/graphics/Bitmap";
pub const BIND: i32 = 51;
pub const CONFIGURE: i32 = 52;

struct Item {
    view: usize,
    bitmap: usize,
    canvas: usize,
    w: i32,
    h: i32,
    /// Son çizimden bu yana geçen yoklama sayısı
    age: u32,
}
static ITEMS: Mutex<Option<HashMap<i32, Item>>> = Mutex::new(None);
static HOST_OBJ: Mutex<usize> = Mutex::new(0);
static PENDING: Mutex<Option<(i32, Provider)>> = Mutex::new(None);
static SEEN: Mutex<Vec<i32>> = Mutex::new(vec![]);
static LISTENING: AtomicBool = AtomicBool::new(false);

fn send(e: Event) {
    store::render(Msg::Ui(e));
}

fn manager(e: &Env) -> Option<Obj> {
    e.call_static(MANAGER, "getInstance", "(Landroid/content/Context;)Landroid/appwidget/AppWidgetManager;", &[l(context())])
}

/// Ana iş parçacığında kurulur; widget güncellemeleri buraya gelir.
fn host(e: &Env) -> Option<Obj> {
    let mut g = lock(&HOST_OBJ);
    if *g == 0 {
        let h = e.new(HOST, "(Landroid/content/Context;I)V", &[l(context()), i(0x4b41)])?;
        *g = e.global(h) as usize;
    }
    Some(*g as Obj)
}

/// Görünürken dinler, arka planda bırakır (pil için).
pub fn listen(on: bool) {
    on_ui(move |e| {
        if *lock(&HOST_OBJ) == 0 || LISTENING.swap(on, Ordering::Relaxed) == on {
            return;
        }
        if let Some(h) = host(e) {
            e.call(HOST, h, if on { "startListening" } else { "stopListening" }, "()V", &[]);
        }
    });
}

/// Etkinlik yenilendi: eski görünümler artık geçersizdir.
pub fn forget(e: &Env) {
    if let Some(m) = lock(&ITEMS).take() {
        for (_, x) in m {
            for o in [x.view, x.bitmap, x.canvas] {
                e.drop_global(o as Obj);
            }
        }
    }
}

/// Kurulu widget'ların listesi (arka plan iş parçacığı)
pub fn providers(e: &Env) {
    let mut v = vec![];
    let mut go = || {
        let m = manager(e)?;
        let pm = e.obj(CTX, context(), "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?;
        let list = e.obj(MANAGER, m, "getInstalledProviders", "()Ljava/util/List;", &[])?;
        crate::sys::each(e, list, |x| {
            let c = e.field_obj(INFO, x, "provider", "Landroid/content/ComponentName;")?;
            let p = e.text(COMP, c, "getPackageName", "()Ljava/lang/String;", &[])?;
            let k = e.text(COMP, c, "getClassName", "()Ljava/lang/String;", &[])?;
            let user = e.obj(INFO, x, "getProfile", "()Landroid/os/UserHandle;", &[])?;
            let um = service_of(e, "user")?;
            let serial = e.long("android/os/UserManager", um, "getSerialNumberForUser", "(Landroid/os/UserHandle;)J", &[l(user)])?;
            let label = e.text(INFO, x, "loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/String;", &[l(pm)]).unwrap_or_else(|| p.clone());
            let size = |n| e.field_int(INFO, x, n).unwrap_or(0).max(1);
            v.push(Provider { id: format!("{p}/{k}#{serial}"), app: p, label: label.replace(['\n', '\t', '|'], " "), w: size("minWidth"), h: size("minHeight") });
            Some(())
        });
        Some(())
    };
    go();
    v.sort_by_cached_key(|p| (p.app.clone(), p.label.clone()));
    send(Event::Providers(v));
}

fn options(e: &Env) -> Option<Obj> {
    e.new("android/os/Bundle", "()V", &[])
}

pub fn add(p: Provider) {
    on_ui(move |e| {
        let go = || {
            let h = host(e)?;
            let id = e.int(HOST, h, "allocateAppWidgetId", "()I", &[])?;
            let (comp, user) = (parse_component(e, &p.id)?, user_of(e, &p.id)?);
            let sig = "(ILandroid/os/UserHandle;Landroid/content/ComponentName;Landroid/os/Bundle;)Z";
            let ok = e.bool(MANAGER, manager(e)?, "bindAppWidgetIdIfAllowed", sig, &[i(id), l(user), l(comp), l(options(e)?)]);
            if ok {
                configure(e, id, p.clone());
                return Some(());
            }
            // Android kullanıcıya bir kez sorar: "WinKaroid widget oluştursun mu?"
            let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.appwidget.action.APPWIDGET_BIND"))])?;
            e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[l(e.str("appWidgetId")), i(id)]);
            let put = "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;";
            e.obj(INTENT, x, "putExtra", put, &[l(e.str("appWidgetProvider")), l(comp)]);
            e.obj(INTENT, x, "putExtra", put, &[l(e.str("appWidgetProviderProfile")), l(user)]);
            *lock(&PENDING) = Some((id, p.clone()));
            let went = store::with_activity(|a, real| {
                real && e.call("android/app/Activity", a, "startActivityForResult", "(Landroid/content/Intent;I)V", &[l(x), i(BIND)]).is_some()
            });
            if !went {
                drop_id(e, id);
            }
            Some(())
        };
        if go().is_none() {
            log!("widget eklenemedi: {}", p.id);
        }
    });
}

/// Widget'ın kendi ayar ekranı varsa açar, yoksa kutucuğu ekler.
fn configure(e: &Env, id: i32, p: Provider) {
    let needs = || {
        let x = e.obj(MANAGER, manager(e)?, "getAppWidgetInfo", "(I)Landroid/appwidget/AppWidgetProviderInfo;", &[i(id)])?;
        e.field_obj(INFO, x, "configure", "Landroid/content/ComponentName;")
    };
    if needs().is_some() {
        *lock(&PENDING) = Some((id, p.clone()));
        let sig = "(Landroid/app/Activity;IIILandroid/os/Bundle;)V";
        let went = store::with_activity(|a, real| {
            real && host(e).is_some_and(|h| e.call(HOST, h, "startAppWidgetConfigureActivityForResult", sig, &[l(a), i(id), i(0), i(CONFIGURE), l(std::ptr::null_mut())]).is_some())
        });
        if went {
            return;
        }
        lock(&PENDING).take();
    }
    send(Event::Hosted { id, provider: p });
}

/// İzin ya da ayar ekranı kapandı (ana iş parçacığı)
pub fn result(e: &Env, request: i32, ok: bool) {
    let Some((id, p)) = lock(&PENDING).take() else { return };
    match (request, ok) {
        (_, false) => drop_id(e, id),
        (BIND, _) => configure(e, id, p),
        _ => send(Event::Hosted { id, provider: p }),
    }
}

fn drop_id(e: &Env, id: i32) {
    if let Some(h) = host(e) {
        e.call(HOST, h, "deleteAppWidgetId", "(I)V", &[i(id)]);
    }
}

pub fn keep(ids: Vec<i32>) {
    if ids.is_empty() && *lock(&HOST_OBJ) == 0 {
        return;
    }
    on_ui(move |e| {
        let gone: Vec<i32> = match lock(&ITEMS).as_ref() {
            Some(m) => m.keys().filter(|k| !ids.contains(k)).copied().collect(),
            None => return,
        };
        for id in gone {
            if let Some(x) = lock(&ITEMS).as_mut().and_then(|m| m.remove(&id)) {
                let parent = e.obj(VIEW, x.view as Obj, "getParent", "()Landroid/view/ViewParent;", &[]);
                if let Some(p) = parent.filter(|p| e.is(*p, "android/view/ViewGroup")) {
                    e.call("android/view/ViewGroup", p, "removeView", "(Landroid/view/View;)V", &[l(x.view as Obj)]);
                }
                for o in [x.view, x.bitmap, x.canvas] {
                    e.drop_global(o as Obj);
                }
            }
            drop_id(e, id);
        }
    });
}

pub fn show(ids: Vec<i32>) {
    *lock(&SEEN) = ids;
}
pub fn active() -> bool {
    !lock(&SEEN).is_empty()
}

/// Görünümü (gerekirse kurarak) verilen boya getirir ve çizer.
pub fn draw(id: i32, w: i32, h: i32) {
    on_ui(move |e| {
        if make(e, id, w.clamp(1, 2048), h.clamp(1, 2048)).is_none() {
            log!("widget çizilemedi: {id}");
        }
        LISTENING.store(true, Ordering::Relaxed);
        paint(e, id, true);
    });
}

fn make(e: &Env, id: i32, w: i32, h: i32) -> Option<()> {
    let have = lock(&ITEMS).as_ref().and_then(|m| m.get(&id)).map(|x| (x.view, x.w, x.h));
    if have.is_some_and(|x| (x.1, x.2) == (w, h)) {
        return Some(());
    }
    let hs = host(e)?;
    if !LISTENING.load(Ordering::Relaxed) {
        e.call(HOST, hs, "startListening", "()V", &[]);
    }
    let info = e.obj(MANAGER, manager(e)?, "getAppWidgetInfo", "(I)Landroid/appwidget/AppWidgetProviderInfo;", &[i(id)])?;
    let lp = e.new("android/widget/FrameLayout$LayoutParams", "(II)V", &[i(w), i(h)])?;
    let view = match have {
        Some(x) => {
            e.call(VIEW, x.0 as Obj, "setLayoutParams", "(Landroid/view/ViewGroup$LayoutParams;)V", &[l(lp)]);
            x.0
        }
        None => store::with_activity(|a, real| {
            if !real {
                return None;
            }
            let sig = "(Landroid/content/Context;ILandroid/appwidget/AppWidgetProviderInfo;)Landroid/appwidget/AppWidgetHostView;";
            let v = e.obj(HOST, hs, "createView", sig, &[l(a), i(id), l(info)])?;
            e.call(VIEW, v, "setPadding", "(IIII)V", &[i(0), i(0), i(0), i(0)]);
            let sig = "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V";
            e.call("android/app/Activity", a, "addContentView", sig, &[l(v), l(lp)])?;
            Some(e.global(v) as usize)
        })?,
    };
    // Boy dp olarak bildirilir ki widget uygun yerleşimini seçsin.
    let d = store::density();
    let dp = |v: i32| (v as f32 / d) as i32;
    let sig = "(Landroid/os/Bundle;IIII)V";
    e.call(HOST_VIEW, view as Obj, "updateAppWidgetSize", sig, &[l(options(e)?), i(dp(w)), i(dp(h)), i(dp(w)), i(dp(h))]);
    let cfg = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
    let sig = "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;";
    let b = e.call_static(BMP, "createBitmap", sig, &[i(w), i(h), l(cfg)])?;
    let c = e.new("android/graphics/Canvas", "(Landroid/graphics/Bitmap;)V", &[l(b)])?;
    let new = Item { view, bitmap: e.global(b) as usize, canvas: e.global(c) as usize, w, h, age: 0 };
    let old = lock(&ITEMS).get_or_insert_with(HashMap::new).insert(id, new);
    if let Some(o) = old {
        e.drop_global(o.bitmap as Obj);
        e.drop_global(o.canvas as Obj);
    }
    Some(())
}

fn paint(e: &Env, id: i32, force: bool) -> Option<()> {
    let (view, bitmap, canvas, w, h) = {
        let mut g = lock(&ITEMS);
        let x = g.as_mut()?.get_mut(&id)?;
        x.age += 1;
        let old = x.age > 30;
        let view = x.view as Obj;
        if !force && !old && !e.bool(VIEW, view, "isDirty", "()Z", &[]) {
            return None;
        }
        x.age = 0;
        (view, x.bitmap as Obj, x.canvas as Obj, x.w, x.h)
    };
    const EXACTLY: i32 = 0x4000_0000;
    e.call(VIEW, view, "measure", "(II)V", &[i(EXACTLY | w), i(EXACTLY | h)])?;
    e.call(VIEW, view, "layout", "(IIII)V", &[i(0), i(0), i(w), i(h)])?;
    e.call(BMP, bitmap, "eraseColor", "(I)V", &[i(0)])?;
    e.call(VIEW, view, "draw", "(Landroid/graphics/Canvas;)V", &[l(canvas)])?;
    let (w, h, rgba) = pixels(e, bitmap)?;
    send(Event::HostImage { id, image: Some(Image { w, h, rgba }) });
    Some(())
}

/// Saniyede bir: ekranda görünenlerden değişmiş olanları yeniden çizer.
pub fn poll() {
    on_ui(|e| {
        let ids = lock(&SEEN).clone();
        for id in ids {
            e.scope(|| paint(e, id, false));
        }
    });
}

pub fn tap(id: i32, x: f32, y: f32) {
    on_ui(move |e| {
        let Some((view, w, h)) = lock(&ITEMS).as_ref().and_then(|m| m.get(&id)).map(|v| (v.view as Obj, v.w, v.h)) else { return };
        const ME: &str = "android/view/MotionEvent";
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
        let now = t.tv_sec as i64 * 1000 + t.tv_nsec as i64 / 1_000_000;
        for (act, at) in [(0, now), (1, now + 40)] {
            let args = [j(now), j(at), i(act), f(x * w as f32), f(y * h as f32), i(0)];
            let Some(ev) = e.call_static(ME, "obtain", "(JJIFFI)Landroid/view/MotionEvent;", &args) else { return };
            e.call(VIEW, view, "dispatchTouchEvent", "(Landroid/view/MotionEvent;)Z", &[l(ev)]);
            e.call(ME, ev, "recycle", "()V", &[]);
        }
    });
    // Dokunuşun sonucu birazdan görünür.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(350));
        poll();
    });
}
