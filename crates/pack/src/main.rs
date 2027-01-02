//! WinKaroid.apk üretir: Android SDK, NDK, Gradle ve Java gerekmez.
//! Kullanım (proje klasöründe): cargo run --release -p karo-pack
mod axml;
mod dex;
mod shop;
mod sign;
mod zip;

use std::path::Path;
use std::process::Command;

const TARGETS: [(&str, &str); 2] = [("aarch64-linux-android", "arm64-v8a"), ("armv7-linux-androideabi", "armeabi-v7a")];

/// Simge dosyaları; 0xfffe: her yoğunluk (anydpi), 640: xxxhdpi
const RES: [axml::Kind; 3] = [
    ("mipmap", &[("icon", "res/icon.xml")], 0xfffe),
    ("drawable", &[("arka", "res/arka.png"), ("on", "res/on.png"), ("tek", "res/tek.png")], 640),
    ("xml", &[("tuslar", "res/tuslar.xml")], 0),
];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    if std::env::args().nth(1).as_deref() == Some("magaza") {
        return shop::build(&root, &cargo);
    }
    let mut libs = vec![];
    for (target, abi) in TARGETS {
        // Derleyen bilgisayarın klasör adları uygulamaya girmesin.
        let home = std::env::var("CARGO_HOME").unwrap_or_else(|_| format!("{}/.cargo", std::env::var("HOME").unwrap_or_default()));
        let hide = format!("target.{target}.rustflags=['--remap-path-prefix={home}=c','--remap-path-prefix={}=w']", root.display());
        let ok = Command::new(&cargo)
            .current_dir(&root)
            .args(["--config", "android.toml", "--config", &hide, "build", "--release", "-p", "karo-android", "--target", target])
            .status()
            .expect("cargo çalıştırılamadı");
        if !ok.success() {
            eprintln!("Derleme başarısız. Hedef kurulu mu? rustup target add {target}");
            std::process::exit(1);
        }
        let so = std::fs::read(root.join("target").join(target).join("release/libkaro.so")).expect("libkaro.so");
        libs.push((format!("lib/{abi}/libkaro.so"), so));
    }
    // "-- sade": bildirim ve takvim erişimi istemeyen sürüm
    let sade = std::env::args().nth(1).as_deref() == Some("sade");
    {
        let file = if sade { "WinKaroid-sade.apk" } else { "WinKaroid.apk" };
        let mut z = zip::Zip::default();
        z.add("AndroidManifest.xml", &axml::manifest(env!("CARGO_PKG_VERSION"), sade), 4);
        z.add("resources.arsc", &axml::resources("com.rumer.winkaroid", &RES), 4);
        z.add("classes.dex", &dex::build(), 4);
        z.add("res/icon.xml", &axml::icon(), 4);
        z.add("res/tuslar.xml", &axml::keys(), 4);
        z.add("res/arka.png", include_bytes!("../assets/arka.png"), 4);
        z.add("res/on.png", include_bytes!("../assets/on.png"), 4);
        z.add("res/tek.png", include_bytes!("../assets/tek.png"), 4);
        for (name, so) in &libs {
            z.add(name, so, 16384);
        }
        let apk = sign::sign(z, &root.join("anahtar"));
        let out = root.join(file);
        std::fs::write(&out, &apk).expect("apk yazılamadı");
        println!("{} hazır ({:.2} MB)", out.display(), apk.len() as f64 / 1e6);
    }
}
