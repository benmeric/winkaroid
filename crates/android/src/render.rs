//! Çizim iş parçacığı: arayüz durumunun tek sahibi. Hareket yokken uyur, pil harcamaz.
use crate::ffi::*;
use crate::store::{self, WANT_CALENDAR, WANT_PHOTOS, WANT_WALL};
use crate::sys::Task;
use crate::{host, jni, log, sys};
use karo_core::{Action, App, Canvas, Clock, Event};
use std::ffi::CString;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::time::Duration;

pub enum Msg {
    Window(usize),
    WindowGone(usize, SyncSender<()>),
    Redraw(SyncSender<()>),
    Metrics { density: f32, top: f32, bottom: f32 },
    Ui(Event),
    /// Başka uygulamaların üstündeki çubuklar yeniden çizilsin
    Bars,
}

struct Egl {
    d: P,
    cfg: P,
    ctx: P,
    surf: P,
    win: P,
    /// Pencere yokken çubukları çizmek için 1 piksellik yüzey
    tiny: P,
}

impl Egl {
    unsafe fn new() -> Option<Egl> {
        let d = eglGetDisplay(null_mut());
        if eglInitialize(d, null_mut(), null_mut()) == 0 {
            return None;
        }
        // RGBA8888 + ES3; önce 4x, olmazsa düz.
        for (samples, kind) in [(4, 5), (4, 4), (2, 4), (0, 4)] {
            let a = [
                0x3033, kind, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3032, (samples > 0) as i32, 0x3031,
                samples, 0x3038,
            ];
            let (mut cfg, mut n) = (null_mut(), 0);
            if eglChooseConfig(d, a.as_ptr(), &mut cfg, 1, &mut n) == 0 || n == 0 {
                continue;
            }
            let ctx = eglCreateContext(d, cfg, null_mut(), [0x3098, 3, 0x3038].as_ptr());
            if !ctx.is_null() {
                log!("EGL hazır, örnekleme {samples}x");
                return Some(Egl { d, cfg, ctx, surf: null_mut(), win: null_mut(), tiny: null_mut() });
            }
        }
        None
    }
    unsafe fn open(&mut self, win: P) -> bool {
        self.close();
        let mut fmt = 0;
        eglGetConfigAttrib(self.d, self.cfg, 0x302E, &mut fmt);
        ANativeWindow_setBuffersGeometry(win, 0, 0, fmt);
        let s = eglCreateWindowSurface(self.d, self.cfg, win, [0x3038].as_ptr());
        if s.is_null() || eglMakeCurrent(self.d, s, s, self.ctx) == 0 {
            log!("EGL yüzeyi açılamadı: {:#x}", eglGetError());
            if !s.is_null() {
                eglDestroySurface(self.d, s);
            }
            ANativeWindow_release(win);
            return false;
        }
        (self.surf, self.win) = (s, win);
        true
    }
    unsafe fn close(&mut self) {
        if !self.surf.is_null() {
            eglMakeCurrent(self.d, null_mut(), null_mut(), null_mut());
            eglDestroySurface(self.d, self.surf);
            ANativeWindow_release(self.win);
            (self.surf, self.win) = (null_mut(), null_mut());
        }
    }
    /// Pencere açık değilken de çizilebilsin: küçük yüzey, olmazsa yüzeysiz bağlam
    unsafe fn hidden(&mut self) -> bool {
        if !self.surf.is_null() {
            return true;
        }
        if self.tiny.is_null() {
            self.tiny = eglCreatePbufferSurface(self.d, self.cfg, [0x3057, 1, 0x3056, 1, 0x3038].as_ptr());
        }
        eglMakeCurrent(self.d, self.tiny, self.tiny, self.ctx) != 0
    }
    unsafe fn size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        eglQuerySurface(self.d, self.surf, 0x3057, &mut w);
        eglQuerySurface(self.d, self.surf, 0x3056, &mut h);
        (w, h)
    }
}

extern "C" {
    fn tzset();
}

/// Dokunma olaylarıyla aynı saat (CLOCK_MONOTONIC), saniye.
pub fn now() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as f64 + t.tv_nsec as f64 * 1e-9
}

fn clock() -> Clock {
    unsafe {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t.tv_sec, &mut tm);
        Clock {
            hour: tm.tm_hour as u8,
            min: tm.tm_min as u8,
            sec: tm.tm_sec as u8,
            wday: tm.tm_wday as u8,
            day: tm.tm_mday as u8,
            month: tm.tm_mon as u8,
            epoch_ms: t.tv_sec as i64 * 1000 + t.tv_nsec as i64 / 1_000_000,
            offset: tm.tm_gmtoff as i32,
        }
    }
}

fn wants(app: &App) {
    WANT_WALL.store(app.cfg.photo_bg(), Ordering::Relaxed);
    WANT_PHOTOS.store(app.cfg.photos, Ordering::Relaxed);
    WANT_CALENDAR.store(app.cfg.calendar, Ordering::Relaxed);
}

unsafe fn renderer() -> Option<karo_gl::Renderer> {
    let g = glow::Context::from_loader_function(|n| CString::new(n).map_or(null_mut(), |c| eglGetProcAddress(c.as_ptr())));
    karo_gl::Renderer::new(g).map_err(|x| log!("gölgelendirici: {x}")).ok()
}
/// Çizim listesinin özeti: aynıysa şerit yeniden çizilmez.
fn print(cv: &Canvas) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let v = unsafe { std::slice::from_raw_parts(cv.verts.as_ptr() as *const u8, std::mem::size_of_val(&cv.verts[..])) };
    h.write(v);
    h.finish()
}

pub fn run(rx: Receiver<Msg>) {
    let Some(env) = jni::attach() else { return };
    store::boot_guard();
    let mut app = App::new(&store::read);
    wants(&app);
    store::work(Task::Start);

    let mut cv = Canvas::new();
    cv.fonts.system = [
        "Roboto-Light", "Roboto-Regular", "NotoNaskhArabicUI-Regular", "NotoNaskhArabic-Regular", "NotoSansHebrew-Regular",
        "NotoSansArmenian-Regular", "NotoSansGeorgian-Regular", "NotoSansDevanagariUI-Regular", "NotoSansThaiUI-Regular",
        "NotoSansSymbols-Regular-Subsetted",
    ]
    .iter()
    .map(|f| format!("/system/fonts/{f}.ttf"))
    .chain(["/system/fonts/NotoSansCJK-Regular.ttc".to_string()])
    .collect();

    let mut egl: Option<Egl> = None;
    let mut gl: Option<karo_gl::Renderer> = None;
    let (mut density, mut top, mut bottom, mut size) = (2.75f32, 0.0f32, 0.0f32, (0, 0));
    let (mut moving, mut dirty) = (false, true);
    let born = now();
    let mut healthy = false;
    let mut polled = born;
    let mut hosted = born;
    // Başka uygulamaların üstündeki çubuklar: son çizilenin özeti ve ölçüsü
    let mut strips = ([0u64; 2], None);
    loop {
        let shown = egl.as_ref().is_some_and(|e| !e.surf.is_null());
        // 1) Olayları al; hareket yoksa bir sonraki dakikaya/dönüşe kadar uyu.
        let mut acks = vec![];
        let first = if shown && (moving || dirty) {
            // Yalnız arka plan akıyorsa 30 kare/sn; dokunuş gelirse beklemeden sürer.
            if app.calm() && !dirty { rx.recv_timeout(Duration::from_millis(17)).ok() } else { rx.try_recv().ok() }
        } else {
            let mut wait = if shown { app.idle() } else { 3600.0 };
            if !shown && crate::over::geo().is_some() {
                // Her dakika başında saat değişir; gizli simgeler süresi dolunca kalkar.
                wait = (60.05 - clock().sec as f64).min(app.bar_rest(now())).max(0.03);
            }
            if sys::ime_on() {
                wait = wait.min(0.06);
            }
            if shown && host::active() {
                wait = wait.min(1.0);
            }
            if let Some(ms) = app.next_alarm(clock().epoch_ms) {
                wait = wait.min(ms as f64 / 1000.0 + 0.02);
            }
            match rx.recv_timeout(Duration::from_secs_f64(wait)) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => {
                    dirty = true;
                    unsafe { tzset() };
                    app.alarms(clock().epoch_ms);
                    if now() - polled > 55.0 {
                        polled = now();
                        store::work(Task::Phone);
                    }
                    None
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        for m in first.into_iter().chain(rx.try_iter()) {
            dirty = true;
            match m {
                Msg::Window(w) if egl.as_ref().is_some_and(|e| e.win as usize == w) => unsafe { ANativeWindow_release(w as P) },
                Msg::Window(w) => unsafe {
                    if egl.is_none() {
                        egl = Egl::new();
                    }
                    match egl.as_mut().map(|e| e.open(w as P)) {
                        Some(true) => {
                            if gl.is_none() {
                                gl = renderer();
                            }
                            size = (0, 0);
                        }
                        Some(false) => {}
                        None => {
                            log!("EGL başlatılamadı");
                            ANativeWindow_release(w as P);
                        }
                    }
                },
                // Başka bir WinKaroid penceresi kapanmış olabilir; yalnız çizilen pencere bırakılır.
                Msg::WindowGone(w, ack) => {
                    if let Some(e) = egl.as_mut().filter(|e| e.win as usize == w) {
                        unsafe { e.close() };
                    }
                    let _ = ack.send(());
                }
                Msg::Redraw(ack) => acks.push(ack),
                Msg::Metrics { density: d, top: t, bottom: b } => {
                    if (density, top, bottom) != (d, t, b) {
                        (density, top, bottom) = (d, t, b);
                        size = (0, 0);
                    }
                }
                Msg::Ui(e) => app.event(e),
                Msg::Bars => {}
            }
        }

        // 2) Çiz
        if let (Some(e), Some(r)) = (egl.as_ref().filter(|e| !e.surf.is_null()), &mut gl) {
            unsafe {
                let z = e.size();
                if z != size && z.0 > 0 {
                    size = z;
                    app.event(Event::Resize { w: z.0 as f32, h: z.1 as f32, density, top, bottom });
                }
                dirty = false;
                moving = app.frame(now(), clock(), &mut cv);
                r.draw(&mut cv, size.0, size.1);
                if eglSwapBuffers(e.d, e.surf) == 0 {
                    let err = eglGetError();
                    log!("eglSwapBuffers: {err:#x}");
                    if err == 0x300E {
                        // Bağlam kayboldu (sürücü sıfırlandı): sistem ana ekranı yeniden başlatır.
                        libc::_exit(0);
                    }
                    moving = false;
                }
            }
        }
        for a in acks {
            let _ = a.send(());
        }
        // Ana ekran önde değilse çubuklar başka uygulamanın üstünde çizilir.
        let front = egl.as_ref().is_some_and(|e| !e.surf.is_null());
        let geo = crate::over::geo().filter(|_| !front);
        if geo != strips.1 {
            strips = ([0; 2], geo);
        }
        if let Some(g) = geo {
            unsafe {
                if egl.is_none() {
                    egl = Egl::new();
                }
                if egl.as_mut().is_some_and(|e| e.hidden()) {
                    if gl.is_none() {
                        gl = renderer();
                    }
                    if let Some(r) = &mut gl {
                        for k in 0..2 {
                            let h = g.high[k];
                            if h <= 0 {
                                continue;
                            }
                            app.over(&mut cv, k == 1, g.w as f32, h as f32, store::density(), now(), clock(), crate::over::pressed());
                            let id = print(&cv);
                            if id != strips.0[k] {
                                match r.strip(&mut cv, g.w, h) {
                                    Some(px) => {
                                        strips.0[k] = id;
                                        crate::over::paint(k, g.w, h, px);
                                    }
                                    None => log!("çubuk ekran dışında çizilemedi"),
                                }
                            }
                        }
                    }
                }
            }
        }

        if sys::ime_on() {
            sys::ime_poll();
        }
        if host::active() && now() - hosted > 0.95 {
            hosted = now();
            host::poll();
        }
        // 3) İstekleri uygula
        for a in std::mem::take(&mut app.actions) {
            match a {
                Action::Save(name, s) => {
                    store::write(name, s.as_bytes());
                    wants(&app);
                }
                Action::Http(r) => sys::fetch(sys::Net::Text(r)),
                Action::NewsImage { slot, url } => sys::fetch(sys::Net::Image(slot, url)),
                Action::Update { full, sade } => sys::fetch(sys::Net::Update { full, sade }),
                Action::Measure(n) => sys::fetch(sys::Net::Measure(n)),
                Action::Web(c) => crate::web::run(c),
                Action::Media(c) => crate::media::run(c),
                Action::Radio(u, t) => crate::radio::play(u, t),
                Action::Alarms(s) => crate::activity::on_ui(move |e| crate::alarm::set(e, &s)),
                Action::RingEnd(later) => crate::activity::on_ui(move |e| crate::alarm::answer(e, later)),
                Action::PickTone(s) => crate::alarm::pick_tone(s),
                Action::Perm(b) => crate::perm::ask(b),
                Action::Global(k) => crate::over::global(k),
                Action::Bring(k) => crate::over::bring(k),
                Action::Over(a, b) => crate::over::want(a, b),
                Action::LockOn(on) => crate::guard::set(on),
                Action::Unlock => crate::guard::unlock(),
                Action::LockImage(n) => store::work(Task::LockImage(n)),
                Action::LockDaily(u) => sys::fetch(sys::Net::Lock(u)),
                Action::LockPick => sys::pick_as(true, sys::PICK_LOCK),
                Action::LockCamera => crate::activity::on_ui(crate::guard::camera),
                Action::Tracks => store::work(Task::Tracks),
                Action::UpdateNote(v, t) => crate::activity::on_ui(move |e| crate::guard::note(e, &v, &t)),
                Action::Locate => store::work(Task::Locate),
                Action::Alarm(a) => crate::activity::on_ui(move |e| crate::radio::alarm(e, &a)),
                Action::ShareText(t) => crate::activity::on_ui(move |e| {
                    crate::web::share(e, &t);
                }),
                Action::Paste => sys::paste(),
                Action::Copy(s) => sys::copy(s),
                Action::Providers => store::work(Task::Providers),
                Action::NetTest => store::work(Task::NetTest),
                Action::Shortcuts(id) => store::work(Task::Shortcuts(id)),
                Action::HostAdd(p) => host::add(p),
                Action::HostDraw { id, w, h } => host::draw(id, w, h),
                Action::HostTap { id, x, y } => host::tap(id, x, y),
                Action::HostKeep(v) => host::keep(v),
                Action::HostShow(v) => host::show(v),
                Action::Ime(t) => sys::ime(t),
                Action::PickWall | Action::PickPhotos => {
                    wants(&app);
                    sys::pick(a == Action::PickPhotos);
                }
                Action::PickContact(uid) => sys::pick_contact(uid),
                Action::NeedCalendar => {
                    wants(&app);
                    sys::ask("android.permission.READ_CALENDAR");
                }
                Action::Bars { dark, status, nav } => sys::set_bars(dark, status, nav),
                other => env.scope(|| sys::act(&env, other)),
            }
        }
        if !healthy && now() - born > 15.0 {
            healthy = true;
            store::write("acilis", b"0");
        }
    }
}
