//! Uygulama menüsünün hareketleri: sağdaki harf şeridi, sürükleyip gruplama, klasörler ve kısa bildirim.
use crate::app::*;
use crate::canvas::{Canvas, Color, Mat, Rect, WHITE};
use crate::icons as ic;
use crate::kinds::Kind;
use crate::text::Face::{Bold, Light};
use crate::tr::{self, l};
use crate::view::{ease_out, pose, smooth, Theme};
use crate::widgets::{self, W};

/// Parmakla taşınan uygulama
pub struct Lift {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub over: Option<Hit>,
    t0: f64,
    from_fold: bool,
}

impl App {
    pub(crate) fn say(&mut self, s: String) {
        self.toast = Some((s, self.now));
    }
    pub(crate) fn contacts_seen(&self) -> bool {
        let (sc, h) = (self.start.shown(), self.h);
        self.page.abs() < 0.99 && self.stack.is_empty() && self.tiles.iter().any(|t| {
            t.size.0 > 1 && t.size.1 > 1 && t.app().is_some_and(|a| self.kind(a) == Kind::Contacts) && t.at.is_some_and(|p| p.1 < sc + h && p.1 > sc - 400.0)
        })
    }
    /// Widget'ın ikinci görünümü çizilebilir mi
    pub(crate) fn ready(&self, w: W) -> bool {
        match w {
            W::Games => self.games().len() > 1,
            W::Deals => self.live.more.deals.len() > 1,
            W::Headline => self.live.news.len() > 1,
            W::Tube => self.live.more.tubes.values().any(|t| !t.last.is_empty()),
            W::PrayerLeft => self.city.is_some(),
            _ => !widgets::needs_weather(w) || self.weather.is_some(),
        }
    }

    // ---- harf şeridi
    pub fn has_strip(&self) -> bool {
        self.cfg.strip && self.cfg.sort == 0 && self.search.is_none()
    }
    pub(crate) fn on_strip(&self, x: f32, y: f32) -> bool {
        self.has_strip() && x > self.w - 30.0 * self.s && y > self.list_top() && y < self.h - self.bottom && self.menu.is_none() && self.fold.is_none() && !self.jump
    }
    /// Listede uygulaması olan harfler ve ilk satırları
    pub fn marks(&self) -> Vec<(char, f32)> {
        let mut v: Vec<(char, f32)> = vec![];
        for (r, row) in &self.rows {
            if let Row::App(i) = row {
                let c = tr::section(&self.apps[*i].label);
                if !v.iter().any(|x| x.0 == c) {
                    v.push((c, r.y));
                }
            }
        }
        v
    }
    pub(crate) fn strip_area(&self) -> Rect {
        let y = self.list_top() + 8.0 * self.s;
        Rect::new(self.w - 24.0 * self.s, y, 22.0 * self.s, self.h - self.bottom - y - 10.0 * self.s)
    }
    pub(crate) fn strip_to(&mut self, y: f32) {
        let v = self.marks();
        if v.is_empty() {
            return;
        }
        let r = self.strip_area();
        let k = (((y - r.y) / r.h) * v.len() as f32).clamp(0.0, v.len() as f32 - 1.0) as usize;
        if self.letter.map(|x| x.0) != Some(v[k].0) {
            self.haptic();
            // Harf başlığı varsa o görünsün diye biraz yukarıdan başlanır.
            let up = if self.cfg.menu == 2 { 0.0 } else { 60.0 * self.s };
            self.list.jump((v[k].1 - up).max(0.0));
        }
        self.letter = Some((v[k].0, y.clamp(r.y, r.y + r.h)));
    }

    // ---- gruplama
    pub(crate) fn regroup(&mut self, id: &str, name: Option<String>) {
        let label = self.app(id).map(|a| a.label.clone()).unwrap_or_default();
        match name {
            Some(n) => {
                self.say(format!("{label}: {n}"));
                self.groups.insert(id.into(), n);
                // Grup hemen görünsün.
                if self.cfg.sort != 1 && !self.cfg.folders {
                    self.cfg.folders = true;
                    self.save_cfg();
                }
            }
            None => {
                self.groups.remove(id);
                self.say(format!("{label}: {}", l("gruptan çıkarıldı", "removed from group")));
            }
        }
        if self.fold.as_ref().is_some_and(|f| !self.groups.values().any(|g| g == f)) {
            self.fold = None;
        }
        self.save_apps();
        self.rebuild();
    }
    pub(crate) fn rename_group(&mut self, old: &str, new: String) {
        let new = new.replace('\t', " ");
        if new.is_empty() || new == old {
            return;
        }
        self.groups.values_mut().filter(|g| *g == old).for_each(|g| g.clone_from(&new));
        if self.fold.as_deref() == Some(old) {
            self.fold = Some(new);
        }
        self.save_apps();
        self.rebuild();
    }

    // ---- sürükleme
    pub(crate) fn begin_lift(&mut self, id: String, x: f32, y: f32) {
        self.menu = None;
        self.haptic();
        let from_fold = self.fold.take().is_some();
        self.lift = Some(Lift { id, x, y, over: None, t0: self.now, from_fold });
    }
    pub(crate) fn update_lift(&mut self, dt: f32) {
        let Some(k) = &self.lift else { return };
        let (x, y) = (k.x, k.y);
        let me = self.apps.iter().position(|a| a.id == k.id);
        let over = self
            .touchable(x, y)
            .find(|h| matches!(h, Hit::App(_) | Hit::Stack(_) | Hit::Group(_) | Hit::DropHome | Hit::DropHide))
            .filter(|h| me.is_none_or(|i| *h != Hit::App(i)));
        if over != k.over && over.is_some() {
            self.haptic();
        }
        if let Some(k) = &mut self.lift {
            k.over = over;
        }
        // Kenarda kendiliğinden kaydırma
        let (top, low, z) = (self.list_top() + 30.0 * self.s, self.h - self.bottom - 90.0 * self.s, 60.0 * self.s);
        let v = if y < top && y > top - z { -(top - y) } else if y > low { y - low } else { 0.0 };
        self.list.pos = (self.list.pos + v * 9.0 * dt).clamp(0.0, self.list.max);
    }
    pub(crate) fn end_lift(&mut self, ok: bool) {
        let Some(k) = self.lift.take() else { return };
        if !ok {
            return;
        }
        let id = k.id;
        match k.over {
            Some(Hit::App(i)) => {
                let Some(b) = self.apps.get(i).cloned() else { return };
                let Some(a) = self.app(&id).cloned() else { return };
                if self.cfg.sort == 1 {
                    let g = self.group_of(&b);
                    return self.regroup(&id, Some(g));
                }
                if let Some(g) = self.groups.get(&b.id).cloned() {
                    return self.regroup(&id, Some(g));
                }
                // İki uygulama üst üste: yeni grup, adı hemen sorulur.
                let (ga, gb) = (self.group_of(&a), self.group_of(&b));
                let base = if ga == gb { ga } else { l("Yeni grup", "New group").to_string() };
                let mut name = base.clone();
                let mut n = 2;
                while self.groups.values().any(|g| *g == name) {
                    name = format!("{base} {n}");
                    n += 1;
                }
                self.groups.insert(b.id, name.clone());
                self.regroup(&id, Some(name.clone()));
                self.toast = None;
                self.fold = Some(name.clone());
                self.ask(Ask::Regroup(name.clone()), name);
            }
            Some(Hit::Stack(g) | Hit::Group(g)) => {
                if let Some(n) = self.group_names.get(g).map(|n| n.0.clone()) {
                    self.regroup(&id, Some(n));
                }
            }
            Some(Hit::DropHome) => {
                let label = self.label(&id).to_string();
                if !self.pinned(&id) {
                    self.place(&id, crate::grid::Size::Medium);
                    self.save();
                }
                self.say(format!("{label}: {}", l("ana sayfaya eklendi", "added to home")));
            }
            Some(Hit::DropHide) => {
                let label = self.label(&id).to_string();
                self.hidden.insert(id);
                self.save_apps();
                self.rebuild();
                self.say(format!("{label}: {}", l("gizlendi; menü ayarlarından geri gelir", "hidden; bring it back in menu settings")));
            }
            _ if k.from_fold => self.regroup(&id, None),
            _ => {}
        }
    }
}

// ---- çizim -------------------------------------------------------------------

pub(crate) fn strip(a: &App, cv: &mut Canvas, t: &Theme) {
    if !a.has_strip() || a.lift.is_some() {
        return;
    }
    let s = a.s;
    let (v, r) = (a.marks(), a.strip_area());
    if v.is_empty() {
        return;
    }
    let step = r.h / v.len() as f32;
    let z = (step * 0.72).min(13.0 * s);
    let on = a.letter.map(|x| x.0);
    // O an ekranda olan bölüm
    let here = v.iter().rev().find(|m| m.1 <= a.list.shown() + 70.0 * s).map(|m| m.0);
    for (i, (c, _)) in v.iter().enumerate() {
        let y = r.y + (i as f32 + 0.5) * step;
        // Parmağa yakın harfler dalga gibi dışarı çıkar.
        let near = a.letter.map_or(0.0, |l| (1.0 - (l.1 - y).abs() / (step * 3.5)).max(0.0));
        let k = z * (1.0 + smooth(near) * 0.9);
        let hot = on == Some(*c) || (on.is_none() && here == Some(*c));
        let txt = if *c == '*' { "•".to_string() } else { c.to_string() };
        let f = if hot { Bold } else { Light };
        let w = cv.measure(&txt, f, k);
        cv.text(&txt, r.cx() - w / 2.0 - smooth(near) * 26.0 * s, y + k * 0.36, f, k, if hot { t.acc.mix(t.fg, 0.25) } else { t.dim });
    }
    if let Some((c, y)) = a.letter {
        let z = 64.0 * s;
        let b = Rect::new(a.w - 150.0 * s, (y - z / 2.0).clamp(a.list_top(), a.h - a.bottom - z), z, z);
        cv.tile(b, 14.0 * s, t.acc, None);
        let txt = if c == '*' { "•".to_string() } else { c.to_string() };
        let w = cv.measure(&txt, Light, 38.0 * s);
        cv.text(&txt, b.cx() - w / 2.0, b.cy() + 14.0 * s, Light, 38.0 * s, crate::ground::ink(t.acc));
    }
}

/// Klasör karesi: içindeki ilk dört uygulama
pub(crate) fn stack_icon(a: &App, cv: &mut Canvas, t: &Theme, name: &str, b: Rect) {
    let was = cv.shape;
    if a.cfg.plate > 0 {
        cv.shape = 2;
    }
    cv.tile(b, b.w * 0.30, t.fg.a(0.14), None);
    cv.shape = was;
    let v: Vec<&str> = a.apps.iter().filter(|x| a.groups.get(&x.id).is_some_and(|g| g == name)).take(4).map(|x| x.id.as_str()).collect();
    let z = b.w * 0.36;
    for (i, id) in v.iter().enumerate() {
        let (cx, cy) = (b.x + b.w * if i % 2 == 0 { 0.29 } else { 0.71 }, b.y + b.h * if i < 2 { 0.29 } else { 0.71 });
        crate::pages::app_plate(a, cv, t, id, Rect::new(cx - z / 2.0, cy - z / 2.0, z, z));
    }
}

/// Açık klasör
pub(crate) fn fold(a: &App, cv: &mut Canvas, t: &Theme) {
    let s = a.s;
    let f = ease_out(a.fold_a);
    cv.save();
    cv.fade(a.fold_a);
    let full = Rect::new(0.0, 0.0, a.w, a.h);
    cv.rect(full, t.bg.a(0.72));
    let Some(name) = &a.fold else { return cv.restore() };
    cv.hit(full, Hit::Dismiss);
    let ids: Vec<usize> = (0..a.apps.len()).filter(|&i| a.groups.get(&a.apps[i].id) == Some(name) && !a.hidden.contains(&a.apps[i].id)).collect();
    let cols = 4;
    let (cw, ch) = ((a.w - 48.0 * s) / cols as f32, 96.0 * s);
    let h = 74.0 * s + ids.len().div_ceil(cols).max(1) as f32 * ch + 12.0 * s;
    let r = Rect::new(16.0 * s, ((a.h - a.bottom + a.top - h) / 2.0).max(a.top + 8.0 * s), a.w - 32.0 * s, h.min(a.h - a.top - a.bottom - 16.0 * s));
    cv.transform(Mat::scale(0.86 + 0.14 * f, r.cx(), r.cy()));
    cv.tile(r, 18.0 * s, if a.cfg.dark { Color::hex(0x1f1f22) } else { Color::hex(0xf2f2f2) }, None);
    cv.hit(r, Hit::Block);
    cv.clip(r);
    let w = cv.text_fit(name, r.x + 18.0 * s, r.y + 42.0 * s, Light, 27.0 * s, t.fg, r.w - 80.0 * s);
    cv.icon(ic::EDIT, r.x + w + 36.0 * s, r.y + 33.0 * s, 18.0 * s, t.dim);
    cv.hit(Rect::new(r.x, r.y, r.w, 62.0 * s), Hit::StackName);
    for (k, &i) in ids.iter().enumerate() {
        let q = Rect::new(r.x + 8.0 * s + (k % cols) as f32 * cw, r.y + 70.0 * s + (k / cols) as f32 * ch, cw, ch);
        pose(a, cv, q, Hit::App(i));
        let z = 56.0 * s;
        crate::pages::app_plate(a, cv, t, &a.apps[i].id, Rect::new(q.cx() - z / 2.0, q.y + 4.0 * s, z, z));
        let lab = &a.apps[i].label;
        let tw = cv.measure(lab, Light, 12.5 * s).min(q.w - 6.0 * s);
        cv.text_fit(lab, q.cx() - tw / 2.0, q.y + z + 21.0 * s, Light, 12.5 * s, t.fg, q.w - 4.0 * s);
        cv.hit(q, Hit::App(i));
        cv.restore();
    }
    cv.restore();
}

/// Sürüklenen simge, hedefi ve üstteki bırakma alanları
pub(crate) fn lift(a: &App, cv: &mut Canvas, t: &Theme) {
    let Some(k) = &a.lift else { return };
    let s = a.s;
    let f = ease_out(((a.now - k.t0) / 0.2) as f32);
    let h = a.top + 78.0 * s;
    cv.save();
    cv.transform(Mat::translate(0.0, -(1.0 - f) * h));
    cv.rect(Rect::new(0.0, 0.0, a.w, h), if a.cfg.dark { Color::hex(0x1c1c1f) } else { Color::hex(0xe4e4e6) });
    for (i, (icon, name, hit)) in [
        (ic::KEEP, l("Ana sayfaya ekle", "Add to home"), Hit::DropHome),
        (ic::VISIBILITY_OFF, l("Gizle", "Hide"), Hit::DropHide),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::new((8.0 * s) + i as f32 * (a.w / 2.0 - 4.0 * s), a.top + 6.0 * s, a.w / 2.0 - 12.0 * s, 64.0 * s);
        let on = k.over == Some(hit);
        cv.rect(r, if on { t.acc } else { t.fg.a(0.08) });
        let ink = if on { WHITE } else { t.fg };
        cv.icon(icon, r.x + 26.0 * s, r.cy(), 24.0 * s, ink);
        cv.text_fit(name, r.x + 48.0 * s, r.cy() + 6.0 * s, Light, 16.0 * s, ink, r.w - 54.0 * s);
        cv.hit(r, hit);
    }
    cv.restore();
    let z = 66.0 * s;
    let b = Rect::new(k.x - z / 2.0, k.y - z * 0.75, z, z);
    cv.save();
    cv.transform(Mat::scale(0.8 + 0.2 * f, b.cx(), b.cy()));
    cv.fade(0.94);
    crate::pages::app_plate(a, cv, t, &k.id, b);
    cv.restore();
    let tip = match k.over {
        Some(Hit::App(i)) if a.cfg.sort != 1 => a.apps.get(i).map(|x| format!("{} {}", x.label, l("ile grupla", "- group together"))),
        Some(Hit::App(i)) => a.apps.get(i).map(|x| a.group_of(x)),
        Some(Hit::Stack(g) | Hit::Group(g)) => a.group_names.get(g).map(|n| n.0.clone()),
        _ => None,
    };
    if let Some(x) = tip {
        let w = cv.measure(&x, Bold, 14.0 * s).min(a.w - 60.0 * s);
        let r = Rect::new((k.x - w / 2.0 - 12.0 * s).clamp(8.0 * s, a.w - w - 32.0 * s), b.y - 40.0 * s, w + 24.0 * s, 30.0 * s);
        cv.rect(r, t.acc);
        cv.text_fit(&x, r.x + 12.0 * s, r.cy() + 5.0 * s, Bold, 14.0 * s, crate::ground::ink(t.acc), w + 2.0);
    }
}

pub(crate) fn toast(a: &App, cv: &mut Canvas, t: &Theme) {
    let Some((x, t0)) = &a.toast else { return };
    let s = a.s;
    let el = (a.now - t0) as f32;
    let k = smooth(el / 0.25) * (1.0 - smooth((el - 2.0) / 0.35));
    if k <= 0.0 {
        return;
    }
    let w = cv.measure(x, Light, 15.5 * s).min(a.w - 72.0 * s);
    let r = Rect::new((a.w - w) / 2.0 - 18.0 * s, a.h - if a.kb_a > 0.5 { a.kb_height() } else { a.bottom } - 74.0 * s + (1.0 - k) * 30.0 * s, w + 36.0 * s, 44.0 * s);
    cv.save();
    cv.fade(k);
    cv.tile(r, 10.0 * s, t.fg, None);
    cv.text_fit(x, r.x + 18.0 * s, r.cy() + 5.5 * s, Light, 15.5 * s, t.bg, w + 2.0);
    cv.restore();
}

/// Yeni sürüm haberi: dokununca Hakkında açılır, çarpı o sürüm için bir daha sormaz.
fn update_note(a: &App, cv: &mut Canvas, t: &Theme) {
    let Some(n) = a.update_news() else { return };
    let s = a.s;
    let r = Rect::new(12.0 * s, a.h - a.bottom - 78.0 * s, a.w - 24.0 * s, 66.0 * s);
    let hit = Hit::Set(crate::app::Set::Go(crate::app::Page::About));
    pose(a, cv, r, hit);
    cv.tile(r, 12.0 * s, t.fg, None);
    cv.icon(ic::DOWNLOAD, r.x + 30.0 * s, r.cy(), 28.0 * s, t.acc);
    let room = r.w - 104.0 * s;
    cv.text_fit(&format!("WinKaroid {} {}", crate::update::name(n.version), l("hazır", "is ready")), r.x + 56.0 * s, r.y + 28.0 * s, Bold, 15.5 * s, t.bg, room);
    cv.text_fit(l("Güncellemek için dokun", "Tap to update"), r.x + 56.0 * s, r.y + 50.0 * s, Light, 14.0 * s, t.bg, room);
    cv.hit(r, hit);
    let q = Rect::new(r.x + r.w - 46.0 * s, r.y, 46.0 * s, r.h);
    cv.icon(ic::CLOSE, q.cx(), q.cy(), 20.0 * s, t.bg);
    cv.hit(q, Hit::UpdateHide);
    cv.restore();
}

/// Telefon WinKaroid'in internetini kapattıysa ana sayfada ve akışta görünen uyarı
pub(crate) fn banner(a: &App, cv: &mut Canvas, t: &Theme) {
    if let Some((k, ..)) = a.lab.on {
        // Yazı sabittir: sayaç çizmek ölçümü bozardı.
        let s = a.s;
        let r = Rect::new(12.0 * s, a.h - a.bottom - 78.0 * s, a.w - 24.0 * s, 66.0 * s);
        cv.tile(r, 12.0 * s, t.fg, None);
        cv.icon(ic::SPEED, r.x + 30.0 * s, r.cy(), 28.0 * s, t.acc);
        let what = if k == 0 { l("Ölçülüyor 1/2: bütün efektler açık", "Measuring 1/2: every effect on") } else { l("Ölçülüyor 2/2: tasarruf modu", "Measuring 2/2: battery saver") };
        cv.text_fit(what, r.x + 56.0 * s, r.y + 28.0 * s, Bold, 15.5 * s, t.bg, r.w - 68.0 * s);
        cv.text_fit(l("Yaklaşık 45 sn sürer. Dokunursan durur.", "Takes about 45 s. Touching stops it."), r.x + 56.0 * s, r.y + 50.0 * s, Light, 14.0 * s, t.bg, r.w - 68.0 * s);
        return;
    }
    if !a.cut_off() && a.edit.is_none() && a.page.abs() < 0.3 && a.stack.is_empty() {
        update_note(a, cv, t);
    }
    if !a.cut_off() || a.live.net_quiet || a.edit.is_some() || a.page > 0.3 {
        return;
    }
    let s = a.s;
    let r = Rect::new(12.0 * s, a.h - a.bottom - 78.0 * s, a.w - 24.0 * s, 66.0 * s);
    let bg = Color::hex(0xc2410c);
    pose(a, cv, r, Hit::NetFix);
    cv.tile(r, 12.0 * s, bg, None);
    cv.icon(ic::WIFI_OFF, r.x + 30.0 * s, r.cy(), 28.0 * s, WHITE);
    cv.text_fit(l("WinKaroid'in internet izni kapalı", "Internet is blocked for WinKaroid"), r.x + 56.0 * s, r.y + 28.0 * s, Bold, 15.0 * s, WHITE, r.w - 100.0 * s);
    cv.text_fit(l("Açmak için dokun, 10 saniye sürer", "Tap to allow it, takes 10 seconds"), r.x + 56.0 * s, r.y + 50.0 * s, Light, 14.0 * s, WHITE, r.w - 100.0 * s);
    cv.hit(r, Hit::NetFix);
    let q = Rect::new(r.x + r.w - 44.0 * s, r.y, 44.0 * s, r.h);
    cv.icon(ic::CLOSE, q.cx(), q.cy(), 20.0 * s, WHITE);
    cv.hit(q, Hit::NetHide);
    cv.restore();
    let _ = t;
}
