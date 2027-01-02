//! Yazı yazılan ekranlar: internette arama, yapay zekâ sohbeti, ayarlarda arama ve kısa giriş kartı.
use crate::app::*;
use crate::canvas::{Canvas, Color, Rect, WHITE};
use crate::feed::ENGINES;
use crate::ground;
use crate::icons as ic;
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::view::{ease_out, pose, smooth, Theme};
use crate::widgets::W;

pub(crate) fn draw(a: &App, cv: &mut Canvas, t: &Theme) {
    cv.save();
    let Some(i) = &a.input else {
        cv.rect(Rect::new(0.0, 0.0, a.w, a.h), t.bg.a(0.6 * a.input_a));
        return cv.restore();
    };
    match &i.what {
        w if engine(w).is_some() || *w == Ask::Web => search(a, cv, t, &i.text),
        Ask::Find => finder(a, cv, t, &i.text),
        Ask::Ai(_, w) => chat(a, cv, t, &i.text, *w),
        w => card(a, cv, t, w, &i.text),
    }
    cv.restore();
}

/// Mağazadaki tarayıcının ve arama çubuğunun sabit motoru (ENGINES sırası)
pub(crate) fn engine(w: &Ask) -> Option<u8> {
    match w {
        Ask::On(k) => Some(*k),
        Ask::Mini(_, k @ 10.., _) => Some(k - 10),
        _ => None,
    }
}
/// Bu yazı alanında hangi motor aranacak; arama alanı değilse `None`
pub(crate) fn engine_of(a: &App, w: &Ask) -> Option<u8> {
    engine(w).or((*w == Ask::Web).then_some(a.cfg.engine))
}

/// Ekranda klavyenin üst sınırı. Telefonun kendi klavyesinin boyu bilinmediğinden pay bırakılır.
fn floor(a: &App) -> f32 {
    if a.cfg.ime == 0 { a.h - a.kb_height() * a.kb_a } else { a.h * 0.55 }
}

fn soft(a: &App) -> Color {
    if a.cfg.dark { Color::hex(0x232326) } else { Color::hex(0xececef) }
}

/// Yuvarlak kenarlı zemin; WinKaroid'in köşe ayarından bağımsızdır.
fn pill(cv: &mut Canvas, r: Rect, q: f32, c: Color) {
    let was = (cv.shape, cv.shine);
    (cv.shape, cv.shine) = (2, false);
    cv.tile(r, q / 0.9, c, None);
    (cv.shape, cv.shine) = was;
}

fn caret(a: &App, cv: &mut Canvas, x: f32, y: f32, h: f32, c: Color) {
    cv.rect(Rect::new(x, y - h * 0.5, 1.8 * a.s, h), c);
}

/// Tek satırlık yazı alanı: uzun yazının sonu görünür.
#[allow(clippy::too_many_arguments)]
fn field(a: &App, cv: &mut Canvas, t: &Theme, r: Rect, txt: &str, hint: &str, z: f32) {
    cv.save();
    cv.clip(r);
    let y = r.cy() + z * 0.36;
    if txt.is_empty() {
        cv.text_fit(hint, r.x + 5.0 * a.s, y, Light, z, t.dim, r.w - 6.0 * a.s);
        caret(a, cv, r.x, r.cy(), z * 1.25, t.acc);
    } else {
        let w = cv.measure(txt, Light, z);
        let x = r.x - (w - r.w + 8.0 * a.s).max(0.0);
        cv.text(txt, x, y, Light, z, t.fg);
        caret(a, cv, x + w + 2.0 * a.s, r.cy(), z * 1.25, t.acc);
    }
    cv.restore();
}

fn knob(a: &App, cv: &mut Canvas, cx: f32, cy: f32, icon: char, z: f32, c: Color, hit: Hit) {
    let r = Rect::new(cx - 23.0 * a.s, cy - 24.0 * a.s, 46.0 * a.s, 48.0 * a.s);
    pose(a, cv, r, hit);
    cv.icon(icon, cx, cy, z * a.s, c);
    cv.hit(r, hit);
    cv.restore();
}

/// Üstteki arama alanı; altındaki boşluğun başladığı y değerini döndürür.
fn top_bar(a: &App, cv: &mut Canvas, t: &Theme, txt: &str, hint: &str) -> f32 {
    let (s, f) = (a.s, ease_out(a.input_a));
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    cv.fade(smooth(a.input_a));
    cv.rect(full, t.bg.a(0.985));
    cv.hit(full, Hit::Block);
    let m = 14.0 * s;
    // Alan, dokunulan yerden yukarı süzülür.
    let r = Rect::new(m, a.top + 12.0 * s + (1.0 - f) * 60.0 * s, a.w - 2.0 * m, 54.0 * s);
    pill(cv, r, 27.0 * s, soft(a));
    knob(a, cv, r.x + 27.0 * s, r.cy(), ic::ARROW_BACK, 23.0, t.fg, Hit::InputCancel);
    field(a, cv, t, Rect::new(r.x + 54.0 * s, r.y, r.w - 108.0 * s, r.h), txt, hint, 19.0 * s);
    let (icon, hit) = if txt.is_empty() { (ic::CONTENT_PASTE, Hit::Paste) } else { (ic::CLOSE, Hit::InputClear) };
    knob(a, cv, r.x + r.w - 28.0 * s, r.cy(), icon, 21.0, t.dim, hit);
    r.y + r.h + 14.0 * s
}

fn row(a: &App, cv: &mut Canvas, t: &Theme, y: &mut f32, icon: char, txt: &str, end: Option<char>, hit: Hit, strong: bool) {
    let s = a.s;
    let r = Rect::new(0.0, *y, a.w, 50.0 * s);
    pose(a, cv, r, hit);
    cv.icon(icon, 40.0 * s, r.cy(), 22.0 * s, if strong { t.acc } else { t.dim });
    cv.text_fit(txt, 68.0 * s, r.cy() + 6.0 * s, if strong { Bold } else { Light }, 17.5 * s, t.fg, a.w - 120.0 * s);
    if let Some(e) = end {
        cv.icon(e, a.w - 34.0 * s, r.cy(), 19.0 * s, t.dim);
    }
    cv.hit(r, hit);
    cv.restore();
    *y += r.h;
}

fn search(a: &App, cv: &mut Canvas, t: &Theme, txt: &str) {
    let s = a.s;
    let what = a.input.as_ref().map(|i| &i.what);
    let fixed = what.and_then(engine);
    // Tarayıcının içinden açıldıysa yalnız adres ve arama: geçmiş ve uygulamalar karışmaz.
    let inside = matches!(what, Some(Ask::Mini(..)));
    let e = ENGINES[(fixed.unwrap_or(a.cfg.engine) as usize).min(ENGINES.len() - 1)].0;
    let hint = if tr::english() { format!("Search {e} or type an address") } else { format!("{e}'da ara ya da adres yaz") };
    let hint = if tr::english() || e.ends_with(['a', 'ı', 'o', 'u']) { hint } else { format!("{e} ile ara ya da adres yaz") };
    let mut y = top_bar(a, cv, t, txt, &hint);
    let low = floor(a);
    // Motorlar: yana dizilir, dokununca değişir
    let mut x = 14.0 * s;
    for (k, m) in ENGINES.iter().enumerate().filter(|_| fixed.is_none()) {
        let w = cv.measure(m.0, Light, 14.0 * s) + 24.0 * s;
        if x + w > a.w - 8.0 * s {
            x = 14.0 * s;
            y += 40.0 * s;
        }
        let r = Rect::new(x, y, w, 33.0 * s);
        let hit = Hit::Engine(k as u8);
        let on = k == a.cfg.engine as usize;
        pose(a, cv, r, hit);
        pill(cv, r, 16.0 * s, if on { t.acc } else { soft(a) });
        cv.text(m.0, x + 12.0 * s, r.cy() + 5.0 * s, Light, 14.0 * s, if on { ground::ink(t.acc) } else { t.fg });
        cv.hit(r, hit);
        cv.restore();
        x += w + 7.0 * s;
    }
    y += if fixed.is_none() { 46.0 } else { 4.0 } * s;
    let q = txt.trim();
    if !q.is_empty() {
        let addr = crate::feed::address(q);
        let name = if addr.is_some() { format!("{} {q}", l("Adrese git:", "Go to")) } else { format!("\"{q}\"  ·  {e}") };
        row(a, cv, t, &mut y, if addr.is_some() { ic::PUBLIC } else { ic::SEARCH }, &name, Some(ic::NORTH_EAST), Hit::InputOk, true);
        for (k, h) in a.hints.1.iter().enumerate() {
            if y + 50.0 * s > low || a.hints.0.is_empty() {
                break;
            }
            // Yazılanla aynı olan öneri üstte zaten var.
            if tr::fold(h) != tr::fold(q) {
                let end = Rect::new(a.w - 62.0 * s, y, 62.0 * s, 50.0 * s);
                row(a, cv, t, &mut y, ic::SEARCH, h, Some(ic::NORTH_WEST), Hit::Sugg(k as u8), false);
                cv.hit(end, Hit::Sugg(100 + k as u8));
            }
        }
        if inside {
            return;
        }
        if a.service().is_some() {
            row(a, cv, t, &mut y, ic::AUTO_AWESOME, &format!("{} {}", a.service().map_or("", |x| x.1.name), l("ile yanıtla", "- ask")), None, Hit::Hint(9), false);
        }
        // Telefondaki uygulamalar
        let mut v: Vec<(u8, usize)> = a.apps.iter().enumerate().filter_map(|(i, x)| tr::match_rank(&x.label, q).map(|r| (r, i))).collect();
        v.sort();
        if !v.is_empty() && y + 90.0 * s < low {
            let z = (a.w - 20.0 * s) / 5.0;
            for (k, (_, i)) in v.iter().take(5).enumerate() {
                let r = Rect::new(10.0 * s + k as f32 * z, y + 6.0 * s, z, 84.0 * s);
                pose(a, cv, r, Hit::App(*i));
                crate::pages::app_plate(a, cv, t, &a.apps[*i].id, Rect::new(r.cx() - 25.0 * s, r.y + 2.0 * s, 50.0 * s, 50.0 * s));
                let lab = &a.apps[*i].label;
                let w = cv.measure(lab, Light, 12.0 * s).min(z - 6.0 * s);
                cv.text_fit(lab, r.cx() - w / 2.0, r.y + 70.0 * s, Light, 12.0 * s, t.fg, z - 4.0 * s);
                cv.hit(r, Hit::App(*i));
                cv.restore();
            }
            y += 94.0 * s;
        }
    }
    if inside {
        if y + 90.0 * s < low {
            cv.paragraph(l("Adres yazarsan doğrudan açılır, başka şey yazarsan aranır. Burada yazdıkların saklanmaz.", "Type an address to open it, or anything else to search. What you type here is not kept."), 18.0 * s, y + 24.0 * s, Light, 15.0 * s, t.dim, a.w - 36.0 * s, 3);
        }
        return;
    }
    let f = tr::fold(q);
    let v: Vec<(usize, &String)> = a.live.recent.iter().enumerate().filter(|x| q.is_empty() || tr::fold(x.1).contains(&f)).collect();
    if !v.is_empty() && y + 80.0 * s < low {
        cv.text(l("Son aramalar", "Recent"), 18.0 * s, y + 24.0 * s, Bold, 14.0 * s, t.acc);
        let c = l("temizle", "clear");
        let w = cv.measure(c, Light, 14.0 * s);
        cv.text(c, a.w - w - 18.0 * s, y + 24.0 * s, Light, 14.0 * s, t.dim);
        cv.hit(Rect::new(a.w - w - 36.0 * s, y, w + 36.0 * s, 38.0 * s), Hit::ClearRecent);
        y += 36.0 * s;
        for (i, x) in v {
            if y + 48.0 * s > low {
                break;
            }
            row(a, cv, t, &mut y, ic::HISTORY, x, Some(ic::NORTH_WEST), Hit::Recent(i), false);
        }
    } else if q.is_empty() && y + 90.0 * s < low {
        cv.paragraph(l("Aradıkların burada durur, yalnız telefonunda saklanır. Uygulama adı yazarsan o da çıkar.", "Your searches stay here, only on this phone. App names work too."), 18.0 * s, y + 24.0 * s, Light, 15.0 * s, t.dim, a.w - 36.0 * s, 3);
    }
}

fn finder(a: &App, cv: &mut Canvas, t: &Theme, txt: &str) {
    let s = a.s;
    let mut y = top_bar(a, cv, t, txt, l("Ayarlarda ara: renk, saat, haber...", "Search settings: colour, clock, news..."));
    let low = floor(a);
    let v = crate::pages::find(txt);
    if v.is_empty() {
        cv.text(l("Böyle bir ayar yok.", "No such setting."), 18.0 * s, y + 26.0 * s, Light, 16.0 * s, t.dim);
    }
    for (i, (p, name)) in v.iter().enumerate() {
        if y + 48.0 * s > low {
            break;
        }
        let r = Rect::new(0.0, y, a.w, 54.0 * s);
        pose(a, cv, r, Hit::Found(i));
        cv.icon(crate::pages::page_icon(*p), 38.0 * s, r.cy(), 23.0 * s, t.acc);
        cv.text_fit(name, 66.0 * s, r.y + 25.0 * s, Light, 18.0 * s, t.fg, a.w - 84.0 * s);
        cv.text_fit(&crate::pages::title(a, *p), 66.0 * s, r.y + 44.0 * s, Light, 13.0 * s, t.dim, a.w - 84.0 * s);
        cv.hit(r, Hit::Found(i));
        cv.restore();
        y += r.h;
    }
}

/// Hazır öneriler: (yazı, hemen gönderilir mi)
pub(crate) fn hints() -> [(&'static str, bool); 4] {
    [
        (l("Bugünümü özetle", "Sum up my day"), true),
        (l("Bana bir fikir ver", "Give me an idea"), true),
        (l("Şunu çevir: ", "Translate this: "), false),
        (l("Kibar bir mesaj yaz: ", "Write a polite message: "), false),
    ]
}

fn chat(a: &App, cv: &mut Canvas, t: &Theme, txt: &str, w: W) {
    let s = a.s;
    cv.fade(smooth(a.input_a));
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    let glow = [t.acc, Color::hsl(0.78, 0.6, 0.5), Color::hsl(0.92, 0.6, 0.55)];
    // Konuşma ekranının kendine özgü yumuşak ışığı
    let time = a.drift * 0.35;
    cv.mesh(full, 6, 10, |x, y| {
        let k = ((x * 3.0 + time).sin() * (y * 2.4 - time * 0.7).cos() * 0.5 + 0.5) * (1.0 - y).max(0.0);
        t.bg.mix(glow[0].mix(glow[1], x).mix(glow[2], y * 0.5), k * if a.cfg.dark { 0.42 } else { 0.24 })
    });
    cv.hit(full, Hit::Block);
    let who = a.service().map_or(l("yapay zekâ", "AI"), |x| x.1.name);
    let cy = a.top + 34.0 * s;
    knob(a, cv, 30.0 * s, cy, ic::ARROW_BACK, 24.0, t.fg, Hit::InputCancel);
    cv.text(if w == W::AiTranslate { l("Çevirmen", "Translator") } else { who }, 60.0 * s, cy + 8.0 * s, Light, 25.0 * s, t.fg);
    knob(a, cv, a.w - 30.0 * s, cy, ic::TUNE, 22.0, t.fg, Hit::Set(Set::Go(Page::Ai)));
    if !a.live.chat.is_empty() {
        knob(a, cv, a.w - 76.0 * s, cy, ic::DELETE, 22.0, t.fg, Hit::Set(Set::ClearChat));
    }
    // Yazı alanı: klavyenin hemen üstünde
    let low = floor(a) - 8.0 * s;
    let bar = Rect::new(12.0 * s, low - 54.0 * s, a.w - 24.0 * s, 54.0 * s);
    let mut foot = bar.y - 10.0 * s;
    if txt.is_empty() && w == W::AiAsk && a.live.ai_wait.is_none() {
        let mut x = 12.0 * s;
        let mut y = foot - 36.0 * s;
        for (k, (h, _)) in hints().iter().enumerate() {
            let tw = cv.measure(h, Light, 14.0 * s) + 26.0 * s;
            if x + tw > a.w - 8.0 * s {
                x = 12.0 * s;
                y -= 42.0 * s;
            }
            let r = Rect::new(x, y, tw, 35.0 * s);
            pose(a, cv, r, Hit::Hint(k as u8));
            pill(cv, r, 17.0 * s, t.fg.a(0.13));
            cv.text(h, x + 13.0 * s, r.cy() + 5.0 * s, Light, 14.0 * s, t.fg);
            cv.hit(r, Hit::Hint(k as u8));
            cv.restore();
            x += tw + 7.0 * s;
        }
        foot = y - 12.0 * s;
    }
    pill(cv, bar, 27.0 * s, soft(a));
    field(a, cv, t, Rect::new(bar.x + 22.0 * s, bar.y, bar.w - 122.0 * s, bar.h), txt, if w == W::AiTranslate { l("Metni yaz", "Type the text") } else { l("Bir şey sor", "Ask something") }, 18.0 * s);
    knob(a, cv, bar.x + bar.w - 74.0 * s, bar.cy(), ic::CONTENT_PASTE, 21.0, t.dim, Hit::Paste);
    let r = 21.0 * s;
    let (cx, cy) = (bar.x + bar.w - 27.0 * s, bar.cy());
    let on = !txt.trim().is_empty();
    cv.disc(cx, cy, r, if on { t.acc } else { t.fg.a(0.12) });
    knob(a, cv, cx, cy, ic::ARROW_UPWARD, 22.0, if on { ground::ink(t.acc) } else { t.dim }, Hit::InputOk);

    // Konuşma: en yenisi altta
    let top = a.top + 66.0 * s;
    cv.save();
    cv.clip(Rect::new(0.0, top, a.w, foot - top));
    let mut y = foot;
    if let Some(e) = a.live.err.get(&NET_AI).filter(|_| a.live.ai_wait.is_none()) {
        y = bubble(a, cv, t, y, &format!("{} {e}", l("Yanıt alınamadı:", "No answer:")), 2);
    }
    if a.live.ai_wait.is_some() {
        let b = Rect::new(12.0 * s, y - 42.0 * s, 96.0 * s, 38.0 * s);
        pill(cv, b, 19.0 * s, t.fg.a(0.10));
        for i in 0..3 {
            let k = ((a.now as f32 * 5.0 - i as f32 * 0.7).sin() * 0.5 + 0.5).powi(2);
            cv.disc(b.x + (28.0 + i as f32 * 20.0) * s, b.cy() - k * 5.0 * s, 4.0 * s, t.fg.a(0.4 + 0.6 * k));
        }
        y = b.y - 8.0 * s;
    }
    for (me, x) in a.live.chat.iter().rev() {
        if y < top {
            break;
        }
        y = bubble(a, cv, t, y, x, *me as u8);
    }
    cv.restore();
    if a.live.chat.is_empty() && a.live.ai_wait.is_none() {
        let y = top + (foot - top) * 0.36;
        cv.icon(ic::AUTO_AWESOME, a.w / 2.0, y - 26.0 * s, 46.0 * s, t.fg);
        let h = match a.clock.hour {
            5..=11 => l("Günaydın, ne lazım?", "Good morning, what do you need?"),
            12..=17 => l("Merhaba, ne lazım?", "Hello, what do you need?"),
            _ => l("İyi akşamlar, ne lazım?", "Good evening, what do you need?"),
        };
        let tw = cv.measure(h, Light, 25.0 * s).min(a.w - 40.0 * s);
        cv.text_fit(h, (a.w - tw) / 2.0, y + 26.0 * s, Light, 25.0 * s, t.fg, a.w - 38.0 * s);
        if a.ai_key().is_none() {
            let h = if a.service().is_none() { l("Sağ üstten bir asistan seç.", "Pick an assistant at the top right.").to_string() } else { format!("{who} {}", l("uygulamasında açılır. Yanıt burada kalsın istersen sağ üstten anahtar ekle.", "opens in its own app. Add a key at the top right to get answers here.")) };
            cv.paragraph(&h, 30.0 * s, y + 56.0 * s, Light, 15.0 * s, t.dim, a.w - 60.0 * s, 3);
        }
    }
}

/// `kind`: 0 asistan, 1 ben, 2 hata. Balonun üst kenarını döndürür.
fn bubble(a: &App, cv: &mut Canvas, t: &Theme, low: f32, txt: &str, kind: u8) -> f32 {
    let (s, z) = (a.s, 16.5 * a.s);
    let max = a.w * 0.80 - 28.0 * s;
    let n = cv.lines(txt, Light, z, max);
    let w = if n == 1 { cv.measure(txt, Light, z) } else { max };
    let h = n as f32 * (z * 1.28).round() + 20.0 * s;
    let x = if kind == 1 { a.w - 12.0 * s - w - 28.0 * s } else { 12.0 * s };
    let r = Rect::new(x, low - h, w + 28.0 * s, h);
    let (bg, ink) = match kind {
        1 => (t.acc, ground::ink(t.acc)),
        2 => (Color::hex(0x9f2d20), WHITE),
        _ => (soft(a), t.fg),
    };
    pill(cv, r, 17.0 * s, bg);
    cv.paragraph(txt, r.x + 14.0 * s, r.y + 10.0 * s + z * 0.94, Light, z, ink, max + 2.0, n.max(1));
    r.y - 8.0 * s
}

/// Not, ad, adres gibi kısa girişler: klavyenin üstüne çıkan kart
fn card(a: &App, cv: &mut Canvas, t: &Theme, what: &Ask, txt: &str) {
    let (s, f) = (a.s, ease_out(a.input_a));
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    cv.rect(full, Color(0, 0, 0, (150.0 * a.input_a) as u8));
    cv.hit(full, Hit::InputCancel);
    let (name, hint) = match what {
        Ask::Note(_) => (l("Not", "Note"), l("Notunu yaz", "Write your note")),
        Ask::Todo(_) | Ask::Job => (l("Yeni iş", "New task"), l("Ne yapılacak?", "What needs doing?")),
        Ask::Name(_) => (l("Ad ver", "Rename"), l("Boş bırakırsan kendi adı görünür", "Leave empty for its own name")),
        Ask::Tube(_) => (l("YouTube kanalı", "YouTube channel"), l("kanal adı ya da @ad", "channel name or @name")),
        Ask::Link(_) => (l("Web adresi", "Web address"), "ornek.com"),
        Ask::Site => (l("Sık girdiğin site", "Favourite site"), "ornek.com"),
        Ask::Source => (l("Haber kaynağı", "News source"), "site.com/rss"),
        Ask::AiKey => (l("API anahtarı", "API key"), l("Anahtarı yapıştır", "Paste the key")),
        Ask::AiModel => (l("Model adı", "Model name"), l("Boş bırakırsan önerilen kullanılır", "Leave empty for the suggested one")),
        Ask::Mini(_, _, hint) => (if hint.is_empty() { l("Yaz", "Type") } else { hint.as_str() }, ""),
        Ask::City => (l("Şehrin", "Your city"), l("Şehir adı yaz", "Type a city name")),
        Ask::Group(_) | Ask::Regroup(_) => (l("Grubun adı", "Group name"), l("Örnek: Oyunlar", "Example: Games")),
        Ask::Web | Ask::On(_) | Ask::Find | Ask::Ai(..) => ("", ""),
    };
    let long = matches!(what, Ask::Note(_) | Ask::Mini(_, 2, _));
    let z = 19.0 * s;
    let m = 12.0 * s;
    let inner = a.w - 2.0 * m - 68.0 * s;
    let lines = if long { cv.lines(txt, Light, z, inner).clamp(3, 6) } else { 1 };
    let fh = if long { lines as f32 * z * 1.28 + 22.0 * s } else { 52.0 * s };
    let h = 58.0 * s + fh + 16.0 * s;
    let low = if a.cfg.ime == 0 { a.h - a.kb_height() * a.kb_a.max(0.001) } else { a.h * 0.5 };
    let r = Rect::new(m, low - h - 10.0 * s + (1.0 - f) * 90.0 * s, a.w - 2.0 * m, h);
    cv.fade(smooth(a.input_a));
    pill(cv, r, 22.0 * s, if a.cfg.dark { Color::hex(0x19191c) } else { WHITE });
    cv.hit(r, Hit::Block);
    cv.text(name, r.x + 20.0 * s, r.y + 37.0 * s, Bold, 17.0 * s, t.acc.mix(t.fg, 0.25));
    knob(a, cv, r.x + r.w - 74.0 * s, r.y + 31.0 * s, ic::CONTENT_PASTE, 21.0, t.dim, Hit::Paste);
    knob(a, cv, r.x + r.w - 30.0 * s, r.y + 31.0 * s, ic::CLOSE, 22.0, t.dim, Hit::InputCancel);
    let b = Rect::new(r.x + 14.0 * s, r.y + 58.0 * s, r.w - 28.0 * s, fh);
    pill(cv, b, 16.0 * s, soft(a));
    if long {
        if txt.is_empty() {
            cv.text(hint, b.x + 19.0 * s, b.y + 31.0 * s, Light, z, t.dim);
            caret(a, cv, b.x + 14.0 * s, b.y + 25.0 * s, z * 1.25, t.acc);
        } else {
            let n = txt.chars().count();
            let tail: String = if n > 200 { format!("…{}", txt.chars().skip(n - 200).collect::<String>()) } else { txt.into() };
            cv.paragraph(&format!("{tail}|"), b.x + 14.0 * s, b.y + 31.0 * s, Light, z, t.fg, inner, lines);
        }
    } else {
        field(a, cv, t, Rect::new(b.x + 16.0 * s, b.y, b.w - 74.0 * s, b.h), txt, hint, z);
    }
    let (cx, cy) = (b.x + b.w - 27.0 * s, b.y + b.h - 26.0 * s);
    cv.disc(cx, cy, 20.0 * s, t.acc);
    knob(a, cv, cx, cy, ic::CHECK, 22.0, ground::ink(t.acc), Hit::InputOk);
}
