//! Mağaza paketlerini üretir: cargo run --release -p karo-pack -- magaza
//! `apps/<ad>` altındaki her uygulama WASM'a derlenir, imzalanır ve `store/<ad>.wka` olur.
use ed25519_compact::{KeyPair, Seed};
use std::path::Path;
use std::process::Command;

fn b64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char });
        }
    }
    s
}

/// Gizli anahtar yoksa üretir; açık olanı çekirdeğe yazar (WinKaroid yeniden derlenmelidir).
fn key(root: &Path) -> KeyPair {
    let (secret, public) = (root.join("anahtar/magaza.key"), root.join("crates/core/assets/magaza.pub"));
    let seed = match std::fs::read(&secret) {
        Ok(v) => v.try_into().expect("anahtar/magaza.key 32 bayt olmalı"),
        Err(_) => {
            let mut s = [0u8; 32];
            getrandom::getrandom(&mut s).unwrap();
            std::fs::create_dir_all(root.join("anahtar")).unwrap();
            std::fs::write(&secret, s).unwrap();
            println!("Yeni mağaza anahtarı üretildi: {}. Kaybetme, kimseyle paylaşma.", secret.display());
            s
        }
    };
    let k = KeyPair::from_seed(Seed::new(seed));
    if std::fs::read(&public).ok().as_deref() != Some(&k.pk[..]) {
        std::fs::write(&public, &k.pk[..]).unwrap();
        println!("crates/core/assets/magaza.pub yenilendi.");
    }
    k
}

pub fn build(root: &Path, cargo: &str) {
    let k = key(root);
    let mut apps: Vec<String> = std::fs::read_dir(root.join("apps")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    apps.sort_by_key(|a| (a != "internet", a.clone()));
    let mut c = Command::new(cargo);
    // Derleyen bilgisayarın klasör adları pakete girmesin.
    let home = std::env::var("CARGO_HOME").unwrap_or_else(|_| format!("{}/.cargo", std::env::var("HOME").unwrap_or_default()));
    c.env("RUSTFLAGS", format!("--remap-path-prefix={home}=c --remap-path-prefix={}=w", root.display()));
    c.current_dir(root).args(["build", "--profile", "app", "--target", "wasm32-unknown-unknown"]);
    for a in &apps {
        c.args(["-p", &format!("app-{a}")]);
    }
    assert!(c.status().unwrap().success(), "Derleme başarısız. Hedef kurulu mu? rustup target add wasm32-unknown-unknown");
    let out = root.join("store");
    std::fs::create_dir_all(&out).unwrap();
    let mut list = vec![];
    for a in &apps {
        let code = std::fs::read(root.join(format!("target/wasm32-unknown-unknown/app/{a}.wasm"))).unwrap();
        let info = std::fs::read_to_string(root.join("apps").join(a).join("uygulama.json")).unwrap();
        let info: String = info.lines().map(str::trim).collect();
        let info = format!("{{\"size\":{},{}", code.len(), info.strip_prefix('{').expect("uygulama.json"));
        assert!(info.contains(&format!("\"id\": \"{a}\"")), "kimlik klasör adıyla aynı olmalı");
        let body = format!("WKA1\n{info}\n{}", b64(&code));
        let pack = format!("{body}\n{}\n", b64(&k.sk.sign(&body, None)[..]));
        std::fs::write(out.join(format!("{a}.wka")), &pack).unwrap();
        println!("store/{a}.wka ({} KB)", pack.len() / 1024);
        list.push(info);
    }
    std::fs::write(out.join("catalog.json"), format!("{{\"apps\":[\n{}\n]}}\n", list.join(",\n"))).unwrap();
}
