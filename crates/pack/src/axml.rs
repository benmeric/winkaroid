//! İkili AndroidManifest.xml ve en küçük resources.arsc (yalnızca uygulama simgesi).
#[derive(Clone)]
enum Val {
    S(&'static str),
    Own(String),
    Int(u32),
    Hex(u32),
    Bool(bool),
    Ref(u32),
}
use Val::*;

struct El {
    name: &'static str,
    attrs: Vec<(&'static str, Val)>,
    kids: Vec<El>,
}
fn el(name: &'static str, attrs: Vec<(&'static str, Val)>, kids: Vec<El>) -> El {
    El { name, attrs, kids }
}

const NS: &str = "http://schemas.android.com/apk/res/android";
/// Çerçevenin öznitelik kimlikleri (public.xml).
const IDS: [(&str, u32); 36] = [
    ("theme", 0x01010000), ("label", 0x01010001), ("icon", 0x01010002), ("name", 0x01010003), ("permission", 0x01010006),
    ("hasCode", 0x0101000c), ("exported", 0x01010010), ("clearTaskOnLaunch", 0x01010015), ("stateNotNeeded", 0x01010016), ("excludeFromRecents", 0x01010017),
    ("launchMode", 0x0101001d), ("screenOrientation", 0x0101001e), ("configChanges", 0x0101001f), ("value", 0x01010024),
    ("minSdkVersion", 0x0101020c), ("versionCode", 0x0101021b), ("versionName", 0x0101021c), ("targetSdkVersion", 0x01010270),
    ("allowBackup", 0x01010280), ("glEsVersion", 0x01010281), ("required", 0x0101028e), ("drawable", 0x01010199), ("hardwareAccelerated", 0x010102d3),
    ("resizeableActivity", 0x010104f6), ("compileSdkVersion", 0x01010572), ("usesCleartextTraffic", 0x010104ec), ("taskAffinity", 0x01010012), ("foregroundServiceType", 0x01010599),
    ("description", 0x01010020), ("resource", 0x01010025), ("showWhenLocked", 0x01010569), ("accessibilityEventTypes", 0x01010380), ("accessibilityFeedbackType", 0x01010382), ("notificationTimeout", 0x01010383),
    ("accessibilityFlags", 0x01010384), ("canRetrieveWindowContent", 0x01010385),
];

fn chunk(kind: u16, head: &[u8], body: &[u8]) -> Vec<u8> {
    let mut v = kind.to_le_bytes().to_vec();
    v.extend(((8 + head.len()) as u16).to_le_bytes());
    v.extend(((8 + head.len() + body.len()) as u32).to_le_bytes());
    v.extend(head);
    v.extend(body);
    v
}
fn words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn pool(s: &[String]) -> Vec<u8> {
    let (mut off, mut data) = (vec![], vec![]);
    for x in s {
        off.push(data.len() as u32);
        let u: Vec<u16> = x.encode_utf16().collect();
        data.extend((u.len() as u16).to_le_bytes());
        data.extend(u.iter().flat_map(|c| c.to_le_bytes()));
        data.extend([0, 0]);
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let start = 28 + 4 * s.len() as u32;
    chunk(1, &words(&[s.len() as u32, 0, 0, start, 0]), &[words(&off), data].concat())
}

struct Enc {
    strings: Vec<String>,
}
impl Enc {
    fn s(&mut self, x: &str) -> u32 {
        // Öznitelik adları tablonun başında, kimlik tablosuyla aynı sırada durur; diğerleri sonra gelir.
        if let Some(i) = self.strings[IDS.len()..].iter().position(|y| y == x) {
            return (i + IDS.len()) as u32;
        }
        self.strings.push(x.into());
        self.strings.len() as u32 - 1
    }
    fn walk(&mut self, e: &El, out: &mut Vec<u8>) {
        const NO: u32 = u32::MAX;
        let ns = self.s(NS);
        let name = self.s(e.name);
        let mut attrs = e.attrs.clone();
        let id = |n: &str| IDS.iter().find(|x| x.0 == n).map_or(NO, |x| x.1);
        attrs.sort_by_key(|a| id(a.0));
        let mut body = words(&[NO, name]);
        for h in [20u16, 20, attrs.len() as u16, 0, 0, 0] {
            body.extend(h.to_le_bytes());
        }
        for (n, v) in &attrs {
            let (ns, key) = match IDS.iter().position(|x| x.0 == *n) {
                Some(i) => (ns, i as u32),
                None => (NO, self.s(n)),
            };
            let (raw, kind, data) = match v {
                S(x) => { let i = self.s(x); (i, 3, i) }
                Own(x) => { let i = self.s(x); (i, 3, i) }
                Int(x) => (NO, 0x10, *x),
                Hex(x) => (NO, 0x11, *x),
                Bool(x) => (NO, 0x12, if *x { NO } else { 0 }),
                Ref(x) => (NO, 1, *x),
            };
            body.extend(words(&[ns, key, raw, 8 | kind << 24, data]));
        }
        out.extend(chunk(0x102, &words(&[1, NO]), &body));
        for k in &e.kids {
            self.walk(k, out);
        }
        out.extend(chunk(0x103, &words(&[1, NO]), &words(&[NO, name])));
    }
}

fn encode(root: &El) -> Vec<u8> {
    let mut e = Enc { strings: IDS.iter().map(|x| x.0.to_string()).collect() };
    let (prefix, uri) = (e.s("android"), e.s(NS));
    let mut nodes = chunk(0x100, &words(&[1, u32::MAX]), &words(&[prefix, uri]));
    e.walk(root, &mut nodes);
    nodes.extend(chunk(0x101, &words(&[1, u32::MAX]), &words(&[prefix, uri])));
    let ids = chunk(0x180, &[], &words(&IDS.map(|x| x.1)));
    chunk(3, &[], &[pool(&e.strings), ids, nodes].concat())
}

/// `sade`: bildirim dinleyicisi ve çalışma anı izinleri olmayan sürüm.
pub fn manifest(version: &str, sade: bool) -> Vec<u8> {
    let n: Vec<u32> = version.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let code = n[0] * 10_000 + n[1] * 100 + n[2];
    let perm = |p| el("uses-permission", vec![("name", S(p))], vec![]);
    let action = |a| el("action", vec![("name", S(a))], vec![]);
    let cat = |c| el("category", vec![("name", S(c))], vec![]);
    let main = "android.intent.action.MAIN";
    let activity = el(
        "activity",
        vec![
            ("name", S("com.rumer.winkaroid.Main")),
            ("label", S("WinKaroid")),
            ("exported", Bool(true)),
            ("theme", Ref(STYLE)),
            ("launchMode", Int(2)),      // singleTask
            ("clearTaskOnLaunch", Bool(true)),
            ("stateNotNeeded", Bool(true)),
            ("excludeFromRecents", Bool(true)), // ana ekran, açık uygulamalar arasında durmaz
            ("screenOrientation", Int(1)),
            ("configChanges", Hex(0x4000_3fff)),
            ("resizeableActivity", Bool(false)),
        ],
        vec![
            el("meta-data", vec![("name", S("android.app.lib_name")), ("value", S("karo"))], vec![]),
            el("intent-filter", vec![], vec![action(main), cat("android.intent.category.HOME"), cat("android.intent.category.DEFAULT")]),
            el("intent-filter", vec![], vec![action(main), cat("android.intent.category.LAUNCHER")]),
        ],
    );
    // Kilit ekranı kendi görevinde durur: kapanınca altında hangi uygulama varsa o görünür.
    let guard = el(
        "activity",
        vec![
            ("name", S("com.rumer.winkaroid.Lock")), ("label", S("WinKaroid")), ("exported", Bool(false)), ("theme", Ref(STYLE + 1)), ("showWhenLocked", Bool(true)), ("launchMode", Int(3)), ("taskAffinity", S("com.rumer.winkaroid.lock")),
            ("excludeFromRecents", Bool(true)), ("stateNotNeeded", Bool(true)), ("screenOrientation", Int(1)), ("configChanges", Hex(0x4000_3fff)), ("resizeableActivity", Bool(false)),
        ],
        vec![el("meta-data", vec![("name", S("android.app.lib_name")), ("value", S("karo"))], vec![])],
    );
    let listener = el(
        "service",
        vec![
            ("name", S("com.rumer.winkaroid.Listener")),
            ("label", S("WinKaroid canlı kutucuklar")),
            ("permission", S("android.permission.BIND_NOTIFICATION_LISTENER_SERVICE")),
            ("exported", Bool(true)),
        ],
        vec![el("intent-filter", vec![], vec![action("android.service.notification.NotificationListenerService")])],
    );
    // Yalnız "bütün uygulamalarda kullan" denince açılan hizmet: çubukları başka uygulamaların üstüne koyar, tuşları Android'e iletir.
    let keys = el(
        "service",
        vec![("name", S("com.rumer.winkaroid.Keys")), ("label", S("WinKaroid")), ("permission", S("android.permission.BIND_ACCESSIBILITY_SERVICE")), ("exported", Bool(true))],
        vec![
            el("intent-filter", vec![], vec![action("android.accessibilityservice.AccessibilityService")]),
            el("meta-data", vec![("name", S("android.accessibilityservice")), ("resource", Ref(0x7f03_0000))], vec![]),
        ],
    );
    // Alarm ve radyo: sistemin yayınları dışında yalnız WinKaroid'in kendisi çağırabilir.
    let work = el("service", vec![("name", S("com.rumer.winkaroid.Work")), ("exported", Bool(false)), ("foregroundServiceType", Hex(2))], vec![]);
    let wake = el(
        "receiver",
        vec![("name", S("com.rumer.winkaroid.Receiver")), ("exported", Bool(false))],
        vec![el("intent-filter", vec![], [
            "android.intent.action.BOOT_COMPLETED", "android.intent.action.MY_PACKAGE_REPLACED", "android.intent.action.TIME_SET", "android.intent.action.TIMEZONE_CHANGED",
            "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED",
        ].into_iter().map(action).collect())],
    );
    let app = el(
        "application",
        vec![
            ("label", S("WinKaroid")),
            ("icon", Ref(0x7f01_0000)),
            ("hasCode", Bool(true)),
            ("allowBackup", Bool(false)),
            ("hardwareAccelerated", Bool(true)),
            // Radyo yayınlarının yarıya yakını şifresizdir. Tarayıcı şifresiz sayfa açmaz, diğer istekler hep https'tir.
            ("usesCleartextTraffic", Bool(true)),
        ],
        {
            // Web motoru Google'a kullanım istatistiği göndermesin.
            let quiet = el("meta-data", vec![("name", S("android.webkit.WebView.MetricsOptOut")), ("value", Bool(true))], vec![]);
            if sade { vec![quiet, activity, guard, keys, work, wake] } else { vec![quiet, activity, guard, listener, keys, work, wake] }
        },
    );
    encode(&el(
        "manifest",
        vec![
            ("versionCode", Int(code)),
            ("versionName", Own(version.into())),
            ("compileSdkVersion", Int(34)),
            ("package", S("com.rumer.winkaroid")),
        ],
        {
            let see = |c| el("intent", vec![], vec![action(main), cat(c)]);
            let mut v = vec![
                el("uses-sdk", vec![("minSdkVersion", Int(26)), ("targetSdkVersion", Int(34))], vec![]),
                el("uses-feature", vec![("glEsVersion", Hex(0x0003_0000)), ("required", Bool(true))], vec![]),
                // Android 11+: uygulama listesini görebilmek için gereken bildirim.
                el("queries", vec![], vec![
                    see("android.intent.category.LAUNCHER"), see("android.intent.category.HOME"),
                    el("intent", vec![], vec![action("android.appwidget.action.APPWIDGET_UPDATE")]),
                ]),
                perm("android.permission.INTERNET"),
                perm("android.permission.ACCESS_NETWORK_STATE"),
                // Yalnız mağazadaki Fotoğraflar uygulaması açılınca sorulur.
                perm("android.permission.READ_MEDIA_IMAGES"),
                perm("android.permission.READ_MEDIA_VIDEO"),
                perm("android.permission.READ_MEDIA_VISUAL_USER_SELECTED"),
                perm("android.permission.READ_EXTERNAL_STORAGE"),
                perm("android.permission.VIBRATE"),
                // Radyo ve alarm: ekran kapalıyken çalışmak, vaktinde çalmak, telefon açılınca yeniden kurulmak
                perm("android.permission.WAKE_LOCK"),
                perm("android.permission.FOREGROUND_SERVICE"),
                perm("android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK"),
                perm("android.permission.POST_NOTIFICATIONS"),
                perm("android.permission.SCHEDULE_EXACT_ALARM"),
                perm("android.permission.USE_EXACT_ALARM"),
                perm("android.permission.USE_FULL_SCREEN_INTENT"),
                perm("android.permission.RECEIVE_BOOT_COMPLETED"),
                perm("android.permission.SYSTEM_ALERT_WINDOW"),
                // Şifresiz (kaydırmalı) Android kilidini kapatmak; PIN varsa Android bunu yok sayar
                perm("android.permission.DISABLE_KEYGUARD"),
                perm("android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS"),
                perm("com.android.alarm.permission.SET_ALARM"),
                // Hava ve radyo listesi için yaklaşık konum; yalnız izin verilirse
                perm("android.permission.ACCESS_COARSE_LOCATION"),
                perm("android.permission.ACCESS_WIFI_STATE"),
                perm("android.permission.EXPAND_STATUS_BAR"),
                perm("android.permission.REQUEST_DELETE_PACKAGES"),
                perm("android.permission.BIND_APPWIDGET"),
                // Hakkında sayfasındaki "güncelle" düğmesi
                perm("android.permission.REQUEST_INSTALL_PACKAGES"),
            ];
            if !sade {
                v.push(perm("android.permission.READ_CALENDAR"));
            }
            v.push(app);
            v
        },
    ))
}

/// Uyarlanabilir simge: zemin, şekil ve Android 13 temalı simge için tek renk şekil
pub fn icon() -> Vec<u8> {
    let part = |n, id| el(n, vec![("drawable", Ref(id))], vec![]);
    encode(&el("adaptive-icon", vec![], vec![part("background", 0x7f02_0000), part("foreground", 0x7f02_0001), part("monochrome", 0x7f02_0002)]))
}

/// Çubuk hizmetinin tanımı. Ekrandaki yazıları okuma yetkisi istenmez.
pub fn keys() -> Vec<u8> {
    encode(&el("accessibility-service", vec![
        ("description", S("WinKaroid'in üst ve alt çubuğunu bütün uygulamalarda gösterir; geri, ana ekran ve son uygulamalar tuşlarını çalıştırır. Ekrandaki yazıları okumaz.\n\nShows WinKaroid's top and bottom bars in every app and runs the back, home and recents keys. It does not read what is on the screen.")),
        ("accessibilityEventTypes", Hex(0x20)), ("accessibilityFeedbackType", Hex(0x10)), ("notificationTimeout", Int(200)), ("accessibilityFlags", Hex(0)), ("canRetrieveWindowContent", Bool(false)),
    ], vec![]))
}

/// Temalar: Android 12'nin simgeli açılış ekranı hiçbir pencerede çıkmaz.
pub const STYLE: u32 = 0x7f04_0000;
type Style = (&'static str, &'static [(u32, u8, u32)]);
const STYLES: [Style; 2] = [
    ("ana", &[(0x0101_0054, 1, 0x0106_000c), (0x0101_0222, 0x12, u32::MAX)]),
    // Kilit penceresi ayrıca hareketsiz açılıp kapanır.
    ("kilit", &[(0x0101_0054, 1, 0x0106_000c), (0x0101_00ae, 1, 0), (0x0101_0222, 0x12, u32::MAX)]),
];

/// (tür, [(ad, dosya)], ekran yoğunluğu)
pub type Kind<'a> = (&'a str, &'a [(&'a str, &'a str)], u16);

pub fn resources(package: &str, kinds: &[Kind]) -> Vec<u8> {
    let names: Vec<String> = kinds.iter().map(|k| k.0.to_string()).chain(["style".to_string()]).collect();
    let keys: Vec<String> = kinds.iter().flat_map(|k| k.1.iter().map(|x| x.0.to_string())).chain(STYLES.iter().map(|s| s.0.to_string())).collect();
    let files: Vec<String> = kinds.iter().flat_map(|k| k.1.iter().map(|x| x.1.to_string())).collect();
    let (types, keys) = (pool(&names), pool(&keys));
    let mut body = vec![];
    let mut at = 0u32;
    for (i, (_, list, density)) in kinds.iter().enumerate() {
        let n = list.len() as u32;
        body.extend(chunk(0x202, &words(&[i as u32 + 1, n]), &words(&vec![0x100; list.len()])));
        let mut config = vec![0u8; 64];
        config[0] = 64;
        config[14..16].copy_from_slice(&density.to_le_bytes());
        config[24..26].copy_from_slice(&26u16.to_le_bytes());
        let head = [words(&[i as u32 + 1, n, 84 + 4 * n]), config].concat();
        let mut data: Vec<u32> = (0..n).map(|k| k * 16).collect();
        for k in 0..n {
            data.extend([8, at + k, 8 | 3 << 24, at + k]);
        }
        body.extend(chunk(0x201, &head, &words(&data)));
        at += n;
    }
    // Temalar: her biri üst teması (Theme.Black.NoTitleBar) ve değiştirdiği değerlerle
    let (i, n) = (kinds.len() as u32 + 1, STYLES.len() as u32);
    body.extend(chunk(0x202, &words(&[i, n]), &words(&vec![0; STYLES.len()])));
    let mut config = vec![0u8; 64];
    config[0] = 64;
    let (mut off, mut data) = (vec![], vec![]);
    for s in &STYLES {
        off.push(data.len() as u32 * 4);
        data.extend([16 | 1 << 16, at, 0x0103_0009, s.1.len() as u32]);
        for (name, kind, v) in s.1 {
            data.extend([*name, 8 | (*kind as u32) << 24, *v]);
        }
        at += 1;
    }
    body.extend(chunk(0x201, &[words(&[i, n, 84 + 4 * n]), config].concat(), &words(&[off, data].concat())));
    let mut name = vec![0u8; 256];
    for (i, c) in package.encode_utf16().enumerate() {
        name[i * 2..i * 2 + 2].copy_from_slice(&c.to_le_bytes());
    }
    let off = 288u32;
    let head = [words(&[0x7f]), name, words(&[off, names.len() as u32, off + types.len() as u32, at, 0])].concat();
    let pack = chunk(0x200, &head, &[types, keys, body].concat());
    chunk(2, &words(&[1]), &[pool(&files), pack].concat())
}
