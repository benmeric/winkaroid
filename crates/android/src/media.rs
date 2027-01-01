//! Mağazadaki Fotoğraflar uygulaması için arşiv: liste, küçük resim, paylaşma, çöp kutusu, düzenlenmiş kopya.
//! Hiçbir fotoğraf telefondan çıkmaz; yalnız kullanıcının "paylaş" dediği, seçtiği uygulamaya gider.
use crate::activity::on_ui;
use crate::jni::{i, j, l, z, Env, Obj};
use crate::log;
use crate::render::Msg;
use crate::store;
use crate::sys::{self, granted, parse, resolver, Task, INTENT};
use karo_core::mini::{MediaCmd, WebNews};
use karo_core::{Event, Image};
use std::ptr::null_mut;

const FILES: &str = "content://media/external/file";
const IMAGES: &str = "content://media/external/images/media";
const VIDEOS: &str = "content://media/external/video/media";
const CURSOR: &str = "android/database/Cursor";
const BMP: &str = "android/graphics/Bitmap";
const MAX: usize = 8000;
pub const ASK: i32 = 54;

/// Kimliği video olanlar; adresleri farklıdır
static VIDEO: std::sync::Mutex<Vec<i64>> = std::sync::Mutex::new(vec![]);

fn tell(kind: u32, n: u32, text: String) {
    store::render(Msg::Ui(Event::Web(WebNews { kind, n, text })));
}
fn video(id: i64) -> bool {
    store::lock(&VIDEO).binary_search(&id).is_ok()
}
fn uri(id: i64) -> String {
    format!("{}/{id}", if video(id) { VIDEOS } else { IMAGES })
}
/// 0: izin yok, 1: hepsi, 2: yalnız seçilenler (Android 14)
fn access(e: &Env) -> u32 {
    if granted(e, "android.permission.READ_MEDIA_IMAGES") || granted(e, "android.permission.READ_EXTERNAL_STORAGE") {
        1
    } else if granted(e, "android.permission.READ_MEDIA_VISUAL_USER_SELECTED") {
        2
    } else {
        0
    }
}

pub fn run(c: MediaCmd) {
    match c {
        MediaCmd::Permit => on_ui(|e| {
            // Android her sürümde yalnız tanıdığı izinleri sorar.
            let v = ["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO", "android.permission.READ_MEDIA_VISUAL_USER_SELECTED", "android.permission.READ_EXTERNAL_STORAGE"];
            let Some(v) = e.strings(&v) else { return };
            store::with_activity(|a, real| {
                if real {
                    e.call("android/app/Activity", a, "requestPermissions", "([Ljava/lang/String;I)V", &[l(v), i(2)]);
                }
            });
        }),
        c => store::work(Task::Media(c)),
    }
}

/// Arka plan iş parçacığında
pub fn work(e: &Env, c: MediaCmd) {
    let what = format!("{c:?}");
    let ok = match c {
        MediaCmd::List => list(e),
        MediaCmd::Load(slot, id, side, ops) => {
            let image = load(e, id, side as i32, &ops);
            store::render(Msg::Ui(Event::MiniImage { slot, id, image }));
            Some(())
        }
        MediaCmd::Share(id) => send(e, "android.intent.action.SEND", id, true),
        MediaCmd::Attach(id) => send(e, "android.intent.action.ATTACH_DATA", id, true),
        MediaCmd::Open(id) => send(e, "android.intent.action.VIEW", id, false),
        MediaCmd::Delete(id) => delete(e, id),
        MediaCmd::Save(id, ops) => {
            let ok = save(e, id, &ops).is_some();
            tell(22, ok as u32, String::new());
            Some(())
        }
        MediaCmd::Permit => Some(()),
    };
    if ok.is_none() {
        log!("fotoğraf: {what} yapılamadı");
    }
}

fn list(e: &Env) -> Option<()> {
    let can = access(e);
    tell(23, can, String::new());
    if can == 0 {
        return Some(());
    }
    let cols = ["_id", "media_type", "date_modified", "width", "height", "duration", "_size", "bucket_display_name", "_display_name", "datetaken"];
    let offset = {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&t, &mut tm) };
        tm.tm_gmtoff as i64
    };
    let long = |c: Obj, k: i32| e.long(CURSOR, c, "getLong", "(I)J", &[i(k)]).unwrap_or(0);
    let text = |c: Obj, k: i32| {
        let s = e.obj(CURSOR, c, "getString", "(I)Ljava/lang/String;", &[i(k)]).and_then(|s| e.string_max(s, 120)).unwrap_or_default();
        s.replace(['\t', '\n', '\r'], " ")
    };
    let mut rows: Vec<(i64, i64, String)> = vec![];
    let mut videos = vec![];
    sys::query(e, FILES, &cols, Some("media_type=1 OR media_type=3"), "date_modified DESC", MAX, |c| {
        let (id, kind) = (long(c, 0), long(c, 1));
        // Çekildiği an biliniyorsa o, yoksa dosyanın tarihi
        let date = Some(long(c, 9) / 1000).filter(|d| *d > 0).unwrap_or_else(|| long(c, 2)) + offset;
        if kind == 3 {
            videos.push(id);
        }
        rows.push((date, id, format!("{id}\t{kind}\t{date}\t{}\t{}\t{}\t{}\t{}\t{}\n", long(c, 3), long(c, 4), long(c, 5), long(c, 6), text(c, 7), text(c, 8))));
    })?;
    rows.sort_by_key(|r| (-r.0, -r.1));
    videos.sort_unstable();
    *store::lock(&VIDEO) = videos;
    tell(20, 0, rows.into_iter().map(|r| r.2).collect());
    Some(())
}

fn load(e: &Env, id: i64, side: i32, ops: &str) -> Option<Image> {
    let u = uri(id);
    let small = || {
        // Android 10 ve sonrası küçük resmi hazır tutar.
        let s = e.new("android/util/Size", "(II)V", &[i(side), i(side)])?;
        let sig = "(Landroid/net/Uri;Landroid/util/Size;Landroid/os/CancellationSignal;)Landroid/graphics/Bitmap;";
        bitmap(e, e.obj("android/content/ContentResolver", resolver(e)?, "loadThumbnail", sig, &[l(parse(e, &u)?), l(s), l(null_mut())])?, side)
    };
    let old = || {
        let sig = "(Landroid/content/ContentResolver;JILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;";
        let c = if video(id) { "android/provider/MediaStore$Video$Thumbnails" } else { "android/provider/MediaStore$Images$Thumbnails" };
        bitmap(e, e.call_static(c, "getThumbnail", sig, &[l(resolver(e)?), j(id), i(1), l(null_mut())])?, side)
    };
    let m = if video(id) || side <= 320 { small().or_else(old) } else { None };
    let m = m.or_else(|| if video(id) { None } else { sys::photo(e, &u, side) })?;
    Some(karo_core::pix::apply(m, ops))
}
/// Android'in verdiği resmi okur; donanım belleğindeyse önce kopyalar, büyükse küçültür.
fn bitmap(e: &Env, b: Obj, side: i32) -> Option<Image> {
    let argb = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
    let (w, h) = (e.int(BMP, b, "getWidth", "()I", &[])?, e.int(BMP, b, "getHeight", "()I", &[])?);
    let c = e.obj(BMP, b, "copy", "(Landroid/graphics/Bitmap$Config;Z)Landroid/graphics/Bitmap;", &[l(argb), z(false)])?;
    let k = side as f32 / w.max(h).max(1) as f32;
    let c = if k < 0.99 {
        let to = |v: i32| i(((v as f32 * k) as i32).max(1));
        e.call_static(BMP, "createScaledBitmap", "(Landroid/graphics/Bitmap;IIZ)Landroid/graphics/Bitmap;", &[l(c), to(w), to(h), z(true)])?
    } else {
        c
    };
    sys::pixels(e, c).map(|(w, h, rgba)| Image { w, h, rgba })
}

fn start(e: &Env, x: Obj) -> Option<()> {
    sys::start(e, x).then_some(())
}
fn send(e: &Env, action: &str, id: i64, choose: bool) -> Option<()> {
    let x = e.new(INTENT, "(Ljava/lang/String;)V", &[l(e.str(action))])?;
    let (u, mime) = (parse(e, &uri(id))?, e.str(if video(id) { "video/*" } else { "image/*" }));
    if action.ends_with("SEND") {
        e.obj(INTENT, x, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[l(mime)]);
        e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;", &[l(e.str("android.intent.extra.STREAM")), l(u)]);
    } else {
        e.obj(INTENT, x, "setDataAndType", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;", &[l(u), l(mime)]);
        e.obj(INTENT, x, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[l(e.str("mimeType")), l(mime)]);
    }
    e.obj(INTENT, x, "addFlags", "(I)Landroid/content/Intent;", &[i(1)]);
    if !choose {
        return start(e, x);
    }
    let c = e.call_static(INTENT, "createChooser", "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;", &[l(x), l(null_mut())])?;
    e.obj(INTENT, c, "addFlags", "(I)Landroid/content/Intent;", &[i(1)]);
    start(e, c)
}

/// Android 11 ve sonrası: çöp kutusuna taşır (30 gün geri alınabilir). Onayı Android'in penceresi ister.
fn delete(e: &Env, id: i64) -> Option<()> {
    let v = e.new("java/util/ArrayList", "()V", &[])?;
    e.bool("java/util/ArrayList", v, "add", "(Ljava/lang/Object;)Z", &[l(parse(e, &uri(id))?)]);
    let sig = "(Landroid/content/ContentResolver;Ljava/util/Collection;Z)Landroid/app/PendingIntent;";
    let p = e.call_static("android/provider/MediaStore", "createTrashRequest", sig, &[l(resolver(e)?), l(v), z(true)]);
    let Some(p) = p else {
        // Eski Android: silme işi telefonun kendi galerisine bırakılır.
        return send(e, "android.intent.action.VIEW", id, false);
    };
    let s = e.global(e.obj("android/app/PendingIntent", p, "getIntentSender", "()Landroid/content/IntentSender;", &[])?) as usize;
    on_ui(move |e| {
        store::with_activity(|a, real| {
            if real {
                let sig = "(Landroid/content/IntentSender;ILandroid/content/Intent;III)V";
                e.call("android/app/Activity", a, "startIntentSenderForResult", sig, &[l(s as Obj), i(ASK), l(null_mut()), i(0), i(0), i(0)]);
            }
        });
        e.drop_global(s as Obj);
    });
    Some(())
}

/// Düzenlenmiş kopya Pictures/WinKaroid klasörüne JPEG olarak yazılır; aslına dokunulmaz.
fn save(e: &Env, id: i64, ops: &str) -> Option<()> {
    const CV: &str = "android/content/ContentValues";
    const CR: &str = "android/content/ContentResolver";
    let m = karo_core::pix::apply(sys::photo(e, &uri(id), 4096)?, ops);
    let argb = e.static_obj("android/graphics/Bitmap$Config", "ARGB_8888", "Landroid/graphics/Bitmap$Config;")?;
    let b = e.call_static(BMP, "createBitmap", "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;", &[i(m.w as i32), i(m.h as i32), l(argb)])?;
    let buf = e.call_static("java/nio/ByteBuffer", "wrap", "([B)Ljava/nio/ByteBuffer;", &[l(e.bytes(&m.rgba)?)])?;
    e.call(BMP, b, "copyPixelsFromBuffer", "(Ljava/nio/Buffer;)V", &[l(buf)])?;
    let v = e.new(CV, "()V", &[])?;
    let put = |k: &str, s: &str| e.call(CV, v, "put", "(Ljava/lang/String;Ljava/lang/String;)V", &[l(e.str(k)), l(e.str(s))]);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    put("_display_name", &format!("WinKaroid_{t}.jpg"));
    put("mime_type", "image/jpeg");
    put("relative_path", "Pictures/WinKaroid");
    let cr = resolver(e)?;
    let u = e.obj(CR, cr, "insert", "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;", &[l(parse(e, IMAGES)?), l(v)])?;
    let o = e.obj(CR, cr, "openOutputStream", "(Landroid/net/Uri;)Ljava/io/OutputStream;", &[l(u)])?;
    let jpg = e.static_obj("android/graphics/Bitmap$CompressFormat", "JPEG", "Landroid/graphics/Bitmap$CompressFormat;")?;
    let ok = e.bool(BMP, b, "compress", "(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z", &[l(jpg), i(93), l(o)]);
    e.call("java/io/OutputStream", o, "close", "()V", &[]);
    e.call(BMP, b, "recycle", "()V", &[]);
    ok.then_some(())
}

/// Çöp kutusu penceresi kapandı ya da izin verildi: liste yenilenir.
pub fn again() {
    store::work(Task::Media(MediaCmd::List));
}
