//! Dosyalar ve süreç genelindeki ortak durum.
use crate::ffi;
use crate::jni::{Env, Obj};
use crate::render::Msg;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

pub static DIR: OnceLock<PathBuf> = OnceLock::new();
pub static RENDER: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();
pub static WORK: OnceLock<Mutex<Sender<crate::sys::Task>>> = OnceLock::new();
/// Uygulama bağlamı ve o anki etkinlik (JNI genel başvuruları).
pub static CONTEXT: AtomicPtr<jni_sys::_jobject> = AtomicPtr::new(std::ptr::null_mut());
pub static ACTIVITY: Mutex<usize> = Mutex::new(0);
/// Telefon klavyesinin yazdığı görünmez alan (ana iş parçacığı)
pub static EDIT: Mutex<usize> = Mutex::new(0);
pub static NET: OnceLock<Mutex<Sender<crate::sys::Net>>> = OnceLock::new();
pub static LISTENER: Mutex<usize> = Mutex::new(0);
/// Sistem çubuklarının istenen hâli: 1 = koyu tema, 2 = durum çubuğu WinKaroid'in, 4 = alt tuşlar WinKaroid'in
pub static BARS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(7);
pub static WANT_WALL: AtomicBool = AtomicBool::new(false);
pub static WANT_PHOTOS: AtomicBool = AtomicBool::new(false);
pub static WANT_CALENDAR: AtomicBool = AtomicBool::new(false);

static DENSITY: AtomicU32 = AtomicU32::new(275);
pub fn set_density(d: f32) {
    DENSITY.store((d * 100.0) as u32, Ordering::Relaxed);
}
pub fn density() -> f32 {
    DENSITY.load(Ordering::Relaxed).max(75) as f32 / 100.0
}

pub fn context() -> Obj {
    CONTEXT.load(Ordering::SeqCst)
}

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn render(m: Msg) {
    if let Some(s) = RENDER.get() {
        let _ = lock(s).send(m);
    }
}
pub fn work(t: crate::sys::Task) {
    if let Some(s) = WORK.get() {
        let _ = lock(s).send(t);
    }
}

pub fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(DIR.get()?.join(name)).ok()
}
/// Önce geçici dosyaya yazar: yarıda kesilen kayıt eskisini bozmaz.
pub fn write(name: &str, data: &[u8]) {
    let Some(d) = DIR.get() else { return };
    let tmp = d.join(format!("{name}.tmp"));
    if std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, d.join(name))).is_err() {
        ffi::log(&format!("yazılamadı: {name}"));
    }
}

/// Art arda üç açılış çökerse düzen ve ayarlar kenara alınır ki telefon ana ekransız kalmasın.
pub fn boot_guard() {
    let n: u32 = read("acilis").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if n >= 3 {
        if let Some(d) = DIR.get() {
            for f in ["duzen", "ayarlar", "uygulamalar"] {
                let _ = std::fs::rename(d.join(f), d.join(format!("{f}.bozuk")));
            }
        }
        write("acilis", b"0");
    } else {
        write("acilis", (n + 1).to_string().as_bytes());
    }
}

/// Kilidi tutarak etkinlikle iş yapar; etkinlik yoksa uygulama bağlamı kullanılır.
pub fn with_activity<T>(f: impl FnOnce(Obj, bool) -> T) -> T {
    let g = lock(&ACTIVITY);
    if *g != 0 { f(*g as Obj, true) } else { f(context(), false) }
}

pub fn swap_global(slot: &Mutex<usize>, e: &Env, new: Option<Obj>) {
    let mut g = lock(slot);
    let old = std::mem::replace(&mut *g, new.map_or(0, |o| e.global(o) as usize));
    e.drop_global(old as Obj);
}
