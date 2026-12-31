//! Android'in Java sınıfı olarak istediği üç kabuk. Hepsinin yöntemleri `native`dir ve
//! `crates/android` içindeki Rust işlevlerine gider; burada yalnızca libkaro.so yüklenir.
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;

struct Class {
    name: &'static str,
    sup: &'static str,
    /// (ad, parametreler, erişim)
    methods: &'static [(&'static str, &'static [&'static str], u32)],
}
const SBN: &str = "Landroid/service/notification/StatusBarNotification;";
const PUBLIC_NATIVE: u32 = 0x101;
const PROTECTED_NATIVE: u32 = 0x104;
const CLASSES: [Class; 3] = [
    Class {
        name: "Lcom/rumer/winkaroid/Listener;",
        sup: "Landroid/service/notification/NotificationListenerService;",
        methods: &[
            ("onListenerConnected", &[], PUBLIC_NATIVE),
            ("onListenerDisconnected", &[], PUBLIC_NATIVE),
            ("onNotificationPosted", &[SBN], PUBLIC_NATIVE),
            ("onNotificationRemoved", &[SBN], PUBLIC_NATIVE),
        ],
    },
    Class {
        name: "Lcom/rumer/winkaroid/Main;",
        sup: "Landroid/app/NativeActivity;",
        methods: &[
            ("onNewIntent", &["Landroid/content/Intent;"], PROTECTED_NATIVE),
            ("onActivityResult", &["I", "I", "Landroid/content/Intent;"], PROTECTED_NATIVE),
        ],
    },
    Class {
        name: "Lcom/rumer/winkaroid/Receiver;",
        sup: "Landroid/content/BroadcastReceiver;",
        methods: &[("onReceive", &["Landroid/content/Context;", "Landroid/content/Intent;"], PUBLIC_NATIVE)],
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
fn shorty(p: &[&str]) -> &'static str {
    match p {
        [] => "V",
        [_] => "VL",
        [_, _] => "VLL",
        _ => "VIIL", // onActivityResult
    }
}

pub fn build() -> Vec<u8> {
    const SYS: &str = "Ljava/lang/System;";
    const STR: &str = "Ljava/lang/String;";
    type Method = (&'static str, &'static str, Vec<&'static str>);
    let mut methods: Vec<Method> = vec![(SYS, "loadLibrary", vec![STR])];
    for c in &CLASSES {
        methods.push((c.sup, "<init>", vec![]));
        methods.push((c.name, "<init>", vec![]));
        methods.push((c.name, "<clinit>", vec![]));
        methods.extend(c.methods.iter().map(|m| (c.name, m.0, m.1.to_vec())));
    }
    let mut types: BTreeSet<&str> = BTreeSet::from(["V"]);
    let mut strings: BTreeSet<&str> = BTreeSet::from(["karo"]);
    for (c, n, p) in &methods {
        types.insert(c);
        types.extend(p);
        strings.extend([*n, shorty(p)]);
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
        let init = [0x1070, mid(c.sup, "<init>") as u16, 0, 0x000e];
        for (ins, body) in [(0u16, &clinit[..]), (1, &init[..])] {
            align(&mut d);
            code.push(d.len() as u32);
            for h in [1, ins, 1, 0] {
                d.extend(u16::to_le_bytes(h));
            }
            d.extend(0u32.to_le_bytes());
            d.extend((body.len() as u32).to_le_bytes());
            d.extend(body.iter().flat_map(|u| u.to_le_bytes()));
        }
    }
    align(&mut d);
    map.push((0x1001, protos.iter().filter(|p| !p.is_empty()).count(), d.len()));
    for (i, p) in protos.iter().enumerate() {
        put(&mut d, p_at + i * 12, sid(shorty(p)));
        put(&mut d, p_at + i * 12 + 4, tid("V"));
        if !p.is_empty() {
            align(&mut d);
            let at = d.len() as u32;
            put(&mut d, p_at + i * 12 + 8, at);
            d.extend((p.len() as u32).to_le_bytes());
            d.extend(p.iter().flat_map(|t| (tid(t) as u16).to_le_bytes()));
        }
    }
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
        for (k, v) in [tid(c.name), 1, tid(c.sup), 0, u32::MAX, 0, at, 0].into_iter().enumerate() {
            put(&mut d, c_at + i * 32 + k * 4, v);
        }
        d.extend([0, 0, 2, c.methods.len() as u8]);
        let (a, b) = (mid(c.name, "<clinit>"), mid(c.name, "<init>"));
        for v in [a, 0x10008, code[i * 2], b - a, 0x10001, code[i * 2 + 1]] {
            uleb(&mut d, v);
        }
        let mut v: Vec<(u32, u32)> = c.methods.iter().map(|m| (mid(c.name, m.0), m.2)).collect();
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
