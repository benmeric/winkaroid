//! Mağazadaki tarayıcının web sayfası. Sayfayı Android'in kendi web motoru çizer; WinKaroid'in yüzeyine
//! görünüm eklenemediğinden sayfa, etkinliğe bağlı ayrı bir pencerede durur. Çubuklar, adres, ayarlar,
//! izleyici listesi ve silme Rust tarafındadır.
use crate::activity::on_ui;
use crate::jni::{i, l, z, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store::{self, context, lock};
use crate::sys::{parse, service};
use jni_sys::{jvalue, JNIEnv};
use karo_core::mini::{WebCmd, WebNews};
use karo_core::Event;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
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
    view: usize,
    params: usize,
    wm: usize,
    /// Pencereye eklendi mi
    on: bool,
}
static PAGE: Mutex<Option<Page>> = Mutex::new(None);
/// İstenen yer; gizliyse `None`
static PLACE: Mutex<Option<[i32; 4]>> = Mutex::new(None);
/// Açık sayfanın adresi (başka iş parçacığından da okunur)
static URL: Mutex<String> = Mutex::new(String::new());
static OPTIONS: Mutex<String> = Mutex::new(String::new());
static AGENT: Mutex<String> = Mutex::new(String::new());
/// Son indirme: (adres, başlık bilgisi, tür)
static LOAD: Mutex<(String, String, String)> = Mutex::new((String::new(), String::new(), String::new()));
/// Şifreliye çevrilen son adres ve zamanı: sunucu geri çevirirse sonsuza dek dönülmez
static RAISED: Mutex<(String, f64)> = Mutex::new((String::new(), 0.0));
static BLOCKED: AtomicU32 = AtomicU32::new(0);
static FIXES: AtomicI32 = AtomicI32::new(0);

fn tell(kind: u32, n: u32, text: &str) {
    store::render(Msg::Ui(Event::Web(WebNews { kind, n, text: text.chars().take(4000).collect() })));
}
fn has(c: char) -> bool {
    lock(&OPTIONS).contains(c)
}
fn page() -> Option<(Page, Obj)> {
    let p = (*lock(&PAGE))?;
    Some((p, p.view as Obj))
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
            let v = ensure(e)?;
            FIXES.store(0, Ordering::Relaxed);
            load(e, v, &u)?;
            place(e)
        }
        WebCmd::Place(p) => {
            *lock(&PLACE) = p;
            place(e)
        }
        WebCmd::Options(s) => {
            *lock(&OPTIONS) = s;
            page().map_or(Some(()), |(_, v)| options(e, v))
        }
        WebCmd::Erase => erase(e),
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

/// Görünümü gerektiğinde kurar.
fn ensure(e: &Env) -> Option<Obj> {
    if let Some((_, v)) = page() {
        return Some(v);
    }
    let (v, wm) = store::with_activity(|a, real| {
        if !real {
            return None;
        }
        let v = e.own(a, "com.rumer.winkaroid.Web", "(Landroid/content/Context;)V", &[l(a)])?;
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
    *lock(&PAGE) = Some(Page { view: e.global(v) as usize, params: e.global(p) as usize, wm: e.global(wm) as usize, on: false });
    Some(v)
}

fn options(e: &Env, v: Obj) -> Option<()> {
    let s = e.obj(WEB, v, "getSettings", "()Landroid/webkit/WebSettings;", &[])?;
    e.call(SET, s, "setJavaScriptEnabled", "(Z)V", &[z(has('j'))]);
    let zoom = if has('1') { 85 } else if has('3') { 125 } else { 100 };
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

fn load(e: &Env, v: Obj, u: &str) -> Option<()> {
    *lock(&URL) = u.into();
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
        let u = lock(&URL).clone();
        if u.is_empty() {
            return Some(());
        }
        let v = ensure(e)?;
        load(e, v, &u)?;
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
    if let Some(p) = lock(&PAGE).as_mut() {
        p.on = true;
    }
    e.call(VIEW, v, "requestFocus", "()Z", &[]);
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
fn remove(e: &Env) {
    let Some(p) = lock(&PAGE).take() else { return };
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
    remove(e);
    if let Some(c) = e.call_static(COOKIES, "getInstance", "()Landroid/webkit/CookieManager;", &[]) {
        e.call(COOKIES, c, "removeAllCookies", "(Landroid/webkit/ValueCallback;)V", &[l(std::ptr::null_mut())]);
        e.call(COOKIES, c, "flush", "()V", &[]);
    }
    if let Some(s) = e.call_static("android/webkit/WebStorage", "getInstance", "()Landroid/webkit/WebStorage;", &[]) {
        e.call("android/webkit/WebStorage", s, "deleteAllData", "()V", &[]);
    }
    lock(&URL).clear();
    *lock(&PLACE) = None;
    *lock(&LOAD) = Default::default();
    *lock(&RAISED) = Default::default();
    BLOCKED.store(0, Ordering::Relaxed);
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
    e.scope(|| remove(e));
}
/// WinKaroid arkadayken sayfa çalışmaz.
pub fn awake(on: bool) {
    on_ui(move |e| {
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

fn nav(e: &Env, v: Obj) {
    let b = |n| e.bool(WEB, v, n, "()Z", &[]) as u32;
    tell(5, b("canGoBack") | b("canGoForward") << 1, "");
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
    if e.int(KEY, ev, "getAction", "()I", &[]) == Some(1) && !e.bool(KEY, ev, "isCanceled", "()Z", &[]) {
        store::render(Msg::Ui(Event::Back));
    }
    1
}

/// Sayfanın her isteği buradan geçer (web motorunun iş parçacığında).
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_shouldInterceptRequest(env: *mut JNIEnv, _: Obj, _: Obj, ask: Obj) -> Obj {
    let (e, none) = (Env(env), std::ptr::null_mut());
    if !has('t') || e.bool(ASKED, ask, "isForMainFrame", "()Z", &[]) {
        return none;
    }
    let u = address(&e, ask);
    let page = lock(&URL).clone();
    if !tracker(&u, &page) {
        return none;
    }
    let go = || {
        let s = e.new("java/io/ByteArrayInputStream", "([B)V", &[l(e.bytes(&[])?)])?;
        e.new("android/webkit/WebResourceResponse", "(Ljava/lang/String;Ljava/lang/String;Ljava/io/InputStream;)V", &[l(e.str("text/plain")), l(e.str("utf-8")), l(s)])
    };
    let r = go();
    if r.is_some() {
        tell(4, BLOCKED.fetch_add(1, Ordering::Relaxed) + 1, "");
    }
    r.unwrap_or(none)
}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_shouldOverrideUrlLoading(env: *mut JNIEnv, _: Obj, v: Obj, ask: Obj) -> u8 {
    let e = Env(env);
    let u = address(&e, ask);
    let low = u.to_ascii_lowercase();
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
            tell(8, 0, "ERR_NOT_ENCRYPTED");
        } else {
            e.scope(|| load(&e, v, &up));
        }
    } else {
        tell(6, 0, &u);
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onPageStarted(env: *mut JNIEnv, _: Obj, _: Obj, url: Obj, _: Obj) {
    let u = Env(env).string_max(url, 8000).unwrap_or_default();
    *lock(&URL) = u.clone();
    BLOCKED.store(0, Ordering::Relaxed);
    tell(0, 0, &u);
    tell(4, 0, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onPageFinished(env: *mut JNIEnv, _: Obj, v: Obj, url: Obj) {
    let e = Env(env);
    tell(1, 0, &e.string_max(url, 8000).unwrap_or_default());
    nav(&e, v);
    e.scope(|| settle(&e));
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_doUpdateVisitedHistory(env: *mut JNIEnv, _: Obj, v: Obj, _: Obj, _: u8) {
    nav(&Env(env), v);
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onReceivedError(env: *mut JNIEnv, _: Obj, _: Obj, ask: Obj, err: Obj) {
    let e = Env(env);
    if e.bool(ASKED, ask, "isForMainFrame", "()Z", &[]) {
        let s = e.text("android/webkit/WebResourceError", err, "getDescription", "()Ljava/lang/CharSequence;", &[]);
        tell(8, 0, &s.unwrap_or_default());
    }
}
/// Sertifikası geçersiz sayfa açılmaz; kullanıcıya "yine de aç" da sunulmaz.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onReceivedSslError(env: *mut JNIEnv, _: Obj, _: Obj, handler: Obj, err: Obj) {
    let e = Env(env);
    e.call("android/webkit/SslErrorHandler", handler, "cancel", "()V", &[]);
    let u = e.text("android/net/http/SslError", err, "getUrl", "()Ljava/lang/String;", &[]).unwrap_or_default();
    // Sayfanın içindeki bir parçanın hatası bütün sayfayı kapatmaz.
    if host(&u) == host(&lock(&URL).clone()) {
        tell(8, 0, "ERR_CERT_INVALID");
    }
}
/// Web motorunun süreci öldü (ör. bellek azaldı): `true` dönmezse Android WinKaroid'i de kapatır.
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onRenderProcessGone(_: *mut JNIEnv, _: Obj, _: Obj, _: Obj) -> u8 {
    on_ui(|e| {
        remove(e);
        tell(8, 0, "ERR_OUT_OF_MEMORY");
    });
    1
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebNews_onDownloadStart(env: *mut JNIEnv, _: Obj, url: Obj, _: Obj, how: Obj, mime: Obj, _: i64) {
    let e = Env(env);
    let t = |o| e.string_max(o, 8000).unwrap_or_default();
    let u = t(url);
    *lock(&LOAD) = (u.clone(), t(how), t(mime));
    tell(7, 0, &u);
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_WebNews_onFindResultReceived(_: *mut JNIEnv, _: Obj, _: i32, n: i32, _: u8) {
    tell(9, n.max(0) as u32, "");
}
#[no_mangle]
pub extern "system" fn Java_com_rumer_winkaroid_WebChrome_onProgressChanged(_: *mut JNIEnv, _: Obj, _: Obj, n: i32) {
    tell(2, n.clamp(0, 100) as u32, "");
}
#[no_mangle]
pub unsafe extern "system" fn Java_com_rumer_winkaroid_WebChrome_onReceivedTitle(env: *mut JNIEnv, _: Obj, _: Obj, t: Obj) {
    tell(3, 0, &Env(env).string_max(t, 200).unwrap_or_default());
}
