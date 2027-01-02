//! Arayüzü telefonsuz, masaüstünde (Mesa/EGL ile) çalıştırıp ekran görüntüsü alır.
//! Kullanım: cargo run -p karo-preview -- <çıktı klasörü>
use glow::HasContext;
use karo_core::app::{Hit, Page, Set};
use karo_core::widgets::W;
use karo_core::*;
use karo_gl::Renderer;
use std::collections::HashMap;
use std::ffi::{c_void, CString};

type P = *mut c_void;
const W: i32 = 1080;
const H: i32 = 2340;

unsafe fn gl() -> (libloading::Library, glow::Context, Target) {
    let l = libloading::Library::new("libEGL.so.1").expect("libEGL (Mesa) gerekli");
    macro_rules! f { ($n:literal, $t:ty) => { *l.get::<$t>($n).unwrap() }; }
    let gpa = f!(b"eglGetProcAddress", unsafe extern "C" fn(*const i8) -> P);
    let gpd: unsafe extern "C" fn(i32, P, *const i32) -> P = std::mem::transmute(gpa(c"eglGetPlatformDisplayEXT".as_ptr()));
    // EGL_PLATFORM_SURFACELESS_MESA: pencere gerekmez
    let d = gpd(0x31DD, std::ptr::null_mut(), [0x3038].as_ptr());
    let init = f!(b"eglInitialize", unsafe extern "C" fn(P, *mut i32, *mut i32) -> u32);
    assert_eq!(init(d, &mut 0, &mut 0), 1, "eglInitialize");
    let choose = f!(b"eglChooseConfig", unsafe extern "C" fn(P, *const i32, *mut P, i32, *mut i32) -> u32);
    let (mut c, mut n) = (std::ptr::null_mut(), 0);
    choose(d, [0x3033, 1, 0x3040, 0x40, 0x3038].as_ptr(), &mut c, 1, &mut n);
    let ctx = f!(b"eglCreateContext", unsafe extern "C" fn(P, P, P, *const i32) -> P)(d, c, std::ptr::null_mut(), [0x3098, 3, 0x3038].as_ptr());
    let no = std::ptr::null_mut();
    assert_eq!(f!(b"eglMakeCurrent", unsafe extern "C" fn(P, P, P, P) -> u32)(d, no, no, ctx), 1);
    let load = || glow::Context::from_loader_function(|n| gpa(CString::new(n).unwrap().as_ptr()));
    let g = load();
    // Telefondaki gibi 4x kenar yumuşatma: çoklu örneklemeli tampona çizilir, sonra çözülür.
    let make = |samples: i32| {
        let (f, r) = (g.create_framebuffer().unwrap(), g.create_renderbuffer().unwrap());
        g.bind_renderbuffer(glow::RENDERBUFFER, Some(r));
        g.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::RGBA8, W, H);
        g.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
        g.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(r));
        assert_eq!(g.check_framebuffer_status(glow::FRAMEBUFFER), glow::FRAMEBUFFER_COMPLETE);
        f
    };
    let flat = make(0);
    let msaa = make(4);
    (l, load(), Target { g, msaa, flat })
}

struct Target {
    g: glow::Context,
    msaa: glow::Framebuffer,
    flat: glow::Framebuffer,
}

struct Sim {
    app: App,
    cv: Canvas,
    r: Renderer,
    target: Target,
    t: f64,
    out: String,
    worst: f64,
    log: Vec<Action>,
    hold: Option<(u8, u8)>,
}
impl Sim {
    fn write(&mut self, s: &str) {
        for c in s.chars() {
            self.key(if c == ' ' { app::Key::Space } else { app::Key::Ch(c) });
        }
    }
    fn key(&mut self, k: app::Key) {
        self.poke(Hit::Key(k));
    }
    /// Ekrandaki öğeye dokunur
    fn poke(&mut self, h: Hit) {
        let p = self.find(h);
        self.tap(p.0, p.1);
    }
    fn press(&mut self, s: Set) {
        self.poke(Hit::Set(s));
    }
    /// Ekranda görünmese de ayarı uygular
    fn setting(&mut self, s: Set) {
        self.app.tap(Hit::Set(s));
        self.run(0.05);
    }
    fn go(&mut self, s: Set) {
        self.setting(s);
        self.run(0.9);
    }
    fn widget(&mut self, w: W) -> (f32, f32) {
        let id = format!("karo:w:{}", w.key());
        self.show(&id);
        self.tile(&id)
    }
    fn clock(&self) -> Clock {
        // 30 Aralık 2026 09:41 (UTC+3), saniyeler akar
        let ms = 1_798_612_860_000 + (self.t * 1000.0) as i64;
        let local = ms / 1000 + 10_800;
        let (h, m, sec) = (local / 3600 % 24, local / 60 % 60, local % 60);
        let (h, m) = self.hold.unwrap_or((h as u8, m as u8));
        Clock { hour: h, min: m, sec: sec as u8, wday: 3, day: 30, month: 11, epoch_ms: ms, offset: 10_800 }
    }
    fn run(&mut self, secs: f64) {
        let end = self.t + secs;
        while self.t < end {
            self.t += 1.0 / 60.0;
            let b = std::time::Instant::now();
            self.app.frame(self.t, self.clock(), &mut self.cv);
            self.worst = self.worst.max(b.elapsed().as_secs_f64());
            for a in self.app.actions.drain(..) {
                if !matches!(a, Action::Save(..) | Action::Haptic) {
                    self.log.push(a);
                }
            }
        }
        unsafe {
            self.r.draw(&mut self.cv, W, H);
            assert_eq!(self.r.error(), 0);
        }
    }
    fn shot(&mut self, name: &str) {
        self.run(0.001);
        let px = unsafe {
            let Target { g, msaa, flat } = &self.target;
            g.disable(glow::SCISSOR_TEST);
            g.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(*msaa));
            g.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(*flat));
            g.blit_framebuffer(0, 0, W, H, 0, 0, W, H, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(*flat));
            let px = self.r.read(W, H);
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(*msaa));
            px
        };
        let mut v = Vec::with_capacity(px.len());
        for row in px.chunks((W * 4) as usize).rev() {
            v.extend_from_slice(row);
        }
        let f = std::fs::File::create(format!("{}/{name}.png", self.out)).unwrap();
        let mut e = png::Encoder::new(f, W as u32, H as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&v).unwrap();
        println!("{name}: {} köşe, {} çizim", self.cv.verts.len(), self.cv.batches.len());
    }
    fn ev(&mut self, kind: Touch, x: f32, y: f32) {
        self.app.event(Event::Touch { kind, x, y, t: self.t });
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.ev(Touch::Down, x, y);
        self.run(0.05);
        self.ev(Touch::Up, x, y);
        self.run(0.02);
    }
    fn swipe(&mut self, a: (f32, f32), b: (f32, f32), secs: f64, up: bool) {
        self.ev(Touch::Down, a.0, a.1);
        let n = (secs * 60.0) as i32;
        for i in 1..=n {
            self.run(0.01);
            let f = i as f32 / n as f32;
            self.ev(Touch::Move, a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        }
        if up {
            self.ev(Touch::Up, b.0, b.1);
        }
    }
    fn show(&mut self, id: &str) {
        let y = self.app.tiles.iter().find(|t| t.app() == Some(id)).and_then(|t| t.at).expect(id).1;
        self.app.start.to(y - H as f32 / 2.0);
        self.run(0.9);
    }
    fn find(&self, want: app::Hit) -> (f32, f32) {
        let r = self.cv.hits.iter().rev().find(|h| h.1 == want).unwrap_or_else(|| panic!("{want:?} ekranda yok")).0;
        (r.cx(), r.cy())
    }
    fn tile(&self, id: &str) -> (f32, f32) {
        let all = self.app.tiles.iter().chain(self.app.tiles.iter().filter_map(|t| t.kids()).flatten());
        let u = all.into_iter().find(|t| t.app() == Some(id)).expect(id).uid;
        self.find(app::Hit::Tile(u))
    }
}

/// Uydurma uygulama simgeleri: gerçek marka kullanılmaz. Gerçek simgelerle aynı yoldan (iconproc) geçer.
fn icon(id: &str, k: u32) -> IconImage {
    use karo_core::iconproc::{adaptive, LAYER};
    let n = LAYER as i32;
    let layer = |f: &dyn Fn(f32, f32) -> [u8; 4]| -> Vec<u8> { (0..n * n).flat_map(|i| f((i % n - n / 2) as f32, (i / n - n / 2) as f32)).collect() };
    let shape = |x: f32, y: f32| {
        let d = x.hypot(y);
        match k % 4 {
            0 => d < 60.0 && (d > 36.0 || x > 0.0),
            1 => x.abs() + y.abs() < 66.0 && x.abs() + y.abs() > 26.0,
            2 => y.abs() < 56.0 && x.abs() < (y + 66.0) / 2.0,
            _ => (x.abs() < 20.0 || y.abs() < 20.0) && d < 64.0,
        }
    };
    let solid = [[0x25, 0xb3, 0x5f], [0x35, 0x5c, 0xc9], [0x1b, 0x1b, 0x1b], [0x7a, 0x45, 0xb0]][(k / 5) as usize % 4];
    let (fg, bg): (Vec<u8>, Vec<u8>) = match k % 5 {
        // Renkli düz zemin, beyaz şekil
        0 => (layer(&|x, y| if shape(x, y) { [255; 4] } else { [0; 4] }), layer(&|_, _| [solid[0], solid[1], solid[2], 255])),
        // Beyaz zemin, kırmızı şekil
        1 => (layer(&|x, y| if shape(x, y) { [228, 30, 36, 255] } else { [0; 4] }), layer(&|_, _| [255; 4])),
        // Geçişli zemin, beyaz şekil
        2 => (
            layer(&|x, y| if shape(x, y) { [255; 4] } else { [0; 4] }),
            layer(&|x, y| {
                let (u, v) = (x / 288.0 + 0.5, y / 288.0 + 0.5);
                [(110.0 + 145.0 * v) as u8, (60.0 + 110.0 * v * (1.0 - u)) as u8, (190.0 - 130.0 * v + 40.0 * u) as u8, 255]
            }),
        ),
        // Beyaz zemin, çok renkli şekil
        3 => (
            layer(&|x, y| if !shape(x, y) { [0; 4] } else if x < 0.0 { [30, 130, 230, 255] } else if y < 0.0 { [245, 180, 20, 255] } else { [40, 170, 90, 255] }),
            layer(&|_, _| [255; 4]),
        ),
        // Desenli zemin
        _ => (
            layer(&|x, y| if shape(x, y) { [255, 240, 200, 255] } else { [0; 4] }),
            layer(&|x, y| if ((x + y) / 18.0).rem_euclid(2.0) < 1.0 { [30, 60, 90, 255] } else { [200, 80, 40, 255] }),
        ),
    };
    let p = adaptive(&fg, &bg);
    IconImage { id: id.into(), rgba: p.rgba, mono: p.mono, full: p.full, color: p.color, grad: p.grad, tone: p.tone }
}

/// Başka bir uygulamanın widget'ı gibi görünen örnek resim (beyaz kart, koyu yazı, renkli düğme)
fn foreign(w: i32, h: i32) -> Image {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let inside = x > 12 && y > 12 && x < w - 12 && y < h - 12;
            let line = |a: i32, k: f32| (y - a).abs() < 9 && x > 50 && (x as f32) < w as f32 * k && x / 14 % 5 != 4;
            let disc = ((x - w + 90).pow(2) + (y - h / 2).pow(2)) < 46 * 46;
            rgba.extend(match () {
                _ if !inside => [0, 0, 0, 0],
                _ if disc => [30, 180, 90, 255],
                _ if line(60, 0.6) || line(100, 0.5) => [35, 35, 35, 255],
                _ if line(h - 60, 0.4) => [130, 130, 130, 255],
                _ => [250, 250, 250, 255],
            });
        }
    }
    Image { w: w as u32, h: h as u32, rgba }
}

const RSS: &str = r#"<rss><channel>
<item><title>Boğaz hattına iki yeni vapur ekleniyor, sefer saatleri yenilendi</title><link>https://ornek.test/1</link><imageUrl>https://ornek.test/1.jpg</imageUrl><pubDate>Wed, 30 Dec 2026 09:20:00 +0300</pubDate></item>
<item><title>Kütüphaneler yılbaşında da açık olacak</title><link>https://ornek.test/2</link><imageUrl>https://ornek.test/2.jpg</imageUrl><pubDate>Wed, 30 Dec 2026 08:40:00 +0300</pubDate></item>
<item><title>Kuzey ilçelerinde kar bekleniyor, ekipler hazır</title><link>https://ornek.test/3</link><pubDate>Wed, 30 Dec 2026 07:10:00 +0300</pubDate></item>
<item><title>Genç satranççılar finalde</title><link>https://ornek.test/4</link><imageUrl>https://ornek.test/4.jpg</imageUrl><pubDate>Wed, 30 Dec 2026 06:00:00 +0300</pubDate></item>
<item><title>Eski tren istasyonu müze oldu</title><link>https://ornek.test/5</link><pubDate>Tue, 29 Dec 2026 21:00:00 +0300</pubDate></item>
<item><title>Bahar festivali için başvurular başladı, son gün 15 Ocak</title><link>https://ornek.test/6</link><imageUrl>https://ornek.test/6.jpg</imageUrl><pubDate>Tue, 29 Dec 2026 18:00:00 +0300</pubDate></item>
</channel></rss>"#;

fn picture(w: u32, h: u32, seed: f32) -> Image {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let hill = 0.62 + 0.10 * (u * 7.0 + seed).sin() + 0.05 * (u * 17.0 + seed * 2.0).sin();
            let sun = ((u - 0.68).powi(2) + ((v - 0.33) * h as f32 / w as f32).powi(2)).sqrt();
            let c = if v > hill + 0.12 { [0.08, 0.17, 0.25] } else if v > hill { [0.16, 0.33, 0.42] } else if sun < 0.09 { [1.0, 0.86, 0.6] } else { [0.95 - v * 0.6, 0.55 - v * 0.2 + seed * 0.05, 0.42 + v * 0.35] };
            rgba.extend(c.map(|k: f32| (k.clamp(0.0, 1.0) * 255.0) as u8));
            rgba.push(255);
        }
    }
    Image { w, h, rgba }
}

fn n_(c: u32) -> Notif {
    Notif { count: c, title: "Ece".into(), text: "Cumartesi iskelede buluşalım mı?".into(), when: 5, media: false }
}

/// Örnek hava yanıtı (Open-Meteo biçiminde)
fn weather(code: u8) -> String {
    let h = |f: &dyn Fn(usize) -> String| (0..48).map(f).collect::<Vec<_>>().join(",");
    let d = |f: &dyn Fn(usize) -> String| (0..7).map(f).collect::<Vec<_>>().join(",");
    let day = |i: usize| if i < 2 { format!("2026-12-{}", 30 + i) } else { format!("2027-01-0{}", i - 1) };
    format!(
        r#"{{"current":{{"time":"2026-12-30T09:30","temperature_2m":8.4,"apparent_temperature":5.1,"relative_humidity_2m":81,"wind_speed_10m":14.2,"weather_code":{code},"is_day":1}},
        "hourly":{{"time":[{}],"temperature_2m":[{}],"weather_code":[{}],"precipitation_probability":[{}]}},
        "daily":{{"time":[{}],"weather_code":[{}],"temperature_2m_max":[{}],"temperature_2m_min":[{}],"precipitation_probability_max":[{}],"sunrise":["2026-12-30T08:27"],"sunset":["2026-12-30T17:58"],"uv_index_max":[1.6]}}}}"#,
        h(&|i| format!("\"2026-12-{}T{:02}:00\"", 30 + i / 24, i % 24)),
        h(&|i| format!("{:.1}", 8.0 + 4.0 * ((i as f32 - 9.0) / 4.0).sin())),
        h(&|i| [61, 3, 2, 0, 80][i / 2 % 5].to_string()),
        h(&|i| (i * 13 % 90).to_string()),
        d(&|i| format!("\"{}\"", day(i))),
        d(&|i| [61, 3, 0, 71, 95, 2, 45][i].to_string()),
        d(&|i| (9 + i * 3 % 5).to_string()),
        d(&|i| (i as i32 % 4 - 1).to_string()),
        d(&|i| (i * 17 % 90).to_string()),
    )
}

/// Açık uygulamalara bakıp dönünce ve pil azken kutucuklar dönmeye devam etmeli.
fn life(s: &mut Sim) {
    let turns = |s: &mut Sim, secs: usize| {
        let mut n = 0;
        for _ in 0..secs * 10 {
            s.run(0.1);
            n += s.app.tiles.iter().any(|t| t.flip > 0.0 && t.flip < 1.0) as usize;
        }
        n
    };
    // Az şarjda kendiliğinden açılan tasarruf modu kutuları bilerek durdurur; burada kapalı.
    s.app.cfg.eco_auto = false;
    let first = turns(s, 25);
    assert!(first > 5, "önce: {first}");
    for low in [false, true] {
        for how in 0..3 {
            s.app.event(Event::Pause);
            if how != 1 {
                s.app.event(Event::Stop);
            }
            s.run(1.0);
            // Son durumda "devam" haberi hiç gelmez, yalnız odak gelir.
            s.app.event(if how == 2 { Event::Focus } else { Event::Resume });
            if low {
                s.app.event(Event::Phone(Phone { battery: 9, ..Phone::default() }));
            }
            let n = turns(s, 25);
            assert!(n > 5, "dönüş {how}, pil az {low}: {n}");
        }
    }
    s.app.event(Event::Phone(Phone { battery: 82, charging: true, ..Phone::default() }));
    println!("dönüş ve az pil sınaması tamam");
}

/// 3.2: yeni kutular, efektler ve kutu geçişinin yarım kalmaması
fn news32(s: &mut Sim) {
    use karo_core::grid::Size;
    use karo_core::widgets::info;
    s.app.city = Some(("İstanbul, Türkiye".into(), 41.0082, 28.9784));
    s.setting(Set::Pick(app::Pick::Ime, 0));
    let all = [W::Prayer, W::PrayerLeft, W::Special, W::Games, W::Deals, W::Tube, W::Coins, W::Headline, W::Quake, W::Proverb,
        W::ClockWeather, W::Panorama, W::FlipClock, W::StackClock, W::PhotoClock, W::DayLine, W::YearDots, W::TempCurve, W::RainBars, W::AirQ, W::BatteryGraph, W::Hub, W::Rhythm, W::Gold, W::OnThisDay, W::Trend];
    for w in all {
        let i = W::ALL.iter().position(|x| *x == w).unwrap();
        s.setting(Set::Add(i));
        if w == W::Tube {
            s.run(0.3);
            s.app.event(Event::Paste("@deneme".into()));
            s.key(app::Key::Enter);
        }
        s.run(0.4);
        s.app.event(Event::Home);
        s.run(0.3);
    }
    // Bir günlük pil ve kullanım geçmişi
    let now = s.clock().epoch_ms;
    s.app.live.battery = (0..48).map(|i| (now - (48 - i) * 1_800_000, if i < 14 { 60 - i * 2 } else if i < 20 { 32 + (i - 14) * 11 } else { 100 - (i - 20) } as u8, (14..20).contains(&i))).collect();
    s.app.event(Event::Phone(Phone { battery: 71, ..s.app.phone }));
    for (k, id) in s.app.apps.iter().take(5).map(|x| x.id.clone()).collect::<Vec<_>>().into_iter().enumerate() {
        s.app.live.hours.insert(id, std::array::from_fn(|h| if h < 7 { 0 } else { (6.0 + 5.0 * ((h as f32 - 9.0 + k as f32) * 0.55).sin()) as u16 + if h == 21 { 5 } else { 0 } }));
    }
    s.run(0.2);
    let tags: Vec<u8> = s.log.iter().filter_map(|a| if let Action::Http(r) = a { Some(r.tag) } else { None }).collect();
    for t in (info::NET_GAMES..=info::NET_TUBE).chain(info::NET_AIR..=info::NET_SILVER) {
        assert!(tags.contains(&t), "istek yok: {t}");
        // Hata ekranda söylenir, sonra yeniden denenir.
        s.app.event(Event::Http { tag: t, body: Err("HTTP 500".into()) });
    }
    s.run(0.5);
    let offer = |a: &str, b: &str| format!(r#"[{{"promotionalOffers":[{{"startDate":"{a}T16:00:00.000Z","endDate":"{b}T16:00:00.000Z","discountSetting":{{"discountPercentage":0}}}}]}}]"#);
    let game = |n: &str, now: &str, next: &str| format!(r#"{{"title":"{n}","productSlug":"x","keyImages":[{{"type":"Thumbnail","url":"https://ornek.test/{n}.jpg"}}],"promotions":{{"promotionalOffers":{now},"upcomingPromotionalOffers":{next}}}}}"#);
    let body = format!(
        r#"{{"data":{{"Catalog":{{"searchStore":{{"elements":[{},{}]}}}}}}}}"#,
        game("Fener Adası", &offer("2026-12-29", "2027-01-05"), "[]"),
        game("Buz Treni", "[]", &offer("2027-01-05", "2027-01-12"))
    );
    s.app.event(Event::Http { tag: info::NET_GAMES, body: Ok(body) });
    s.app.event(Event::Http { tag: info::NET_STEAM_FREE, body: Ok(r#"{"items":[{"name":"Küçük Çiftlik","logo":"https://ornek.test/apps/12/a.jpg"}]}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_DEALS, body: Ok(r#"{"specials":{"items":[{"id":1,"name":"Ova Macerası 2","discount_percent":75,"final_price":1499,"currency":"USD","header_image":"https://ornek.test/h.jpg"},{"id":2,"name":"Yıldız Yolu","discount_percent":40,"final_price":599,"currency":"USD","header_image":"https://ornek.test/i.jpg"}]}}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_COINS, body: Ok(r#"{"bitcoin":{"usd":97123,"try":4123456,"usd_24h_change":1.25},"ethereum":{"usd":3412.5,"try":144000,"usd_24h_change":-2.4},"solana":{"usd":190.12,"try":8000,"usd_24h_change":0.3},"ripple":{"usd":2.1,"try":90,"usd_24h_change":4.0}}"#.into()) });
    let page = "<meta property=\"og:title\" content=\"Deneme Kanalı\">channel_id=UCabc\">{\"content\":\"12,4\u{a0}B abone\"},{\"content\":\"187 video\"}";
    s.app.event(Event::Http { tag: info::NET_TUBE, body: Ok(page.into()) });
    s.app.event(Event::Http { tag: info::NET_TUBE_FEED, body: Ok("<entry><yt:videoId>ab</yt:videoId><title>Yeni bölüm: kış hazırlığı</title><media:starRating count=\"540\"/><media:statistics views=\"12345\"/></entry>".into()) });
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    s.app.event(Event::Http { tag: 1, body: Ok(r#"{"base":"EUR","date":"2026-12-29","rates":{"USD":1.17,"TRY":52.4,"GBP":0.87,"JPY":183.0}}"#.into()) });
    s.app.event(Event::Photos(vec![picture(768, 500, 1.0), picture(600, 768, 2.0), picture(700, 700, 3.0)]));
    s.app.event(Event::Http { tag: info::NET_AIR, body: Ok(r#"{"current":{"european_aqi":43,"pm2_5":20.9,"pm10":27.5}}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_GOLD, body: Ok(r#"{"price":3554.28}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_SILVER, body: Ok(r#"{"price":42.0}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_DAY, body: Ok(r#"{"events":[{"text":"Manhattan ile Brooklyn'i bağlayan Manhattan Köprüsü trafiğe açıldı.","year":1909,"pages":[{"thumbnail":{"source":"https://ornek.test/kopru.jpg"}}]},{"text":"Deneme olayı.","year":1963,"pages":[]}]}"#.into()) });
    s.app.event(Event::Http { tag: info::NET_TREND, body: Ok(r#"{"mostread":{"articles":[{"title":"Ediz_Gürel","normalizedtitle":"Ediz Gürel","views":6960,"description":"Türk satranç oyuncusu","thumbnail":{"source":"https://ornek.test/s.jpg"}},{"title":"Cem Sultan","views":6957,"description":"II. Bayezid'in kardeşi"},{"title":"Eskipazar","views":3239,"description":"Karabük ilçesi"},{"title":"Magnus Carlsen","views":3229,"description":"Norveçli satranç büyükustası"},{"title":"Kutup ışığı","views":3100,"description":"Gökyüzündeki doğal ışıma"}]}}"#.into()) });
    s.app.event(Event::Http { tag: 5, body: Ok(r#"[{"location":"Ege Denizi","latitude":"35.6","longitude":"26.7","magnitude":"4.1","date":"2026-12-30T06:25:46"}]"#.into()) });
    for i in 0..s.app.live.sources.len().min(5) as u8 {
        s.app.event(Event::Http { tag: 32 + i, body: Ok(RSS.into()) });
    }
    for w in [W::Games, W::Deals, W::Headline, W::OnThisDay, W::Trend] {
        s.widget(w);
    }
    let img: Vec<(u8, String)> = s.log.iter().filter_map(|a| if let Action::NewsImage { slot, url } = a { Some((*slot, url.clone())) } else { None }).collect();
    assert!(img.iter().any(|x| x.1.contains("Fener") || x.1.contains("apps/12")));
    for (k, (slot, url)) in img.into_iter().enumerate() {
        s.app.event(Event::NewsImage { slot, url, image: Some(picture(480, 270, k as f32)) });
    }
    for (k, w) in [(0, W::Prayer), (1, W::Games), (2, W::Quake), (3, W::ClockWeather), (4, W::StackClock), (5, W::YearDots), (6, W::BatteryGraph), (7, W::OnThisDay)] {
        s.widget(w);
        s.shot(&format!("6{k}-yeni"));
    }
    // Büyük boylar
    let us: Vec<u32> = s.app.tiles.iter().filter(|t| t.app().and_then(W::parse).is_some_and(|w| all.contains(&w))).map(|t| t.uid).collect();
    for (k, z) in [Size::Large, Size::Small, Size::Bar].into_iter().enumerate() {
        for u in &us {
            s.app.open(Page::Tile(*u));
            s.setting(Set::Size(z));
        }
        s.app.event(Event::Home);
        s.run(0.5);
        s.widget(if k == 0 { W::PrayerLeft } else { W::Tube });
        s.shot(&format!("7{k}-boylar"));
        s.widget(W::FlipClock);
        s.shot(&format!("7{k}-boylar-3"));
        s.widget(W::Hub);
        s.shot(&format!("7{k}-boylar-2"));
    }
    // Kutuya özel görünüm: kaydedilir, yeniden açılınca durur
    let u = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:saathava")).unwrap().uid;
    s.go(Set::Go(Page::Tile(u)));
    s.setting(Set::Size(Size::Wide));
    for (k, v) in [(0, 2), (2, 3), (3, 1), (4, 1)] {
        s.setting(Set::Look(k, v));
    }
    s.run(0.8);
    s.swipe((500.0, 2000.0), (500.0, 500.0), 0.3, true);
    s.run(1.0);
    s.shot("79-kutu-gorunumu");
    let saved = karo_core::grid::save(&s.app.tiles);
    assert!(saved.contains("L\t20311"));
    assert_eq!(karo_core::grid::load(&saved, &mut 0, 4).unwrap().iter().find(|t| t.look != [0; 5]).unwrap().look, [2, 0, 3, 1, 1]);
    s.app.event(Event::Home);
    s.run(0.5);
    s.widget(W::ClockWeather);
    s.shot("79-kutu-gorunumu-2");
    // Hangi efekt seçilirse seçilsin duran kutu ya ön ya arka yüzünü tam gösterir.
    for f in 0..7 {
        s.setting(Set::Pick(app::Pick::Flip, f));
        for t in s.app.tiles.iter_mut() {
            (t.flip, t.flip_to, t.next_flip) = (1.0, 1.0, s.t + 60.0);
        }
        s.run(0.2);
        s.app.start.to(0.0);
        s.run(0.6);
        s.shot(&format!("8{f}-arka-yuz"));
    }
    s.setting(Set::Pick(app::Pick::Flip, 2));
    // Uygulama animasyonları, uçuşan efektler ve yeni arka planlar
    s.setting(Set::Pick(app::Pick::AppFx, 2));
    for k in 1..=8 {
        s.setting(Set::Pick(app::Pick::Fx, k));
        s.setting(Set::Pick(app::Pick::Bg, if k < 6 { 5 + k } else { 1 }));
        s.ev(Touch::Down, 500.0, 1900.0);
        s.ev(Touch::Cancel, 500.0, 1900.0);
        s.run(1.3);
        s.setting(Set::Pick(app::Pick::TapFx, k % 4));
        s.shot(&format!("9{k}-efekt"));
    }
    s.go(Set::Go(Page::Back));
    s.shot("99-arka-plan-ayari");
    s.app.event(Event::NotifAccess(false));
    s.app.event(Event::NotifLock(Some(1)));
    s.go(Set::Go(Page::System));
    s.shot("99-izin");
    s.app.event(Event::NotifAccess(true));
    s.go(Set::Go(Page::Gallery));
    s.app.event(Event::Home);
    s.run(1.0);
    println!("3.2 sınaması tamam; en uzun kare {:.2} ms", s.worst * 1000.0);
}

/// 3.0 özellikleri
fn extras(s: &mut Sim) {
    use karo_core::grid::{self, Size};
    // Her hazır düzen
    for k in 0..karo_core::layouts::COUNT as u8 {
        s.setting(Set::Layout(k));
        s.run(1.4);
        assert_eq!(grid::holes(&s.app.tiles, 4), 0);
        s.shot(&format!("60-duzen{k}"));
        s.app.start.to(1700.0);
        s.run(1.2);
        s.shot(&format!("60-duzen{k}b"));
    }
    s.app.cfg = karo_core::settings::Settings::default();
    s.setting(Set::Layout(2));
    s.run(1.2);

    // Boyutlandırma: tutamaçtan çek, komşular düzgün kalsın, geri al
    let u = s.tile("karo:r:mesaj");
    s.ev(Touch::Down, u.0, u.1);
    s.run(0.6);
    s.ev(Touch::Up, u.0, u.1);
    s.run(0.6);
    s.shot("61-duzenleme");
    let id = s.app.edit.unwrap();
    let place = |s: &Sim| s.app.tiles.iter().map(|t| (t.uid, t.col, t.row, t.size)).collect::<Vec<_>>();
    let was = place(s);
    let h = s.find(Hit::Resize(id));
    let cell = s.app.geo().step();
    s.swipe(h, (h.0 - cell, h.1 + cell * 0.1), 0.3, false);
    s.run(0.3);
    s.shot("62-boyutlandirirken");
    assert_eq!(s.app.find(id).unwrap().size, Size(1, 2));
    s.ev(Touch::Move, h.0, h.1);
    s.run(0.2);
    assert_eq!(place(s), was, "aynı boya dönünce hiçbir şey oynamamış olmalı");
    s.ev(Touch::Move, h.0 + 10.0, h.1 + cell * 2.0);
    s.run(0.2);
    s.ev(Touch::Up, h.0 + 10.0, h.1 + cell * 2.0);
    s.run(0.6);
    assert_eq!(s.app.find(id).unwrap().size, Size(2, 4));
    s.shot("63-boyutlandi");
    s.poke(Hit::EditUndo);
    s.run(0.5);
    let strip = |v: Vec<(u32, i32, i32, Size)>| v.into_iter().map(|x| (x.1, x.2, x.3)).collect::<Vec<_>>();
    assert_eq!(strip(place(s)), strip(was.clone()), "geri al");
    s.poke(Hit::EditSize(Size(3, 2)));
    s.run(0.5);
    s.poke(Hit::EditPack);
    s.run(0.6);
    s.shot("64-toparla");
    s.poke(Hit::EditDone);
    s.setting(Set::Layout(2));
    s.run(1.0);

    // Taşıma: iki orta boy yer değiştirir
    let (a, b) = (s.tile("karo:r:mesaj"), s.tile("karo:r:galeri"));
    let of = |s: &Sim, id: &str| s.app.tiles.iter().find(|t| t.app() == Some(id)).map(|t| (t.col, t.row)).unwrap();
    let (pa, pb) = (of(s, "karo:r:mesaj"), of(s, "karo:r:galeri"));
    s.ev(Touch::Down, a.0, a.1);
    s.run(0.6);
    for i in 1..=30 {
        let f = i as f32 / 30.0;
        s.ev(Touch::Move, a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        s.run(0.01);
    }
    s.ev(Touch::Up, b.0, b.1);
    s.run(0.6);
    assert_eq!((of(s, "karo:r:mesaj"), of(s, "karo:r:galeri")), (pb, pa), "takas");
    s.app.event(Event::Home);
    s.run(1.0);

    // Zemin türleri
    for (k, n) in ["tema", "kendi", "beyaz", "siyah", "soluk", "akilli"].iter().enumerate() {
        s.setting(Set::Pick(app::Pick::Ground, k as u8));
        s.app.start.to(900.0);
        s.run(1.0);
        s.shot(&format!("65-zemin-{n}"));
    }
    s.app.event(Event::Home);
    s.run(0.8);

    // Sol sayfa; bilgi kutuları aynı verileri az önce istemiş olabilir
    (s.app.live.quake_at, s.app.live.news_at) = (0, 0);
    s.app.live.wait.clear();
    s.log.clear();
    s.swipe((250.0, 1500.0), (900.0, 1510.0), 0.12, true);
    s.run(0.6);
    s.shot("66-akis-yuklenirken");
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == 5 && r.url.contains("minmag=3"))));
    s.app.event(Event::Http { tag: 5, body: Ok(r#"[{"location":"Ege Denizi - [32.96 km] Çeşme (İzmir)","latitude":"37.98","longitude":"26.17","magnitude":"4.2","date":"2026-12-30T05:15:27"},{"location":"Sındırgı (Balıkesir)","latitude":"39.2","longitude":"28.2","magnitude":"3.1","date":"2026-12-30T02:01:10"}]"#.into()) });
    let asked: Vec<u8> = s.log.iter().filter_map(|a| if let Action::Http(r) = a { (r.tag >= 32).then_some(r.tag) } else { None }).collect();
    assert_eq!(asked.len(), 5, "açık beş kaynak sorulmalı");
    for t in asked {
        s.app.event(Event::Http { tag: t, body: if t == asked_last() { Err("HTTP 500".into()) } else { Ok(RSS.into()) } });
    }
    s.run(0.3);
    let shots: Vec<(u8, String)> = s.log.iter().filter_map(|a| if let Action::NewsImage { slot, url } = a { Some((*slot, url.clone())) } else { None }).collect();
    assert!(shots.len() >= 4);
    for (i, (slot, url)) in shots.into_iter().enumerate() {
        s.app.event(Event::NewsImage { slot, url, image: Some(picture(640, 360, i as f32)) });
    }
    s.run(0.5);
    s.shot("67-akis");
    s.swipe((500.0, 1900.0), (500.0, 700.0), 0.3, true);
    s.run(3.5);
    s.shot("68-akis-haber");
    s.log.clear();
    let p = s.cv.hits.iter().find(|h| matches!(h.1, Hit::News(_)) && h.0.cy() > 300.0 && h.0.cy() < 2000.0).unwrap().0;
    s.tap(p.cx(), p.cy());
    assert!(s.log.iter().any(|a| matches!(a, Action::OpenUrl(u, _) if u.contains("ornek.test"))));
    // Konu sekmesi ve haber dizilişi
    s.app.live.topic = 2;
    s.setting(Set::Pick(app::Pick::NewsLook, 1));
    s.run(0.8);
    s.shot("68b-akis-spor-liste");
    s.app.live.topic = 0;
    s.setting(Set::Pick(app::Pick::NewsLook, 0));
    s.app.feed.to(0.0);
    s.run(0.8);
    s.poke(Hit::Card(8));
    s.run(0.4);
    s.shot("69-kart-is");
    s.write("ekmek al");
    s.key(app::Key::Enter);
    s.app.event(Event::Back);
    s.run(0.4);
    s.app.feed.to(300.0);
    s.run(1.0);
    s.poke(Hit::Job(0));
    assert_eq!(karo_core::widgets::todos(&s.app.live.jobs), vec![(true, "Ekmek al")]);
    for k in 1..3 {
        s.setting(Set::Pick(app::Pick::FeedStyle, k));
        s.run(0.2);
        s.shot(&format!("69-akis-bicim{k}"));
    }
    s.setting(Set::Pick(app::Pick::FeedStyle, 0));
    s.app.feed.to(0.0);
    s.run(1.0);
    s.poke(Hit::Card(0));
    s.run(0.5);
    s.write("vapur");
    s.run(0.2);
    s.shot("69b-ara");
    s.poke(Hit::InputClear);
    s.write("vapur saatleri");
    s.key(app::Key::Enter);
    assert!(s.log.iter().any(|a| matches!(a, Action::OpenUrl(u, _) if u == "https://www.google.com/search?q=vapur%20saatleri")));
    s.app.event(Event::Home);
    s.run(1.0);

    // Yapay zekâ: önce asistan seçimi, sonra anahtarla kutucuk içinde yanıt
    s.setting(Set::Layout(5));
    s.run(1.0);
    let w = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:yz-sor")).unwrap().uid;
    s.setting(Set::Pick(app::Pick::Ai, 1));
    s.log.clear();
    s.poke(Hit::W(w, 1));
    s.run(0.4);
    s.shot("70a-sohbet-bos");
    s.write("deniz neden tuzlu");
    s.key(app::Key::Enter);
    s.run(0.2);
    assert!(s.log.iter().any(|a| matches!(a, Action::OpenUrl(u, _) if u.starts_with("https://claude.ai/new?q="))));
    s.setting(Set::AiKey);
    s.app.event(Event::Paste("deneme-anahtari-1234".into()));
    s.poke(Hit::InputOk);
    s.app.event(Event::Home);
    s.run(1.0);
    s.log.clear();
    s.poke(Hit::W(w, 1));
    s.run(0.4);
    s.write("deniz neden tuzlu");
    s.key(app::Key::Enter);
    s.run(0.4);
    s.shot("70-yz-bekliyor");
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == 4 && r.head.iter().any(|h| h.1 == "deneme-anahtari-1234"))));
    s.app.event(Event::Http { tag: 4, body: Ok(r#"{"content":[{"type":"text","text":"Yağmur kayalardaki mineralleri çözer, nehirler bunları denize taşır. Su buharlaşır ama tuz kalır; milyonlarca yılda birikir."}]}"#.into()) });
    s.run(0.4);
    s.shot("71-yz-yanit");
    s.write("peki goller");
    s.key(app::Key::Enter);
    let n = s.log.iter().filter_map(|a| if let Action::Http(r) = a { r.post.clone() } else { None }).next_back().unwrap_or_default();
    s.run(0.1);
    let last = s.log.iter().rev().find_map(|a| if let Action::Http(r) = a { r.post.clone() } else { None }).unwrap();
    assert!(last.matches("role").count() == 3 && last.contains("mineralleri"), "devam sorusu önceki konuşmayla gitmeli: {last} {n}");
    s.app.event(Event::Http { tag: 4, body: Err("HTTP 429 {\"error\":{\"message\":\"Çok fazla istek\"}}".into()) });
    s.run(0.3);
    s.shot("71b-yz-hata");
    s.app.event(Event::Home);
    s.run(1.0);
    s.shot("72-yz-kutucuk");
    s.setting(Set::Pick(app::Pick::Ai, 0));

    // Başka uygulamanın widget'ı
    s.log.clear();
    s.setting(Set::Hosts);
    assert!(s.log.contains(&Action::Providers));
    let p = Provider { id: "ornek.app1/.W#0".into(), app: "ornek.app1".into(), label: "Çalan şarkı".into(), w: 700, h: 300 };
    s.app.event(Event::Providers(vec![p.clone()]));
    s.run(0.6);
    s.shot("73-widget-sec");
    s.press(Set::Item(0));
    s.run(0.2);
    assert!(s.log.contains(&Action::HostAdd(p.clone())));
    s.app.event(Event::Hosted { id: 7, provider: p.clone() });
    s.app.event(Event::Hosted { id: 8, provider: p });
    let u = s.app.tiles.iter().find(|t| t.app() == Some("karo:h:8")).unwrap().uid;
    s.app.open(Page::Tile(u));
    s.setting(Set::Tune(1));
    s.app.event(Event::Back);
    s.app.start.to(9e9);
    s.run(1.4);
    for a in s.log.clone() {
        if let Action::HostDraw { id, w, h } = a {
            s.app.event(Event::HostImage { id, image: Some(foreign(w, h)) });
        }
    }
    s.run(0.6);
    s.shot("74-yabanci-widget");
    assert_eq!(s.app.live.hosts.len(), 2);
    s.log.clear();
    let p = s.tile("karo:h:7");
    s.tap(p.0, p.1);
    assert!(s.log.iter().any(|a| matches!(a, Action::HostTap { id: 7, x, y } if (x - 0.5).abs() < 0.02 && (y - 0.5).abs() < 0.02)));

    // Menü: harf şeridi, sürükleyip klasör yapma
    s.app.cfg = karo_core::settings::Settings::default();
    s.setting(Set::Pick(app::Pick::Menu, 0));
    s.setting(Set::Layout(0));
    s.swipe((900.0, 1200.0), (300.0, 1220.0), 0.12, true);
    s.run(1.0);
    s.ev(Touch::Down, 1058.0, 700.0);
    s.run(0.1);
    s.ev(Touch::Move, 1050.0, 1500.0);
    s.run(0.1);
    s.shot("78-harf-seridi");
    assert!(s.app.letter.is_some() && s.app.list.shown() > 200.0);
    s.ev(Touch::Up, 1050.0, 1500.0);
    s.setting(Set::Pick(app::Pick::Menu, 2));
    s.app.list.to(0.0);
    s.run(0.8);
    let on: Vec<usize> = s.app.rows.iter().filter_map(|r| if let app::Row::App(i) = r.1 { Some(i) } else { None }).collect();
    let (a, b, c) = (on[0], on[5], on[2]);
    let ids = [a, b, c].map(|i| s.app.apps[i].id.clone());
    let drag = |s: &mut Sim, from: usize, to: Hit, shot: Option<&str>| {
        let p = s.find(Hit::App(from));
        s.ev(Touch::Down, p.0, p.1);
        s.run(0.6);
        assert!(s.app.menu.is_some());
        s.ev(Touch::Move, p.0 + 60.0, p.1 + 30.0);
        s.run(0.3);
        let q = s.find(to);
        s.ev(Touch::Move, q.0, q.1);
        s.run(0.2);
        if let Some(n) = shot {
            s.shot(n);
        }
        s.ev(Touch::Up, q.0, q.1);
        s.run(0.5);
    };
    drag(s, a, Hit::App(b), Some("79-surukle"));
    s.shot("79b-grup-adi");
    s.app.event(Event::Text(String::new()));
    for _ in 0..20 {
        s.key(app::Key::Erase);
    }
    s.write("oyun");
    s.key(app::Key::Enter);
    s.run(0.5);
    s.shot("79c-klasor");
    assert_eq!((s.app.groups.get(&ids[0]), s.app.groups.get(&ids[1])), (Some(&"Oyun".to_string()), Some(&"Oyun".to_string())));
    s.app.event(Event::Back);
    s.run(0.6);
    drag(s, c, Hit::Stack(0), None);
    assert_eq!(s.app.groups.get(&ids[2]).map(String::as_str), Some("Oyun"));
    s.shot("79d-menu-klasorlu");
    let n = s.app.tiles.len();
    let d = s.app.rows.iter().find_map(|r| if let app::Row::App(i) = r.1 { Some(i) } else { None }).unwrap();
    drag(s, d, Hit::DropHome, None);
    assert!(s.app.tiles.len() >= n);
    s.app.event(Event::Home);
    s.run(1.0);

    // Efektler: her biri dönerken
    s.setting(Set::Layout(2));
    s.run(1.0);
    for k in 0..7u8 {
        s.setting(Set::Pick(app::Pick::Flip, k));
        for t in s.app.tiles.iter_mut() {
            (t.flip, t.flip_to, t.next_flip) = (0.0, 1.0, 1e9);
        }
        s.app.start.to(500.0);
        s.run(0.30);
        s.shot(&format!("8{k}-efekt"));
        s.run(0.8);
        if k == 3 {
            s.shot("83b-efekt-acik");
        }
    }
    s.setting(Set::Find);
    s.run(0.4);
    s.write("alfabe");
    s.run(0.2);
    s.shot("88-ayarda-ara");
    s.key(app::Key::Enter);
    s.run(0.4);
    assert_eq!(s.app.stack.last(), Some(&Page::Menu));
    s.app.event(Event::Home);
    s.run(0.8);

    // Klasik Android
    s.setting(Set::Layout(6));
    s.run(1.2);
    s.shot("75-klasik-ana");
    let n = s.find(Hit::NavHome);
    s.swipe((n.0, n.1), (n.0, n.1 - 700.0), 0.2, false);
    s.shot("76-klasik-acilirken");
    s.ev(Touch::Up, n.0, n.1 - 700.0);
    s.run(0.8);
    assert_eq!(s.app.page, 1.0);
    s.shot("77-klasik-cekmece");
    s.swipe((500.0, 800.0), (500.0, 1700.0), 0.2, true);
    s.run(1.0);
    assert_eq!(s.app.page, 0.0, "aşağı çekince kapanmalı");
    s.app.cfg = karo_core::settings::Settings::default();
    s.setting(Set::Layout(0));
    s.run(1.0);
}
fn asked_last() -> u8 {
    32 + 4
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "onizleme".into());
    std::fs::create_dir_all(&out).unwrap();
    let (_lib, gl, target) = unsafe { gl() };
    let r = unsafe { Renderer::new(gl) }.unwrap();
    let mut s = Sim { app: App::new(&|_| None), cv: Canvas::new(), r, target, t: 1.0, out, worst: 0.0, log: vec![], hold: None };
    s.app.event(Event::Resize { w: W as f32, h: H as f32, density: 2.75, top: 80.0, bottom: 0.0 });
    let sys = [
        ("com.android.contacts/com.android.contacts.activities.TwelveKeyDialer", "Telefon"), ("com.android.contacts/.PeopleActivity", "Kişiler"),
        ("com.android.mms/.Main", "Mesajlar"), ("com.android.camera/.Camera", "Kamera"), ("com.miui.gallery/.Main", "Galeri"),
        ("com.android.browser/.Main", "Tarayıcı"), ("com.android.settings/.Settings", "Ayarlar"), ("com.android.calendar/.Main", "Takvim"),
        ("com.android.deskclock/.Main", "Saat"), ("com.miui.calculator/.Main", "Hesap makinesi"), ("com.mi.android.globalFileexplorer/.Main", "Dosyalar"),
        ("com.miui.player/.Main", "Müzik"), ("com.miui.notes/.Main", "Notlar"), ("com.android.soundrecorder/.Main", "Ses kaydedici"),
        ("com.miui.fm/.Main", "FM radyo"), ("com.miui.securitycenter/.Main", "Güvenlik"),
    ];
    let third = ["Yazışma", "Şarkılık", "Çizim Defteri", "Haber Turu", "İğne İplik", "Ilgaz Hava", "Öğün", "Ufuk Harita", "Bankam", "Zıpla", "123 Say", "Gezi Günlüğü", "Podcast Kulübü", "Кино", "Çok uzun isimli bir uygulama örneği burada"];
    let store = std::env::args().nth(2).as_deref() == Some("vitrin-magaza");
    let en = std::env::args().nth(2).as_deref() == Some("vitrin");
    let sys_en = ["Phone", "Contacts", "Messages", "Camera", "Gallery", "Browser", "Settings", "Calendar", "Clock", "Calculator", "Files", "Music", "Notes", "Recorder", "FM radio", "Security"];
    let sys: Vec<(&str, &str)> = sys.iter().zip(sys_en).map(|(x, e)| (x.0, if en { e } else { x.1 })).collect();
    let third = if en {
        ["Chatter", "Songbook", "Sketchpad", "News Round", "Needle & Thread", "Peak Weather", "Mealtime", "Horizon Maps", "My Bank", "Hopper", "123 Count", "Travel Diary", "Podcast Club", "Field Guide", "Star Atlas"]
    } else {
        third
    };
    let mut apps: Vec<AppInfo> = sys.iter().map(|(i, l)| AppInfo { id: format!("{i}#0"), label: l.to_string(), system: true, installed: 1, cat: -1 }).collect();
    for (i, l) in third.iter().enumerate() {
        let installed = if i == 6 { 1_798_599_000_000 } else { 1 };
        apps.push(AppInfo { id: format!("ornek.app{i}/.Main#0"), label: l.to_string(), system: false, installed, cat: [4, 1, 7, 5, 0, -1][i % 6] });
    }
    s.app.event(Event::Apps(apps));
    s.app.event(Event::Icons((0..third.len()).map(|i| icon(&format!("ornek.app{i}/.Main#0"), i as u32)).collect()));
    let n = |c, t: &str, x: &str| Notif { count: c, title: t.into(), text: x.into(), when: c as i64, media: false };
    s.app.event(Event::Notifs(HashMap::from([
        ("com.android.mms".to_string(), n(2, "Annem", "Akşam yemeğe geliyor musun? Börek yaptım, soğutmadan gel.")),
        ("ornek.app0".to_string(), n(5, "Hafta sonu grubu", "Ece: Cumartesi 10'da iskelede buluşuyoruz")),
        ("com.android.server.telecom".to_string(), n(1, "Cevapsız arama", "Dayım")),
    ])));
    s.app.event(Event::Phone(Phone { battery: 82, charging: true, wifi: Some(3), cell: Some(3), saver: false }));
    s.app.event(Event::Device(Device { disk: (23_400, 118_000), ram: (1_420, 3_700), uptime: 183_000, volume: (9, 15), alarm: Some(s.clock().epoch_ms + 5 * 3_600_000), torch: false }));
    s.app.event(Event::Notifs(HashMap::new()));
    s.run(0.12);
    s.shot("01-acilis");
    s.run(1.2);
    s.shot("02-ilk-duzen");
    if store {
        return shopshow(&mut s);
    }
    if en {
        return showcase(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("dongu") {
        return life(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("cubuk") {
        return bar_test(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("kilit") {
        return lock_test(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("uygulamalar") {
        s.app.open(Page::Store);
        s.app.event(Event::Http { tag: 22, body: Ok(pack("catalog.json")) });
        s.run(0.5);
        for id in APPS {
            install(&mut s, id);
        }
        s.app.event(Event::Home);
        s.run(0.5);
        return more_test(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("magaza") {
        return shop50(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("afis") {
        return posters(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("tasarruf") {
        return saver44(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("stil") {
        return style43(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("guncel") {
        return about42(&mut s);
    }
    if std::env::args().nth(2).as_deref() == Some("yeni") {
        return news32(&mut s);
    }
    assert!(s.app.weather.is_none() && s.app.city.is_none());

    // Şehir seçimi: widget -> yazı -> arama yanıtı -> liste
    let w = s.widget(W::Now);
    s.tap(w.0, w.1);
    s.run(0.6);
    // Önce konum izni istenir; verilmezse şehir adı sorulur.
    assert!(s.log.contains(&Action::Perm(app::perm::PLACE)), "{:?}", s.log);
    s.app.event(Event::Perms(app::perm::EXACT));
    s.run(0.5);
    s.write("izmir");
    s.shot("03-sehir-yaz");
    s.key(app::Key::Enter);
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == 2)));
    s.app.event(Event::Http { tag: 2, body: Ok(r#"{"results":[{"name":"İzmir","latitude":38.41,"longitude":27.13,"country":"Türkiye"},{"name":"İzmit","latitude":40.7,"longitude":29.9,"country":"Türkiye","admin1":"Kocaeli"}]}"#.into()) });
    s.run(0.6);
    s.shot("04-sehir-sec");
    let p = s.find(Hit::Set(Set::Item(0)));
    s.tap(p.0, p.1);
    s.run(0.6);
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == 0 && r.url.contains("latitude=38.4"))));
    // İlk istek başarısız: hata görünür, kısa süre sonra yedek servis denenir.
    s.app.event(Event::Http { tag: 0, body: Err("java.net.UnknownHostException: Unable to resolve host".into()) });
    s.app.event(Event::Home);
    s.log.clear();
    s.run(1.0);
    s.shot("04b-hava-hatasi");
    // Telefonda ağ var ama WinKaroid'e kapalı: uyarı çıkar, dokununca izin sayfası açılır.
    s.app.event(Event::Net(NetState { up: true, wifi: true, valid: true, blocked: false, saver: false, vpn: false }));
    s.run(0.2);
    s.app.event(Event::Http { tag: 0, body: Err("java.net.UnknownHostException: Unable to resolve host".into()) });
    s.run(0.3);
    s.shot("04c-internet-uyarisi");
    s.poke(Hit::NetFix);
    s.run(0.6);
    s.press(Set::NetTest);
    assert!(s.log.contains(&Action::NetTest));
    s.app.event(Event::NetTest(vec![("Android internet izni".into(), None), ("Wi-Fi: WinKaroid çıkabiliyor mu".into(), Some("java.net.UnknownHostException: Unable to resolve host \"api.open-meteo.com\"".into()))]));
    s.run(0.3);
    s.shot("04d-internet-sayfasi");
    s.app.event(Event::Home);
    s.log.clear();
    s.run(6.0);
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == 3 && r.url.contains("met.no"))), "yedek servis denenmeli");
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    s.app.event(Event::Http { tag: 1, body: Ok(r#"{"base":"EUR","date":"2026-12-29","rates":{"USD":1.17,"TRY":52.4,"GBP":0.87,"JPY":183.0}}"#.into()) });
    s.app.event(Event::Photos(vec![picture(768, 500, 1.0), picture(600, 768, 2.0), picture(700, 700, 3.0)]));

    // Hazır düzen: widget şöleni
    s.go(Set::Go(Page::Layouts));
    s.shot("05-hazir-duzenler");
    s.setting(Set::Layout(4));
    s.run(1.5);
    s.shot("06-widget-soleni");
    for (k, name) in ["07-soleni-2", "08-soleni-3", "09-soleni-4"].iter().enumerate() {
        s.app.start.to((k + 1) as f32 * 1900.0);
        s.run(1.3);
        s.shot(name);
    }
    // Widget dokunuşları
    let b = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:xox")).unwrap().uid;
    s.show("karo:w:xox");
    s.poke(Hit::W(b, 5));
    s.poke(Hit::W(b, 2));
    assert_eq!(s.app.find(b).unwrap().data.matches('o').count(), 2);
    s.show("karo:w:su");
    let b = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:su")).unwrap().uid;
    for _ in 0..3 {
        s.poke(Hit::W(b, 2));
    }
    assert!(s.app.find(b).unwrap().data.ends_with(",3"));
    s.setting(Set::Layout(3));
    s.run(1.0);
    s.show("karo:w:yapilacak");
    let b = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:yapilacak")).unwrap().uid;
    s.poke(Hit::W(b, 1));
    for t in ["ekmek al", "faturayi ode"] {
        s.run(0.3);
        s.write(t);
        s.key(app::Key::Enter);
    }
    s.app.event(Event::Back);
    s.run(0.6);
    s.poke(Hit::W(b, 10));
    assert_eq!(karo_core::widgets::todos(&s.app.find(b).unwrap().data), vec![(true, "Ekmek al"), (false, "Faturayi ode")]);
    s.app.event(Event::Home);
    s.run(1.0);

    // Galeri
    let n = s.app.tiles.len();
    s.go(Set::Go(Page::Gallery));
    s.shot("10-galeri");
    for name in ["11-galeri-2", "12-galeri-3", "13-galeri-4", "14-galeri-5"] {
        s.swipe((500.0, 1900.0), (500.0, 300.0), 0.45, true);
        s.run(2.0);
        s.shot(name);
    }
    s.app.set.to(0.0);
    s.run(1.0);
    s.press(Set::Add(1));
    s.run(1.2);
    assert_eq!(s.app.tiles.len(), n + 1);

    // Her widget her boyda çizilebilmeli
    for (k, size) in karo_core::grid::Size::ALL.into_iter().enumerate() {
        let mut l = String::from("karo 1\n");
        for (i, w) in W::ALL.iter().enumerate() {
            let t = karo_core::extra::sample(*w, size);
            let c = format!("{}x{}", size.0, size.1);
            l += &format!("T\t{c}\t0\t{}\tkaro:w:{}\n", i * 4, w.key());
            if !t.data.is_empty() {
                l += &format!("D\t{}\n", t.data);
            }
        }
        let mut u = 5000;
        s.app.tiles = karo_core::grid::load(&l, &mut u, 4).unwrap();
        karo_core::grid::reflow(&mut s.app.tiles, 4);
        s.app.start.to(0.0);
        s.run(1.2);
        let _ = k;
        let pages = if size.1 == 4 { if size.0 == 4 { 7 } else { 4 } } else { 3 };
        for q in 0..pages {
            s.app.start.to(q as f32 * 2150.0);
            s.run(1.4);
            s.shot(&format!("w{}x{}-{q}", size.0, size.1));
        }
    }
    s.setting(Set::Layout(0));
    s.run(1.0);
    extras(&mut s);

    // Uygulama menüsü tarzları
    s.app.event(Event::Notifs(HashMap::from([("ornek.app0".to_string(), n_(5)), ("com.android.mms".to_string(), n_(2))])));
    s.swipe((900.0, 1200.0), (300.0, 1220.0), 0.12, true);
    s.run(1.0);
    s.shot("20-menu-liste");
    s.poke(Hit::MenuStyle);
    s.poke(Hit::MenuSort);
    s.run(0.6);
    s.shot("21-menu-sik-grup");
    s.poke(Hit::MenuStyle);
    s.run(0.6);
    s.shot("22-menu-izgara-grup");
    s.poke(Hit::MenuStyle);
    s.run(0.6);
    s.shot("23-menu-kart-grup");
    let i = s.app.rows.iter().find_map(|r| if let app::Row::App(i) = r.1 { Some(i) } else { None }).unwrap();
    let p = s.find(Hit::App(i));
    s.ev(Touch::Down, p.0, p.1);
    s.run(0.7);
    s.ev(Touch::Up, p.0, p.1);
    s.run(0.4);
    s.shot("24-uygulama-islemleri");
    let id = s.app.menu.as_ref().unwrap().0.clone();
    s.poke(Hit::Menu(app::MenuAct::Group));
    s.run(0.6);
    s.shot("25-grup-sec");
    s.press(Set::Item(0));
    s.run(0.5);
    s.write("benim");
    s.key(app::Key::Enter);
    s.run(0.5);
    assert_eq!(s.app.groups[&id], "Benim");
    let p = s.find(Hit::App(i));
    s.ev(Touch::Down, p.0, p.1);
    s.run(0.7);
    s.ev(Touch::Up, p.0, p.1);
    s.run(0.4);
    s.poke(Hit::Menu(app::MenuAct::Hide));
    assert!(s.app.hidden.contains(&id) && !s.app.rows.iter().any(|r| matches!(r.1, app::Row::App(k) if k == i)));
    s.app.event(Event::Home);
    s.run(1.0);

    // Rol: tarayıcı olarak başka uygulama
    let before = s.app.real("karo:r:tarayici").to_string();
    s.go(Set::Go(Page::Roles));
    s.shot("26-uygulamalarim");
    s.press(Set::Role(3));
    s.run(0.6);
    let k = s.app.items.iter().position(|i| i.label == "Haber Turu").unwrap();
    s.setting(Set::Item(k));
    assert_ne!(s.app.real("karo:r:tarayici"), before);
    s.app.event(Event::Home);
    s.run(1.2);
    s.shot("27-rol-degisti");

    // Kutucuk düzenleyici
    let u = s.app.tiles[0].uid;
    s.app.open(Page::Tile(u));
    s.run(0.6);
    s.shot("28-kutucuk-duzenle");
    s.setting(Set::Size(karo_core::grid::Size::Wide));
    s.setting(Set::Color(Some(8)));
    s.press(Set::Name);
    s.run(0.4);
    s.write("alo");
    s.key(app::Key::Enter);
    let t = s.app.find(u).unwrap();
    assert_eq!((t.name.as_str(), t.color), ("Alo", Some(8)));
    s.app.event(Event::Home);
    s.run(1.0);
    for (k, p) in [Page::Index, Page::Look, Page::Back, Page::Tiles, Page::Menu, Page::Weather, Page::Bars, Page::Typing, Page::System, Page::Feed, Page::Ai, Page::Moves, Page::Icons, Page::Faces].into_iter().enumerate() {
        if p == Page::System {
            s.app.event(Event::NotifAccess(false));
        }
        s.go(Set::Go(p));
        s.shot(&format!("3{k}-ayar"));
        s.app.event(Event::Home);
        s.run(0.6);
    }
    for (i, c) in [(3, 0), (1, 71), (8, 3)] {
        s.setting(Set::Theme(i));
        s.app.event(Event::Http { tag: 0, body: Ok(weather(c)) });
        s.run(1.2);
        s.shot(&format!("4{i}-tema"));
    }
    // Telefonun kendi klavyesi
    s.setting(Set::Pick(app::Pick::Ime, 1));
    s.log.clear();
    s.poke(Hit::NavSearch);
    s.run(0.6);
    assert!(s.log.contains(&Action::Ime(Some(String::new()))));
    s.app.event(Event::Text("yaz".into()));
    s.run(0.2);
    assert_eq!(s.app.rows.len(), 2, "uygulama ve internette ara satırı");
    s.app.event(Event::Home);
    s.run(0.6);
    assert!(s.log.contains(&Action::Ime(None)));
    s.setting(Set::Pick(app::Pick::Ime, 0));
    // İngilizce
    s.app.event(Event::SystemEnglish(true));
    s.setting(Set::Layout(3));
    s.run(1.2);
    s.shot("50-english-board");
    s.go(Set::Go(Page::Index));
    s.shot("51-english-settings");
    s.app.event(Event::Home);
    s.app.event(Event::SystemEnglish(false));
    s.run(0.8);
    // Boştayken uyumalı: 90 sn sonra hiçbir şey hareket etmiyor olmalı
    s.setting(Set::Layout(1));
    s.run(90.0);
    let c = s.clock();
    let still = (0..30).filter(|_| { s.t += 0.016; !s.app.frame(s.t, c, &mut s.cv) }).count();
    println!("boşta: 30 karenin {still} tanesi hareketsiz, sonraki uyanış {:.1} sn", s.app.idle());
    assert!(still >= 15);
    s.setting(Set::Layout(4));
    let mut z = 99u32;
    let mut rnd = |n: u32| {
        z ^= z << 13;
        z ^= z >> 17;
        z ^= z << 5;
        z % n
    };
    for i in 0..120_000 {
        let (x, y) = (rnd(W as u32) as f32, rnd(H as u32) as f32);
        match rnd(12) {
            0..=3 => s.app.event(Event::Touch { kind: Touch::Down, x, y, t: s.t }),
            4..=7 => s.app.event(Event::Touch { kind: Touch::Move, x, y, t: s.t }),
            8..=9 => s.app.event(Event::Touch { kind: Touch::Up, x, y, t: s.t }),
            10 if i % 5 == 0 => s.app.event(Event::Back),
            11 if i % 9 == 0 => s.app.event(if i % 2 == 0 { Event::Home } else { Event::Resume }),
            _ => {}
        }
        s.t += rnd(60) as f64 / 100.0;
        let c = s.clock();
        s.app.frame(s.t, c, &mut s.cv);
        s.app.actions.clear();
        if i % 4000 == 0 && s.app.tiles.len() < 4 {
            s.setting(Set::Layout(4));
        }
    }
    println!("rastgele dokunma testi tamam; {} kutucuk; en uzun CPU karesi {:.2} ms", s.app.tiles.len(), s.worst * 1000.0);
}

/// 4.2: Hakkında sayfası, bağış düğmesi ve güncelleme akışı
fn about42(s: &mut Sim) {
    use karo_core::update::{self, Stage};
    s.app.event(Event::Net(NetState { up: true, wifi: true, valid: true, blocked: false, saver: false, vpn: false }));
    s.app.event(Event::Home);
    s.log.clear();
    s.run(1.5);
    let asked = |s: &Sim, t: u8| s.log.iter().any(|a| matches!(a, Action::Http(r) if r.tag == t));
    assert!(asked(s, update::NET_UPDATE), "sürüm kendiliğinden denetlenmeli");
    // Yayımlanmış sürüm yokken ne hata ne haber görünür.
    s.app.event(Event::Http { tag: update::NET_UPDATE, body: Err("HTTP 404".into()) });
    s.app.open(app::Page::Index);
    s.run(0.8);
    s.shot("g0-ayarlar");
    s.app.open(app::Page::About);
    s.run(0.8);
    s.shot("g1-hakkinda");
    assert!(asked(s, update::NET_FUND));
    s.app.event(Event::Http { tag: update::NET_FUND, body: Ok("buy_me_a_coffee: benmeric\n".into()) });
    s.press(Set::UpdateCheck);
    let rel = |v: &str| format!(r###"{{"tag_name":"v{v}","body":"## Yenilikler\r\n- **Yeni** kutucuklar eklendi\r\n- Hava durumu daha hızlı açılıyor\r\n- Küçük hatalar giderildi","assets":[{{"name":"WinKaroid.apk","size":4100000,"digest":"sha256:aa","browser_download_url":"https://github.com/{0}/releases/download/v{v}/WinKaroid.apk"}}]}}"###, update::REPO);
    s.app.event(Event::Http { tag: update::NET_UPDATE, body: Ok(rel("1.0.0")) });
    s.run(0.4);
    assert!(s.app.update.found.is_none(), "eski sürüm önerilmez");
    s.shot("g2-guncel-ve-kahve");
    s.press(Set::UpdateCheck);
    s.app.event(Event::Http { tag: update::NET_UPDATE, body: Ok(rel("9.0.0")) });
    s.run(0.5);
    s.shot("g3-yeni-surum");
    s.log.clear();
    s.press(Set::Update);
    assert!(s.log.iter().any(|a| matches!(a, Action::Update { full: Some(_), sade: None })));
    s.run(0.6);
    s.shot("g4-iniyor");
    s.app.event(Event::Update(Stage::Allow));
    s.run(0.3);
    s.shot("g5-izin");
    s.app.event(Event::Update(Stage::Failed("java.net.UnknownHostException: Unable to resolve host".into())));
    s.run(0.3);
    s.shot("g6-hata");
    s.app.event(Event::Update(Stage::Idle));
    s.app.event(Event::Home);
    s.run(1.2);
    s.shot("g7-ana-sayfa");
    s.poke(Hit::Set(Set::Go(app::Page::About)));
    s.run(0.8);
    assert_eq!(s.app.shown, app::Page::About);
    s.app.event(Event::Home);
    s.run(1.0);
    s.poke(Hit::UpdateHide);
    s.run(0.3);
    assert!(s.app.update_news().is_none());
    s.shot("g8-sonra");
    s.app.open(app::Page::Index);
    s.run(0.8);
    s.shot("g9-ayarlarda-haber");
}

/// README görselleri: İngilizce, uydurma verilerle
fn showcase(s: &mut Sim) {
    use karo_core::update;
    s.app.event(Event::SystemEnglish(true));
    s.app.event(Event::Net(NetState { up: true, wifi: true, valid: true, blocked: false, saver: false, vpn: false }));
    s.app.city = Some(("London, United Kingdom".into(), 51.5, -0.12));
    s.setting(Set::Pick(app::Pick::Ime, 0));
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    s.app.event(Event::Http { tag: 1, body: Ok(r#"{"base":"EUR","date":"2026-12-29","rates":{"USD":1.17,"TRY":52.4,"GBP":0.87,"JPY":183.0}}"#.into()) });
    s.app.event(Event::Http { tag: update::NET_UPDATE, body: Err("HTTP 404".into()) });
    s.app.event(Event::Photos(vec![picture(768, 500, 1.0), picture(600, 768, 2.0), picture(700, 700, 3.0)]));
    let n = |c, t: &str, x: &str| Notif { count: c, title: t.into(), text: x.into(), when: c as i64, media: false };
    s.app.event(Event::Notifs(HashMap::from([
        ("com.android.mms".to_string(), n(2, "Emma", "Are you coming for dinner tonight?")),
        ("ornek.app0".to_string(), n(5, "Weekend group", "Leo: Meet at the pier at ten")),
    ])));
    s.app.event(Event::Phone(Phone { battery: 82, wifi: Some(3), cell: Some(3), ..Phone::default() }));
    s.setting(Set::Pick(app::Pick::Ground, 5));
    for lay in [0u8, 4] {
        s.setting(Set::Layout(lay));
        for (k, th) in [0usize, 9, 10, 11, 12, 13].into_iter().enumerate() {
            s.setting(Set::Theme(th));
            s.app.start.to(0.0);
            s.run(1.3);
            s.shot(&format!("h{lay}-{k}"));
        }
    }
    s.app.open(Page::Look);
    s.run(0.8);
    s.app.set.to(1000.0);
    s.run(0.8);
    s.shot("k1-colours");
    s.app.event(Event::Home);
    s.setting(Set::Theme(9));
    s.app.open(Page::Center);
    s.run(0.5);
    s.press(Set::More);
    s.run(0.6);
    s.shot("k2-quick");
    s.press(Set::More);
    s.app.event(Event::Home);
    s.app.event(Event::Phone(Phone { battery: 19, wifi: Some(3), cell: Some(3), ..Phone::default() }));
    s.app.open(Page::Power);
    s.run(3.0);
    s.shot("k3-saver");
    s.app.event(Event::Phone(Phone { battery: 82, wifi: Some(3), cell: Some(3), ..Phone::default() }));
    s.app.event(Event::Home);
    s.setting(Set::Theme(0));
    s.setting(Set::Layout(0));
    s.run(3.0);
    s.app.event(Event::Home);
    s.run(1.0);
    s.log.clear();
    s.app.live.wait.clear();
    (s.app.live.quake_at, s.app.live.news_at) = (0, 0);
    s.swipe((250.0, 1500.0), (900.0, 1510.0), 0.12, true);
    s.run(0.6);
    let titles = ["Two new ferries join the harbour line", "Libraries stay open over the holidays", "Snow expected in the northern hills", "Young chess players reach the final", "Old railway station becomes a museum", "Spring festival opens for entries"];
    let items: String = titles.iter().enumerate().map(|(i, t)| format!("<item><title>{t}</title><link>https://example.test/{i}</link><imageUrl>https://example.test/{i}.jpg</imageUrl><pubDate>Wed, 30 Dec 2026 0{}:20:00 +0300</pubDate></item>", 9 - i)).collect();
    let asked: Vec<u8> = s.log.iter().filter_map(|a| if let Action::Http(r) = a { (r.tag >= 32).then_some(r.tag) } else { None }).collect();
    for t in asked {
        s.app.event(Event::Http { tag: t, body: Ok(format!("<rss><channel>{items}</channel></rss>")) });
    }
    s.run(0.3);
    let shots: Vec<(u8, String)> = s.log.iter().filter_map(|a| if let Action::NewsImage { slot, url } = a { Some((*slot, url.clone())) } else { None }).collect();
    for (i, (slot, url)) in shots.into_iter().enumerate() {
        s.app.event(Event::NewsImage { slot, url, image: Some(picture(640, 360, i as f32)) });
    }
    s.run(0.6);
    s.shot("b1-feed");
    s.app.event(Event::Home);
    s.run(1.0);
    s.swipe((900.0, 1200.0), (300.0, 1220.0), 0.12, true);
    s.run(1.0);
    s.poke(Hit::MenuStyle);
    s.run(0.8);
    s.shot("c1-apps");
    s.app.event(Event::Home);
    s.run(1.0);
    s.app.open(Page::Tile(s.app.tiles[0].uid));
    s.run(0.8);
    s.shot("d1-edit");
    s.app.event(Event::Home);
    s.run(0.8);
    s.app.open(Page::Gallery);
    s.run(1.0);
    s.shot("d2-gallery");
    s.app.event(Event::Home);
    s.run(0.8);
    s.app.open(Page::About);
    s.run(0.8);
    s.shot("d3-about");
    // Hareketli tanıtım: saniyede 20 kare
    s.app.event(Event::Home);
    s.run(3.0);
    let mut f = 0;
    let mut roll = |s: &mut Sim, n: usize| {
        for _ in 0..n {
            s.run(0.049);
            s.shot(&format!("v{f:03}"));
            f += 1;
        }
    };
    roll(s, 34);
    for th in [9usize, 10, 11] {
        s.app.tap(Hit::Set(Set::Theme(th)));
        roll(s, 18);
    }
    s.app.page_to = 1.0;
    roll(s, 24);
    s.app.page_to = 0.0;
    roll(s, 14);
    s.app.page_to = -1.0;
    roll(s, 26);
    s.app.page_to = 0.0;
    roll(s, 14);
    s.app.tap(Hit::Set(Set::Theme(0)));
    roll(s, 14);
}

/// 4.3: renk düzenleri, kendi temaların, alt ve üst çubuk, yedek
fn style43(s: &mut Sim) {
    use app::{Flag, Pick, Slide};
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    let set = |s: &mut Sim, p: Pick, v: u8| s.setting(Set::Pick(p, v));
    set(s, Pick::Ground, 0);
    for k in 1..=8 {
        set(s, Pick::Palette, k);
        s.app.cfg.spread = k % 2;
        s.app.cfg.blend = k > 4;
        s.app.cfg.bg = if k == 3 { 11 } else { 0 };
        s.run(0.6);
        s.shot(&format!("s0-palet{k}"));
    }
    set(s, Pick::Ground, 5);
    let n = karo_core::settings::THEMES.len();
    for i in n - 6..n {
        s.setting(Set::Theme(i));
        s.run(0.6);
        s.shot(&format!("s1-tema{i}"));
    }
    s.setting(Set::Theme(9));
    s.app.open(Page::Look);
    s.run(0.8);
    s.shot("s2-tema-ust");
    s.app.set.to(1000.0);
    s.run(0.8);
    s.press(Set::Mine(0, false));
    s.run(0.3);
    s.shot("s3-temalarim");
    let kept = s.app.cfg.clone();
    s.setting(Set::Theme(3));
    assert!(s.app.cfg != kept);
    s.press(Set::Mine(0, false));
    assert_eq!(s.app.cfg, kept, "kendi temam geri gelir");
    s.app.set.to(1700.0);
    s.run(0.8);
    s.shot("s4-renk-duzeni");
    s.app.event(Event::Home);
    s.run(1.0);

    set(s, Pick::NavStyle, 1);
    set(s, Pick::NavMark, 1);
    set(s, Pick::NavRight, 3);
    set(s, Pick::NavSize, 2);
    set(s, Pick::ClockAt, 2);
    set(s, Pick::NameSize, 2);
    s.setting(Set::Flag(Flag::ShowDate));
    s.run(0.6);
    s.shot("s5-cubuklar");
    s.log.clear();
    s.poke(Hit::NavSearch);
    assert!(s.log.iter().any(|a| matches!(a, Action::ExpandShade)));
    set(s, Pick::NavStyle, 2);
    set(s, Pick::NavMark, 3);
    set(s, Pick::ClockAt, 1);
    set(s, Pick::NavRight, 1);
    s.run(0.4);
    s.shot("s6-saydam");
    s.poke(Hit::NavSearch);
    s.run(0.8);
    assert!(s.app.page > 0.9, "sağ tuş menüyü açar");
    s.app.event(Event::Home);
    s.run(0.8);
    set(s, Pick::NavRight, 0);
    s.poke(Hit::NavSearch);
    s.run(0.8);
    assert!(s.app.typing(), "arama açılır");
    s.app.event(Event::Home);
    s.run(0.8);
    s.app.open(Page::Bars);
    s.run(0.8);
    s.shot("s7-cubuk-ayari");

    // Yedek: al, boz, geri yükle
    s.log.clear();
    s.setting(Set::Backup);
    let text = s.log.iter().find_map(|a| if let Action::Copy(t) = a { Some(t.clone()) } else { None }).expect("yedek");
    let (tiles, cfg) = (karo_core::grid::save(&s.app.tiles), s.app.cfg.clone());
    s.setting(Set::Layout(1));
    s.setting(Set::Theme(2));
    s.setting(Set::Unpack);
    s.app.event(Event::Paste("rastgele yazı".into()));
    assert!(s.app.cfg != cfg, "yedek olmayan metin bir şey değiştirmez");
    s.setting(Set::Unpack);
    s.app.event(Event::Paste(text.replace('\n', "\r\n")));
    s.run(0.6);
    assert_eq!((karo_core::grid::save(&s.app.tiles), s.app.cfg.clone()), (tiles, cfg), "yedek geri gelir");
    s.app.open(Page::Layouts);
    s.run(0.5);
    s.app.set.to(9000.0);
    s.run(1.0);
    s.shot("s8-yedek");
    s.app.event(Event::Home);
    set(s, Pick::Bg, 4);
    s.app.event(Event::Wall(Some(picture(1080, 2280, 2.0))));
    let _ = Slide::Dim;
    s.app.cfg.dim = 0.7;
    s.run(1.0);
    s.shot("s9-kararan-foto");
}

/// Tanıtım görselleri için dolu ana sayfalar (uydurma verilerle)
fn posters(s: &mut Sim) {
    use app::Pick;
    s.app.event(Event::Net(NetState { up: true, wifi: true, valid: true, blocked: false, saver: false, vpn: false }));
    s.app.city = Some(("İstanbul".into(), 41.0, 29.0));
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    s.app.event(Event::Photos(vec![picture(768, 500, 1.0), picture(600, 768, 2.0), picture(700, 700, 3.0)]));
    let n = |c, t: &str, x: &str| Notif { count: c, title: t.into(), text: x.into(), when: c as i64, media: false };
    s.app.event(Event::Notifs(HashMap::from([("com.android.mms".to_string(), n(2, "Elif", "Akşam yemeğe geliyor musun?")), ("ornek.app0".to_string(), n(5, "Hafta sonu", "Buluşma saat onda"))])));
    for lay in [4u8, 0] {
        s.setting(Set::Layout(lay));
        s.setting(Set::Pick(Pick::Ground, 5));
        for (k, theme) in [0usize, 9, 10, 11, 12, 13, 6].into_iter().enumerate() {
            s.setting(Set::Theme(theme));
            s.app.start.to(0.0);
            s.run(1.3);
            s.shot(&format!("p{lay}-{k}"));
        }
        s.setting(Set::Theme(0));
    }
}

/// Telefondaki döngüyü taklit eder: yalnız gerektiğinde çizer. (kare, toplam işlemci süresi sn)
fn live(s: &mut Sim, secs: f64) -> (u32, f64) {
    let end = s.t + secs;
    let (mut n, mut cpu) = (0, 0.0);
    while s.t < end {
        let b = std::time::Instant::now();
        let moving = s.app.frame(s.t, s.clock(), &mut s.cv);
        cpu += b.elapsed().as_secs_f64();
        n += 1;
        for a in s.app.actions.drain(..) {
            if !matches!(a, Action::Save(..) | Action::Haptic) {
                s.log.push(a);
            }
        }
        s.t += if moving { if s.app.calm() { 1.0 / 30.0 } else { 1.0 / 60.0 } } else { s.app.idle().max(1.0 / 60.0) };
    }
    (n, cpu)
}

/// 4.4: tasarruf modu, hızlı düğmeler, ölçüm
fn saver44(s: &mut Sim) {
    use app::{Pick, Flag};
    use karo_core::power::{Probe, Why};
    s.app.event(Event::Net(NetState { up: true, wifi: true, valid: true, blocked: false, saver: false, vpn: false }));
    s.app.city = Some(("İstanbul".into(), 41.0, 29.0));
    s.app.event(Event::Http { tag: 0, body: Ok(weather(61)) });
    s.app.event(Event::Photos(vec![picture(768, 500, 1.0), picture(600, 768, 2.0), picture(700, 700, 3.0)]));
    let n = |c, t: &str, x: &str| Notif { count: c, title: t.into(), text: x.into(), when: c as i64, media: false };
    s.app.event(Event::Notifs(HashMap::from([("com.android.mms".to_string(), n(2, "Elif", "Akşam yemeğe geliyor musun?")), ("ornek.app0".to_string(), n(5, "Hafta sonu", "Buluşma saat onda"))])));
    let full = Phone { battery: 64, wifi: Some(3), cell: Some(3), ..Phone::default() };
    s.app.event(Event::Phone(full));
    s.setting(Set::Layout(4));
    s.setting(Set::Theme(9));
    s.app.cfg.bg = 0;
    (s.app.cfg.fx, s.app.cfg.app_fx, s.app.cfg.tempo, s.app.cfg.motion) = (1, 2, 2, 2);
    s.run(1.5);
    assert_eq!(s.app.eco(), Why::Off);
    let cfg = s.app.cfg.clone();

    // Aynı bir dakika: bütün efektler, olağan, tasarruf
    let mut line = vec![];
    for (name, eco, fx) in [("bütün efektler", false, true), ("varsayılan", false, false), ("tasarruf", true, false)] {
        s.app.cfg = karo_core::settings::Settings::default();
        if fx {
            s.app.cfg = cfg.clone();
        }
        s.app.cfg.eco = eco;
        s.app.event(Event::Home);
        s.run(3.0);
        // Dokunulmuş gibi başlat
        s.swipe((500.0, 1200.0), (500.0, 1190.0), 0.05, true);
        let first = live(s, 5.0);
        let (k, cpu) = live(s, 60.0);
        println!("  ilk 5 sn: {} kare, sonraki uyanış {:.2}", first.0, s.app.idle());
        line.push(k);
        println!("ÖLÇÜM {name}: dakikada {k} kare, işlemci {:.0} ms/dk, kare başı {:.2} ms", cpu * 1000.0, cpu * 1000.0 / k as f64);
    }
    assert!(line[2] <= 12, "tasarrufta uyumalı: {line:?}");

    s.app.cfg = cfg.clone();
    s.run(0.5);
    s.shot("e0-efektli");
    // Şarj azalınca kendiliğinden
    s.app.event(Event::Phone(Phone { battery: 19, ..full }));
    assert_eq!(s.app.eco(), Why::Low);
    s.run(0.6);
    s.shot("e1-sarj-az");
    assert_eq!(s.app.cfg, cfg, "ayarlar değişmez");
    s.app.open(Page::Power);
    s.run(0.8);
    s.shot("e2-ayar");
    // Elle kapatılınca şarj düşükken geri açılmaz
    s.press(Set::Eco);
    assert_eq!(s.app.eco(), Why::Off);
    s.app.event(Event::Phone(Phone { battery: 18, ..full }));
    assert_eq!(s.app.eco(), Why::Off);
    s.app.event(Event::Phone(Phone { battery: 18, charging: true, ..full }));
    s.app.event(Event::Phone(Phone { battery: 18, ..full }));
    assert_eq!(s.app.eco(), Why::Low);
    s.app.event(Event::Phone(full));
    assert_eq!(s.app.eco(), Why::Off);
    s.app.event(Event::Phone(Phone { saver: true, ..full }));
    assert_eq!(s.app.eco(), Why::Android);
    s.app.event(Event::Phone(full));

    // Ölçüm: iki bölüm, sonra sonuç sayfası
    s.log.clear();
    s.press(Set::Lab);
    let _ = live(s, 4.0);
    s.shot("e3-olculuyor");
    assert_eq!(s.log.iter().filter(|a| matches!(a, Action::Measure(20))).count(), 1);
    let _ = live(s, 19.0);
    s.app.event(Event::Probe(Probe { cpu: 5200, wall: 20000, ram: 148_000, gpu: 61_000, ma: 412, app: 4250, data: 900 }));
    let _ = live(s, 4.0);
    s.shot("e4-olculuyor2");
    assert_eq!(s.log.iter().filter(|a| matches!(a, Action::Measure(20))).count(), 2);
    let _ = live(s, 19.0);
    s.app.event(Event::Probe(Probe { cpu: 60, wall: 20000, ram: 146_000, gpu: 61_000, ma: 268, app: 4250, data: 900 }));
    s.run(0.8);
    assert_eq!(s.app.shown, Page::Power);
    let r = s.app.lab.rows;
    println!("ölçüm sayfası kareleri: {:?}", r.map(|x| x.unwrap().frames));
    s.app.set.to(900.0);
    s.run(0.8);
    s.shot("e5-sonuc");
    assert_eq!(s.app.cfg, cfg);
    // Dokununca yarıda kalır
    s.press(Set::Lab);
    let _ = live(s, 1.0);
    s.swipe((500.0, 1200.0), (500.0, 1100.0), 0.1, true);
    assert!(s.app.lab.on.is_none());

    s.app.event(Event::Home);
    s.run(0.6);
    s.setting(Set::Pick(Pick::Pull, 8));
    s.app.open(Page::Center);
    s.run(0.8);
    s.shot("e6-hizli");
    s.press(Set::More);
    s.run(0.5);
    s.press(Set::Quick(0));
    s.run(0.5);
    s.shot("e7-hizli-hepsi");
    s.log.clear();
    s.press(Set::Notif(0));
    assert!(s.log.iter().any(|a| matches!(a, Action::Launch(_))), "bildirim uygulamasını açar");
    s.setting(Set::Flag(Flag::Eco));
    s.app.event(Event::Home);
    s.run(1.0);
}

/// Mağaza uygulamasında ekrandaki bir yere (dp) dokunur
fn dp(s: &mut Sim, x: f32, y: f32) {
    let k = W as f32 / 392.727;
    s.tap(if x < 0.0 { W as f32 + x * k } else { x * k }, if y < 0.0 { s.app.h - s.app.bottom + y * k } else { y * k });
    s.run(0.35);
}
fn news(kind: u32, n: u32, t: &str) -> Event {
    Event::Web(karo_core::mini::WebNews { kind, n, text: t.into() })
}
fn page(s: &mut Sim, url: &str, title: &str, blocked: u32) {
    for e in [news(0, 0, url), news(3, 0, title), news(4, blocked, ""), news(5, 1, ""), news(2, 100, ""), news(13, 0, ""), news(1, 0, url)] {
        s.app.event(e);
    }
    s.run(0.4);
}
fn placed(s: &Sim) -> Option<[i32; 4]> {
    s.log.iter().rev().find_map(|a| if let Action::Web(karo_core::mini::WebCmd::Place(p)) = a { Some(*p) } else { None }).flatten()
}
fn pack(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../store/{n}", env!("CARGO_MANIFEST_DIR"))).expect("önce: cargo run --release -p karo-pack -- magaza")
}
fn install(s: &mut Sim, id: &str) {
    s.app.shop.pick = id.into();
    s.setting(Set::Shop(app::ShopAct::Get));
    s.app.event(Event::Http { tag: 23, body: Ok(pack(&format!("{id}.wka"))) });
    s.run(0.1);
}
fn launch(s: &mut Sim, id: &str) {
    // Önceki uygulamadan cevapsız kalan istekler zaman aşımına uğrar.
    for tag in 24..28 {
        s.app.event(Event::Http { tag, body: Err("timeout".into()) });
    }
    s.app.shop.pick = id.into();
    s.setting(Set::Shop(app::ShopAct::Run));
    s.run(0.8);
    assert!(s.app.in_mini(), "{id} açılmadı");
}
fn png_image(f: &str) -> Option<Image> {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).ok()?)).read_info().ok()?;
    let mut b = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut b).ok()?;
    let rgba = if i.color_type == png::ColorType::Rgb { b.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() } else { b };
    Some(Image { w: i.width, h: i.height, rgba })
}
/// Renkli örnek manzara: gökyüzü, güneş, üç sıra tepe
fn scenic(w: u32, h: u32, seed: u32) -> Image {
    const SKY: [[u32; 5]; 8] = [
        [0x2b5876, 0xf7c59f, 0x8d99ae, 0x4a5568, 0x1f2937], [0x3f86c8, 0xd7ecf7, 0x7fa99b, 0x4f7f52, 0x2f4f33], [0x41295a, 0xf2709c, 0x7b4b82, 0x47305c, 0x231a36],
        [0x1e3c72, 0x8fd3f4, 0x5b7fa6, 0x33557a, 0x1b2f49], [0xe96443, 0xffe29a, 0xc26a4a, 0x86402f, 0x4a221b], [0x0f2027, 0x4b79a1, 0x35566b, 0x203a4a, 0x101f29],
        [0x56ab2f, 0xe8f8c8, 0x7fb069, 0x4f7d3a, 0x2d4a22], [0x757f9a, 0xf1e4d8, 0x9aa0ae, 0x6b7080, 0x40444f],
    ];
    let p = SKY[(seed * 5 % 8) as usize];
    let c = |x: u32| [(x >> 16) as f32, (x >> 8 & 255) as f32, (x & 255) as f32];
    let s = seed as f32;
    let (sx, sy) = (0.2 + (s * 0.37).fract() * 0.6, 0.18 + (s * 0.61).fract() * 0.22);
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, t) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut o = [0.0f32; 3];
            let f = (t / 0.75).min(1.0);
            for i in 0..3 {
                o[i] = c(p[0])[i] + (c(p[1])[i] - c(p[0])[i]) * f;
            }
            let d = ((u - sx) * w as f32 / h as f32).hypot(t - sy);
            let g = if d < 0.055 { 1.0 } else { (0.35 - d * 1.1).max(0.0) };
            for i in 0..3 {
                o[i] += (c(0xfff2d0)[i] - o[i]) * g;
            }
            for k in 0..3 {
                let q = 0.52 + k as f32 * 0.14 - 0.07 * ((u * (4.0 + k as f32) + s * 1.3 + k as f32 * 2.0).sin() + 0.45 * (u * 11.0 + s).sin());
                if t > q {
                    let m = (1.0 - (t - q) * 0.9).max(0.4);
                    o = c(p[2 + k]).map(|z| z * m);
                }
            }
            v.extend([o[0] as u8, o[1] as u8, o[2] as u8, 255]);
        }
    }
    Image { w, h, rgba: v }
}
/// Örnek arşiv: çizilmiş manzaralar
const PHOTOS: i64 = 64;
fn archive(tr: bool) -> String {
    let albums = if tr { ["Kamera", "Ekran görüntüleri", "WhatsApp", "İndirilenler"] } else { ["Camera", "Screenshots", "Chats", "Download"] };
    (0..PHOTOS).map(|i| {
        let video = i % 11 == 5;
        let date = 1_798_800_000 - i * 86_400 * 2 - i * 977;
        let (w, h) = if i % 3 == 0 { (3000, 4000) } else { (4000, 3000) };
        format!("{}\t{}\t{date}\t{w}\t{h}\t{}\t{}\t{}\tIMG_{i:04}.jpg\n", 500 + i, if video { 3 } else { 1 }, if video { 63_000 + i * 1000 } else { 0 }, 2_400_000 + i * 31_000, albums[(i % 7).min(3) as usize])
    }).collect()
}
fn sample(id: i64, side: u32, ops: &str) -> Image {
    let side = side.min(900);
    let (w, h) = if (id - 500) % 3 == 0 { (side * 3 / 4, side) } else { (side, side * 3 / 4) };
    karo_core::pix::apply(scenic(w, h, id as u32), ops)
}
/// Uygulamanın fotoğraf ve önizleme isteklerini karşılar.
fn serve(s: &mut Sim, secs: f64) {
    let end = s.t + secs;
    while s.t < end {
        s.run(0.05);
        for a in std::mem::take(&mut s.log) {
            match &a {
                Action::Media(karo_core::mini::MediaCmd::Load(slot, id, side, ops)) => {
                    let image = Some(sample(*id, *side, ops));
                    s.app.event(Event::MiniImage { slot: *slot, id: *id, image });
                }
                Action::Web(karo_core::mini::WebCmd::Shot(slot)) => s.app.event(Event::MiniImage { slot: *slot, id: 0, image: png_image(&format!("/tmp/shot{}.png", (*slot as u32).saturating_sub(20) % 4)).or_else(|| Some(picture(360, 480, *slot as f32))) }),
                _ => s.log.push(a),
            }
        }
    }
}

const APPS: [&str; 7] = ["internet", "fotograf", "hava", "hesap", "notlar", "radyo", "saat"];
/// Örnek tahmin; `k` havayı değiştirir
fn forecast(k: i32) -> String {
    let codes = [0, 2, 3, 61, 73, 95, 45, 1];
    let code = |i: i32| codes[(k + i.div_euclid(3)).rem_euclid(8) as usize];
    let list = |n: i32, f: &dyn Fn(i32) -> String| (0..n).map(f).collect::<Vec<_>>().join(",");
    let day = |i: i32| format!("2027-01-{:02}", 2 + i);
    let wave = |i: i32| 7.0 + 6.0 * ((i as f32 - 9.0) / 24.0 * std::f32::consts::TAU).sin() - k as f32 % 5.0;
    let num = |x: f32| format!("{x:.1}");
    let h: Vec<(&str, String)> = vec![
        ("time", list(336, &|i| format!("\"{}T{:02}:00\"", day(i / 24), i % 24))), ("temperature_2m", list(336, &|i| num(wave(i)))), ("apparent_temperature", list(336, &|i| num(wave(i) - 3.0))), ("weather_code", list(336, &|i| code(i - 9).to_string())),
        ("precipitation_probability", list(336, &|i| (i * 7 % 60).to_string())), ("precipitation", list(336, &|i| num((i % 5) as f32 * 0.3))), ("relative_humidity_2m", list(336, &|i| (50 + i * 3 % 45).to_string())),
        ("wind_speed_10m", list(336, &|i| num(9.0 + 7.0 * (i as f32 * 0.3).sin()))), ("is_day", list(336, &|i| ((8..18).contains(&(i % 24)) as u8).to_string())),
    ];
    let d: Vec<(&str, String)> = vec![
        ("time", list(14, &|i| format!("\"{}\"", day(i)))), ("weather_code", list(14, &|i| code(i * 3).to_string())), ("temperature_2m_max", list(14, &|i| num(11.0 + (i as f32 * 1.3).sin() * 4.0))), ("temperature_2m_min", list(14, &|i| num(2.0 + (i as f32 * 0.9).cos() * 3.0))),
        ("sunrise", list(14, &|i| format!("\"{}T08:21\"", day(i)))), ("sunset", list(14, &|i| format!("\"{}T17:46\"", day(i)))), ("sunshine_duration", list(14, &|i| (i * 2300).to_string())), ("uv_index_max", list(14, &|_| "2.1".into())),
        ("precipitation_sum", list(14, &|i| num(i as f32 * 0.4))), ("precipitation_probability_max", list(14, &|i| (i * 13 % 90).to_string())), ("wind_speed_10m_max", list(14, &|i| (12 + i).to_string())), ("wind_gusts_10m_max", list(14, &|i| (30 + i * 4).to_string())),
        ("wind_direction_10m_dominant", list(14, &|i| (i * 40 % 360).to_string())),
    ];
    let join = |v: &[(&str, String)]| v.iter().map(|x| format!("\"{}\":[{}]", x.0, x.1)).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"current":{{"time":"2027-01-02T09:30","temperature_2m":{:.1},"relative_humidity_2m":62,"apparent_temperature":{:.1},"dew_point_2m":1.4,"is_day":1,"weather_code":{},"cloud_cover":48,"visibility":24140,"pressure_msl":1016.2,"wind_speed_10m":14.3,"wind_direction_10m":310,"wind_gusts_10m":31}},"hourly":{{{}}},"daily":{{{}}}}}"#,
        wave(9) + 2.0, wave(9) - 1.0, code(0), join(&h), join(&d)
    )
}
const AIR: &str = r#"{"current":{"european_aqi":34,"pm2_5":9.2,"pm10":17.4,"ozone":61,"alder_pollen":0.0,"birch_pollen":null,"grass_pollen":4.2,"olive_pollen":11.0,"ragweed_pollen":0.0}}"#;
/// Üst ve alt çubuk, başka uygulamaların üstündeki şeritler, Google çubuğu, öneriler, tarayıcının arama alanı
fn bar_test(s: &mut Sim) {
    use app::{perm, Flag, Pick};
    let base = s.app.clock.epoch_ms;
    let note = |n: u32, when: i64| Notif { count: n, title: "a".into(), text: "b".into(), when, media: false };
    let phone = |b: u8, c: bool| Event::Phone(app::Phone { battery: b, charging: c, wifi: Some(4), cell: Some(3), saver: false });
    s.app.guard.seen = true;
    s.app.event(phone(64, false));
    s.app.event(Event::Perms(perm::ALL));
    s.app.event(Event::Notifs(HashMap::from([("com.android.mms".to_string(), note(2, base)), ("ornek.app0".into(), note(1, base + 1)), ("ornek.app5".into(), note(1, base + 2)), ("ornek.app6".into(), note(3, base + 3))])));
    s.setting(Set::Add(W::ALL.iter().position(|w| *w == W::Google).unwrap()));
    s.run(1.5);
    s.shot("c01-google");
    let (x, y) = s.tile("karo:w:google");
    s.tap(x - 200.0, y);
    s.run(0.6);
    assert_eq!(s.app.input.as_ref().map(|i| i.what.clone()), Some(app::Ask::On(0)));
    // Öneriler: biri yoldayken yazılanlar birikir, yanıt gelince son hâli sorulur.
    s.app.event(Event::Net(app::NetState { up: true, ..Default::default() }));
    s.log.clear();
    s.write("hava");
    let asked = |s: &Sim| s.log.iter().filter_map(|a| if let Action::Http(r) = a { (r.tag == 29).then(|| r.url.clone()) } else { None }).collect::<Vec<_>>();
    assert_eq!(asked(s).len(), 1, "{:?}", s.log);
    assert!(asked(s)[0].starts_with("https://suggestqueries.google.com/") && asked(s)[0].ends_with("q=h"));
    s.app.event(Event::Http { tag: 29, body: Ok(r#"["h",["haberler"]]"#.into()) });
    s.run(0.1);
    assert!(asked(s).len() == 2 && asked(s)[1].ends_with("q=hava"), "{:?}", asked(s));
    s.app.event(Event::Http { tag: 29, body: Ok(r#"["hava",["hava durumu","hava durumu ankara","havalimanı","hava kalitesi","havaalanı transfer"]]"#.into()) });
    s.run(0.3);
    s.shot("c02-oneri");
    s.log.clear();
    s.poke(Hit::Sugg(1));
    s.run(0.5);
    assert!(s.log.iter().any(|a| matches!(a, Action::OpenUrl(u, _) if u == "https://www.google.com/search?q=hava%20durumu%20ankara")), "{:?}", s.log);
    s.tap(s.tile("karo:w:google").0 + s.app.w * 0.44, y);
    s.run(0.3);
    assert!(s.log.contains(&Action::Voice), "{:?}", s.log);
    // Çubuk sayfası
    s.app.open(Page::Bars);
    s.run(1.0);
    s.shot("c03-ayar");
    for k in 4..8 {
        s.swipe((500.0, 1800.0), (500.0, 420.0), 0.5, true);
        s.run(1.5);
        s.shot(&format!("c0{k}-ayar"));
    }
    s.app.tap(Hit::Set(Set::Flag(Flag::OverBar)));
    s.app.tap(Hit::Set(Set::Flag(Flag::OverNav)));
    s.app.event(Event::Perms(perm::ALL | perm::SWIPES));
    s.run(0.3);
    assert!(s.log.contains(&Action::Over(true, true)));
    for k in 8..10 {
        s.swipe((500.0, 1800.0), (500.0, 300.0), 0.4, true);
        s.run(1.5);
        s.shot(&format!("c0{k}-ayar"));
    }
    s.app.event(Event::Perms(perm::ALL | perm::KEYS));
    s.app.event(Event::Home);
    s.run(0.6);
    // Basılı tutma
    s.log.clear();
    let p = s.find(Hit::NavBack);
    s.ev(Touch::Down, p.0, p.1);
    s.run(0.6);
    s.ev(Touch::Up, p.0, p.1);
    s.run(0.2);
    assert!(s.log.contains(&Action::Global(3)), "{:?}", s.log);
    // Görünümler (README de bunları kullanır)
    s.app.event(Event::SystemEnglish(true));
    let mut n = 0;
    let mut strips = vec![];
    for (back, nav, line, hide, thin, at, swap, icon, mark, bat, chg) in [(0u8, 0u8, false, false, false, 0u8, false, 0u8, 0u8, 64u8, false), (2, 1, false, false, true, 1, false, 1, 1, 82, true), (3, 3, true, false, false, 2, true, 2, 2, 12, false), (1, 0, true, true, true, 0, false, 0, 3, 45, false)] {
        let c = &mut s.app.cfg;
        (c.bar_back, c.nav_style, c.bar_line, c.bar_hide, c.bar_thin, c.clock_at, c.nav_swap, c.nav_back, c.nav_mark) = (back, nav, line, hide, thin, at, swap, icon, mark);
        c.show_date = at == 1;
        s.app.event(phone(bat, chg));
        s.run(7.0);
        s.shot(&format!("c1-{n}"));
        if hide {
            s.tap(300.0, s.app.top * 0.5);
            s.run(0.4);
            s.shot("c1-indi");
            assert!(s.app.bar_rest(s.t) > 1.0);
        }
        for nav in [false, true] {
            let (c, h) = (s.clock(), if nav { 132 } else { 110 });
            s.app.over(&mut s.cv, nav, W as f32, h as f32, 2.75, s.t, c, nav.then_some(1));
            let px = unsafe { s.r.strip(&mut s.cv, W, h) }.expect("şerit");
            // Örtü hiçbir yerinden altını göstermemeli.
            assert!(px.chunks(4).all(|p| p[3] == 255), "saydam piksel");
            strips.push((h, px));
            unsafe { s.target.g.bind_framebuffer(glow::FRAMEBUFFER, Some(s.target.msaa)) };
        }
        n += 1;
    }
    let all: Vec<u8> = strips.iter().flat_map(|x| x.1.clone().into_iter().chain(vec![255u8, 0, 255, 255].repeat((W * 12) as usize))).collect();
    let f = std::fs::File::create(format!("{}/c2-seritler.png", s.out)).unwrap();
    let mut e = png::Encoder::new(f, W as u32, (all.len() / 4 / W as usize) as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&all).unwrap();
    s.app.event(Event::SystemEnglish(false));
    // Başka uygulamadayken tuşlar
    let key = |s: &mut Sim, ev: Event, want: Action| {
        s.app.event(ev);
        let got = std::mem::take(&mut s.app.actions);
        assert!(got.contains(&want), "{want:?} yok: {got:?}");
    };
    s.app.cfg.nav_swap = false;
    key(s, Event::OverKey(0, false), Action::Global(1));
    key(s, Event::OverKey(1, false), Action::Global(2));
    key(s, Event::OverKey(2, false), Action::Bring(1));
    key(s, Event::OverKey(0, true), Action::Global(3));
    key(s, Event::OverKey(2, true), Action::Bring(karo_core::bars::GOOGLE));
    key(s, Event::OverTop(true, false), Action::Global(4));
    key(s, Event::OverTop(true, true), Action::Global(5));
    s.app.cfg.over_pull = 1;
    key(s, Event::OverTop(true, true), Action::Bring(8));
    s.app.cfg.nav_swap = true;
    key(s, Event::OverKey(2, false), Action::Global(1));
    s.app.event(Event::Do(karo_core::bars::GOOGLE));
    s.run(0.5);
    assert!(s.app.input.is_some());
    s.app.event(Event::Back);
    s.app.event(Event::Do(8));
    s.run(0.8);
    assert_eq!(s.app.stack.last(), Some(&Page::Center));
    s.app.event(Event::Home);
    // Çubuk simgeleri başka kare istemesin
    s.app.cfg.bar_hide = false;
    s.app.cfg = karo_core::settings::Settings { bar_hide: false, ..Default::default() };
    // Kilit sayfasının iki durumu
    for (k, bits) in [("sifresiz", perm::ALL), ("pinli", perm::ALL | perm::SECURE)] {
        s.app.event(Event::Perms(bits));
        s.app.open(Page::Lock);
        s.run(0.8);
        for _ in 0..4 {
            s.swipe((500.0, 1900.0), (500.0, 200.0), 0.12, true);
            s.run(1.6);
        }
        s.shot(&format!("c3-kilit-{k}"));
        s.app.event(Event::Home);
        s.run(0.5);
    }
    // Tarayıcı
    s.app.open(Page::Store);
    s.app.event(Event::Http { tag: 22, body: Ok(pack("catalog.json")) });
    s.run(0.5);
    install(s, "internet");
    launch(s, "internet");
    s.shot("c4-tarayici");
    dp(s, 150.0, s.app.top / (W as f32 / 392.727) + 45.0);
    s.log.clear();
    s.write("windows");
    assert!(asked(s).first().is_some_and(|u| u.starts_with("https://duckduckgo.com/ac/")), "{:?}", s.log);
    s.app.event(Event::Http { tag: 29, body: Ok(r#"["windows",["windows phone","windows phone 8.1","windows 11"]]"#.into()) });
    s.run(0.3);
    s.shot("c5-tarayici-oneri");
    s.log.clear();
    s.poke(Hit::Sugg(0));
    s.run(0.5);
    assert!(s.log.iter().any(|a| matches!(a, Action::Web(karo_core::mini::WebCmd::Load(u)) if u.contains("duckduckgo.com/?q=windows%20phone"))), "{:?}", s.log);
    page(s, "https://tr.wikipedia.org/wiki/Windows_Phone", "Windows Phone", 7);
    s.run(0.5);
    s.shot("c6-sayfa");
    s.app.event(news(2, 40, ""));
    s.app.event(news(0, 0, "https://tr.wikipedia.org/wiki/Lumia"));
    s.app.event(news(2, 55, ""));
    s.run(0.2);
    s.shot("c7-yukleniyor");
    let _ = Pick::BarBack;
}
/// Kilit ekranı: düzenler, kaydırma, bildirim, müzik, ayar sayfası
fn lock_test(s: &mut Sim) {
    use karo_core::lock::{Track, DAILY, MINE, PLAIN, SCENE};
    let note = |n: u32, title: &str, text: &str, when: i64| Notif { count: n, title: title.into(), text: text.into(), when, media: false };
    let base = s.app.clock.epoch_ms;
    s.app.city = Some(("Ankara".into(), 39.93, 32.86));
    s.run(0.3);
    s.app.event(Event::Phone(app::Phone { battery: 82, charging: false, wifi: Some(4), cell: Some(3), saver: false }));
    // Tanıtım sayfası bir kez açılır.
    s.app.event(Event::Perms(app::perm::EXACT));
    s.run(0.9);
    assert!(s.app.guard.seen && s.app.stack.last() == Some(&Page::Lock));
    s.shot("k01-ayar");
    s.swipe((500.0, 1700.0), (500.0, 500.0), 0.3, true);
    s.run(1.5);
    s.shot("k02-ayar");
    s.swipe((500.0, 1700.0), (500.0, 400.0), 0.25, true);
    s.run(1.5);
    s.shot("k03-ayar");
    s.app.event(Event::Home);
    s.run(0.6);
    s.app.event(Event::Perms(app::perm::ALL));
    assert!(s.app.stack.is_empty());
    // Saate göre manzara
    s.app.cfg.lock_src = SCENE;
    for (n, h, m) in [("gece", 2, 14), ("dogum", 6, 38), ("gunduz", 12, 30), ("batim", 19, 8)] {
        s.app.event(Event::Lock(true, false));
        s.app.clock.hour = h;
        s.hold = Some((h, m));
        s.run(1.2);
        s.shot(&format!("k1-{n}"));
        s.app.event(Event::Unlocked);
        assert!(!s.app.locked());
    }
    for (n, code) in [("yagmur", 63), ("kar", 73), ("bulut", 3)] {
        s.app.weather = Some(karo_core::weather::Weather { code, sunrise: 400, sunset: 1150, ..Default::default() });
        s.hold = Some((15, 20));
        s.app.event(Event::Lock(true, false));
        s.run(1.2);
        s.shot(&format!("k1-{n}"));
        s.app.event(Event::Unlocked);
    }
    s.app.weather = None;
    s.hold = None;
    // Bildirimler kilitliyken gelince üstte, sayıları altta
    let mut n: HashMap<String, Notif> = HashMap::from([
        ("ornek.app0".to_string(), note(3, "Ayşe", "Akşam geliyor musun?", base - 60_000)), ("com.android.mms".into(), note(1, "Kargo", "Paketin yola çıktı", base - 90_000)),
    ]);
    s.app.event(Event::Notifs(n.clone()));
    s.app.cfg.lock_src = DAILY;
    let photo = |k: u32| Some(scenic(1024, 2048, k));
    s.app.guard.credit = karo_core::lock::Credit { day: 1, title: "Göl kıyısı".into(), by: "Örnek Fotoğrafçı, CC BY-SA 4.0".into(), link: String::new() };
    for look in 0..4u8 {
        s.app.cfg.lock_look = look;
        s.log.clear();
        s.app.event(Event::Lock(true, true));
        s.app.event(Event::LockWall("kilit-gun".into(), photo(7)));
        s.run(1.2);
        s.shot(&format!("k2-duzen{look}"));
        if look == 0 {
            n.insert("ornek.app5".into(), note(2, "Meriç", "Toplantı notları ekte, bakar mısın?", s.app.clock.epoch_ms + 1000));
            s.app.event(Event::Notifs(n.clone()));
            s.app.event(Event::Track(Some(Track { title: "Gece Yürüyüşü".into(), artist: "Örnek Grup".into(), playing: true })));
            s.run(0.5);
            s.shot("k3-muzik");
            s.log.clear();
            s.tap(s.app.w * 0.5, s.app.top + (24.0 + 118.0) * s.app.w / 480.0);
            assert!(s.log.contains(&Action::MediaKey(85)), "{:?}", s.log);
            s.app.cfg.lock_news = 1;
            s.run(0.2);
            s.shot("k3-gizli");
            s.app.cfg.lock_news = 0;
        }
        // Yarım bırakınca geri düşer
        s.swipe((500.0, 1900.0), (500.0, 1500.0), 0.5, false);
        s.run(0.05);
        s.shot(&format!("k4-kalkiyor{look}"));
        s.ev(Touch::Up, 500.0, 1500.0);
        s.run(1.5);
        assert!(s.app.locked() && !s.log.contains(&Action::Unlock));
        // Geri tuşu ve ana ekran tuşu kilidi açmaz
        s.app.event(Event::Back);
        s.app.event(Event::Home);
        assert!(s.app.locked());
        s.swipe((500.0, 2000.0), (500.0, 700.0), 0.16, true);
        s.run(0.8);
        assert!(s.log.contains(&Action::Unlock), "{:?}", s.log);
        // PIN'den vazgeçildi
        s.app.event(Event::LockBack);
        s.run(1.5);
        s.log.clear();
        s.swipe((500.0, 2000.0), (500.0, 700.0), 0.16, true);
        s.run(0.8);
        assert!(s.log.contains(&Action::Unlock));
        s.app.event(Event::Unlocked);
        s.run(0.8);
        assert!(!s.app.locked());
    }
    // Bildirime dokununca kilit açılır, uygulaması başlar.
    s.app.event(Event::Track(None));
    s.app.cfg.lock_look = 0;
    s.app.event(Event::Lock(false, true));
    s.run(0.5);
    n.insert("ornek.app0".into(), note(4, "Ali", "Neredesin?", s.app.clock.epoch_ms + 2000));
    s.app.event(Event::Notifs(n));
    s.run(0.4);
    s.log.clear();
    s.tap(500.0, s.app.top + 64.0 * s.app.w / 480.0);
    s.run(0.15);
    s.shot("k5-anaekran");
    s.run(0.8);
    s.app.event(Event::Unlocked);
    s.run(0.2);
    assert!(s.log.iter().any(|a| matches!(a, Action::Launch(x) if x.starts_with("ornek.app0"))), "{:?}", s.log);
    // Ayarlardan deneme Android'in kilidine dokunmaz.
    s.log.clear();
    s.setting(Set::LockTry);
    s.run(1.5);
    assert!(s.app.locked());
    s.swipe((500.0, 2000.0), (500.0, 700.0), 0.16, true);
    s.run(0.8);
    assert!(!s.app.locked() && !s.log.contains(&Action::Unlock));
    // Fotoğraflarım: sırayla
    s.app.event(Event::LockPicked(2));
    s.app.event(Event::Lock(true, false));
    s.run(0.2);
    assert_eq!(s.app.cfg.lock_src, MINE);
    let asked: Vec<&Action> = s.log.iter().filter(|a| matches!(a, Action::LockImage(_))).collect();
    assert!(asked.len() >= 2 && asked[asked.len() - 1] != asked[asked.len() - 2], "{asked:?}");
    s.app.cfg.lock_src = PLAIN;
    (s.app.cfg.lock_cam, s.app.cfg.lock_torch) = (true, true);
    s.app.event(Event::SystemEnglish(true));
    s.run(0.5);
    s.shot("k6-renk");
    let (k, _) = live(s, 4.0);
    println!("kilit boşta: {k} kare");
    assert!(k < 12);
    // README için
    (s.app.cfg.lock_cam, s.app.cfg.lock_torch) = (false, false);
    s.app.weather = Some(karo_core::weather::Weather { code: 1, temp: 12.0, sunrise: 400, sunset: 1150, ..Default::default() });
    let t = s.app.clock.epoch_ms;
    s.app.event(Event::Notifs(HashMap::from([("com.android.mms".to_string(), note(2, "Emma", "Dinner at eight?", t - 9_000_000)), ("ornek.app0".into(), note(4, "Weekend trip", "Tickets are booked", t - 9_900_000))])));
    s.app.guard.detail = "com.android.mms".into();
    for (k, (src, look, at)) in [(SCENE, 0, (19, 12)), (SCENE, 1, (10, 8)), (SCENE, 2, (23, 41)), (SCENE, 3, (6, 45))].into_iter().enumerate() {
        (s.app.cfg.lock_src, s.app.cfg.lock_look, s.hold) = (src, look, Some(at));
        s.app.event(Event::Unlocked);
        s.app.event(Event::Lock(true, true));
        s.run(1.3);
        s.shot(&format!("v{k}"));
    }
    s.hold = None;
    // Kapalıysa hiç karışmaz.
    s.app.event(Event::Unlocked);
    s.app.cfg.lock_on = false;
    s.app.event(Event::Lock(true, true));
    s.run(0.3);
    assert!(!s.app.locked() && s.log.contains(&Action::LockOn(false)));
}
/// Düzenleyici sayfasının yerine konuşur.
fn page_says(s: &mut Sim, head: &str, text: &str) {
    let q = |x: &str| x.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    s.app.event(news(18, 0, &format!("[[\"{}\",\"{}\"]]", q(head), q(text))));
    s.run(0.1);
}
fn write_note(s: &mut Sim, title: &str, done: &str, text: &str, color: usize) {
    dp(s, 196.0 - 34.0, -28.0);
    page_says(s, "style", &format!("{color} 1 0 19"));
    page_says(s, "save", &format!("{title}\n{done}\n{}\n<p>{text}</p>", text.replace('|', "\u{2028}")));
}
fn close_note(s: &mut Sim) {
    s.app.event(Event::Back);
    s.run(0.1);
    assert!(s.app.in_mini() && s.log.iter().any(|a| matches!(a, Action::Web(karo_core::mini::WebCmd::Pull(j)) if j == "bye()")));
    page_says(s, "bye", "");
    s.run(0.3);
}
fn stations() -> String {
    let v = ["Gece Treni FM", "Radyo Meltem", "Kıyı Caz", "Eski Plaklar", "Radyo Pusula", "Mavi Dalga", "Şehir Haber", "Anadolu Ezgi", "Klasik Oda", "Retro 80"];
    format!("[{}]", v.iter().enumerate().map(|(i, n)| format!(r#"{{"stationuuid":"00{i}-ab","name":"{n}","url_resolved":"https://yayin.ornek/{i}","tags":"{}","countrycode":"TR","bitrate":{}}}"#, ["pop", "jazz", "rock,80s", "news"][i % 4], 64 + i * 16)).collect::<Vec<_>>().join(","))
}
fn answer(s: &mut Sim, what: &str, body: &str) {
    let tag = s.log.iter().rev().find_map(|a| if let Action::Http(r) = a { r.url.contains(what).then_some(r.tag) } else { None }).unwrap_or_else(|| panic!("{what} istenmedi: {:?}", s.log));
    s.app.event(Event::Http { tag, body: Ok(body.into()) });
    s.run(0.3);
}
fn say(s: &mut Sim, t: &str) {
    s.run(0.4);
    s.app.input.as_mut().expect("yazı kutusu").text = t.into();
    s.key(app::Key::Enter);
    s.run(0.3);
}
/// Hava, notlar, saat, radyo
fn more_test(s: &mut Sim) {
    use app::perm;
    use karo_core::mini::WebCmd;
    s.log.clear();
    // Konum izni yokken eski şehir, izin gelince bulunulan yer
    s.app.city = Some(("Ankara".into(), 39.93, 32.86));
    launch(s, "hava");
    answer(s, "air-quality-api.open-meteo.com", AIR);
    answer(s, "api.open-meteo.com/v1/forecast?latitude=39.930", &forecast(1));
    s.shot("w1-simdi");
    s.swipe((500.0, 1500.0), (500.0, 500.0), 0.3, true);
    s.run(1.0);
    s.shot("w1b-asagi");
    s.swipe((500.0, 1500.0), (500.0, 300.0), 0.2, true);
    s.run(1.5);
    s.shot("w1c-dip");
    s.swipe((900.0, 1500.0), (250.0, 1510.0), 0.15, true);
    s.run(0.5);
    s.shot("w2-saatlik");
    s.swipe((900.0, 1500.0), (250.0, 1510.0), 0.15, true);
    s.run(0.5);
    s.shot("w3-gunler");
    dp(s, 100.0, 29.0 + 94.0 + 2.5 * 74.0);
    s.run(0.3);
    s.shot("w3b-gun");
    s.app.event(Event::Back);
    s.run(0.3);
    dp(s, 196.0 - 34.0, -28.0);
    s.log.clear();
    // "Bulunduğum yer": izin istenir, verilince konum gelir
    dp(s, 150.0, 29.0 + 98.0 + 29.0);
    assert!(s.log.contains(&Action::Perm(perm::PLACE)), "{:?}", s.log);
    s.app.event(Event::Perms(perm::PLACE));
    s.run(0.2);
    assert!(s.log.contains(&Action::Locate), "{:?}", s.log);
    s.app.event(Event::Place(Ok(("İzmit".into(), 40.77, 29.94))));
    s.run(0.3);
    answer(s, "forecast?latitude=40.770&longitude=29.940", &forecast(4));
    s.shot("w4-konum");
    assert_eq!(s.app.city.as_ref().map(|c| c.0.as_str()), Some("İzmit"));
    dp(s, 196.0 - 34.0, -28.0);
    dp(s, 196.0, -28.0);
    say(s, "izmir");
    answer(s, "geocoding-api.open-meteo.com", r#"{"results":[{"name":"İzmir","admin1":"İzmir","country":"Türkiye","latitude":38.41,"longitude":27.13},{"name":"İzmirköy","country":"Türkiye","latitude":39.2,"longitude":27.5}]}"#);
    s.shot("w5-arama");
    dp(s, 100.0, 29.0 + 98.0 + 38.0 + 28.0);
    answer(s, "forecast?latitude=38.410", &forecast(4));
    assert!(s.app.shop.data["hava"].contains(&karo_core::mini::b64("İzmit\t40.77\t29.94\t1\nAnkara\t39.93\t32.86\t0\nİzmir\t38.41\t27.13\t0".as_bytes())));
    s.app.event(Event::Home);
    s.run(0.6);
    // Ana sayfadaki hava kutusu uygulamayı açar.
    s.app.place_for_test("karo:w:havasaat");
    let u = s.app.tiles.last().unwrap().uid;
    s.app.tap(Hit::Tile(u));
    s.run(0.8);
    assert!(s.app.in_mini(), "hava kutusu uygulamayı açmadı");
    s.app.event(Event::Home);
    s.run(0.6);
    // Notlar
    launch(s, "notlar");
    write_note(s, "Pazar alışverişi", "1/4", "Süt|Domates|Çay|Ekmek", 6);
    assert!(s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Edit(h)) if h.contains("contenteditable") && h.contains("fresh:1"))));
    assert!(s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Place(Some(_))))));
    page_says(s, "home", "");
    let tile = "karo:u:notlar:1";
    assert!(s.app.pinned(tile));
    close_note(s);
    write_note(s, "Film listesi", "", "Bir Zamanlar Anadolu'da|Eşkıya", 9);
    page_says(s, "pin", "");
    close_note(s);
    write_note(s, "", "", &"Uzun bir günlük yazısı, istediğin kadar sürer. ".repeat(3000), 3);
    page_says(s, "folder", "");
    say(s, "günlük");
    close_note(s);
    // Boş not saklanmaz.
    dp(s, 196.0 - 34.0, -28.0);
    close_note(s);
    s.shot("n1-liste");
    dp(s, -22.0, -28.0);
    s.run(0.4);
    s.shot("n2-menu");
    s.app.event(Event::Back);
    s.app.event(Event::Home);
    s.run(0.8);
    s.app.place_for_test("karo:w:notlarim");
    s.app.place_for_test("karo:u:notlar");
    s.app.place_for_test("karo:u:hava");
    s.app.place_for_test("karo:u:saat");
    s.app.place_for_test("karo:w:radyo");
    s.log.clear();
    let u = s.app.tiles.iter().find(|t| t.app() == Some(tile)).unwrap().uid;
    s.app.tap(Hit::Tile(u));
    s.run(0.8);
    assert!(s.app.in_mini() && s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Edit(h)) if h.contains("Pazar"))));
    // Silinen notun karosu da gider.
    page_says(s, "delete", "");
    assert!(!s.app.pinned(tile));
    s.app.event(Event::Home);
    s.run(0.6);
    // Saat
    s.log.clear();
    launch(s, "saat");
    s.shot("c1-izin");
    dp(s, 100.0, 29.0 + 94.0 + 30.0);
    assert!(s.log.contains(&Action::Perm(perm::NOTIFY)), "{:?}", s.log);
    s.app.event(Event::Perms(perm::ALL));
    for (t, d) in [(1, 0..5), (2, 5..7)] {
        dp(s, 196.0, -28.0);
        s.run(0.2);
        s.swipe((420.0, 700.0), (420.0, 700.0 - 120.0 * t as f32), 0.2, true);
        s.run(1.5);
        let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 56.0;
        let y = 29.0 + 98.0 + (low - 127.0 - 322.0).clamp(130.0, 290.0) + 42.0 + 21.0;
        for i in d {
            dp(s, 19.0 + (i as f32 + 0.5) * (393.0 - 38.0) / 7.0, y);
        }
        if t == 1 {
            dp(s, 100.0, y + 29.0 + 27.0);
            say(s, "İş");
            dp(s, 100.0, y + 29.0 + 81.0);
            assert!(s.log.contains(&Action::PickTone(String::new())), "{:?}", s.log);
            s.app.event(Event::Tone("content://zil/4".into(), "Sabah zili".into()));
            s.run(0.1);
            s.shot("c1-duzenle");
        }
        dp(s, 196.0, -28.0);
    }
    let set = s.log.iter().rev().find_map(|a| if let Action::Alarms(x) = a { Some(karo_core::alarms::parse(x)) } else { None }).expect("alarm kurulmadı");
    assert_eq!((set.len(), set[0].days, set[0].name.as_str(), set[0].tone.as_str(), set[1].days, set[0].m), (2, 31, "İş", "content://zil/4", 96, 30), "{set:?}");
    assert!(set[0].h > 7);
    s.shot("c1-alarmlar");
    for n in ["c2-dunya", "c3-kronometre", "c4-sayac"] {
        s.swipe((900.0, 1900.0), (250.0, 1910.0), 0.15, true);
        s.run(0.4);
        if n == "c3-kronometre" {
            for x in [100.0, 300.0, 300.0, 100.0] {
                dp(s, x, 29.0 + 94.0 + 165.0);
                s.run(1.3);
            }
        }
        s.shot(n);
    }
    let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 56.0;
    dp(s, 196.0, 29.0 + 94.0 + (low - 123.0 - 190.0).clamp(150.0, 290.0) + 20.0 + 54.0 + 24.0);
    s.run(2.0);
    dp(s, 196.0, -28.0);
    s.run(1.0);
    s.shot("c5-sayimlar");
    let set = s.log.iter().rev().find_map(|a| if let Action::Alarms(x) = a { Some(karo_core::alarms::parse(x)) } else { None }).unwrap();
    assert_eq!(set.iter().filter(|a| a.timer).count(), 2);
    // Çalan alarm her şeyin üstündedir; geri tuşu kapatmaz.
    s.app.event(Event::Ring(Some(karo_core::alarms::Ring { name: "İş".into(), at: 0, ..Default::default() })));
    s.run(0.7);
    s.shot("c6-caliyor");
    s.app.event(Event::Back);
    s.app.event(Event::Home);
    assert!(s.app.ring.is_some());
    s.log.clear();
    s.tap(s.app.w * 0.75, s.app.h - s.app.bottom.max(66.0) - 67.0 * 2.75);
    assert!(s.app.ring.is_none() && s.log.contains(&Action::RingEnd(false)), "{:?}", s.log);
    s.app.event(Event::Home);
    s.run(0.6);
    // Radyo: Amerika'daki telefonda Amerika'nın istasyonları
    s.app.event(Event::Country("US".into()));
    s.log.clear();
    launch(s, "radyo");
    assert!(s.log.iter().any(|a| matches!(a, Action::Http(r) if r.url.contains("countrycode=US"))), "{:?}", s.log);
    answer(s, "all.api.radio-browser.info/json/stations/search?hidebroken=true&order=clickcount", &stations());
    s.shot("r1-kesfet");
    dp(s, -22.0, -28.0);
    s.run(0.4);
    s.shot("r1b-menu");
    s.app.event(Event::Back);
    s.run(0.4);
    dp(s, 150.0, 29.0 + 94.0 + 44.0 + 4.0 * 32.0 + 93.0);
    assert!(s.log.iter().any(|a| matches!(a, Action::Radio(u, n) if u.starts_with("https://yayin.ornek/") && !n.is_empty())), "{:?}", s.log);
    s.app.event(Event::Radio(2));
    s.run(0.6);
    s.shot("r2-caliyor");
    // Dört istek yanıtsızken beşincisi bekler, yer boşalınca gider.
    for _ in 0..5 {
        dp(s, 196.0 + 84.0, 29.0 + 94.0 + (s.app.h / 2.75 - s.app.bottom / 2.75 - 56.0 - 123.0) * 0.46 + 150.0);
        s.run(0.3);
    }
    let asked = |s: &Sim| s.log.iter().filter(|a| matches!(a, Action::Http(r) if r.url.contains("/json/url/"))).count();
    let n = asked(s);
    assert!(n == 4, "{n}");
    s.app.event(Event::Http { tag: 24, body: Ok("{}".into()) });
    s.run(0.2);
    assert_eq!(asked(s), 5);
    s.app.event(Event::Radio(2));
    s.run(0.3);
    dp(s, 196.0 - 34.0, -28.0);
    s.app.event(Event::Back);
    s.run(0.6);
    assert!(!s.app.in_mini() && s.app.radio == 2);
    launch(s, "radyo");
    s.swipe((900.0, 700.0), (250.0, 710.0), 0.15, true);
    s.run(0.4);
    s.shot("r3-sevilen");
    s.app.event(Event::Home);
    s.run(1.2);
    s.app.start.to(99_999.0);
    s.run(1.5);
    s.shot("t1-karolar");
    // Kutudaki düğme uygulamayı açmadan susturur.
    s.log.clear();
    let u = s.app.tiles.iter().find(|t| t.app() == Some("karo:w:radyo")).unwrap().uid;
    s.app.tap(Hit::W(u, 1));
    assert!(s.log.iter().chain(&s.app.actions).any(|a| matches!(a, Action::Radio(u, _) if u.is_empty())));
    s.app.event(Event::Radio(0));
    // İzin sayfası
    s.app.event(Event::Perms(perm::EXACT | perm::FULL));
    s.app.open(Page::System);
    s.run(0.8);
    s.shot("p1-izinler");
    s.app.event(Event::Home);
    s.app.event(Event::Country("TR".into()));
    s.app.start.to(0.0);
    s.run(0.6);
}

/// Mağaza ve içindeki uygulamalar
fn shop50(s: &mut Sim) {
    use app::ShopAct as Do;
    use karo_core::mini::{MediaCmd, WebCmd, SHOP};
    assert!(s.app.pinned(SHOP));
    s.app.open(Page::Store);
    s.run(0.1);
    s.app.event(Event::Http { tag: 22, body: Ok(pack("catalog.json")) });
    s.run(0.8);
    s.shot("s04-magaza");
    s.swipe((900.0, 1700.0), (300.0, 1710.0), 0.15, true);
    s.run(0.8);
    assert_eq!(s.app.shop.tab, 1);
    s.swipe((300.0, 1700.0), (900.0, 1710.0), 0.15, true);
    s.run(0.8);
    for (i, n) in APPS.iter().enumerate() {
        s.app.tap(Hit::Set(Set::Shop(Do::Show(0, i as u8))));
        s.run(0.5);
        assert_eq!(s.app.shop.pick, *n);
        s.shot(&format!("s06-{n}"));
        s.app.event(Event::Back);
    }
    s.app.shop.pick = "internet".into();
    let good = pack("internet.wka");
    for bad in [good.replacen("Windows", "Windovs", 1), pack("hesap.wka"), "<html>".into()] {
        s.setting(Set::Shop(Do::Get));
        s.app.event(Event::Http { tag: 23, body: Ok(bad) });
        s.run(0.1);
        assert!(s.app.shop.have.is_empty() && !s.app.shop.err.is_empty());
    }
    for n in APPS {
        install(s, n);
        s.setting(Set::Shop(Do::Pin));
    }
    s.app.event(Event::Home);
    s.run(2.5);
    s.app.start.to(99999.0);
    s.run(1.0);
    s.shot("s12-karolar");
    more_test(s);
    calc_test(s);
    photo_test(s);
    net_test(s);
    // Kaldırma
    s.app.shop.pick = "internet".into();
    s.setting(Set::Shop(Do::Remove));
    assert_eq!(s.app.shop.have.len(), 7);
    s.setting(Set::Shop(Do::Remove));
    assert!(s.app.shop.have.len() == 6 && !s.app.pinned("karo:u:internet"));
    // 5.1'den gelen telefonda eski tarayıcı gider.
    let saved: HashMap<String, String> = HashMap::from([
        ("magaza".into(), "kasif internet".into()), ("uyg-kasif".into(), good.clone()), ("uyg-internet".into(), good.clone()), ("web".into(), "1".into()),
        ("duzen".into(), "karo 1\nT\t2x2\t0\t0\tkaro:u:kasif\nT\t2x2\t2\t0\tkaro:u:internet\n".into()),
    ]);
    let b = App::new(&|n| saved.get(n).cloned());
    assert_eq!((b.shop.have.len(), b.pinned("karo:u:kasif"), b.pinned("karo:u:internet")), (1, false, true));
    assert!(b.actions.contains(&Action::Web(WebCmd::Erase)) && b.actions.contains(&Action::Save("magaza", "internet".into())));
    // Rastgele dokunuş: hiçbir uygulama durmamalı.
    install(s, "internet");
    let mut q = 12345u32;
    let mut rnd = |n: u32| {
        q ^= q << 13;
        q ^= q >> 17;
        q ^= q << 5;
        q % n
    };
    for id in APPS {
        for k in 0..400 {
            if !s.app.in_mini() {
                launch(s, id);
                s.app.event(news(23, 1, ""));
                s.app.event(news(20, 0, &archive(true)));
            }
            let p = (rnd(W as u32) as f32, rnd(H as u32) as f32);
            match rnd(10) {
                0 => s.app.event(Event::Back),
                1 | 2 => s.app.event(news(if id == "internet" || id == "fotograf" { rnd(25) } else { 25 + rnd(7) }, rnd(70), ["", "https://a.b/c?d=e", "x", "5 0 0", "https://uzun.ornek.com.tr/ğ"][rnd(5) as usize])),
                6 if id == "hava" => s.app.event(news(30, rnd(3), &format!("1{}", forecast(rnd(99) as i32)))),
                6 if id == "radyo" => s.app.event(news(30, 1, &format!("1{}", stations()))),
                3 if s.app.input.is_some() => {
                    s.write("deneme.com");
                    s.key(app::Key::Enter);
                }
                4 => s.swipe(p, (rnd(W as u32) as f32, rnd(H as u32) as f32), 0.06, true),
                5 => s.app.event(Event::Pinch(0.7 + rnd(60) as f32 / 100.0)),
                _ => s.tap(p.0, p.1),
            }
            serve(s, 0.05);
            assert!(!s.app.mini_dead(), "{id} durdu (adım {k})");
        }
        s.shot(&format!("s30-{id}"));
        s.log.clear();
        s.app.event(Event::Home);
        s.run(0.8);
    }
    let _ = MediaCmd::List;
}
/// Hesap makinesi tuşu: alttaki 4x5 ızgarada (sütun, satır)
fn calc_key(s: &mut Sim, c: usize, r: usize, top: f32) {
    let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 56.0 - 6.0;
    let h = (low - top) / 5.0;
    dp(s, 8.0 + (c as f32 + 0.5) * 94.0, top + (r as f32 + 0.5) * h);
}
fn calc_test(s: &mut Sim) {
    launch(s, "hesap");
    s.shot("h1-standart");
    let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 62.0;
    let y0 = s.app.top / 2.75 + 94.0;
    let top = y0 + (low - y0) * 0.27 + 44.0;
    // 12 + 34 × 5 =
    for (c, r) in [(0, 3), (1, 3), (3, 3), (2, 3), (0, 2), (3, 1), (1, 2)] {
        calc_key(s, c, r, top);
    }
    s.shot("h2-yazarken");
    calc_key(s, 3, 4, top);
    s.shot("h3-sonuc");
    let saved = s.app.shop.data.get("hesap").cloned().unwrap_or_default();
    assert!(saved.contains(&karo_core::mini::b64("12+34×5\t182".as_bytes())), "geçmiş: {saved}");
    for (k, n) in [(1, "bilimsel"), (1, "programci"), (1, "cevirici")] {
        // Sıradaki başlığa dokun
        let _ = k;
        let hit = s.app.w * 0.86;
        s.tap(hit, (s.app.top / 2.75 + 60.0) * 2.75);
        s.run(0.4);
        s.shot(&format!("h4-{n}"));
    }
    s.app.event(Event::Http { tag: 1, body: Ok(r#"{"base":"EUR","date":"2026-12-31","rates":{"USD":1.17,"TRY":52.4,"GBP":0.87,"JPY":183.0,"CHF":0.93}}"#.into()) });
    dp(s, 40.0, 29.0 + 94.0 + 16.0);
    s.run(0.5);
    s.shot("h5-para");
    s.app.event(Event::Home);
    s.run(0.6);
}
fn photo_test(s: &mut Sim) {
    use karo_core::mini::MediaCmd;
    s.log.clear();
    launch(s, "fotograf");
    assert!(s.log.contains(&Action::Media(MediaCmd::List)));
    s.app.event(news(23, 0, ""));
    s.run(0.3);
    s.shot("f0-izin");
    dp(s, 180.0, 29.0 + 94.0 + 44.0 + 4.0 * 23.0 + 20.0);
    assert!(s.log.contains(&Action::Media(MediaCmd::Permit)), "{:?}", s.log);
    s.app.event(news(23, 1, ""));
    s.app.event(news(20, 0, &archive(true)));
    serve(s, 1.5);
    s.shot("f1-tumu");
    s.swipe((500.0, 1700.0), (500.0, 500.0), 0.15, true);
    serve(s, 3.0);
    s.shot("f2-kaydi");
    let (k, _) = live(s, 4.0);
    println!("fotoğraflar boşta: 4 sn'de {k} kare");
    assert!(k < 12);
    dp(s, 200.0, 90.0 - 29.0 + 25.0);
    serve(s, 1.5);
    s.shot("f3-albumler");
    dp(s, 90.0, 220.0);
    serve(s, 1.5);
    s.shot("f4-album");
    dp(s, 60.0, 29.0 + 98.0 + 44.0 + 40.0);
    serve(s, 1.2);
    s.shot("f5-tam");
    s.swipe((800.0, 1100.0), (200.0, 1110.0), 0.12, true);
    serve(s, 1.0);
    s.shot("f6-sonraki");
    for _ in 0..8 {
        s.app.event(Event::Pinch(1.1));
    }
    serve(s, 0.4);
    s.shot("f7-buyuk");
    s.app.event(Event::Back);
    s.run(0.2);
    s.log.clear();
    let bar = -28.0;
    dp(s, 196.0 - 42.0, bar);
    serve(s, 1.0);
    s.shot("f8-duzenle");
    dp(s, 90.0, bar - 28.0 - 132.0 + 20.0 + 0.0);
    dp(s, 196.0 + 120.0, -56.0 - 18.0);
    serve(s, 0.4);
    dp(s, 232.0, -56.0 - 132.0 + 20.0);
    serve(s, 1.0);
    s.shot("f9-filtre");
    dp(s, 232.0, bar);
    assert!(s.log.iter().any(|a| matches!(a, Action::Media(MediaCmd::Save(_, o)) if !o.is_empty())), "{:?}", s.log);
    s.app.event(news(22, 1, ""));
    s.run(0.3);
    for _ in 0..6 {
        s.app.event(Event::Back);
        s.run(0.2);
    }
    assert!(s.app.stack.last() != Some(&Page::Run));
    s.app.event(Event::Home);
    s.run(0.6);
}
fn net_test(s: &mut Sim) {
    use karo_core::mini::WebCmd;
    launch(s, "internet");
    s.shot("i1-baslangic");
    dp(s, -22.0, -28.0);
    s.run(0.4);
    s.shot("i2-menu");
    dp(s, -22.0, -28.0);
    dp(s, 150.0, s.app.top / (W as f32 / 392.727) + 45.0);
    assert!(s.app.input.is_some(), "adres kutusu açılmalı");
    s.write("ornek.org");
    s.shot("i3-adres");
    s.log.clear();
    s.key(app::Key::Enter);
    s.run(1.0);
    let has = |s: &Sim, c: WebCmd| s.log.contains(&Action::Web(c));
    assert!(has(s, WebCmd::Tab(1)) && has(s, WebCmd::Load("https://ornek.org".into())), "{:?}", s.log);
    page(s, "https://ornek.org/", "Örnek Alan", 7);
    s.run(0.6);
    assert!(s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Script(j)) if j.contains("onetrust"))));
    s.shot("i4-sayfa");
    let full = placed(s).expect("web penceresi");
    println!("web yeri: {full:?}");
    // Koyu sayfalar: web motoruna bildirilir, yeni Android'de betik çalışmaz.
    s.log.clear();
    dp(s, -22.0, -28.0);
    s.run(0.4);
    let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 56.0;
    let top = s.app.top / 2.75;
    dp(s, 100.0, low - (low - top) * 0.66 + 8.0 + 3.5 * 50.0);
    assert!(s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Options(o)) if o.contains('n'))), "{:?}", s.log);
    page(s, "https://ornek.org/", "Örnek Alan", 7);
    assert!(!s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Script(j)) if j.contains("invert"))));
    s.app.event(news(15, 0, "https://ornek.org/izle?v=2"));
    dp(s, -22.0, -28.0);
    s.run(0.4);
    s.shot("i5-menu");
    let cut = placed(s).unwrap();
    assert!(cut[3] < full[3] && cut[3] > 200 && cut[1] == full[1], "{cut:?}");
    s.app.event(Event::Back);
    s.run(0.4);
    assert_eq!(placed(s), Some(full));
    s.app.event(news(10, 0, "https://tr.wikipedia.org/wiki/Karo?utm_source=x"));
    s.run(0.3);
    s.shot("i6-baglanti");
    dp(s, 100.0, -56.0 - 262.0 + 64.0 + 22.0);
    assert!(has(s, WebCmd::Tab(2)) && has(s, WebCmd::Load("https://tr.wikipedia.org/wiki/Karo".into())), "{:?}", s.log);
    page(s, "https://tr.wikipedia.org/wiki/Karo", "Karo - Vikipedi", 0);
    dp(s, -126.0, -28.0);
    serve(s, 0.5);
    s.shot("i7-sekmeler");
    assert_eq!(placed(s), None);
    dp(s, 90.0, 200.0);
    assert!(has(s, WebCmd::Tab(1)) && placed(s).is_some());
    s.log.clear();
    s.app.event(Event::Home);
    s.run(1.0);
    assert!(has(s, WebCmd::Place(None)));
    launch(s, "internet");
    assert_eq!(placed(s), Some(full));
    s.app.event(Event::Resize { w: H as f32, h: W as f32, density: 2.75, top: 80.0, bottom: 0.0 });
    s.run(0.5);
    s.app.event(Event::Resize { w: W as f32, h: H as f32, density: 2.75, top: 80.0, bottom: 0.0 });
    s.run(0.5);
    assert!(s.app.in_mini() && placed(s) == Some(full) && !s.app.mini_dead());
    let (k, _) = live(s, 5.0);
    println!("tarayıcı boşta: 5 sn'de {k} kare");
    assert!(k < 12, "{k}");
    // Eklentiler sayfası
    s.app.event(news(8, 0, "net::ERR_NAME_NOT_RESOLVED"));
    s.run(0.3);
    s.shot("i8-hata");
    page(s, "https://ornek.org/", "Örnek Alan", 7);
    s.log.clear();
    s.app.event(Event::Back);
    s.run(0.2);
    assert!(has(s, WebCmd::Back), "{:?}", s.log);
    dp(s, -80.0, -28.0);
    s.shot("i9-siliniyor");
    s.run(1.0);
    assert!(has(s, WebCmd::Erase));
    dp(s, -22.0, -28.0);
    s.run(0.4);
    dp(s, 90.0, -56.0 - 16.0 - 50.0 - 20.0);
    s.shot("i10-eklentiler");
    s.app.event(Event::Back);
    s.run(0.2);
    dp(s, -22.0, -28.0);
    s.run(0.4);
    dp(s, 90.0, -56.0 - 26.0);
    s.shot("i11-ayarlar");
    s.app.event(Event::Back);
    s.app.event(Event::Back);
    s.run(1.0);
    assert!(s.app.stack.is_empty());
    // Tarayıcı olarak seçilirse WinKaroid'deki bağlantılar burada açılır.
    s.log.clear();
    let r = karo_core::kinds::ROLES.iter().position(|r| r.1 == "tarayici").unwrap();
    s.app.set_role_for_test(r, "karo:u:internet");
    s.setting(Set::Web(0));
    s.run(0.8);
    assert!(s.app.in_mini() && s.log.iter().any(|a| matches!(a, Action::Web(WebCmd::Load(u)) if u.contains("github.com"))), "{:?}", s.log);
    s.app.event(Event::Home);
    s.run(0.6);
    s.app.set_role_for_test(r, "");
}

/// Mağazadaki ekran görüntüleri ve tanıtım: iki dilde
fn shopshow(s: &mut Sim) {
    s.app.event(Event::Http { tag: 22, body: Ok(pack("catalog.json")) });
    for id in APPS {
        install(s, id);
    }
    s.app.event(Event::Http { tag: 1, body: Ok(r#"{"base":"EUR","date":"2026-12-31","rates":{"USD":1.17,"TRY":52.4,"GBP":0.87,"JPY":183.0,"CHF":0.93}}"#.into()) });
    s.run(3.0);
    s.app.event(Event::Perms(app::perm::ALL));
    for (lang, en) in [("tr", false), ("en", true)] {
        s.app.event(Event::SystemEnglish(en));
        s.app.shop.data.clear();
        s.app.city = Some(((if en { "London" } else { "Ankara" }).into(), 39.93, 32.86));
        s.log.clear();
        launch(s, "hava");
        answer(s, "air-quality", AIR);
        answer(s, "forecast?", &forecast(1));
        s.shot(&format!("hava-{lang}-1"));
        s.swipe((500.0, 1500.0), (500.0, 300.0), 0.2, true);
        s.run(1.6);
        s.shot(&format!("hava-{lang}-2"));
        for _ in 0..2 {
            s.swipe((900.0, 1500.0), (250.0, 1510.0), 0.15, true);
            s.run(0.5);
        }
        s.shot(&format!("hava-{lang}-3"));
        s.app.event(Event::Home);
        s.run(0.5);
        launch(s, "notlar");
        let lists: [(&str, &str, &str, usize); 6] = if en {
            [("Shopping", "1/4", "Milk|Tomatoes|Tea|Bread", 6), ("Books to read", "", "Dune|Solaris", 9), ("Home", "", "Call the plumber on Monday", 7), ("App ideas", "", "Calendar|Files", 12), ("Garden", "0/1", "Water the basil", 11), ("Trip plan", "2/4", "We leave early on Saturday. The ferry is at 8:30.|Charger|Sunscreen|Book", 3)]
        } else {
            [("Alışveriş", "1/4", "Süt|Domates|Çay|Ekmek", 6), ("Okunacaklar", "", "Tutunamayanlar|Solaris", 9), ("Ev", "", "Pazartesi tesisatçıyı ara", 7), ("Fikirler", "", "Takvim|Dosyalar", 12), ("Bahçe", "0/1", "Fesleğeni sula", 11), ("Tatil planı", "2/4", "Cumartesi erkenden yola çıkıyoruz. Feribot 08.30.|Şarj aleti|Güneş kremi|Kitap", 3)]
        };
        for (t, d, x, c) in lists {
            write_note(s, t, d, x, c);
            if c == 3 {
                // Düzenleyicinin resmi sonradan yerine konur.
                s.shot(&format!("notlar-{lang}-2"));
                s.shot(&format!("notlar-{lang}-3"));
            }
            close_note(s);
        }
        s.shot(&format!("notlar-{lang}-1"));
        s.app.event(Event::Home);
        s.run(0.5);
        launch(s, "saat");
        let set = if en { ["1\t1\t7\t15\t31\t0\tWork\t\t1\t0\t", "2\t1\t9\t30\t96\t0\t\t\t1\t0\t", "3\t0\t6\t0\t1\t0\tGym\t\t1\t0\t"] } else { ["1\t1\t7\t15\t31\t0\tİş\t\t1\t0\t", "2\t1\t9\t30\t96\t0\t\t\t1\t0\t", "3\t0\t6\t0\t1\t0\tSpor\t\t1\t0\t"] };
        let b = |x: &str| karo_core::mini::b64(x.as_bytes());
        s.app.event(Event::Home);
        s.run(0.5);
        launch(s, "hesap");
        s.app.event(Event::Home);
        s.app.shop.data.insert("saat".into(), format!("{} {}\n{} {}\n", b("alarm"), b(&set.join("\n")), b("ayar"), b("0 0 0 0 0 0 7 15")));
        s.run(0.5);
        launch(s, "saat");
        s.shot(&format!("saat-{lang}-1"));
        s.swipe((900.0, 1900.0), (250.0, 1910.0), 0.15, true);
        s.run(0.4);
        s.shot(&format!("saat-{lang}-3"));
        s.app.event(Event::Ring(Some(karo_core::alarms::Ring { name: if en { "Work" } else { "İş" }.into(), at: 0, ..Default::default() })));
        s.run(0.7);
        s.shot(&format!("saat-{lang}-2"));
        s.app.event(Event::Ring(None));
        s.app.event(Event::Home);
        s.run(0.5);
        s.log.clear();
        launch(s, "radyo");
        answer(s, "stations/search", &stations());
        s.shot(&format!("radyo-{lang}-2"));
        for k in [1.0, 3.0, 4.0] {
            dp(s, 150.0, 29.0 + 94.0 + 44.0 + 4.0 * 32.0 + k * 62.0 + 31.0);
            dp(s, 196.0 - 34.0, -28.0);
            s.app.event(Event::Radio(2));
            s.run(0.4);
            if k < 4.0 {
                for _ in 0..2 {
                    s.swipe((900.0, 700.0), (250.0, 710.0), 0.15, true);
                    s.run(0.4);
                }
            }
        }
        s.shot(&format!("radyo-{lang}-1"));
        s.swipe((900.0, 700.0), (250.0, 710.0), 0.15, true);
        s.run(0.4);
        s.shot(&format!("radyo-{lang}-3"));
        s.app.event(Event::Radio(0));
        s.app.event(Event::Home);
        s.run(0.5);
    }
    for (lang, en) in [("tr", false), ("en", true)] {
        s.app.event(Event::SystemEnglish(en));
        s.app.shop.data.clear();
        launch(s, "internet");
        s.shot(&format!("internet-{lang}-1"));
        for (u, t) in [("wikipedia.org/wiki/Nokia_Lumia", "Nokia Lumia"), ("rust-lang.org", "Rust Programming Language"), ("github.com/benmeric/winkaroid", "WinKaroid")] {
            dp(s, 150.0, s.app.top / (W as f32 / 392.727) + 45.0);
            s.run(0.5);
            s.app.input.as_mut().unwrap().text = u.into();
            s.key(app::Key::Enter);
            s.run(0.5);
            page(s, &format!("https://{u}"), t, 5);
            dp(s, -126.0, -28.0);
            serve(s, 0.3);
            dp(s, 196.0, -28.0);
        }
        s.app.event(Event::Back);
        s.run(0.5);
        dp(s, -22.0, -28.0);
        s.run(0.5);
        s.shot(&format!("internet-{lang}-2"));
        println!("menü {:?}", placed(s));
        s.app.event(Event::Back);
        s.run(0.3);
        dp(s, -126.0, -28.0);
        serve(s, 0.4);
        s.shot(&format!("internet-{lang}-3"));
        s.app.event(Event::Home);
        s.run(0.5);

        launch(s, "fotograf");
        s.app.event(news(23, 1, ""));
        s.app.event(news(20, 0, &archive(!en)));
        serve(s, 1.5);
        s.shot(&format!("fotograf-{lang}-1"));
        dp(s, 60.0, 250.0);
        serve(s, 1.0);
        s.shot(&format!("fotograf-{lang}-2"));
        dp(s, 196.0 - 42.0, -28.0);
        serve(s, 0.8);
        dp(s, 196.0 + 120.0, -74.0);
        dp(s, 90.0 + 50.0, -56.0 - 112.0);
        serve(s, 0.8);
        s.shot(&format!("fotograf-{lang}-3"));
        s.app.event(Event::Home);
        s.run(0.5);

        launch(s, "hesap");
        let low = s.app.h / 2.75 - s.app.bottom / 2.75 - 62.0;
        let y0 = s.app.top / 2.75 + 94.0;
        let top = y0 + (low - y0) * 0.27 + 44.0;
        for (c, r) in [(0, 3), (1, 1), (1, 2), (1, 4), (3, 3), (0, 1), (2, 3), (3, 1), (2, 1)] {
            calc_key(s, c, r, top);
        }
        s.shot(&format!("hesap-{lang}-1"));
        for k in [2, 3] {
            for _ in 0..k - 1 {
                s.tap(s.app.w * 0.86, (s.app.top / 2.75 + 60.0) * 2.75);
                s.run(0.4);
            }
            if k == 3 {
                dp(s, 40.0, 29.0 + 94.0 + 16.0);
            }
            s.shot(&format!("hesap-{lang}-{k}"));
        }
        s.app.event(Event::Home);
        s.run(0.5);
    }
    s.app.open(Page::Store);
    s.run(1.0);
    s.shot("m1-store");
    s.app.event(Event::Home);
    s.run(1.0);
    for id in [karo_core::mini::SHOP, "karo:u:internet", "karo:u:hava", "karo:u:radyo", "karo:u:notlar", "karo:u:saat"] {
        s.app.place_for_test(id);
    }
    s.app.start.to(99999.0);
    s.run(1.0);
    s.shot("m0-tiles");
}
