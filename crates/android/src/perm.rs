//! İzinler: mağaza uygulamaları da WinKaroid'in izinleriyle çalışır; hepsi tek yerden istenir.
use crate::activity::on_ui;
use crate::jni::{i, l, Env, Obj};
use crate::store::{self, context};
use crate::sys::{granted, parse, service, start, INTENT};
use karo_core::app::perm;

const P: &str = "android.permission.";

pub fn overlay(e: &Env) -> bool {
    yes(e, "android/provider/Settings", "canDrawOverlays", "(Landroid/content/Context;)Z", &[l(context())])
}
/// Boolean döndüren durağan yöntem
fn yes(e: &Env, class: &str, name: &str, sig: &str, args: &[jni_sys::jvalue]) -> bool {
    e.static_bool(class, name, sig, args)
}
fn sdk(e: &Env) -> i32 {
    e.static_int("android/os/Build$VERSION", "SDK_INT").unwrap_or(26)
}
/// Verilmiş olanlar (perm::* bitleri)
pub fn state(e: &Env) -> u32 {
    let v = sdk(e);
    let has = |n: &str| granted(e, &format!("{P}{n}"));
    let mut b = 0;
    let note = service(e, "notification").is_some_and(|m| e.bool("android/app/NotificationManager", m, "areNotificationsEnabled", "()Z", &[]));
    for (bit, on) in [
        (perm::NOTIFY, note && (v < 33 || has("POST_NOTIFICATIONS"))),
        (perm::OVERLAY, overlay(e)),
        (perm::EXACT, v < 31 || service(e, "alarm").is_some_and(|m| e.bool("android/app/AlarmManager", m, "canScheduleExactAlarms", "()Z", &[]))),
        (perm::PLACE, has("ACCESS_COARSE_LOCATION")),
        (perm::PHOTOS, has("READ_MEDIA_IMAGES") || has("READ_EXTERNAL_STORAGE") || has("READ_MEDIA_VISUAL_USER_SELECTED")),
        (perm::CALENDAR, has("READ_CALENDAR")),
        (perm::AWAKE, service(e, "power").is_some_and(|m| e.bool("android/os/PowerManager", m, "isIgnoringBatteryOptimizations", "(Ljava/lang/String;)Z", &[l(e.str(crate::alarm::PKG))]))),
        (perm::FULL, v < 34 || service(e, "notification").is_some_and(|m| e.bool("android/app/NotificationManager", m, "canUseFullScreenIntent", "()Z", &[]))),
        (perm::SECURE, crate::guard::secure(e)),
        (perm::KEYS, crate::over::on()),
        (perm::SWIPES, crate::over::swipes(e)),
    ] {
        if on {
            b |= bit;
        }
    }
    b
}
/// Android'in izin pencerelerini art arda açar; verilmiş olanı ve tanımadığını kendisi atlar.
fn dialog(e: &Env, bits: u32) -> bool {
    let v = sdk(e);
    let mut n: Vec<&str> = vec![];
    if bits & perm::NOTIFY != 0 && v >= 33 {
        n.push("android.permission.POST_NOTIFICATIONS");
    }
    if bits & perm::PLACE != 0 {
        n.push("android.permission.ACCESS_COARSE_LOCATION");
    }
    if bits & perm::PHOTOS != 0 {
        n.extend(if v >= 33 { &["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO"][..] } else { &["android.permission.READ_EXTERNAL_STORAGE"][..] });
    }
    if bits & perm::CALENDAR != 0 {
        n.push("android.permission.READ_CALENDAR");
    }
    if n.is_empty() {
        return false;
    }
    // Kullanıcı "bir daha sorma" dediyse pencere çıkmaz; o zaman uygulama bilgisi açılır.
    let blocked = store::read("sorulan").unwrap_or_default();
    let asked = n.iter().all(|p| blocked.contains(p));
    let Some(list) = e.strings(&n) else { return false };
    let went = store::with_activity(|a, real| {
        if !real {
            return false;
        }
        const A: &str = "android/app/Activity";
        if asked && !n.iter().any(|p| e.bool(A, a, "shouldShowRequestPermissionRationale", "(Ljava/lang/String;)Z", &[l(e.str(p))])) {
            return false;
        }
        e.call(A, a, "requestPermissions", "([Ljava/lang/String;I)V", &[l(list), i(1)]).is_some()
    });
    if went {
        let mut s = blocked;
        for p in n {
            if !s.contains(p) {
                s += p;
                s += "\n";
            }
        }
        store::write("sorulan", s.as_bytes());
    }
    went
}
pub fn page(e: &Env, action: &str, own: bool) -> bool {
    let go = || {
        let x = match own {
            true => e.new(INTENT, "(Ljava/lang/String;Landroid/net/Uri;)V", &[l(e.str(action)), l(parse(e, &format!("package:{}", crate::alarm::PKG))?)])?,
            false => e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(action))])?,
        };
        e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str("android.provider.extra.APP_PACKAGE")), l(e.str(crate::alarm::PKG))]);
        start(e, x).then_some(())
    };
    go().is_some()
}
/// Verilen izinleri ister: önce pencereyle sorulabilenler, yoksa ilk eksik olanın ayar sayfası
pub fn ask(bits: u32) {
    on_ui(move |e| {
        let bits = bits & !state(e);
        const S: &str = "android.settings.";
        if bits == 0 {
            return store::work(crate::sys::Task::Status);
        }
        if dialog(e, bits) {
            return;
        }
        let info = || page(e, "android.settings.APPLICATION_DETAILS_SETTINGS", true);
        let _ = match bits & bits.wrapping_neg() {
            perm::NOTIFY => page(e, &format!("{S}APP_NOTIFICATION_SETTINGS"), false) || info(),
            perm::OVERLAY => page(e, &format!("{S}action.MANAGE_OVERLAY_PERMISSION"), true) || info(),
            perm::EXACT => page(e, &format!("{S}REQUEST_SCHEDULE_EXACT_ALARM"), true) || info(),
            perm::FULL => page(e, &format!("{S}MANAGE_APP_USE_FULL_SCREEN_INTENT"), true) || info(),
            perm::AWAKE => page(e, &format!("{S}REQUEST_IGNORE_BATTERY_OPTIMIZATIONS"), true) || page(e, &format!("{S}IGNORE_BATTERY_OPTIMIZATION_SETTINGS"), false),
            _ => info(),
        };
    });
}

// ---- konum ve ülke ------------------------------------------------------------------------

const LOC: &str = "android/location/Location";
const LM: &str = "android/location/LocationManager";
pub const PLACE: &str = "com.rumer.winkaroid.PLACE";

/// Son bilinen konum; eskiyse yenisi de istenir. Yaklaşık konum kullanılır, sürekli izlenmez.
pub fn locate(e: &Env) -> Option<()> {
    use karo_core::Event;
    let fail = |n| store::render(crate::render::Msg::Ui(Event::Place(Err(n))));
    if !granted(e, "android.permission.ACCESS_COARSE_LOCATION") {
        fail(0);
        return None;
    }
    let m = service(e, "location")?;
    let list = e.obj(LM, m, "getProviders", "(Z)Ljava/util/List;", &[crate::jni::z(true)])?;
    let mut names = vec![];
    crate::sys::each(e, list, |x| {
        names.push(e.string(x)?);
        Some(())
    });
    let mut best: Option<(i64, Obj)> = None;
    for n in &names {
        if let Some(x) = e.obj(LM, m, "getLastKnownLocation", "(Ljava/lang/String;)Landroid/location/Location;", &[l(e.str(n))]) {
            let t = e.long(LOC, x, "getTime", "()J", &[]).unwrap_or(0);
            if best.is_none_or(|b| t > b.0) {
                best = Some((t, x));
            }
        }
    }
    let age = best.map_or(i64::MAX, |b| crate::alarm::now_ms() - b.0);
    if let Some((_, x)) = best {
        found(e, x);
    }
    if age > 30 * 60_000 {
        let Some(p) = ["fused", "network", "gps"].iter().find(|p| names.iter().any(|n| n == *p)) else {
            if best.is_none() {
                fail(1);
            }
            return None;
        };
        // Sonucu Android içine yazar; bu yüzden değiştirilebilir olmalıdır. Yalnız kendi alıcımıza gider.
        const MUTABLE: i32 = 0x0200_0000;
        let to = crate::alarm::later(e, PLACE, MUTABLE)?;
        e.call(LM, m, "requestSingleUpdate", "(Ljava/lang/String;Landroid/app/PendingIntent;)V", &[l(e.str(p)), l(to)])?;
    }
    Some(())
}
pub fn located(e: &Env, intent: Obj) {
    let x = e.obj(INTENT, intent, "getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;", &[l(e.str("location"))]);
    if let Some(x) = x {
        let at = |n| e.double(LOC, x, n, "()D", &[]).unwrap_or(0.0);
        store::work(crate::sys::Task::Place((at("getLatitude") * 1e4) as i64, (at("getLongitude") * 1e4) as i64));
    }
}
fn found(e: &Env, x: Obj) {
    let at = |n| e.double(LOC, x, n, "()D", &[]).unwrap_or(0.0);
    name(e, at("getLatitude"), at("getLongitude"));
}
/// Konumun adı telefonun kendi adres çözücüsünden; yoksa adsız gider. (iş parçacığında)
pub fn name(e: &Env, lat: f64, lon: f64) {
    // Yaklaşık bir kilometreye yuvarlanır.
    let (lat, lon) = ((lat * 100.0).round() / 100.0, (lon * 100.0).round() / 100.0);
    const G: &str = "android/location/Geocoder";
    const A: &str = "android/location/Address";
    let go = || {
        let g = e.new(G, "(Landroid/content/Context;)V", &[l(context())])?;
        let v = e.obj(G, g, "getFromLocation", "(DDI)Ljava/util/List;", &[crate::jni::d(lat), crate::jni::d(lon), i(1)])?;
        let mut n = None;
        crate::sys::each(e, v, |a| {
            n = ["getLocality", "getSubAdminArea", "getAdminArea"].iter().find_map(|k| e.text(A, a, k, "()Ljava/lang/String;", &[]).filter(|s| !s.is_empty()));
            Some(())
        });
        n
    };
    let n = go().unwrap_or_default();
    store::render(crate::render::Msg::Ui(karo_core::Event::Place(Ok((n, lat, lon)))));
}
/// Bulunulan ülkenin iki harfli kodu: şebeke, SIM kart, telefonun bölge ayarı
pub fn country(e: &Env) -> Option<String> {
    const T: &str = "android/telephony/TelephonyManager";
    let t = service(e, "phone");
    let ask = |n: &str| t.and_then(|t| e.text(T, t, n, "()Ljava/lang/String;", &[])).filter(|s| s.len() == 2);
    ask("getNetworkCountryIso").or_else(|| ask("getSimCountryIso")).or_else(|| {
        let x = e.call_static("java/util/Locale", "getDefault", "()Ljava/util/Locale;", &[])?;
        e.text("java/util/Locale", x, "getCountry", "()Ljava/lang/String;", &[]).filter(|s| s.len() == 2)
    })
    .map(|s| s.to_uppercase())
}
