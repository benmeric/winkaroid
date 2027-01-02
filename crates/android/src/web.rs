//! Mağazadaki tarayıcının web sayfası. Sayfayı Android'in kendi web motoru çizer; WinKaroid'in yüzeyine
//! görünüm eklenemediğinden sayfa, etkinliğe bağlı ayrı bir pencerede durur. Çubuklar, adres, ayarlar,
//! izleyici listesi ve silme Rust tarafındadır.
use crate::activity::on_ui;
use crate::jni::{f, i, l, z, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{parse, service};
use jni_sys::{jvalue, JNIEnv};
use karo_core::mini::{WebCmd, WebNews};
use karo_core::Event;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;

const VIEW: &str = "android/view/View";
const WEB: &str = "android/webkit/WebView";
const SET: &str = "android/webkit/WebSettings";
const PARAMS: &str = "android/view/WindowManager$LayoutParams";
const ASKED: &str = "android/webkit/WebResourceRequest";
const MANAGER: &str = "android/view/ViewManager";
const COOKIES: &str = "android/webkit/CookieManager";

/// Görünüm, pencere ölçüleri ve pencere yöneticisi (genel başvurular)
#[derive(Clone, Copy)]
struct Page {
    id: u32,
    view: usize,
    params: usize,
    wm: usize,
    /// Pencereye eklendi mi
    on: bool,
}
static PAGES: Mutex<Vec<Page>> = Mutex::new(vec![]);
/// Öndeki sekme
static CUR: AtomicU32 = AtomicU32::new(0);
/// Sekmelerin adresi ve engellenen istek sayısı (başka iş parçacığından da okunur)
static TABS: Mutex<Vec<(u32, String, u32)>> = Mutex::new(vec![]);
/// Tam ekran video: (görünüm, geri çağrısı, pencere yöneticisi)
static FULL: Mutex<Option<[usize; 3]>> = Mutex::new(None);
/// Sitenin beklediği dosya seçimi
static CHOOSER: Mutex<usize> = Mutex::new(0);
pub const PICK_FILE: i32 = 53;
/// İstenen yer; gizliyse `None`
static PLACE: Mutex<Option<[i32; 4]>> = Mutex::new(None);
static OPTIONS: Mutex<String> = Mutex::new(String::new());
/// Koyu sayfayı web motorunun kendisi yapabiliyor (Android 13 ve sonrası)
static DARK_OK: AtomicBool = AtomicBool::new(true);
static AGENT: Mutex<String> = Mutex::new(String::new());
/// Son indirme: (adres, başlık bilgisi, tür)
static LOAD: Mutex<(String, String, String)> = Mutex::new((String::new(), String::new(), String::new()));
/// Şifreliye çevrilen son adres ve zamanı: sunucu geri çevirirse sonsuza dek dönülmez
static RAISED: Mutex<(String, f64)> = Mutex::new((String::new(), 0.0));
static FIXES: AtomicI32 = AtomicI32::new(0);

/// Not düzenleyicinin sekmeleri: ağı kapalıdır, içeriği uygulama verir. Adresine bakılmaz; Android onu kendisi değiştirir.
static EDITORS: Mutex<Vec<u32>> = Mutex::new(vec![]);
fn is_editor(id: u32) -> bool {
    lock(&EDITORS).contains(&id)
}

/// Yalnız öndeki sekmenin haberi uygulamaya gider.
fn tell(id: u32, kind: u32, n: u32, text: &str) {
    if id != CUR.load(Ordering::Relaxed) {
        return;
    }
    store::render(Msg::Ui(Event::Web(WebNews { kind, n, text: text.chars().take(8000).collect() })));
}
fn has(c: char) -> bool {
    lock(&OPTIONS).contains(c)
}
fn page() -> Option<(Page, Obj)> {
    let id = CUR.load(Ordering::Relaxed);
    let p = lock(&PAGES).iter().find(|p| p.id == id).copied()?;
    Some((p, p.view as Obj))
}
/// Haber veren görünümün sekmesi
fn who(e: &Env, v: Obj) -> Option<u32> {
    let all = lock(&PAGES).clone();
    all.iter().find(|p| e.same(p.view as Obj, v)).map(|p| p.id)
}
fn url(id: u32) -> String {
    lock(&TABS).iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default()
}
fn set_url(id: u32, u: &str) {
    if is_editor(id) {
        return;
    }
    let mut g = lock(&TABS);
    match g.iter_mut().find(|t| t.0 == id) {
        Some(t) => t.1 = u.into(),
        None => g.push((id, u.into(), 0)),
    }
}

pub fn run(c: WebCmd) {
    on_ui(move |e| {
        if act(e, c.clone()).is_none() {
            log!("web: {c:?} yapılamadı");
        }
    });
}

fn act(e: &Env, c: WebCmd) -> Option<()> {
    match c {
        WebCmd::Load(u) => {
            lock(&EDITORS).clear();
            let v = ensure(e)?;
            FIXES.store(0, Ordering::Relaxed);
            load(e, v, &u, CUR.load(Ordering::Relaxed))?;
            place(e)
        }
        WebCmd::Edit(html) => {
            // Sekme ayarları sayfadan önce kurulur: betik açık, ağ kapalı.
            *lock(&OPTIONS) = "jb".into();
            let id = CUR.load(Ordering::Relaxed);
            let v = ensure(e)?;
            if !is_editor(id) {
                lock(&EDITORS).push(id);
            }
            options(e, v);
            let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
            e.call(WEB, v, "loadDataWithBaseURL", sig, &[l(e.str("https://not.winkaroid.invalid/")), l(e.str(&html)), l(e.str("text/html")), l(e.str("utf-8")), l(std::ptr::null_mut())])?;
            place(e)
        }
        WebCmd::Pull(js) => {
            let (_, v) = page().filter(|p| is_editor(p.0.id))?;
            let to = e.own(context(), "com.rumer.winkaroid.Reply", "()V", &[])?;
            e.call(WEB, v, "evaluateJavascript", "(Ljava/lang/String;Landroid/webkit/ValueCallback;)V", &[l(e.str(&js)), l(to)])?;
            fit_keys(e);
            Some(())
        }
        WebCmd::Keys => {
            let (p, v) = page()?;
            // Pencere ekrana gelmeden klavye açılmaz: az sonra yeniden denenir.
            if !p.on || !e.bool(VIEW, v, "hasWindowFocus", "()Z", &[]) {
                let n = KEYS.fetch_add(1, Ordering::Relaxed);
                if n < 12 {
                    std::thread::spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                        run(WebCmd::Keys);
                    });
                }
                return Some(());
            }
            KEYS.store(0, Ordering::Relaxed);
            e.call(VIEW, v, "requestFocus", "()Z", &[]);
            e.call("android/view/inputmethod/InputMethodManager", service(e, "input_method")?, "showSoftInput", "(Landroid/view/View;I)Z", &[l(v), i(0)])?;
            Some(())
        }
        WebCmd::Place(p) => {
            *lock(&PLACE) = p;
            place(e)
        }
        WebCmd::Options(s) => {
            let was = has('n');
            *lock(&OPTIONS) = s;
            // Tema sonradan değişmez: görünümler yenisiyle kurulur, sayfalar adresinden açılır.
            if was != has('n') {
                remove_all(e);
                return place(e);
            }
            let all = lock(&PAGES).clone();
            for p in all {
                options(e, p.view as Obj);
            }
            Some(())
        }
        WebCmd::Erase => erase(e),
        WebCmd::Tab(id) => {
            CUR.store(id, Ordering::Relaxed);
            leave_full(e);
            place(e)?;
            state(e, id)
        }
        WebCmd::Close(id) => {
            leave_full(e);
            remove(e, id);
            lock(&TABS).retain(|t| t.0 != id);
            Some(())
        }
        WebCmd::Share(u) => share(e, &u),
        WebCmd::Script(js) => script(e, &js),
        WebCmd::Shot(k) => shot(e, k),
        WebCmd::Download(u) => download(e, &u),
        c => {
            let Some((_, v)) = page() else { return Some(()) };
            let (name, sig, args): (&str, &str, Vec<jvalue>) = match c {
                WebCmd::Back => ("goBack", "()V", vec![]),
                WebCmd::Forward => ("goForward", "()V", vec![]),
                WebCmd::Reload => ("reload", "()V", vec![]),
                WebCmd::Stop => ("stopLoading", "()V", vec![]),
                WebCmd::Find(s) if s.is_empty() => ("clearMatches", "()V", vec![]),
                WebCmd::Find(s) if s == "\n" => ("findNext", "(Z)V", vec![z(true)]),
                WebCmd::Find(s) => ("findAllAsync", "(Ljava/lang/String;)V", vec![l(e.str(&s))]),
                _ => return None,
            };
            e.call(WEB, v, name, sig, &args)?;
            Some(())
        }
    }
}

/// Koyu ya da açık temalı bağlam
fn themed(e: &Env, a: Obj) -> Option<Obj> {
    let r = e.obj("android/content/Context", a, "getResources", "()Landroid/content/res/Resources;", &[])?;
    let name = if has('n') { "Theme.Material" } else { "Theme.Material.Light" };
    let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I";
    let id = e.int("android/content/res/Resources", r, "getIdentifier", sig, &[l(e.str(name)), l(e.str("style")), l(e.str("android"))]).filter(|i| *i != 0)?;
    e.new("android/view/ContextThemeWrapper", "(Landroid/content/Context;I)V", &[l(a), i(id)])
}
/// Görünümü gerektiğinde kurar.
fn ensure(e: &Env) -> Option<Obj> {
    if let Some((_, v)) = page() {
        return Some(v);
    }
    let (v, wm) = store::with_activity(|a, real| {
        if !real {
            return None;
        }
        // Web motoru siteye "koyu tema" isteğini görünümün temasına bakarak bildirir.
        let v = e.own(a, "com.rumer.winkaroid.Web", "(Landroid/content/Context;)V", &[l(themed(e, a).unwrap_or(a))])?;
        Some((v, e.obj("android/app/Activity", a, "getWindowManager", "()Landroid/view/WindowManager;", &[])?))
    })?;
    let news = e.own(context(), "com.rumer.winkaroid.WebNews", "()V", &[])?;
    let chrome = e.own(context(), "com.rumer.winkaroid.WebChrome", "()V", &[])?;
    e.call(WEB, v, "setWebViewClient", "(Landroid/webkit/WebViewClient;)V", &[l(news)])?;
    e.call(WEB, v, "setWebChromeClient", "(Landroid/webkit/WebChromeClient;)V", &[l(chrome)])?;
    e.call(WEB, v, "setDownloadListener", "(Landroid/webkit/DownloadListener;)V", &[l(news)]);
    e.call(WEB, v, "setFindListener", "(Landroid/webkit/WebView$FindListener;)V", &[l(news)]);
    let s = e.obj(WEB, v, "getSettings", "()Landroid/webkit/WebSettings;", &[])?;
    for (n, on) in [
        ("setAllowFileAccess", false), ("setAllowContentAccess", false), ("setGeolocationEnabled", false), ("setSaveFormData", false),
        ("setDomStorageEnabled", true), ("setSupportZoom", true), ("setBuiltInZoomControls", true), ("setDisplayZoomControls", false),
        ("setUseWideViewPort", true), ("setLoadWithOverviewMode", true),
    ] {
        e.call(SET, s, n, "(Z)V", &[z(on)]);
    }
    // Şifreli sayfanın içinde şifresiz parça açılmaz.
    e.call(SET, s, "setMixedContentMode", "(I)V", &[i(1)]);
    *lock(&AGENT) = e.text(SET, s, "getUserAgentString", "()Ljava/lang/String;", &[]).unwrap_or_default();
    options(e, v);

    // Uygulama penceresine bağlı panel: dışına dokunuş WinKaroid'e gider.
    const PANEL: i32 = 1000;
    const FLAGS: i32 = 0x20 | 0x100 | 0x0100_0000;
    let p = e.new(PARAMS, "(IIIII)V", &[i(1), i(1), i(PANEL), i(FLAGS), i(-1)])?;
    // Sol üst köşeye göre; klavye açılınca alttan kısalır.
    e.set_int(PARAMS, p, "gravity", 0x33 | 0x80);
    e.set_int(PARAMS, p, "softInputMode", 0x10);
    e.set_int(PARAMS, p, "layoutInDisplayCutoutMode", 1);
    // Android 11 ve sonrası; öncekinde yöntem yoktur, çağrı boşa gider.
    const IME: i32 = 8;
    e.call(PARAMS, p, "setFitInsetsTypes", "(I)V", &[i(IME)]);
    lock(&PAGES).push(Page { id: CUR.load(Ordering::Relaxed), view: e.global(v) as usize, params: e.global(p) as usize, wm: e.global(wm) as usize, on: false });
    Some(v)
}
/// Öne gelen sekmenin durumunu uygulamaya bildirir.
fn state(e: &Env, id: u32) -> Option<()> {
    let Some((_, v)) = page() else { return Some(()) };
    let n = lock(&TABS).iter().find(|t| t.0 == id).map_or(0, |t| t.2);
    tell(id, 4, n, "");
    if let Some(t) = e.text(WEB, v, "getTitle", "()Ljava/lang/String;", &[]) {
        tell(id, 3, 0, &t);
    }
    let k = e.int(WEB, v, "getProgress", "()I", &[]).unwrap_or(100);
    tell(id, 2, k.clamp(0, 100) as u32, "");
    if k >= 100 {
        tell(id, 1, 0, &url(id));
    }
    nav(e, id, v);
    Some(())
}
/// Sayfanın küçük resmi; sekme listesinde görünür.
fn shot(e: &Env, slot: u8) -> Option<()> {
    const BMP: &str = "android/graphics/Bitmap";
    const CANVAS: &str = "android/graphics/Canvas";
    let (_, v) = page()?;
    let size = |n| e.int(VIEW, v, n, "()I", &[]).filter(|x| *x > 0);
    let (vw, vh) = (size("getWidth")?, size("getHeight")?);
    let (w, h) = (360, (360.0 * vh as f32 / vw as f32).min(520.0) as i32);
    let argb = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
    let b = e.call_static(BMP, "createBitmap", "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;", &[i(w), i(h), l(argb)])?;
    let c = e.new(CANVAS, "(Landroid/graphics/Bitmap;)V", &[l(b)])?;
    let k = w as f32 / vw as f32;
    e.call(CANVAS, c, "drawColor", "(I)V", &[i(-1)]);
    e.call(CANVAS, c, "scale", "(FF)V", &[f(k), f(k)]);
    let scroll = |n| e.int(VIEW, v, n, "()I", &[]).unwrap_or(0) as f32;
    e.call(CANVAS, c, "translate", "(FF)V", &[f(-scroll("getScrollX")), f(-scroll("getScrollY"))]);
    e.call(VIEW, v, "draw", "(Landroid/graphics/Canvas;)V", &[l(c)])?;
    let image = crate::sys::pixels(e, b).map(|(w, h, rgba)| karo_core::Image { w, h, rgba });
    e.call(BMP, b, "recycle", "()V", &[]);
    store::render(Msg::Ui(Event::MiniImage { slot, id: 0, image }));
    Some(())
}
fn script(e: &Env, js: &str) -> Option<()> {
    let (_, v) = page()?;
    e.call(WEB, v, "evaluateJavascript", "(Ljava/lang/String;Landroid/webkit/ValueCallback;)V", &[l(e.str(js)), l(std::ptr::null_mut())])?;
    Some(())
}
fn options(e: &Env, v: Obj) -> Option<()> {
    let s = e.obj(WEB, v, "getSettings", "()Landroid/webkit/WebSettings;", &[])?;
    e.call(SET, s, "setJavaScriptEnabled", "(Z)V", &[z(has('j'))]);
    // Kendi koyu teması olan site onu kullanır, olmayanı web motoru koyulaştırır.
    let ok = e.call(SET, s, "setAlgorithmicDarkeningAllowed", "(Z)V", &[z(has('n'))]).is_some();
    DARK_OK.store(ok, Ordering::Relaxed);
    e.call(VIEW, v, "setBackgroundColor", "(I)V", &[i(if has('n') { 0xff12_1212u32 as i32 } else { -1 })]);
    e.call(SET, s, "setBlockNetworkLoads", "(Z)V", &[z(has('b'))]);
    e.call(SET, s, "setBlockNetworkImage", "(Z)V", &[z(has('i'))]);
    let zoom = ('1'..='5').zip([80, 100, 120, 140, 170]).find(|x| has(x.0)).map_or(100, |x| x.1);
    e.call(SET, s, "setTextZoom", "(I)V", &[i(zoom)]);
    let ua = agent(&lock(&AGENT), has('d'));
    e.call(SET, s, "setUserAgentString", "(Ljava/lang/String;)V", &[l(e.str(&ua))]);
    let c = e.call_static(COOKIES, "getInstance", "()Landroid/webkit/CookieManager;", &[])?;
    e.call(COOKIES, c, "setAcceptCookie", "(Z)V", &[z(has('c'))]);
    e.call(COOKIES, c, "setAcceptThirdPartyCookies", "(Landroid/webkit/WebView;Z)V", &[l(v), z(false)]);
    Some(())
}
/// Tarayıcının kendini tanıtması: gömülü web görünümü olduğu ve telefonun modeli söylenmez.
fn agent(own: &str, desktop: bool) -> String {
    let ver = own.split("Chrome/").nth(1).and_then(|s| s.split(['.', ' ']).next()).unwrap_or("120");
    let (os, kind) = if desktop { ("X11; Linux x86_64", "") } else { ("Linux; Android 10; K", " Mobile") };
    format!("Mozilla/5.0 ({os}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{ver}.0.0.0{kind} Safari/537.36")
}

fn load(e: &Env, v: Obj, u: &str, id: u32) -> Option<()> {
    set_url(id, u);
    let m = e.new("java/util/HashMap", "()V", &[])?;
    // Son satır, eski web motorlarının uygulama adını sitelere söylemesini önler.
    for (k, x) in [("DNT", "1"), ("Sec-GPC", "1"), ("X-Requested-With", "")] {
        e.obj("java/util/HashMap", m, "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", &[l(e.str(k)), l(e.str(x))]);
    }
    e.call(WEB, v, "loadUrl", "(Ljava/lang/String;Ljava/util/Map;)V", &[l(e.str(u)), l(m)])?;
    Some(())
}

/// Pencereyi istenen yere koyar ya da gizler.
fn place(e: &Env) -> Option<()> {
    let want = *lock(&PLACE);
    let id = CUR.load(Ordering::Relaxed);
    // Arkadaki sekmeler gizlidir.
    let back: Vec<Page> = lock(&PAGES).iter().filter(|p| p.on && p.id != id).copied().collect();
    for p in back {
        e.call(VIEW, p.view as Obj, "setVisibility", "(I)V", &[i(8)]);
        e.call(WEB, p.view as Obj, "onPause", "()V", &[]);
    }
    let Some([x, y, w, h]) = want.filter(|r| r[2] > 0 && r[3] > 0) else {
        if let Some((p, v)) = page().filter(|p| p.0.on) {
            let _ = p;
            e.call(VIEW, v, "setVisibility", "(I)V", &[i(8)]);
            e.call(WEB, v, "onPause", "()V", &[]);
        }
        return Some(());
    };
    if page().is_none() {
        // Etkinlik yenilendiyse sayfa baştan yüklenir.
        if is_editor(id) {
            tell(id, 16, 0, "");
            return Some(());
        }
        let u = url(id);
        if u.is_empty() {
            return Some(());
        }

        let v = ensure(e)?;
        load(e, v, &u, id)?;
    }
    let (p, v) = page()?;
    let q = p.params as Obj;
    for (n, k) in [("x", x), ("y", y), ("width", w), ("height", h)] {
        e.set_int(PARAMS, q, n, k);
    }
    // Sistem çubukları WinKaroid'in ayarında kalsın.
    e.call(VIEW, v, "setSystemUiVisibility", "(I)V", &[i(crate::sys::bar_flags())]);
    e.call(VIEW, v, "setVisibility", "(I)V", &[i(0)]);
    e.call(WEB, v, "onResume", "()V", &[]);
    const SIG: &str = "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V";
    e.call(MANAGER, p.wm as Obj, if p.on { "updateViewLayout" } else { "addView" }, SIG, &[l(v), l(q)])?;
    if let Some(p) = lock(&PAGES).iter_mut().find(|p| p.id == id) {
        p.on = true;
    }
    e.call(VIEW, v, "requestFocus", "()Z", &[]);
    Some(())
}

static KEYS: AtomicI32 = AtomicI32::new(0);
/// Klavye düzenleyicinin altını kapatmasın: pencerenin altı klavyenin üstünde bitirilir.
fn fit_keys(e: &Env) -> Option<()> {
    let want = (*lock(&PLACE))?;
    let (p, v) = page().filter(|p| p.0.on)?;
    let (screen, keys) = store::with_activity(|a, real| {
        let w = e.obj("android/app/Activity", real.then_some(a)?, "getWindow", "()Landroid/view/Window;", &[])?;
        let d = e.obj("android/view/Window", w, "getDecorView", "()Landroid/view/View;", &[])?;
        let h = e.on_screen(d)?[1] + e.int(VIEW, d, "getHeight", "()I", &[])?;
        const WI: &str = "android/view/WindowInsets";
        // Android 11 ve sonrası klavyenin boyunu söyler.
        let n = e.obj(VIEW, v, "getRootWindowInsets", "()Landroid/view/WindowInsets;", &[]);
        let k = n.and_then(|n| e.obj(WI, n, "getInsets", "(I)Landroid/graphics/Insets;", &[i(8)])).and_then(|x| e.field_int("android/graphics/Insets", x, "bottom"));
        let k = k.unwrap_or_else(|| {
            let go = || {
                let r = e.new("android/graphics/Rect", "()V", &[])?;
                e.call(VIEW, v, "getWindowVisibleDisplayFrame", "(Landroid/graphics/Rect;)V", &[l(r)])?;
                Some((h - e.field_int("android/graphics/Rect", r, "bottom")?).max(0))
            };
            go().unwrap_or(0)
        });
        Some((h, k))
    })?;
    let top = e.on_screen(v)?[1];
    let now = e.field_int(PARAMS, p.params as Obj, "height")?;
    // Küçük değerler alt tuşlardır, klavye değildir.
    let room = if keys > screen / 6 { (screen - keys - top).clamp(200, want[3]) } else { want[3] };
    let real = e.int(VIEW, v, "getHeight", "()I", &[]).unwrap_or(now);
    if (room - now).abs() > 6 && (room - real).abs() > 6 {
        e.set_int(PARAMS, p.params as Obj, "height", room);
        e.call(MANAGER, p.wm as Obj, "updateViewLayout", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", &[l(v), l(p.params as Obj)]);
    }
    Some(())
}

/// Bazı telefonlarda pencere kenar boşluğu kadar kayar: gerçek yerine bakıp farkı giderir.
fn settle(e: &Env) -> Option<()> {
    let want = (*lock(&PLACE))?;
    let (p, v) = page().filter(|p| p.0.on)?;
    if FIXES.load(Ordering::Relaxed) >= 3 {
        return None;
    }
    let root = store::with_activity(|a, real| {
        let w = e.obj("android/app/Activity", real.then_some(a)?, "getWindow", "()Landroid/view/Window;", &[])?;
        e.on_screen(e.obj("android/view/Window", w, "getDecorView", "()Landroid/view/View;", &[])?)
    })?;
    let at = e.on_screen(v)?;
    let d = [root[0] + want[0] - at[0], root[1] + want[1] - at[1]];
    if d == [0, 0] || d.iter().any(|d| d.abs() > 400) {
        return None;
    }
    FIXES.fetch_add(1, Ordering::Relaxed);
    let q = p.params as Obj;
    for (n, d) in [("x", d[0]), ("y", d[1])] {
        e.set_int(PARAMS, q, n, e.field_int(PARAMS, q, n)? + d);
    }
    e.call(MANAGER, p.wm as Obj, "updateViewLayout", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", &[l(v), l(q)])?;
    Some(())
}

/// Görünümü pencereden alıp yok eder.
fn remove(e: &Env, id: u32) {
    let p = {
        let mut g = lock(&PAGES);
        let Some(k) = g.iter().position(|p| p.id == id) else { return };
        g.remove(k)
    };
    let v = p.view as Obj;
    e.call(WEB, v, "stopLoading", "()V", &[]);
    if p.on {
        e.call("android/view/WindowManager", p.wm as Obj, "removeViewImmediate", "(Landroid/view/View;)V", &[l(v)]);
    }
    e.call(WEB, v, "destroy", "()V", &[]);
    for o in [p.view, p.params, p.wm] {
        e.drop_global(o as Obj);
    }
}

fn remove_all(e: &Env) {
    leave_full(e);
    let all: Vec<u32> = lock(&PAGES).iter().map(|p| p.id).collect();
    for id in all {
        remove(e, id);
    }
}

// ---- tam ekran video, dosya seçme, paylaşma ------------------------------------------------

fn enter_full(e: &Env, v: Obj, back: Obj) -> Option<()> {
    leave_full(e);
    // Odak sayfada kalır ki geri tuşu video penceresinde kaybolmasın.
    const FLAGS: i32 = 0x8 | 0x100 | 0x0100_0000 | 0x80;
    let q = e.new(PARAMS, "(IIIII)V", &[i(-1), i(-1), i(1000), i(FLAGS), i(-1)])?;
    e.set_int(PARAMS, q, "layoutInDisplayCutoutMode", 1);
    e.call(PARAMS, q, "setFitInsetsTypes", "(I)V", &[i(0)]);
    let wm = store::with_activity(|a, real| {
        let a = real.then_some(a)?;
        e.call("android/app/Activity", a, "setRequestedOrientation", "(I)V", &[i(6)]);
        e.obj("android/app/Activity", a, "getWindowManager", "()Landroid/view/WindowManager;", &[])
    })?;
    e.call(VIEW, v, "setBackgroundColor", "(I)V", &[i(0xff00_0000u32 as i32)]);
    e.call(VIEW, v, "setSystemUiVisibility", "(I)V", &[i(0x1706)]);
    e.call(MANAGER, wm, "addView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", &[l(v), l(q)])?;
    *lock(&FULL) = Some([v, back, wm].map(|o| e.global(o) as usize));
    Some(())
}
/// Tam ekrandan çıkar; tam ekranda değilse `false`
fn leave_full(e: &Env) -> bool {
    let Some([v, back, wm]) = lock(&FULL).take() else { return false };
    e.call("android/view/WindowManager", wm as Obj, "removeViewImmediate", "(Landroid/view/View;)V", &[l(v as Obj)]);
    e.call("android/webkit/WebChromeClient$CustomViewCallback", back as Obj, "onCustomViewHidden", "()V", &[]);
    store::with_activity(|a, real| {
        if real {
            e.call("android/app/Activity", a, "setRequestedOrientation", "(I)V", &[i(1)]);
        }
    });
    for o in [v, back, wm] {
        e.drop_global(o as Obj);
    }
    true
}
/// Seçim sonucunu siteye verir; `None`: vazgeçildi
fn chosen(e: &Env, files: Obj) {
    let c = std::mem::take(&mut *lock(&CHOOSER));
    if c != 0 {
        e.call("android/webkit/ValueCallback", c as Obj, "onReceiveValue", "(Ljava/lang/Object;)V", &[l(files)]);
        e.drop_global(c as Obj);
    }
}
pub fn picked(e: &Env, result: i32, data: Obj) {
    let sig = "(ILandroid/content/Intent;)[Landroid/net/Uri;";
    let v = e.call_static("android/webkit/WebChromeClient$FileChooserParams", "parseResult", sig, &[i(result), l(data)]);
    chosen(e, v.unwrap_or(std::ptr::null_mut()));
}
pub fn share(e: &Env, u: &str) -> Option<()> {
    const INTENT: &str = "android/content/Intent";
    let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str("android.intent.action.SEND"))])?;
    e.obj(INTENT, x, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str("text/plain"))]);
    e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str("android.intent.extra.TEXT")), l(e.str(u))]);
    let c = e.call_static(INTENT, "createChooser", "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;", &[l(x), l(std::ptr::null_mut())])?;
    crate::sys::start(e, c).then_some(())
}

/// Geçmiş, çerez, önbellek, form ve site verileri
fn erase(e: &Env) -> Option<()> {
    // Önbelleği silmek için bir web görünümü gerekir; yoksa geçici olarak kurulur.
    let v = match page() {
        Some((_, v)) => v,
        None => e.new(WEB, "(Landroid/content/Context;)V", &[l(context())])?,
    };
    e.call(WEB, v, "clearCache", "(Z)V", &[z(true)]);
    for n in ["clearHistory", "clearFormData", "clearSslPreferences"] {
        e.call(WEB, v, n, "()V", &[]);
    }
    if page().is_none() {
        e.call(WEB, v, "destroy", "()V", &[]);
    }
    chosen(e, std::ptr::null_mut());
    remove_all(e);
    if let Some(c) = e.call_static(COOKIES, "getInstance", "()Landroid/webkit/CookieManager;", &[]) {
        e.call(COOKIES, c, "removeAllCookies", "(Landroid/webkit/ValueCallback;)V", &[l(std::ptr::null_mut())]);
        e.call(COOKIES, c, "flush", "()V", &[]);
    }
    if let Some(s) = e.call_static("android/webkit/WebStorage", "getInstance", "()Landroid/webkit/WebStorage;", &[]) {
        e.call("android/webkit/WebStorage", s, "deleteAllData", "()V", &[]);
    }
    lock(&TABS).clear();
    lock(&EDITORS).clear();
    CUR.store(0, Ordering::Relaxed);
    *lock(&PLACE) = None;
    *lock(&LOAD) = Default::default();
    *lock(&RAISED) = Default::default();
    Some(())
}

/// Dosyayı Android'in indirme yöneticisine verir; olmazsa kullanıcının tarayıcısına.
fn download(e: &Env, u: &str) -> Option<()> {
    const DM: &str = "android/app/DownloadManager";
    const REQ: &str = "android/app/DownloadManager$Request";
    const RSIG: &str = "(Ljava/lang/String;Ljava/lang/String;)Landroid/app/DownloadManager$Request;";
    let (url, how, mime) = lock(&LOAD).clone();
    let (how, mime) = if url == u { (how, mime) } else { Default::default() };
    let go = || {
        let text = |s: &str| if s.is_empty() { std::ptr::null_mut() } else { e.str(s) };
        let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
        let name = e.string(e.call_static("android/webkit/URLUtil", "guessFileName", sig, &[l(e.str(u)), l(text(&how)), l(text(&mime))])?)?;
        let r = e.new(REQ, "(Landroid/net/Uri;)V", &[l(parse(e, u)?)])?;
        e.obj(REQ, r, "addRequestHeader", RSIG, &[l(e.str("User-Agent")), l(e.str(&agent(&lock(&AGENT), has('d'))))]);
        let c = e.call_static(COOKIES, "getInstance", "()Landroid/webkit/CookieManager;", &[]);
        if let Some(c) = c.and_then(|c| e.text(COOKIES, c, "getCookie", "(Ljava/lang/String;)Ljava/lang/String;", &[l(e.str(u))])) {
            e.obj(REQ, r, "addRequestHeader", RSIG, &[l(e.str("Cookie")), l(e.str(&c))]);
        }
        if !mime.is_empty() {
            e.obj(REQ, r, "setMimeType", "(Ljava/lang/String;)Landroid/app/DownloadManager$Request;", &[l(e.str(&mime))]);
        }
        e.obj(REQ, r, "setNotificationVisibility", "(I)Landroid/app/DownloadManager$Request;", &[i(1)]);
        e.obj(REQ, r, "setDestinationInExternalPublicDir", RSIG, &[l(e.str("Download")), l(e.str(&name))])?;
        e.long(DM, service(e, "download")?, "enqueue", "(Landroid/app/DownloadManager$Request;)J", &[l(r)])
    };
    if go().is_none() {
        crate::sys::act(e, karo_core::Action::OpenUrl(u.into(), None));
    }
    Some(())
}

/// Etkinlik yenilendi ya da kapandı: eski pencere bırakılır, adres kalır.
pub fn forget(e: &Env) {
    e.scope(|| remove_all(e));
}
/// WinKaroid arkadayken sayfa çalışmaz.
pub fn awake(on: bool) {
    on_ui(move |e| {
        if !on {
            leave_full(e);
        }
        if let Some((p, v)) = page() {
            if !on || (p.on && lock(&PLACE).is_some()) {
                e.call(WEB, v, if on { "onResume" } else { "onPause" }, "()V", &[]);
            }
        }
    });
}

// ---- izleyiciler -----------------------------------------------------------------------

/// Herkesçe bilinen reklam, ölçüm ve izleme alan adları; alt adları da kapsar. Liste bu proje için elle yazıldı.
const TRACKERS: &[&str] = &[
    "2mdn.net", "3lift.com", "33across.com", "acuityplatform.com", "ad-delivery.net", "adcolony.com", "adform.net", "adgrx.com", "adjust.com",
    "adjust.io", "admob.com", "adnxs.com", "adobedtm.com", "adroll.com", "ads-twitter.com", "adsafeprotected.com", "adsrvr.org", "adswizz.com",
    "adsymptotic.com", "adtechus.com", "adventori.com", "agkn.com", "amazon-adsystem.com", "amplitude.com", "analytics.google.com",
    "analytics.tiktok.com", "app-measurement.com", "appnexus.com", "appsflyer.com", "atdmt.com",
    "bat.bing.com", "bidswitch.net", "bizible.com", "bluekai.com", "bounceexchange.com", "branch.io", "braze.com", "bugherd.com", "casalemedia.com",
    "chartbeat.com", "chartbeat.net", "clarity.ms", "clickcease.com", "connect.facebook.net", "contextweb.com", "crazyegg.com",
    "criteo.com", "criteo.net", "crwdcntrl.net", "demdex.net", "dotomi.com", "doubleclick.net", "doubleverify.com", "effectivemeasure.net",
    "emxdgt.com", "everesttech.net", "exelator.com", "eyeota.net", "fastclick.net", "flashtalking.com", "flurry.com", "fullstory.com", "gemius.pl",
    "google-analytics.com", "googleadservices.com", "googlesyndication.com", "googletagmanager.com", "googletagservices.com", "gumgum.com", "heap.io",
    "heapanalytics.com", "hotjar.com", "hotjar.io", "hs-analytics.net", "id5-sync.com", "indexww.com", "inmobi.com", "innovid.com", "insightexpressai.com",
    "intentiq.com", "ipredictive.com", "kissmetrics.com", "kochava.com", "krxd.net", "liadm.com", "liftoff.io", "lijit.com", "liveintent.com", "logrocket.com",
    "luckyorange.com", "marketo.net", "mathtag.com", "media.net", "mgid.com", "mixpanel.com", "ml314.com", "moatads.com", "mookie1.com", "mopub.com",
    "mouseflow.com", "mparticle.com", "nr-data.net", "omnitagjs.com", "omtrdc.net", "onaudience.com", "openx.net", "optimizely.com", "outbrain.com",
    "pardot.com", "permutive.com", "pippio.com", "plista.com", "popads.net", "popcash.net", "propellerads.com", "pubmatic.com", "quantcount.com",
    "quantserve.com", "quantummetric.com", "realsrv.com", "revcontent.com", "rfihub.com", "rlcdn.com", "rubiconproject.com", "scorecardresearch.com",
    "segment.com", "segment.io", "semasio.net", "serving-sys.com", "sharethrough.com", "sitescout.com", "skimresources.com", "smaato.net", "smartadserver.com",
    "smartlook.com", "snap.licdn.com", "sonobi.com", "spotxchange.com", "statcounter.com", "stickyadstv.com", "supersonicads.com", "taboola.com", "tapad.com",
    "teads.tv", "tiqcdn.com", "tealiumiq.com", "trafficjunky.net", "tremorhub.com", "tribalfusion.com", "turn.com", "undertone.com", "unrulymedia.com",
    "vungle.com", "w55c.net", "webtrends.com", "yieldlab.net", "yieldmo.com", "zedo.com", "zemanta.com", "mc.yandex.ru", "an.yandex.ru", "adfox.ru",
    "pixel.facebook.com", "ads.linkedin.com", "ct.pinterest.com", "ads.pinterest.com", "tr.snapchat.com", "sc-static.net",
    "ads.tiktok.com", "events.reddit.com", "alb.reddit.com", "analytics.twitter.com", "ads.yahoo.com", "adservice.google.com",
    "admatic.com.tr", "reklamstore.com", "adhood.com", "useinsider.com", "segmentify.com", "relateddigital.com", "visilabs.net", "visilabs.com",
];
fn host(u: &str) -> &str {
    let h = u.split_once("://").map_or("", |x| x.1).split(['/', '?', '#']).next().unwrap_or("");
    let h = h.rsplit_once('@').map_or(h, |x| x.1);
    h.split(':').next().unwrap_or("")
}
fn under(h: &str, d: &str) -> bool {
    h.strip_suffix(d).is_some_and(|x| x.is_empty() || x.ends_with('.'))
}
/// Sitenin kendisine ait adresler engellenmez; yoksa o sitenin sayfası açılmaz.
fn tracker(u: &str, page: &str) -> bool {
    let (h, p) = (host(u).to_ascii_lowercase(), host(page).to_ascii_lowercase());
    TRACKERS.iter().any(|d| under(&h, d) && !under(&p, d))
}

// ---- Java'dan çağrılanlar ----------------------------------------------------------------

fn nav(e: &Env, id: u32, v: Obj) {
    let b = |n| e.bool(WEB, v, n, "()Z", &[]) as u32;
    tell(id, 5, b("canGoBack") | b("canGoForward") << 1, "");
}
fn address(e: &Env, ask: Obj) -> String {
    let go = || {
        let u = e.obj(ASKED, ask, "getUrl", "()Landroid/net/Uri;", &[])?;
        e.string_max(e.obj("android/net/Uri", u, "toString", "()Ljava/lang/String;", &[])?, 8000)
    };
    go().unwrap_or_default()
}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Web_dispatchKeyEvent(env: *mut JNIEnv, this: Obj, ev: Obj) -> u8 {
    const KEY: &str = "android/view/KeyEvent";
    const BACK: i32 = 4;
    let e = Env(env);
    if e.int(KEY, ev, "getKeyCode", "()I", &[]) != Some(BACK) {
        return e.above(WEB, this, "dispatchKeyEvent", "(Landroid/view/KeyEvent;)Z", &[l(ev)]) as u8;
    }
    if e.int(KEY, ev, "getAction", "()I", &[]) == Some(1) && !e.bool(KEY, ev, "isCanceled", "()Z", &[]) && !leave_full(&e) {
        store::render(Msg::Ui(Event::Back));
    }
    1
}

/// Bağlantıya ya da resme basılı tutunca WinKaroid'in kendi menüsü açılır; yazı seçme Android'de kalır.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Web_performLongClick(env: *mut JNIEnv, this: Obj) -> u8 {
    const HIT: &str = "android/webkit/WebView$HitTestResult";
    let e = Env(env);
    let go = || {
        let h = e.obj(WEB, this, "getHitTestResult", "()Landroid/webkit/WebView$HitTestResult;", &[])?;
        let image = match e.int(HIT, h, "getType", "()I", &[])? {
            7 => 0,
            5 | 8 => 1,
            _ => return None,
        };
        let u = e.string_max(e.obj(HIT, h, "getExtra", "()Ljava/lang/String;", &[])?, 4000)?;
        u.starts_with("https://").then(|| tell(who(&e, this).unwrap_or(0), 10, image, &u))
    };
    if go().is_some() {
        return 1;
    }
    e.above(WEB, this, "performLongClick", "()Z", &[]) as u8
}

/// Sayfanın her isteği buradan geçer (web motorunun iş parçacığında).
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_shouldInterceptRequest(env: *mut JNIEnv, _: Obj, v: Obj, ask: Obj) -> Obj {
    let (e, none) = (Env(env), std::ptr::null_mut());
    if !has('t') || e.bool(ASKED, ask, "isForMainFrame", "()Z", &[]) {
        return none;
    }
    let u = address(&e, ask);
    let id = who(&e, v).unwrap_or(0);
    if !tracker(&u, &url(id)) {
        return none;
    }
    let go = || {
        let s = e.new("java/io/ByteArrayInputStream", "([B)V", &[l(e.bytes(&[])?)])?;
        e.new("android/webkit/WebResourceResponse", "(Ljava/lang/String;Ljava/lang/String;Ljava/io/InputStream;)V", &[l(e.str("text/plain")), l(e.str("utf-8")), l(s)])
    };
    let r = go();
    if r.is_some() {
        let n = lock(&TABS).iter_mut().find(|t| t.0 == id).map(|t| {
            t.2 += 1;
            t.2
        });
        if let Some(n) = n {
            tell(id, 4, n, "");
        }
    }
    r.unwrap_or(none)
}

/// "intent:" adresinin içindeki web karşılığı
fn fallback(u: &str) -> Option<String> {
    let s = u.strip_prefix("intent:")?.split("S.browser_fallback_url=").nth(1)?.split(';').next()?;
    let b = s.as_bytes();
    let (mut v, mut k) = (vec![], 0);
    while k < b.len() {
        match (b[k], b.get(k + 1..k + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                v.push(x);
                k += 3;
            }
            (x, _) => {
                v.push(x);
                k += 1;
            }
        }
    }
    String::from_utf8(v).ok().filter(|s| s.starts_with("https://"))
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_shouldOverrideUrlLoading(env: *mut JNIEnv, _: Obj, v: Obj, ask: Obj) -> u8 {
    let e = Env(env);
    let u = address(&e, ask);
    let low = u.to_ascii_lowercase();
    let id = who(&e, v).unwrap_or(0);
    // Kullanıcı dokunmadan başka uygulama açtırılmaz (YouTube'un kendi uygulamasını çağırması gibi).
    let touched = e.bool(ASKED, ask, "hasGesture", "()Z", &[]);
    if let Some(back) = fallback(&u) {
        e.scope(|| load(&e, v, &back, id));
        return 1;
    }
    if ["https:", "about:", "data:", "blob:", "javascript:"].iter().any(|s| low.starts_with(s)) {
        return 0;
    }
    if !e.bool(ASKED, ask, "isForMainFrame", "()Z", &[]) {
        return 1;
    }
    if low.starts_with("http:") {
        let up = format!("https:{}", &u[5..]);
        let now = crate::render::now();
        let again = {
            let mut g = lock(&RAISED);
            let same = g.0 == up && now - g.1 < 6.0;
            *g = (up.clone(), now);
            same
        };
        if again {
            tell(id, 8, 0, "ERR_NOT_ENCRYPTED");
        } else {
            e.scope(|| load(&e, v, &up, id));
        }
    } else if touched {
        tell(id, 6, 0, &u);
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onPageStarted(env: *mut JNIEnv, _: Obj, v: Obj, at: Obj, _: Obj) {
    let e = Env(env);
    let Some(id) = who(&e, v) else { return };
    if is_editor(id) {
        return;
    }
    let u = e.string_max(at, 8000).unwrap_or_default();
    set_url(id, &u);
    if let Some(t) = lock(&TABS).iter_mut().find(|t| t.0 == id) {
        t.2 = 0;
    }
    tell(id, 0, 0, &u);
    tell(id, 4, 0, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onPageFinished(env: *mut JNIEnv, _: Obj, v: Obj, at: Obj) {
    let e = Env(env);
    let Some(id) = who(&e, v) else { return };
    if is_editor(id) {
        e.scope(|| settle(&e));
        return;
    }
    let u = e.string_max(at, 8000).unwrap_or_default();
    set_url(id, &u);
    tell(id, 1, 0, &u);
    nav(&e, id, v);
    e.scope(|| settle(&e));
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onPageCommitVisible(env: *mut JNIEnv, _: Obj, v: Obj, _: Obj) {
    let e = Env(env);
    tell(who(&e, v).unwrap_or(0), 13, (has('n') && !DARK_OK.load(Ordering::Relaxed)) as u32, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_doUpdateVisitedHistory(env: *mut JNIEnv, _: Obj, v: Obj, at: Obj, _: u8) {
    let e = Env(env);
    let Some(id) = who(&e, v) else { return };
    // Sayfa yenilenmeden değişen adres de izlenir.
    if let Some(u) = e.string_max(at, 8000).filter(|u| u.starts_with("https://")) {
        set_url(id, &u);
        tell(id, 15, 0, &u);
    }
    nav(&e, id, v);
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onReceivedError(env: *mut JNIEnv, _: Obj, v: Obj, ask: Obj, err: Obj) {
    let e = Env(env);
    if e.bool(ASKED, ask, "isForMainFrame", "()Z", &[]) {
        let s = e.text("android/webkit/WebResourceError", err, "getDescription", "()Ljava/lang/CharSequence;", &[]);
        tell(who(&e, v).unwrap_or(0), 8, 0, &s.unwrap_or_default());
    }
}
/// Sertifikası geçersiz sayfa açılmaz; kullanıcıya "yine de aç" da sunulmaz.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onReceivedSslError(env: *mut JNIEnv, _: Obj, v: Obj, handler: Obj, err: Obj) {
    let e = Env(env);
    e.call("android/webkit/SslErrorHandler", handler, "cancel", "()V", &[]);
    let u = e.text("android/net/http/SslError", err, "getUrl", "()Ljava/lang/String;", &[]).unwrap_or_default();
    // Sayfanın içindeki bir parçanın hatası bütün sayfayı kapatmaz.
    let id = who(&e, v).unwrap_or(0);
    if host(&u) == host(&url(id)) {
        tell(id, 8, 0, "ERR_CERT_INVALID");
    }
}
/// Web motorunun süreci öldü (ör. bellek azaldı): `true` dönmezse Android WinKaroid'i de kapatır.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onRenderProcessGone(env: *mut JNIEnv, _: Obj, v: Obj, _: Obj) -> u8 {
    if let Some(id) = who(&Env(env), v) {
        on_ui(move |e| {
            leave_full(e);
            remove(e, id);
            tell(id, 8, 0, "ERR_OUT_OF_MEMORY");
        });
    }
    1
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onDownloadStart(env: *mut JNIEnv, _: Obj, url: Obj, _: Obj, how: Obj, mime: Obj, _: i64) {
    let e = Env(env);
    let t = |o| e.string_max(o, 8000).unwrap_or_default();
    let u = t(url);
    *lock(&LOAD) = (u.clone(), t(how), t(mime));
    tell(CUR.load(Ordering::Relaxed), 7, 0, &u);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_WebNews_onFindResultReceived(_: *mut JNIEnv, _: Obj, _: i32, n: i32, _: u8) {
    tell(CUR.load(Ordering::Relaxed), 9, n.max(0) as u32, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onProgressChanged(env: *mut JNIEnv, _: Obj, v: Obj, n: i32) {
    tell(who(&Env(env), v).unwrap_or(0), 2, n.clamp(0, 100) as u32, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onReceivedTitle(env: *mut JNIEnv, _: Obj, v: Obj, t: Obj) {
    let e = Env(env);
    tell(who(&e, v).unwrap_or(0), 3, 0, &e.string_max(t, 200).unwrap_or_default());
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onShowCustomView(env: *mut JNIEnv, _: Obj, v: Obj, back: Obj) {
    let e = Env(env);
    e.scope(|| enter_full(&e, v, back));
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onHideCustomView(env: *mut JNIEnv, _: Obj) {
    let e = Env(env);
    e.scope(|| leave_full(&e));
}
/// Düzenleyiciye sorulan sorunun yanıtı
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_Reply_onReceiveValue(env: *mut JNIEnv, _: Obj, v: Obj) {
    let e = Env(env);
    if let Some(s) = e.string_max(v, 6 << 20).filter(|s| s.len() > 4) {
        store::render(Msg::Ui(Event::Web(WebNews { kind: 18, n: 0, text: s })));
    }
}
/// Kendi sayfalarımız (radyo, not düzenleyici) bize böyle seslenir; sitelerin soruları yanıtsız kapanır.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onJsPrompt(env: *mut JNIEnv, _: Obj, v: Obj, _: Obj, head: Obj, text: Obj, back: Obj) -> u8 {
    let e = Env(env);
    e.call("android/webkit/JsResult", back, "cancel", "()V", &[]);
    let head = e.string_max(head, 40).unwrap_or_default();
    if head == crate::radio::SAYS {
        let s = e.string_max(text, 10).unwrap_or_default();
        e.scope(|| crate::radio::says(&e, v, &s));
    } else if let Some(id) = who(&e, v).filter(|id| is_editor(*id)) {
        // Düzenlenen not uzun olabilir; kısaltılmadan gider.
        let text = e.string_max(text, 3 << 20).unwrap_or_default();
        if id == CUR.load(Ordering::Relaxed) {
            store::render(Msg::Ui(Event::Web(WebNews { kind: 17, n: 0, text: format!("{head}\n{text}") })));
        }
    }
    1
}
/// Site dosya istiyor: Android'in dosya seçicisi açılır, yalnız seçilen dosya siteye gider.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onShowFileChooser(env: *mut JNIEnv, _: Obj, _: Obj, back: Obj, how: Obj) -> u8 {
    let e = Env(env);
    chosen(&e, std::ptr::null_mut());
    let Some(x) = e.obj("android/webkit/WebChromeClient$FileChooserParams", how, "createIntent", "()Landroid/content/Intent;", &[]) else { return 0 };
    *lock(&CHOOSER) = e.global(back) as usize;
    let went = store::with_activity(|a, real| {
        real && e.call("android/app/Activity", a, "startActivityForResult", "(Landroid/content/Intent;I)V", &[l(x), i(PICK_FILE)]).is_some()
    });
    if !went {
        let c = std::mem::take(&mut *lock(&CHOOSER));
        e.drop_global(c as Obj);
    }
    went as u8
}
/// Site simgesi: 32x32'ye küçültülüp uygulamaya verilir.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onReceivedIcon(env: *mut JNIEnv, _: Obj, v: Obj, icon: Obj) {
    let e = Env(env);
    e.scope(|| {
        let argb = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
        let c = e.obj("android/graphics/Bitmap", icon, "copy", "(Landroid/graphics/Bitmap$Config;Z)Landroid/graphics/Bitmap;", &[l(argb), z(false)])?;
        let c = e.call_static("android/graphics/Bitmap", "createScaledBitmap", "(Landroid/graphics/Bitmap;IIZ)Landroid/graphics/Bitmap;", &[l(c), i(32), i(32), z(true)])?;
        let (_, _, rgba) = crate::sys::pixels(&e, c)?;
        tell(who(&e, v)?, 11, 0, &karo_core::mini::b64(&rgba));
        Some(())
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn intent_links() {
        let f = super::fallback;
        assert_eq!(f("intent://x#Intent;scheme=vnd.youtube;S.browser_fallback_url=https%3A%2F%2Fm.youtube.com%2Fwatch%3Fv%3D1;end").as_deref(), Some("https://m.youtube.com/watch?v=1"));
        assert_eq!((f("intent://x#Intent;end"), f("https://a.b"), f("intent:#S.browser_fallback_url=javascript%3Aalert")), (None, None, None));
    }
}
