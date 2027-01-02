//! Android'in Java sınıfı olarak istediği kabuklar. Hepsinin yöntemleri `native`dir ve
//! `crates/android` içindeki Rust işlevlerine gider; burada yalnızca libkaro.so yüklenir.
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;

struct Class {
    name: &'static str,
    sup: &'static str,
    faces: &'static [&'static str],
    /// Kurucunun parametresi (en çok bir tane)
    make: &'static [&'static str],
    /// (ad, parametreler, dönüş, erişim)
    methods: &'static [(&'static str, &'static [&'static str], &'static str, u32)],
}
const STR: &str = "Ljava/lang/String;";
const WEB: &str = "Landroid/webkit/WebView;";
const ASK: &str = "Landroid/webkit/WebResourceRequest;";
const SBN: &str = "Landroid/service/notification/StatusBarNotification;";
const PUBLIC_NATIVE: u32 = 0x101;
const PROTECTED_NATIVE: u32 = 0x104;
const CLASSES: [Class; 10] = [
    Class {
        name: "Lcom/rumer/winkaroid/Listener;",
        sup: "Landroid/service/notification/NotificationListenerService;",
        faces: &[],
        make: &[],
        methods: &[
            ("onListenerConnected", &[], "V", PUBLIC_NATIVE),
            ("onListenerDisconnected", &[], "V", PUBLIC_NATIVE),
            ("onNotificationPosted", &[SBN], "V", PUBLIC_NATIVE),
            ("onNotificationRemoved", &[SBN], "V", PUBLIC_NATIVE),
        ],
    },
    Class {
        name: "Lcom/rumer/winkaroid/Main;",
        sup: "Landroid/app/NativeActivity;",
        faces: &[],
        make: &[],
        methods: &[
            ("onNewIntent", &["Landroid/content/Intent;"], "V", PROTECTED_NATIVE),
            ("onActivityResult", &["I", "I", "Landroid/content/Intent;"], "V", PROTECTED_NATIVE),
        ],
    },
    Class {
        name: "Lcom/rumer/winkaroid/Receiver;",
        sup: "Landroid/content/BroadcastReceiver;",
        faces: &[],
        make: &[],
        methods: &[("onReceive", &["Landroid/content/Context;", "Landroid/content/Intent;"], "V", PUBLIC_NATIVE)],
    },
    // Kilit ekranı: ana ekranla aynı çizimi kullanan ayrı pencere
    Class { name: "Lcom/rumer/winkaroid/Lock;", sup: "Landroid/app/NativeActivity;", faces: &[], make: &[], methods: &[("onNewIntent", &["Landroid/content/Intent;"], "V", PROTECTED_NATIVE)] },
    // Bütün uygulamalardaki üst ve alt çubuk; dokunmaları ve ekran boşluklarını da kendisi dinler.
    Class {
        name: "Lcom/rumer/winkaroid/Keys;",
        sup: "Landroid/accessibilityservice/AccessibilityService;",
        faces: &["Landroid/view/View$OnTouchListener;", "Landroid/view/View$OnApplyWindowInsetsListener;"],
        make: &[],
        methods: &[
            ("onAccessibilityEvent", &["Landroid/view/accessibility/AccessibilityEvent;"], "V", PUBLIC_NATIVE),
            ("onInterrupt", &[], "V", PUBLIC_NATIVE),
            ("onServiceConnected", &[], "V", PROTECTED_NATIVE),
            ("onDestroy", &[], "V", PUBLIC_NATIVE),
            ("onConfigurationChanged", &["Landroid/content/res/Configuration;"], "V", PUBLIC_NATIVE),
            ("onTouch", &["Landroid/view/View;", "Landroid/view/MotionEvent;"], "Z", PUBLIC_NATIVE),
            ("onApplyWindowInsets", &["Landroid/view/View;", "Landroid/view/WindowInsets;"], "Landroid/view/WindowInsets;", PUBLIC_NATIVE),
        ],
    },
    // Web sayfasına sorulan sorunun yanıtı
    Class { name: "Lcom/rumer/winkaroid/Reply;", sup: "Ljava/lang/Object;", faces: &["Landroid/webkit/ValueCallback;"], make: &[], methods: &[("onReceiveValue", &["Ljava/lang/Object;"], "V", PUBLIC_NATIVE)] },
    // Alarm çalarken ve radyo açıkken süreci ayakta tutan hizmet
    Class {
        name: "Lcom/rumer/winkaroid/Work;",
        sup: "Landroid/app/Service;",
        faces: &[],
        make: &[],
        methods: &[
            ("onBind", &["Landroid/content/Intent;"], "Landroid/os/IBinder;", PUBLIC_NATIVE),
            ("onStartCommand", &["Landroid/content/Intent;", "I", "I"], "I", PUBLIC_NATIVE),
        ],
    },
    // Mağazadaki tarayıcı için: Android'in web motorundan haber alan üç sınıf
    Class {
        name: "Lcom/rumer/winkaroid/Web;",
        sup: WEB,
        faces: &[],
        make: &["Landroid/content/Context;"],
        methods: &[("dispatchKeyEvent", &["Landroid/view/KeyEvent;"], "Z", PUBLIC_NATIVE), ("performLongClick", &[], "Z", PUBLIC_NATIVE)],
    },
    Class {
        name: "Lcom/rumer/winkaroid/WebChrome;",
        sup: "Landroid/webkit/WebChromeClient;",
        faces: &[],
        make: &[],
        methods: &[
            ("onProgressChanged", &[WEB, "I"], "V", PUBLIC_NATIVE),
            ("onReceivedTitle", &[WEB, STR], "V", PUBLIC_NATIVE),
            ("onReceivedIcon", &[WEB, "Landroid/graphics/Bitmap;"], "V", PUBLIC_NATIVE),
            ("onShowCustomView", &["Landroid/view/View;", "Landroid/webkit/WebChromeClient$CustomViewCallback;"], "V", PUBLIC_NATIVE),
            ("onHideCustomView", &[], "V", PUBLIC_NATIVE),
            ("onJsPrompt", &[WEB, STR, STR, STR, "Landroid/webkit/JsPromptResult;"], "Z", PUBLIC_NATIVE),
            ("onShowFileChooser", &[WEB, "Landroid/webkit/ValueCallback;", "Landroid/webkit/WebChromeClient$FileChooserParams;"], "Z", PUBLIC_NATIVE),
        ],
    },
    Class {
        name: "Lcom/rumer/winkaroid/WebNews;",
        sup: "Landroid/webkit/WebViewClient;",
        faces: &["Landroid/webkit/DownloadListener;", "Landroid/webkit/WebView$FindListener;"],
        make: &[],
        methods: &[
            ("shouldInterceptRequest", &[WEB, ASK], "Landroid/webkit/WebResourceResponse;", PUBLIC_NATIVE),
            ("shouldOverrideUrlLoading", &[WEB, ASK], "Z", PUBLIC_NATIVE),
            ("onPageStarted", &[WEB, STR, "Landroid/graphics/Bitmap;"], "V", PUBLIC_NATIVE),
            ("onPageFinished", &[WEB, STR], "V", PUBLIC_NATIVE),
            ("onPageCommitVisible", &[WEB, STR], "V", PUBLIC_NATIVE),
            ("doUpdateVisitedHistory", &[WEB, STR, "Z"], "V", PUBLIC_NATIVE),
            ("onReceivedError", &[WEB, ASK, "Landroid/webkit/WebResourceError;"], "V", PUBLIC_NATIVE),
            ("onReceivedSslError", &[WEB, "Landroid/webkit/SslErrorHandler;", "Landroid/net/http/SslError;"], "V", PUBLIC_NATIVE),
            ("onRenderProcessGone", &[WEB, "Landroid/webkit/RenderProcessGoneDetail;"], "Z", PUBLIC_NATIVE),
            ("onDownloadStart", &[STR, STR, STR, STR, "J"], "V", PUBLIC_NATIVE),
            ("onFindResultReceived", &["I", "I", "Z"], "V", PUBLIC_NATIVE),
        ],
    },
];

fn uleb(v: &mut Vec<u8>, mut n: u32) {
    while n >= 0x80 {
        v.push(n as u8 | 0x80);
        n >>= 7;
    }
    v.push(n as u8);
}
fn align(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}
/// Dönüş ve parametrelerin tek harfli özeti
fn shorty(ret: &str, p: &[&str]) -> String {
    std::iter::once(&ret).chain(p).map(|t| if t.len() == 1 { t } else { "L" }).collect()
}

pub fn build() -> Vec<u8> {
    const SYS: &str = "Ljava/lang/System;";
    /// (sınıf, ad, dönüş ve parametreler)
    type Method = (&'static str, &'static str, Vec<&'static str>);
    let with = |ret: &'static str, p: &[&'static str]| std::iter::once(ret).chain(p.iter().copied()).collect::<Vec<_>>();
    let mut methods: Vec<Method> = vec![(SYS, "loadLibrary", with("V", &[STR]))];
    for c in &CLASSES {
        methods.push((c.sup, "<init>", with("V", c.make)));
        methods.push((c.name, "<init>", with("V", c.make)));
        methods.push((c.name, "<clinit>", with("V", &[])));
        methods.extend(c.methods.iter().map(|m| (c.name, m.0, with(m.2, m.1))));
    }
    let mut types: BTreeSet<&str> = BTreeSet::from(["V"]);
    types.extend(CLASSES.iter().flat_map(|c| c.faces));
    let short: Vec<String> = methods.iter().map(|m| shorty(m.2[0], &m.2[1..])).collect();
    let mut strings: BTreeSet<&str> = BTreeSet::from(["karo"]);
    strings.extend(short.iter().map(|s| s.as_str()));
    for (c, n, p) in &methods {
        types.insert(c);
        types.extend(p);
        strings.insert(n);
    }
    strings.extend(&types);
    let strings: Vec<&str> = strings.into_iter().collect();
    let types: Vec<&str> = types.into_iter().collect();
    let sid = |s: &str| strings.iter().position(|x| *x == s).unwrap() as u32;
    let tid = |s: &str| types.iter().position(|x| *x == s).unwrap() as u32;
    let mut protos: Vec<Vec<&str>> = methods.iter().map(|m| m.2.clone()).collect();
    protos.sort_by_key(|p| p.iter().map(|t| tid(t)).collect::<Vec<_>>());
    protos.dedup();
    let pid = |p: &Vec<&str>| protos.iter().position(|x| x == p).unwrap() as u32;
    methods.sort_by_key(|m| (tid(m.0), sid(m.1), pid(&m.2)));
    // İki sınıfın üstü aynıysa kurucusu iki kez yazılırdı; Android yinelenen satırı olan dosyayı hiç açmaz.
    methods.dedup();
    let mid = |c: &str, n: &str| methods.iter().position(|m| m.0 == c && m.1 == n).unwrap() as u32;

    let (s_at, t_at) = (0x70, 0x70 + strings.len() * 4);
    let p_at = t_at + types.len() * 4;
    let m_at = p_at + protos.len() * 12;
    let c_at = m_at + methods.len() * 8;
    let data_at = c_at + CLASSES.len() * 32;
    let mut d = vec![0u8; data_at];
    let mut map: Vec<(u16, usize, usize)> = vec![
        (0, 1, 0), (1, strings.len(), s_at), (2, types.len(), t_at), (3, protos.len(), p_at), (5, methods.len(), m_at), (6, CLASSES.len(), c_at),
    ];
    let put = |d: &mut Vec<u8>, at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());

    // Kod: <clinit> kütüphaneyi yükler, <init> üst sınıfınkini çağırır.
    map.push((0x2001, CLASSES.len() * 2, d.len()));
    let mut code = vec![];
    for c in &CLASSES {
        let clinit = [0x001a, sid("karo") as u16, 0x1071, mid(SYS, "loadLibrary") as u16, 0, 0x000e];
        // Parametresi varsa onu da üst sınıfa verir: invoke-direct {v0, v1}
        let n = c.make.len() as u16;
        let init = [0x1070 + (n << 12), mid(c.sup, "<init>") as u16, n << 4, 0x000e];
        for (regs, ins, body) in [(1u16, 0u16, &clinit[..]), (n + 1, n + 1, &init[..])] {
            align(&mut d);
            code.push(d.len() as u32);
            for h in [regs, ins, regs, 0] {
                d.extend(u16::to_le_bytes(h));
            }
            d.extend(0u32.to_le_bytes());
            d.extend((body.len() as u32).to_le_bytes());
            d.extend(body.iter().flat_map(|u| u.to_le_bytes()));
        }
    }
    align(&mut d);
    map.push((0x1001, protos.iter().filter(|p| p.len() > 1).count() + CLASSES.iter().filter(|c| !c.faces.is_empty()).count(), d.len()));
    for (i, p) in protos.iter().enumerate() {
        put(&mut d, p_at + i * 12, sid(&shorty(p[0], &p[1..])));
        put(&mut d, p_at + i * 12 + 4, tid(p[0]));
        let p = &p[1..];
        if !p.is_empty() {
            align(&mut d);
            let at = d.len() as u32;
            put(&mut d, p_at + i * 12 + 8, at);
            d.extend((p.len() as u32).to_le_bytes());
            d.extend(p.iter().flat_map(|t| (tid(t) as u16).to_le_bytes()));
        }
    }
    let faces: Vec<u32> = CLASSES
        .iter()
        .map(|c| {
            if c.faces.is_empty() {
                return 0;
            }
            align(&mut d);
            let at = d.len() as u32;
            let mut v: Vec<u16> = c.faces.iter().map(|t| tid(t) as u16).collect();
            v.sort();
            d.extend((v.len() as u32).to_le_bytes());
            d.extend(v.iter().flat_map(|t| t.to_le_bytes()));
            at
        })
        .collect();
    map.push((0x2002, strings.len(), d.len()));
    for (i, s) in strings.iter().enumerate() {
        let at = d.len() as u32;
        put(&mut d, s_at + i * 4, at);
        uleb(&mut d, s.len() as u32);
        d.extend(s.as_bytes());
        d.push(0);
    }
    for (i, t) in types.iter().enumerate() {
        put(&mut d, t_at + i * 4, sid(t));
    }
    for (i, m) in methods.iter().enumerate() {
        put(&mut d, m_at + i * 8, tid(m.0) | pid(&m.2) << 16);
        put(&mut d, m_at + i * 8 + 4, sid(m.1));
    }
    map.push((0x2000, CLASSES.len(), d.len()));
    for (i, c) in CLASSES.iter().enumerate() {
        let at = d.len() as u32;
        for (k, v) in [tid(c.name), 1, tid(c.sup), faces[i], u32::MAX, 0, at, 0].into_iter().enumerate() {
            put(&mut d, c_at + i * 32 + k * 4, v);
        }
        d.extend([0, 0, 2, c.methods.len() as u8]);
        let (a, b) = (mid(c.name, "<clinit>"), mid(c.name, "<init>"));
        for v in [a, 0x10008, code[i * 2], b - a, 0x10001, code[i * 2 + 1]] {
            uleb(&mut d, v);
        }
        let mut v: Vec<(u32, u32)> = c.methods.iter().map(|m| (mid(c.name, m.0), m.3)).collect();
        v.sort();
        let mut last = 0;
        for (m, acc) in v {
            uleb(&mut d, m - last);
            uleb(&mut d, acc);
            uleb(&mut d, 0);
            last = m;
        }
    }
    align(&mut d);
    let map_at = d.len();
    map.push((0x1000, 1, map_at));
    d.extend((map.len() as u32).to_le_bytes());
    for (t, n, at) in &map {
        d.extend((*t as u32).to_le_bytes());
        d.extend((*n as u32).to_le_bytes());
        d.extend((*at as u32).to_le_bytes());
    }

    d[..8].copy_from_slice(b"dex\n035\0");
    let total = d.len();
    let head = [
        total, 0x70, 0x1234_5678, 0, 0, map_at, strings.len(), s_at, types.len(), t_at, protos.len(), p_at, 0, 0, methods.len(), m_at,
        CLASSES.len(), c_at, total - data_at, data_at,
    ];
    for (i, v) in head.iter().enumerate() {
        put(&mut d, 32 + i * 4, *v as u32);
    }
    let h = Sha1::digest(&d[32..]);
    d[12..32].copy_from_slice(&h);
    let (mut a, mut b) = (1u32, 0u32);
    for x in &d[12..] {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    put(&mut d, 8, b << 16 | a);
    d
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    /// Android'in `Out-of-order` diye geri çevirdiği her tablo: kesin artan olmalı.
    #[test]
    fn tables_are_strictly_sorted() {
        let d = super::build();
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        let h = |at: usize| u16::from_le_bytes(d[at..at + 2].try_into().unwrap());
        let up = |v: &[Vec<u32>], n: &str| assert!(v.windows(2).all(|w| w[0] < w[1]), "{n} sırasız ya da yinelenmiş");
        let (types, protos, methods) = ((u(0x40), u(0x44)), (u(0x48), u(0x4c)), (u(0x58), u(0x5c)));
        up(&(0..types.0).map(|i| vec![u((types.1 + i * 4) as usize)]).collect::<Vec<_>>(), "type_ids");
        let proto = |i: u32| {
            let at = (protos.1 + i * 12) as usize;
            let list = u(at + 8) as usize;
            let args = if list == 0 { vec![] } else { (0..u(list) as usize).map(|k| h(list + 4 + k * 2) as u32).collect() };
            [vec![u(at + 4)], args].concat()
        };
        up(&(0..protos.0).map(proto).collect::<Vec<_>>(), "proto_ids");
        let m = |i: u32| {
            let at = (methods.1 + i * 8) as usize;
            vec![h(at) as u32, u(at + 4), h(at + 2) as u32]
        };
        up(&(0..methods.0).map(m).collect::<Vec<_>>(), "method_ids");
        let text = |i: u32| {
            let at = u((u(0x3c) + i * 4) as usize) as usize;
            d[at + 1..].split(|b| *b == 0).next().unwrap().to_vec()
        };
        let v: Vec<_> = (0..u(0x38)).map(text).collect();
        assert!(v.windows(2).all(|w| w[0] < w[1]), "string_ids");
        let c: BTreeSet<_> = super::CLASSES.iter().map(|c| c.name).collect();
        assert_eq!(c.len(), super::CLASSES.len());
    }
}
